package id.banksal.player.ui

import android.app.Application
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.AppSettings
import id.banksal.player.core.ArtistSummary
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.OfflineMusicStorage
import id.banksal.player.core.CachedTrackEntry
import id.banksal.player.core.DacDeviceInfo
import id.banksal.player.core.LyricLine
import id.banksal.player.core.PlayerStatePayload
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.SavedAccount
import id.banksal.player.core.VaultQuota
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

enum class DockTab { BROWSE, OFFLINE, SETTINGS }
enum class BrowseTab { TRACKS, ARTISTS, ALBUMS }
enum class SettingsSubpage { ROOT, AUDIO, PIPELINE, LOCAL, APPEARANCE, PLAYBACK, ABOUT }
enum class DownloadStage { DOWNLOADING, EXPORTING, FAILED }

data class OfflineDownloadTask(
    val track: PlayerTrack,
    val stage: DownloadStage,
    val errorMessage: String? = null,
)

data class DetailSheetState(
    val title: String,
    val subtitle: String,
    val tracks: List<PlayerTrack> = emptyList(),
    val loading: Boolean = false,
)

data class MainUiState(
    val appVersion: String = "0.2.1",
    val initialized: Boolean = false,
    val busy: Boolean = false,
    val account: SavedAccount? = null,
    val vaultQuota: VaultQuota = VaultQuota(),
    val settings: AppSettings = AppSettings(),
    val statusMessage: String? = null,

    // Navigasi
    val dockTab: DockTab = DockTab.BROWSE,
    val browseTab: BrowseTab = BrowseTab.TRACKS,
    val settingsSubpage: SettingsSubpage = SettingsSubpage.ROOT,
    val nowPlayingOpen: Boolean = false,
    val detailSheet: DetailSheetState? = null,

    // Pustaka
    val scope: String = "all",
    val searchQuery: String = "",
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

    // Offline & DAC
    val offlineEntries: List<CachedTrackEntry> = emptyList(),
    val offlineDownloads: List<OfflineDownloadTask> = emptyList(),
    val offlineTotalBytes: Long = 0L,
    val cacheDir: String = "",
    val dacDevices: List<DacDeviceInfo> = emptyList(),

    // Pemutar & Lirik
    val player: PlayerStatePayload = PlayerStatePayload(),
    val lyrics: List<LyricLine> = emptyList(),
    val plainLyrics: String = "",
    val lyricsSource: String = "",
    val lyricsLoading: Boolean = false,
    val lyricsTrackId: String = "",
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

    init {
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
                if (payload.account != null) {
                    loadServerLibrary()
                    loadVaultQuota()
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
                        lastLoadedLyricsTrackId = curTrack.id
                        fetchLyricsForTrack(curTrack.id)
                        if (curTrack.coverHash.isNotEmpty() && !newCoverMap.containsKey(curTrack.coverHash)) {
                            prefetchCovers(listOf(curTrack.coverHash))
                        }
                    }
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
    }

    fun setBrowseTab(tab: BrowseTab) {
        _ui.update { it.copy(browseTab = tab, detailSheet = null) }
    }

    fun setSettingsSubpage(sub: SettingsSubpage) {
        _ui.update { it.copy(settingsSubpage = sub) }
        if (sub == SettingsSubpage.AUDIO) refreshDacDevices()
    }

    fun setNowPlayingOpen(open: Boolean) {
        _ui.update { it.copy(nowPlayingOpen = open) }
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
                    _ui.update { it.copy(busy = false, account = acct, statusMessage = null) }
                    loadServerLibrary()
                    loadVaultQuota()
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
                    _ui.update { it.copy(busy = false, account = acct, statusMessage = null) }
                    loadServerLibrary()
                    loadVaultQuota()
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

    fun refreshLibrary() {
        val st = _ui.value
        if (st.scope == "local" || (st.scope == "all" && st.settings.localMusicEnabled && hasAudioStoragePermission())) {
            scanLocalMusic()
        }
        if (st.scope != "local") {
            loadServerLibrary()
            loadVaultQuota()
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

        val tracks = buildList {
            if (scope != "local") {
                addAll(st.serverTracks.filter { match(it.title, it.artist, it.album) })
            }
            if (scope == "local" || scope == "all") {
                addAll(filteredLocal)
            }
        }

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

        val albums = buildList {
            if (scope != "local") {
                addAll(st.serverAlbums.filter { match("", it.artist, it.album) })
            }
            if (scope == "local" || scope == "all") {
                addAll(localAlbumMap.values.sortedBy { it.album.lowercase() })
            }
        }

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
                    s.copy(
                        serverTracks = upd(s.serverTracks),
                        visibleTracks = upd(s.visibleTracks),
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
                    offlineDownloads = cleaned + OfflineDownloadTask(track, DownloadStage.DOWNLOADING),
                    statusMessage = "Mengunduh ${track.title} untuk offline...",
                )
            }
        } else {
            _ui.update { it.copy(statusMessage = "Menghapus ${track.title} dari offline...") }
        }

        viewModelScope.launch(Dispatchers.IO) {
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
                    } else if (!existingPath.isNullOrBlank()) {
                        OfflineMusicStorage.deletePublicMusicEntry(getApplication(), existingPath)
                    }
                    refreshOffline()
                    _ui.update { s ->
                        s.copy(
                            offlineDownloads = s.offlineDownloads.filterNot { it.track.id == track.id },
                            statusMessage = if (cached) "${track.title} tersimpan di Music/banksal/." else "${track.title} dihapus dari penyimpanan offline.",
                        )
                    }
                }
                .onFailure { err ->
                    _ui.update { s ->
                        val nextTasks = if (willDownload) {
                            val exists = s.offlineDownloads.any { it.track.id == track.id }
                            if (exists) {
                                s.offlineDownloads.map {
                                    if (it.track.id == track.id) {
                                        it.copy(stage = DownloadStage.FAILED, errorMessage = err.message)
                                    } else it
                                }
                            } else {
                                s.offlineDownloads + OfflineDownloadTask(track, DownloadStage.FAILED, err.message)
                            }
                        } else {
                            s.offlineDownloads.filterNot { it.track.id == track.id }
                        }
                        s.copy(
                            offlineDownloads = nextTasks,
                            statusMessage = "Gagal menyimpan offline: ${err.message}",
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
        viewModelScope.launch(Dispatchers.IO) {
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
            BanksalNativeBridge.saveSettings(next).onFailure { err ->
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
        if (hwId.startsWith("usb_direct:")) {
            viewModelScope.launch(Dispatchers.IO) {
                BanksalNativeBridge.requestUsbPermission(hwId)
                    .onSuccess { refreshDacDevices() }
                    .onFailure { err ->
                        _ui.update { it.copy(statusMessage = err.message) }
                    }
            }
        }
    }
}
