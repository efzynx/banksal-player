package id.banksal.player.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Sort
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.FilterList
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.ArtistSummary
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.PlaylistSummary
import id.banksal.player.core.formatMs
import id.banksal.player.ui.BrowseSortMode
import id.banksal.player.ui.BrowseTab
import id.banksal.player.ui.CollectionsSubtab
import id.banksal.player.ui.DetailSheetState
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.AnimatedEqualizerBars
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.CollectionsTabContent
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.components.SwipeableTrackContainer
import id.banksal.player.ui.theme.BanksalTheme
import java.io.File

@Composable
fun BrowseScreen(
    state: MainUiState,
    bottomPadding: Dp,
    onSearchChanged: (String) -> Unit,
    onScopeChanged: (String) -> Unit,
    onBrowseTabChanged: (BrowseTab) -> Unit,
    onPlayTrack: (List<PlayerTrack>, Int) -> Unit,
    onOpenAlbum: (AlbumSummary) -> Unit,
    onOpenArtist: (ArtistSummary) -> Unit,
    onCloseDetail: () -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onToggleCache: (PlayerTrack) -> Unit,
    onPlayAll: () -> Unit = {},
    onInspectTrack: (PlayerTrack) -> Unit = {},
    onEnqueueNext: (PlayerTrack) -> Unit = {},
    onBatchDownloadOffline: (List<PlayerTrack>) -> Unit = {},
    onShuffleTracks: (List<PlayerTrack>) -> Unit = {},
    onSelectCollectionsSubtab: (CollectionsSubtab) -> Unit = {},
    onOpenPlaylist: (PlaylistSummary) -> Unit = {},
    onCreatePlaylist: (String, String) -> Unit = { _, _ -> },
    onDeletePlaylist: (String) -> Unit = {},
    onRemoveFromPlaylist: (String, Int) -> Unit = { _, _ -> },
    onAddToPlaylist: (PlayerTrack) -> Unit = {},
    onSortModeChanged: (BrowseSortMode) -> Unit = {},
    onToggleHiResOnly: () -> Unit = {},
    onCommitSearchHistory: (String) -> Unit = {},
    onRemoveSearchHistory: (String) -> Unit = {},
    onClearSearchHistory: () -> Unit = {},
    onToggleAutoSyncFavorites: () -> Unit = {},
    onToggleAutoSyncPlaylist: (String) -> Unit = {},
    onSetAutoSyncWifiOnly: (Boolean) -> Unit = {},
    onSetAutoSyncCleanupRemoved: (Boolean) -> Unit = {},
    onRunAutoSyncNow: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val focusManager = LocalFocusManager.current
    val curTrack = state.player.currentTrack
    val isActivelyPlaying = state.player.snapshot.isPlaying && !state.settings.reduceMotion
    var scopeMenuExpanded by remember { mutableStateOf(false) }
    var sortMenuExpanded by remember { mutableStateOf(false) }
    var searchFocused by remember { mutableStateOf(false) }

    val scopeLabel = when (state.scope) {
        "local" -> str.scopeLocalShort
        "global" -> str.scopeGlobalShort
        "personal" -> str.scopeVaultShort
        else -> str.scopeAllShort
    }
    val scopeFiltered = state.scope != "all"
    val scopeAccent = if (state.scope == "local" || state.scope == "personal") c.vault else c.accent

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        // Bar Pencarian
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(40.dp)
                .clip(RoundedCornerShape(13.dp))
                .background(c.lowest)
                .border(1.dp, c.borderSolid, RoundedCornerShape(13.dp))
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = c.placeholder, modifier = Modifier.size(18.dp))
            Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (state.searchQuery.isEmpty()) {
                    Text(str.searchPlaceholder, color = c.placeholder, fontSize = 13.sp)
                }
                BasicTextField(
                    value = state.searchQuery,
                    onValueChange = onSearchChanged,
                    singleLine = true,
                    textStyle = TextStyle(color = c.ink, fontSize = 13.sp),
                    cursorBrush = SolidColor(c.accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(
                        onSearch = {
                            onCommitSearchHistory(state.searchQuery)
                            focusManager.clearFocus()
                        },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .onFocusChanged { searchFocused = it.isFocused },
                )
            }
            if (state.searchQuery.isNotEmpty()) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Bersihkan pencarian",
                    tint = c.soft,
                    modifier = Modifier
                        .size(18.dp)
                        .clickable { onSearchChanged("") },
                )
            }
        }

        // Riwayat Pencarian (muncul saat kolom pencarian fokus & riwayat tersedia)
        AnimatedVisibility(
            visible = searchFocused && state.searchHistory.isNotEmpty() && state.detailSheet == null,
            enter = fadeIn() + expandVertically(),
            exit = fadeOut() + shrinkVertically(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = str.searchHistoryTitle,
                    color = c.placeholder,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                state.searchHistory.forEach { entry ->
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(10.dp))
                            .background(c.surface)
                            .border(1.dp, c.border, RoundedCornerShape(10.dp))
                            .clickable {
                                onSearchChanged(entry)
                                onCommitSearchHistory(entry)
                                focusManager.clearFocus()
                            }
                            .padding(start = 8.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.History,
                            contentDescription = null,
                            tint = c.soft,
                            modifier = Modifier.size(13.dp),
                        )
                        Text(
                            text = entry,
                            color = c.ink,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                        )
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Hapus riwayat $entry",
                            tint = c.placeholder,
                            modifier = Modifier
                                .size(13.dp)
                                .clickable { onRemoveSearchHistory(entry) },
                        )
                    }
                }
                if (state.searchHistory.size > 1) {
                    Text(
                        text = str.clearSearchHistoryLabel,
                        color = c.accent,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable(onClick = onClearSearchHistory)
                            .padding(horizontal = 6.dp, vertical = 4.dp),
                    )
                }
            }
        }

        val detail = state.detailSheet
        if (detail != null) {
            DetailTrackListCard(
                detail = detail,
                curTrackId = curTrack?.id,
                isActivelyPlaying = isActivelyPlaying,
                cachedIds = state.cachedTrackIds,
                bottomPadding = bottomPadding,
                onBack = onCloseDetail,
                onPlay = { idx -> onPlayTrack(detail.tracks, idx) },
                onBatchDownloadOffline = { onBatchDownloadOffline(detail.tracks) },
                onToggleFavorite = onToggleFavorite,
                onToggleCache = onToggleCache,
                onInspectTrack = onInspectTrack,
                onEnqueueNext = onEnqueueNext,
                onAddToPlaylist = onAddToPlaylist,
                onRemoveFromPlaylist = { pos ->
                    detail.playlistId?.let { pid -> onRemoveFromPlaylist(pid, pos) }
                },
            )
            return@Column
        }

        // Baris Kontrol Ringkas: Segmented [Lagu · Artis · Album · Koleksi] + Dropdown Filter Cakupan
        val isEn = str.cancelBtn == "Cancel"
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            // Segmented Tab Switcher
            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(36.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(c.lowest)
                    .border(1.dp, c.border, RoundedCornerShape(12.dp))
                    .padding(3.dp),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                listOf(
                    BrowseTab.TRACKS to str.tabTracks,
                    BrowseTab.ARTISTS to str.tabArtists,
                    BrowseTab.ALBUMS to str.tabAlbums,
                    BrowseTab.COLLECTIONS to (if (isEn) "Library" else "Koleksi"),
                ).forEach { (tab, label) ->
                    val selected = state.browseTab == tab
                    Surface(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxSize()
                            .clip(RoundedCornerShape(9.dp))
                            .clickable { onBrowseTabChanged(tab) },
                        shape = RoundedCornerShape(9.dp),
                        color = if (selected) c.surface else Color.Transparent,
                        shadowElevation = if (selected) 1.dp else 0.dp,
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .then(
                                    if (selected) {
                                        Modifier.border(1.dp, c.accentBorder, RoundedCornerShape(9.dp))
                                    } else {
                                        Modifier
                                    }
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = label,
                                color = if (selected) c.accent else c.soft,
                                fontSize = 11.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }

            if (state.browseTab != BrowseTab.COLLECTIONS) {
                // Compact Interactive Scope Filter Dropdown
                Box {
                Row(
                    modifier = Modifier
                        .height(36.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(if (scopeFiltered) scopeAccent.copy(alpha = 0.14f) else c.lowest)
                        .border(
                            width = 1.dp,
                            color = if (scopeFiltered) scopeAccent.copy(alpha = 0.65f) else c.borderSolid,
                            shape = RoundedCornerShape(12.dp),
                        )
                        .clickable { scopeMenuExpanded = true }
                        .padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.FilterList,
                        contentDescription = "Filter sumber",
                        tint = if (scopeFiltered) scopeAccent else c.soft,
                        modifier = Modifier.size(15.dp),
                    )
                    Text(
                        text = scopeLabel,
                        color = if (scopeFiltered) scopeAccent else c.ink,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
                    Icon(
                        imageVector = Icons.Rounded.KeyboardArrowDown,
                        contentDescription = null,
                        tint = if (scopeFiltered) scopeAccent else c.placeholder,
                        modifier = Modifier.size(16.dp),
                    )
                }

                DropdownMenu(
                    expanded = scopeMenuExpanded,
                    onDismissRequest = { scopeMenuExpanded = false },
                    containerColor = c.surface,
                ) {
                    listOf(
                        "all" to str.scopeAllFull,
                        "local" to str.scopeLocalFull,
                        "global" to str.scopeGlobalFull,
                        "personal" to str.scopeVaultFull,
                    ).forEach { (key, title) ->
                        val active = state.scope == key
                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = title,
                                    color = if (active) c.accent else c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                )
                            },
                            trailingIcon = if (active) {
                                {
                                    Icon(
                                        imageVector = Icons.Rounded.Check,
                                        contentDescription = null,
                                        tint = c.accent,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            } else null,
                            onClick = {
                                scopeMenuExpanded = false
                                onScopeChanged(key)
                            },
                        )
                    }
                }
            }
            }

            if (state.browseTab != BrowseTab.COLLECTIONS && state.visibleTracks.isNotEmpty()) {
                RoundIconButton(
                    icon = Icons.Rounded.PlayArrow,
                    contentDescription = str.playAllDesc,
                    onClick = onPlayAll,
                    size = 36.dp,
                    primary = true,
                )
            }
        }

        // Baris Sorting & Filter Kualitas Hi-Res untuk Tracks / Albums
        if (state.browseTab == BrowseTab.TRACKS || state.browseTab == BrowseTab.ALBUMS) {
            val sortLabel = when (state.sortMode) {
                BrowseSortMode.DEFAULT -> str.sortDefaultLabel
                BrowseSortMode.TITLE_ASC -> str.sortTitleAzLabel
                BrowseSortMode.ARTIST_ASC -> str.sortArtistAzLabel
                BrowseSortMode.YEAR_DESC -> str.sortYearDescLabel
                BrowseSortMode.QUALITY_DESC -> str.sortQualityDescLabel
            }
            val sortActive = state.sortMode != BrowseSortMode.DEFAULT
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box {
                    Row(
                        modifier = Modifier
                            .height(30.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(if (sortActive) c.accentSoft else c.lowest)
                            .border(
                                width = 1.dp,
                                color = if (sortActive) c.accentBorder else c.border,
                                shape = RoundedCornerShape(10.dp),
                            )
                            .clickable { sortMenuExpanded = true }
                            .padding(horizontal = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.Sort,
                            contentDescription = "Urutkan",
                            tint = if (sortActive) c.accent else c.soft,
                            modifier = Modifier.size(14.dp),
                        )
                        Text(
                            text = sortLabel,
                            color = if (sortActive) c.accent else c.ink,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                        )
                        Icon(
                            imageVector = Icons.Rounded.KeyboardArrowDown,
                            contentDescription = null,
                            tint = if (sortActive) c.accent else c.placeholder,
                            modifier = Modifier.size(14.dp),
                        )
                    }

                    DropdownMenu(
                        expanded = sortMenuExpanded,
                        onDismissRequest = { sortMenuExpanded = false },
                        containerColor = c.surface,
                    ) {
                        listOf(
                            BrowseSortMode.DEFAULT to str.sortDefaultLabel,
                            BrowseSortMode.TITLE_ASC to str.sortTitleAzLabel,
                            BrowseSortMode.ARTIST_ASC to str.sortArtistAzLabel,
                            BrowseSortMode.YEAR_DESC to str.sortYearDescLabel,
                            BrowseSortMode.QUALITY_DESC to str.sortQualityDescLabel,
                        ).forEach { (mode, title) ->
                            val selected = state.sortMode == mode
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = title,
                                        color = if (selected) c.accent else c.ink,
                                        fontSize = 13.sp,
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    )
                                },
                                trailingIcon = if (selected) {
                                    {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(16.dp),
                                        )
                                    }
                                } else null,
                                onClick = {
                                    sortMenuExpanded = false
                                    onSortModeChanged(mode)
                                },
                            )
                        }
                    }
                }

                // Filter Cepat Hi-Res 24-bit
                Row(
                    modifier = Modifier
                        .height(30.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (state.hiResOnly) c.vaultSoft else c.lowest)
                        .border(
                            width = 1.dp,
                            color = if (state.hiResOnly) c.vaultBorder else c.border,
                            shape = RoundedCornerShape(10.dp),
                        )
                        .clickable { onToggleHiResOnly() }
                        .padding(horizontal = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.HighQuality,
                        contentDescription = null,
                        tint = if (state.hiResOnly) c.vault else c.soft,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = str.hiResFilterLabel,
                        color = if (state.hiResOnly) c.vault else c.soft,
                        fontSize = 11.sp,
                        fontWeight = if (state.hiResOnly) FontWeight.ExtraBold else FontWeight.SemiBold,
                        maxLines = 1,
                    )
                }

                Spacer(Modifier.weight(1f))

                val countLabel = if (state.browseTab == BrowseTab.TRACKS) {
                    str.songsCount(state.visibleTracks.size)
                } else {
                    str.albumsCount(state.visibleAlbums.size)
                }
                Text(
                    text = countLabel,
                    color = c.placeholder,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                )
            }
        }

        if (state.libraryLoading && state.visibleTracks.isEmpty() && state.visibleAlbums.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
            }
            return@Column
        }

        when (state.browseTab) {
            BrowseTab.TRACKS -> {
                if (state.visibleTracks.isEmpty()) {
                    EmptyBrowseMessage(
                        if (state.scope == "local") str.emptyLocalBrowse else str.emptyTracksBrowse
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        itemsIndexed(state.visibleTracks, key = { idx, t -> "${t.id}_$idx" }) { idx, track ->
                            val isActive = curTrack?.id == track.id
                            val isLocal = track.scope == "local" || track.id.startsWith("local::")
                            val isCached = state.cachedTrackIds.contains(track.id)
                            SwipeableTrackContainer(
                                isLocal = isLocal,
                                isFavorite = track.favorite,
                                isCached = isCached,
                                onInspect = { onInspectTrack(track) },
                                onEnqueueNext = { onEnqueueNext(track) },
                                onToggleFavorite = { onToggleFavorite(track) },
                                onToggleOffline = { onToggleCache(track) },
                                onAddToPlaylist = { onAddToPlaylist(track) },
                                trackTitle = track.title,
                                trackArtist = track.artist,
                            ) {
                                TrackRowItem(
                                    track = track,
                                    coverPath = state.coverPaths[track.coverHash],
                                    isActive = isActive,
                                    isAnimating = isActive && isActivelyPlaying,
                                    onClick = {
                                        if (state.searchQuery.isNotBlank()) {
                                            onCommitSearchHistory(state.searchQuery)
                                        }
                                        onPlayTrack(state.visibleTracks, idx)
                                    },
                                )
                            }
                        }
                    }
                }
            }

            BrowseTab.ARTISTS -> {
                if (state.visibleArtists.isEmpty()) {
                    EmptyBrowseMessage(str.emptyArtistsBrowse)
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(7.dp),
                    ) {
                        items(state.visibleArtists, key = { it.artist }) { artist ->
                            val isActive = curTrack?.artist?.equals(artist.artist, ignoreCase = true) == true
                            ArtistRowItem(
                                artist = artist,
                                coverPath = state.coverPaths[artist.coverHash],
                                isActive = isActive,
                                isAnimating = isActive && isActivelyPlaying,
                                onClick = {
                                    if (state.searchQuery.isNotBlank()) {
                                        onCommitSearchHistory(state.searchQuery)
                                    }
                                    onOpenArtist(artist)
                                },
                            )
                        }
                    }
                }
            }

            BrowseTab.ALBUMS -> {
                if (state.visibleAlbums.isEmpty()) {
                    EmptyBrowseMessage(str.emptyAlbumsBrowse)
                } else {
                    LazyVerticalGrid(
                        columns = GridCells.Fixed(2),
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(bottom = bottomPadding),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(state.visibleAlbums, key = { "${it.artist}|${it.album}|${it.scope}" }) { album ->
                            val isActive = curTrack != null &&
                                curTrack.album.equals(album.album, ignoreCase = true) &&
                                curTrack.artist.equals(album.artist, ignoreCase = true)
                            AlbumGridCard(
                                album = album,
                                coverPath = state.coverPaths[album.coverHash],
                                isActive = isActive,
                                isAnimating = isActive && isActivelyPlaying,
                                onClick = {
                                    if (state.searchQuery.isNotBlank()) {
                                        onCommitSearchHistory(state.searchQuery)
                                    }
                                    onOpenAlbum(album)
                                },
                            )
                        }
                    }
                }
            }
            BrowseTab.COLLECTIONS -> {
                CollectionsTabContent(
                    state = state,
                    bottomPadding = bottomPadding,
                    onSelectSubtab = onSelectCollectionsSubtab,
                    onPlayTracks = onPlayTrack,
                    onShuffleTracks = onShuffleTracks,
                    onBatchDownloadOffline = onBatchDownloadOffline,
                    onToggleFavorite = onToggleFavorite,
                    onToggleCache = onToggleCache,
                    onInspectTrack = onInspectTrack,
                    onEnqueueNext = onEnqueueNext,
                    onAddToPlaylist = onAddToPlaylist,
                    onOpenPlaylist = onOpenPlaylist,
                    onCreatePlaylist = onCreatePlaylist,
                    onDeletePlaylist = onDeletePlaylist,
                    onToggleAutoSyncFavorites = onToggleAutoSyncFavorites,
                    onToggleAutoSyncPlaylist = onToggleAutoSyncPlaylist,
                    onSetAutoSyncWifiOnly = onSetAutoSyncWifiOnly,
                    onSetAutoSyncCleanupRemoved = onSetAutoSyncCleanupRemoved,
                    onRunAutoSyncNow = onRunAutoSyncNow,
                )
            }
        }
    }
}

@Composable
private fun EmptyBrowseMessage(text: String) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 40.dp, start = 16.dp, end = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = BanksalTheme.colors.placeholder,
            fontSize = 13.sp,
            lineHeight = 18.sp,
        )
    }
}

@Composable
private fun TrackRowItem(
    track: PlayerTrack,
    coverPath: String?,
    isActive: Boolean,
    isAnimating: Boolean,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        radius = 14.dp,
        backgroundColor = c.surface,
        borderColor = if (isActive) c.accent else c.border,
        borderWidth = if (isActive) 1.6.dp else 1.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            CoverThumb(
                coverPath = coverPath,
                size = 44.dp,
                cornerRadius = 10.dp,
                isPlayingOverlay = isActive,
                isAnimating = isAnimating,
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = track.title,
                    color = if (isActive) c.accent else c.ink,
                    fontSize = 13.5.sp,
                    fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = buildString {
                        append(track.artist)
                        if (track.album.isNotBlank()) {
                            append(" · ")
                            append(track.album)
                        }
                    },
                    color = c.soft,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (isActive) {
                AnimatedEqualizerBars(
                    isPlaying = isAnimating,
                    color = c.accent,
                    barWidth = 2.6.dp,
                    maxHeight = 14.dp,
                )
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = formatMs(track.durationMs),
                    color = if (isActive) c.accent else c.placeholder,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = if (track.scope == "local") "Lokal · ${track.shortSpec}" else track.shortSpec,
                    color = if (track.scope == "local") c.vault else c.placeholder,
                    fontSize = 9.5.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}

@Composable
private fun ArtistRowItem(
    artist: ArtistSummary,
    coverPath: String?,
    isActive: Boolean,
    isAnimating: Boolean,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        radius = 14.dp,
        backgroundColor = c.surface,
        borderColor = if (isActive) c.accent else c.border,
        borderWidth = if (isActive) 1.6.dp else 1.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(if (isActive) c.accent else c.base),
                contentAlignment = Alignment.Center,
            ) {
                if (!coverPath.isNullOrBlank()) {
                    AsyncImage(
                        model = File(coverPath),
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Icon(
                        imageVector = Icons.Rounded.Person,
                        contentDescription = null,
                        tint = if (isActive) c.onPrimary else c.soft,
                        modifier = Modifier.size(20.dp),
                    )
                }
                if (isActive) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(Color.Black.copy(alpha = 0.45f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        AnimatedEqualizerBars(
                            isPlaying = isAnimating,
                            color = Color.White,
                            barWidth = 2.6.dp,
                            maxHeight = 14.dp,
                        )
                    }
                }
            }

            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = artist.artist,
                    color = if (isActive) c.accent else c.ink,
                    fontSize = 13.5.sp,
                    fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val str = BanksalTheme.strings
                Text(
                    text = "${str.albumsCount(artist.albumCount.coerceAtLeast(1).toInt())} · ${str.songsCount(artist.trackCount.toInt())}",
                    color = c.soft,
                    fontSize = 11.sp,
                )
            }

            if (isActive) {
                AnimatedEqualizerBars(
                    isPlaying = isAnimating,
                    color = c.accent,
                    barWidth = 2.6.dp,
                    maxHeight = 14.dp,
                )
            }

            Icon(
                imageVector = Icons.Rounded.ChevronRight,
                contentDescription = null,
                tint = if (isActive) c.accent else c.placeholder,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
private fun AlbumGridCard(
    album: AlbumSummary,
    coverPath: String?,
    isActive: Boolean,
    isAnimating: Boolean,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        radius = 16.dp,
        backgroundColor = c.surface,
        borderColor = if (isActive) c.accent else c.border,
        borderWidth = if (isActive) 1.6.dp else 1.dp,
    ) {
        Column(modifier = Modifier.padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .clip(RoundedCornerShape(11.dp))
                    .background(c.base),
                contentAlignment = Alignment.Center,
            ) {
                if (!coverPath.isNullOrBlank()) {
                    AsyncImage(
                        model = File(coverPath),
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Icon(
                        imageVector = Icons.Rounded.Album,
                        contentDescription = null,
                        tint = if (isActive) c.accent else c.soft,
                        modifier = Modifier.size(34.dp),
                    )
                }

                if (isActive) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopStart)
                            .padding(6.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color.Black.copy(alpha = 0.62f))
                            .padding(horizontal = 7.dp, vertical = 5.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        AnimatedEqualizerBars(
                            isPlaying = isAnimating,
                            color = Color.White,
                            barWidth = 2.6.dp,
                            maxHeight = 13.dp,
                        )
                    }
                }

                val str = BanksalTheme.strings
                val badge = when (album.scope) {
                    "personal" -> str.scopeVaultShort
                    "local" -> str.scopeLocalShort
                    else -> str.songsCount(album.trackCount.toInt())
                }
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(6.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (album.scope == "personal" || album.scope == "local") c.vault else c.accent)
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                ) {
                    Text(badge, color = c.onPrimary, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                }
            }

            Text(
                text = album.album,
                color = if (isActive) c.accent else c.ink,
                fontSize = 12.5.sp,
                fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = album.artist,
                color = c.soft,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun DetailTrackListCard(
    detail: DetailSheetState,
    curTrackId: String?,
    isActivelyPlaying: Boolean,
    cachedIds: Set<String>,
    bottomPadding: Dp,
    onBack: () -> Unit,
    onPlay: (Int) -> Unit,
    onBatchDownloadOffline: () -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onToggleCache: (PlayerTrack) -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
    onEnqueueNext: (PlayerTrack) -> Unit,
    onAddToPlaylist: (PlayerTrack) -> Unit,
    onRemoveFromPlaylist: (Int) -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = Modifier
            .fillMaxSize()
            .padding(bottom = 8.dp),
        radius = 20.dp,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                RoundIconButton(
                    icon = Icons.Rounded.ChevronLeft,
                    contentDescription = "Kembali",
                    onClick = onBack,
                    size = 34.dp,
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = detail.title,
                        color = c.ink,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val str = BanksalTheme.strings
                    Text(
                        text = "${detail.subtitle} · ${str.songsCount(detail.tracks.size)}",
                        color = c.soft,
                        fontSize = 11.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                val hasDownloadable = detail.tracks.any { !it.id.startsWith("local::") && !cachedIds.contains(it.id) }
                if (hasDownloadable) {
                    RoundIconButton(
                        icon = Icons.Rounded.Download,
                        contentDescription = "Simpan semua offline",
                        onClick = onBatchDownloadOffline,
                        size = 34.dp,
                    )
                }
                if (detail.tracks.isNotEmpty()) {
                    RoundIconButton(
                        icon = Icons.Rounded.PlayArrow,
                        contentDescription = "Putar semua",
                        onClick = { onPlay(0) },
                        size = 36.dp,
                        primary = true,
                    )
                }
            }

            if (detail.loading) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
                }
            } else {
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    contentPadding = PaddingValues(bottom = bottomPadding),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    itemsIndexed(detail.tracks, key = { i, t -> "${t.id}_$i" }) { idx, track ->
                        val isActive = curTrackId == track.id
                        val isLocal = track.scope == "local" || track.id.startsWith("local::")
                        val isCached = cachedIds.contains(track.id)
                        SwipeableTrackContainer(
                            isLocal = isLocal,
                            isFavorite = track.favorite,
                            isCached = isCached,
                            onInspect = { onInspectTrack(track) },
                            onEnqueueNext = { onEnqueueNext(track) },
                            onToggleFavorite = { onToggleFavorite(track) },
                            onToggleOffline = { onToggleCache(track) },
                            onAddToPlaylist = { onAddToPlaylist(track) },
                            trackTitle = track.title,
                            trackArtist = track.artist,
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(c.surface)
                                    .border(
                                        width = if (isActive) 1.5.dp else 0.dp,
                                        color = if (isActive) c.accent else Color.Transparent,
                                        shape = RoundedCornerShape(12.dp),
                                    )
                                    .clickable { onPlay(idx) }
                                    .padding(horizontal = 8.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                if (isActive) {
                                    Box(
                                        modifier = Modifier
                                            .size(30.dp)
                                            .clip(CircleShape)
                                            .background(c.primary),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        AnimatedEqualizerBars(
                                            isPlaying = isActivelyPlaying,
                                            color = c.onPrimary,
                                            barWidth = 2.4.dp,
                                            maxHeight = 12.dp,
                                        )
                                    }
                                } else {
                                    RoundIconButton(
                                        icon = Icons.Rounded.PlayArrow,
                                        contentDescription = "Putar",
                                        onClick = { onPlay(idx) },
                                        size = 30.dp,
                                    )
                                }
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = track.title,
                                        color = if (isActive) c.accent else c.ink,
                                        fontSize = 13.sp,
                                        fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${formatMs(track.durationMs)} · ${track.shortSpec}${if (isLocal) " · Lokal" else ""}",
                                        color = c.soft,
                                        fontSize = 10.5.sp,
                                    )
                                }
                                if (!isLocal) {
                                    RoundIconButton(
                                        icon = if (track.favorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                        contentDescription = "Favorit",
                                        onClick = { onToggleFavorite(track) },
                                        size = 30.dp,
                                        active = track.favorite,
                                    )
                                    RoundIconButton(
                                        icon = if (isCached) Icons.Rounded.CheckCircle else Icons.Rounded.Download,
                                        contentDescription = "Simpan offline",
                                        onClick = { onToggleCache(track) },
                                        size = 30.dp,
                                        active = isCached,
                                    )
                                }
                                if (detail.playlistId != null) {
                                    RoundIconButton(
                                        icon = Icons.Rounded.DeleteOutline,
                                        contentDescription = "Hapus dari playlist",
                                        onClick = { onRemoveFromPlaylist(idx) },
                                        size = 30.dp,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
