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
import id.banksal.player.core.BanksalNativeBridge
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
import id.banksal.player.core.UsbDacHotplugManager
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
enum class BrowseTab { TRACKS, ARTISTS, ALBUMS, COLLECTIONS }
enum class CollectionsSubtab { FAVORITES, PLAYLISTS }
enum class SettingsSubpage { ROOT, AUDIO, EQUALIZER, PIPELINE, LOCAL, APPEARANCE, PLAYBACK, ABOUT }
enum class SleepTimerMode { OFF, COUNTDOWN, END_OF_TRACK }
enum class DownloadStage { QUEUED, DOWNLOADING, EXPORTING, FAILED }
enum class UploadStage { QUEUED, PREPARING, UPLOADING, PROCESSING, DONE, FAILED }

data class VaultUploadTask(
    val id: String,
    val filename: String,
    val stage: UploadStage = UploadStage.QUEUED,
    val uploadedBytes: Long = 0L,
    val totalBytes: Long = 0L,
    val bytesPerSec: Long = 0L,
    val errorMessage: String? = null,
    val localPath: String = "",
) {
    val progressFraction: Float?
        get() = when (stage) {
            UploadStage.UPLOADING -> if (totalBytes > 0L) (uploadedBytes.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else null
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
)

data class MainUiState(
    val appVersion: String = "0.8.0",
    val initialized: Boolean = false,
    val busy: Boolean = false,
    val isPullRefreshing: Boolean = false,
    val account: SavedAccount? = null,
    val savedAccounts: List<SavedAccount> = emptyList(),
    val vaultQuota: VaultQuota = VaultQuota(),
    val settings: AppSettings = AppSettings(),
    val statusMessage: String? = null,

    // Navigasi
    val dockTab: DockTab = DockTab.HOME,
    val browseTab: BrowseTab = BrowseTab.TRACKS,
    val settingsSubpage: SettingsSubpage = SettingsSubpage.ROOT,
    val nowPlayingOpen: Boolean = false,
    val profileOpen: Boolean = false,
    val addAccountOpen: Boolean = false,
    val detailSheet: DetailSheetState? = null,

    // Profil & Upload Vault (Fase 6 & 12)
    val profileStats: ProfileStatsPayload = ProfileStatsPayload(),
    val profileStatsLoading: Boolean = false,
    val vaultUploads: List<VaultUploadTask> = emptyList(),
    val vaultTracks: List<PlayerTrack> = emptyList(),
    val vaultTracksLoading: Boolean = false,

    // Sleep Timer & DAC Volume HUD (Fase 7)
    val sleepTimerMode: SleepTimerMode = SleepTimerMode.OFF,
    val sleepTimerRemainingSecs: Int = 0,
    val dacVolumeHudPct: Int? = null,

    // Pustaka
    val scope: String = "all",
    val searchQuery: String = "",
    val sortMode: BrowseSortMode = BrowseSortMode.DEFAULT,
    val hiResOnly: Boolean = false,
    val searchHistory: List<String> = emptyList(),
    val libraryLoading: Boolean = false,
    val serverTracks: List<PlayerTrack> = emptyList(),
    val serverArtists: List<ArtistSummary> = emptyList(),
    val serverAlbums: List<AlbumSummary> = emptyList(),
    val localTracks: List<PlayerTrack> = emptyList(),
    val localScanStatus: String = "Belum dipindai",
    val visibleTracks: List<PlayerTrack> = emptyList(),
    val visibleArtists: List<ArtistSummary> = emptyList(),
    val visibleAlbums: List<AlbumSummary> = emptyList(),
    val coverPaths: Map<String, String> = emptyMap(),

    // Koleksi (Favorit & Playlist)
    val collectionsSubtab: CollectionsSubtab = CollectionsSubtab.FAVORITES,
    val collectionsLoading: Boolean = false,
    val favoriteTracks: List<PlayerTrack> = emptyList(),
    val playlists: List<PlaylistSummary> = emptyList(),
    val addToPlaylistTarget: PlayerTrack? = null,

    // Offline & DAC (Fase 12 Auto-Sync)
    val offlineEntries: List<CachedTrackEntry> = emptyList(),
    val offlineDownloads: List<OfflineDownloadTask> = emptyList(),
    val offlineTotalBytes: Long = 0L,
    val cacheDir: String = "",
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
}

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val _ui = MutableStateFlow(MainUiState())
    val ui: StateFlow<MainUiState> = _ui.asStateFlow()

    private var searchDebounceJob: Job? = null
    private var lastLoadedLyricsTrackId: String = ""
    private var downloadWorkerJob: Job? = null
    private var sleepTimerJob: Job? = null
    private var sleepEndTrackId: String? = null
    private var volumeHudJob: Job? = null
    private var routeDebounceJob: Job? = null
    private var lastHotplugKey: String? = null
    @Volatile
    private var suppressAutoRouteUntilMs: Long = 0L
    private val lastProgressSample = mutableMapOf<String, Pair<Long, Long>>() // trackId -> (bytes, tsMs)
    private var lastUploadSample: Pair<Long, Long>? = null // (bytes, tsMs)

    private val uiPrefs by lazy {
        getApplication<Application>().getSharedPreferences("banksal_ui_prefs", Context.MODE_PRIVATE)
    }

    init {
        loadSavedSearchHistory()
        loadAutoSyncPrefs()
        bootstrap()
        startStatePolling()
    }

    private fun bootstrap() {
        viewModelScope.launch(Dispatchers.IO) {
            val initRes = BanksalNativeBridge.init(getApplication())
            initRes.onSuccess { payload ->
                _ui.update {
                    it.copy(
                        appVersion = payload.version,
                        initialized = true,
                        settings = payload.settings,
                        account = payload.account,
                    )
                }
                refreshOffline()
                refreshDacDevices()
                refreshOutputProfiles()
                syncDetectedOutputRouteOnStart(payload.settings)
                if (payload.account != null) {
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshSavedAccounts()
                    refreshProfileData()
                }
                if (payload.settings.localMusicEnabled && hasAudioStoragePermission()) {
                    scanLocalMusic()
                }
            }.onFailure { err ->
                _ui.update { it.copy(initialized = true, statusMessage = err.message) }
            }
        }
    }

    private fun startStatePolling() {
        viewModelScope.launch(Dispatchers.IO) {
            while (isActive) {
                val st = BanksalNativeBridge.getPlayerState().getOrNull()
                if (st != null) {
                    val curTrack = st.currentTrack
                    val coverMap = _ui.value.coverPaths
                    val newCoverMap = if (
                        curTrack != null &&
                        curTrack.coverHash.isNotEmpty() &&
                        !st.currentCoverPath.isNullOrEmpty() &&
                        !coverMap.containsKey(curTrack.coverHash)
                    ) {
                        coverMap + (curTrack.coverHash to st.currentCoverPath)
                    } else {
                        coverMap
                    }

                    _ui.update { s ->
                        val updatedErr = st.snapshot.lastError ?: s.statusMessage
                        s.copy(
                            player = st,
                            settings = s.settings.copy(volume = st.volume, muted = st.muted),
                            coverPaths = newCoverMap,
                            statusMessage = updatedErr,
                        )
                    }

                    if (curTrack != null && curTrack.id != lastLoadedLyricsTrackId) {
                        val prevSleepTrack = sleepEndTrackId
                        if (
                            _ui.value.sleepTimerMode == SleepTimerMode.END_OF_TRACK &&
                            prevSleepTrack != null &&
                            curTrack.id != prevSleepTrack
                        ) {
                            // Lagu sebelumnya baru saja berakhir -> jalankan aksi Sleep Timer Akhir Lagu
                            cancelSleepTimer()
                            BanksalNativeBridge.pause()
                            BanksalPlaybackService.sync(getApplication())
                            _ui.update { it.copy(statusMessage = "Sleep Timer selesai di akhir lagu.") }
                        }
                        lastLoadedLyricsTrackId = curTrack.id
                        fetchLyricsForTrack(curTrack.id)
                        if (curTrack.coverHash.isNotEmpty() && !newCoverMap.containsKey(curTrack.coverHash)) {
                            prefetchCovers(listOf(curTrack.coverHash))
                        }
                    }
                }
                // Poll progres byte unduhan offline secara real-time hanya jika ada unduhan aktif
                if (_ui.value.offlineDownloads.any { it.stage == DownloadStage.DOWNLOADING }) {
                    val progMap = BanksalNativeBridge.getDownloadProgress().getOrNull()
                    if (!progMap.isNullOrEmpty()) {
                        val nowMs = System.currentTimeMillis()
                        _ui.update { s ->
                            s.copy(
                                offlineDownloads = s.offlineDownloads.map { task ->
                                    val p = progMap[task.track.id]
                                    if (p != null && task.stage == DownloadStage.DOWNLOADING) {
                                        val prev = lastProgressSample[task.track.id]
                                        val speed = if (prev != null && nowMs > prev.second) {
                                            val deltaB = (p.downloadedBytes - prev.first).coerceAtLeast(0L)
                                            val deltaMs = (nowMs - prev.second).coerceAtLeast(1L)
                                            val instant = (deltaB * 1000L) / deltaMs
                                            if (task.bytesPerSec > 0L) (task.bytesPerSec * 6 + instant * 4) / 10 else instant
                                        } else {
                                            task.bytesPerSec
                                        }
                                        lastProgressSample[task.track.id] = p.downloadedBytes to nowMs
                                        task.copy(
                                            downloadedBytes = p.downloadedBytes,
                                            totalBytes = if (p.totalBytes > 0L) p.totalBytes else task.totalBytes,
                                            bytesPerSec = speed,
                                        )
                                    } else task
                                },
                            )
                        }
                    }
                } else if (lastProgressSample.isNotEmpty()) {
                    lastProgressSample.clear()
                }
                // Poll progres upload Personal Vault secara real-time saat unggahan berjalan
                if (_ui.value.vaultUploads.any { it.stage == UploadStage.UPLOADING || it.stage == UploadStage.PROCESSING }) {
                    val up = BanksalNativeBridge.getUploadProgress()
                    if (up != null) {
                        val nowMs = System.currentTimeMillis()
                        val prev = lastUploadSample
                        val speed = if (prev != null && nowMs > prev.second) {
                            val dBytes = (up.uploadedBytes - prev.first).coerceAtLeast(0L)
                            val dMs = (nowMs - prev.second).coerceAtLeast(1L)
                            (dBytes * 1000L) / dMs
                        } else {
                            0L
                        }
                        lastUploadSample = up.uploadedBytes to nowMs
                        val stageEnum = if (up.stage == "processing") UploadStage.PROCESSING else UploadStage.UPLOADING
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map { t ->
                                    if (t.filename == up.filename && (t.stage == UploadStage.UPLOADING || t.stage == UploadStage.PROCESSING)) {
                                        t.copy(
                                            stage = stageEnum,
                                            uploadedBytes = up.uploadedBytes,
                                            totalBytes = if (up.totalBytes > 0L) up.totalBytes else t.totalBytes,
                                            bytesPerSec = if (speed > 0L) speed else t.bytesPerSec,
                                        )
                                    } else t
                                },
                            )
                        }
                    }
                } else if (lastUploadSample != null) {
                    lastUploadSample = null
                }
                delay(350)
            }
        }
    }

    fun clearStatus() = _ui.update { it.copy(statusMessage = null) }

    fun setDockTab(tab: DockTab) {
        _ui.update {
            it.copy(
                dockTab = tab,
                settingsSubpage = if (tab == DockTab.SETTINGS) SettingsSubpage.ROOT else it.settingsSubpage,
            )
        }
        if (tab == DockTab.OFFLINE) refreshOffline()
        if (tab == DockTab.HOME) {
            if (_ui.value.profileStats.totalPlays == 0L && _ui.value.account != null) {
                refreshProfileData()
            }
        }
    }

    fun openBrowseShortcut(scope: String = "all", tab: BrowseTab = BrowseTab.TRACKS, subtab: CollectionsSubtab? = null) {
        _ui.update {
            it.copy(
                dockTab = DockTab.BROWSE,
                browseTab = tab,
                scope = scope,
                detailSheet = null,
                collectionsSubtab = subtab ?: it.collectionsSubtab,
            )
        }
        rebuildVisibleLibrary()
        if (scope == "local") {
            if (_ui.value.localTracks.isEmpty() && _ui.value.settings.localMusicEnabled && hasAudioStoragePermission()) {
                scanLocalMusic()
            }
        } else {
            loadServerLibrary()
        }
        if (tab == BrowseTab.COLLECTIONS) {
            refreshCollections()
        }
    }

    fun setBrowseTab(tab: BrowseTab) {
        _ui.update { it.copy(browseTab = tab, detailSheet = null) }
        if (tab == BrowseTab.COLLECTIONS) {
            refreshCollections()
        }
    }

    fun setCollectionsSubtab(sub: CollectionsSubtab) {
        _ui.update { it.copy(collectionsSubtab = sub) }
        refreshCollections()
    }

    fun setSettingsSubpage(sub: SettingsSubpage) {
        _ui.update { it.copy(settingsSubpage = sub) }
        if (sub == SettingsSubpage.AUDIO) refreshDacDevices()
    }

    fun setNowPlayingOpen(open: Boolean) {
        _ui.update { it.copy(nowPlayingOpen = open) }
    }

    fun setProfileOpen(open: Boolean) {
        _ui.update { it.copy(profileOpen = open) }
        if (open) {
            refreshProfileData()
        }
    }

    fun setAddAccountOpen(open: Boolean) {
        _ui.update { it.copy(addAccountOpen = open, statusMessage = null) }
    }

    fun closeDetailSheet() {
        _ui.update { it.copy(detailSheet = null) }
    }

    // ── Autentikasi ──────────────────────────────────────────────────────────

    fun login(server: String, user: String, pass: String) {
        if (server.isBlank() || user.isBlank() || pass.isEmpty()) {
            _ui.update { it.copy(statusMessage = "Server, username, dan kata sandi wajib diisi.") }
            return
        }
        _ui.update { it.copy(busy = true, statusMessage = null) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.login(server, user, pass)
                .onSuccess { acct ->
                    // Isolasi akun penuh: hentikan service & bersihkan seluruh state akun sebelumnya
                    BanksalPlaybackService.stop(getApplication())
                    cancelSleepTimer()
                    lastLoadedLyricsTrackId = ""
                    _ui.update {
                        it.copy(
                            busy = false,
                            account = acct,
                            addAccountOpen = false,
                            profileOpen = false,
                            nowPlayingOpen = false,
                            detailSheet = null,
                            serverTracks = emptyList(),
                            serverArtists = emptyList(),
                            serverAlbums = emptyList(),
                            visibleTracks = emptyList(),
                            visibleArtists = emptyList(),
                            visibleAlbums = emptyList(),
                            favoriteTracks = emptyList(),
                            playlists = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            vaultQuota = VaultQuota(),
                            profileStats = ProfileStatsPayload(),
                            statusMessage = null,
                        )
                    }
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                }
                .onFailure { err ->
                    _ui.update { it.copy(busy = false, statusMessage = err.message ?: "Login gagal") }
                }
        }
    }

    fun loginToken(server: String, token: String) {
        if (server.isBlank() || token.isBlank()) {
            _ui.update { it.copy(statusMessage = "Server dan token bks_pat_ wajib diisi.") }
            return
        }
        _ui.update { it.copy(busy = true, statusMessage = null) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.loginToken(server, token)
                .onSuccess { acct ->
                    // Isolasi akun penuh: hentikan service & bersihkan seluruh state akun sebelumnya
                    BanksalPlaybackService.stop(getApplication())
                    cancelSleepTimer()
                    lastLoadedLyricsTrackId = ""
                    _ui.update {
                        it.copy(
                            busy = false,
                            account = acct,
                            addAccountOpen = false,
                            profileOpen = false,
                            nowPlayingOpen = false,
                            detailSheet = null,
                            serverTracks = emptyList(),
                            serverArtists = emptyList(),
                            serverAlbums = emptyList(),
                            visibleTracks = emptyList(),
                            visibleArtists = emptyList(),
                            visibleAlbums = emptyList(),
                            favoriteTracks = emptyList(),
                            playlists = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            vaultQuota = VaultQuota(),
                            profileStats = ProfileStatsPayload(),
                            statusMessage = null,
                        )
                    }
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                }
                .onFailure { err ->
                    _ui.update { it.copy(busy = false, statusMessage = err.message ?: "Token tidak valid") }
                }
        }
    }

    fun logout() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.logout()
            BanksalPlaybackService.stop(getApplication())
            lastLoadedLyricsTrackId = ""
            _ui.update {
                it.copy(
                    account = null,
                    nowPlayingOpen = false,
                    profileOpen = false,
                    addAccountOpen = false,
                    detailSheet = null,
                    serverTracks = emptyList(),
                    serverArtists = emptyList(),
                    serverAlbums = emptyList(),
                    visibleTracks = emptyList(),
                    visibleArtists = emptyList(),
                    visibleAlbums = emptyList(),
                    lyrics = emptyList(),
                    plainLyrics = "",
                    player = PlayerStatePayload(),
                    vaultQuota = VaultQuota(),
                )
            }
        }
    }

    // ── Pustaka & Musik Lokal ────────────────────────────────────────────────

    fun setScope(scope: String) {
        _ui.update { it.copy(scope = scope, detailSheet = null) }
        rebuildVisibleLibrary()
        if (scope == "local") {
            if (_ui.value.localTracks.isEmpty() && _ui.value.settings.localMusicEnabled && hasAudioStoragePermission()) {
                scanLocalMusic()
            }
        } else {
            loadServerLibrary()
        }
    }

    fun onSearchQueryChanged(q: String) {
        _ui.update { it.copy(searchQuery = q) }
        rebuildVisibleLibrary()
        searchDebounceJob?.cancel()
        searchDebounceJob = viewModelScope.launch {
            delay(320)
            if (_ui.value.scope != "local") {
                loadServerLibrary()
            }
        }
    }

    fun setSortMode(mode: BrowseSortMode) {
        if (_ui.value.sortMode == mode) return
        _ui.update { it.copy(sortMode = mode) }
        rebuildVisibleLibrary()
    }

    fun toggleHiResOnly() {
        _ui.update { it.copy(hiResOnly = !it.hiResOnly) }
        rebuildVisibleLibrary()
    }

    fun commitSearchHistory(query: String = _ui.value.searchQuery) {
        val next = recordSearchHistory(_ui.value.searchHistory, query)
        if (next == _ui.value.searchHistory) return
        _ui.update { it.copy(searchHistory = next) }
        saveSearchHistory(next)
    }

    fun removeSearchHistoryItem(query: String) {
        val next = _ui.value.searchHistory.filterNot { it.equals(query, ignoreCase = true) }
        _ui.update { it.copy(searchHistory = next) }
        saveSearchHistory(next)
    }

    fun clearSearchHistory() {
        if (_ui.value.searchHistory.isEmpty()) return
        _ui.update { it.copy(searchHistory = emptyList()) }
        saveSearchHistory(emptyList())
    }

    private fun loadSavedSearchHistory() {
        val raw = uiPrefs.getString("search_history_json", null) ?: return
        val parsed = runCatching {
            val arr = org.json.JSONArray(raw)
            List(arr.length()) { idx -> arr.optString(idx) }.filter { it.isNotBlank() }.take(8)
        }.getOrDefault(emptyList())
        if (parsed.isNotEmpty()) {
            _ui.update { it.copy(searchHistory = parsed) }
        }
    }

    private fun saveSearchHistory(list: List<String>) {
        val arr = org.json.JSONArray()
        list.forEach { arr.put(it) }
        uiPrefs.edit().putString("search_history_json", arr.toString()).apply()
    }

    fun refreshLibrary() {
        val st = _ui.value
        if (st.scope == "local" || (st.scope == "all" && st.settings.localMusicEnabled && hasAudioStoragePermission())) {
            scanLocalMusic()
        }
        if (st.scope != "local") {
            loadServerLibrary()
            loadVaultQuota()
            refreshCollections()
        }
    }

    fun pullToRefresh(tab: DockTab) {
        _ui.update { it.copy(isPullRefreshing = true) }
        when (tab) {
            DockTab.HOME -> {
                refreshLibrary()
                refreshProfileData()
            }
            DockTab.BROWSE -> refreshLibrary()
            DockTab.OFFLINE -> refreshOffline()
            DockTab.SETTINGS -> refreshDacDevices()
        }
        viewModelScope.launch {
            delay(750)
            _ui.update { it.copy(isPullRefreshing = false) }
        }
    }

    fun refreshSavedAccounts() {
        viewModelScope.launch(Dispatchers.IO) {
            val accts = BanksalNativeBridge.listAccounts().getOrDefault(emptyList())
            _ui.update { it.copy(savedAccounts = accts) }
        }
    }

    // ── Sleep Timer dengan Fade-Out 5 Detik (Fase 7) ─────────────────────────

    fun startSleepTimerMinutes(minutes: Int) {
        sleepTimerJob?.cancel()
        sleepEndTrackId = null
        if (minutes <= 0) {
            cancelSleepTimer()
            return
        }
        val totalSecs = minutes * 60
        _ui.update {
            it.copy(
                sleepTimerMode = SleepTimerMode.COUNTDOWN,
                sleepTimerRemainingSecs = totalSecs,
                statusMessage = "Sleep Timer aktif: $minutes menit.",
            )
        }
        sleepTimerJob = viewModelScope.launch(Dispatchers.IO) {
            var remaining = totalSecs
            var originalVol: Float? = null
            while (isActive && remaining > 0) {
                delay(1000)
                remaining--
                _ui.update { it.copy(sleepTimerRemainingSecs = remaining) }
                // Fade-out lembut 5 detik terakhir (jika volume tidak dikunci hardware Bit-Perfect)
                val st = _ui.value
                val canFade = !st.player.snapshot.bitPerfectActive || st.settings.bitPerfectAppVolume
                if (remaining in 1..5 && canFade) {
                    if (originalVol == null) originalVol = st.settings.volume
                    val factor = remaining / 5f
                    BanksalNativeBridge.setVolume((originalVol * factor).coerceIn(0f, 1f))
                }
            }
            if (isActive) {
                BanksalNativeBridge.focusLossRelease()
                originalVol?.let { BanksalNativeBridge.setVolume(it) }
                BanksalPlaybackService.sync(getApplication())
                _ui.update {
                    it.copy(
                        sleepTimerMode = SleepTimerMode.OFF,
                        sleepTimerRemainingSecs = 0,
                        statusMessage = "Sleep Timer selesai — pemutaran dijeda & DAC dilepas.",
                    )
                }
            }
        }
    }

    fun startSleepTimerEndOfTrack() {
        sleepTimerJob?.cancel()
        val curId = _ui.value.player.currentTrack?.id
        if (curId == null) {
            _ui.update { it.copy(statusMessage = "Putar lagu terlebih dahulu untuk timer akhir lagu.") }
            return
        }
        sleepEndTrackId = curId
        _ui.update {
            it.copy(
                sleepTimerMode = SleepTimerMode.END_OF_TRACK,
                sleepTimerRemainingSecs = 0,
                statusMessage = "Pemutaran akan berhenti setelah lagu ini selesai.",
            )
        }
    }

    fun cancelSleepTimer() {
        sleepTimerJob?.cancel()
        sleepTimerJob = null
        sleepEndTrackId = null
        _ui.update {
            it.copy(
                sleepTimerMode = SleepTimerMode.OFF,
                sleepTimerRemainingSecs = 0,
            )
        }
    }

    // ── 10-Band Equalizer (Fase 7) ───────────────────────────────────────────

    fun setEqEnabled(enabled: Boolean) {
        updateSettings { it.copy(eqEnabled = enabled) }
    }

    fun setEqPreset(preset: String) {
        val (preamp, bands) = when (preset) {
            "harman" -> -1.5f to listOf(2.5f, 3.0f, 1.5f, 0f, -0.5f, 0f, 1.5f, 2.5f, 1.5f, 0.5f)
            "warm_vocal" -> -1.0f to listOf(1.5f, 1.0f, 0.5f, 0.5f, 1.5f, 2.5f, 2.0f, 0.5f, -0.5f, -1.0f)
            "bass_boost" -> -3.0f to listOf(5.0f, 4.5f, 3.0f, 1.0f, 0f, 0f, 0.5f, 1.0f, 1.0f, 0.5f)
            "acoustic" -> -1.0f to listOf(1.0f, 1.5f, 1.0f, 0f, 1.0f, 1.5f, 2.0f, 2.5f, 2.0f, 1.5f)
            else -> 0f to List(10) { 0f }
        }
        updateSettings {
            it.copy(
                eqPreset = preset,
                eqPreampDb = preamp,
                eqBands = bands,
            )
        }
    }

    fun setEqPreamp(db: Float) {
        updateSettings { it.copy(eqPreampDb = db.coerceIn(-12f, 6f), eqPreset = "custom") }
    }

    fun setEqBand(index: Int, db: Float) {
        if (index !in 0..9) return
        updateSettings { s ->
            val next = s.eqBands.toMutableList()
            while (next.size < 10) next.add(0f)
            next[index] = db.coerceIn(-12f, 12f)
            s.copy(eqBands = next, eqPreset = "custom")
        }
    }

    // ── Parametric EQ / AutoEQ, Crossfeed & Balance L/R (Fase 10) ───────────

    fun setEqMode(mode: String) {
        val norm = if (mode.equals("peq", ignoreCase = true)) "peq" else "geq"
        updateSettings { it.copy(eqMode = norm) }
    }

    fun importAutoEqTxt(rawText: String, profileName: String = "") {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.parseAutoEq(rawText, profileName).onSuccess { res ->
                updateSettings { s ->
                    s.copy(
                        eqEnabled = true,
                        eqMode = "peq",
                        eqPreset = "custom",
                        eqPreampDb = res.preampDb.coerceIn(-18f, 12f),
                        peqProfileName = res.name,
                        peqFilters = res.filters.take(12),
                    )
                }
                _ui.update {
                    it.copy(
                        statusMessage = "AutoEQ \"${res.name}\" dimuat (${res.filters.size} filter).",
                    )
                }
            }.onFailure { err ->
                _ui.update { it.copy(statusMessage = err.message ?: "Gagal membaca file AutoEQ.") }
            }
        }
    }

    fun togglePeqFilter(index: Int, enabled: Boolean) {
        updateSettings { s ->
            if (index !in s.peqFilters.indices) return@updateSettings s
            val updated = s.peqFilters.toMutableList()
            updated[index] = updated[index].copy(enabled = enabled)
            s.copy(peqFilters = updated, eqMode = "peq", eqPreset = "custom")
        }
    }

    fun setPeqFilterGain(index: Int, gainDb: Float) {
        updateSettings { s ->
            if (index !in s.peqFilters.indices) return@updateSettings s
            val updated = s.peqFilters.toMutableList()
            updated[index] = updated[index].copy(gainDb = gainDb.coerceIn(-18f, 18f))
            s.copy(peqFilters = updated, eqMode = "peq", eqPreset = "custom")
        }
    }

    fun setBalanceLrDb(db: Float) {
        updateSettings { it.copy(balanceLrDb = db.coerceIn(-6f, 6f)) }
    }

    fun setCrossfeedEnabled(enabled: Boolean) {
        updateSettings { it.copy(crossfeedEnabled = enabled) }
    }

    fun setCrossfeedLevel(level: Float) {
        updateSettings { it.copy(crossfeedLevel = level.coerceIn(0f, 1f)) }
    }

    // ── Koleksi (Favorit & Playlist) ─────────────────────────────────────────

    fun refreshCollections() {
        if (_ui.value.account == null) return
        _ui.update { it.copy(collectionsLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val favs = BanksalNativeBridge.listFavorites().getOrNull()
            val pls = BanksalNativeBridge.listPlaylists().getOrNull()
            _ui.update { s ->
                s.copy(
                    collectionsLoading = false,
                    favoriteTracks = favs ?: s.favoriteTracks,
                    playlists = pls ?: s.playlists,
                )
            }
            if (!favs.isNullOrEmpty()) {
                prefetchCovers(favs.map { it.coverHash }.distinct().take(40))
            }
            runAutoSyncIfEligible(force = false)
        }
    }

    // ── Auto-Sync Offline Playlist & Favorit (Fase 12) ──────────────────────

    private fun loadAutoSyncPrefs() {
        val cfg = AutoSyncPrefs.load(getApplication())
        _ui.update {
            it.copy(
                autoSyncFavorites = cfg.syncFavorites,
                autoSyncPlaylistIds = cfg.syncedPlaylistIds,
                autoSyncWifiOnly = cfg.wifiOnly,
                autoSyncCleanupRemoved = cfg.cleanupRemoved,
            )
        }
    }

    private fun persistAutoSyncPrefs(managedTrackIds: Set<String>? = null) {
        val app = getApplication<Application>()
        val st = _ui.value
        val existing = AutoSyncPrefs.load(app)
        AutoSyncPrefs.save(
            app,
            AutoSyncPrefs.Config(
                syncFavorites = st.autoSyncFavorites,
                syncedPlaylistIds = st.autoSyncPlaylistIds,
                wifiOnly = st.autoSyncWifiOnly,
                cleanupRemoved = st.autoSyncCleanupRemoved,
                managedTrackIds = managedTrackIds ?: existing.managedTrackIds,
            ),
        )
    }

    fun toggleAutoSyncFavorites() {
        val next = !_ui.value.autoSyncFavorites
        _ui.update {
            it.copy(
                autoSyncFavorites = next,
                statusMessage = if (next) "Auto-Sync Offline Favorit diaktifkan." else "Auto-Sync Offline Favorit dimatikan.",
            )
        }
        persistAutoSyncPrefs()
        if (next) runAutoSyncIfEligible(force = false)
    }

    fun toggleAutoSyncPlaylist(playlistId: String) {
        val cur = _ui.value.autoSyncPlaylistIds
        val enable = playlistId !in cur
        val next = if (enable) cur + playlistId else cur - playlistId
        _ui.update {
            it.copy(
                autoSyncPlaylistIds = next,
                statusMessage = if (enable) "Playlist ditandai Auto-Sync Offline." else "Auto-Sync Offline playlist dimatikan.",
            )
        }
        persistAutoSyncPrefs()
        if (enable) runAutoSyncIfEligible(force = false)
    }

    fun setAutoSyncWifiOnly(enabled: Boolean) {
        _ui.update { it.copy(autoSyncWifiOnly = enabled) }
        persistAutoSyncPrefs()
        if (!enabled) runAutoSyncIfEligible(force = false)
    }

    fun setAutoSyncCleanupRemoved(enabled: Boolean) {
        _ui.update { it.copy(autoSyncCleanupRemoved = enabled) }
        persistAutoSyncPrefs()
    }

    fun runAutoSyncIfEligible(force: Boolean = false) {
        val app = getApplication<Application>()
        val st = _ui.value
        if (st.account == null) return
        if (!st.autoSyncFavorites && st.autoSyncPlaylistIds.isEmpty()) return
        if (!force && st.autoSyncWifiOnly && !AutoSyncPrefs.isOnWifi(app)) {
            return
        }

        viewModelScope.launch(Dispatchers.IO) {
            val desired = mutableListOf<PlayerTrack>()
            if (st.autoSyncFavorites) {
                desired.addAll(BanksalNativeBridge.listFavorites().getOrNull() ?: st.favoriteTracks)
            }
            for (pid in st.autoSyncPlaylistIds) {
                BanksalNativeBridge.getPlaylist(pid).getOrNull()?.let { detail ->
                    desired.addAll(detail.tracks)
                }
            }

            val cachedIds = _ui.value.cachedTrackIds
            val existingCfg = AutoSyncPrefs.load(app)
            val plan = computeAutoSyncPlan(
                desiredTracks = desired,
                cachedIds = cachedIds,
                managedIds = existingCfg.managedTrackIds,
                cleanupRemoved = st.autoSyncCleanupRemoved,
            )

            persistAutoSyncPrefs(managedTrackIds = plan.nextManagedIds)

            if (plan.toRemoveIds.isNotEmpty()) {
                for (rid in plan.toRemoveIds) {
                    val path = _ui.value.offlineEntries.firstOrNull { it.track.id == rid }?.localPath
                    if (!path.isNullOrBlank()) {
                        OfflineMusicStorage.deletePublicMusicEntry(app, path)
                    }
                    BanksalNativeBridge.removeOffline(rid)
                }
                refreshOffline()
            }

            if (plan.toDownload.isNotEmpty()) {
                viewModelScope.launch(Dispatchers.Main) {
                    downloadTracksOfflineBatch(plan.toDownload)
                }
            }
        }
    }

    fun openPlaylist(playlist: PlaylistSummary) {
        _ui.update {
            it.copy(
                detailSheet = DetailSheetState(
                    title = playlist.name,
                    subtitle = "${playlist.trackCount} lagu · Playlist",
                    loading = true,
                    playlistId = playlist.id,
                ),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.getPlaylist(playlist.id)
                .onSuccess { detail ->
                    _ui.update {
                        it.copy(
                            detailSheet = DetailSheetState(
                                title = detail.playlist.name,
                                subtitle = "${detail.tracks.size} lagu · Playlist",
                                tracks = detail.tracks,
                                loading = false,
                                playlistId = detail.playlist.id,
                            ),
                        )
                    }
                    prefetchCovers(detail.tracks.map { it.coverHash }.distinct())
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            detailSheet = DetailSheetState(
                                title = playlist.name,
                                subtitle = "Playlist",
                                tracks = emptyList(),
                                loading = false,
                                playlistId = playlist.id,
                            ),
                            statusMessage = err.message,
                        )
                    }
                }
        }
    }

    fun createPlaylist(name: String, description: String = "") {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.createPlaylist(trimmed, description)
                .onSuccess { pl ->
                    _ui.update { s ->
                        s.copy(
                            playlists = listOf(pl) + s.playlists.filterNot { it.id == pl.id },
                            statusMessage = "Playlist \"${pl.name}\" dibuat.",
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal membuat playlist") }
                }
        }
    }

    fun deletePlaylist(playlistId: String) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.deletePlaylist(playlistId)
                .onSuccess {
                    _ui.update { s ->
                        s.copy(
                            playlists = s.playlists.filterNot { it.id == playlistId },
                            detailSheet = if (s.detailSheet?.playlistId == playlistId) null else s.detailSheet,
                            statusMessage = "Playlist dihapus.",
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menghapus playlist") }
                }
        }
    }

    fun openAddToPlaylist(track: PlayerTrack) {
        if (track.id.startsWith("local::")) {
            _ui.update { it.copy(statusMessage = "Lagu lokal belum bisa ditambahkan ke playlist server.") }
            return
        }
        _ui.update { it.copy(addToPlaylistTarget = track) }
        if (_ui.value.playlists.isEmpty()) {
            refreshCollections()
        }
    }

    fun dismissAddToPlaylist() {
        _ui.update { it.copy(addToPlaylistTarget = null) }
    }

    fun addTrackToPlaylist(playlistId: String, track: PlayerTrack) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.addTrackToPlaylist(playlistId, track.id)
                .onSuccess {
                    val plName = _ui.value.playlists.firstOrNull { it.id == playlistId }?.name ?: "Playlist"
                    _ui.update { s ->
                        s.copy(
                            addToPlaylistTarget = null,
                            statusMessage = "\"${track.title}\" ditambahkan ke $plName.",
                        )
                    }
                    refreshCollections()
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menambah ke playlist") }
                }
        }
    }

    fun removeTrackFromPlaylist(playlistId: String, position: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.removeTrackFromPlaylist(playlistId, position)
                .onSuccess {
                    val curSheet = _ui.value.detailSheet
                    if (curSheet?.playlistId == playlistId) {
                        val pl = _ui.value.playlists.firstOrNull { it.id == playlistId }
                            ?: PlaylistSummary(id = playlistId, name = curSheet.title)
                        openPlaylist(pl)
                    }
                    refreshCollections()
                    _ui.update { it.copy(statusMessage = "Lagu dihapus dari playlist.") }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menghapus dari playlist") }
                }
        }
    }

    fun playTracksShuffled(tracks: List<PlayerTrack>) {
        if (tracks.isEmpty()) return
        val shuffled = tracks.shuffled()
        playTracks(shuffled, 0)
    }

    // ── Profil, Statistik Nyata, Multi-Akun & Upload Personal Vault (Fase 6) ─

    fun refreshProfileData() {
        _ui.update { it.copy(profileStatsLoading = true, vaultTracksLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val accts = BanksalNativeBridge.listAccounts().getOrDefault(emptyList())
            val quota = BanksalNativeBridge.vaultQuota().getOrNull()
            val stats = BanksalNativeBridge.getProfileStats().getOrNull()
            val vaultLib = BanksalNativeBridge.loadLibrary("personal", "").getOrNull()
            _ui.update { s ->
                s.copy(
                    savedAccounts = accts,
                    vaultQuota = quota ?: s.vaultQuota,
                    profileStats = stats ?: s.profileStats,
                    profileStatsLoading = false,
                    vaultTracks = vaultLib?.tracks ?: s.vaultTracks,
                    vaultTracksLoading = false,
                )
            }
            if (stats != null && stats.topSongs.isNotEmpty()) {
                prefetchCovers(stats.topSongs.map { it.track.coverHash }.distinct())
            }
            if (vaultLib != null && vaultLib.tracks.isNotEmpty()) {
                prefetchCovers(vaultLib.tracks.map { it.coverHash }.distinct().take(40))
            }
        }
    }

    fun deleteVaultTrack(track: PlayerTrack, deleteFile: Boolean = true) {
        viewModelScope.launch(Dispatchers.IO) {
            val cachedPath = _ui.value.offlineEntries.firstOrNull { it.track.id == track.id }?.localPath
            BanksalNativeBridge.deleteVaultTrack(track.id, deleteFile)
                .onSuccess { res ->
                    if (!cachedPath.isNullOrBlank()) {
                        OfflineMusicStorage.deletePublicMusicEntry(getApplication(), cachedPath)
                    }
                    _ui.update { s ->
                        val nextQuota = s.vaultQuota.copy(usedBytes = res.usedBytes)
                        s.copy(
                            vaultQuota = nextQuota,
                            vaultTracks = s.vaultTracks.filterNot { it.id == track.id },
                            serverTracks = s.serverTracks.filterNot { it.id == track.id },
                            favoriteTracks = s.favoriteTracks.filterNot { it.id == track.id },
                            offlineEntries = s.offlineEntries.filterNot { it.track.id == track.id },
                            inspectedTrack = if (s.inspectedTrack?.id == track.id) null else s.inspectedTrack,
                            detailSheet = s.detailSheet?.copy(tracks = s.detailSheet.tracks.filterNot { it.id == track.id }),
                            statusMessage = "\"${track.title}\" dihapus dari Personal Vault.",
                        )
                    }
                    rebuildVisibleLibrary()
                    loadVaultQuota()
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menghapus lagu dari Vault.") }
                }
        }
    }

    fun updateVaultTrackMetadata(
        track: PlayerTrack,
        title: String,
        artist: String,
        album: String,
        trackNo: Int,
    ) {
        val cleanTitle = title.trim()
        if (cleanTitle.isEmpty()) {
            _ui.update { it.copy(statusMessage = "Judul lagu wajib diisi.") }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.updateVaultTrackMetadata(
                trackId = track.id,
                title = cleanTitle,
                artist = artist.trim(),
                album = album.trim(),
                trackNo = trackNo.coerceAtLeast(0),
            ).onSuccess { res ->
                fun patch(list: List<PlayerTrack>) = list.map { t ->
                    if (t.id == track.id) {
                        t.copy(
                            title = res.title,
                            artist = res.artist,
                            album = res.album,
                            trackNo = res.trackNo,
                        )
                    } else t
                }
                val note = if (res.syncedToServer) {
                    "Metadata \"${res.title}\" diperbarui di server Vault."
                } else {
                    "Tersimpan di perangkat (endpoint edit metadata server belum aktif)."
                }
                _ui.update { s ->
                    s.copy(
                        vaultTracks = patch(s.vaultTracks),
                        serverTracks = patch(s.serverTracks),
                        favoriteTracks = patch(s.favoriteTracks),
                        detailSheet = s.detailSheet?.copy(tracks = patch(s.detailSheet.tracks)),
                        inspectedTrack = s.inspectedTrack?.let {
                            if (it.id == track.id) it.copy(title = res.title, artist = res.artist, album = res.album, trackNo = res.trackNo) else it
                        },
                        statusMessage = note,
                    )
                }
                rebuildVisibleLibrary()
            }.onFailure { err ->
                _ui.update { it.copy(statusMessage = err.message ?: "Gagal memperbarui metadata.") }
            }
        }
    }

    fun switchAccount(accountId: String) {
        if (_ui.value.account?.id == accountId) return
        viewModelScope.launch(Dispatchers.IO) {
            BanksalPlaybackService.stop(getApplication())
            BanksalNativeBridge.switchAccount(accountId)
                .onSuccess { acct ->
                    lastLoadedLyricsTrackId = ""
                    _ui.update { s ->
                        s.copy(
                            account = acct,
                            nowPlayingOpen = false,
                            detailSheet = null,
                            serverTracks = emptyList(),
                            serverArtists = emptyList(),
                            serverAlbums = emptyList(),
                            favoriteTracks = emptyList(),
                            playlists = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            profileStats = ProfileStatsPayload(),
                            statusMessage = "Beralih ke akun ${acct.username}.",
                        )
                    }
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal mengganti akun") }
                }
        }
    }

    fun removeSavedAccount(accountId: String) {
        val wasActive = _ui.value.account?.id == accountId
        viewModelScope.launch(Dispatchers.IO) {
            if (wasActive) {
                BanksalPlaybackService.stop(getApplication())
            }
            BanksalNativeBridge.removeAccount(accountId)
                .onSuccess { remaining ->
                    if (wasActive) {
                        lastLoadedLyricsTrackId = ""
                        _ui.update {
                            it.copy(
                                account = null,
                                savedAccounts = remaining,
                                profileOpen = false,
                                nowPlayingOpen = false,
                                detailSheet = null,
                                player = PlayerStatePayload(),
                            )
                        }
                    } else {
                        _ui.update {
                            it.copy(
                                savedAccounts = remaining,
                                statusMessage = "Akun tersimpan dihapus.",
                            )
                        }
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menghapus akun") }
                }
        }
    }

    fun dismissUploadTask(taskId: String) {
        val target = _ui.value.vaultUploads.firstOrNull { it.id == taskId }
        if (target != null && target.localPath.isNotBlank()) {
            runCatching { File(target.localPath).delete() }
        }
        _ui.update { s -> s.copy(vaultUploads = s.vaultUploads.filterNot { it.id == taskId }) }
    }

    fun retryVaultUpload(taskId: String) {
        val task = _ui.value.vaultUploads.firstOrNull { it.id == taskId } ?: return
        val file = File(task.localPath)
        if (task.localPath.isBlank() || !file.isFile) {
            _ui.update { it.copy(statusMessage = "Berkas sementara tidak ditemukan. Silakan pilih ulang berkas.") }
            return
        }
        val realSize = file.length()
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id == taskId) {
                        it.copy(
                            stage = UploadStage.UPLOADING,
                            uploadedBytes = 0L,
                            totalBytes = realSize,
                            errorMessage = null,
                        )
                    } else it
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val res = BanksalNativeBridge.uploadVaultFile(file.absolutePath, task.filename)
            lastUploadSample = null
            res.onSuccess {
                runCatching { file.delete() }
                _ui.update { s ->
                    s.copy(
                        vaultUploads = s.vaultUploads.map {
                            if (it.id == taskId) {
                                it.copy(
                                    stage = UploadStage.DONE,
                                    uploadedBytes = realSize,
                                    totalBytes = realSize,
                                    localPath = "",
                                )
                            } else it
                        },
                        statusMessage = "\"${task.filename}\" berhasil diunggah ke Vault Pribadi.",
                    )
                }
                loadVaultQuota()
                loadServerLibrary()
                refreshProfileData()
            }.onFailure { err ->
                _ui.update { s ->
                    s.copy(
                        vaultUploads = s.vaultUploads.map {
                            if (it.id == taskId) {
                                it.copy(
                                    stage = UploadStage.FAILED,
                                    errorMessage = err.message ?: "Gagal mengunggah ulang",
                                )
                            } else it
                        },
                    )
                }
            }
        }
    }

    fun uploadVaultUris(uris: List<Uri>) {
        if (uris.isEmpty()) return
        val app = getApplication<Application>()
        val resolver = app.contentResolver

        val tasks = uris.map { uri ->
            val displayName = resolveDisplayName(resolver, uri) ?: "track_${System.currentTimeMillis()}.flac"
            val size = resolveFileSize(resolver, uri)
            val id = UUID.randomUUID().toString()
            Triple(id, uri, VaultUploadTask(id = id, filename = displayName, stage = UploadStage.QUEUED, totalBytes = size))
        }

        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads + tasks.map { it.third },
                statusMessage = "${tasks.size} berkas siap diunggah ke Vault Pribadi.",
            )
        }

        viewModelScope.launch(Dispatchers.IO) {
            val tmpDir = File(app.cacheDir, "vault_upload_tmp").apply { mkdirs() }
            var successCount = 0
            for ((taskId, uri, initialTask) in tasks) {
                val lower = initialTask.filename.lowercase()
                if (!(lower.endsWith(".flac") || lower.endsWith(".m4a") || lower.endsWith(".alac"))) {
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.FAILED,
                                        errorMessage = "Format hanya mendukung .flac, .m4a, atau .alac",
                                    )
                                } else it
                            },
                        )
                    }
                    continue
                }

                _ui.update { s ->
                    s.copy(
                        vaultUploads = s.vaultUploads.map {
                            if (it.id == taskId) it.copy(stage = UploadStage.PREPARING) else it
                        },
                    )
                }

                val safeName = initialTask.filename.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                val tmpFile = File(tmpDir, "${taskId}_$safeName")
                val copiedOk = try {
                    resolver.openInputStream(uri)?.use { inp ->
                        tmpFile.outputStream().use { out -> inp.copyTo(out) }
                    } != null && tmpFile.isFile && tmpFile.length() > 0L
                } catch (_: Throwable) {
                    false
                }

                if (!copiedOk) {
                    tmpFile.delete()
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) it.copy(stage = UploadStage.FAILED, errorMessage = "Gagal membaca berkas dari perangkat") else it
                            },
                        )
                    }
                    continue
                }

                val realSize = tmpFile.length()
                _ui.update { s ->
                    s.copy(
                        vaultUploads = s.vaultUploads.map {
                            if (it.id == taskId) it.copy(stage = UploadStage.UPLOADING, totalBytes = realSize) else it
                        },
                    )
                }

                val uploadRes = BanksalNativeBridge.uploadVaultFile(tmpFile.absolutePath, initialTask.filename)
                lastUploadSample = null

                uploadRes
                    .onSuccess {
                        tmpFile.delete()
                        successCount++
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map {
                                    if (it.id == taskId) {
                                        it.copy(
                                            stage = UploadStage.DONE,
                                            uploadedBytes = realSize,
                                            totalBytes = realSize,
                                            localPath = "",
                                        )
                                    } else it
                                },
                            )
                        }
                    }
                    .onFailure { err ->
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map {
                                    if (it.id == taskId) {
                                        it.copy(
                                            stage = UploadStage.FAILED,
                                            errorMessage = err.message ?: "Gagal mengunggah",
                                            localPath = tmpFile.absolutePath,
                                        )
                                    } else it
                                },
                            )
                        }
                    }
            }

            if (successCount > 0) {
                loadVaultQuota()
                loadServerLibrary()
                _ui.update { it.copy(statusMessage = "$successCount berkas berhasil diunggah ke Vault Pribadi.") }
            }
        }
    }

    private fun resolveDisplayName(resolver: android.content.ContentResolver, uri: Uri): String? {
        return try {
            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
        } catch (_: Throwable) {
            uri.lastPathSegment
        }
    }

    private fun resolveFileSize(resolver: android.content.ContentResolver, uri: Uri): Long {
        return try {
            resolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getLong(0) else 0L
            } ?: 0L
        } catch (_: Throwable) {
            0L
        }
    }

    private fun loadVaultQuota() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.vaultQuota().onSuccess { q ->
                _ui.update { it.copy(vaultQuota = q) }
            }
        }
    }

    private fun loadServerLibrary() {
        val sc = _ui.value.scope
        val q = _ui.value.searchQuery
        _ui.update { it.copy(libraryLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.loadLibrary(sc, q)
                .onSuccess { lib ->
                    _ui.update {
                        it.copy(
                            libraryLoading = false,
                            serverTracks = lib.tracks,
                            serverArtists = lib.artists,
                            serverAlbums = lib.albums,
                        )
                    }
                    rebuildVisibleLibrary()
                    val hashes = (lib.tracks.map { it.coverHash } + lib.albums.map { it.coverHash })
                        .filter { it.isNotEmpty() }
                        .distinct()
                        .take(80)
                    prefetchCovers(hashes)
                }
                .onFailure { err ->
                    _ui.update { it.copy(libraryLoading = false, statusMessage = err.message) }
                    rebuildVisibleLibrary()
                }
        }
    }

    fun hasAudioStoragePermission(): Boolean {
        val perm = if (Build.VERSION.SDK_INT >= 33) {
            android.Manifest.permission.READ_MEDIA_AUDIO
        } else {
            android.Manifest.permission.READ_EXTERNAL_STORAGE
        }
        return ContextCompat.checkSelfPermission(getApplication(), perm) == PackageManager.PERMISSION_GRANTED
    }

    fun scanLocalMusic() {
        val s = _ui.value.settings
        if (!s.localMusicEnabled) {
            _ui.update { it.copy(localTracks = emptyList(), localScanStatus = "Musik lokal dinonaktifkan.") }
            rebuildVisibleLibrary()
            return
        }
        if (!hasAudioStoragePermission()) {
            _ui.update {
                it.copy(localScanStatus = "Izin penyimpanan audio diperlukan sebelum memindai musik lokal.")
            }
            return
        }
        val minSecs = if (s.localSkipShortEnabled) s.localMinDurationSecs else 0
        _ui.update { it.copy(localScanStatus = "Memindai file musik lokal...") }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.scanLocalMusic(s.localMusicMode, s.localMusicFolder, minSecs)
                .onSuccess { tracks ->
                    val msg = when {
                        tracks.isEmpty() && minSecs > 0 ->
                            "Tidak ada file audio ≥ $minSecs detik pada folder terpilih."
                        tracks.isEmpty() ->
                            "Tidak ada file audio ditemukan pada folder terpilih."
                        minSecs > 0 ->
                            "${tracks.size} lagu lokal ditemukan (filter < $minSecs dtk aktif)."
                        else ->
                            "${tracks.size} lagu lokal ditemukan (semua durasi)."
                    }
                    _ui.update { it.copy(localTracks = tracks, localScanStatus = msg) }
                    rebuildVisibleLibrary()
                    val hashes = tracks.map { it.coverHash }.filter { it.isNotEmpty() }.distinct().take(80)
                    prefetchCovers(hashes)
                }
                .onFailure { err ->
                    _ui.update { it.copy(localScanStatus = "Gagal memindai: ${err.message}") }
                }
        }
    }

    fun onFolderPickedFromSaf(treeUri: Uri) {
        val resolved = resolveTreeUriToPath(treeUri)
        if (resolved != null) {
            updateSettings {
                it.copy(
                    localMusicEnabled = true,
                    localMusicMode = "custom",
                    localMusicFolder = resolved,
                )
            }
            scanLocalMusic()
        } else {
            _ui.update { it.copy(statusMessage = "Folder tidak dapat dipetakan ke penyimpanan lokal.") }
        }
    }

    private fun resolveTreeUriToPath(treeUri: Uri): String? {
        return try {
            val docId = DocumentsContract.getTreeDocumentId(treeUri)
            val parts = docId.split(":")
            if (parts.isEmpty()) return null
            val volume = parts[0]
            val rel = parts.getOrNull(1).orEmpty().trimStart('/')
            if (volume.equals("primary", ignoreCase = true)) {
                if (rel.isEmpty()) "/storage/emulated/0" else "/storage/emulated/0/$rel"
            } else {
                if (rel.isEmpty()) "/storage/$volume" else "/storage/$volume/$rel"
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun rebuildVisibleLibrary() {
        val st = _ui.value
        val scope = st.scope
        val q = st.searchQuery.trim().lowercase()

        fun match(title: String, artist: String, album: String): Boolean {
            if (q.isEmpty()) return true
            return title.lowercase().contains(q) ||
                artist.lowercase().contains(q) ||
                album.lowercase().contains(q)
        }

        val filteredLocal = if (st.settings.localMusicEnabled) {
            st.localTracks.filter { match(it.title, it.artist, it.album) }
        } else {
            emptyList()
        }

        val rawTracks = buildList {
            if (scope != "local") {
                addAll(st.serverTracks.filter { match(it.title, it.artist, it.album) })
            }
            if (scope == "local" || scope == "all") {
                addAll(filteredLocal)
            }
        }
        val tracks = filterAndSortTracks(rawTracks, st.sortMode, st.hiResOnly)

        val localAlbumMap = linkedMapOf<Pair<String, String>, AlbumSummary>()
        val localArtistMap = linkedMapOf<String, Pair<ArtistSummary, MutableSet<String>>>()
        for (t in filteredLocal) {
            val albKey = t.artist.lowercase() to t.album.lowercase()
            val curAlb = localAlbumMap[albKey]
            localAlbumMap[albKey] = if (curAlb == null) {
                AlbumSummary(
                    album = t.album,
                    artist = t.artist,
                    year = t.year,
                    coverHash = t.coverHash,
                    trackCount = 1,
                    durationMs = t.durationMs.coerceAtLeast(0L),
                    scope = "local",
                )
            } else {
                curAlb.copy(
                    trackCount = curAlb.trackCount + 1,
                    durationMs = curAlb.durationMs + t.durationMs.coerceAtLeast(0L),
                    coverHash = curAlb.coverHash.ifEmpty { t.coverHash },
                )
            }

            val artKey = t.artist.lowercase()
            val pair = localArtistMap.getOrPut(artKey) {
                ArtistSummary(
                    artist = t.artist,
                    albumCount = 0,
                    trackCount = 0,
                    coverHash = t.coverHash,
                ) to mutableSetOf()
            }
            pair.second.add(t.album.lowercase())
            localArtistMap[artKey] = pair.first.copy(
                trackCount = pair.first.trackCount + 1,
                albumCount = pair.second.size.toLong(),
                coverHash = pair.first.coverHash.ifEmpty { t.coverHash },
            ) to pair.second
        }

        val rawAlbums = buildList {
            if (scope != "local") {
                addAll(st.serverAlbums.filter { match("", it.artist, it.album) })
            }
            if (scope == "local" || scope == "all") {
                addAll(localAlbumMap.values.sortedBy { it.album.lowercase() })
            }
        }
        val albums = filterAndSortAlbums(rawAlbums, rawTracks, st.sortMode, st.hiResOnly)

        val artistMerged = linkedMapOf<String, ArtistSummary>()
        if (scope != "local") {
            for (a in st.serverArtists) {
                if (match("", a.artist, "")) {
                    artistMerged[a.artist.lowercase()] = a
                }
            }
        }
        if (scope == "local" || scope == "all") {
            for ((k, pair) in localArtistMap) {
                val la = pair.first
                val existing = artistMerged[k]
                artistMerged[k] = if (existing != null) {
                    existing.copy(
                        trackCount = existing.trackCount + la.trackCount,
                        albumCount = existing.albumCount + la.albumCount,
                        coverHash = existing.coverHash.ifEmpty { la.coverHash },
                    )
                } else {
                    la
                }
            }
        }
        val artists = artistMerged.values.sortedBy { it.artist.lowercase() }

        _ui.update {
            it.copy(
                visibleTracks = tracks,
                visibleArtists = artists,
                visibleAlbums = albums,
            )
        }
    }

    private fun prefetchCovers(hashes: List<String>) {
        val existing = _ui.value.coverPaths
        val todo = hashes.filter { it.isNotEmpty() && !existing.containsKey(it) }
        if (todo.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            val found = mutableMapOf<String, String>()
            for (h in todo) {
                val p = BanksalNativeBridge.fetchCoverPath(h)
                if (!p.isNullOrEmpty()) {
                    found[h] = p
                }
            }
            if (found.isNotEmpty()) {
                _ui.update { it.copy(coverPaths = it.coverPaths + found) }
            }
        }
    }

    fun openAlbum(album: AlbumSummary) {
        _ui.update {
            it.copy(
                detailSheet = DetailSheetState(
                    title = album.album,
                    subtitle = album.artist,
                    loading = true,
                )
            )
        }
        if (album.scope == "local") {
            val tracks = _ui.value.localTracks
                .filter {
                    it.album.equals(album.album, ignoreCase = true) &&
                        it.artist.equals(album.artist, ignoreCase = true)
                }
                .sortedWith(compareBy<PlayerTrack>({ it.discNo }, { it.trackNo }, { it.title.lowercase() }))
            _ui.update {
                it.copy(detailSheet = DetailSheetState(album.album, album.artist, tracks, false))
            }
            return
        }
        val sc = _ui.value.scope
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.loadAlbumDetail(album.artist, album.album, sc)
                .onSuccess { tracks ->
                    _ui.update {
                        it.copy(detailSheet = DetailSheetState(album.album, album.artist, tracks, false))
                    }
                    prefetchCovers(tracks.map { it.coverHash }.distinct())
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            detailSheet = DetailSheetState(album.album, album.artist, emptyList(), false),
                            statusMessage = err.message,
                        )
                    }
                }
        }
    }

    fun openArtist(artist: ArtistSummary) {
        _ui.update {
            it.copy(
                detailSheet = DetailSheetState(
                    title = artist.artist,
                    subtitle = "Artis",
                    loading = true,
                )
            )
        }
        val localMatches = _ui.value.localTracks
            .filter { it.artist.equals(artist.artist, ignoreCase = true) }
            .sortedWith(compareBy<PlayerTrack>({ it.album.lowercase() }, { it.discNo }, { it.trackNo }, { it.title.lowercase() }))
        val sc = _ui.value.scope
        if (sc == "local" || _ui.value.account == null) {
            _ui.update {
                it.copy(detailSheet = DetailSheetState(artist.artist, "Artis · Lokal", localMatches, false))
            }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            val server = BanksalNativeBridge.loadArtistTracks(artist.artist, sc).getOrDefault(emptyList())
            val merged = if (sc == "all") server + localMatches else server
            _ui.update {
                it.copy(detailSheet = DetailSheetState(artist.artist, "${merged.size} lagu", merged, false))
            }
            prefetchCovers(merged.map { it.coverHash }.distinct())
        }
    }

    // ── Pemutaran ────────────────────────────────────────────────────────────

    fun playTracks(tracks: List<PlayerTrack>, index: Int) {
        if (tracks.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.playQueue(tracks, index)
                .onSuccess { st ->
                    _ui.update { it.copy(player = st, statusMessage = null) }
                    BanksalPlaybackService.sync(getApplication(), forceStart = true)
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message) }
                }
        }
    }

    fun playQueueIndex(index: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.playQueueIndex(index).onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun removeQueueIndex(index: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.removeQueueIndex(index).onSuccess { st ->
                _ui.update { it.copy(player = st) }
            }
        }
    }

    fun moveQueueItem(from: Int, to: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.moveQueueItem(from, to).onSuccess { st ->
                _ui.update { it.copy(player = st) }
            }
        }
    }

    fun clearUpcomingQueue() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.clearUpcomingQueue().onSuccess { st ->
                _ui.update {
                    it.copy(
                        player = st,
                        statusMessage = "Antrean berikutnya dikosongkan.",
                    )
                }
            }
        }
    }

    fun saveQueueAsPlaylist(name: String) {
        val cleanName = name.trim()
        if (cleanName.isEmpty()) return
        val serverTracks = _ui.value.player.queue.filter { !it.id.startsWith("local::") }
        if (serverTracks.isEmpty()) {
            _ui.update { it.copy(statusMessage = "Tidak ada lagu server di antrean untuk disimpan ke playlist.") }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.createPlaylist(cleanName, "Disimpan dari antrean pemutaran")
                .onSuccess { pl ->
                    var added = 0
                    for (t in serverTracks) {
                        if (BanksalNativeBridge.addTrackToPlaylist(pl.id, t.id).isSuccess) {
                            added++
                        }
                    }
                    refreshCollections()
                    _ui.update {
                        it.copy(statusMessage = "Playlist \"$cleanName\" dibuat ($added lagu).")
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message ?: "Gagal menyimpan antrean ke playlist") }
                }
        }
    }

    fun togglePlay() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.togglePlay().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = st.snapshot.isPlaying)
            }
        }
    }

    fun nextTrack() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.next().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun prevTrack() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.prev().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun seekMs(ms: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.seekMs(ms.coerceAtLeast(0L)).onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication())
            }
        }
    }

    fun stopPlayback() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.stopAndRelease().onSuccess { st ->
                _ui.update { it.copy(player = st) }
            }
            BanksalPlaybackService.stop(getApplication())
        }
    }

    fun setVolume(vol: Float) {
        val clamped = vol.coerceIn(0f, 1f)
        _ui.update {
            val nextMuted = if (clamped > 0f) false else it.player.muted
            it.copy(
                player = it.player.copy(volume = clamped, muted = nextMuted),
                settings = it.settings.copy(volume = clamped, muted = nextMuted),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setVolume(clamped)
        }
    }

    /**
     * Dipanggil tombol fisik Volume Up / Volume Down HP ketika USB Direct Bit-Perfect aktif.
     * Bila kontrol volume sedang terkunci 100% dan user menekan Volume Down, otomatis membuka kunci
     * dan menurunkan volume ke level aman 45% agar telinga tidak kaget.
     */
    fun stepVolume(delta: Float) {
        val st = _ui.value
        val locked = st.player.snapshot.bitPerfectActive && !st.settings.bitPerfectAppVolume
        if (locked) {
            if (delta < 0f) {
                unlockBitPerfectVolumeSafe(targetVol = 0.45f)
                showVolumeHud(45)
            }
            return
        }
        val cur = if (st.player.muted) 0f else st.player.volume
        val next = (cur + delta).coerceIn(0f, 1f)
        setVolume(next)
        showVolumeHud((next * 100f).toInt().coerceIn(0, 100))
    }

    fun unlockBitPerfectVolumeSafe(targetVol: Float? = null) {
        val cur = _ui.value.player.volume
        val safeVol = targetVol ?: if (cur > 0.65f) 0.45f else cur
        updateSettings { it.copy(bitPerfectAppVolume = true) }
        setVolume(safeVol)
        _ui.update {
            it.copy(
                statusMessage = "Kontrol volume aplikasi & tombol fisik HP diaktifkan (${(safeVol * 100).toInt()}%).",
            )
        }
    }

    private fun showVolumeHud(pct: Int) {
        _ui.update { it.copy(dacVolumeHudPct = pct) }
        volumeHudJob?.cancel()
        volumeHudJob = viewModelScope.launch {
            delay(1800)
            _ui.update { it.copy(dacVolumeHudPct = null) }
        }
    }

    fun toggleMute() {
        val next = !_ui.value.player.muted
        _ui.update {
            it.copy(
                player = it.player.copy(muted = next),
                settings = it.settings.copy(muted = next),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setMuted(next)
        }
    }

    fun toggleShuffle() {
        val next = !_ui.value.player.shuffleOn
        _ui.update { it.copy(player = it.player.copy(shuffleOn = next)) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setShuffle(next)
        }
    }

    fun toggleRepeat() {
        val next = !_ui.value.player.repeatOn
        _ui.update { it.copy(player = it.player.copy(repeatOn = next)) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setRepeat(next)
        }
    }

    fun toggleFavorite(track: PlayerTrack) {
        if (track.id.startsWith("local::")) return
        val nextFav = !track.favorite
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.toggleFavorite(track.id, nextFav).onSuccess {
                _ui.update { s ->
                    fun upd(list: List<PlayerTrack>) =
                        list.map { if (it.id == track.id) it.copy(favorite = nextFav) else it }
                    val nextFavList = if (nextFav) {
                        val updatedTrack = track.copy(favorite = true)
                        listOf(updatedTrack) + s.favoriteTracks.filterNot { it.id == track.id }
                    } else {
                        s.favoriteTracks.filterNot { it.id == track.id }
                    }
                    s.copy(
                        serverTracks = upd(s.serverTracks),
                        visibleTracks = upd(s.visibleTracks),
                        favoriteTracks = nextFavList,
                        detailSheet = s.detailSheet?.let { d -> d.copy(tracks = upd(d.tracks)) },
                        player = s.player.copy(
                            currentTrack = s.player.currentTrack?.let {
                                if (it.id == track.id) it.copy(favorite = nextFav) else it
                            },
                            queue = upd(s.player.queue),
                        ),
                    )
                }
            }.onFailure { err ->
                _ui.update { it.copy(statusMessage = err.message) }
            }
        }
    }

    private fun fetchLyricsForTrack(trackId: String) {
        fetchLyricsForTrackFromSource(trackId, "auto")
    }

    fun switchLyricsSource(provider: String) {
        val tid = _ui.value.player.currentTrack?.id ?: return
        fetchLyricsForTrackFromSource(tid, provider)
    }

    fun adjustLyricsOffset(deltaMs: Long) {
        val tid = _ui.value.player.currentTrack?.id ?: return
        val next = (_ui.value.lyricsOffsetMs + deltaMs).coerceIn(-10_000L, 10_000L)
        _ui.update { it.copy(lyricsOffsetMs = next) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setLyricOffset(tid, next)
        }
    }

    fun resetLyricsOffset() {
        val tid = _ui.value.player.currentTrack?.id ?: return
        _ui.update { it.copy(lyricsOffsetMs = 0L) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.setLyricOffset(tid, 0L)
        }
    }

    private fun fetchLyricsForTrackFromSource(trackId: String, provider: String) {
        _ui.update {
            it.copy(
                lyrics = emptyList(),
                plainLyrics = "",
                lyricsSource = "",
                lyricsLoading = true,
                lyricsTrackId = trackId,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val savedOffset = BanksalNativeBridge.getLyricOffset(trackId).getOrDefault(0L)
            val res = if (provider == "auto") {
                BanksalNativeBridge.fetchLyrics(trackId).getOrNull()
            } else {
                BanksalNativeBridge.fetchLyricsFromSource(trackId, provider).getOrNull()
            }
            _ui.update {
                if (it.lyricsTrackId != trackId) it
                else it.copy(
                    lyrics = res?.lines.orEmpty(),
                    plainLyrics = res?.text.orEmpty(),
                    lyricsSource = res?.source.orEmpty(),
                    lyricsOffsetMs = savedOffset,
                    lyricsLoading = false,
                )
            }
        }
    }

    // ── Offline Cache ────────────────────────────────────────────────────────

    fun refreshOffline() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.listOffline().onSuccess { off ->
                _ui.update {
                    it.copy(
                        offlineEntries = off.entries,
                        offlineTotalBytes = off.totalBytes,
                        cacheDir = off.cacheDir,
                    )
                }
            }
        }
    }

    fun inspectTrack(track: PlayerTrack) {
        val offlinePath = _ui.value.offlineEntries.firstOrNull { it.track.id == track.id }?.localPath
        _ui.update { it.copy(inspectedTrack = track, inspectedLocalPath = offlinePath) }
        if (offlinePath.isNullOrBlank() && !track.id.startsWith("local::")) {
            viewModelScope.launch(Dispatchers.IO) {
                val p = BanksalNativeBridge.getCachedTrackPath(track.id)
                if (!p.isNullOrBlank()) {
                    _ui.update { cur ->
                        if (cur.inspectedTrack?.id == track.id) cur.copy(inspectedLocalPath = p) else cur
                    }
                }
            }
        }
    }

    fun dismissInspectTrack() {
        _ui.update { it.copy(inspectedTrack = null, inspectedLocalPath = null) }
    }

    fun playAllVisible() {
        val list = _ui.value.visibleTracks
        if (list.isNotEmpty()) {
            playTracks(list, 0)
        }
    }

    fun enqueueNext(track: PlayerTrack) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.enqueueNext(track).onSuccess { st ->
                BanksalPlaybackService.sync(getApplication(), forceStart = st.currentTrack != null)
                _ui.update {
                    it.copy(
                        player = st,
                        statusMessage = "\"${track.title}\" ditambahkan ke urutan berikutnya.",
                    )
                }
            }.onFailure { err ->
                _ui.update { it.copy(statusMessage = err.message) }
            }
        }
    }

    fun dismissDownloadTask(trackId: String) {
        _ui.update { s ->
            s.copy(offlineDownloads = s.offlineDownloads.filterNot { it.track.id == trackId })
        }
        lastProgressSample.remove(trackId)
    }

    fun cancelAllPendingDownloads() {
        _ui.update { s ->
            s.copy(
                offlineDownloads = s.offlineDownloads.filter {
                    it.stage == DownloadStage.DOWNLOADING || it.stage == DownloadStage.EXPORTING
                },
            )
        }
    }

    fun downloadTracksOfflineBatch(tracks: List<PlayerTrack>) {
        val cachedIds = _ui.value.cachedTrackIds
        val existingIds = _ui.value.offlineDownloads
            .filter { it.stage != DownloadStage.FAILED }
            .mapTo(HashSet()) { it.track.id }
        val toQueue = tracks.filter { t ->
            !t.id.startsWith("local::") && !cachedIds.contains(t.id) && !existingIds.contains(t.id)
        }
        if (toQueue.isEmpty()) {
            _ui.update { it.copy(statusMessage = "Semua lagu sudah tersimpan offline.") }
            return
        }
        _ui.update { s ->
            val cleaned = s.offlineDownloads.filterNot { d -> toQueue.any { it.id == d.track.id } }
            val added = toQueue.map { t ->
                OfflineDownloadTask(
                    track = t,
                    stage = DownloadStage.QUEUED,
                    totalBytes = t.sizeBytes.coerceAtLeast(0L),
                )
            }
            s.copy(
                offlineDownloads = cleaned + added,
                statusMessage = "${toQueue.size} lagu dimasukkan ke antrean offline.",
            )
        }
        ensureDownloadWorkerRunning()
    }

    private fun ensureDownloadWorkerRunning() {
        if (downloadWorkerJob?.isActive == true) return
        downloadWorkerJob = viewModelScope.launch(Dispatchers.IO) {
            while (isActive) {
                val nextTask = _ui.value.offlineDownloads.firstOrNull { it.stage == DownloadStage.QUEUED }
                    ?: break
                val track = nextTask.track
                if (_ui.value.cachedTrackIds.contains(track.id)) {
                    _ui.update { s ->
                        s.copy(offlineDownloads = s.offlineDownloads.filterNot { it.track.id == track.id })
                    }
                    continue
                }
                _ui.update { s ->
                    s.copy(
                        offlineDownloads = s.offlineDownloads.map {
                            if (it.track.id == track.id) {
                                it.copy(
                                    stage = DownloadStage.DOWNLOADING,
                                    downloadedBytes = 0L,
                                    totalBytes = track.sizeBytes.coerceAtLeast(0L),
                                    bytesPerSec = 0L,
                                    errorMessage = null,
                                )
                            } else it
                        },
                    )
                }
                executeSingleOfflineDownload(track)
            }
        }
    }

    private fun executeSingleOfflineDownload(track: PlayerTrack) {
        BanksalNativeBridge.toggleCache(track)
            .onSuccess { cached ->
                if (cached) {
                    _ui.update { s ->
                        s.copy(
                            offlineDownloads = s.offlineDownloads.map {
                                if (it.track.id == track.id) it.copy(stage = DownloadStage.EXPORTING) else it
                            },
                        )
                    }
                    val savedPath = BanksalNativeBridge.getCachedTrackPath(track.id)
                    if (!savedPath.isNullOrBlank()) {
                        val exported = OfflineMusicStorage.exportToPublicMusicBanksal(
                            getApplication(),
                            savedPath,
                            track,
                        )
                        if (!exported.isNullOrBlank() && exported != savedPath) {
                            BanksalNativeBridge.updateCachedTrackPath(track.id, exported)
                        }
                    }
                }
                lastProgressSample.remove(track.id)
                refreshOffline()
                _ui.update { s ->
                    s.copy(
                        offlineDownloads = s.offlineDownloads.filterNot { it.track.id == track.id },
                        statusMessage = if (cached) "${track.title} tersimpan di Music/banksal/." else "${track.title} dihapus dari offline.",
                    )
                }
            }
            .onFailure { err ->
                lastProgressSample.remove(track.id)
                _ui.update { s ->
                    val exists = s.offlineDownloads.any { it.track.id == track.id }
                    val nextTasks = if (exists) {
                        s.offlineDownloads.map {
                            if (it.track.id == track.id) {
                                it.copy(stage = DownloadStage.FAILED, errorMessage = err.message)
                            } else it
                        }
                    } else {
                        s.offlineDownloads + OfflineDownloadTask(track, DownloadStage.FAILED, err.message)
                    }
                    s.copy(
                        offlineDownloads = nextTasks,
                        statusMessage = "Gagal menyimpan offline: ${err.message}",
                    )
                }
            }
    }

    fun toggleCache(track: PlayerTrack) {
        if (track.id.startsWith("local::")) return
        val isAlreadyActive = _ui.value.offlineDownloads.any {
            it.track.id == track.id && it.stage != DownloadStage.FAILED
        }
        if (isAlreadyActive) return

        val existingPath = _ui.value.offlineEntries.firstOrNull { it.track.id == track.id }?.localPath
        val willDownload = existingPath == null && !_ui.value.cachedTrackIds.contains(track.id)

        if (willDownload) {
            _ui.update { s ->
                val cleaned = s.offlineDownloads.filterNot { it.track.id == track.id }
                s.copy(
                    offlineDownloads = cleaned + OfflineDownloadTask(
                        track = track,
                        stage = DownloadStage.QUEUED,
                        totalBytes = track.sizeBytes.coerceAtLeast(0L),
                    ),
                    statusMessage = "Mengunduh ${track.title} untuk offline...",
                )
            }
            ensureDownloadWorkerRunning()
            return
        }

        _ui.update { it.copy(statusMessage = "Menghapus ${track.title} dari offline...") }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.toggleCache(track)
                .onSuccess {
                    if (!existingPath.isNullOrBlank()) {
                        OfflineMusicStorage.deletePublicMusicEntry(getApplication(), existingPath)
                    }
                    refreshOffline()
                    _ui.update { it.copy(statusMessage = "${track.title} dihapus dari penyimpanan offline.") }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = "Gagal menghapus offline: ${err.message}") }
                }
        }
    }

    fun removeOffline(trackId: String) {
        val existingPath = _ui.value.offlineEntries.firstOrNull { it.track.id == trackId }?.localPath
        viewModelScope.launch(Dispatchers.IO) {
            if (!existingPath.isNullOrBlank()) {
                OfflineMusicStorage.deletePublicMusicEntry(getApplication(), existingPath)
            }
            BanksalNativeBridge.removeOffline(trackId).onSuccess { off ->
                _ui.update {
                    it.copy(
                        offlineEntries = off.entries,
                        offlineTotalBytes = off.totalBytes,
                        cacheDir = off.cacheDir,
                    )
                }
            }
        }
    }

    fun clearCache() {
        val paths = _ui.value.offlineEntries.map { it.localPath }.filter { it.isNotBlank() }
        viewModelScope.launch(Dispatchers.IO) {
            for (p in paths) {
                OfflineMusicStorage.deletePublicMusicEntry(getApplication(), p)
            }
            BanksalNativeBridge.clearCache().onSuccess { off ->
                _ui.update {
                    it.copy(
                        offlineEntries = off.entries,
                        offlineTotalBytes = off.totalBytes,
                        cacheDir = off.cacheDir,
                        statusMessage = "Seluruh cache offline telah dibersihkan.",
                    )
                }
            }
        }
    }

    // ── Setelan & USB DAC ────────────────────────────────────────────────────

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        val next = transform(_ui.value.settings)
        _ui.update { it.copy(settings = next) }
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.saveSettings(next)
                .onSuccess { saved ->
                    val st = BanksalNativeBridge.getPlayerState().getOrNull()
                    _ui.update { s ->
                        s.copy(
                            settings = saved,
                            player = st ?: s.player,
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message) }
                }
        }
    }

    fun refreshDacDevices() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.listDacDevices().onSuccess { list ->
                _ui.update { it.copy(dacDevices = list) }
            }
        }
    }

    fun selectDacDevice(hwId: String) {
        updateSettings { it.copy(directDacDevice = hwId) }
        val dev = _ui.value.dacDevices.firstOrNull { it.hwId == hwId }
        if (hwId.startsWith("usb_direct:")) {
            viewModelScope.launch(Dispatchers.IO) {
                BanksalNativeBridge.requestUsbPermission(hwId)
                    .onSuccess {
                        refreshDacDevices()
                        if (dev != null && dev.profileKey.isNotBlank()) {
                            activateOutputRoute(
                                DetectedOutputRoute(
                                    profileKey = dev.profileKey,
                                    displayName = dev.name.removePrefix("USB Direct (UAC) · "),
                                    outputKind = "usb_dac",
                                    directHwId = dev.hwId,
                                    hasUsbPermission = true,
                                ),
                                showToast = true,
                            )
                        }
                    }
                    .onFailure { err ->
                        _ui.update { it.copy(statusMessage = err.message) }
                    }
            }
        } else if (dev != null && dev.profileKey.isNotBlank()) {
            viewModelScope.launch(Dispatchers.IO) {
                activateOutputRoute(
                    DetectedOutputRoute(
                        profileKey = dev.profileKey,
                        displayName = dev.name,
                        outputKind = if (dev.isUsb) "usb_dac" else "speaker",
                        directHwId = dev.hwId,
                        hasUsbPermission = true,
                    ),
                    showToast = false,
                )
            }
        }
    }

    // ── USB Hotplug Otomatis & Profil Per-Perangkat Output (Fase 9) ──────────

    fun refreshOutputProfiles() {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.listOutputProfiles().onSuccess { list ->
                _ui.update { it.copy(outputProfiles = list) }
            }
        }
    }

    fun saveOutputProfile(profile: OutputDeviceProfile) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.saveOutputProfile(profile).onSuccess { saved ->
                val list = BanksalNativeBridge.listOutputProfiles().getOrDefault(emptyList())
                val st = BanksalNativeBridge.getPlayerState().getOrNull()
                val cfg = BanksalNativeBridge.getSettings().getOrNull()
                _ui.update { s ->
                    s.copy(
                        outputProfiles = list,
                        settings = cfg ?: s.settings,
                        player = st ?: s.player,
                        statusMessage = "Profil \"${saved.displayName}\" diperbarui.",
                    )
                }
            }.onFailure { err ->
                _ui.update { it.copy(statusMessage = err.message ?: "Gagal menyimpan profil output.") }
            }
        }
    }

    fun ejectUsbDac() {
        suppressAutoRouteUntilMs = System.currentTimeMillis() + 6000L
        viewModelScope.launch(Dispatchers.IO) {
            val st = BanksalNativeBridge.ejectUsbDac().getOrNull()
            // Pastikan opsi Bit-Perfect juga dimatikan saat Eject Manual agar tidak langsung
            // mengambil alih USB DAC lagi saat Play atau ketika AudioDeviceCallback terpicu.
            val curSettings = _ui.value.settings
            val nextSettings = if (curSettings.exclusiveBitPerfect) {
                val updated = curSettings.copy(exclusiveBitPerfect = false)
                BanksalNativeBridge.saveSettings(updated).getOrDefault(updated)
            } else {
                curSettings
            }
            val currentRoute = UsbDacHotplugManager.detectCurrentOutputRoute(getApplication())
            lastHotplugKey = currentRoute.profileKey
            BanksalPlaybackService.sync(getApplication())
            refreshDacDevices()
            _ui.update { s ->
                s.copy(
                    settings = nextSettings,
                    player = st ?: s.player,
                    statusMessage = "USB DAC dilepas ke mode Shared Android (Bit-Perfect dinonaktifkan).",
                )
            }
        }
    }

    fun deleteOutputProfile(profileKey: String) {
        viewModelScope.launch(Dispatchers.IO) {
            BanksalNativeBridge.deleteOutputProfile(profileKey).onSuccess { list ->
                val cfg = BanksalNativeBridge.getSettings().getOrNull()
                _ui.update { s ->
                    s.copy(
                        outputProfiles = list,
                        settings = cfg ?: s.settings,
                        statusMessage = "Profil output dihapus.",
                    )
                }
            }
        }
    }

    fun activateSavedProfile(profile: OutputDeviceProfile) {
        viewModelScope.launch(Dispatchers.IO) {
            val matchingUsb = if (profile.outputKind == "usb_dac") {
                _ui.value.dacDevices.firstOrNull { it.profileKey == profile.profileKey }?.hwId ?: "auto"
            } else {
                ""
            }
            activateOutputRoute(
                DetectedOutputRoute(
                    profileKey = profile.profileKey,
                    displayName = profile.displayName,
                    outputKind = profile.outputKind,
                    directHwId = matchingUsb,
                    hasUsbPermission = true,
                ),
                showToast = true,
            )
        }
    }

    private fun syncDetectedOutputRouteOnStart(currentSettings: AppSettings) {
        val usbRoute = UsbDacHotplugManager.inspectConnectedUsbDac(getApplication())
        if (usbRoute != null) {
            lastHotplugKey = usbRoute.profileKey
            _ui.update { it.copy(activeOutputRouteLabel = usbRoute.displayName) }
            if (currentSettings.usbHotplugAutoSwitch) {
                if (usbRoute.hasUsbPermission) {
                    activateOutputRoute(usbRoute, showToast = false)
                } else if (usbRoute.usbDevice != null) {
                    UsbDacHotplugManager.requestUsbPermission(getApplication(), usbRoute.usbDevice)
                }
            }
            return
        }
        val route = UsbDacHotplugManager.detectCurrentOutputRoute(getApplication())
        lastHotplugKey = route.profileKey
        _ui.update { it.copy(activeOutputRouteLabel = route.displayName) }
        if (currentSettings.outputProfilesEnabled && currentSettings.activeOutputProfileKey != route.profileKey) {
            activateOutputRoute(route, showToast = false)
        }
    }

    fun onUsbDeviceAttached(device: UsbDevice) {
        val usbMgr = getApplication<Application>().getSystemService(android.content.Context.USB_SERVICE) as? UsbManager ?: return
        val route = UsbDacHotplugManager.inspectUsbDevice(usbMgr, device) ?: return
        lastHotplugKey = route.profileKey
        _ui.update { it.copy(activeOutputRouteLabel = route.displayName) }
        refreshDacDevices()

        if (!_ui.value.settings.usbHotplugAutoSwitch) {
            _ui.update { it.copy(statusMessage = "${route.displayName} terdeteksi.") }
            return
        }
        if (route.hasUsbPermission) {
            viewModelScope.launch(Dispatchers.IO) {
                activateOutputRoute(route, showToast = true)
            }
        } else {
            _ui.update { it.copy(statusMessage = "Izinkan akses USB untuk ${route.displayName}...") }
            UsbDacHotplugManager.requestUsbPermission(getApplication(), device)
        }
    }

    fun onUsbPermissionResult(device: UsbDevice, granted: Boolean) {
        val usbMgr = getApplication<Application>().getSystemService(android.content.Context.USB_SERVICE) as? UsbManager ?: return
        val route = UsbDacHotplugManager.inspectUsbDevice(usbMgr, device) ?: return
        refreshDacDevices()
        if (!granted) {
            _ui.update { it.copy(statusMessage = "Izin USB DAC ditolak untuk ${route.displayName}.") }
            return
        }
        if (_ui.value.settings.usbHotplugAutoSwitch || _ui.value.settings.directDacDevice == route.directHwId) {
            viewModelScope.launch(Dispatchers.IO) {
                activateOutputRoute(route, showToast = true)
            }
        }
    }

    fun onUsbDeviceDetached(device: UsbDevice) {
        if (!UsbDacHotplugManager.isUacAudioDevice(device)) return
        viewModelScope.launch(Dispatchers.IO) {
            val st = BanksalNativeBridge.usbDacDetached().getOrNull()
            BanksalPlaybackService.sync(getApplication())
            refreshDacDevices()
            val fallbackRoute = UsbDacHotplugManager.detectCurrentOutputRoute(getApplication())
            lastHotplugKey = fallbackRoute.profileKey
            val pausedHint = if (_ui.value.settings.usbDetachAutoPause) {
                "USB DAC dicabut — pemutaran dijeda aman."
            } else {
                "USB DAC dicabut — beralih ke ${fallbackRoute.displayName}."
            }
            if (_ui.value.settings.outputProfilesEnabled) {
                activateOutputRoute(fallbackRoute, showToast = false)
            }
            _ui.update { s ->
                s.copy(
                    player = st ?: s.player,
                    activeOutputRouteLabel = fallbackRoute.displayName,
                    statusMessage = pausedHint,
                )
            }
        }
    }

    fun onAudioOutputRouteChanged() {
        routeDebounceJob?.cancel()
        routeDebounceJob = viewModelScope.launch(Dispatchers.IO) {
            kotlinx.coroutines.delay(350)
            if (System.currentTimeMillis() < suppressAutoRouteUntilMs) return@launch
            val route = UsbDacHotplugManager.detectCurrentOutputRoute(getApplication())
            if (route.profileKey == lastHotplugKey) return@launch
            lastHotplugKey = route.profileKey
            refreshDacDevices()
            if (_ui.value.settings.outputProfilesEnabled) {
                activateOutputRoute(route, showToast = route.outputKind != "speaker")
            } else {
                _ui.update { it.copy(activeOutputRouteLabel = route.displayName) }
            }
        }
    }

    private fun activateOutputRoute(route: DetectedOutputRoute, showToast: Boolean) {
        BanksalNativeBridge.activateOutputProfile(
            profileKey = route.profileKey,
            displayName = route.displayName,
            outputKind = route.outputKind,
            directHwId = route.directHwId,
        ).onSuccess { res ->
            val profiles = BanksalNativeBridge.listOutputProfiles().getOrDefault(_ui.value.outputProfiles)
            if (res.player.currentTrack != null) {
                BanksalPlaybackService.sync(getApplication())
            }
            val toast = if (showToast) {
                val volPct = (res.settings.volume * 100f).toInt()
                if (res.settings.exclusiveBitPerfect) {
                    "USB Direct aktif · ${route.displayName} (Vol $volPct%)"
                } else {
                    "Profil output · ${route.displayName} (Vol $volPct%)"
                }
            } else null

            _ui.update { s ->
                s.copy(
                    settings = res.settings,
                    player = res.player,
                    outputProfiles = profiles,
                    activeOutputRouteLabel = route.displayName,
                    statusMessage = toast ?: s.statusMessage,
                )
            }
        }
    }
}
