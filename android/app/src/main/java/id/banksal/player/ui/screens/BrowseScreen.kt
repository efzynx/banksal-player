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
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.automirrored.rounded.Sort
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.FilterList
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shuffle
import android.content.Intent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.foundation.BorderStroke
import coil.compose.AsyncImage
import id.banksal.player.ui.components.EditPlaylistDialog
import id.banksal.player.ui.components.QuickActionMenuRow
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
import id.banksal.player.ui.components.BanksalTrackCard
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.HiResEmblemBadge
import id.banksal.player.ui.theme.neuPrimary
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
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
    onOpenCollectionsManager: () -> Unit = {},
    onOpenPlaylist: (PlaylistSummary) -> Unit = {},
    onCreatePlaylist: (String, String) -> Unit = { _, _ -> },
    onUpdatePlaylist: (String, String, String) -> Unit = { _, _, _ -> },
    onDeletePlaylist: (String) -> Unit = {},
    onRemoveFromPlaylist: (String, Int) -> Unit = { _, _ -> },
    onAddToPlaylist: (PlayerTrack) -> Unit = {},
    onSortModeChanged: (BrowseSortMode) -> Unit = {},
    onToggleLosslessOnly: () -> Unit = {},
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
    var showFilterSheet by remember { mutableStateOf(false) }
    var searchFocused by remember { mutableStateOf(false) }

    val hasActiveFilter = state.scope != "all" ||
        state.sortMode != BrowseSortMode.DEFAULT ||
        state.losslessOnly ||
        state.hiResOnly
    val scopeAccent = if (state.scope == "local" || state.scope == "personal") c.vault else c.accent
    val neu = BanksalTheme.isNeumorphism

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(top = 6.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // Baris 1 Ringkas: Pencarian + 1 Tombol Popup Filter/Sort/Hi-Res
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val searchBoxMod = if (neu) {
                Modifier
                    .weight(1f)
                    .height(42.dp)
                    .neuRecessed(
                        cornerRadius = 14.dp,
                        depth = 3.8.dp,
                        backgroundColor = if (c.isDark) c.low else c.lowest,
                        shadowColor = c.neuRecessShadow,
                        highlightColor = c.neuRecessHighlight,
                        borderColor = if (searchFocused) c.accentBorder else c.border,
                    )
                    .clip(RoundedCornerShape(14.dp))
                    .padding(horizontal = 12.dp)
            } else {
                Modifier
                    .weight(1f)
                    .height(40.dp)
                    .clip(RoundedCornerShape(13.dp))
                    .background(c.lowest)
                    .border(1.dp, c.borderSolid, RoundedCornerShape(13.dp))
                    .padding(horizontal = 12.dp)
            }
            Row(
                modifier = searchBoxMod,
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(Icons.Rounded.Search, contentDescription = null, tint = c.placeholder, modifier = Modifier.size(18.dp))
                Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (state.searchQuery.isEmpty()) {
                        Text(str.searchPlaceholder, color = c.placeholder, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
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

            if (state.detailSheet == null) {
                val filterBtnMod = if (neu) {
                    val surf = if (hasActiveFilter) {
                        Modifier.neuRecessed(
                            cornerRadius = 13.dp,
                            depth = 3.8.dp,
                            backgroundColor = if (c.isDark) c.low else c.lowest,
                            tintOverlay = scopeAccent.copy(alpha = 0.08f),
                            shadowColor = c.neuRecessShadow,
                            highlightColor = c.neuRecessHighlight,
                            borderColor = scopeAccent.copy(alpha = 0.6f),
                            borderWidth = 1.2.dp,
                        )
                    } else {
                        Modifier.neuRaised(
                            cornerRadius = 13.dp,
                            elevation = 4.5.dp,
                            topColor = if (c.isDark) c.high else c.highest,
                            bottomColor = c.base,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                            rimColor = c.neuRim,
                            borderColor = c.border,
                        )
                    }
                    Modifier
                        .size(42.dp)
                        .then(surf)
                        .clip(RoundedCornerShape(13.dp))
                        .clickable { showFilterSheet = true }
                } else {
                    Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(13.dp))
                        .background(if (hasActiveFilter) scopeAccent.copy(alpha = 0.14f) else c.lowest)
                        .border(
                            width = 1.dp,
                            color = if (hasActiveFilter) scopeAccent.copy(alpha = 0.6f) else c.borderSolid,
                            shape = RoundedCornerShape(13.dp),
                        )
                        .clickable { showFilterSheet = true }
                }
                Box(
                    modifier = filterBtnMod,
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Tune,
                        contentDescription = "Filter & Urutkan",
                        tint = if (hasActiveFilter) scopeAccent else c.soft,
                        modifier = Modifier.size(18.dp),
                    )
                    if (hasActiveFilter) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .padding(7.dp)
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(scopeAccent),
                        )
                    }
                }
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
                    .padding(horizontal = 16.dp)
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
                reduceMotion = state.settings.reduceMotion,
                cachedIds = state.cachedTrackIds,
                userCanDownload = state.userCanDownload,
                isOwnVaultTrack = state::isOwnVaultTrack,
                bottomPadding = bottomPadding,
                onBack = onCloseDetail,
                onPlay = { idx -> onPlayTrack(detail.tracks, idx) },
                onShuffle = { onShuffleTracks(detail.tracks) },
                onBatchDownloadOffline = { onBatchDownloadOffline(detail.tracks) },
                onToggleFavorite = onToggleFavorite,
                onToggleCache = onToggleCache,
                onInspectTrack = onInspectTrack,
                onEnqueueNext = onEnqueueNext,
                onAddToPlaylist = onAddToPlaylist,
                onUpdatePlaylist = onUpdatePlaylist,
                onDeletePlaylist = onDeletePlaylist,
                onRemoveFromPlaylist = { pos ->
                    detail.playlistId?.let { pid -> onRemoveFromPlaylist(pid, pos) }
                },
            )
            return@Column
        }

        // Baris Sumber Pustaka Ringkas: [Semua · Lokal · Global · Vault · Koleksi]
        val isEn = !str.isIndonesian
        val inCollections = state.scope == "collections"
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            listOf(
                "all" to str.scopeAllShort,
                "local" to str.scopeLocalShort,
                "global" to str.scopeGlobalShort,
                "personal" to str.scopeVaultShort,
                "collections" to str.scopeCollectionsShort,
            ).forEach { (key, label) ->
                val active = state.scope == key
                val tint = if (key == "local" || key == "personal") c.vault else c.accent
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (active) tint.copy(alpha = 0.14f) else c.lowest)
                        .border(
                            1.dp,
                            if (active) tint.copy(alpha = 0.65f) else c.border,
                            RoundedCornerShape(10.dp),
                        )
                        .clickable { onScopeChanged(key) }
                        .padding(horizontal = 11.dp, vertical = 6.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = label,
                        color = if (active) tint else c.soft,
                        fontSize = 11.5.sp,
                        fontWeight = if (active) FontWeight.ExtraBold else FontWeight.SemiBold,
                        maxLines = 1,
                    )
                }
            }
        }

        // Baris Kontrol Ringkas: [Lagu · Artis · Album] atau [Playlist · Favorit] saat Source = Collections
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Segmented Switcher
            val trayMod = if (neu) {
                Modifier
                    .weight(1f)
                    .height(40.dp)
                    .neuRecessed(
                        cornerRadius = 13.dp,
                        depth = 3.6.dp,
                        backgroundColor = if (c.isDark) c.low else c.lowest,
                        shadowColor = c.neuRecessShadow,
                        highlightColor = c.neuRecessHighlight,
                        borderColor = c.border,
                    )
                    .clip(RoundedCornerShape(13.dp))
                    .padding(4.dp)
            } else {
                Modifier
                    .weight(1f)
                    .height(36.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(c.lowest)
                    .border(1.dp, c.border, RoundedCornerShape(12.dp))
                    .padding(3.dp)
            }
            if (inCollections) {
                Row(
                    modifier = trayMod,
                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    listOf(
                        CollectionsSubtab.PLAYLISTS to "${str.playlistsLabel} (${state.playlists.size})",
                        CollectionsSubtab.FAVORITES to "${str.favoritesLabel} (${state.favoriteTracks.size})",
                    ).forEach { (sub, label) ->
                        val selected = state.collectionsSubtab == sub
                        val tabMod = if (neu && selected) {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .neuRaised(
                                    cornerRadius = 9.dp,
                                    elevation = 3.5.dp,
                                    topColor = if (c.isDark) c.high else c.highest,
                                    bottomColor = if (c.isDark) c.base else c.surface,
                                    shadowColor = c.neuRaiseShadow,
                                    highlightColor = c.neuRaiseHighlight,
                                    rimColor = c.neuRim,
                                    borderColor = c.accentBorder,
                                    borderWidth = 1.dp,
                                )
                                .clip(RoundedCornerShape(9.dp))
                                .clickable { onSelectCollectionsSubtab(sub) }
                        } else if (selected) {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .clip(RoundedCornerShape(9.dp))
                                .background(c.surface)
                                .border(1.dp, c.accentBorder, RoundedCornerShape(9.dp))
                                .clickable { onSelectCollectionsSubtab(sub) }
                        } else {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .clip(RoundedCornerShape(9.dp))
                                .clickable { onSelectCollectionsSubtab(sub) }
                        }
                        Box(modifier = tabMod, contentAlignment = Alignment.Center) {
                            Text(
                                text = label,
                                color = if (selected) c.accent else c.soft,
                                fontSize = 11.5.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                if (state.collectionsSubtab == CollectionsSubtab.FAVORITES && state.visibleTracks.isNotEmpty()) {
                    RoundIconButton(
                        icon = Icons.Rounded.Shuffle,
                        contentDescription = str.shuffleAllDesc,
                        onClick = { onShuffleTracks(state.visibleTracks) },
                        size = 36.dp,
                    )
                    RoundIconButton(
                        icon = Icons.Rounded.PlayArrow,
                        contentDescription = str.playAllDesc,
                        onClick = onPlayAll,
                        size = 36.dp,
                        primary = true,
                    )
                }
                RoundIconButton(
                    icon = Icons.Rounded.Edit,
                    contentDescription = str.manageCollectionsTitle,
                    onClick = onOpenCollectionsManager,
                    size = 36.dp,
                )
            } else {
                Row(
                    modifier = trayMod,
                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    listOf(
                        BrowseTab.TRACKS to str.tabTracks,
                        BrowseTab.ARTISTS to str.tabArtists,
                        BrowseTab.ALBUMS to str.tabAlbums,
                    ).forEach { (tab, label) ->
                        val selected = state.browseTab == tab
                        val tabMod = if (neu && selected) {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .neuRaised(
                                    cornerRadius = 9.dp,
                                    elevation = 3.5.dp,
                                    topColor = if (c.isDark) c.high else c.highest,
                                    bottomColor = if (c.isDark) c.base else c.surface,
                                    shadowColor = c.neuRaiseShadow,
                                    highlightColor = c.neuRaiseHighlight,
                                    rimColor = c.neuRim,
                                    borderColor = c.accentBorder,
                                    borderWidth = 1.dp,
                                )
                                .clip(RoundedCornerShape(9.dp))
                                .clickable { onBrowseTabChanged(tab) }
                        } else if (selected) {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .clip(RoundedCornerShape(9.dp))
                                .background(c.surface)
                                .border(1.dp, c.accentBorder, RoundedCornerShape(9.dp))
                                .clickable { onBrowseTabChanged(tab) }
                        } else {
                            Modifier
                                .weight(1f)
                                .fillMaxSize()
                                .clip(RoundedCornerShape(9.dp))
                                .clickable { onBrowseTabChanged(tab) }
                        }
                        Box(
                            modifier = tabMod,
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = label,
                                color = if (selected) c.accent else c.soft,
                                fontSize = 11.5.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                if (state.visibleTracks.isNotEmpty()) {
                    RoundIconButton(
                        icon = Icons.Rounded.Shuffle,
                        contentDescription = str.shuffleAllDesc,
                        onClick = { onShuffleTracks(state.visibleTracks) },
                        size = 36.dp,
                    )
                    RoundIconButton(
                        icon = Icons.Rounded.PlayArrow,
                        contentDescription = str.playAllDesc,
                        onClick = onPlayAll,
                        size = 36.dp,
                        primary = true,
                    )
                }
            }
        }

        if (showFilterSheet) {
            BrowseFilterPopupDialog(
                state = state,
                isEnglish = isEn,
                onDismiss = { showFilterSheet = false },
                onScopeChanged = onScopeChanged,
                onSortModeChanged = onSortModeChanged,
                onToggleLosslessOnly = onToggleLosslessOnly,
                onToggleHiResOnly = onToggleHiResOnly,
                onResetAll = {
                    onScopeChanged("all")
                    onSortModeChanged(BrowseSortMode.DEFAULT)
                    if (state.losslessOnly) onToggleLosslessOnly()
                    if (state.hiResOnly) onToggleHiResOnly()
                },
            )
        }

        if (inCollections) {
            val q = state.searchQuery.trim()
            val filteredPlaylists = remember(state.playlists, q) {
                if (q.isEmpty()) state.playlists
                else state.playlists.filter { it.name.contains(q, true) || it.description.contains(q, true) }
            }
            if (state.collectionsLoading && state.playlists.isEmpty() && state.favoriteTracks.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
                }
            } else if (state.collectionsSubtab == CollectionsSubtab.PLAYLISTS) {
                if (filteredPlaylists.isEmpty()) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .padding(horizontal = 24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                contentDescription = null,
                                tint = c.placeholder,
                                modifier = Modifier.size(34.dp),
                            )
                            Text(
                                text = if (state.playlists.isEmpty()) {
                                    if (isEn) "No playlists yet. Create one in Manage Collections."
                                    else "Belum ada playlist. Buat di halaman Kelola Koleksi."
                                } else {
                                    if (isEn) "No matching playlists." else "Tidak ada playlist yang cocok."
                                },
                                color = c.soft,
                                fontSize = 13.sp,
                            )
                            if (state.playlists.isEmpty()) {
                                TextButton(onClick = onOpenCollectionsManager) {
                                    Text(
                                        text = str.manageCollectionsTitle,
                                        color = c.accent,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(filteredPlaylists, key = { it.id }) { pl ->
                            BanksalCard(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onOpenPlaylist(pl) },
                                radius = 15.dp,
                                backgroundColor = c.surface,
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 12.dp, vertical = 11.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(42.dp)
                                            .clip(RoundedCornerShape(11.dp))
                                            .background(c.accentSoft)
                                            .border(1.dp, c.accentBorder, RoundedCornerShape(11.dp)),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(22.dp),
                                        )
                                    }
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = pl.name,
                                            color = c.ink,
                                            fontSize = 14.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = buildString {
                                                append(str.songsCount(pl.trackCount.toInt()))
                                                if (pl.description.isNotBlank()) {
                                                    append(" · ")
                                                    append(pl.description)
                                                }
                                            },
                                            color = c.soft,
                                            fontSize = 11.5.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Icon(
                                        imageVector = Icons.Rounded.ChevronRight,
                                        contentDescription = null,
                                        tint = c.placeholder,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            } else {
                if (state.visibleTracks.isEmpty()) {
                    EmptyBrowseMessage(
                        if (state.favoriteTracks.isEmpty()) {
                            if (isEn) "No favorite tracks yet. Swipe right on any track to mark it as favorite."
                            else "Belum ada lagu favorit. Geser kanan pada lagu untuk menambahkan ke favorit."
                        } else {
                            str.emptyTracksBrowse
                        },
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        itemsIndexed(state.visibleTracks, key = { idx, t -> "bfav_${t.id}_$idx" }) { idx, track ->
                            val isActive = curTrack?.id == track.id
                            val isCached = state.cachedTrackIds.contains(track.id)
                            val isOwn = state.isOwnVaultTrack(track)
                            val denial = track.downloadDenial(state.userCanDownload, isOwn)
                            val canDownload = track.isDownloadPermitted(state.userCanDownload, isOwn)
                            SwipeableTrackContainer(
                                isLocal = false,
                                isFavorite = true,
                                isCached = isCached,
                                canDownload = canDownload,
                                downloadDenial = denial,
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
                                    reduceMotion = state.settings.reduceMotion,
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
            return@Column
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
                        when (state.scope) {
                            "local" -> str.emptyLocalBrowse
                            "personal" -> str.emptyVaultBrowse
                            else -> str.emptyTracksBrowse
                        }
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        itemsIndexed(state.visibleTracks, key = { idx, t -> "${t.id}_$idx" }) { idx, track ->
                            val isActive = curTrack?.id == track.id
                            val isLocal = track.scope == "local" || track.id.startsWith("local::")
                            val isCached = state.cachedTrackIds.contains(track.id)
                            val isOwn = state.isOwnVaultTrack(track)
                            val denial = track.downloadDenial(state.userCanDownload, isOwn)
                            val canDownload = track.isDownloadPermitted(state.userCanDownload, isOwn)
                            SwipeableTrackContainer(
                                isLocal = isLocal,
                                isFavorite = track.favorite,
                                isCached = isCached,
                                canDownload = canDownload,
                                downloadDenial = denial,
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
                                    reduceMotion = state.settings.reduceMotion,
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
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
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
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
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
        }
    }
}

@Composable
private fun BrowseFilterPopupDialog(
    state: MainUiState,
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onScopeChanged: (String) -> Unit,
    onSortModeChanged: (BrowseSortMode) -> Unit,
    onToggleLosslessOnly: () -> Unit,
    onToggleHiResOnly: () -> Unit,
    onResetAll: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val hasActive = state.scope != "all" ||
        state.sortMode != BrowseSortMode.DEFAULT ||
        state.losslessOnly ||
        state.hiResOnly

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        title = {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = if (isEnglish) "Filter & Sort" else "Filter & Urutkan",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
                if (hasActive) {
                    Text(
                        text = if (isEnglish) "Reset" else "Atur ulang",
                        color = c.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable(onClick = onResetAll)
                            .padding(horizontal = 6.dp, vertical = 3.dp),
                    )
                }
            }
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                // Sumber Pustaka
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = if (isEnglish) "SOURCE" else "SUMBER PUSTAKA",
                        color = c.placeholder,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    val scopeOptions = listOf(
                        "all" to str.scopeAllShort,
                        "local" to str.scopeLocalShort,
                        "global" to str.scopeGlobalShort,
                        "personal" to str.scopeVaultShort,
                        "collections" to str.scopeCollectionsShort,
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        scopeOptions.forEach { (key, label) ->
                            val active = state.scope == key
                            val tint = if (key == "local" || key == "personal") c.vault else c.accent
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (active) tint.copy(alpha = 0.14f) else c.base)
                                    .border(
                                        1.dp,
                                        if (active) tint.copy(alpha = 0.65f) else c.border,
                                        RoundedCornerShape(10.dp),
                                    )
                                    .clickable { onScopeChanged(key) }
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = label,
                                    color = if (active) tint else c.soft,
                                    fontSize = 11.5.sp,
                                    fontWeight = if (active) FontWeight.ExtraBold else FontWeight.SemiBold,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }

                HorizontalDivider(color = c.border)

                // Urutkan
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = if (isEnglish) "SORT BY" else "URUTKAN",
                        color = c.placeholder,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    listOf(
                        BrowseSortMode.DEFAULT to str.sortDefaultLabel,
                        BrowseSortMode.RECENTLY_ADDED to str.sortRecentAddedLabel,
                        BrowseSortMode.TITLE_ASC to str.sortTitleAzLabel,
                        BrowseSortMode.ARTIST_ASC to str.sortArtistAzLabel,
                        BrowseSortMode.YEAR_DESC to str.sortYearDescLabel,
                        BrowseSortMode.QUALITY_DESC to str.sortQualityDescLabel,
                    ).forEach { (mode, label) ->
                        val active = state.sortMode == mode
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (active) c.accentSoft else Color.Transparent)
                                .clickable { onSortModeChanged(mode) }
                                .padding(horizontal = 10.dp, vertical = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = label,
                                color = if (active) c.accent else c.ink,
                                fontSize = 13.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                            )
                            if (active) {
                                Icon(Icons.Rounded.Check, contentDescription = null, tint = c.accent, modifier = Modifier.size(16.dp))
                            }
                        }
                    }
                }

                HorizontalDivider(color = c.border)

                // Toggle Lossless (16-bit / ≤48 kHz)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                        Text(
                            text = str.losslessFilterLabel,
                            color = c.ink,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = if (isEnglish) "CD-quality lossless (16-bit / ≤48 kHz)" else "Lossless kualitas CD (16-bit / ≤48 kHz)",
                            color = c.soft,
                            fontSize = 11.sp,
                        )
                    }
                    Switch(
                        checked = state.losslessOnly,
                        onCheckedChange = { onToggleLosslessOnly() },
                        colors = SwitchDefaults.colors(
                            checkedThumbColor = c.onPrimary,
                            checkedTrackColor = c.vault,
                        ),
                    )
                }

                // Toggle Hi-Res Lossless Asli
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                        Text(
                            text = str.hiResFilterLabel,
                            color = c.ink,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = if (isEnglish) "True lossless >16-bit or >48 kHz" else "Lossless asli >16-bit atau >48 kHz",
                            color = c.soft,
                            fontSize = 11.sp,
                        )
                    }
                    Switch(
                        checked = state.hiResOnly,
                        onCheckedChange = { onToggleHiResOnly() },
                        colors = SwitchDefaults.colors(
                            checkedThumbColor = c.onPrimary,
                            checkedTrackColor = c.vault,
                        ),
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isEnglish) "Done" else "Selesai", color = c.accent, fontWeight = FontWeight.Bold)
            }
        },
    )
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
    reduceMotion: Boolean = false,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    BanksalTrackCard(
        isActive = isActive,
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
        radius = 14.dp,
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
                val credit = track.publicVaultCredit
                if (credit.isNotBlank()) {
                    Text(
                        text = str.publicVaultCreditLabel(credit),
                        color = c.vault,
                        fontSize = 9.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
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
                    text = when (track.scope) {
                        "local" -> "${str.scopeLocalShort} · ${track.shortSpec}"
                        "personal" -> "${str.scopeVaultShort} · ${track.shortSpec}"
                        else -> track.shortSpec
                    },
                    color = if (track.scope == "local" || track.scope == "personal") c.vault else c.placeholder,
                    fontSize = 9.5.sp,
                    fontWeight = FontWeight.Bold,
                )
                if (track.isHiRes) {
                    HiResEmblemBadge(
                        label = "Hi-Res",
                        compact = true,
                        reduceMotion = reduceMotion,
                    )
                }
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
    BanksalTrackCard(
        isActive = isActive,
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
        radius = 14.dp,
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
    reduceMotion: Boolean = false,
    cachedIds: Set<String>,
    userCanDownload: Boolean,
    isOwnVaultTrack: (PlayerTrack) -> Boolean = { false },
    bottomPadding: Dp,
    onBack: () -> Unit,
    onPlay: (Int) -> Unit,
    onShuffle: () -> Unit,
    onBatchDownloadOffline: () -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onToggleCache: (PlayerTrack) -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
    onEnqueueNext: (PlayerTrack) -> Unit,
    onAddToPlaylist: (PlayerTrack) -> Unit,
    onUpdatePlaylist: (String, String, String) -> Unit = { _, _, _ -> },
    onDeletePlaylist: (String) -> Unit = {},
    onRemoveFromPlaylist: (Int) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val context = LocalContext.current
    var showHeaderMenu by remember { mutableStateOf(false) }
    var showEditPlaylistDialog by remember { mutableStateOf(false) }
    var showDeletePlaylistConfirm by remember { mutableStateOf(false) }
    val hasDownloadable = detail.tracks.any {
        !it.id.startsWith("local::") && !cachedIds.contains(it.id) &&
            it.isDownloadPermitted(userCanDownload, isOwnVaultTrack(it))
    }
    BanksalCard(
        modifier = Modifier
            .fillMaxSize()
            .padding(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 8.dp),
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
                    contentDescription = str.backDesc,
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
                    Text(
                        text = "${detail.subtitle} · ${str.songsCount(detail.tracks.size)}",
                        color = c.soft,
                        fontSize = 11.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (detail.playlistDescription.isNotBlank()) {
                        Text(
                            text = detail.playlistDescription,
                            color = c.placeholder,
                            fontSize = 10.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                RoundIconButton(
                    icon = Icons.Rounded.MoreVert,
                    contentDescription = if (isEn) "More actions" else "Aksi lainnya",
                    onClick = { showHeaderMenu = true },
                    size = 36.dp,
                )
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
                        val isOwn = isOwnVaultTrack(track)
                        val denial = track.downloadDenial(userCanDownload, isOwn)
                        val canDownload = track.isDownloadPermitted(userCanDownload, isOwn)
                        SwipeableTrackContainer(
                            isLocal = isLocal,
                            isFavorite = track.favorite,
                            isCached = isCached,
                            canDownload = canDownload,
                            downloadDenial = denial,
                            onInspect = { onInspectTrack(track) },
                            onEnqueueNext = { onEnqueueNext(track) },
                            onToggleFavorite = { onToggleFavorite(track) },
                            onToggleOffline = { onToggleCache(track) },
                            onAddToPlaylist = { onAddToPlaylist(track) },
                            onRemoveFromPlaylist = if (detail.playlistId != null) {
                                { onRemoveFromPlaylist(track.playlistPosition ?: idx) }
                            } else {
                                null
                            },
                            trackTitle = track.title,
                            trackArtist = track.artist,
                        ) {
                            val neu = BanksalTheme.isNeumorphism
                            BanksalTrackCard(
                                isActive = isActive,
                                onClick = { onPlay(idx) },
                                modifier = Modifier.fillMaxWidth(),
                                radius = 13.dp,
                                nestedInCard = true,
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 9.dp, vertical = 9.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    if (isActive) {
                                        val eqMod = if (neu) {
                                            Modifier
                                                .size(32.dp)
                                                .neuPrimary(
                                                    elevation = 4.dp,
                                                    accentColor = c.accent,
                                                    primaryColor = c.primary,
                                                    shadowColor = c.neuRaiseShadow,
                                                    highlightColor = c.neuRaiseHighlight,
                                                    isCircle = true,
                                                )
                                                .clip(CircleShape)
                                        } else {
                                            Modifier
                                                .size(30.dp)
                                                .clip(CircleShape)
                                                .background(c.primary)
                                        }
                                        Box(
                                            modifier = eqMod,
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
                                            contentDescription = str.playTrackDesc,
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
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            if (track.isHiRes) {
                                                HiResEmblemBadge(
                                                    label = "Hi-Res",
                                                    compact = true,
                                                    reduceMotion = reduceMotion,
                                                )
                                            }
                                            Text(
                                                text = "${formatMs(track.durationMs)} · ${track.shortSpec}${if (isLocal) " · ${str.scopeLocalShort}" else ""}",
                                                color = c.soft,
                                                fontSize = 10.5.sp,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        val credit = track.publicVaultCredit
                                        if (credit.isNotBlank()) {
                                            Text(
                                                text = str.publicVaultCreditLabel(credit),
                                                color = c.vault,
                                                fontSize = 9.5.sp,
                                                fontWeight = FontWeight.Bold,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                    if (!isLocal) {
                                        RoundIconButton(
                                            icon = if (track.favorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                            contentDescription = str.favoriteDesc,
                                            onClick = { onToggleFavorite(track) },
                                            size = 30.dp,
                                            active = track.favorite,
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

    if (showHeaderMenu) {
        Dialog(
            onDismissRequest = { showHeaderMenu = false },
            properties = DialogProperties(usePlatformDefaultWidth = false),
        ) {
            Surface(
                modifier = Modifier.fillMaxWidth(0.86f),
                shape = RoundedCornerShape(22.dp),
                color = c.surface,
                border = BorderStroke(1.dp, c.borderSolid),
                shadowElevation = 16.dp,
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = detail.title,
                                color = c.ink,
                                fontSize = 14.5.sp,
                                fontWeight = FontWeight.ExtraBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "${detail.subtitle} · ${str.songsCount(detail.tracks.size)}",
                                color = c.soft,
                                fontSize = 11.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        RoundIconButton(
                            icon = Icons.Rounded.Close,
                            contentDescription = if (isEn) "Close" else "Tutup",
                            onClick = { showHeaderMenu = false },
                            size = 30.dp,
                        )
                    }
                    HorizontalDivider(color = c.border)
                    if (detail.tracks.isNotEmpty()) {
                        QuickActionMenuRow(
                            icon = Icons.Rounded.PlayArrow,
                            label = str.playAllDesc,
                            tint = c.accent,
                            onClick = {
                                showHeaderMenu = false
                                onPlay(0)
                            },
                        )
                        QuickActionMenuRow(
                            icon = Icons.Rounded.Shuffle,
                            label = str.shuffleAllDesc,
                            tint = c.ink,
                            onClick = {
                                showHeaderMenu = false
                                onShuffle()
                            },
                        )
                    }
                    if (hasDownloadable) {
                        QuickActionMenuRow(
                            icon = Icons.Rounded.Download,
                            label = str.saveAllOfflineDesc,
                            tint = c.vault,
                            onClick = {
                                showHeaderMenu = false
                                onBatchDownloadOffline()
                            },
                        )
                    }
                    if (detail.tracks.isNotEmpty()) {
                        QuickActionMenuRow(
                            icon = Icons.Rounded.Share,
                            label = str.shareM3uDesc,
                            tint = c.ink,
                            onClick = {
                                showHeaderMenu = false
                                val m3u = buildString {
                                    appendLine("#EXTM3U")
                                    detail.tracks.forEach { t ->
                                        val durSec = ((if (t.durationMs > 0L) t.durationMs else t.duration) / 1000L).coerceAtLeast(0L)
                                        appendLine("#EXTINF:$durSec,${t.artist.ifBlank { "Unknown" }} - ${t.title}")
                                        appendLine(t.title)
                                    }
                                }
                                val send = Intent(Intent.ACTION_SEND).apply {
                                    type = "audio/x-mpegurl"
                                    putExtra(Intent.EXTRA_SUBJECT, "Playlist ${detail.title}")
                                    putExtra(Intent.EXTRA_TEXT, m3u)
                                }
                                context.startActivity(Intent.createChooser(send, str.shareM3uChooser))
                            },
                        )
                    }
                    if (detail.playlistId != null) {
                        QuickActionMenuRow(
                            icon = Icons.Rounded.Edit,
                            label = if (isEn) "Edit Playlist" else "Ubah Playlist",
                            tint = c.accent,
                            onClick = {
                                showHeaderMenu = false
                                showEditPlaylistDialog = true
                            },
                        )
                        QuickActionMenuRow(
                            icon = Icons.Rounded.DeleteOutline,
                            label = if (isEn) "Delete Playlist" else "Hapus Playlist",
                            tint = c.error,
                            onClick = {
                                showHeaderMenu = false
                                showDeletePlaylistConfirm = true
                            },
                        )
                    }
                }
            }
        }
    }

    val plId = detail.playlistId
    if (showEditPlaylistDialog && plId != null) {
        EditPlaylistDialog(
            initialName = detail.title,
            initialDescription = detail.playlistDescription,
            isEnglish = isEn,
            onDismiss = { showEditPlaylistDialog = false },
            onSave = { name, desc ->
                showEditPlaylistDialog = false
                onUpdatePlaylist(plId, name, desc)
            },
        )
    }

    if (showDeletePlaylistConfirm && plId != null) {
        AlertDialog(
            onDismissRequest = { showDeletePlaylistConfirm = false },
            containerColor = c.surface,
            title = {
                Text(
                    if (isEn) "Delete playlist?" else "Hapus playlist?",
                    color = c.ink,
                    fontWeight = FontWeight.Bold,
                )
            },
            text = {
                Text(
                    if (isEn) "Playlist \"${detail.title}\" will be removed permanently."
                    else "Playlist \"${detail.title}\" akan dihapus permanen.",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeletePlaylistConfirm = false
                        onDeletePlaylist(plId)
                    },
                ) {
                    Text(if (isEn) "Delete" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeletePlaylistConfirm = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }
}
