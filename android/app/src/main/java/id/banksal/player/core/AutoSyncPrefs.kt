package id.banksal.player.core

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities

/**
 * Rencana sinkronisasi offline otomatis yang murni (mudah diuji unit).
 */
data class AutoSyncPlan(
    val toDownload: List<PlayerTrack>,
    val toRemoveIds: Set<String>,
    val nextManagedIds: Set<String>,
)

fun computeAutoSyncPlan(
    desiredTracks: List<PlayerTrack>,
    cachedIds: Set<String>,
    managedIds: Set<String>,
    cleanupRemoved: Boolean,
): AutoSyncPlan {
    val uniqueDesired = LinkedHashMap<String, PlayerTrack>()
    for (t in desiredTracks) {
        if (t.id.isNotBlank() && !t.id.startsWith("local::")) {
            uniqueDesired.putIfAbsent(t.id, t)
        }
    }
    val desiredIds = uniqueDesired.keys
    val toDownload = uniqueDesired.values.filter { it.id !in cachedIds }
    val toRemoveIds = if (cleanupRemoved) {
        managedIds.filter { it !in desiredIds && it in cachedIds }.toSet()
    } else {
        emptySet()
    }
    val nextManaged = buildSet {
        addAll(desiredIds)
        if (!cleanupRemoved) {
            addAll(managedIds.filter { it in cachedIds })
        }
    }
    return AutoSyncPlan(
        toDownload = toDownload,
        toRemoveIds = toRemoveIds,
        nextManagedIds = nextManaged,
    )
}

/**
 * Penyimpanan preferensi Auto-Sync Offline Playlist & Favorit (SharedPreferences lokal).
 */
object AutoSyncPrefs {
    private const val PREF_NAME = "banksal_auto_sync"
    private const val KEY_SYNC_FAVS = "sync_favorites"
    private const val KEY_SYNC_PLAYLISTS = "sync_playlist_ids"
    private const val KEY_WIFI_ONLY = "wifi_only"
    private const val KEY_CLEANUP_REMOVED = "cleanup_removed"
    private const val KEY_MANAGED_IDS = "managed_track_ids"

    data class Config(
        val syncFavorites: Boolean = false,
        val syncedPlaylistIds: Set<String> = emptySet(),
        val wifiOnly: Boolean = true,
        val cleanupRemoved: Boolean = false,
        val managedTrackIds: Set<String> = emptySet(),
    )

    fun load(context: Context): Config {
        val prefs = context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
        return Config(
            syncFavorites = prefs.getBoolean(KEY_SYNC_FAVS, false),
            syncedPlaylistIds = prefs.getStringSet(KEY_SYNC_PLAYLISTS, emptySet())?.toSet() ?: emptySet(),
            wifiOnly = prefs.getBoolean(KEY_WIFI_ONLY, true),
            cleanupRemoved = prefs.getBoolean(KEY_CLEANUP_REMOVED, false),
            managedTrackIds = prefs.getStringSet(KEY_MANAGED_IDS, emptySet())?.toSet() ?: emptySet(),
        )
    }

    fun save(context: Context, cfg: Config) {
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
            .edit()
            .putBoolean(KEY_SYNC_FAVS, cfg.syncFavorites)
            .putStringSet(KEY_SYNC_PLAYLISTS, cfg.syncedPlaylistIds.toSet())
            .putBoolean(KEY_WIFI_ONLY, cfg.wifiOnly)
            .putBoolean(KEY_CLEANUP_REMOVED, cfg.cleanupRemoved)
            .putStringSet(KEY_MANAGED_IDS, cfg.managedTrackIds.toSet())
            .apply()
    }

    fun isOnWifi(context: Context): Boolean {
        return try {
            val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                ?: return false
            val net = cm.activeNetwork ?: return false
            val caps = cm.getNetworkCapabilities(net) ?: return false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
        } catch (_: Throwable) {
            false
        }
    }
}
