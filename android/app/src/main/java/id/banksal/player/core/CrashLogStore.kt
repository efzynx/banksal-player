package id.banksal.player.core

import android.app.Application
import android.content.Context
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Log crash lokal yang opt-in. Tidak mengirim data ke jaringan; pengguna dapat
 * membagikan log terakhir lewat menu Bagikan di Setelan -> Tentang.
 */
object CrashLogStore {
    private const val PREFS = "banksal_ui_prefs"
    private const val KEY_ENABLED = "crash_report_enabled"
    private const val DIR = "crash"
    private const val FILE = "last_crash.txt"
    private const val RUST_FILE = "rust_panic.txt"

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun isEnabled(context: Context): Boolean = prefs(context).getBoolean(KEY_ENABLED, false)

    fun setEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean(KEY_ENABLED, enabled).apply()
    }

    fun install(app: Application) {
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            if (isEnabled(app)) {
                runCatching { writeLastCrash(app, throwable) }
            }
            previous?.uncaughtException(thread, throwable)
        }
    }

    private fun writeLastCrash(context: Context, throwable: Throwable) {
        val dir = File(context.filesDir, DIR).apply { mkdirs() }
        val stamp = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
        val body = buildString {
            appendLine("Waktu: $stamp")
            appendLine("Thread: ${Thread.currentThread().name}")
            appendLine(throwable.stackTraceToString())
        }
        File(dir, FILE).writeText(body)
    }

    private fun crashDir(context: Context) = File(context.filesDir, DIR)

    fun readLastCrash(context: Context): String? {
        val dir = crashDir(context)
        val parts = ArrayList<String>()
        val kotlinLog = File(dir, FILE)
        if (kotlinLog.isFile) parts.add(kotlinLog.readText())
        val rustLog = File(dir, RUST_FILE)
        if (rustLog.isFile) parts.add(rustLog.readText())
        return if (parts.isEmpty()) null else parts.joinToString("\n\n")
    }

    fun clear(context: Context) {
        val dir = crashDir(context)
        File(dir, FILE).delete()
        File(dir, RUST_FILE).delete()
    }
}
