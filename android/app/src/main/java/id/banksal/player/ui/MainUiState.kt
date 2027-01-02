package id.banksal.player.ui

import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.AppSettings
import id.banksal.player.core.ArtistSummary
import id.banksal.player.core.AutoSyncPrefs
import id.banksal.player.core.BanksalBridge
import id.banksal.player.core.computeAutoSyncPlan
import id.banksal.player.core.OfflineMusicStorage
import id.banksal.player.core.CachedTrackEntry
import id.banksal.player.core.DacDeviceInfo
import id.banksal.player.core.DetectedOutputRoute
import id.banksal.player.core.LyricLine
import id.banksal.player.core.OutputDeviceProfile
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.PlaylistSummary
import id.banksal.player.core.ProfileStatsPayload
import id.banksal.player.core.SavedAccount
import id.banksal.player.core.UserProfile
import id.banksal.player.core.StreamCacheStats
import id.banksal.player.core.UsbDacHotplugManager
import id.banksal.player.core.normalizeTier
import id.banksal.player.core.VaultQuota
import java.io.File
import java.util.UUID
import id.banksal.player.service.BanksalPlaybackService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

enum class DockTab { HOME, BROWSE, OFFLINE, SETTINGS }
enum class BrowseTab { TRACKS, ARTISTS, ALBUMS }
enum class CollectionsSubtab { PLAYLISTS, FAVORITES }
enum class SettingsSubpage { ROOT, AUDIO, EQUALIZER, PIPELINE, LOCAL, APPEARANCE, PLAYBACK, CRASH_REPORTS, ABOUT }
enum class SleepTimerMode { OFF, COUNTDOWN, END_OF_TRACK }
enum class DownloadStage { QUEUED, DOWNLOADING, EXPORTING, FAILED }
enum class UploadStage { QUEUED, PREPARING, UPLOADING, PAUSED, PROCESSING, DONE, CANCELLED, FAILED }

data class VaultUploadTask(
    val id: String,
    val filename: String,
    val stage: UploadStage = UploadStage.QUEUED,
    val uploadedBytes: Long = 0L,
    val totalBytes: Long = 0L,
    val bytesPerSec: Long = 0L,
    val errorMessage: String? = null,
    val localPath: String = "",
    val storageId: String = "",
    val targetLabel: String = "",
) {
    val progressFraction: Float?
        get() = when (stage) {
            UploadStage.UPLOADING, UploadStage.PAUSED -> if (totalBytes > 0L) (uploadedBytes.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else null
            UploadStage.PROCESSING, UploadStage.DONE -> 1f
            else -> null
        }
}

data class OfflineDownloadTask(
    val track: PlayerTrack,
    val stage: DownloadStage,
    val errorMessage: String? = null,
    val downloadedBytes: Long = 0L,
    val totalBytes: Long = 0L,
    val bytesPerSec: Long = 0L,
) {
    val progressFraction: Float?
        get() = if (stage == DownloadStage.DOWNLOADING && totalBytes > 0L) {
            (downloadedBytes.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f)
        } else if (stage == DownloadStage.EXPORTING) {
            1f
        } else {
            null
        }
}

data class DetailSheetState(
    val title: String,
    val subtitle: String,
    val tracks: List<PlayerTrack> = emptyList(),
    val loading: Boolean = false,
    val playlistId: String? = null,
    val playlistDescription: String = "",
)

data class ExpiredSessionInfo(
    val username: String,
    val serverUrl: String,
    val message: String,
)

data class MainUiState(
    val appVersion: String = "1.0.0",
    val initialized: Boolean = false,
    val busy: Boolean = false,
    val isPullRefreshing: Boolean = false,
    val account: SavedAccount? = null,
    val savedAccounts: List<SavedAccount> = emptyList(),
    val vaultQuota: VaultQuota = VaultQuota(),
    val settings: AppSettings = AppSettings(),
    val statusMessage: String? = null,
    val statusIsError: Boolean = false,

    // Navigasi
    val dockTab: DockTab = DockTab.HOME,
    val browseTab: BrowseTab = BrowseTab.TRACKS,
    val settingsSubpage: SettingsSubpage = SettingsSubpage.ROOT,
    val nowPlayingOpen: Boolean = false,
    val profileOpen: Boolean = false,
    val vaultOpen: Boolean = false,
    val collectionsOpen: Boolean = false,
    val addAccountOpen: Boolean = false,
    val expiredSessionInfo: ExpiredSessionInfo? = null,
    val detailSheet: DetailSheetState? = null,

    // Profil & Upload Vault (Fase 6 & 12)
    val profileStats: ProfileStatsPayload = ProfileStatsPayload(),
    val profileStatsLoading: Boolean = false,
    val statsPeriod: String = "week",
    val statsMetric: String = "plays",
    val statsPeriodPayload: ProfileStatsPayload? = null,
    val statsChartLoading: Boolean = false,
    val statsChartError: String? = null,
    val profileUser: UserProfile? = null,
    val profileAvatarPath: String? = null,
    val profileBusy: Boolean = false,
    val usernameBusy: Boolean = false,
    val usernameCheckState: String = "",
    val usernameCheckReason: String = "",
    val usernameCheckGen: Long = 0L,
    val avatarBusy: Boolean = false,
    val passwordBusy: Boolean = false,
    val emailOtpBusy: Boolean = false,
    val passwordCodeBusy: Boolean = false,
    val passwordOtpSentTo: String = "",
    val resetBusy: Boolean = false,
    val resetStep: String = "",
    val resetInfo: String? = null,
    val resetError: String? = null,
    val resetGen: Long = 0L,
    val vaultUploads: List<VaultUploadTask> = emptyList(),
    val vaultTracks: List<PlayerTrack> = emptyList(),
    val vaultTracksLoading: Boolean = false,
    val vaultBulkBusy: Boolean = false,
    val vaultQuotaLoaded: Boolean = false,
    val vaultUploadTargetId: String = "",
    val vaultUploadTargetTouched: Boolean = false,

    // Sleep Timer & DAC Volume HUD (Fase 7)
    val sleepTimerMode: SleepTimerMode = SleepTimerMode.OFF,
    val sleepTimerRemainingSecs: Int = 0,
    val dacVolumeHudPct: Int? = null,

    // Pustaka
    val scope: String = "all",
    val searchQuery: String = "",
    val sortMode: BrowseSortMode = BrowseSortMode.DEFAULT,
    val losslessOnly: Boolean = false,
    val hiResOnly: Boolean = false,
    val searchHistory: List<String> = emptyList(),
    val libraryLoading: Boolean = false,
    val serverTracks: List<PlayerTrack> = emptyList(),
    val serverArtists: List<ArtistSummary> = emptyList(),
    val serverAlbums: List<AlbumSummary> = emptyList(),
    val localTracks: List<PlayerTrack> = emptyList(),
    val localScanStatus: String = "",
    val visibleTracks: List<PlayerTrack> = emptyList(),
    val visibleArtists: List<ArtistSummary> = emptyList(),
    val visibleAlbums: List<AlbumSummary> = emptyList(),
    val coverPaths: Map<String, String> = emptyMap(),

    // Koleksi (Favorit & Playlist)
    val collectionsSubtab: CollectionsSubtab = CollectionsSubtab.PLAYLISTS,
    val collectionsLoading: Boolean = false,
    val collectionsBulkBusy: Boolean = false,
    val favoriteTracks: List<PlayerTrack> = emptyList(),
    val playlists: List<PlaylistSummary> = emptyList(),
    val managedPlaylist: PlaylistSummary? = null,
    val managedPlaylistTracks: List<PlayerTrack> = emptyList(),
    val managedPlaylistLoading: Boolean = false,
    val addToPlaylistTarget: PlayerTrack? = null,

    // Offline & DAC (Fase 12 Auto-Sync)
    val offlineEntries: List<CachedTrackEntry> = emptyList(),
    val offlineDownloads: List<OfflineDownloadTask> = emptyList(),
    val offlineTotalBytes: Long = 0L,
    val cacheDir: String = "",
    val streamCacheStats: StreamCacheStats = StreamCacheStats(),
    val autoSyncFavorites: Boolean = false,
    val autoSyncPlaylistIds: Set<String> = emptySet(),
    val autoSyncWifiOnly: Boolean = true,
    val autoSyncCleanupRemoved: Boolean = false,
    val dacDevices: List<DacDeviceInfo> = emptyList(),
    val outputProfiles: List<OutputDeviceProfile> = emptyList(),
    val activeOutputRouteLabel: String = "",

    // Pemutar & Lirik
    val player: PlayerStatePayload = PlayerStatePayload(),
    val lyrics: List<LyricLine> = emptyList(),
    val plainLyrics: String = "",
    val lyricsSource: String = "",
    val lyricsLoading: Boolean = false,
    val lyricsTrackId: String = "",
    val lyricsOffsetMs: Long = 0L,
    val inspectedTrack: PlayerTrack? = null,
    val inspectedLocalPath: String? = null,
) {
    val loggedIn: Boolean get() = account != null
    val cachedTrackIds: Set<String> get() = offlineEntries.mapTo(HashSet()) { it.track.id }
    val userCanDownload: Boolean get() = profileUser?.canDownload ?: true
    val userTier: String get() = normalizeTier(profileUser?.tier?.ifBlank { null } ?: account?.tier ?: "free")

    /** Menentukan apakah track Vault dimiliki oleh akun yang sedang aktif. */
    fun isOwnVaultTrack(track: PlayerTrack): Boolean {
        if (!track.isPersonalVaultTrack) return false
        val currentUserId = profileUser?.id ?: 0L
        if (currentUserId > 0L && track.ownerUserId > 0L && track.ownerUserId == currentUserId) {
            return true
        }
        val currentUsername = profileUser?.username?.takeIf { it.isNotBlank() } ?: account?.username.orEmpty()
        if (currentUsername.isNotBlank() && track.ownerUsername.isNotBlank() &&
            track.ownerUsername.equals(currentUsername, ignoreCase = true)
        ) {
            return true
        }
        return vaultTracks.any { it.id == track.id }
    }
}
