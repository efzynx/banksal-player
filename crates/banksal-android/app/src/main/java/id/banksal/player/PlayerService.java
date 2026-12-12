package id.banksal.player;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;

/**
 * Foreground service pemutaran BANKSAL Player.
 *
 * <p>Audio tetap berjalan saat aplikasi di latar belakang atau layar mati, dan
 * MediaSession menampilkan metadata + tombol kontrol di notifikasi maupun di
 * kunci layar. Semua perintah tombol diteruskan ke Rust lewat
 * {@link #nativeCommand(int)}.</p>
 */
public class PlayerService extends Service {

    public static final String ACTION_START = "id.banksal.player.action.START";
    public static final String ACTION_TOGGLE = "id.banksal.player.action.TOGGLE";
    public static final String ACTION_PREV = "id.banksal.player.action.PREV";
    public static final String ACTION_NEXT = "id.banksal.player.action.NEXT";
    public static final String ACTION_STOP = "id.banksal.player.action.STOP";
    /** Dipakai Rust untuk mematikan service tanpa memicu balik perintah stop. */
    public static final String ACTION_HALT = "id.banksal.player.action.HALT";

    public static final int CMD_TOGGLE = 1;
    public static final int CMD_PREV = 2;
    public static final int CMD_NEXT = 3;
    public static final int CMD_STOP = 4;
    public static final int CMD_PLAY = 5;
    public static final int CMD_PAUSE = 6;

    private static final String CHANNEL_ID = "banksal_playback";
    private static final int NOTIFICATION_ID = 1207;
    private static final int NOTIFICATION_PERMISSION_REQUEST = 1207;

    private static PlayerService instance;

    private final Handler main = new Handler(Looper.getMainLooper());
    private MediaSession session;

    private String title = "BANKSAL Player";
    private String artist = "Belum ada lagu";
    private boolean playing = false;
    private long positionMs = 0L;
    private long durationMs = 0L;

    /** Implementasi ada di Rust (`crates/banksal-android/src/service.rs`). */
    private static native void nativeCommand(int command);

    public static void updateState(
            final String newTitle,
            final String newArtist,
            final boolean newPlaying,
            final long newPositionMs,
            final long newDurationMs) {
        final PlayerService svc = instance;
        if (svc == null) {
            return;
        }
        svc.main.post(() -> svc.applyState(newTitle, newArtist, newPlaying, newPositionMs, newDurationMs));
    }

    /** Minta izin POST_NOTIFICATIONS (Android 13+) sekali saat aplikasi dibuka. */
    public static void ensureNotificationPermission(Activity activity) {
        if (activity == null || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return;
        }
        if (activity.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(
                    new String[] {"android.permission.POST_NOTIFICATIONS"},
                    NOTIFICATION_PERMISSION_REQUEST);
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        instance = this;
        createChannel();

        session = new MediaSession(this, "BANKSALPlayer");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                nativeCommand(CMD_PLAY);
            }

            @Override
            public void onPause() {
                nativeCommand(CMD_PAUSE);
            }

            @Override
            public void onSkipToNext() {
                nativeCommand(CMD_NEXT);
            }

            @Override
            public void onSkipToPrevious() {
                nativeCommand(CMD_PREV);
            }

            @Override
            public void onStop() {
                nativeCommand(CMD_STOP);
            }
        });
        session.setActive(true);
        applyState(title, artist, playing, positionMs, durationMs);
    }

    private void createChannel() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm == null) {
            return;
        }
        NotificationChannel channel = new NotificationChannel(
                CHANNEL_ID, "Pemutaran BANKSAL", NotificationManager.IMPORTANCE_LOW);
        channel.setDescription("Kontrol pemutaran lossless di latar belakang");
        channel.setShowBadge(false);
        channel.setSound(null, null);
        nm.createNotificationChannel(channel);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? ACTION_START : intent.getAction();
        if (ACTION_HALT.equals(action)) {
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
            return START_NOT_STICKY;
        }

        if (intent != null) {
            String extraTitle = intent.getStringExtra("title");
            String extraArtist = intent.getStringExtra("artist");
            if (extraTitle != null && !extraTitle.isEmpty()) {
                title = extraTitle;
            }
            if (extraArtist != null && !extraArtist.isEmpty()) {
                artist = extraArtist;
            }
        }

        if (ACTION_TOGGLE.equals(action)) {
            nativeCommand(CMD_TOGGLE);
        } else if (ACTION_PREV.equals(action)) {
            nativeCommand(CMD_PREV);
        } else if (ACTION_NEXT.equals(action)) {
            nativeCommand(CMD_NEXT);
        } else if (ACTION_STOP.equals(action)) {
            nativeCommand(CMD_STOP);
        }

        startForegroundCompat(buildNotification());
        applyState(title, artist, playing, positionMs, durationMs);
        return START_STICKY;
    }

    private void startForegroundCompat(Notification notification) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIFICATION_ID, notification);
        }
    }

    private void applyState(String newTitle, String newArtist, boolean newPlaying, long newPosition, long newDuration) {
        this.title = (newTitle == null || newTitle.isEmpty()) ? "BANKSAL Player" : newTitle;
        this.artist = newArtist == null ? "" : newArtist;
        this.playing = newPlaying;
        this.positionMs = Math.max(0L, newPosition);
        this.durationMs = Math.max(0L, newDuration);

        if (session != null) {
            MediaMetadata metadata = new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, this.title)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, this.artist)
                    .putLong(MediaMetadata.METADATA_KEY_DURATION, this.durationMs)
                    .build();
            session.setMetadata(metadata);

            long actions = PlaybackState.ACTION_PLAY
                    | PlaybackState.ACTION_PAUSE
                    | PlaybackState.ACTION_PLAY_PAUSE
                    | PlaybackState.ACTION_SKIP_TO_NEXT
                    | PlaybackState.ACTION_SKIP_TO_PREVIOUS
                    | PlaybackState.ACTION_STOP
                    | PlaybackState.ACTION_SEEK_TO;
            PlaybackState state = new PlaybackState.Builder()
                    .setActions(actions)
                    .setState(
                            this.playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                            this.positionMs,
                            this.playing ? 1.0f : 0.0f)
                    .build();
            session.setPlaybackState(state);
        }

        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            nm.notify(NOTIFICATION_ID, buildNotification());
        }
    }

    private PendingIntent servicePendingIntent(String action, int requestCode) {
        Intent intent = new Intent(this, PlayerService.class).setAction(action);
        return PendingIntent.getService(
                this, requestCode, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private PendingIntent launchPendingIntent() {
        Intent intent = new Intent(this, android.app.NativeActivity.class);
        intent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(
                this, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification buildNotification() {
        Notification.Builder builder = new Notification.Builder(this, CHANNEL_ID)
                .setContentTitle(title)
                .setContentText(artist)
                .setSmallIcon(R.drawable.ic_stat_banksal)
                .setContentIntent(launchPendingIntent())
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setOngoing(playing);

        builder.addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_media_previous, "Sebelumnya", servicePendingIntent(ACTION_PREV, 11))
                .build());
        builder.addAction(new Notification.Action.Builder(
                        playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                        playing ? "Jeda" : "Putar",
                        servicePendingIntent(ACTION_TOGGLE, 12))
                .build());
        builder.addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_media_next, "Berikutnya", servicePendingIntent(ACTION_NEXT, 13))
                .build());
        builder.addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_menu_close_clear_cancel, "Berhenti", servicePendingIntent(ACTION_STOP, 14))
                .build());

        if (session != null) {
            builder.setStyle(new Notification.MediaStyle()
                    .setMediaSession(session.getSessionToken())
                    .setShowActionsInCompactView(0, 1, 2));
        }
        return builder.build();
    }

    @Override
    public void onDestroy() {
        if (session != null) {
            session.setActive(false);
            session.release();
            session = null;
        }
        instance = null;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
