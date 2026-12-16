package id.banksal.player.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.os.Build
import android.widget.RemoteViews
import id.banksal.player.MainActivity
import id.banksal.player.R
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.service.BanksalPlaybackService

/**
 * Android Home Screen Widget responsif (4×1 & 4×2) yang tersinkron langsung
 * dengan `BanksalPlaybackService`, mendukung tema Gelap & Terang otomatis,
 * badge Bit-Perfect / Hi-Res, cover album, dan tombol kontrol cepat.
 */
class BanksalPlayerWidget : AppWidgetProvider() {

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        updateAll(context, state = null, coverBitmap = null)
    }

    companion object {
        fun updateAll(
            context: Context,
            state: PlayerStatePayload?,
            coverBitmap: Bitmap?,
        ) {
            val mgr = AppWidgetManager.getInstance(context) ?: return
            val ids = mgr.getAppWidgetIds(ComponentName(context, BanksalPlayerWidget::class.java))
            if (ids.isEmpty()) return

            val views = buildViews(context, state, coverBitmap)
            for (id in ids) {
                mgr.updateAppWidget(id, views)
            }
        }

        private fun buildViews(
            context: Context,
            state: PlayerStatePayload?,
            coverBitmap: Bitmap?,
        ): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_banksal_player)
            val track = state?.currentTrack
            val snap = state?.snapshot
            val isPlaying = snap?.isPlaying == true || snap?.isLoading == true

            val title = track?.title?.ifBlank { "BANKSAL Player" } ?: "BANKSAL Player"
            val artist = track?.artist?.ifBlank { "Siap memutar lossless" } ?: "Siap memutar lossless"
            val badge = when {
                snap?.bitPerfectActive == true && state.isHires -> "Hi-Res · Bit-Perfect"
                snap?.bitPerfectActive == true -> "Lossless · Bit-Perfect"
                state?.isHires == true -> "Hi-Res Lossless"
                track != null -> state.qualityLabel.ifBlank { "Lossless" }
                else -> "BANKSAL Lossless"
            }

            views.setTextViewText(R.id.widget_title, title)
            views.setTextViewText(R.id.widget_artist, artist)
            views.setTextViewText(R.id.widget_badge, badge)
            views.setImageViewResource(
                R.id.widget_btn_play,
                if (isPlaying) R.drawable.ic_media_pause else R.drawable.ic_media_play,
            )

            if (coverBitmap != null) {
                views.setImageViewBitmap(R.id.widget_cover, roundCorners(coverBitmap, 26f))
            } else {
                views.setImageViewResource(R.id.widget_cover, R.drawable.ic_banksal)
            }

            // Tap sampul / judul -> buka langsung Now Playing
            val openIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_NEW_TASK
                putExtra(MainActivity.EXTRA_OPEN_NOW_PLAYING, track != null)
            }
            val piFlags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            val openPi = PendingIntent.getActivity(context, 300, openIntent, piFlags)
            views.setOnClickPendingIntent(R.id.widget_cover, openPi)
            views.setOnClickPendingIntent(R.id.widget_info_area, openPi)

            // Tombol kontrol cepat langsung ke BanksalPlaybackService (bekerja walau app di latar belakang)
            views.setOnClickPendingIntent(
                R.id.widget_btn_prev,
                serviceActionPi(context, BanksalPlaybackService.CMD_PREV, 301, piFlags),
            )
            views.setOnClickPendingIntent(
                R.id.widget_btn_play,
                serviceActionPi(
                    context,
                    if (isPlaying) BanksalPlaybackService.CMD_PAUSE else BanksalPlaybackService.CMD_PLAY,
                    302,
                    piFlags,
                ),
            )
            views.setOnClickPendingIntent(
                R.id.widget_btn_next,
                serviceActionPi(context, BanksalPlaybackService.CMD_NEXT, 303, piFlags),
            )

            return views
        }

        private fun serviceActionPi(
            context: Context,
            cmd: Int,
            reqCode: Int,
            flags: Int,
        ): PendingIntent {
            val intent = Intent(context, BanksalPlaybackService::class.java).apply {
                putExtra("cmd", cmd)
            }
            return if (Build.VERSION.SDK_INT >= 26) {
                PendingIntent.getForegroundService(context, reqCode, intent, flags)
            } else {
                PendingIntent.getService(context, reqCode, intent, flags)
            }
        }

        private fun roundCorners(src: Bitmap, radiusPx: Float): Bitmap {
            val size = minOf(src.width, src.height).coerceAtLeast(1)
            val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(out)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG)
            val rect = RectF(0f, 0f, size.toFloat(), size.toFloat())
            canvas.drawRoundRect(rect, radiusPx, radiusPx, paint)
            paint.xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC_IN)
            val xOff = (src.width - size) / 2
            val yOff = (src.height - size) / 2
            canvas.drawBitmap(
                src,
                android.graphics.Rect(xOff, yOff, xOff + size, yOff + size),
                android.graphics.Rect(0, 0, size, size),
                paint,
            )
            return out
        }
    }
}
