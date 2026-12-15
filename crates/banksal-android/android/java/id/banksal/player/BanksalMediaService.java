package id.banksal.player;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;

/**
 * Foreground MediaPlayback Service untuk BANKSAL Player (Android API 26+).
 *
 * Fitur utama:
 * - Menjaga mesin audio Rust tetap aktif di latar belakang & layar terkunci (WakeLock + FGS).
 * - Notifikasi MediaStyle + MediaSession OS (cover, judul, artis, album, tombol kontrol cepat & seek).
 * - Dynamic BroadcastReceiver untuk tombol notifikasi agar bebas dari pembatasan background-service Android 11–15.
 * - `onTaskRemoved` & `AUDIOFOCUS_LOSS` melepas USB DAC secara bersih agar aplikasi lain langsung berbunyi.
 * - Helper izin penyimpanan lokal (`READ_MEDIA_AUDIO` / `READ_EXTERNAL_STORAGE`) dan deteksi tema gelap sistem.
 */
public class BanksalMediaService extends Service {
    private static final String CHANNEL_ID = "banksal_media_playback";
    private static final int NOTIFICATION_ID = 4201;

    private static final String ACTION_MEDIA_BROADCAST = "id.banksal.player.MEDIA_ACTION";
    private static final String EXTRA_CMD = "banksal_media_cmd";

    private static final int CMD_REFRESH = 0;
    public static final int ACTION_PLAY = 1;
    public static final int ACTION_PAUSE = 2;
    public static final int ACTION_PREV = 3;
    public static final int ACTION_NEXT = 4;
    public static final int ACTION_STOP = 5;
    public static final int ACTION_SEEK = 6;
    public static final int ACTION_TASK_REMOVED = 7;
    public static final int ACTION_FOCUS_LOSS_RELEASE = 8;

    private static volatile BanksalMediaService sInstance = null;
    private static volatile String sTitle = "BANKSAL Player";
    private static volatile String sArtist = "";
    private static volatile String sAlbum = "";
    private static volatile boolean sPlaying = false;
    private static volatile long sPosMs = 0;
    private static volatile long sDurMs = 0;
    private static volatile String sCoverKey = "";
    private static volatile Bitmap sCoverBitmap = null;
    private static volatile boolean sPausedByFocusLoss = false;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private MediaSession mediaSession;
    private PowerManager.WakeLock wakeLock;
    private AudioManager audioManager;
    private AudioFocusRequest audioFocusRequest;
    private boolean hasAudioFocus = false;
    private boolean noisyReceiverRegistered = false;
    private boolean actionReceiverRegistered = false;
    private boolean inForeground = false;

    private final BroadcastReceiver noisyReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction()) && sPlaying) {
                sPlaying = false;
                dispatchNativeAction(ACTION_PAUSE, 0);
                refreshAll();
            }
        }
    };

    private final BroadcastReceiver actionReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (intent == null || !ACTION_MEDIA_BROADCAST.equals(intent.getAction())) {
                return;
            }
            int cmd = intent.getIntExtra(EXTRA_CMD, CMD_REFRESH);
            handleCommand(cmd);
        }
    };

    private final AudioManager.OnAudioFocusChangeListener focusListener =
        new AudioManager.OnAudioFocusChangeListener() {
            @Override
            public void onAudioFocusChange(int focusChange) {
                if (focusChange == AudioManager.AUDIOFOCUS_LOSS) {
                    sPausedByFocusLoss = false;
                    hasAudioFocus = false;
                    sPlaying = false;
                    // Lepas USB DAC secara bersih agar aplikasi lain langsung mengeluarkan suara
                    dispatchNativeAction(ACTION_FOCUS_LOSS_RELEASE, 0);
                    refreshAll();
                } else if (focusChange == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                    if (sPlaying) {
                        sPausedByFocusLoss = true;
                        sPlaying = false;
                        dispatchNativeAction(ACTION_PAUSE, 0);
                        refreshAll();
                    }
                } else if (focusChange == AudioManager.AUDIOFOCUS_GAIN) {
                    hasAudioFocus = true;
                    if (sPausedByFocusLoss && !sPlaying) {
                        sPausedByFocusLoss = false;
                        sPlaying = true;
                        dispatchNativeAction(ACTION_PLAY, 0);
                        refreshAll();
                    }
                }
            }
        };

    // Didaftarkan langsung oleh Rust melalui JNI `RegisterNatives` agar tidak pernah kena UnsatisfiedLinkError.
    private static native void nativeOnMediaAction(int action, long seekMs);

    private static void dispatchNativeAction(int action, long seekMs) {
        try {
            nativeOnMediaAction(action, seekMs);
        } catch (UnsatisfiedLinkError ignored) {
            // Library Rust belum terpasang.
        }
    }

    /** Deteksi apakah sistem Android sedang berada pada mode gelap (untuk tema Otomatis). */
    public static boolean isSystemDarkMode(final Context ctx) {
        if (ctx == null) {
            return true;
        }
        int nightMode = ctx.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return nightMode == Configuration.UI_MODE_NIGHT_YES;
    }

    /** Cek apakah izin baca audio/penyimpanan lokal sudah diberikan. */
    public static boolean hasStoragePermission(final Context ctx) {
        if (ctx == null) {
            return false;
        }
        String perm = (Build.VERSION.SDK_INT >= 33)
            ? "android.permission.READ_MEDIA_AUDIO"
            : "android.permission.READ_EXTERNAL_STORAGE";
        return ctx.checkSelfPermission(perm) == PackageManager.PERMISSION_GRANTED;
    }

    /** Minta izin baca musik lokal (`READ_MEDIA_AUDIO` pada Android 13+, `READ_EXTERNAL_STORAGE` pada Android <= 12). */
    public static void requestStoragePermissionIfNeeded(final Context ctx) {
        if (!(ctx instanceof Activity)) {
            return;
        }
        if (hasStoragePermission(ctx)) {
            return;
        }
        final Activity act = (Activity) ctx;
        final String perm = (Build.VERSION.SDK_INT >= 33)
            ? "android.permission.READ_MEDIA_AUDIO"
            : "android.permission.READ_EXTERNAL_STORAGE";
        MAIN.post(new Runnable() {
            @Override
            public void run() {
                try {
                    act.requestPermissions(new String[]{perm}, 9043);
                } catch (Throwable ignored) {
                }
            }
        });
    }

    /** Minta izin notifikasi pada Android 13+. */
    public static void requestNotificationPermissionIfNeeded(final Context ctx) {
        if (Build.VERSION.SDK_INT < 33 || !(ctx instanceof Activity)) {
            return;
        }
        final Activity act = (Activity) ctx;
        if (act.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                == PackageManager.PERMISSION_GRANTED) {
            return;
        }
        MAIN.post(new Runnable() {
            @Override
            public void run() {
                try {
                    act.requestPermissions(
                        new String[]{"android.permission.POST_NOTIFICATIONS"},
                        9042
                    );
                } catch (Throwable ignored) {
                }
            }
        });
    }

    /** Dipanggil dari Rust via JNI setiap kali metadata/cover/status pemutaran berubah. */
    public static void startOrUpdate(
        final Context ctx,
        final String title,
        final String artist,
        final String album,
        final boolean playing,
        final long posMs,
        final long durMs,
        final String coverKey,
        final byte[] coverBytes
    ) {
        sTitle = (title != null && !title.isEmpty()) ? title : "BANKSAL Player";
        sArtist = (artist != null) ? artist : "";
        sAlbum = (album != null) ? album : "";
        sPlaying = playing;
        sPosMs = Math.max(0L, posMs);
        sDurMs = Math.max(0L, durMs);

        String safeKey = (coverKey != null) ? coverKey : "";
        if (safeKey.isEmpty()) {
            sCoverKey = "";
            sCoverBitmap = null;
        } else if (!safeKey.equals(sCoverKey) || (sCoverBitmap == null && coverBytes != null)) {
            sCoverKey = safeKey;
            if (coverBytes != null && coverBytes.length > 0) {
                try {
                    BitmapFactory.Options opts = new BitmapFactory.Options();
                    opts.inJustDecodeBounds = true;
                    BitmapFactory.decodeByteArray(coverBytes, 0, coverBytes.length, opts);
                    int sample = 1;
                    int maxDim = Math.max(opts.outWidth, opts.outHeight);
                    while (maxDim / sample > 512) {
                        sample *= 2;
                    }
                    BitmapFactory.Options decodeOpts = new BitmapFactory.Options();
                    decodeOpts.inSampleSize = sample;
                    decodeOpts.inPreferredConfig = Bitmap.Config.ARGB_8888;
                    Bitmap bmp = BitmapFactory.decodeByteArray(coverBytes, 0, coverBytes.length, decodeOpts);
                    if (bmp != null) {
                        sCoverBitmap = bmp;
                    }
                } catch (Throwable ignored) {
                }
            }
        }

        final BanksalMediaService inst = sInstance;
        if (inst != null) {
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    inst.refreshAll();
                }
            });
            return;
        }

        if (ctx == null || !playing) {
            return;
        }

        final Context appCtx = ctx.getApplicationContext();
        MAIN.post(new Runnable() {
            @Override
            public void run() {
                try {
                    Intent intent = new Intent(appCtx, BanksalMediaService.class);
                    intent.putExtra(EXTRA_CMD, CMD_REFRESH);
                    if (Build.VERSION.SDK_INT >= 26) {
                        appCtx.startForegroundService(intent);
                    } else {
                        appCtx.startService(intent);
                    }
                } catch (Throwable ignored) {
                }
            }
        });
    }

    /** Dipanggil dari Rust saat pemutaran dihentikan atau pengguna logout. */
    public static void stopService(final Context ctx) {
        sPlaying = false;
        sPausedByFocusLoss = false;
        final BanksalMediaService inst = sInstance;
        if (inst != null) {
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    inst.shutdownSelf();
                }
            });
            return;
        }
        if (ctx != null) {
            try {
                ctx.getApplicationContext().stopService(
                    new Intent(ctx.getApplicationContext(), BanksalMediaService.class)
                );
            } catch (Throwable ignored) {
            }
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        sInstance = this;
        createNotificationChannel();

        audioManager = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        PowerManager pm = (PowerManager) getSystemService(Context.POWER_SERVICE);
        if (pm != null) {
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "banksal:AudioPlayback");
            wakeLock.setReferenceCounted(false);
        }

        mediaSession = new MediaSession(this, "BanksalMediaSession");
        mediaSession.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                handleCommand(ACTION_PLAY);
            }

            @Override
            public void onPause() {
                handleCommand(ACTION_PAUSE);
            }

            @Override
            public void onSkipToPrevious() {
                handleCommand(ACTION_PREV);
            }

            @Override
            public void onSkipToNext() {
                handleCommand(ACTION_NEXT);
            }

            @Override
            public void onStop() {
                handleCommand(ACTION_STOP);
            }

            @Override
            public void onSeekTo(long pos) {
                sPosMs = Math.max(0L, pos);
                dispatchNativeAction(ACTION_SEEK, sPosMs);
                refreshAll();
            }
        });
        mediaSession.setActive(true);

        IntentFilter noisyFilter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        IntentFilter actionFilter = new IntentFilter(ACTION_MEDIA_BROADCAST);
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(noisyReceiver, noisyFilter, Context.RECEIVER_NOT_EXPORTED);
                registerReceiver(actionReceiver, actionFilter, Context.RECEIVER_NOT_EXPORTED);
            } else {
                registerReceiver(noisyReceiver, noisyFilter);
                registerReceiver(actionReceiver, actionFilter);
            }
            noisyReceiverRegistered = true;
            actionReceiverRegistered = true;
        } catch (Throwable ignored) {
        }
    }

    private void handleCommand(int cmd) {
        if (cmd == ACTION_STOP) {
            sPlaying = false;
            sPausedByFocusLoss = false;
            dispatchNativeAction(ACTION_STOP, 0);
            shutdownSelf();
            return;
        }
        if (cmd == ACTION_PLAY) {
            sPlaying = true;
            sPausedByFocusLoss = false;
            dispatchNativeAction(ACTION_PLAY, 0);
        } else if (cmd == ACTION_PAUSE) {
            sPlaying = false;
            sPausedByFocusLoss = false;
            dispatchNativeAction(ACTION_PAUSE, 0);
        } else if (cmd == ACTION_PREV) {
            dispatchNativeAction(ACTION_PREV, 0);
        } else if (cmd == ACTION_NEXT) {
            dispatchNativeAction(ACTION_NEXT, 0);
        }
        refreshAll();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        int cmd = (intent != null) ? intent.getIntExtra(EXTRA_CMD, CMD_REFRESH) : CMD_REFRESH;
        handleCommand(cmd);
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // Saat aplikasi dihapus dari Recent Apps, segera hentikan pemutaran & lepas USB DAC
        // (termasuk USBDEVFS_CONNECT + USBDEVFS_RESET) agar aplikasi lain langsung berbunyi.
        sPlaying = false;
        sPausedByFocusLoss = false;
        dispatchNativeAction(ACTION_TASK_REMOVED, 0);
        shutdownSelf();
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onDestroy() {
        releaseWakeLock();
        abandonAudioFocus();
        if (noisyReceiverRegistered) {
            try {
                unregisterReceiver(noisyReceiver);
            } catch (Throwable ignored) {
            }
            noisyReceiverRegistered = false;
        }
        if (actionReceiverRegistered) {
            try {
                unregisterReceiver(actionReceiver);
            } catch (Throwable ignored) {
            }
            actionReceiverRegistered = false;
        }
        if (mediaSession != null) {
            try {
                mediaSession.setActive(false);
                mediaSession.release();
            } catch (Throwable ignored) {
            }
            mediaSession = null;
        }
        if (sInstance == this) {
            sInstance = null;
        }
        super.onDestroy();
    }

    private void shutdownSelf() {
        releaseWakeLock();
        abandonAudioFocus();
        if (mediaSession != null) {
            PlaybackState stopped = new PlaybackState.Builder()
                .setState(PlaybackState.STATE_STOPPED, 0, 0f, SystemClock.elapsedRealtime())
                .build();
            mediaSession.setPlaybackState(stopped);
            mediaSession.setActive(false);
        }
        try {
            if (Build.VERSION.SDK_INT >= 24) {
                stopForeground(STOP_FOREGROUND_REMOVE);
            } else {
                stopForeground(true);
            }
        } catch (Throwable ignored) {
        }
        inForeground = false;
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm != null) {
            nm.cancel(NOTIFICATION_ID);
        }
        stopSelf();
    }

    private void refreshAll() {
        if (sPlaying) {
            acquireWakeLock();
            requestAudioFocus();
        } else {
            releaseWakeLock();
        }

        updateMediaSession();
        Notification notif = buildNotification();

        if (sPlaying || !inForeground) {
            try {
                if (Build.VERSION.SDK_INT >= 29) {
                    startForeground(
                        NOTIFICATION_ID,
                        notif,
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                    );
                } else {
                    startForeground(NOTIFICATION_ID, notif);
                }
                inForeground = true;
            } catch (Throwable ignored) {
                NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
                if (nm != null) {
                    nm.notify(NOTIFICATION_ID, notif);
                }
            }
        }

        if (!sPlaying && inForeground) {
            try {
                if (Build.VERSION.SDK_INT >= 24) {
                    stopForeground(STOP_FOREGROUND_DETACH);
                } else {
                    stopForeground(false);
                }
            } catch (Throwable ignored) {
            }
            inForeground = false;
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null) {
                nm.notify(NOTIFICATION_ID, notif);
            }
        }
    }

    private void updateMediaSession() {
        if (mediaSession == null) {
            return;
        }
        mediaSession.setActive(true);

        MediaMetadata.Builder mb = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, sTitle)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, sArtist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, sAlbum)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, sDurMs);

        Bitmap cover = sCoverBitmap;
        if (cover != null && !cover.isRecycled()) {
            mb.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover);
            mb.putBitmap(MediaMetadata.METADATA_KEY_ART, cover);
            mb.putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, cover);
        }
        mediaSession.setMetadata(mb.build());

        long actions = PlaybackState.ACTION_PLAY
            | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_PLAY_PAUSE
            | PlaybackState.ACTION_SKIP_TO_PREVIOUS
            | PlaybackState.ACTION_SKIP_TO_NEXT
            | PlaybackState.ACTION_SEEK_TO
            | PlaybackState.ACTION_STOP;

        int state = sPlaying ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED;
        float speed = sPlaying ? 1.0f : 0.0f;

        PlaybackState pb = new PlaybackState.Builder()
            .setActions(actions)
            .setState(state, sPosMs, speed, SystemClock.elapsedRealtime())
            .build();
        mediaSession.setPlaybackState(pb);
    }

    private Notification buildNotification() {
        int smallIcon = drawableId("ic_stat_banksal");
        if (smallIcon == 0) {
            smallIcon = android.R.drawable.ic_media_play;
        }

        int prevIcon = drawableId("ic_media_prev");
        int playPauseIcon = sPlaying ? drawableId("ic_media_pause") : drawableId("ic_media_play");
        int nextIcon = drawableId("ic_media_next");
        int closeIcon = drawableId("ic_media_close");

        Notification.Builder builder = (Build.VERSION.SDK_INT >= 26)
            ? new Notification.Builder(this, CHANNEL_ID)
            : new Notification.Builder(this);

        builder.setSmallIcon(smallIcon)
            .setContentTitle(sTitle)
            .setContentText(sArtist)
            .setOngoing(sPlaying)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT);

        if (sAlbum != null && !sAlbum.isEmpty()) {
            builder.setSubText(sAlbum);
        }

        Bitmap cover = sCoverBitmap;
        if (cover != null && !cover.isRecycled()) {
            builder.setLargeIcon(cover);
        }

        Intent openIntent = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (openIntent != null) {
            openIntent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
            int piFlags = PendingIntent.FLAG_UPDATE_CURRENT
                | (Build.VERSION.SDK_INT >= 23 ? PendingIntent.FLAG_IMMUTABLE : 0);
            PendingIntent contentPi = PendingIntent.getActivity(this, 100, openIntent, piFlags);
            builder.setContentIntent(contentPi);
        }

        builder.addAction(makeAction(prevIcon, "Sebelumnya", ACTION_PREV, 101));
        builder.addAction(makeAction(
            playPauseIcon,
            sPlaying ? "Jeda" : "Putar",
            sPlaying ? ACTION_PAUSE : ACTION_PLAY,
            102
        ));
        builder.addAction(makeAction(nextIcon, "Berikutnya", ACTION_NEXT, 103));
        builder.addAction(makeAction(closeIcon, "Hentikan", ACTION_STOP, 104));

        Notification.MediaStyle style = new Notification.MediaStyle()
            .setShowActionsInCompactView(0, 1, 2);
        if (mediaSession != null) {
            style.setMediaSession(mediaSession.getSessionToken());
        }
        builder.setStyle(style);

        return builder.build();
    }

    private Notification.Action makeAction(int iconRes, String title, int cmd, int reqCode) {
        Intent intent = new Intent(ACTION_MEDIA_BROADCAST);
        intent.setPackage(getPackageName());
        intent.putExtra(EXTRA_CMD, cmd);
        int piFlags = PendingIntent.FLAG_UPDATE_CURRENT
            | (Build.VERSION.SDK_INT >= 23 ? PendingIntent.FLAG_IMMUTABLE : 0);
        PendingIntent pi = PendingIntent.getBroadcast(this, reqCode, intent, piFlags);
        if (Build.VERSION.SDK_INT >= 23 && iconRes != 0) {
            return new Notification.Action.Builder(
                Icon.createWithResource(this, iconRes),
                title,
                pi
            ).build();
        }
        return new Notification.Action.Builder(iconRes, title, pi).build();
    }

    private int drawableId(String name) {
        return getResources().getIdentifier(name, "drawable", getPackageName());
    }

    private void createNotificationChannel() {
        if (Build.VERSION.SDK_INT < 26) {
            return;
        }
        NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) {
            return;
        }
        NotificationChannel ch = new NotificationChannel(
            CHANNEL_ID,
            "Pemutaran Musik BANKSAL",
            NotificationManager.IMPORTANCE_LOW
        );
        ch.setDescription("Kontrol pemutaran audio latar belakang dan layar kunci");
        ch.setShowBadge(false);
        ch.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);
        nm.createNotificationChannel(ch);
    }

    private void acquireWakeLock() {
        if (wakeLock != null && !wakeLock.isHeld()) {
            try {
                wakeLock.acquire(6L * 60L * 60L * 1000L);
            } catch (Throwable ignored) {
            }
        }
    }

    private void releaseWakeLock() {
        if (wakeLock != null && wakeLock.isHeld()) {
            try {
                wakeLock.release();
            } catch (Throwable ignored) {
            }
        }
    }

    private void requestAudioFocus() {
        if (audioManager == null || hasAudioFocus) {
            return;
        }
        try {
            if (Build.VERSION.SDK_INT >= 26) {
                if (audioFocusRequest == null) {
                    AudioAttributes attrs = new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build();
                    audioFocusRequest = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                        .setAudioAttributes(attrs)
                        .setAcceptsDelayedFocusGain(true)
                        .setOnAudioFocusChangeListener(focusListener)
                        .build();
                }
                int res = audioManager.requestAudioFocus(audioFocusRequest);
                hasAudioFocus = (res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED);
            }
        } catch (Throwable ignored) {
        }
    }

    private void abandonAudioFocus() {
        if (audioManager == null || !hasAudioFocus) {
            return;
        }
        try {
            if (Build.VERSION.SDK_INT >= 26 && audioFocusRequest != null) {
                audioManager.abandonAudioFocusRequest(audioFocusRequest);
            }
        } catch (Throwable ignored) {
        }
        hasAudioFocus = false;
    }
}
