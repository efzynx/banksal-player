package id.banksal.player.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Binder
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.support.v4.media.MediaDescriptionCompat
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.core.app.NotificationCompat
import androidx.media.VolumeProviderCompat
import androidx.media.app.NotificationCompat.MediaStyle
import androidx.media.session.MediaButtonReceiver
import kotlin.math.roundToInt
import id.banksal.player.MainActivity
import id.banksal.player.R
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.core.UsbDacHotplugManager
import id.banksal.player.widget.BanksalPlayerWidget
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * Foreground MediaPlayback Service (Kotlin native + MediaSessionCompat).
 *
 * - Menjaga pemutaran Rust tetap aktif saat layar mati / aplikasi diminimize (WakeLock + FGS).
 * - Menampilkan notifikasi MediaStyle dengan cover album asli, judul, artis, album, dan tombol kontrol cepat.
 * - `onTaskRemoved` & `AUDIOFOCUS_LOSS` melepas USB DAC secara sinkron (`USBDEVFS_CONNECT` + `USBDEVFS_RESET`)
 *   agar aplikasi lain langsung berbunyi tanpa perlu cabut kabel USB DAC.
 */
class BanksalPlaybackService : Service() {

    companion object {
        private const val CHANNEL_ID = "banksal_media_playback"
        private const val NOTIFICATION_ID = 4201
        private const val ACTION_MEDIA_CONTROL = "id.banksal.player.ACTION_MEDIA_CONTROL"
        private const val EXTRA_CMD = "cmd"

        const val CMD_SYNC = 0
        const val CMD_PLAY = 1
        const val CMD_PAUSE = 2
        const val CMD_PREV = 3
        const val CMD_NEXT = 4
        const val CMD_STOP = 5

        @Volatile
        private var instance: BanksalPlaybackService? = null

        fun sync(context: Context, forceStart: Boolean = false) {
            val inst = instance
            if (inst != null) {
                inst.triggerImmediateSync()
                return
            }
            if (!forceStart) return
            val appCtx = context.applicationContext
            val intent = Intent(appCtx, BanksalPlaybackService::class.java).apply {
                putExtra(EXTRA_CMD, CMD_SYNC)
            }
            try {
                if (Build.VERSION.SDK_INT >= 26) {
                    appCtx.startForegroundService(intent)
                } else {
                    appCtx.startService(intent)
                }
            } catch (_: Throwable) {
            }
        }

        fun stop(context: Context) {
            val inst = instance
            if (inst != null) {
                inst.shutdownSelf()
            } else {
                try {
                    context.applicationContext.stopService(
                        Intent(context.applicationContext, BanksalPlaybackService::class.java)
                    )
                } catch (_: Throwable) {
                }
            }
        }
    }

    private val taskBinder = Binder()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var pollJob: Job? = null

    private lateinit var mediaSession: MediaSessionCompat
    private var audioManager: AudioManager? = null
    private var audioFocusRequest: AudioFocusRequest? = null
    private var wakeLock: PowerManager.WakeLock? = null

    private var hasAudioFocus = false
    private var pausedByTransientFocus = false
    private var inForeground = false
    private var receiversRegistered = false

    private var lastCoverPath: String? = null
    private var cachedCoverBitmap: Bitmap? = null
    private var usingRemoteUsbVolume = false
    private var usbVolumeProvider: VolumeProviderCompat? = null
    @Volatile
    private var lastKnownVolumePct = 50

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                runAction(CMD_PAUSE)
            }
        }
    }

    private val controlReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != ACTION_MEDIA_CONTROL) return
            val cmd = intent.getIntExtra(EXTRA_CMD, CMD_SYNC)
            runAction(cmd)
        }
    }

    private val usbDetachReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != UsbManager.ACTION_USB_DEVICE_DETACHED) return
            @Suppress("DEPRECATION")
            val dev = if (Build.VERSION.SDK_INT >= 33) {
                intent.getParcelableExtra(UsbManager.EXTRA_DEVICE, UsbDevice::class.java)
            } else {
                intent.getParcelableExtra(UsbManager.EXTRA_DEVICE)
            }
            if (!UsbDacHotplugManager.isUacAudioDevice(dev)) return
            scope.launch(Dispatchers.IO) {
                val st = BanksalNativeBridge.usbDacDetached().getOrNull()
                if (st != null) {
                    scope.launch(Dispatchers.Main) { applyState(st) }
                }
            }
        }
    }

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> {
                hasAudioFocus = false
                pausedByTransientFocus = false
                scope.launch(Dispatchers.IO) {
                    val state = BanksalNativeBridge.focusLossRelease().getOrNull()
                    scope.launch(Dispatchers.Main) {
                        if (state != null) applyState(state)
                    }
                }
            }

            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                val playing = BanksalNativeBridge.getPlayerState().getOrNull()?.snapshot?.isPlaying == true
                if (playing) {
                    pausedByTransientFocus = true
                    runAction(CMD_PAUSE)
                }
            }

            AudioManager.AUDIOFOCUS_GAIN -> {
                hasAudioFocus = true
                if (pausedByTransientFocus) {
                    pausedByTransientFocus = false
                    runAction(CMD_PLAY)
                }
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        instance = this
        createNotificationChannel()

        audioManager = getSystemService(Context.AUDIO_SERVICE) as? AudioManager
        val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
        wakeLock = pm?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "banksal:AudioPlayback")?.apply {
            setReferenceCounted(false)
        }

        val mediaBtnIntent = Intent(Intent.ACTION_MEDIA_BUTTON).apply {
            setClass(this@BanksalPlaybackService, MediaButtonReceiver::class.java)
        }
        val mediaBtnPi = PendingIntent.getBroadcast(
            this,
            199,
            mediaBtnIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        mediaSession = MediaSessionCompat(this, "BanksalMediaSession").apply {
            setMediaButtonReceiver(mediaBtnPi)
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() = runAction(CMD_PLAY)
                override fun onPause() = runAction(CMD_PAUSE)
                override fun onSkipToPrevious() = runAction(CMD_PREV)
                override fun onSkipToNext() = runAction(CMD_NEXT)
                override fun onStop() = runAction(CMD_STOP)
                override fun onSeekTo(pos: Long) {
                    scope.launch(Dispatchers.IO) {
                        val st = BanksalNativeBridge.seekMs(pos.coerceAtLeast(0L)).getOrNull()
                        scope.launch(Dispatchers.Main) {
                            if (st != null) applyState(st)
                        }
                    }
                }
                override fun onSkipToQueueItem(id: Long) {
                    scope.launch(Dispatchers.IO) {
                        val st = BanksalNativeBridge.playQueueIndex(id.toInt()).getOrNull()
                        scope.launch(Dispatchers.Main) {
                            if (st != null) applyState(st)
                        }
                    }
                }
            })
            isActive = true
        }

        val noisyFilter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        val controlFilter = IntentFilter(ACTION_MEDIA_CONTROL)
        val usbDetachFilter = IntentFilter(UsbManager.ACTION_USB_DEVICE_DETACHED)
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(noisyReceiver, noisyFilter, Context.RECEIVER_NOT_EXPORTED)
                registerReceiver(controlReceiver, controlFilter, Context.RECEIVER_NOT_EXPORTED)
                registerReceiver(usbDetachReceiver, usbDetachFilter, Context.RECEIVER_EXPORTED)
            } else {
                registerReceiver(noisyReceiver, noisyFilter)
                registerReceiver(controlReceiver, controlFilter)
                registerReceiver(usbDetachReceiver, usbDetachFilter)
            }
            receiversRegistered = true
        } catch (_: Throwable) {
        }

        startBackgroundPoll()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Pastikan Rust core sudah terinisialisasi walau service dibangunkan OS dari layar kunci setelah lama idle.
        BanksalNativeBridge.init(applicationContext)

        if (intent?.action == Intent.ACTION_MEDIA_BUTTON) {
            MediaButtonReceiver.handleIntent(mediaSession, intent)
        }

        val cmd = intent?.getIntExtra(EXTRA_CMD, CMD_SYNC) ?: CMD_SYNC

        // Android 8–15 mewajibkan `startForeground()` dipanggil segera setelah `startForegroundService()`,
        // apapun status audio saat ini (termasuk ketika DAC sedang direkonfigurasi / jeda / stop).
        val state = BanksalNativeBridge.getPlayerState().getOrNull()
        if (!inForeground) {
            val track = state?.currentTrack
            val initialNotif = buildNotification(
                title = track?.title?.ifBlank { "BANKSAL Player" } ?: "BANKSAL Player",
                artist = track?.artist ?: "Siap memutar lossless",
                album = track?.album ?: "",
                playing = state?.snapshot?.isPlaying == true || state?.snapshot?.isLoading == true,
            )
            promoteForeground(initialNotif)
        }

        if (cmd == CMD_STOP) {
            runAction(CMD_STOP)
            return START_NOT_STICKY
        }

        if (state != null) {
            applyState(state)
        }
        if (cmd != CMD_SYNC) {
            runAction(cmd)
        }
        return START_NOT_STICKY
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Saat aplikasi ditutup / dibersihkan dari Recent Apps, hentikan polling & musik
        // lalu lepaskan USB DAC secara sinkron ala BitChord agar mode Shared langsung pulih.
        pollJob?.cancel()
        pollJob = null
        try {
            val shouldEject = BanksalNativeBridge.getSettings().getOrNull()?.autoEjectDacOnClose ?: true
            if (shouldEject) {
                BanksalNativeBridge.ejectUsbDac()
            } else {
                BanksalNativeBridge.stopAndRelease()
            }
        } catch (_: Throwable) {
            try {
                BanksalNativeBridge.stopAndRelease()
            } catch (_: Throwable) {
            }
        }
        shutdownSelf()
        super.onTaskRemoved(rootIntent)
    }

    override fun onBind(intent: Intent?): IBinder = taskBinder

    override fun onDestroy() {
        pollJob?.cancel()
        releaseWakeLock()
        abandonAudioFocus()
        if (receiversRegistered) {
            try {
                unregisterReceiver(noisyReceiver)
                unregisterReceiver(controlReceiver)
                unregisterReceiver(usbDetachReceiver)
            } catch (_: Throwable) {
            }
            receiversRegistered = false
        }
        mediaSession.isActive = false
        mediaSession.release()
        scope.cancel()
        if (instance === this) {
            instance = null
        }
        super.onDestroy()
    }

    private fun startBackgroundPoll() {
        pollJob?.cancel()
        pollJob = scope.launch(Dispatchers.IO) {
            while (isActive) {
                val st = BanksalNativeBridge.getPlayerState().getOrNull()
                if (st != null && st.currentTrack != null) {
                    // Pastikan cover untuk track aktif sudah diunduh bila belum di cache
                    val hash = st.currentTrack.coverHash
                    if (hash.isNotEmpty() && st.currentCoverPath.isNullOrEmpty()) {
                        BanksalNativeBridge.fetchCoverPath(hash)
                    }
                    scope.launch(Dispatchers.Main) {
                        applyState(st)
                    }
                }
                delay(1200)
            }
        }
    }

    private fun triggerImmediateSync() {
        scope.launch(Dispatchers.IO) {
            val st = BanksalNativeBridge.getPlayerState().getOrNull()
            if (st != null) {
                scope.launch(Dispatchers.Main) {
                    applyState(st)
                }
            }
        }
    }

    private fun runAction(cmd: Int) {
        if (cmd == CMD_STOP) {
            scope.launch(Dispatchers.IO) {
                BanksalNativeBridge.stopAndRelease()
                scope.launch(Dispatchers.Main) { shutdownSelf() }
            }
            return
        }
        scope.launch(Dispatchers.IO) {
            val st = when (cmd) {
                CMD_PLAY -> {
                    pausedByTransientFocus = false
                    BanksalNativeBridge.resume().getOrNull()
                }
                CMD_PAUSE -> {
                    pausedByTransientFocus = false
                    BanksalNativeBridge.pause().getOrNull()
                }
                CMD_PREV -> BanksalNativeBridge.prev().getOrNull()
                CMD_NEXT -> BanksalNativeBridge.next().getOrNull()
                else -> BanksalNativeBridge.getPlayerState().getOrNull()
            }
            if (st != null) {
                scope.launch(Dispatchers.Main) { applyState(st) }
            }
        }
    }

    private fun applyState(state: PlayerStatePayload) {
        val track = state.currentTrack ?: return
        val playing = state.snapshot.isPlaying || state.snapshot.isLoading
        val durMs = maxOf(state.snapshot.durationMs, track.durationMs.coerceAtLeast(0L))
        val posMs = state.snapshot.positionMs.coerceAtLeast(0L)

        if (playing) {
            acquireWakeLock()
            requestAudioFocus()
        } else {
            releaseWakeLock()
        }

        // Muat & cache bitmap cover album hanya saat path berubah
        val coverPath = state.currentCoverPath
        if (coverPath != lastCoverPath) {
            lastCoverPath = coverPath
            cachedCoverBitmap = if (!coverPath.isNullOrBlank()) {
                decodeCoverBitmap(coverPath)
            } else {
                null
            }
        }

        val metadata = MediaMetadataCompat.Builder()
            .putString(MediaMetadataCompat.METADATA_KEY_TITLE, track.title.ifBlank { "BANKSAL Player" })
            .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, track.artist)
            .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, track.album)
            .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, durMs)
            .apply {
                cachedCoverBitmap?.let { bmp ->
                    putBitmap(MediaMetadataCompat.METADATA_KEY_ALBUM_ART, bmp)
                    putBitmap(MediaMetadataCompat.METADATA_KEY_ART, bmp)
                    putBitmap(MediaMetadataCompat.METADATA_KEY_DISPLAY_ICON, bmp)
                }
            }
            .build()
        mediaSession.setMetadata(metadata)

        val queueItems = state.queue.mapIndexed { idx, t ->
            val desc = MediaDescriptionCompat.Builder()
                .setMediaId(t.id)
                .setTitle(t.title.ifBlank { "BANKSAL Player" })
                .setSubtitle(t.artist)
                .setDescription(t.album)
                .build()
            MediaSessionCompat.QueueItem(desc, idx.toLong())
        }
        mediaSession.setQueue(queueItems)

        val actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
            PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
            PlaybackStateCompat.ACTION_SEEK_TO or
            PlaybackStateCompat.ACTION_STOP

        val pbState = if (playing) PlaybackStateCompat.STATE_PLAYING else PlaybackStateCompat.STATE_PAUSED
        val pb = PlaybackStateCompat.Builder()
            .setActions(actions)
            .setState(pbState, posMs, if (playing) 1.0f else 0.0f)
            .build()
        mediaSession.setPlaybackState(pb)

        syncUsbRemoteVolumeProvider(state)
        BanksalPlayerWidget.updateAll(this, state, cachedCoverBitmap)

        val notif = buildNotification(
            title = track.title.ifBlank { "BANKSAL Player" },
            artist = track.artist,
            album = track.album,
            playing = playing,
        )

        if (playing) {
            promoteForeground(notif)
        } else {
            if (inForeground) {
                try {
                    stopForeground(STOP_FOREGROUND_DETACH)
                } catch (_: Throwable) {
                }
                inForeground = false
            }
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            nm?.notify(NOTIFICATION_ID, notif)
        }
    }

    private fun syncUsbRemoteVolumeProvider(state: PlayerStatePayload) {
        val snap = state.snapshot
        val volumeLocked = snap.volumeStatus.contains("Terkunci 100%", ignoreCase = true) ||
            snap.volumeStatus.contains("Fixed 100%", ignoreCase = true)
        val shouldUseRemote = snap.directExclusiveActive && !volumeLocked
        val curPct = (if (state.muted) 0f else state.volume).coerceIn(0f, 1f).let { (it * 100f).roundToInt() }
        lastKnownVolumePct = curPct

        if (shouldUseRemote) {
            if (!usingRemoteUsbVolume || usbVolumeProvider == null) {
                val provider = object : VolumeProviderCompat(VOLUME_CONTROL_ABSOLUTE, 100, curPct) {
                    override fun onAdjustVolume(direction: Int) {
                        val delta = when {
                            direction > 0 -> 5
                            direction < 0 -> -5
                            else -> 0
                        }
                        if (delta == 0) return
                        val nextPct = (lastKnownVolumePct + delta).coerceIn(0, 100)
                        lastKnownVolumePct = nextPct
                        currentVolume = nextPct
                        scope.launch(Dispatchers.IO) {
                            BanksalNativeBridge.setVolume(nextPct / 100f)
                        }
                    }

                    override fun onSetVolumeTo(volume: Int) {
                        val nextPct = volume.coerceIn(0, 100)
                        lastKnownVolumePct = nextPct
                        currentVolume = nextPct
                        scope.launch(Dispatchers.IO) {
                            BanksalNativeBridge.setVolume(nextPct / 100f)
                        }
                    }
                }
                usbVolumeProvider = provider
                mediaSession.setPlaybackToRemote(provider)
                usingRemoteUsbVolume = true
            } else {
                usbVolumeProvider?.currentVolume = curPct
            }
        } else if (usingRemoteUsbVolume) {
            mediaSession.setPlaybackToLocal(AudioManager.STREAM_MUSIC)
            usbVolumeProvider = null
            usingRemoteUsbVolume = false
        }
    }

    private fun buildNotification(
        title: String,
        artist: String,
        album: String,
        playing: Boolean,
    ): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val piFlags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val contentPi = PendingIntent.getActivity(this, 100, openIntent, piFlags)

        fun actionPi(cmd: Int, reqCode: Int): PendingIntent {
            // Gunakan Service PendingIntent langsung (bukan dynamic BroadcastReceiver) agar tombol
            // Putar/Jeda/Next di layar kunci tetap hidup dan membangunkan service walau lama idle.
            val i = Intent(this, BanksalPlaybackService::class.java).apply {
                putExtra(EXTRA_CMD, cmd)
            }
            return if (Build.VERSION.SDK_INT >= 26) {
                PendingIntent.getForegroundService(this, reqCode, i, piFlags)
            } else {
                PendingIntent.getService(this, reqCode, i, piFlags)
            }
        }

        val english = isEnglishUi()
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_banksal)
            .setContentTitle(title)
            .setContentText(artist)
            .setSubText(album.ifBlank { null })
            .setLargeIcon(cachedCoverBitmap)
            .setContentIntent(contentPi)
            .setOngoing(playing)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setCategory(NotificationCompat.CATEGORY_TRANSPORT)
            .addAction(
                R.drawable.ic_media_prev,
                if (english) "Previous" else "Sebelumnya",
                actionPi(CMD_PREV, 101),
            )
            .addAction(
                if (playing) R.drawable.ic_media_pause else R.drawable.ic_media_play,
                if (playing) {
                    if (english) "Pause" else "Jeda"
                } else {
                    if (english) "Play" else "Putar"
                },
                actionPi(if (playing) CMD_PAUSE else CMD_PLAY, 102),
            )
            .addAction(
                R.drawable.ic_media_next,
                if (english) "Next" else "Berikutnya",
                actionPi(CMD_NEXT, 103),
            )
            .addAction(
                R.drawable.ic_media_close,
                if (english) "Stop" else "Hentikan",
                actionPi(CMD_STOP, 104),
            )
            .setStyle(
                MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )

        return builder.build()
    }

    private fun isEnglishUi(): Boolean {
        val lang = BanksalNativeBridge.getSettings().getOrNull()?.language?.trim()?.lowercase().orEmpty()
        return when (lang) {
            "en", "english" -> true
            "id", "indonesian", "indonesia" -> false
            else -> java.util.Locale.getDefault().language == "en"
        }
    }

    private fun promoteForeground(notification: Notification) {
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            inForeground = true
        } catch (_: Throwable) {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            nm?.notify(NOTIFICATION_ID, notification)
        }
    }

    private fun shutdownSelf() {
        pollJob?.cancel()
        pollJob = null
        releaseWakeLock()
        abandonAudioFocus()
        mediaSession.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setState(PlaybackStateCompat.STATE_STOPPED, 0L, 0f)
                .build()
        )
        mediaSession.isActive = false
        try {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (_: Throwable) {
        }
        inForeground = false
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
        nm?.cancel(NOTIFICATION_ID)
        BanksalPlayerWidget.updateAll(this, null, null)
        stopSelf()
    }

    private fun decodeCoverBitmap(path: String): Bitmap? = try {
        val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, opts)
        var sample = 1
        val maxDim = maxOf(opts.outWidth, opts.outHeight)
        while (maxDim / sample > 512) sample *= 2
        val decodeOpts = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        BitmapFactory.decodeFile(path, decodeOpts)
    } catch (_: Throwable) {
        null
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT < 26) return
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        val ch = NotificationChannel(
            CHANNEL_ID,
            "Pemutaran Musik BANKSAL",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Kontrol pemutaran audio latar belakang dan layar kunci"
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        nm.createNotificationChannel(ch)
    }

    private fun acquireWakeLock() {
        val wl = wakeLock ?: return
        if (!wl.isHeld) {
            try {
                wl.acquire(6L * 60L * 60L * 1000L)
            } catch (_: Throwable) {
            }
        }
    }

    private fun releaseWakeLock() {
        val wl = wakeLock ?: return
        if (wl.isHeld) {
            try {
                wl.release()
            } catch (_: Throwable) {
            }
        }
    }

    private fun requestAudioFocus() {
        if (hasAudioFocus) return
        val am = audioManager ?: return
        if (Build.VERSION.SDK_INT >= 26) {
            if (audioFocusRequest == null) {
                val attrs = AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
                audioFocusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(attrs)
                    .setAcceptsDelayedFocusGain(true)
                    .setOnAudioFocusChangeListener(focusListener)
                    .build()
            }
            val res = am.requestAudioFocus(audioFocusRequest!!)
            hasAudioFocus = res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        }
    }

    private fun abandonAudioFocus() {
        if (!hasAudioFocus) return
        val am = audioManager ?: return
        if (Build.VERSION.SDK_INT >= 26) {
            audioFocusRequest?.let { am.abandonAudioFocusRequest(it) }
        }
        hasAudioFocus = false
    }
}
