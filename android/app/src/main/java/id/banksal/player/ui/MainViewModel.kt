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
import id.banksal.player.core.DownloadDenial
import id.banksal.player.core.LyricLine
import id.banksal.player.core.OutputDeviceProfile
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.PlaylistSummary
import id.banksal.player.core.ProfileStatsPayload
import id.banksal.player.core.SavedAccount
import id.banksal.player.core.StreamCacheStats
import id.banksal.player.core.UsbDacHotplugManager
import id.banksal.player.core.UserProfile
import id.banksal.player.core.VaultQuota
import id.banksal.player.core.resolveNextAlbumArtist
import id.banksal.player.core.shouldSendAlbumArtistUpdate
import id.banksal.player.ui.theme.resolveBanksalStrings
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

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val _ui = MutableStateFlow(MainUiState())
    val ui: StateFlow<MainUiState> = _ui.asStateFlow()
    internal var bridge: BanksalBridge = BanksalBridge()

    private var searchDebounceJob: Job? = null
    private var usernameCheckJob: Job? = null
    private val accountGen = java.util.concurrent.atomic.AtomicLong(0L)
    private val collectionsRefreshGen = java.util.concurrent.atomic.AtomicLong(0L)
    private val managedPlaylistReqGen = java.util.concurrent.atomic.AtomicLong(0L)
    private var lastLoadedLyricsTrackId: String = ""
    private var downloadWorkerJob: Job? = null
    private var sleepTimerJob: Job? = null
    private var sleepEndTrackId: String? = null
    private var volumeHudJob: Job? = null
    private var routeDebounceJob: Job? = null
    private var lastHotplugKey: String? = null
    @Volatile
    private var suppressAutoRouteUntilMs: Long = 0L
    private val expiringAccountId = java.util.concurrent.atomic.AtomicReference<String?>(null)
    private val lastProgressSample = mutableMapOf<String, Pair<Long, Long>>() // trackId -> (bytes, tsMs)
    private var lastUploadSample: Pair<Long, Long>? = null // (bytes, tsMs)
    private val pausedUploadIds = java.util.Collections.synchronizedSet(mutableSetOf<String>())
    private val cancelledUploadIds = java.util.Collections.synchronizedSet(mutableSetOf<String>())
    private val resumeSessions = java.util.concurrent.ConcurrentHashMap<String, Pair<String, Long>>()
    private val uploadIntentGen = java.util.concurrent.ConcurrentHashMap<String, Long>()
    @Volatile
    private var uploadsPausedAll: Boolean = false
    private val uploadAutoDismissJobs = java.util.concurrent.ConcurrentHashMap<String, Job>()

    private val uiPrefs by lazy {
        getApplication<Application>().getSharedPreferences("banksal_ui_prefs", Context.MODE_PRIVATE)
    }

    init {
        id.banksal.player.core.BanksalNativeBridge.onSessionExpired = { expiredAcctId ->
            handleSessionExpired(expiredAcctId)
        }
        loadSavedSearchHistory()
        loadAutoSyncPrefs()
        bootstrap()
        startStatePolling()
    }

    private fun bumpUploadIntent(taskId: String): Long {
        val next = (uploadIntentGen[taskId] ?: 0L) + 1L
        uploadIntentGen[taskId] = next
        return next
    }

    private fun resetUploadsOnAccountChange() {
        uploadAutoDismissJobs.values.forEach { it.cancel() }
        uploadAutoDismissJobs.clear()
        pausedUploadIds.clear()
        cancelledUploadIds.clear()
        uploadIntentGen.clear()
        val savedIds = resumeSessions.values.map { it.first }.filter { it.isNotBlank() }
        resumeSessions.clear()
        uploadsPausedAll = false
        lastUploadSample = null
        val oldFiles = _ui.value.vaultUploads.mapNotNull { it.localPath.takeIf { p -> p.isNotBlank() } }
        oldFiles.forEach { path -> runCatching { File(path).delete() } }
        savedIds.forEach { uid -> runCatching { bridge.cancelUploadSession("", uid) } }
    }

    private fun handleSessionExpired(targetAccountId: String?) {
        val activeAcct = _ui.value.account ?: return
        if (targetAccountId.isNullOrBlank() || targetAccountId != activeAcct.id) return
        if (!expiringAccountId.compareAndSet(null, activeAcct.id)) return
        val opGen = accountGen.incrementAndGet()
        usernameCheckJob?.cancel()
        val msg = if (uiStrings().isIndonesian) {
            "Kata sandi berubah atau sesi berakhir. Silakan masuk kembali."
        } else {
            "Password changed or session expired. Please sign in again."
        }
        viewModelScope.launch(Dispatchers.IO) {
            try {
                resetUploadsOnAccountChange()
                runCatching { bridge.cancelUpload("") }
                BanksalPlaybackService.stop(getApplication())
                bridge.removeAccount(activeAcct.id).onSuccess { remaining ->
                    if (accountGen.get() == opGen) {
                        lastLoadedLyricsTrackId = ""
                        _ui.update {
                            it.copy(
                                account = null,
                                savedAccounts = remaining,
                                expiredSessionInfo = ExpiredSessionInfo(
                                    username = activeAcct.username,
                                    serverUrl = activeAcct.serverUrl,
                                    message = msg,
                                ),
                                profileOpen = false,
                                vaultOpen = false,
                                collectionsOpen = false,
                                collectionsBulkBusy = false,
                                managedPlaylist = null,
                                managedPlaylistTracks = emptyList(),
                                managedPlaylistLoading = false,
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
                                offlineEntries = emptyList(),
                                offlineTotalBytes = 0L,
                                offlineDownloads = emptyList(),
                                lyrics = emptyList(),
                                plainLyrics = "",
                                player = PlayerStatePayload(),
                                vaultQuota = VaultQuota(),
                                vaultQuotaLoaded = false,
                                vaultUploadTargetId = "",
                                vaultUploadTargetTouched = false,
                                profileStats = ProfileStatsPayload(),
                                statsPeriodPayload = null,
                                statsChartLoading = false,
                                statsChartError = null,
                                profileUser = null,
                                profileAvatarPath = null,
                                usernameBusy = false,
                                usernameCheckState = "",
                                usernameCheckReason = "",
                                usernameCheckGen = it.usernameCheckGen + 1L,
                                emailOtpBusy = false,
                                passwordCodeBusy = false,
                                passwordOtpSentTo = "",
                                vaultUploads = emptyList(),
                                vaultBulkBusy = false,
                                resetStep = "",
                                resetInfo = null,
                                resetError = null,
                                resetBusy = false,
                                resetGen = it.resetGen + 1L,
                                statusMessage = msg,
                                statusIsError = false,
                            )
                        }
                    }
                }
            } finally {
                expiringAccountId.compareAndSet(activeAcct.id, null)
            }
        }
    }

    private fun bootstrap() {
        viewModelScope.launch(Dispatchers.IO) {
            val initRes = bridge.init(getApplication())
            initRes.onSuccess { payload ->
                _ui.update {
                    it.copy(
                        appVersion = payload.version,
                        initialized = true,
                        settings = payload.settings,
                        account = payload.account,
                    )
                }
                bridge.setResolvedLocale(!resolveBanksalStrings(payload.settings.language).isIndonesian)
                refreshOffline()
                refreshStreamCacheStats()
                refreshDacDevices()
                refreshOutputProfiles()
                syncDetectedOutputRouteOnStart(payload.settings)
                if (payload.account != null) {
                    restorePlaybackSession()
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
                val expiredAcct = bridge.consumeAuthExpiredAccount()
                if (!expiredAcct.isNullOrBlank()) {
                    handleSessionExpired(expiredAcct)
                }
                val st = bridge.getPlayerState().getOrNull()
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
                            bridge.pause()
                            BanksalPlaybackService.sync(getApplication())
                            _ui.update {
                                it.copy(
                                    statusMessage = if (uiStrings().isIndonesian) {
                                        "Sleep Timer selesai di akhir lagu."
                                    } else {
                                        "Sleep timer ended after the current track."
                                    },
                                )
                            }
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
                    val progMap = bridge.getDownloadProgress().getOrNull()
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
                    val up = bridge.getUploadProgress()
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
                        val stageEnum = when (up.stage) {
                            "processing" -> UploadStage.PROCESSING
                            "paused" -> UploadStage.PAUSED
                            else -> UploadStage.UPLOADING
                        }
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map { t ->
                                    val matches = if (up.taskId.isNotBlank()) t.id == up.taskId else t.filename == up.filename
                                    if (matches && (t.stage == UploadStage.UPLOADING || t.stage == UploadStage.PROCESSING)) {
                                        val locallyPaused = uploadsPausedAll || t.id in pausedUploadIds
                                        val nextStage = if (locallyPaused && stageEnum == UploadStage.UPLOADING) {
                                            UploadStage.PAUSED
                                        } else {
                                            stageEnum
                                        }
                                        t.copy(
                                            stage = nextStage,
                                            uploadedBytes = up.uploadedBytes,
                                            totalBytes = if (up.totalBytes > 0L) up.totalBytes else t.totalBytes,
                                            bytesPerSec = if (nextStage == UploadStage.PAUSED) 0L else if (speed > 0L) speed else t.bytesPerSec,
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

    private fun restorePlaybackSession() {
        bridge.restorePlaybackSession().onSuccess { st ->
            if (st.queue.isNotEmpty()) {
                _ui.update { s -> s.copy(player = st) }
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
        when (scope) {
            "local" -> {
                if (_ui.value.localTracks.isEmpty() && _ui.value.settings.localMusicEnabled && hasAudioStoragePermission()) {
                    scanLocalMusic()
                }
            }
            "collections" -> refreshCollections()
            else -> loadServerLibrary()
        }
    }

    fun setBrowseTab(tab: BrowseTab) {
        _ui.update { it.copy(browseTab = tab, detailSheet = null) }
    }

    fun setCollectionsSubtab(sub: CollectionsSubtab) {
        _ui.update { it.copy(collectionsSubtab = sub, detailSheet = null) }
        rebuildVisibleLibrary()
        refreshCollections()
    }

    fun setSettingsSubpage(sub: SettingsSubpage) {
        _ui.update { it.copy(settingsSubpage = sub) }
        if (sub == SettingsSubpage.AUDIO) refreshDacDevices()
        if (sub == SettingsSubpage.PLAYBACK) refreshStreamCacheStats()
    }

    fun setNowPlayingOpen(open: Boolean) {
        _ui.update { it.copy(nowPlayingOpen = open) }
    }

    fun setProfileOpen(open: Boolean) {
        _ui.update {
            it.copy(
                profileOpen = open,
                vaultOpen = if (open) false else it.vaultOpen,
                collectionsOpen = if (open) false else it.collectionsOpen,
            )
        }
        if (open) {
            refreshProfileData()
        }
    }

    fun setVaultOpen(open: Boolean) {
        _ui.update {
            it.copy(
                vaultOpen = open,
                profileOpen = if (open) false else it.profileOpen,
                collectionsOpen = if (open) false else it.collectionsOpen,
            )
        }
        if (open) {
            refreshProfileData()
        }
    }

    fun openVaultManager() {
        setVaultOpen(true)
    }

    fun setCollectionsOpen(open: Boolean) {
        if (!open) {
            managedPlaylistReqGen.incrementAndGet()
        }
        _ui.update {
            it.copy(
                collectionsOpen = open,
                profileOpen = if (open) false else it.profileOpen,
                vaultOpen = if (open) false else it.vaultOpen,
                managedPlaylist = if (open) it.managedPlaylist else null,
                managedPlaylistTracks = if (open) it.managedPlaylistTracks else emptyList(),
                managedPlaylistLoading = if (open) it.managedPlaylistLoading else false,
            )
        }
        if (open) {
            refreshCollections()
        }
    }

    fun openCollectionsManager() {
        setCollectionsOpen(true)
    }

    fun setAddAccountOpen(open: Boolean) {
        _ui.update { it.copy(addAccountOpen = open, expiredSessionInfo = null, statusMessage = null, statusIsError = false) }
    }

    fun retryExpiredLogin() {
        _ui.update {
            it.copy(
                expiredSessionInfo = null,
                resetStep = "",
                resetInfo = null,
                resetError = null,
                resetBusy = false,
                resetGen = it.resetGen + 1L,
                statusMessage = null,
                statusIsError = false,
            )
        }
    }

    fun dismissExpiredToOtherLogin() {
        _ui.update {
            it.copy(
                expiredSessionInfo = null,
                resetStep = "",
                resetInfo = null,
                resetError = null,
                resetBusy = false,
                resetGen = it.resetGen + 1L,
                statusMessage = null,
                statusIsError = false,
            )
        }
    }

    private fun friendlyAuthError(raw: String?, isEn: Boolean, isToken: Boolean = false): String {
        val text = raw?.trim().orEmpty()
        val low = text.lowercase()
        if (low.contains("invalid credentials") || low.contains("unauthorized") || low.contains("401") ||
            low.contains("wrong password") || low.contains("kata sandi salah")
        ) {
            return if (isToken) {
                if (isEn) "Invalid or revoked API token." else "Token API tidak valid atau sudah dicabut."
            } else {
                if (isEn) "Incorrect username or password." else "Username atau kata sandi salah."
            }
        }
        if (low.contains("403") || low.contains("forbidden")) {
            return if (isEn) "Access denied. Check your account status." else "Akses ditolak. Periksa status akun kamu."
        }
        if ((low.contains("429") || low.contains("too many")) &&
            !low.contains("try again in") && !low.contains("coba lagi dalam")
        ) {
            return if (isEn) "Too many attempts. Wait a moment and try again." else "Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi."
        }
        if (low.contains("timeout") || low.contains("timed out") || low.contains("failed to connect") ||
            low.contains("connection") || low.contains("resolve") || low.contains("dns") ||
            low.contains("network") || low.contains("unreachable")
        ) {
            return if (isEn) "Unable to connect to the server. Check your internet connection." else "Tidak dapat terhubung ke server. Periksa koneksi internet."
        }
        if (low.contains("server response error") || low.contains("http ") ||
            Regex("""\b5\d{2}\b""").containsMatchIn(low)
        ) {
            return if (isEn) "Server error. Please try again in a moment." else "Server sedang mengalami gangguan. Coba lagi sebentar."
        }
        if (text.isEmpty() || Regex("""\b[45]\d{2}\b""").containsMatchIn(low) || low.contains("error (")) {
            return if (isToken) {
                if (isEn) "Invalid API token. Please check and try again." else "Token API tidak valid. Periksa lalu coba lagi."
            } else {
                if (isEn) "Sign in failed. Check your account details and try again." else "Gagal masuk. Periksa data akun lalu coba lagi."
            }
        }
        return text
    }

    fun closeDetailSheet() {
        _ui.update { it.copy(detailSheet = null) }
    }

    // ── Autentikasi ──────────────────────────────────────────────────────────

    fun login(server: String, user: String, pass: String) {
        if (server.isBlank() || user.isBlank() || pass.isEmpty()) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Server, username, dan kata sandi wajib diisi."
                    } else {
                        "Server, username, and password are required."
                    },
                    statusIsError = true,
                )
            }
            return
        }
        _ui.update { it.copy(busy = true, statusMessage = null, statusIsError = false) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.login(server, user, pass)
                .onSuccess { acct ->
                    // Isolasi akun penuh: hentikan service & bersihkan seluruh state akun sebelumnya
                    accountGen.incrementAndGet()
                    usernameCheckJob?.cancel()
                    BanksalPlaybackService.stop(getApplication())
                    cancelSleepTimer()
                    lastLoadedLyricsTrackId = ""
                    _ui.update {
                        it.copy(
                            busy = false,
                            account = acct,
                            addAccountOpen = false,
                            expiredSessionInfo = null,
                            profileOpen = false,
                    vaultOpen = false,
                            collectionsOpen = false,
                            collectionsBulkBusy = false,
                            managedPlaylist = null,
                            managedPlaylistTracks = emptyList(),
                            managedPlaylistLoading = false,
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
                            offlineEntries = emptyList(),
                            offlineTotalBytes = 0L,
                            offlineDownloads = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            vaultQuota = VaultQuota(),
                            vaultQuotaLoaded = false,
                            vaultUploadTargetId = "",
                            vaultUploadTargetTouched = false,
                            profileStats = ProfileStatsPayload(),
                            statsPeriodPayload = null,
                            statsChartLoading = false,
                            statsChartError = null,
                            profileUser = null,
                            profileAvatarPath = null,
                            profileBusy = false,
                            usernameBusy = false,
                            usernameCheckState = "",
                            usernameCheckReason = "",
                            usernameCheckGen = it.usernameCheckGen + 1L,
                            emailOtpBusy = false,
                            passwordCodeBusy = false,
                            passwordOtpSentTo = "",
                            avatarBusy = false,
                            passwordBusy = false,
                            vaultBulkBusy = false,
                            statusMessage = null,
                        )
                    }
                    restorePlaybackSession()
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                    refreshOffline()
                }
                .onFailure { err ->
                    val isEn = !uiStrings().isIndonesian
                    _ui.update { it.copy(busy = false, statusMessage = friendlyAuthError(err.message, isEn), statusIsError = true) }
                }
        }
    }

    fun loginToken(server: String, token: String) {
        if (server.isBlank() || token.isBlank()) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Server dan token bks_pat_ wajib diisi."
                    } else {
                        "Server and bks_pat_ token are required."
                    },
                    statusIsError = true,
                )
            }
            return
        }
        _ui.update { it.copy(busy = true, statusMessage = null, statusIsError = false) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.loginToken(server, token)
                .onSuccess { acct ->
                    // Isolasi akun penuh: hentikan service & bersihkan seluruh state akun sebelumnya
                    accountGen.incrementAndGet()
                    usernameCheckJob?.cancel()
                    BanksalPlaybackService.stop(getApplication())
                    cancelSleepTimer()
                    lastLoadedLyricsTrackId = ""
                    _ui.update {
                        it.copy(
                            busy = false,
                            account = acct,
                            addAccountOpen = false,
                            expiredSessionInfo = null,
                            profileOpen = false,
                    vaultOpen = false,
                            collectionsOpen = false,
                            collectionsBulkBusy = false,
                            managedPlaylist = null,
                            managedPlaylistTracks = emptyList(),
                            managedPlaylistLoading = false,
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
                            offlineEntries = emptyList(),
                            offlineTotalBytes = 0L,
                            offlineDownloads = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            vaultQuota = VaultQuota(),
                            vaultQuotaLoaded = false,
                            vaultUploadTargetId = "",
                            vaultUploadTargetTouched = false,
                            profileStats = ProfileStatsPayload(),
                            statsPeriodPayload = null,
                            statsChartLoading = false,
                            statsChartError = null,
                            profileUser = null,
                            profileAvatarPath = null,
                            profileBusy = false,
                            usernameBusy = false,
                            usernameCheckState = "",
                            usernameCheckReason = "",
                            usernameCheckGen = it.usernameCheckGen + 1L,
                            emailOtpBusy = false,
                            passwordCodeBusy = false,
                            passwordOtpSentTo = "",
                            avatarBusy = false,
                            passwordBusy = false,
                            vaultBulkBusy = false,
                            statusMessage = null,
                        )
                    }
                    restorePlaybackSession()
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                    refreshOffline()
                }
                .onFailure { err ->
                    val isEn = !uiStrings().isIndonesian
                    _ui.update { it.copy(busy = false, statusMessage = friendlyAuthError(err.message, isEn, isToken = true), statusIsError = true) }
                }
        }
    }

    fun logout(message: String? = null) {
        accountGen.incrementAndGet()
        usernameCheckJob?.cancel()
        viewModelScope.launch(Dispatchers.IO) {
            resetUploadsOnAccountChange()
            runCatching { bridge.cancelUpload("") }
            bridge.logout()
            BanksalPlaybackService.stop(getApplication())
            lastLoadedLyricsTrackId = ""
            _ui.update {
                it.copy(
                    account = null,
                    nowPlayingOpen = false,
                    profileOpen = false,
                    vaultOpen = false,
                    collectionsOpen = false,
                    collectionsBulkBusy = false,
                    managedPlaylist = null,
                    managedPlaylistTracks = emptyList(),
                    managedPlaylistLoading = false,
                    addAccountOpen = false,
                    expiredSessionInfo = null,
                    detailSheet = null,
                    serverTracks = emptyList(),
                    serverArtists = emptyList(),
                    serverAlbums = emptyList(),
                    visibleTracks = emptyList(),
                    visibleArtists = emptyList(),
                    visibleAlbums = emptyList(),
                    offlineEntries = emptyList(),
                    offlineTotalBytes = 0L,
                    offlineDownloads = emptyList(),
                    vaultUploads = emptyList(),
                    lyrics = emptyList(),
                    plainLyrics = "",
                    player = PlayerStatePayload(),
                    vaultQuota = VaultQuota(),
                    vaultQuotaLoaded = false,
                    vaultUploadTargetId = "",
                    vaultUploadTargetTouched = false,
                    profileStats = ProfileStatsPayload(),
                    statsPeriodPayload = null,
                    statsChartLoading = false,
                    statsChartError = null,
                    profileUser = null,
                    profileAvatarPath = null,
                    profileBusy = false,
                    usernameBusy = false,
                    usernameCheckState = "",
                    usernameCheckReason = "",
                    usernameCheckGen = it.usernameCheckGen + 1L,
                    emailOtpBusy = false,
                    passwordCodeBusy = false,
                    passwordOtpSentTo = "",
                    avatarBusy = false,
                    passwordBusy = false,
                    vaultBulkBusy = false,
                    statusMessage = message,
                    statusIsError = false,
                )
            }
        }
    }

    // ── Pustaka & Musik Lokal ────────────────────────────────────────────────

    fun setScope(scope: String) {
        _ui.update { it.copy(scope = scope, detailSheet = null) }
        rebuildVisibleLibrary()
        when (scope) {
            "local" -> {
                if (_ui.value.localTracks.isEmpty() && _ui.value.settings.localMusicEnabled && hasAudioStoragePermission()) {
                    scanLocalMusic()
                }
            }
            "collections" -> refreshCollections()
            else -> loadServerLibrary()
        }
    }

    fun onSearchQueryChanged(q: String) {
        _ui.update { it.copy(searchQuery = q) }
        rebuildVisibleLibrary()
        searchDebounceJob?.cancel()
        searchDebounceJob = viewModelScope.launch {
            delay(320)
            val sc = _ui.value.scope
            if (sc != "local" && sc != "collections") {
                loadServerLibrary()
            }
        }
    }

    fun setSortMode(mode: BrowseSortMode) {
        if (_ui.value.sortMode == mode) return
        _ui.update { it.copy(sortMode = mode) }
        rebuildVisibleLibrary()
    }

    fun toggleLosslessOnly() {
        _ui.update { it.copy(losslessOnly = !it.losslessOnly) }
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
        if (st.scope == "collections") {
            refreshCollections()
        } else if (st.scope != "local") {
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
            val accts = bridge.listAccounts().getOrDefault(emptyList())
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
                statusMessage = if (uiStrings().isIndonesian) {
                    "Sleep Timer aktif: $minutes menit."
                } else {
                    "Sleep timer set for $minutes min."
                },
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
                    bridge.setVolume((originalVol * factor).coerceIn(0f, 1f))
                }
            }
            if (isActive) {
                bridge.focusLossRelease()
                originalVol?.let { bridge.setVolume(it) }
                BanksalPlaybackService.sync(getApplication())
                _ui.update {
                    it.copy(
                        sleepTimerMode = SleepTimerMode.OFF,
                        sleepTimerRemainingSecs = 0,
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Sleep Timer selesai — pemutaran dijeda & DAC dilepas."
                        } else {
                            "Sleep timer finished — playback paused and DAC released."
                        },
                    )
                }
            }
        }
    }

    fun startSleepTimerEndOfTrack() {
        sleepTimerJob?.cancel()
        val curId = _ui.value.player.currentTrack?.id
        if (curId == null) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Putar lagu terlebih dahulu untuk timer akhir lagu."
                    } else {
                        "Play a track first to enable the end-of-track timer."
                    },
                )
            }
            return
        }
        sleepEndTrackId = curId
        _ui.update {
            it.copy(
                sleepTimerMode = SleepTimerMode.END_OF_TRACK,
                sleepTimerRemainingSecs = 0,
                statusMessage = if (uiStrings().isIndonesian) {
                    "Pemutaran akan berhenti setelah lagu ini selesai."
                } else {
                    "Playback will stop after this track finishes."
                },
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
            bridge.parseAutoEq(rawText, profileName).onSuccess { res ->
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
                        statusMessage = if (uiStrings().isIndonesian) {
                            "AutoEQ \"${res.name}\" dimuat (${res.filters.size} filter)."
                        } else {
                            "Loaded AutoEQ \"${res.name}\" (${res.filters.size} filters)."
                        },
                    )
                }
            }.onFailure { err ->
                _ui.update {
                    it.copy(
                        statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                            "Gagal membaca file AutoEQ."
                        } else {
                            "Failed to parse AutoEQ file."
                        },
                    )
                }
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
        val gen = accountGen.get()
        val reqGen = collectionsRefreshGen.incrementAndGet()
        _ui.update { it.copy(collectionsLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val favs = bridge.listFavorites().getOrNull()
            val pls = bridge.listPlaylists().getOrNull()
            if (accountGen.get() != gen || collectionsRefreshGen.get() != reqGen) return@launch
            _ui.update { s ->
                val nextPlaylists = pls ?: s.playlists
                val nextManaged = s.managedPlaylist?.let { cur ->
                    nextPlaylists.firstOrNull { it.id == cur.id }
                }
                s.copy(
                    collectionsLoading = false,
                    favoriteTracks = favs ?: s.favoriteTracks,
                    playlists = nextPlaylists,
                    managedPlaylist = nextManaged,
                    managedPlaylistTracks = if (nextManaged == null) emptyList() else s.managedPlaylistTracks,
                )
            }
            if (_ui.value.scope == "collections") {
                rebuildVisibleLibrary()
            }
            if (!favs.isNullOrEmpty()) {
                prefetchCovers(favs.map { it.coverHash }.distinct().take(40))
            }
            runAutoSyncIfEligible(force = false)
        }
    }

    fun openManagedPlaylist(playlist: PlaylistSummary) {
        val gen = accountGen.get()
        val reqGen = managedPlaylistReqGen.incrementAndGet()
        _ui.update {
            it.copy(
                managedPlaylist = playlist,
                managedPlaylistTracks = emptyList(),
                managedPlaylistLoading = true,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.getPlaylist(playlist.id)
                .onSuccess { detail ->
                    if (accountGen.get() != gen || managedPlaylistReqGen.get() != reqGen) return@onSuccess
                    _ui.update { s ->
                        if (s.managedPlaylist?.id != playlist.id) return@update s
                        s.copy(
                            managedPlaylist = detail.playlist,
                            managedPlaylistTracks = detail.tracks,
                            managedPlaylistLoading = false,
                        )
                    }
                    prefetchCovers(detail.tracks.map { it.coverHash }.distinct().take(60))
                }
                .onFailure { err ->
                    if (accountGen.get() != gen || managedPlaylistReqGen.get() != reqGen) return@onFailure
                    _ui.update { s ->
                        if (s.managedPlaylist?.id != playlist.id) return@update s
                        s.copy(
                            managedPlaylistLoading = false,
                            statusMessage = err.message,
                        )
                    }
                }
        }
    }

    fun closeManagedPlaylist() {
        managedPlaylistReqGen.incrementAndGet()
        _ui.update {
            it.copy(
                managedPlaylist = null,
                managedPlaylistTracks = emptyList(),
                managedPlaylistLoading = false,
            )
        }
    }

    fun removeTracksFromPlaylist(playlistId: String, positions: Set<Int>) {
        if (_ui.value.collectionsBulkBusy || positions.isEmpty()) return
        val gen = accountGen.get()
        val currentTracks = _ui.value.managedPlaylistTracks
        // Resolve each displayed index to the server's persisted playlist_position (fallback to index on older servers),
        // then delete descending so server compaction never shifts earlier positions.
        val sortedDesc = positions
            .mapNotNull { idx -> currentTracks.getOrNull(idx)?.let { it.playlistPosition ?: idx } }
            .filter { it >= 0 }
            .distinct()
            .sortedDescending()
        if (sortedDesc.isEmpty()) return
        collectionsRefreshGen.incrementAndGet()
        managedPlaylistReqGen.incrementAndGet()
        _ui.update { it.copy(collectionsBulkBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            var removed = 0
            var failed = 0
            for (pos in sortedDesc) {
                if (accountGen.get() != gen) return@launch
                val res = bridge.removeTrackFromPlaylist(playlistId, pos)
                if (res.isSuccess) removed++ else failed++
            }
            if (accountGen.get() != gen) return@launch
            _ui.update { s ->
                val msg = if (failed > 0) {
                    if (uiStrings().isIndonesian) "$removed lagu dihapus ($failed gagal)."
                    else "Removed $removed track(s) ($failed failed)."
                } else {
                    if (uiStrings().isIndonesian) "$removed lagu dihapus dari playlist."
                    else "Removed $removed track(s) from playlist."
                }
                s.copy(
                    collectionsBulkBusy = false,
                    statusMessage = msg,
                )
            }
            _ui.value.managedPlaylist?.takeIf { it.id == playlistId }?.let { openManagedPlaylist(it) }
            _ui.value.detailSheet?.takeIf { it.playlistId == playlistId }?.let { sheet ->
                val pl = _ui.value.playlists.firstOrNull { it.id == playlistId }
                    ?: PlaylistSummary(id = playlistId, name = sheet.title)
                openPlaylist(pl)
            }
            refreshCollections()
        }
    }

    fun removeFavorites(trackIds: Set<String>) {
        if (_ui.value.collectionsBulkBusy || trackIds.isEmpty()) return
        val gen = accountGen.get()
        val ids = trackIds.toList()
        collectionsRefreshGen.incrementAndGet()
        _ui.update { it.copy(collectionsBulkBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val removedIds = HashSet<String>()
            var failed = 0
            for (tid in ids) {
                if (accountGen.get() != gen) return@launch
                val res = bridge.toggleFavorite(tid, false)
                if (res.isSuccess) removedIds.add(tid) else failed++
            }
            if (accountGen.get() != gen) return@launch
            _ui.update { s ->
                fun upd(list: List<PlayerTrack>) =
                    list.map { if (it.id in removedIds) it.copy(favorite = false) else it }
                val msg = if (failed > 0) {
                    if (uiStrings().isIndonesian) "${removedIds.size} favorit dihapus ($failed gagal)."
                    else "Removed ${removedIds.size} favorite(s) ($failed failed)."
                } else {
                    if (uiStrings().isIndonesian) "${removedIds.size} lagu dihapus dari favorit."
                    else "Removed ${removedIds.size} track(s) from favorites."
                }
                s.copy(
                    collectionsBulkBusy = false,
                    serverTracks = upd(s.serverTracks),
                    favoriteTracks = s.favoriteTracks.filterNot { it.id in removedIds },
                    detailSheet = s.detailSheet?.let { d -> d.copy(tracks = upd(d.tracks)) },
                    player = s.player.copy(
                        currentTrack = s.player.currentTrack?.let {
                            if (it.id in removedIds) it.copy(favorite = false) else it
                        },
                        queue = upd(s.player.queue),
                    ),
                    statusMessage = msg,
                )
            }
            rebuildVisibleLibrary()
            refreshCollections()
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
                statusMessage = if (uiStrings().isIndonesian) {
                    if (next) "Auto-Sync Offline Favorit diaktifkan." else "Auto-Sync Offline Favorit dimatikan."
                } else {
                    if (next) "Favorites Offline Auto-Sync enabled." else "Favorites Offline Auto-Sync disabled."
                },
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
                statusMessage = if (uiStrings().isIndonesian) {
                    if (enable) "Playlist ditandai Auto-Sync Offline." else "Auto-Sync Offline playlist dimatikan."
                } else {
                    if (enable) "Playlist marked for Offline Auto-Sync." else "Playlist Offline Auto-Sync disabled."
                },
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
                desired.addAll(bridge.listFavorites().getOrNull() ?: st.favoriteTracks)
            }
            for (pid in st.autoSyncPlaylistIds) {
                bridge.getPlaylist(pid).getOrNull()?.let { detail ->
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
                    bridge.removeOffline(rid)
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
                    subtitle = if (uiStrings().isIndonesian) {
                        "${playlist.trackCount} lagu · Playlist"
                    } else {
                        "${playlist.trackCount} track(s) · Playlist"
                    },
                    loading = true,
                    playlistId = playlist.id,
                    playlistDescription = playlist.description,
                ),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.getPlaylist(playlist.id)
                .onSuccess { detail ->
                    _ui.update {
                        it.copy(
                            detailSheet = DetailSheetState(
                                title = detail.playlist.name,
                                subtitle = if (uiStrings().isIndonesian) {
                                    "${detail.tracks.size} lagu · Playlist"
                                } else {
                                    "${detail.tracks.size} track(s) · Playlist"
                                },
                                tracks = detail.tracks,
                                loading = false,
                                playlistId = detail.playlist.id,
                                playlistDescription = detail.playlist.description,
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
                                playlistDescription = playlist.description,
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
            bridge.createPlaylist(trimmed, description)
                .onSuccess { pl ->
                    _ui.update { s ->
                        s.copy(
                            playlists = listOf(pl) + s.playlists.filterNot { it.id == pl.id },
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Playlist \"${pl.name}\" dibuat."
                            } else {
                                "Playlist \"${pl.name}\" created."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal membuat playlist."
                            } else {
                                "Failed to create playlist."
                            },
                        )
                    }
                }
        }
    }

    fun updatePlaylist(playlistId: String, name: String, description: String = "") {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val descTrimmed = description.trim()
        viewModelScope.launch(Dispatchers.IO) {
            bridge.updatePlaylist(playlistId, trimmed, descTrimmed)
                .onSuccess { updated ->
                    _ui.update { s ->
                        val nextPlaylists = s.playlists.map { if (it.id == playlistId) updated else it }
                        val nextDetail = s.detailSheet?.let { d ->
                            if (d.playlistId == playlistId) {
                                d.copy(
                                    title = updated.name,
                                    playlistDescription = updated.description,
                                )
                            } else {
                                d
                            }
                        }
                        val nextManaged = s.managedPlaylist?.let { m ->
                            if (m.id == playlistId) updated else m
                        }
                        s.copy(
                            playlists = nextPlaylists,
                            detailSheet = nextDetail,
                            managedPlaylist = nextManaged,
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Playlist \"${updated.name}\" diperbarui."
                            } else {
                                "Playlist \"${updated.name}\" updated."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal memperbarui playlist."
                            } else {
                                "Failed to update playlist."
                            },
                        )
                    }
                }
        }
    }

    fun deletePlaylist(playlistId: String) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.deletePlaylist(playlistId)
                .onSuccess {
                    _ui.update { s ->
                        val closingManaged = s.managedPlaylist?.id == playlistId
                        s.copy(
                            playlists = s.playlists.filterNot { it.id == playlistId },
                            detailSheet = if (s.detailSheet?.playlistId == playlistId) null else s.detailSheet,
                            managedPlaylist = if (closingManaged) null else s.managedPlaylist,
                            managedPlaylistTracks = if (closingManaged) emptyList() else s.managedPlaylistTracks,
                            managedPlaylistLoading = if (closingManaged) false else s.managedPlaylistLoading,
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Playlist dihapus."
                            } else {
                                "Playlist deleted."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menghapus playlist."
                            } else {
                                "Failed to delete playlist."
                            },
                        )
                    }
                }
        }
    }

    fun openAddToPlaylist(track: PlayerTrack) {
        if (track.id.startsWith("local::")) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Lagu lokal belum bisa ditambahkan ke playlist server."
                    } else {
                        "Local tracks cannot be added to server playlists yet."
                    },
                )
            }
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
            bridge.addTrackToPlaylist(playlistId, track.id)
                .onSuccess {
                    val plName = _ui.value.playlists.firstOrNull { it.id == playlistId }?.name ?: "Playlist"
                    _ui.update { s ->
                        s.copy(
                            addToPlaylistTarget = null,
                            statusMessage = if (uiStrings().isIndonesian) {
                                "\"${track.title}\" ditambahkan ke $plName."
                            } else {
                                "Added \"${track.title}\" to $plName."
                            },
                        )
                    }
                    refreshCollections()
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menambah ke playlist."
                            } else {
                                "Failed to add to playlist."
                            },
                        )
                    }
                }
        }
    }

    fun removeTrackFromPlaylist(playlistId: String, position: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.removeTrackFromPlaylist(playlistId, position)
                .onSuccess {
                    val curSheet = _ui.value.detailSheet
                    if (curSheet?.playlistId == playlistId) {
                        val pl = _ui.value.playlists.firstOrNull { it.id == playlistId }
                            ?: PlaylistSummary(id = playlistId, name = curSheet.title)
                        openPlaylist(pl)
                    }
                    refreshCollections()
                    _ui.update {
                        it.copy(
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Lagu dihapus dari playlist."
                            } else {
                                "Removed track from playlist."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menghapus dari playlist."
                            } else {
                                "Failed to remove from playlist."
                            },
                        )
                    }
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
        val gen = accountGen.get()
        _ui.update { it.copy(profileStatsLoading = true, vaultTracksLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val accts = bridge.listAccounts().getOrDefault(emptyList())
            val quota = bridge.vaultQuota().getOrNull()
            val stats = bridge.getProfileStats().getOrNull()
            val profile = bridge.getProfile().getOrNull()
            val vaultLib = bridge.loadLibrary("personal", "").getOrNull()
            if (accountGen.get() != gen) return@launch
            val avatarPath = profile?.let { resolveAvatarPath(it) }
            if (accountGen.get() != gen) return@launch
            _ui.update { s ->
                val nextProfile = profile ?: s.profileUser
                val base = s.copy(
                    savedAccounts = accts,
                    profileStats = stats ?: s.profileStats,
                    profileStatsLoading = false,
                    profileUser = nextProfile,
                    profileAvatarPath = if (profile != null) avatarPath else s.profileAvatarPath,
                    vaultTracks = vaultLib?.tracks ?: s.vaultTracks,
                    vaultTracksLoading = false,
                )
                if (quota != null) reconcileVaultQuotaState(base, quota) else base
            }
            refreshStatsForPeriod(_ui.value.statsPeriod, force = true)
            if (stats != null && stats.topSongs.isNotEmpty()) {
                prefetchCovers(stats.topSongs.map { it.track.coverHash }.distinct())
            }
            if (vaultLib != null && vaultLib.tracks.isNotEmpty()) {
                prefetchCovers(vaultLib.tracks.map { it.coverHash }.distinct().take(40))
            }
        }
    }

    fun setStatsPeriod(period: String) {
        val norm = when (period.trim().lowercase()) {
            "day", "week", "month", "year" -> period.trim().lowercase()
            else -> "week"
        }
        if (_ui.value.statsPeriod == norm && _ui.value.statsPeriodPayload?.period == norm) return
        _ui.update {
            it.copy(
                statsPeriod = norm,
                statsPeriodPayload = null,
                statsChartError = null,
            )
        }
        refreshStatsForPeriod(norm, force = true)
    }

    fun setStatsMetric(metric: String) {
        val norm = if (metric == "time") "time" else "plays"
        _ui.update { it.copy(statsMetric = norm) }
    }

    fun refreshStatsForPeriod(period: String = _ui.value.statsPeriod, force: Boolean = false) {
        val norm = when (period.trim().lowercase()) {
            "day", "week", "month", "year" -> period.trim().lowercase()
            else -> "week"
        }
        if (!force && _ui.value.statsPeriodPayload?.period == norm) return
        val gen = accountGen.get()
        _ui.update {
            it.copy(
                statsPeriod = norm,
                statsPeriodPayload = if (it.statsPeriodPayload?.period == norm) it.statsPeriodPayload else null,
                statsChartLoading = true,
                statsChartError = null,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val tz = java.util.TimeZone.getDefault()
            val offsetMins = tz.getOffset(System.currentTimeMillis()) / 60_000
            val tzId = tz.id.orEmpty()
            val res = bridge.getProfileStatsForPeriod(5, norm, offsetMins, tzId)
            if (accountGen.get() != gen || _ui.value.statsPeriod != norm) return@launch
            res.onSuccess { payload ->
                _ui.update {
                    it.copy(
                        statsPeriodPayload = payload.copy(period = norm),
                        statsChartLoading = false,
                        statsChartError = null,
                    )
                }
                if (payload.topSongs.isNotEmpty()) {
                    prefetchCovers(payload.topSongs.map { it.track.coverHash }.distinct())
                }
            }.onFailure { err ->
                _ui.update {
                    it.copy(
                        statsPeriodPayload = null,
                        statsChartLoading = false,
                        statsChartError = err.message,
                    )
                }
            }
        }
    }

    private fun uiStrings() = resolveBanksalStrings(_ui.value.settings.language)

    private fun avatarVersionFromUrl(url: String): String =
        Regex("(?:[?&])v=([^&#]+)").find(url)?.groupValues?.getOrNull(1).orEmpty()

    private fun resolveAvatarPath(profile: UserProfile): String? {
        val version = avatarVersionFromUrl(profile.avatarUrl)
        if (profile.id <= 0L || version.isEmpty()) return null
        return bridge.fetchAvatarPath(profile.id, version)
    }

    fun onUsernameDraftChanged(raw: String) {
        usernameCheckJob?.cancel()
        val valTrim = raw.trim()
        val current = _ui.value.profileUser?.username.orEmpty()
        val gen = _ui.value.usernameCheckGen + 1L
        if (valTrim.isEmpty()) {
            _ui.update {
                it.copy(
                    usernameCheckGen = gen,
                    usernameCheckState = "invalid",
                    usernameCheckReason = if (uiStrings().isIndonesian) "Username wajib diisi." else "Username is required.",
                )
            }
            return
        }
        if (valTrim == current) {
            _ui.update {
                it.copy(
                    usernameCheckGen = gen,
                    usernameCheckState = "unchanged",
                    usernameCheckReason = "",
                )
            }
            return
        }
        val acctGen = accountGen.get()
        _ui.update { it.copy(usernameCheckGen = gen, usernameCheckState = "checking", usernameCheckReason = "") }
        usernameCheckJob = viewModelScope.launch(Dispatchers.IO) {
            delay(350)
            bridge.checkUsername(valTrim)
                .onSuccess { res ->
                    if (accountGen.get() != acctGen || _ui.value.usernameCheckGen != gen) return@onSuccess
                    val (st, reason) = when {
                        !res.valid -> "invalid" to res.reason.ifBlank { uiStrings().usernameInvalid }
                        res.unchanged -> "unchanged" to ""
                        res.available -> "available" to ""
                        else -> "taken" to res.reason.ifBlank { uiStrings().usernameTaken }
                    }
                    _ui.update { it.copy(usernameCheckState = st, usernameCheckReason = reason) }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen || _ui.value.usernameCheckGen != gen) return@onFailure
                    _ui.update { it.copy(usernameCheckState = "error", usernameCheckReason = err.message.orEmpty()) }
                }
        }
    }

    fun changeUsername(username: String, currentPassword: String) {
        if (_ui.value.usernameBusy) return
        val str = uiStrings()
        val next = username.trim()
        if (next.isEmpty() || currentPassword.isEmpty()) {
            _ui.update { it.copy(statusMessage = str.passwordCurrentRequiredMsg) }
            return
        }
        usernameCheckJob?.cancel()
        val acctGen = accountGen.get()
        _ui.update {
            it.copy(
                usernameBusy = true,
                usernameCheckGen = it.usernameCheckGen + 1L,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.changeUsername(next, currentPassword)
                .onSuccess { user ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val accts = bridge.listAccounts().getOrDefault(emptyList())
                    val msg = if (str.isIndonesian) "Username diubah menjadi ${user.username}."
                    else "Username updated to ${user.username}."
                    _ui.update { s ->
                        s.copy(
                            profileUser = user,
                            account = s.account?.copy(username = user.username),
                            savedAccounts = accts,
                            usernameBusy = false,
                            usernameCheckState = "unchanged",
                            usernameCheckReason = "",
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update {
                        it.copy(
                            usernameBusy = false,
                            usernameCheckState = "error",
                            usernameCheckReason = err.message.orEmpty(),
                            statusMessage = err.message,
                        )
                    }
                }
        }
    }

    fun saveProfile(
        displayName: String,
        bio: String,
        email: String,
        currentPassword: String = "",
    ) {
        val str = uiStrings()
        val display = displayName.trim()
        val cleanBio = bio.trim()
        val cleanEmail = email.trim()
        val curProfile = _ui.value.profileUser
        val needsReauth = curProfile?.emailVerified == true &&
            !cleanEmail.equals(curProfile.email.trim(), ignoreCase = true)
        if (display.isEmpty()) {
            _ui.update { it.copy(statusMessage = str.profileDisplayRequiredMsg) }
            return
        }
        if (display.length > 60 || cleanBio.length > 300 || cleanEmail.length > 160 ||
            (cleanEmail.isNotEmpty() && !Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$").matches(cleanEmail))
        ) {
            _ui.update {
                it.copy(
                    statusMessage = if (cleanEmail.isNotEmpty() && !Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$").matches(cleanEmail)) {
                        str.profileEmailInvalidMsg
                    } else {
                        str.profileSaveFailedMsg
                    },
                )
            }
            return
        }
        if (needsReauth && currentPassword.isEmpty()) {
            _ui.update { it.copy(statusMessage = str.passwordCurrentRequiredMsg) }
            return
        }
        val acctGen = accountGen.get()
        _ui.update { it.copy(profileBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.updateProfileV2(display, cleanBio, cleanEmail, if (needsReauth) currentPassword else "")
                .onSuccess { res ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val avatarPath = resolveAvatarPath(res.user)
                    if (accountGen.get() != acctGen) return@onSuccess
                    val msg = if (res.verificationSent && res.pendingEmail.isNotBlank()) {
                        if (str.isIndonesian) "Kode verifikasi dikirim ke ${res.pendingEmail}."
                        else "Verification code sent to ${res.pendingEmail}."
                    } else {
                        str.profileSavedMsg
                    }
                    _ui.update { s ->
                        s.copy(
                            profileUser = res.user,
                            profileAvatarPath = avatarPath,
                            profileBusy = false,
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update {
                        it.copy(
                            profileBusy = false,
                            statusMessage = err.message ?: str.profileSaveFailedMsg,
                        )
                    }
                }
        }
    }

    fun sendEmailVerification(email: String = "", currentPassword: String = "") {
        if (_ui.value.emailOtpBusy) return
        val str = uiStrings()
        val acctGen = accountGen.get()
        _ui.update { it.copy(emailOtpBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.requestEmailBind(email.trim(), currentPassword)
                .onSuccess { res ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val msg = if (str.isIndonesian) "Kode verifikasi dikirim ke ${res.pendingEmail}."
                    else "Verification code sent to ${res.pendingEmail}."
                    _ui.update { s ->
                        s.copy(
                            profileUser = res.user,
                            emailOtpBusy = false,
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update { it.copy(emailOtpBusy = false, statusMessage = err.message) }
                }
        }
    }

    fun confirmEmailBind(code: String) {
        if (_ui.value.emailOtpBusy) return
        val str = uiStrings()
        val clean = code.trim()
        if (clean.length != 6) {
            _ui.update { it.copy(statusMessage = str.otpCodePlaceholder) }
            return
        }
        val acctGen = accountGen.get()
        _ui.update { it.copy(emailOtpBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.confirmEmailBind(clean)
                .onSuccess { user ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val msg = if (str.isIndonesian) "Email berhasil diverifikasi." else "Email verified successfully."
                    _ui.update { s ->
                        s.copy(
                            profileUser = user,
                            emailOtpBusy = false,
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update { it.copy(emailOtpBusy = false, statusMessage = err.message) }
                }
        }
    }

    fun cancelPendingEmail() {
        if (_ui.value.emailOtpBusy) return
        val str = uiStrings()
        val acctGen = accountGen.get()
        _ui.update { it.copy(emailOtpBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.cancelPendingEmail()
                .onSuccess { user ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val msg = if (str.isIndonesian) "Perubahan email dibatalkan." else "Pending email canceled."
                    _ui.update { s ->
                        s.copy(
                            profileUser = user,
                            emailOtpBusy = false,
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update { it.copy(emailOtpBusy = false, statusMessage = err.message) }
                }
        }
    }

    fun sendPasswordChangeCode() {
        if (_ui.value.passwordCodeBusy) return
        val str = uiStrings()
        val acctGen = accountGen.get()
        _ui.update { it.copy(passwordCodeBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.requestPasswordChangeCode()
                .onSuccess { res ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    val msg = if (str.isIndonesian) "Kode konfirmasi dikirim ke ${res.emailMasked}."
                    else "Confirmation code sent to ${res.emailMasked}."
                    _ui.update { s ->
                        s.copy(
                            passwordCodeBusy = false,
                            passwordOtpSentTo = res.emailMasked,
                            statusMessage = msg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update { it.copy(passwordCodeBusy = false, statusMessage = err.message) }
                }
        }
    }

    fun changePassword(currentPassword: String, newPassword: String, code: String = "") {
        val str = uiStrings()
        if (currentPassword.isEmpty()) {
            _ui.update { it.copy(statusMessage = str.passwordCurrentRequiredMsg) }
            return
        }
        if (newPassword.length < 8) {
            _ui.update { it.copy(statusMessage = str.passwordMinMsg) }
            return
        }
        val needsOtp = _ui.value.profileUser?.emailVerified == true
        if (needsOtp && code.trim().length != 6) {
            _ui.update { it.copy(statusMessage = str.otpCodePlaceholder) }
            return
        }
        if (_ui.value.passwordBusy) return
        val acctGen = accountGen.get()
        _ui.update { it.copy(passwordBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.changePasswordWithCode(currentPassword, newPassword, if (needsOtp) code.trim() else "")
                .onSuccess { keptSession ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    if (keptSession) {
                        val msg = if (str.isIndonesian) {
                            "Kata sandi diperbarui. Perangkat lain otomatis keluar."
                        } else {
                            "Password updated. Other devices have been signed out."
                        }
                        _ui.update {
                            it.copy(
                                passwordBusy = false,
                                passwordOtpSentTo = "",
                                statusMessage = msg,
                                statusIsError = false,
                            )
                        }
                    } else {
                        val msg = if (str.isIndonesian) {
                            "Kata sandi diperbarui. Silakan masuk kembali dengan kata sandi baru."
                        } else {
                            "Password updated. Please sign in again with your new password."
                        }
                        logout(msg)
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update {
                        it.copy(
                            passwordBusy = false,
                            statusMessage = err.message ?: str.passwordChangeFailedMsg,
                        )
                    }
                }
        }
    }

    fun startPasswordReset() {
        _ui.update {
            it.copy(
                resetGen = it.resetGen + 1L,
                resetBusy = false,
                resetStep = "request",
                resetInfo = null,
                resetError = null,
            )
        }
    }

    fun restartPasswordReset() {
        _ui.update {
            it.copy(
                resetGen = it.resetGen + 1L,
                resetBusy = false,
                resetStep = "request",
                resetInfo = null,
                resetError = null,
            )
        }
    }

    fun cancelPasswordReset() {
        _ui.update {
            it.copy(
                resetGen = it.resetGen + 1L,
                resetBusy = false,
                resetStep = "",
                resetInfo = null,
                resetError = null,
            )
        }
    }

    fun requestPasswordReset(serverUrl: String, email: String) {
        if (_ui.value.resetBusy) return
        val str = uiStrings()
        val cleanEmail = email.trim()
        val cleanServer = serverUrl.trim()
        if (cleanServer.isEmpty() || cleanEmail.isEmpty() ||
            !Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$").matches(cleanEmail)
        ) {
            _ui.update { it.copy(resetError = str.profileEmailInvalidMsg) }
            return
        }
        val gen = _ui.value.resetGen + 1L
        _ui.update { it.copy(resetGen = gen, resetBusy = true, resetError = null, resetInfo = null) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.requestPasswordReset(cleanServer, cleanEmail)
                .onSuccess {
                    _ui.update { s ->
                        if (s.resetGen != gen) s
                        else s.copy(
                            resetBusy = false,
                            resetStep = "confirm",
                            resetInfo = str.resetNeutralSentMsg,
                            resetError = null,
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update { s ->
                        if (s.resetGen != gen) s
                        else s.copy(
                            resetBusy = false,
                            resetError = err.message ?: str.profileSaveFailedMsg,
                        )
                    }
                }
        }
    }

    fun confirmPasswordReset(
        serverUrl: String,
        email: String,
        code: String,
        newPassword: String,
        logoutOnSuccess: Boolean = false,
    ) {
        if (_ui.value.resetBusy) return
        val str = uiStrings()
        if (code.trim().length != 6) {
            _ui.update { it.copy(resetError = str.otpCodePlaceholder) }
            return
        }
        if (newPassword.length < 8) {
            _ui.update { it.copy(resetError = str.passwordMinMsg) }
            return
        }
        val gen = _ui.value.resetGen + 1L
        val ownEmail = _ui.value.profileUser?.email?.trim().orEmpty()
        val matchesOwnAccount = ownEmail.isNotEmpty() && email.trim().equals(ownEmail, ignoreCase = true)
        _ui.update { it.copy(resetGen = gen, resetBusy = true, resetError = null) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.confirmPasswordReset(serverUrl.trim(), email.trim(), code.trim(), newPassword)
                .onSuccess {
                    var matched = false
                    _ui.update { s ->
                        if (s.resetGen != gen) {
                            s
                        } else {
                            matched = true
                            s.copy(
                                resetBusy = false,
                                resetStep = "",
                                resetInfo = null,
                                resetError = null,
                                statusMessage = str.resetSuccessMsg,
                            )
                        }
                    }
                    if (matched && logoutOnSuccess && matchesOwnAccount) {
                        logout(str.resetSuccessMsg)
                    }
                }
                .onFailure { err ->
                    _ui.update { s ->
                        if (s.resetGen != gen) s
                        else s.copy(
                            resetBusy = false,
                            resetError = err.message ?: str.passwordChangeFailedMsg,
                        )
                    }
                }
        }
    }

    fun uploadAvatarUri(uri: Uri) {
        val app = getApplication<Application>()
        val str = uiStrings()
        if (_ui.value.avatarBusy) return
        val acctGen = accountGen.get()
        _ui.update { it.copy(avatarBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val tmpDir = File(app.cacheDir, "avatar_upload_tmp").apply { mkdirs() }
            val tmpFile = File(tmpDir, "avatar_${UUID.randomUUID()}")
            try {
                val resolver = app.contentResolver
                val input = resolver.openInputStream(uri)
                if (input == null) {
                    if (accountGen.get() == acctGen) {
                        _ui.update { it.copy(avatarBusy = false, statusMessage = str.avatarUpdateFailedMsg) }
                    }
                    return@launch
                }
                var total = 0L
                var tooLarge = false
                input.use { inp ->
                    tmpFile.outputStream().use { out ->
                        val buf = ByteArray(16 * 1024)
                        while (true) {
                            val n = inp.read(buf)
                            if (n <= 0) break
                            total += n
                            if (total > 1024L * 1024L) {
                                tooLarge = true
                                break
                            }
                            out.write(buf, 0, n)
                        }
                    }
                }
                if (tooLarge) {
                    tmpFile.delete()
                    if (accountGen.get() == acctGen) {
                        _ui.update {
                            it.copy(
                                avatarBusy = false,
                                statusMessage = if (str.isIndonesian) "Ukuran avatar maksimal 1 MB." else "Avatar size must be 1 MB or less.",
                            )
                        }
                    }
                    return@launch
                }
                if (total <= 0L) {
                    tmpFile.delete()
                    if (accountGen.get() == acctGen) {
                        _ui.update {
                            it.copy(
                                avatarBusy = false,
                                statusMessage = if (str.isIndonesian) "Berkas avatar kosong." else "Avatar file is empty.",
                            )
                        }
                    }
                    return@launch
                }
                bridge.uploadAvatar(tmpFile.absolutePath)
                    .onSuccess { user ->
                        if (accountGen.get() != acctGen) return@onSuccess
                        val avatarPath = resolveAvatarPath(user)
                        if (accountGen.get() != acctGen) return@onSuccess
                        _ui.update { s ->
                            s.copy(
                                profileUser = user,
                                profileAvatarPath = avatarPath,
                                avatarBusy = false,
                                statusMessage = str.profileAvatarUpdatedMsg,
                            )
                        }
                    }
                    .onFailure { err ->
                        if (accountGen.get() != acctGen) return@onFailure
                        _ui.update {
                            it.copy(
                                avatarBusy = false,
                                statusMessage = err.message ?: str.avatarUpdateFailedMsg,
                            )
                        }
                    }
            } catch (_: Throwable) {
                if (accountGen.get() == acctGen) {
                    _ui.update {
                        it.copy(
                            avatarBusy = false,
                            statusMessage = str.avatarUpdateFailedMsg,
                        )
                    }
                }
            } finally {
                runCatching { tmpFile.delete() }
            }
        }
    }

    fun deleteAvatar() {
        val str = uiStrings()
        if (_ui.value.avatarBusy) return
        val acctGen = accountGen.get()
        _ui.update { it.copy(avatarBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.deleteAvatar()
                .onSuccess { user ->
                    if (accountGen.get() != acctGen) return@onSuccess
                    _ui.update {
                        it.copy(
                            profileUser = user,
                            profileAvatarPath = null,
                            avatarBusy = false,
                            statusMessage = str.profileAvatarDeletedMsg,
                        )
                    }
                }
                .onFailure { err ->
                    if (accountGen.get() != acctGen) return@onFailure
                    _ui.update {
                        it.copy(
                            avatarBusy = false,
                            statusMessage = err.message ?: str.avatarUpdateFailedMsg,
                        )
                    }
                }
        }
    }

    fun deleteVaultTracks(tracks: List<PlayerTrack>, deleteFile: Boolean = true) {
        val ids = tracks.map { it.id }.distinct().filter { it.isNotBlank() }
        if (ids.isEmpty() || _ui.value.vaultBulkBusy) return
        val str = uiStrings()
        _ui.update { it.copy(vaultBulkBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            var deletedTotal = 0
            var lastUsedBytes: Long? = null
            var failure: Throwable? = null
            val deletedIds = mutableSetOf<String>()
            try {
                for (chunk in ids.chunked(100)) {
                    val res = bridge.deleteVaultTracks(chunk, deleteFile).getOrElse { err ->
                        failure = err
                        null
                    } ?: break
                    deletedTotal += res.deleted
                    lastUsedBytes = res.usedBytes
                    deletedIds += chunk
                }
            } catch (t: Throwable) {
                failure = t
            }
            if (failure != null && deletedIds.isEmpty()) {
                _ui.update {
                    it.copy(
                        vaultBulkBusy = false,
                        statusMessage = failure?.message ?: str.vaultActionFailedMsg,
                    )
                }
                return@launch
            }
            val idSet = deletedIds
            val cachedPaths = _ui.value.offlineEntries
                .filter { it.track.id in idSet }
                .map { it.localPath }
                .filter { it.isNotBlank() }
            for (p in cachedPaths) {
                OfflineMusicStorage.deletePublicMusicEntry(getApplication(), p)
            }
            _ui.update { s ->
                s.copy(
                    vaultBulkBusy = false,
                    vaultQuota = lastUsedBytes?.let { s.vaultQuota.copy(usedBytes = it) } ?: s.vaultQuota,
                    vaultTracks = s.vaultTracks.filterNot { it.id in idSet },
                    serverTracks = s.serverTracks.filterNot { it.id in idSet },
                    favoriteTracks = s.favoriteTracks.filterNot { it.id in idSet },
                    offlineEntries = s.offlineEntries.filterNot { it.track.id in idSet },
                    offlineDownloads = s.offlineDownloads.filterNot { it.track.id in idSet },
                    inspectedTrack = if (s.inspectedTrack?.id in idSet) null else s.inspectedTrack,
                    detailSheet = s.detailSheet?.copy(tracks = s.detailSheet.tracks.filterNot { it.id in idSet }),
                    statusMessage = if (deletedTotal > 0) str.vaultTracksDeleted(deletedTotal) else (failure?.message ?: str.vaultActionFailedMsg),
                )
            }
            rebuildVisibleLibrary()
            loadVaultQuota()
            refreshProfileData()
        }
    }

    fun updateVaultVisibility(tracks: List<PlayerTrack>, visibility: String) {
        val allowed = setOf("private", "public_stream", "public_download")
        val vis = visibility.trim().lowercase()
        if (vis !in allowed) return
        val ids = tracks.map { it.id }.distinct().filter { it.isNotBlank() }
        if (ids.isEmpty() || _ui.value.vaultBulkBusy) return
        val str = uiStrings()
        if (vis == "public_stream" && tracks.any { !it.storageId.isNullOrBlank() }) {
            _ui.update { it.copy(statusMessage = str.vaultByoStreamOnlyNote) }
            return
        }
        _ui.update { it.copy(vaultBulkBusy = true) }
        viewModelScope.launch(Dispatchers.IO) {
            var updatedTotal = 0
            var failure: Throwable? = null
            val updatedIds = mutableSetOf<String>()
            try {
                for (chunk in ids.chunked(100)) {
                    val res = bridge.updateVaultVisibility(chunk, vis).getOrElse { err ->
                        failure = err
                        null
                    } ?: break
                    updatedTotal += res.updated
                    updatedIds += chunk
                }
            } catch (t: Throwable) {
                failure = t
            }
            if (failure != null && updatedTotal == 0) {
                _ui.update {
                    it.copy(
                        vaultBulkBusy = false,
                        statusMessage = failure?.message ?: str.vaultActionFailedMsg,
                    )
                }
                return@launch
            }
            val idSet = updatedIds
            fun patch(list: List<PlayerTrack>) = list.map { t ->
                if (t.id in idSet) {
                    // Pemilik Vault selalu tetap diizinkan mengunduh lagunya sendiri walau visibilitasnya public_stream.
                    t.copy(
                        visibility = vis,
                        downloadAllowed = true,
                        downloadDenyReason = "",
                    )
                } else t
            }
            val label = when (vis) {
                "public_stream" -> str.vaultVisibilityPublicStream
                "public_download" -> str.vaultVisibilityPublicDownload
                else -> str.vaultVisibilityPrivate
            }
            _ui.update { s ->
                s.copy(
                    vaultBulkBusy = false,
                    vaultTracks = patch(s.vaultTracks),
                    serverTracks = patch(s.serverTracks),
                    favoriteTracks = patch(s.favoriteTracks),
                    detailSheet = s.detailSheet?.copy(tracks = patch(s.detailSheet.tracks)),
                    offlineEntries = s.offlineEntries.map { e ->
                        if (e.track.id in idSet) e.copy(track = e.track.copy(visibility = vis, downloadAllowed = true, downloadDenyReason = "")) else e
                    },
                    inspectedTrack = s.inspectedTrack?.let { t ->
                        if (t.id in idSet) t.copy(visibility = vis, downloadAllowed = true, downloadDenyReason = "") else t
                    },
                    statusMessage = if (updatedTotal > 0) str.vaultVisibilityUpdated(updatedTotal, label) else (failure?.message ?: str.vaultActionFailedMsg),
                )
            }
            rebuildVisibleLibrary()
        }
    }

    fun deleteVaultTrack(track: PlayerTrack, deleteFile: Boolean = true) {
        deleteVaultTracks(listOf(track), deleteFile)
    }

    @Deprecated("Use deleteVaultTracks")
    private fun legacyDeleteVaultTrack(track: PlayerTrack, deleteFile: Boolean = true) {
        viewModelScope.launch(Dispatchers.IO) {
            val cachedPath = _ui.value.offlineEntries.firstOrNull { it.track.id == track.id }?.localPath
            bridge.deleteVaultTrack(track.id, deleteFile)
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
                            statusMessage = if (uiStrings().isIndonesian) {
                                "\"${track.title}\" dihapus dari Personal Vault."
                            } else {
                                "Deleted \"${track.title}\" from Personal Vault."
                            },
                        )
                    }
                    rebuildVisibleLibrary()
                    loadVaultQuota()
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menghapus lagu dari Vault."
                            } else {
                                "Failed to delete track from Vault."
                            },
                        )
                    }
                }
        }
    }

    fun updateVaultTrackMetadata(
        track: PlayerTrack,
        title: String,
        artist: String,
        album: String,
        albumArtist: String = track.albumArtist,
        trackNo: Int,
    ) {
        val cleanTitle = title.trim()
        if (cleanTitle.isEmpty()) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Judul lagu wajib diisi."
                    } else {
                        "Track title is required."
                    },
                )
            }
            return
        }
        val cleanArtist = artist.trim()
        val cleanAlbum = album.trim()
        val cleanAlbumArtist = albumArtist.trim()
        val updateAlbumArtist = shouldSendAlbumArtistUpdate(
            prevArtist = track.artist,
            prevAlbumArtist = track.albumArtist,
            nextAlbumArtist = cleanAlbumArtist,
        )
        viewModelScope.launch(Dispatchers.IO) {
            bridge.updateVaultTrackMetadata(
                trackId = track.id,
                title = cleanTitle,
                artist = cleanArtist,
                album = cleanAlbum,
                albumArtist = if (updateAlbumArtist) cleanAlbumArtist else "",
                updateAlbumArtist = updateAlbumArtist,
                trackNo = trackNo.coerceAtLeast(0),
            ).onSuccess { res ->
                val nextAlbumArtist = resolveNextAlbumArtist(
                    prevArtist = track.artist,
                    prevAlbumArtist = track.albumArtist,
                    nextArtist = res.artist,
                    result = res,
                )
                fun patch(list: List<PlayerTrack>) = list.map { t ->
                    if (t.id == track.id) {
                        t.copy(
                            title = res.title,
                            artist = res.artist,
                            album = res.album,
                            albumArtist = nextAlbumArtist,
                            trackNo = res.trackNo,
                        )
                    } else t
                }
                val note = if (res.syncedToServer) {
                    if (uiStrings().isIndonesian) {
                        "Metadata \"${res.title}\" diperbarui di server Vault."
                    } else {
                        "Updated metadata for \"${res.title}\" in Vault."
                    }
                } else {
                    if (uiStrings().isIndonesian) {
                        "Tersimpan di perangkat (endpoint edit metadata server belum aktif)."
                    } else {
                        "Saved locally (server metadata edit endpoint is not enabled)."
                    }
                }
                _ui.update { s ->
                    s.copy(
                        vaultTracks = patch(s.vaultTracks),
                        serverTracks = patch(s.serverTracks),
                        favoriteTracks = patch(s.favoriteTracks),
                        detailSheet = s.detailSheet?.copy(tracks = patch(s.detailSheet.tracks)),
                        inspectedTrack = s.inspectedTrack?.let {
                            if (it.id == track.id) {
                                it.copy(
                                    title = res.title,
                                    artist = res.artist,
                                    album = res.album,
                                    albumArtist = nextAlbumArtist,
                                    trackNo = res.trackNo,
                                )
                            } else it
                        },
                        statusMessage = note,
                    )
                }
                rebuildVisibleLibrary()
            }.onFailure { err ->
                _ui.update {
                    it.copy(
                        statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                            "Gagal memperbarui metadata."
                        } else {
                            "Failed to update metadata."
                        },
                    )
                }
            }
        }
    }

    fun switchAccount(accountId: String) {
        if (_ui.value.account?.id == accountId) return
        accountGen.incrementAndGet()
        usernameCheckJob?.cancel()
        viewModelScope.launch(Dispatchers.IO) {
            resetUploadsOnAccountChange()
            runCatching { bridge.cancelUpload("") }
            BanksalPlaybackService.stop(getApplication())
            bridge.switchAccount(accountId)
                .onSuccess { acct ->
                    lastLoadedLyricsTrackId = ""
                    _ui.update { s ->
                        s.copy(
                            account = acct,
                            expiredSessionInfo = null,
                            collectionsOpen = false,
                            collectionsBulkBusy = false,
                            managedPlaylist = null,
                            managedPlaylistTracks = emptyList(),
                            managedPlaylistLoading = false,
                            nowPlayingOpen = false,
                            detailSheet = null,
                            serverTracks = emptyList(),
                            serverArtists = emptyList(),
                            serverAlbums = emptyList(),
                            favoriteTracks = emptyList(),
                            playlists = emptyList(),
                            offlineEntries = emptyList(),
                            offlineTotalBytes = 0L,
                            offlineDownloads = emptyList(),
                            vaultUploads = emptyList(),
                            lyrics = emptyList(),
                            plainLyrics = "",
                            player = PlayerStatePayload(),
                            profileStats = ProfileStatsPayload(),
                            statsPeriodPayload = null,
                            statsChartLoading = false,
                            statsChartError = null,
                            profileUser = null,
                            profileAvatarPath = null,
                            profileBusy = false,
                            usernameBusy = false,
                            usernameCheckState = "",
                            usernameCheckReason = "",
                            usernameCheckGen = s.usernameCheckGen + 1L,
                            emailOtpBusy = false,
                            passwordCodeBusy = false,
                            passwordOtpSentTo = "",
                            avatarBusy = false,
                            passwordBusy = false,
                            vaultBulkBusy = false,
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Beralih ke akun ${acct.username}."
                            } else {
                                "Switched to account ${acct.username}."
                            },
                            statusIsError = false,
                        )
                    }
                    restorePlaybackSession()
                    loadServerLibrary()
                    loadVaultQuota()
                    refreshCollections()
                    refreshProfileData()
                    refreshOffline()
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal mengganti akun."
                            } else {
                                "Failed to switch account."
                            },
                        )
                    }
                }
        }
    }

    fun removeSavedAccount(accountId: String) {
        val wasActive = _ui.value.account?.id == accountId
        val opGen = if (wasActive) {
            usernameCheckJob?.cancel()
            accountGen.incrementAndGet()
        } else {
            accountGen.get()
        }
        viewModelScope.launch(Dispatchers.IO) {
            if (wasActive) {
                resetUploadsOnAccountChange()
                runCatching { bridge.cancelUpload("") }
                BanksalPlaybackService.stop(getApplication())
            }
            bridge.removeAccount(accountId)
                .onSuccess { remaining ->
                    if (wasActive && accountGen.get() == opGen) {
                        lastLoadedLyricsTrackId = ""
                        _ui.update {
                            it.copy(
                                account = null,
                                savedAccounts = remaining,
                                expiredSessionInfo = null,
                                profileOpen = false,
                                vaultOpen = false,
                                collectionsOpen = false,
                                collectionsBulkBusy = false,
                                managedPlaylist = null,
                                managedPlaylistTracks = emptyList(),
                                managedPlaylistLoading = false,
                                nowPlayingOpen = false,
                                detailSheet = null,
                                offlineEntries = emptyList(),
                                offlineTotalBytes = 0L,
                                offlineDownloads = emptyList(),
                                player = PlayerStatePayload(),
                                profileStats = ProfileStatsPayload(),
                                statsPeriodPayload = null,
                                statsChartLoading = false,
                                statsChartError = null,
                                profileUser = null,
                                profileAvatarPath = null,
                                usernameBusy = false,
                                usernameCheckState = "",
                                usernameCheckReason = "",
                                usernameCheckGen = it.usernameCheckGen + 1L,
                                emailOtpBusy = false,
                                passwordCodeBusy = false,
                                passwordOtpSentTo = "",
                                vaultUploads = emptyList(),
                                vaultBulkBusy = false,
                            )
                        }
                    } else if (!wasActive) {
                        _ui.update {
                            it.copy(
                                savedAccounts = remaining,
                                statusMessage = if (uiStrings().isIndonesian) {
                                    "Akun tersimpan dihapus."
                                } else {
                                    "Saved account removed."
                                },
                            )
                        }
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menghapus akun."
                            } else {
                                "Failed to remove account."
                            },
                        )
                    }
                }
        }
    }

    private fun scheduleUploadAutoDismiss(taskId: String) {
        uploadAutoDismissJobs.remove(taskId)?.cancel()
        val job = viewModelScope.launch {
            delay(5_000L)
            _ui.update { s ->
                val target = s.vaultUploads.firstOrNull { it.id == taskId }
                if (target != null && target.stage == UploadStage.DONE) {
                    s.copy(vaultUploads = s.vaultUploads.filterNot { it.id == taskId })
                } else {
                    s
                }
            }
            uploadAutoDismissJobs.remove(taskId)
        }
        uploadAutoDismissJobs[taskId] = job
    }

    private fun refreshUploadPausedAllFlag() {
        val active = _ui.value.vaultUploads.filter {
            it.stage == UploadStage.QUEUED ||
                it.stage == UploadStage.PREPARING ||
                it.stage == UploadStage.UPLOADING ||
                it.stage == UploadStage.PAUSED
        }
        uploadsPausedAll = active.isNotEmpty() && active.all { it.stage == UploadStage.PAUSED }
    }

    fun pauseUploadTask(taskId: String) {
        bumpUploadIntent(taskId)
        pausedUploadIds.add(taskId)
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id == taskId && (it.stage == UploadStage.QUEUED || it.stage == UploadStage.PREPARING || it.stage == UploadStage.UPLOADING)) {
                        it.copy(stage = UploadStage.PAUSED, bytesPerSec = 0L)
                    } else it
                },
            )
        }
        refreshUploadPausedAllFlag()
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setUploadPaused(taskId, true)
        }
    }

    fun resumeUploadTask(taskId: String) {
        bumpUploadIntent(taskId)
        pausedUploadIds.remove(taskId)
        uploadsPausedAll = false
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id == taskId && it.stage == UploadStage.PAUSED) {
                        it.copy(stage = UploadStage.QUEUED)
                    } else it
                },
            )
        }
        refreshUploadPausedAllFlag()
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setUploadPaused(taskId, false)
        }
    }

    fun pauseAllUploads() {
        val activeIds = _ui.value.vaultUploads
            .filter {
                it.stage == UploadStage.QUEUED ||
                    it.stage == UploadStage.PREPARING ||
                    it.stage == UploadStage.UPLOADING
            }
            .map { it.id }
        if (activeIds.isEmpty()) return
        activeIds.forEach { bumpUploadIntent(it) }
        uploadsPausedAll = true
        pausedUploadIds.addAll(activeIds)
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id in activeIds) it.copy(stage = UploadStage.PAUSED, bytesPerSec = 0L) else it
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setUploadPaused("", true)
        }
    }

    fun resumeAllUploads() {
        _ui.value.vaultUploads.filter { it.stage == UploadStage.PAUSED }.forEach { bumpUploadIntent(it.id) }
        uploadsPausedAll = false
        pausedUploadIds.clear()
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.stage == UploadStage.PAUSED) it.copy(stage = UploadStage.QUEUED) else it
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setUploadPaused("", false)
        }
    }

    fun cancelUploadTask(taskId: String) {
        uploadAutoDismissJobs.remove(taskId)?.cancel()
        val target = _ui.value.vaultUploads.firstOrNull { it.id == taskId } ?: return
        if (target.stage == UploadStage.PROCESSING) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Sedang memproses di server — tidak dapat dibatalkan."
                    } else {
                        "Finalizing on server — cannot cancel now."
                    },
                )
            }
            return
        }
        if (target.stage == UploadStage.DONE || target.stage == UploadStage.FAILED || target.stage == UploadStage.CANCELLED) {
            dismissUploadTask(taskId)
            return
        }
        bumpUploadIntent(taskId)
        cancelledUploadIds.add(taskId)
        pausedUploadIds.remove(taskId)
        val savedSession = resumeSessions.remove(taskId)?.first.orEmpty()
        if (target.localPath.isNotBlank()) {
            runCatching { File(target.localPath).delete() }
        }
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id == taskId) {
                        it.copy(stage = UploadStage.CANCELLED, bytesPerSec = 0L, localPath = "", errorMessage = null)
                    } else it
                },
            )
        }
        refreshUploadPausedAllFlag()
        viewModelScope.launch(Dispatchers.IO) {
            bridge.cancelUploadSession(taskId, savedSession)
        }
    }

    fun cancelAllUploads() {
        val active = _ui.value.vaultUploads.filter {
            it.stage == UploadStage.QUEUED ||
                it.stage == UploadStage.PREPARING ||
                it.stage == UploadStage.UPLOADING ||
                it.stage == UploadStage.PAUSED
        }
        val hasProcessing = _ui.value.vaultUploads.any { it.stage == UploadStage.PROCESSING }
        if (active.isEmpty()) {
            if (hasProcessing) {
                _ui.update {
                    it.copy(
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Berkas sedang diproses di server dan tetap diselesaikan."
                        } else {
                            "Finalizing file on server — cannot cancel now."
                        },
                    )
                }
            }
            return
        }
        val ids = active.mapTo(HashSet()) { it.id }
        ids.forEach { bumpUploadIntent(it) }
        cancelledUploadIds.addAll(ids)
        pausedUploadIds.clear()
        uploadsPausedAll = false
        val savedSessionIds = ids.mapNotNull { resumeSessions.remove(it)?.first }.filter { it.isNotBlank() }
        active.forEach { t ->
            if (t.localPath.isNotBlank()) {
                runCatching { File(t.localPath).delete() }
            }
        }
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id in ids) {
                        it.copy(stage = UploadStage.CANCELLED, bytesPerSec = 0L, localPath = "", errorMessage = null)
                    } else it
                },
                statusMessage = if (hasProcessing) {
                    if (uiStrings().isIndonesian) {
                        "Antrean dibatalkan. Berkas yang sedang diproses tetap diselesaikan."
                    } else {
                        "Pending uploads cancelled. Finalizing file cannot be cancelled."
                    }
                } else {
                    s.statusMessage
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.cancelUpload("")
            savedSessionIds.forEach { uid -> runCatching { bridge.cancelUploadSession("", uid) } }
        }
    }

    fun clearCompletedUploads() {
        val removeIds = _ui.value.vaultUploads
            .filter { it.stage == UploadStage.DONE || it.stage == UploadStage.FAILED || it.stage == UploadStage.CANCELLED }
            .mapTo(HashSet()) { it.id }
        if (removeIds.isEmpty()) return
        removeIds.forEach { id ->
            uploadAutoDismissJobs.remove(id)?.cancel()
            pausedUploadIds.remove(id)
            cancelledUploadIds.remove(id)
        }
        val toRemove = _ui.value.vaultUploads.filter { it.id in removeIds }
        toRemove.forEach { t ->
            if (t.localPath.isNotBlank()) {
                runCatching { File(t.localPath).delete() }
            }
        }
        _ui.update { s -> s.copy(vaultUploads = s.vaultUploads.filterNot { it.id in removeIds }) }
    }

    fun dismissUploadTask(taskId: String) {
        uploadAutoDismissJobs.remove(taskId)?.cancel()
        pausedUploadIds.remove(taskId)
        cancelledUploadIds.remove(taskId)
        val target = _ui.value.vaultUploads.firstOrNull { it.id == taskId }
        if (target != null && target.localPath.isNotBlank()) {
            runCatching { File(target.localPath).delete() }
        }
        _ui.update { s -> s.copy(vaultUploads = s.vaultUploads.filterNot { it.id == taskId }) }
        refreshUploadPausedAllFlag()
    }

    fun retryVaultUpload(taskId: String) {
        val task = _ui.value.vaultUploads.firstOrNull { it.id == taskId } ?: return
        val file = File(task.localPath)
        if (task.localPath.isBlank() || !file.isFile) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Berkas sementara tidak ditemukan. Silakan pilih ulang berkas."
                    } else {
                        "Temporary file not found. Please select the file again."
                    },
                )
            }
            return
        }
        uploadAutoDismissJobs.remove(taskId)?.cancel()
        pausedUploadIds.remove(taskId)
        cancelledUploadIds.remove(taskId)
        val realSize = file.length()
        val savedResume = resumeSessions[taskId]
        val callIntentGen = bumpUploadIntent(taskId)
        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads.map {
                    if (it.id == taskId) {
                        it.copy(
                            stage = UploadStage.UPLOADING,
                            uploadedBytes = savedResume?.second ?: 0L,
                            totalBytes = realSize,
                            bytesPerSec = 0L,
                            errorMessage = null,
                        )
                    } else it
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val res = bridge.uploadVaultFileResumableTo(
                taskId,
                file.absolutePath,
                task.filename,
                savedResume?.first.orEmpty(),
                savedResume?.second ?: 0L,
                task.storageId,
            )
            lastUploadSample = null
            res.onSuccess { out ->
                if (out.status == "paused") {
                    if (taskId in cancelledUploadIds) {
                        cancelledUploadIds.remove(taskId)
                        pausedUploadIds.remove(taskId)
                        resumeSessions.remove(taskId)
                        if (out.uploadId.isNotBlank()) {
                            runCatching { bridge.cancelUploadSession(taskId, out.uploadId) }
                        }
                        runCatching { file.delete() }
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map {
                                    if (it.id == taskId) {
                                        it.copy(
                                            stage = UploadStage.CANCELLED,
                                            bytesPerSec = 0L,
                                            errorMessage = null,
                                            localPath = "",
                                        )
                                    } else it
                                },
                            )
                        }
                    } else {
                        if (out.uploadId.isNotBlank()) {
                            resumeSessions[taskId] = out.uploadId to out.offset
                        } else {
                            resumeSessions.remove(taskId)
                        }
                        val keepPaused = (uploadIntentGen[taskId] ?: 0L) == callIntentGen || taskId in pausedUploadIds || uploadsPausedAll
                        if (keepPaused) {
                            pausedUploadIds.add(taskId)
                        }
                        _ui.update { s ->
                            s.copy(
                                vaultUploads = s.vaultUploads.map {
                                    if (it.id == taskId) {
                                        it.copy(
                                            stage = if (keepPaused) UploadStage.PAUSED else UploadStage.QUEUED,
                                            uploadedBytes = out.offset,
                                            totalBytes = if (out.totalSize > 0L) out.totalSize else realSize,
                                            bytesPerSec = 0L,
                                            localPath = file.absolutePath,
                                        )
                                    } else it
                                },
                            )
                        }
                    }
                } else {
                    resumeSessions.remove(taskId)
                    pausedUploadIds.remove(taskId)
                    cancelledUploadIds.remove(taskId)
                    runCatching { file.delete() }
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.DONE,
                                        uploadedBytes = realSize,
                                        totalBytes = realSize,
                                        bytesPerSec = 0L,
                                        localPath = "",
                                    )
                                } else it
                            },
                            statusMessage = if (uiStrings().isIndonesian) {
                                "\"${task.filename}\" berhasil diunggah ke Vault Pribadi."
                            } else {
                                "\"${task.filename}\" uploaded to Personal Vault."
                            },
                        )
                    }
                    scheduleUploadAutoDismiss(taskId)
                    loadVaultQuota()
                    loadServerLibrary()
                    refreshProfileData()
                }
            }.onFailure { err ->
                resumeSessions.remove(taskId)
                val isCancelled = err.message == "CANCELLED" || taskId in cancelledUploadIds
                pausedUploadIds.remove(taskId)
                if (isCancelled) {
                    cancelledUploadIds.remove(taskId)
                    runCatching { file.delete() }
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.CANCELLED,
                                        bytesPerSec = 0L,
                                        errorMessage = null,
                                        localPath = "",
                                    )
                                } else it
                            },
                        )
                    }
                } else {
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.FAILED,
                                        bytesPerSec = 0L,
                                        errorMessage = err.message ?: if (uiStrings().isIndonesian) {
                                            "Gagal mengunggah ulang."
                                        } else {
                                            "Retry upload failed."
                                        },
                                    )
                                } else it
                            },
                        )
                    }
                }
            }
            refreshUploadPausedAllFlag()
        }
    }

    fun setVaultUploadTarget(storageId: String) {
        _ui.update { it.copy(vaultUploadTargetId = storageId.trim(), vaultUploadTargetTouched = true) }
    }

    private fun reconcileVaultQuotaState(s: MainUiState, nextQuota: VaultQuota): MainUiState {
        val isOwner = s.profileUser?.role.equals("owner", ignoreCase = true)
        var nextTarget = s.vaultUploadTargetId
        var nextTouched = s.vaultUploadTargetTouched
        if (!nextQuota.byoActive || (nextTarget.isNotEmpty() && nextQuota.byoStorages.none { it.id == nextTarget })) {
            if (nextTarget.isNotEmpty()) {
                nextTouched = true
            }
            nextTarget = ""
        }
        if (!nextTouched && nextTarget.isEmpty() && nextQuota.byoActive && !isOwner && !nextQuota.quotaUnlimited && nextQuota.quotaBytes <= 0L) {
            nextTarget = nextQuota.byoStorages.firstOrNull { it.status == "verified" }?.id.orEmpty()
        }
        return s.copy(
            vaultQuota = nextQuota,
            vaultQuotaLoaded = true,
            vaultUploadTargetId = nextTarget,
            vaultUploadTargetTouched = nextTouched,
        )
    }

    private fun uploadTargetLabelFor(storageId: String, state: MainUiState, isEn: Boolean): String {
        val sid = storageId.trim()
        if (sid.isEmpty()) return if (isEn) "Server Vault" else "Vault Server"
        val found = state.vaultQuota.byoStorages.firstOrNull { it.id == sid }
        return if (found != null) {
            val name = found.label.ifBlank { found.bucket }
            "BYO R2 · $name"
        } else {
            "BYO R2"
        }
    }

    fun uploadVaultUris(uris: List<Uri>, explicitStorageId: String? = null) {
        if (uris.isEmpty()) return
        val cur = _ui.value
        val isEn = !uiStrings().isIndonesian
        val targetStorageId = (explicitStorageId ?: cur.vaultUploadTargetId).trim()
        val isOwner = cur.profileUser?.role.equals("owner", ignoreCase = true)
        if (targetStorageId.isEmpty() && cur.vaultQuotaLoaded && !isOwner && !cur.vaultQuota.quotaUnlimited && cur.vaultQuota.quotaBytes <= 0L) {
            _ui.update {
                it.copy(
                    statusMessage = if (isEn) {
                        "Server Vault quota is 0 B. Select a BYO R2 bucket or upgrade your plan."
                    } else {
                        "Kuota Vault server 0 B. Pilih bucket BYO R2 atau upgrade paket."
                    },
                    statusIsError = true,
                )
            }
            return
        }
        if (targetStorageId.isNotEmpty() && cur.vaultQuotaLoaded && !cur.vaultQuota.byoActive) {
            _ui.update {
                it.copy(
                    statusMessage = if (isEn) {
                        "BYO R2 is not enabled on this account."
                    } else {
                        "Fitur BYO R2 belum aktif pada akun ini."
                    },
                    statusIsError = true,
                )
            }
            return
        }
        val targetLabel = uploadTargetLabelFor(targetStorageId, cur, isEn)
        val app = getApplication<Application>()
        val resolver = app.contentResolver

        val tasks = uris.map { uri ->
            val displayName = resolveDisplayName(resolver, uri) ?: "track_${System.currentTimeMillis()}.flac"
            val size = resolveFileSize(resolver, uri)
            val id = UUID.randomUUID().toString()
            Triple(
                id,
                uri,
                VaultUploadTask(
                    id = id,
                    filename = displayName,
                    stage = UploadStage.QUEUED,
                    totalBytes = size,
                    storageId = targetStorageId,
                    targetLabel = targetLabel,
                ),
            )
        }

        _ui.update { s ->
            s.copy(
                vaultUploads = s.vaultUploads + tasks.map { it.third },
                statusMessage = if (isEn) {
                    "${tasks.size} file(s) queued for $targetLabel."
                } else {
                    "${tasks.size} berkas siap diunggah ke $targetLabel."
                },
            )
        }

        val startGen = accountGen.get()
        viewModelScope.launch(Dispatchers.IO) {
            val tmpDir = File(app.cacheDir, "vault_upload_tmp").apply { mkdirs() }
            var successCount = 0
            var slotWarned = false
            val workQueue = ArrayDeque(tasks)
            while (workQueue.isNotEmpty()) {
                val entry = workQueue.removeFirst()
                val (taskId, uri, initialTask) = entry
                if (accountGen.get() != startGen) break
                if (taskId in cancelledUploadIds) {
                    cancelledUploadIds.remove(taskId)
                    pausedUploadIds.remove(taskId)
                    continue
                }
                val isPausedNow = uploadsPausedAll || taskId in pausedUploadIds
                if (isPausedNow) {
                    val hasRunnableAhead = !uploadsPausedAll && workQueue.any { (id, _, _) ->
                        id !in pausedUploadIds && id !in cancelledUploadIds
                    }
                    if (hasRunnableAhead) {
                        workQueue.addLast(entry)
                        continue
                    }
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId && it.stage != UploadStage.PAUSED) {
                                    it.copy(stage = UploadStage.PAUSED, bytesPerSec = 0L)
                                } else it
                            },
                        )
                    }
                    workQueue.addLast(entry)
                    delay(120L)
                    continue
                }
                if (accountGen.get() != startGen) break
                if (taskId in cancelledUploadIds) {
                    cancelledUploadIds.remove(taskId)
                    pausedUploadIds.remove(taskId)
                    continue
                }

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

                val safeName = initialTask.filename.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                val tmpFile = File(tmpDir, "${taskId}_$safeName")
                val copiedOk = if (tmpFile.isFile && tmpFile.length() > 0L) {
                    true
                } else {
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) it.copy(stage = UploadStage.PREPARING) else it
                            },
                        )
                    }
                    try {
                        resolver.openInputStream(uri)?.use { inp ->
                            tmpFile.outputStream().use { out -> inp.copyTo(out) }
                        } != null && tmpFile.isFile && tmpFile.length() > 0L
                    } catch (_: Throwable) {
                        false
                    }
                }

                if (taskId in cancelledUploadIds) {
                    resumeSessions.remove(taskId)?.first?.takeIf { it.isNotBlank() }?.let { uid ->
                        runCatching { bridge.cancelUploadSession(taskId, uid) }
                    }
                    tmpFile.delete()
                    cancelledUploadIds.remove(taskId)
                    pausedUploadIds.remove(taskId)
                    continue
                }

                if (!copiedOk) {
                    tmpFile.delete()
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.FAILED,
                                        errorMessage = if (uiStrings().isIndonesian) {
                                            "Gagal membaca berkas dari perangkat."
                                        } else {
                                            "Failed to read file from device."
                                        },
                                    )
                                } else it
                            },
                        )
                    }
                    continue
                }

                if (accountGen.get() != startGen) {
                    tmpFile.delete()
                    break
                }

                if (uploadsPausedAll || taskId in pausedUploadIds) {
                    val savedNow = resumeSessions[taskId]
                    val hasRunnableAhead = !uploadsPausedAll && workQueue.any { (id, _, _) ->
                        id !in pausedUploadIds && id !in cancelledUploadIds
                    }
                    _ui.update { s ->
                        s.copy(
                            vaultUploads = s.vaultUploads.map {
                                if (it.id == taskId) {
                                    it.copy(
                                        stage = UploadStage.PAUSED,
                                        uploadedBytes = savedNow?.second ?: it.uploadedBytes,
                                        bytesPerSec = 0L,
                                        localPath = tmpFile.absolutePath,
                                    )
                                } else it
                            },
                        )
                    }
                    workQueue.addLast(entry)
                    if (!hasRunnableAhead) delay(120L)
                    continue
                }

                val realSize = tmpFile.length()
                val savedResume = resumeSessions[taskId]
                // Server caps active upload sessions per user at 4.
                if (savedResume == null && resumeSessions.size >= 4) {
                    if (!slotWarned) {
                        slotWarned = true
                        _ui.update {
                            it.copy(
                                statusMessage = if (uiStrings().isIndonesian) {
                                    "Maksimal 4 unggahan dijeda tercapai — lanjutkan atau batalkan salah satunya."
                                } else {
                                    "Max 4 paused uploads reached — resume or cancel one to continue."
                                },
                            )
                        }
                    }
                    workQueue.addLast(entry)
                    delay(200L)
                    continue
                }
                slotWarned = false
                val callIntentGen = uploadIntentGen[taskId] ?: 0L
                _ui.update { s ->
                    s.copy(
                        vaultUploads = s.vaultUploads.map {
                            if (it.id == taskId) {
                                it.copy(
                                    stage = UploadStage.UPLOADING,
                                    uploadedBytes = savedResume?.second ?: it.uploadedBytes,
                                    totalBytes = realSize,
                                    localPath = tmpFile.absolutePath,
                                )
                            } else it
                        },
                    )
                }

                val uploadRes = bridge.uploadVaultFileResumableTo(
                    taskId,
                    tmpFile.absolutePath,
                    initialTask.filename,
                    savedResume?.first.orEmpty(),
                    savedResume?.second ?: 0L,
                    initialTask.storageId,
                )
                lastUploadSample = null

                if (accountGen.get() != startGen) {
                    tmpFile.delete()
                    break
                }

                uploadRes
                    .onSuccess { out ->
                        if (out.status == "paused") {
                            if (taskId in cancelledUploadIds) {
                                cancelledUploadIds.remove(taskId)
                                pausedUploadIds.remove(taskId)
                                resumeSessions.remove(taskId)
                                if (out.uploadId.isNotBlank()) {
                                    runCatching { bridge.cancelUploadSession(taskId, out.uploadId) }
                                }
                                tmpFile.delete()
                                _ui.update { s ->
                                    s.copy(
                                        vaultUploads = s.vaultUploads.map {
                                            if (it.id == taskId) {
                                                it.copy(
                                                    stage = UploadStage.CANCELLED,
                                                    bytesPerSec = 0L,
                                                    errorMessage = null,
                                                    localPath = "",
                                                )
                                            } else it
                                        },
                                    )
                                }
                            } else {
                                if (out.uploadId.isNotBlank()) {
                                    resumeSessions[taskId] = out.uploadId to out.offset
                                } else {
                                    resumeSessions.remove(taskId)
                                }
                                val latestGen = uploadIntentGen[taskId] ?: 0L
                                val keepPaused = latestGen == callIntentGen || taskId in pausedUploadIds || uploadsPausedAll
                                if (keepPaused) {
                                    pausedUploadIds.add(taskId)
                                }
                                _ui.update { s ->
                                    s.copy(
                                        vaultUploads = s.vaultUploads.map {
                                            if (it.id == taskId) {
                                                it.copy(
                                                    stage = if (keepPaused) UploadStage.PAUSED else UploadStage.QUEUED,
                                                    uploadedBytes = out.offset,
                                                    totalBytes = if (out.totalSize > 0L) out.totalSize else realSize,
                                                    bytesPerSec = 0L,
                                                    localPath = tmpFile.absolutePath,
                                                )
                                            } else it
                                        },
                                    )
                                }
                                refreshUploadPausedAllFlag()
                                workQueue.addLast(entry)
                            }
                        } else {
                            resumeSessions.remove(taskId)
                            pausedUploadIds.remove(taskId)
                            cancelledUploadIds.remove(taskId)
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
                                                bytesPerSec = 0L,
                                                localPath = "",
                                            )
                                        } else it
                                    },
                                )
                            }
                            scheduleUploadAutoDismiss(taskId)
                            val nextEntry = if (!uploadsPausedAll) {
                                workQueue.firstOrNull { (id, _, _) ->
                                    id !in pausedUploadIds && id !in cancelledUploadIds
                                }
                            } else null
                            if (nextEntry != null) {
                                val nextId = nextEntry.first
                                val nextTask = nextEntry.third
                                val nextSavedOffset = resumeSessions[nextId]?.second ?: 0L
                                val safeNextName = nextTask.filename.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                                val stagedNextFile = File(tmpDir, "${nextId}_$safeNextName")
                                val measuredNextSize = if (stagedNextFile.isFile && stagedNextFile.length() > 0L) {
                                    stagedNextFile.length()
                                } else {
                                    nextTask.totalBytes
                                }
                                val nextRemainingBytes = (measuredNextSize - nextSavedOffset).coerceAtLeast(0L)
                                val cooldownMs = out.adaptiveCooldownMs(nextRemainingBytes)
                                if (cooldownMs > 0L) {
                                    _ui.update { s ->
                                        s.copy(
                                            vaultUploads = s.vaultUploads.map {
                                                if (it.id == nextId && it.stage == UploadStage.QUEUED) {
                                                    it.copy(stage = UploadStage.PREPARING)
                                                } else it
                                            },
                                        )
                                    }
                                    var waitedMs = 0L
                                    while (waitedMs < cooldownMs) {
                                        if (accountGen.get() != startGen ||
                                            uploadsPausedAll ||
                                            nextId in pausedUploadIds ||
                                            nextId in cancelledUploadIds
                                        ) break
                                        val stepMs = (cooldownMs - waitedMs).coerceAtMost(200L)
                                        delay(stepMs)
                                        waitedMs += stepMs
                                    }
                                }
                            }
                        }
                    }
                    .onFailure { err ->
                        resumeSessions.remove(taskId)
                        val isCancelled = err.message == "CANCELLED" || taskId in cancelledUploadIds
                        pausedUploadIds.remove(taskId)
                        if (isCancelled) {
                            cancelledUploadIds.remove(taskId)
                            tmpFile.delete()
                            _ui.update { s ->
                                s.copy(
                                    vaultUploads = s.vaultUploads.map {
                                        if (it.id == taskId) {
                                            it.copy(
                                                stage = UploadStage.CANCELLED,
                                                bytesPerSec = 0L,
                                                errorMessage = null,
                                                localPath = "",
                                            )
                                        } else it
                                    },
                                )
                            }
                        } else {
                            _ui.update { s ->
                                s.copy(
                                    vaultUploads = s.vaultUploads.map {
                                        if (it.id == taskId) {
                                            it.copy(
                                                stage = UploadStage.FAILED,
                                                bytesPerSec = 0L,
                                                errorMessage = err.message ?: if (uiStrings().isIndonesian) {
                                                    "Gagal mengunggah."
                                                } else {
                                                    "Upload failed."
                                                },
                                                localPath = tmpFile.absolutePath,
                                            )
                                        } else it
                                    },
                                )
                            }
                        }
                    }
            }

            if (accountGen.get() != startGen) return@launch
            refreshUploadPausedAllFlag()
            if (successCount > 0) {
                loadVaultQuota()
                loadServerLibrary()
                _ui.update {
                    it.copy(
                        statusMessage = if (uiStrings().isIndonesian) {
                            "$successCount berkas berhasil diunggah ke Vault Pribadi."
                        } else {
                            "$successCount file(s) uploaded to Personal Vault."
                        },
                    )
                }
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
        val gen = accountGen.get()
        viewModelScope.launch(Dispatchers.IO) {
            val q = bridge.vaultQuota().getOrNull() ?: return@launch
            if (accountGen.get() != gen) return@launch
            _ui.update { s -> reconcileVaultQuotaState(s, q) }
        }
    }

    private fun loadServerLibrary() {
        val sc = _ui.value.scope
        if (sc == "local") return
        val effectiveScope = if (sc == "collections") "all" else sc
        val q = if (sc == "collections") "" else _ui.value.searchQuery
        _ui.update { it.copy(libraryLoading = true) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.loadLibrary(effectiveScope, q)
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
        val strings = resolveBanksalStrings(s.language)
        if (!s.localMusicEnabled) {
            _ui.update { it.copy(localTracks = emptyList(), localScanStatus = strings.localMusicDisabledStatus) }
            rebuildVisibleLibrary()
            return
        }
        if (!hasAudioStoragePermission()) {
            _ui.update {
                it.copy(localScanStatus = strings.localScanPermissionStatus)
            }
            return
        }
        val minSecs = if (s.localSkipShortEnabled) s.localMinDurationSecs else 0
        _ui.update { it.copy(localScanStatus = strings.localScanScanningStatus) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.scanLocalMusic(s.localMusicMode, s.localMusicFolder, minSecs)
                .onSuccess { tracks ->
                    val msg = when {
                        tracks.isEmpty() && minSecs > 0 ->
                            strings.localScanEmptyMinStatus(minSecs)
                        tracks.isEmpty() ->
                            strings.localScanEmptyStatus
                        minSecs > 0 ->
                            strings.localScanFoundMinStatus(tracks.size, minSecs)
                        else ->
                            strings.localScanFoundAllStatus(tracks.size)
                    }
                    _ui.update { it.copy(localTracks = tracks, localScanStatus = msg) }
                    rebuildVisibleLibrary()
                    val hashes = tracks.map { it.coverHash }.filter { it.isNotEmpty() }.distinct().take(80)
                    prefetchCovers(hashes)
                }
                .onFailure { err ->
                    _ui.update { it.copy(localScanStatus = strings.localScanFailedStatus(err.message.orEmpty())) }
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
            _ui.update {
                it.copy(statusMessage = resolveBanksalStrings(it.settings.language).folderUnmappableStatus)
            }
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

        if (scope == "collections") {
            val filteredFavs = st.favoriteTracks.filter { match(it.title, it.artist, it.album) }
            val tracks = filterAndSortTracks(filteredFavs, st.sortMode, st.hiResOnly, st.losslessOnly)
            _ui.update { it.copy(visibleTracks = tracks) }
            return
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
        val tracks = filterAndSortTracks(rawTracks, st.sortMode, st.hiResOnly, st.losslessOnly)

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
        val albums = filterAndSortAlbums(rawAlbums, rawTracks, st.sortMode, st.hiResOnly, st.losslessOnly)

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
                val p = bridge.fetchCoverPath(h)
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
            bridge.loadAlbumDetail(album.artist, album.album, sc)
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
            val server = bridge.loadArtistTracks(artist.artist, sc).getOrDefault(emptyList())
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
            bridge.playQueue(tracks, index)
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
            bridge.playQueueIndex(index).onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun removeQueueIndex(index: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.removeQueueIndex(index).onSuccess { st ->
                _ui.update { it.copy(player = st) }
            }
        }
    }

    fun moveQueueItem(from: Int, to: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.moveQueueItem(from, to).onSuccess { st ->
                _ui.update { it.copy(player = st) }
            }
        }
    }

    fun clearUpcomingQueue() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.clearUpcomingQueue().onSuccess { st ->
                _ui.update {
                    it.copy(
                        player = st,
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Antrean berikutnya dikosongkan."
                        } else {
                            "Upcoming queue cleared."
                        },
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
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Tidak ada lagu server di antrean untuk disimpan ke playlist."
                    } else {
                        "No server tracks in the queue to save as a playlist."
                    },
                )
            }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            val desc = if (uiStrings().isIndonesian) "Disimpan dari antrean pemutaran" else "Saved from playback queue"
            bridge.createPlaylist(cleanName, desc)
                .onSuccess { pl ->
                    var added = 0
                    for (t in serverTracks) {
                        if (bridge.addTrackToPlaylist(pl.id, t.id).isSuccess) {
                            added++
                        }
                    }
                    refreshCollections()
                    _ui.update {
                        it.copy(
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Playlist \"$cleanName\" dibuat ($added lagu)."
                            } else {
                                "Playlist \"$cleanName\" created ($added track(s))."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                                "Gagal menyimpan antrean ke playlist."
                            } else {
                                "Failed to save queue as playlist."
                            },
                        )
                    }
                }
        }
    }

    fun togglePlay() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.togglePlay().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = st.snapshot.isPlaying)
            }
        }
    }

    fun nextTrack() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.next().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun prevTrack() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.prev().onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication(), forceStart = true)
            }
        }
    }

    fun seekMs(ms: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.seekMs(ms.coerceAtLeast(0L)).onSuccess { st ->
                _ui.update { it.copy(player = st) }
                BanksalPlaybackService.sync(getApplication())
            }
        }
    }

    fun stopPlayback() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.stopAndRelease().onSuccess { st ->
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
            bridge.setVolume(clamped)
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
                statusMessage = if (uiStrings().isIndonesian) {
                    "Kontrol volume aplikasi & tombol fisik HP diaktifkan (${(safeVol * 100).toInt()}%)."
                } else {
                    "App & hardware volume control enabled (${(safeVol * 100).toInt()}%)."
                },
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
            bridge.setMuted(next)
        }
    }

    fun toggleShuffle() {
        val next = !_ui.value.player.shuffleOn
        _ui.update { it.copy(player = it.player.copy(shuffleOn = next)) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setShuffle(next)
        }
    }

    fun toggleRepeat() {
        val cur = _ui.value.player.repeatMode.ifBlank {
            if (_ui.value.player.repeatOn) "all" else "off"
        }
        val nextMode = when (cur) {
            "off" -> "all"
            "all" -> "one"
            else -> "off"
        }
        _ui.update {
            it.copy(
                player = it.player.copy(
                    repeatOn = nextMode != "off",
                    repeatMode = nextMode,
                ),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setRepeatMode(nextMode)
        }
    }

    fun toggleFavorite(track: PlayerTrack) {
        if (track.id.startsWith("local::")) return
        val nextFav = !track.favorite
        viewModelScope.launch(Dispatchers.IO) {
            bridge.toggleFavorite(track.id, nextFav).onSuccess {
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
                        visibleTracks = if (s.scope == "collections") {
                            filterAndSortTracks(
                                nextFavList.filter { t ->
                                    val q = s.searchQuery.trim().lowercase()
                                    q.isEmpty() ||
                                        t.title.lowercase().contains(q) ||
                                        t.artist.lowercase().contains(q) ||
                                        t.album.lowercase().contains(q)
                                },
                                s.sortMode,
                                s.hiResOnly,
                                s.losslessOnly,
                            )
                        } else {
                            upd(s.visibleTracks)
                        },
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
            bridge.setLyricOffset(tid, next)
        }
    }

    fun resetLyricsOffset() {
        val tid = _ui.value.player.currentTrack?.id ?: return
        _ui.update { it.copy(lyricsOffsetMs = 0L) }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.setLyricOffset(tid, 0L)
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
            val savedOffset = bridge.getLyricOffset(trackId).getOrDefault(0L)
            val res = if (provider == "auto") {
                bridge.fetchLyrics(trackId).getOrNull()
            } else {
                bridge.fetchLyricsFromSource(trackId, provider).getOrNull()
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
        val acctGen = accountGen.get()
        viewModelScope.launch(Dispatchers.IO) {
            bridge.listOffline().onSuccess { off ->
                if (accountGen.get() != acctGen) return@onSuccess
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
                val p = bridge.getCachedTrackPath(track.id)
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
            bridge.enqueueNext(track).onSuccess { st ->
                BanksalPlaybackService.sync(getApplication(), forceStart = st.currentTrack != null)
                _ui.update {
                    it.copy(
                        player = st,
                        statusMessage = if (uiStrings().isIndonesian) {
                            "\"${track.title}\" ditambahkan ke urutan berikutnya."
                        } else {
                            "\"${track.title}\" will play next."
                        },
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

    private fun canDownloadTrack(track: PlayerTrack): Boolean =
        track.isDownloadPermitted(_ui.value.userCanDownload, _ui.value.isOwnVaultTrack(track))

    private fun downloadBlockedMessage(track: PlayerTrack): String {
        val str = uiStrings()
        return when (track.downloadDenial(_ui.value.userCanDownload, _ui.value.isOwnVaultTrack(track))) {
            DownloadDenial.OWNER_STREAM_ONLY -> str.downloadStreamOnlyMsg
            else -> str.downloadNotAllowedMsg
        }
    }

    fun downloadTracksOfflineBatch(tracks: List<PlayerTrack>) {
        val str = uiStrings()
        val cachedIds = _ui.value.cachedTrackIds
        val existingIds = _ui.value.offlineDownloads
            .filter { it.stage != DownloadStage.FAILED }
            .mapTo(HashSet()) { it.track.id }
        val candidates = tracks.filter { t ->
            !t.id.startsWith("local::") && !cachedIds.contains(t.id) && !existingIds.contains(t.id)
        }
        val (blocked, toQueue) = candidates.partition { !canDownloadTrack(it) }
        if (toQueue.isEmpty()) {
            val msg = when {
                blocked.isEmpty() -> if (str.isIndonesian) "Semua lagu sudah diunduh offline." else "All tracks are already downloaded offline."
                blocked.size == 1 -> if (!_ui.value.userCanDownload) str.downloadNotAllowedMsg else downloadBlockedMessage(blocked[0])
                !_ui.value.userCanDownload -> str.downloadNotAllowedMsg
                else -> str.downloadSkippedBatchMsg(blocked.size)
            }
            _ui.update { it.copy(statusMessage = msg) }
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
            val queuedMsg = if (str.isIndonesian) {
                "${toQueue.size} lagu dimasukkan ke antrean offline."
            } else {
                "${toQueue.size} tracks added to the offline queue."
            }
            val skippedMsg = if (blocked.isNotEmpty()) " ${str.downloadSkippedBatchMsg(blocked.size)}" else ""
            s.copy(
                offlineDownloads = cleaned + added,
                statusMessage = queuedMsg + skippedMsg,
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
                if (!canDownloadTrack(track)) {
                    val blockedMsg = downloadBlockedMessage(track)
                    _ui.update { s ->
                        s.copy(
                            offlineDownloads = s.offlineDownloads.map {
                                if (it.track.id == track.id) {
                                    it.copy(stage = DownloadStage.FAILED, errorMessage = blockedMsg)
                                } else it
                            },
                            statusMessage = blockedMsg,
                        )
                    }
                    continue
                }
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
        if (!canDownloadTrack(track)) {
            val blockedMsg = downloadBlockedMessage(track)
            _ui.update { s ->
                s.copy(
                    offlineDownloads = s.offlineDownloads.map {
                        if (it.track.id == track.id) {
                            it.copy(stage = DownloadStage.FAILED, errorMessage = blockedMsg)
                        } else it
                    },
                    statusMessage = blockedMsg,
                )
            }
            lastProgressSample.remove(track.id)
            return
        }
        val acctGen = accountGen.get()
        val originAcctId = _ui.value.account?.id?.ifBlank { "local" } ?: "local"
        bridge.toggleCache(track)
            .onSuccess { cached ->
                val sameAccount = accountGen.get() == acctGen
                if (cached) {
                    if (sameAccount) {
                        _ui.update { s ->
                            s.copy(
                                offlineDownloads = s.offlineDownloads.map {
                                    if (it.track.id == track.id) it.copy(stage = DownloadStage.EXPORTING) else it
                                },
                            )
                        }
                    }
                    val savedPath = bridge.getCachedTrackPathFor(originAcctId, track.id)
                    if (!savedPath.isNullOrBlank()) {
                        val exported = OfflineMusicStorage.exportToPublicMusicBanksal(
                            getApplication(),
                            savedPath,
                            track,
                        )
                        if (!exported.isNullOrBlank() && exported != savedPath) {
                            bridge.updateCachedTrackPathFor(originAcctId, track.id, exported)
                        }
                    }
                }
                lastProgressSample.remove(track.id)
                if (accountGen.get() != acctGen) return@onSuccess
                refreshOffline()
                _ui.update { s ->
                    s.copy(
                        offlineDownloads = s.offlineDownloads.filterNot { it.track.id == track.id },
                        statusMessage = if (uiStrings().isIndonesian) {
                            if (cached) "${track.title} tersimpan di Music/banksal/." else "${track.title} dihapus dari offline."
                        } else {
                            if (cached) "${track.title} saved to Music/banksal/." else "${track.title} removed from offline storage."
                        },
                    )
                }
            }
            .onFailure { err ->
                lastProgressSample.remove(track.id)
                if (accountGen.get() != acctGen) return@onFailure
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
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Gagal menyimpan offline: ${err.message}"
                        } else {
                            "Failed to save offline: ${err.message}"
                        },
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
            if (!canDownloadTrack(track)) {
                val blockedMsg = downloadBlockedMessage(track)
                _ui.update { it.copy(statusMessage = blockedMsg) }
                return
            }
            val str = uiStrings()
            _ui.update { s ->
                val cleaned = s.offlineDownloads.filterNot { it.track.id == track.id }
                s.copy(
                    offlineDownloads = cleaned + OfflineDownloadTask(
                        track = track,
                        stage = DownloadStage.QUEUED,
                        totalBytes = track.sizeBytes.coerceAtLeast(0L),
                    ),
                    statusMessage = if (str.isIndonesian) {
                        "Mengunduh ${track.title} untuk offline..."
                    } else {
                        "Downloading ${track.title} for offline..."
                    },
                )
            }
            ensureDownloadWorkerRunning()
            return
        }

        _ui.update {
            it.copy(
                statusMessage = if (uiStrings().isIndonesian) {
                    "Menghapus ${track.title} dari offline..."
                } else {
                    "Removing ${track.title} from offline storage..."
                },
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            bridge.toggleCache(track)
                .onSuccess {
                    if (!existingPath.isNullOrBlank()) {
                        OfflineMusicStorage.deletePublicMusicEntry(getApplication(), existingPath)
                    }
                    refreshOffline()
                    _ui.update {
                        it.copy(
                            statusMessage = if (uiStrings().isIndonesian) {
                                "${track.title} dihapus dari penyimpanan offline."
                            } else {
                                "${track.title} removed from offline storage."
                            },
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update {
                        it.copy(
                            statusMessage = if (uiStrings().isIndonesian) {
                                "Gagal menghapus offline: ${err.message}"
                            } else {
                                "Failed to remove offline copy: ${err.message}"
                            },
                        )
                    }
                }
        }
    }

    fun removeOffline(trackId: String) {
        val existingPath = _ui.value.offlineEntries.firstOrNull { it.track.id == trackId }?.localPath
        viewModelScope.launch(Dispatchers.IO) {
            if (!existingPath.isNullOrBlank()) {
                OfflineMusicStorage.deletePublicMusicEntry(getApplication(), existingPath)
            }
            bridge.removeOffline(trackId).onSuccess { off ->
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
            bridge.clearCache().onSuccess { off ->
                val str = uiStrings()
                _ui.update {
                    it.copy(
                        offlineEntries = off.entries,
                        offlineTotalBytes = off.totalBytes,
                        cacheDir = off.cacheDir,
                        statusMessage = if (str.isIndonesian) {
                            "Seluruh unduhan offline telah dihapus."
                        } else {
                            "All offline downloads have been deleted."
                        },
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
            bridge.setResolvedLocale(!resolveBanksalStrings(next.language).isIndonesian)
            bridge.saveSettings(next)
                .onSuccess { saved ->
                    val st = bridge.getPlayerState().getOrNull()
                    _ui.update { s ->
                        s.copy(
                            settings = saved,
                            player = st ?: s.player,
                        )
                    }
                    refreshStreamCacheStats()
                }
                .onFailure { err ->
                    _ui.update { it.copy(statusMessage = err.message) }
                }
        }
    }

    fun refreshStreamCacheStats() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.streamCacheStats().onSuccess { stats ->
                _ui.update { it.copy(streamCacheStats = stats) }
            }
        }
    }

    fun clearStreamCache() {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.clearStreamCache()
                .onSuccess { stats ->
                    _ui.update { s ->
                        s.copy(
                            streamCacheStats = stats,
                            statusMessage = resolveBanksalStrings(s.settings.language).streamCacheClearedMsg,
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
            bridge.listDacDevices().onSuccess { list ->
                _ui.update { it.copy(dacDevices = list) }
            }
        }
    }

    fun selectDacDevice(hwId: String) {
        updateSettings { it.copy(directDacDevice = hwId) }
        val dev = _ui.value.dacDevices.firstOrNull { it.hwId == hwId }
        if (hwId.startsWith("usb_direct:")) {
            viewModelScope.launch(Dispatchers.IO) {
                bridge.requestUsbPermission(hwId)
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
            bridge.listOutputProfiles().onSuccess { list ->
                _ui.update { it.copy(outputProfiles = list) }
            }
        }
    }

    fun saveOutputProfile(profile: OutputDeviceProfile) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.saveOutputProfile(profile).onSuccess { saved ->
                val list = bridge.listOutputProfiles().getOrDefault(emptyList())
                val st = bridge.getPlayerState().getOrNull()
                val cfg = bridge.getSettings().getOrNull()
                _ui.update { s ->
                    s.copy(
                        outputProfiles = list,
                        settings = cfg ?: s.settings,
                        player = st ?: s.player,
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Profil \"${saved.displayName}\" diperbarui."
                        } else {
                            "Profile \"${saved.displayName}\" updated."
                        },
                    )
                }
            }.onFailure { err ->
                _ui.update {
                    it.copy(
                        statusMessage = err.message ?: if (uiStrings().isIndonesian) {
                            "Gagal menyimpan profil output."
                        } else {
                            "Failed to save output profile."
                        },
                    )
                }
            }
        }
    }

    fun ejectUsbDac() {
        suppressAutoRouteUntilMs = System.currentTimeMillis() + 6000L
        viewModelScope.launch(Dispatchers.IO) {
            val st = bridge.ejectUsbDac().getOrNull()
            // Pastikan opsi Bit-Perfect juga dimatikan saat Eject Manual agar tidak langsung
            // mengambil alih USB DAC lagi saat Play atau ketika AudioDeviceCallback terpicu.
            val curSettings = _ui.value.settings
            val nextSettings = if (curSettings.exclusiveBitPerfect) {
                val updated = curSettings.copy(exclusiveBitPerfect = false)
                bridge.saveSettings(updated).getOrDefault(updated)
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
                    statusMessage = if (uiStrings().isIndonesian) {
                        "USB DAC dilepas ke mode Shared Android (Bit-Perfect dinonaktifkan)."
                    } else {
                        "USB DAC released to Shared Android mode (Bit-Perfect disabled)."
                    },
                )
            }
        }
    }

    fun deleteOutputProfile(profileKey: String) {
        viewModelScope.launch(Dispatchers.IO) {
            bridge.deleteOutputProfile(profileKey).onSuccess { list ->
                val cfg = bridge.getSettings().getOrNull()
                _ui.update { s ->
                    s.copy(
                        outputProfiles = list,
                        settings = cfg ?: s.settings,
                        statusMessage = if (uiStrings().isIndonesian) {
                            "Profil output dihapus."
                        } else {
                            "Output profile deleted."
                        },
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
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "${route.displayName} terdeteksi."
                    } else {
                        "${route.displayName} detected."
                    },
                )
            }
            return
        }
        if (route.hasUsbPermission) {
            viewModelScope.launch(Dispatchers.IO) {
                activateOutputRoute(route, showToast = true)
            }
        } else {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Izinkan akses USB untuk ${route.displayName}..."
                    } else {
                        "Allow USB access for ${route.displayName}..."
                    },
                )
            }
            UsbDacHotplugManager.requestUsbPermission(getApplication(), device)
        }
    }

    fun onUsbPermissionResult(device: UsbDevice, granted: Boolean) {
        val usbMgr = getApplication<Application>().getSystemService(android.content.Context.USB_SERVICE) as? UsbManager ?: return
        val route = UsbDacHotplugManager.inspectUsbDevice(usbMgr, device) ?: return
        refreshDacDevices()
        if (!granted) {
            _ui.update {
                it.copy(
                    statusMessage = if (uiStrings().isIndonesian) {
                        "Izin USB DAC ditolak untuk ${route.displayName}."
                    } else {
                        "USB DAC permission denied for ${route.displayName}."
                    },
                )
            }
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
            val st = bridge.usbDacDetached().getOrNull()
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
        bridge.activateOutputProfile(
            profileKey = route.profileKey,
            displayName = route.displayName,
            outputKind = route.outputKind,
            directHwId = route.directHwId,
        ).onSuccess { res ->
            val profiles = bridge.listOutputProfiles().getOrDefault(_ui.value.outputProfiles)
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
