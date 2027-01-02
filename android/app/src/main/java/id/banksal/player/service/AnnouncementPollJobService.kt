package id.banksal.player.service

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import id.banksal.player.MainActivity
import id.banksal.player.R
import id.banksal.player.core.AnnouncementDto
import id.banksal.player.core.BanksalNativeBridge
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Battery-friendly periodic background check for server announcements using
 * Android's built-in JobScheduler (no Google Firebase/FCM dependency required).
 */
class AnnouncementPollJobService : JobService() {
    private val executor = Executors.newSingleThreadExecutor()
    @Volatile private var activeTask: Future<*>? = null
    @Volatile private var activeStopFlag: AtomicBoolean? = null

    override fun onStartJob(params: JobParameters?): Boolean {
        val stopFlag = AtomicBoolean(false)
        activeStopFlag = stopFlag
        activeTask?.cancel(true)
        activeTask = executor.submit {
            try {
                if (!stopFlag.get()) {
                    pollAndNotify(applicationContext)
                }
            } finally {
                if (!stopFlag.get()) {
                    jobFinished(params, false)
                }
            }
        }
        return true
    }

    override fun onStopJob(params: JobParameters?): Boolean {
        activeStopFlag?.set(true)
        activeTask?.cancel(true)
        activeTask = null
        return true
    }

    override fun onDestroy() {
        activeStopFlag?.set(true)
        activeTask?.cancel(true)
        executor.shutdownNow()
        super.onDestroy()
    }

    companion object {
        private const val JOB_ID = 44019
        const val CHANNEL_ID = "announcements"
        const val EXTRA_OPEN_ANNOUNCEMENTS = "open_announcements"
        private const val PERIOD_MS = 30L * 60L * 1000L

        fun schedule(context: Context) {
            val scheduler = context.getSystemService(JobScheduler::class.java) ?: return
            val existing = scheduler.getPendingJob(JOB_ID)
            if (existing != null) return
            val info = JobInfo.Builder(
                JOB_ID,
                ComponentName(context, AnnouncementPollJobService::class.java),
            )
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPeriodic(PERIOD_MS)
                .setPersisted(false)
                .build()
            scheduler.schedule(info)
        }

        fun ensureChannel(context: Context) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
            val nm = context.getSystemService(NotificationManager::class.java) ?: return
            val existing = nm.getNotificationChannel(CHANNEL_ID)
            if (existing != null) return
            val ch = NotificationChannel(
                CHANNEL_ID,
                "Server Announcements",
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply {
                description = "Maintenance, migration, and important server notices"
            }
            nm.createNotificationChannel(ch)
        }

        private fun canPostToChannel(context: Context): Boolean {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val granted = ContextCompat.checkSelfPermission(
                    context,
                    Manifest.permission.POST_NOTIFICATIONS,
                ) == PackageManager.PERMISSION_GRANTED
                if (!granted) return false
            }
            val nmCompat = NotificationManagerCompat.from(context)
            if (!nmCompat.areNotificationsEnabled()) return false
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val nm = context.getSystemService(NotificationManager::class.java) ?: return false
                val ch = nm.getNotificationChannel(CHANNEL_ID)
                if (ch != null && ch.importance == NotificationManager.IMPORTANCE_NONE) {
                    return false
                }
            }
            return true
        }

        fun pollAndNotify(context: Context) {
            ensureChannel(context)
            if (!canPostToChannel(context)) return

            val init = BanksalNativeBridge.init(context).getOrNull() ?: return
            val acct = init.account ?: return
            if (!init.settings.announcementNotificationsEnabled) return
            val en = init.settings.language.equals("en", ignoreCase = true)
            val resp = BanksalNativeBridge.listAnnouncements("android").getOrNull() ?: return

            resp.announcements.forEach { ann ->
                if (ann.isRead || ann.isDismissed) return@forEach
                val already = BanksalNativeBridge
                    .hasNotifiedAnnouncement(acct.id, ann.id, ann.updatedAt)
                    .getOrDefault(false)
                if (!already && showNotification(context, ann, en)) {
                    BanksalNativeBridge.markAnnouncementNotified(acct.id, ann.id, ann.updatedAt)
                }
            }
        }

        private fun showNotification(context: Context, ann: AnnouncementDto, en: Boolean): Boolean {
            val intent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(EXTRA_OPEN_ANNOUNCEMENTS, true)
            }
            val pi = PendingIntent.getActivity(
                context,
                (ann.id % Int.MAX_VALUE).toInt(),
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val title = ann.localizedTitle(en)
            val body = ann.localizedBody(en)
            val notif = NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_banksal)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(NotificationCompat.BigTextStyle().bigText(body))
                .setPriority(
                    if (ann.severity == "critical") {
                        NotificationCompat.PRIORITY_HIGH
                    } else {
                        NotificationCompat.PRIORITY_DEFAULT
                    },
                )
                .setAutoCancel(true)
                .setContentIntent(pi)
                .build()
            return runCatching {
                NotificationManagerCompat.from(context)
                    .notify((ann.id % Int.MAX_VALUE).toInt(), notif)
            }.isSuccess
        }
    }
}
