package id.banksal.player.service

import android.net.Uri
import android.os.Bundle
import android.support.v4.media.MediaBrowserCompat
import android.support.v4.media.MediaDescriptionCompat
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.media.MediaBrowserServiceCompat
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.core.PlayerTrack
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * `MediaBrowserServiceCompat` untuk integrasi **Android Auto**:
 * Menyajikan pohon pustaka (*Favorit / Playlist / Offline / Vault Pribadi*)
 * dan meneruskan kontrol pemutaran langsung ke mesin audio Rust & `BanksalPlaybackService`.
 */
class BanksalMediaBrowserService : MediaBrowserServiceCompat() {

    companion object {
        private const val ROOT_ID = "banksal_root"
        private const val CAT_FAVORITES = "cat_favorites"
        private const val CAT_PLAYLISTS = "cat_playlists"
        private const val CAT_OFFLINE = "cat_offline"
        private const val CAT_VAULT = "cat_vault"
        private const val PREFIX_PLAYLIST = "playlist:"
        private const val PREFIX_TRACK = "track:"
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private lateinit var mediaSession: MediaSessionCompat
    @Volatile
    private var lastSearchTracks: List<PlayerTrack> = emptyList()

    override fun onCreate() {
        super.onCreate()
        runCatching { BanksalNativeBridge.init(applicationContext) }

        mediaSession = MediaSessionCompat(this, "BanksalAutoSession").apply {
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() {
                    dispatch { BanksalNativeBridge.resume() }
                }

                override fun onPause() {
                    dispatch { BanksalNativeBridge.pause() }
                }

                override fun onSkipToNext() {
                    dispatch { BanksalNativeBridge.next() }
                }

                override fun onSkipToPrevious() {
                    dispatch { BanksalNativeBridge.prev() }
                }

                override fun onSeekTo(pos: Long) {
                    dispatch { BanksalNativeBridge.seekMs(pos) }
                }

                override fun onStop() {
                    dispatch { BanksalNativeBridge.stopAndRelease() }
                }

                override fun onPlayFromMediaId(mediaId: String?, extras: Bundle?) {
                    if (mediaId.isNullOrBlank()) return
                    scope.launch {
                        val played = handlePlayMediaId(mediaId)
                        if (played != null) {
                            syncAutoSession(played)
                            BanksalPlaybackService.sync(applicationContext, forceStart = true)
                        }
                    }
                }

                override fun onPlayFromSearch(query: String?, extras: Bundle?) {
                    val q = query?.trim().orEmpty()
                    if (q.isEmpty()) return
                    scope.launch {
                        val tracks = searchTracks(q)
                        if (tracks.isNotEmpty()) {
                            lastSearchTracks = tracks
                            val st = BanksalNativeBridge.playQueue(tracks, 0).getOrNull()
                            if (st != null) {
                                syncAutoSession(st)
                                BanksalPlaybackService.sync(applicationContext, forceStart = true)
                            }
                        }
                    }
                }
            })
            isActive = true
        }
        sessionToken = mediaSession.sessionToken
        scope.launch {
            syncAutoSession(BanksalNativeBridge.getPlayerState().getOrNull())
        }
    }

    override fun onDestroy() {
        scope.cancel()
        mediaSession.isActive = false
        mediaSession.release()
        super.onDestroy()
    }

    override fun onGetRoot(
        clientPackageName: String,
        clientUid: Int,
        rootHints: Bundle?,
    ): BrowserRoot {
        val extras = Bundle().apply {
            putInt("android.media.browse.CONTENT_STYLE_BROWSABLE_HINT", 1)
            putInt("android.media.browse.CONTENT_STYLE_PLAYABLE_HINT", 1)
        }
        return BrowserRoot(ROOT_ID, extras)
    }

    override fun onLoadChildren(
        parentId: String,
        result: Result<MutableList<MediaBrowserCompat.MediaItem>>,
    ) {
        if (parentId == ROOT_ID) {
            result.sendResult(
                mutableListOf(
                    browsableItem(CAT_FAVORITES, "Favorit", "Koleksi lagu favorit Anda"),
                    browsableItem(CAT_PLAYLISTS, "Playlist", "Daftar putar pribadi"),
                    browsableItem(CAT_OFFLINE, "Offline", "FLAC tersimpan di perangkat"),
                    browsableItem(CAT_VAULT, "Vault Pribadi", "Pustaka personal Anda"),
                ),
            )
            return
        }

        result.detach()
        scope.launch {
            runCatching { BanksalNativeBridge.init(applicationContext) }
            val items = when {
                parentId == CAT_FAVORITES -> {
                    BanksalNativeBridge.listFavorites().getOrDefault(emptyList())
                        .map { playableItem("fav", it) }
                }

                parentId == CAT_PLAYLISTS -> {
                    BanksalNativeBridge.listPlaylists().getOrDefault(emptyList())
                        .map { pl ->
                            browsableItem(
                                "$PREFIX_PLAYLIST${pl.id}",
                                pl.name,
                                "${pl.trackCount} lagu",
                            )
                        }
                }

                parentId.startsWith(PREFIX_PLAYLIST) -> {
                    val pid = parentId.removePrefix(PREFIX_PLAYLIST)
                    BanksalNativeBridge.getPlaylist(pid).getOrNull()?.tracks.orEmpty()
                        .map { playableItem("pl:$pid", it) }
                }

                parentId == CAT_OFFLINE -> {
                    BanksalNativeBridge.listOffline().getOrNull()?.entries.orEmpty()
                        .map { playableItem("offline", it.track) }
                }

                parentId == CAT_VAULT -> {
                    BanksalNativeBridge.loadLibrary("personal", "").getOrNull()?.tracks.orEmpty()
                        .map { playableItem("vault", it) }
                }

                else -> emptyList()
            }
            result.sendResult(items.toMutableList())
        }
    }

    override fun onSearch(
        query: String,
        extras: Bundle?,
        result: Result<MutableList<MediaBrowserCompat.MediaItem>>,
    ) {
        result.detach()
        val q = query.trim()
        scope.launch {
            runCatching { BanksalNativeBridge.init(applicationContext) }
            val items = if (q.isEmpty()) {
                emptyList()
            } else {
                val tracks = searchTracks(q)
                lastSearchTracks = tracks
                tracks.take(50).map { playableItem("search", it) }
            }
            result.sendResult(items.toMutableList())
        }
    }

    private fun searchTracks(query: String): List<PlayerTrack> {
        val q = query.trim()
        if (q.isEmpty()) return emptyList()
        val out = ArrayList<PlayerTrack>()
        out.addAll(BanksalNativeBridge.loadLibrary("all", q).getOrNull()?.tracks.orEmpty())
        out.addAll(BanksalNativeBridge.loadLibrary("local", q).getOrNull()?.tracks.orEmpty())
        out.addAll(BanksalNativeBridge.loadLibrary("personal", q).getOrNull()?.tracks.orEmpty())
        return out.distinctBy { it.id }
    }

    private fun handlePlayMediaId(mediaId: String): PlayerStatePayload? {
        if (!mediaId.startsWith(PREFIX_TRACK)) return null
        val rest = mediaId.removePrefix(PREFIX_TRACK)
        val sep = rest.lastIndexOf('|')
        if (sep <= 0) return null
        val category = rest.substring(0, sep)
        val trackId = rest.substring(sep + 1)

        val tracks: List<PlayerTrack> = when {
            category == "search" -> lastSearchTracks
            category == "fav" -> BanksalNativeBridge.listFavorites().getOrDefault(emptyList())
            category == "offline" -> BanksalNativeBridge.listOffline().getOrNull()?.entries.orEmpty().map { it.track }
            category == "vault" -> BanksalNativeBridge.loadLibrary("personal", "").getOrNull()?.tracks.orEmpty()
            category.startsWith("pl:") -> {
                val pid = category.removePrefix("pl:")
                BanksalNativeBridge.getPlaylist(pid).getOrNull()?.tracks.orEmpty()
            }
            else -> emptyList()
        }
        val idx = tracks.indexOfFirst { it.id == trackId }
        if (idx < 0) return null
        return BanksalNativeBridge.playQueue(tracks, idx).getOrNull()
    }

    private fun dispatch(action: () -> kotlin.Result<PlayerStatePayload>) {
        scope.launch {
            val st = action().getOrNull()
            if (st != null) {
                syncAutoSession(st)
                BanksalPlaybackService.sync(applicationContext, forceStart = st.snapshot.isPlaying || st.snapshot.isLoading)
            }
        }
    }

    private fun syncAutoSession(state: PlayerStatePayload?) {
        val track = state?.currentTrack
        val snap = state?.snapshot
        val playing = snap?.isPlaying == true || snap?.isLoading == true
        val actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
            PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
            PlaybackStateCompat.ACTION_SEEK_TO or
            PlaybackStateCompat.ACTION_STOP

        val pbState = when {
            playing -> PlaybackStateCompat.STATE_PLAYING
            snap?.isPaused == true -> PlaybackStateCompat.STATE_PAUSED
            else -> PlaybackStateCompat.STATE_STOPPED
        }
        mediaSession.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setActions(actions)
                .setState(pbState, snap?.positionMs ?: 0L, if (playing) 1f else 0f)
                .build(),
        )
        if (track != null) {
            mediaSession.setMetadata(
                MediaMetadataCompat.Builder()
                    .putString(MediaMetadataCompat.METADATA_KEY_TITLE, track.title)
                    .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, track.artist)
                    .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, track.album)
                    .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, track.durationMs)
                    .build(),
            )
        }
        val queue = state?.queue.orEmpty()
        if (queue.isNotEmpty()) {
            val items = queue.mapIndexed { idx, t ->
                val desc = MediaDescriptionCompat.Builder()
                    .setMediaId(t.id)
                    .setTitle(t.title.ifBlank { "BANKSAL Player" })
                    .setSubtitle(t.artist)
                    .setDescription(t.album)
                    .build()
                MediaSessionCompat.QueueItem(desc, idx.toLong())
            }
            mediaSession.setQueue(items)
        } else {
            mediaSession.setQueue(null)
        }
    }

    private fun browsableItem(id: String, title: String, subtitle: String): MediaBrowserCompat.MediaItem {
        val desc = MediaDescriptionCompat.Builder()
            .setMediaId(id)
            .setTitle(title)
            .setSubtitle(subtitle)
            .build()
        return MediaBrowserCompat.MediaItem(desc, MediaBrowserCompat.MediaItem.FLAG_BROWSABLE)
    }

    private fun playableItem(category: String, track: PlayerTrack): MediaBrowserCompat.MediaItem {
        val iconUri = track.coverUrl.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
        val desc = MediaDescriptionCompat.Builder()
            .setMediaId("$PREFIX_TRACK$category|${track.id}")
            .setTitle(track.title)
            .setSubtitle(track.artist)
            .setDescription(track.album)
            .setIconUri(iconUri)
            .build()
        return MediaBrowserCompat.MediaItem(desc, MediaBrowserCompat.MediaItem.FLAG_PLAYABLE)
    }
}
