package id.banksal.player.service

import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import id.banksal.player.R
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.PlayerStatePayload
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Android Quick Settings Tile (`Play/Pause` + label status *Bit-Perfect / DAC*)
 * yang dapat diakses langsung dari panel notifikasi Android di layar mana pun.
 */
class BanksalQuickTileService : TileService() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onStartListening() {
        super.onStartListening()
        refreshTile()
    }

    override fun onClick() {
        super.onClick()
        scope.launch {
            runCatching { BanksalNativeBridge.init(applicationContext) }
            val current = BanksalNativeBridge.getPlayerState().getOrNull()
            val isPlaying = current?.snapshot?.isPlaying == true || current?.snapshot?.isLoading == true
            val cmd = if (isPlaying) {
                BanksalNativeBridge.pause()
                BanksalPlaybackService.CMD_PAUSE
            } else {
                BanksalNativeBridge.resume()
                BanksalPlaybackService.CMD_PLAY
            }
            val intent = Intent(applicationContext, BanksalPlaybackService::class.java).apply {
                putExtra("cmd", cmd)
            }
            try {
                if (Build.VERSION.SDK_INT >= 26) {
                    applicationContext.startForegroundService(intent)
                } else {
                    applicationContext.startService(intent)
                }
            } catch (_: Throwable) {
                BanksalPlaybackService.sync(applicationContext, forceStart = false)
            }
            val updated = BanksalNativeBridge.getPlayerState().getOrNull()
            applyStateToTile(updated)
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun refreshTile() {
        scope.launch {
            runCatching { BanksalNativeBridge.init(applicationContext) }
            val state = BanksalNativeBridge.getPlayerState().getOrNull()
            applyStateToTile(state)
        }
    }

    private fun applyStateToTile(state: PlayerStatePayload?) {
        val tile = qsTile ?: return
        val track = state?.currentTrack
        val snap = state?.snapshot
        val isPlaying = snap?.isPlaying == true || snap?.isLoading == true

        tile.state = when {
            isPlaying -> Tile.STATE_ACTIVE
            track != null -> Tile.STATE_INACTIVE
            else -> Tile.STATE_INACTIVE
        }
        tile.label = track?.title?.takeIf { it.isNotBlank() } ?: "BANKSAL"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = when {
                snap?.bitPerfectActive == true && snap.directExclusiveActive -> "Bit-Perfect · USB DAC"
                snap?.bitPerfectActive == true -> "Bit-Perfect"
                isPlaying -> state.qualityLabel.ifBlank { "Lossless" }
                track != null -> "Dijeda"
                else -> "Siap memutar"
            }
        }
        tile.icon = Icon.createWithResource(
            this,
            if (isPlaying) R.drawable.ic_media_pause else R.drawable.ic_media_play,
        )
        tile.updateTile()
    }
}
