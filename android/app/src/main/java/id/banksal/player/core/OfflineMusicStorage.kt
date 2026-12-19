package id.banksal.player.core

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings
import java.io.File

/**
 * Helper penyimpanan musik offline ke folder publik `Music/banksal/` via Android MediaStore
 * (Android 10–15 Scoped Storage aman tanpa izin MANAGE_EXTERNAL_STORAGE) serta pengecekan
 * izin optimasi baterai latar belakang.
 */
object OfflineMusicStorage {

    private const val PUBLIC_SUBDIR = "banksal"

    fun isIgnoringBatteryOptimizations(context: Context): Boolean {
        val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return true
        return pm.isIgnoringBatteryOptimizations(context.packageName)
    }

    fun createBatteryOptimizationIntent(context: Context): Intent {
        // Buka daftar optimasi baterai sistem (tanpa izin REQUEST_IGNORE_BATTERY_OPTIMIZATIONS
        // yang dibatasi kebijakan Play Store).
        return Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }

    /**
     * Jika berkas hasil unduhan Rust masih berada di direktori internal aplikasi (karena Android 11+
     * Scoped Storage menolak tulis langsung ke `/storage/emulated/0/Music/banksal`), ekspor berkas
     * tersebut ke folder publik `Music/banksal/` melalui `MediaStore.Audio.Media`, lalu kembalikan
     * path publik barunya (atau null jika tetap memakai lokasi awal).
     */
    fun exportToPublicMusicBanksal(context: Context, localPath: String, track: PlayerTrack): String? {
        val srcFile = File(localPath)
        if (!srcFile.isFile) return null
        if (localPath.startsWith("/storage/emulated/0/Music/$PUBLIC_SUBDIR/")) {
            return localPath
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            return try {
                val musicRoot = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC)
                val targetDir = File(musicRoot, PUBLIC_SUBDIR).apply { mkdirs() }
                val dest = File(targetDir, srcFile.name)
                srcFile.copyTo(dest, overwrite = true)
                if (dest.isFile && dest.length() == srcFile.length()) {
                    srcFile.delete()
                    dest.absolutePath
                } else null
            } catch (_: Throwable) {
                null
            }
        }

        return try {
            val resolver = context.contentResolver
            val mime = mimeForExtension(srcFile.extension)
            val relPath = "${Environment.DIRECTORY_MUSIC}/$PUBLIC_SUBDIR/"
            // Hapus entri lama dengan nama sama bila ada agar tidak membuat duplikat "(1)"
            resolver.delete(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                "${MediaStore.MediaColumns.RELATIVE_PATH}=? AND ${MediaStore.MediaColumns.DISPLAY_NAME}=?",
                arrayOf(relPath, srcFile.name),
            )
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, srcFile.name)
                put(MediaStore.MediaColumns.MIME_TYPE, mime)
                put(MediaStore.MediaColumns.RELATIVE_PATH, relPath)
                if (track.title.isNotBlank()) put(MediaStore.Audio.Media.TITLE, track.title)
                if (track.artist.isNotBlank()) put(MediaStore.Audio.Media.ARTIST, track.artist)
                if (track.album.isNotBlank()) put(MediaStore.Audio.Media.ALBUM, track.album)
                put(MediaStore.Audio.Media.IS_MUSIC, 1)
                put(MediaStore.MediaColumns.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, values) ?: return null
            resolver.openOutputStream(uri)?.use { out ->
                srcFile.inputStream().use { inp -> inp.copyTo(out) }
            } ?: return null

            val doneValues = ContentValues().apply {
                put(MediaStore.MediaColumns.IS_PENDING, 0)
            }
            resolver.update(uri, doneValues, null, null)

            // Resolve path fisik pada penyimpanan eksternal untuk dipakai langsung oleh Rust decoder
            var resolvedPath: String? = null
            resolver.query(uri, arrayOf(MediaStore.MediaColumns.DATA), null, null, null)?.use { cur ->
                if (cur.moveToFirst()) {
                    resolvedPath = cur.getString(0)
                }
            }
            val finalPath = resolvedPath?.takeIf { File(it).isFile && File(it).canRead() }
                ?: "/storage/emulated/0/Music/$PUBLIC_SUBDIR/${srcFile.name}".takeIf { File(it).isFile && File(it).canRead() }
            if (finalPath != null) {
                srcFile.delete()
            }
            finalPath
        } catch (_: Throwable) {
            null
        }
    }

    fun deletePublicMusicEntry(context: Context, localPath: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
        val name = File(localPath).name
        if (name.isBlank() || !localPath.contains("/Music/$PUBLIC_SUBDIR/")) return
        try {
            context.contentResolver.delete(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                "${MediaStore.MediaColumns.RELATIVE_PATH}=? AND ${MediaStore.MediaColumns.DISPLAY_NAME}=?",
                arrayOf("${Environment.DIRECTORY_MUSIC}/$PUBLIC_SUBDIR/", name),
            )
        } catch (_: Throwable) {
        }
    }

    private fun mimeForExtension(ext: String): String = when (ext.lowercase()) {
        "flac" -> "audio/flac"
        "m4a", "mp4", "alac", "aac" -> "audio/mp4"
        "mp3" -> "audio/mpeg"
        "opus", "ogg" -> "audio/ogg"
        "wav" -> "audio/wav"
        else -> "audio/flac"
    }
}
