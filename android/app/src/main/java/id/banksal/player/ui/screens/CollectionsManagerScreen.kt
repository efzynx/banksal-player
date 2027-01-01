package id.banksal.player.ui.screens

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.PlaylistSummary
import id.banksal.player.core.formatMs
import id.banksal.player.ui.CollectionsSubtab
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.CreatePlaylistDialog
import id.banksal.player.ui.components.EditPlaylistDialog
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * Full-screen Collections Manager (mirrors VaultScreen): dedicated solely to
 * managing playlists, editing metadata, configuring offline Auto-Sync, and
 * multi-select removing tracks from playlists or favorites.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CollectionsManagerScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onOpenManagedPlaylist: (PlaylistSummary) -> Unit,
    onCloseManagedPlaylist: () -> Unit,
    onCreatePlaylist: (String, String) -> Unit,
    onUpdatePlaylist: (String, String, String) -> Unit,
    onDeletePlaylist: (String) -> Unit,
    onRemovePlaylistTracks: (String, Set<Int>) -> Unit,
    onRemoveFavorites: (Set<String>) -> Unit,
    onBatchDownloadOffline: (List<PlayerTrack>) -> Unit,
    onToggleAutoSyncFavorites: () -> Unit,
    onToggleAutoSyncPlaylist: (String) -> Unit,
    onSetAutoSyncWifiOnly: (Boolean) -> Unit,
    onSetAutoSyncCleanupRemoved: (Boolean) -> Unit,
    onRunAutoSyncNow: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val neu = BanksalTheme.isNeumorphism

    var activeTab by remember { mutableStateOf(CollectionsSubtab.PLAYLISTS) }
    var searchQuery by remember { mutableStateOf("") }
    var selectedPositions by remember { mutableStateOf(setOf<Int>()) }
    var selectedFavIds by remember { mutableStateOf(setOf<String>()) }
    var showCreateDialog by remember { mutableStateOf(false) }
    var showSyncDialog by remember { mutableStateOf(false) }
    var editTarget by remember { mutableStateOf<PlaylistSummary?>(null) }
    var deletePlaylistTarget by remember { mutableStateOf<PlaylistSummary?>(null) }
    var confirmRemovePlaylistTracks by remember { mutableStateOf(false) }
    var confirmRemoveFavorites by remember { mutableStateOf(false) }
    var isPullRefreshing by remember { mutableStateOf(false) }
    val refreshScope = rememberCoroutineScope()

    val managedPl = state.managedPlaylist
    val hasAnySync = state.autoSyncFavorites || state.autoSyncPlaylistIds.isNotEmpty()

    // Reset track selection whenever managed playlist or track list size changes
    LaunchedEffect(managedPl?.id, state.managedPlaylistTracks.size) {
        selectedPositions = selectedPositions.filter { it in state.managedPlaylistTracks.indices }.toSet()
    }
    LaunchedEffect(managedPl?.id) {
        selectedPositions = emptySet()
    }
    val q = searchQuery.trim()
    val filteredPlaylists = remember(state.playlists, q) {
        if (q.isEmpty()) state.playlists
        else state.playlists.filter { it.name.contains(q, true) || it.description.contains(q, true) }
    }
    val filteredFavs = remember(state.favoriteTracks, q) {
        if (q.isEmpty()) state.favoriteTracks
        else state.favoriteTracks.filter {
            it.title.contains(q, true) || it.artist.contains(q, true) || it.album.contains(q, true)
        }
    }
    val filteredFavIdSet = remember(filteredFavs) { filteredFavs.mapTo(HashSet()) { it.id } }

    // Keep favorite selections strictly scoped to the currently visible filtered list and active tab
    LaunchedEffect(filteredFavIdSet) {
        selectedFavIds = selectedFavIds.filterTo(HashSet()) { it in filteredFavIdSet }
    }
    LaunchedEffect(activeTab) {
        if (activeTab != CollectionsSubtab.FAVORITES) {
            selectedFavIds = emptySet()
        }
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = c.canvas,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            // Top Bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                RoundIconButton(
                    icon = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = str.backDesc,
                    onClick = {
                        if (managedPl != null) onCloseManagedPlaylist() else onClose()
                    },
                    size = 38.dp,
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = managedPl?.name ?: str.manageCollectionsTitle,
                        color = c.ink,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = if (managedPl != null) {
                            buildString {
                                append(str.songsCount(state.managedPlaylistTracks.size))
                                if (managedPl.description.isNotBlank()) {
                                    append(" · ")
                                    append(managedPl.description)
                                }
                            }
                        } else {
                            str.manageCollectionsSubtitle
                        },
                        color = c.soft,
                        fontSize = 11.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                RoundIconButton(
                    icon = Icons.Rounded.Sync,
                    contentDescription = if (isEn) "Auto-Sync settings" else "Pengaturan Auto-Sync",
                    onClick = { showSyncDialog = true },
                    size = 36.dp,
                    primary = hasAnySync,
                )
                RoundIconButton(
                    icon = Icons.Rounded.Refresh,
                    contentDescription = if (isEn) "Refresh" else "Segarkan",
                    onClick = {
                        onRefresh()
                        managedPl?.let { onOpenManagedPlaylist(it) }
                    },
                    size = 36.dp,
                )
            }

            if (managedPl != null) {
                // ── Playlist Track Management View (Multi-select + Edit/Delete) ──
                val tracks = state.managedPlaylistTracks
                val allSelected = tracks.isNotEmpty() && selectedPositions.size == tracks.size
                Column(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // Playlist actions card (Edit, Auto-Sync, Delete Playlist)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        val isSynced = managedPl.id in state.autoSyncPlaylistIds
                        OutlinedButton(
                            onClick = { editTarget = managedPl },
                            shape = RoundedCornerShape(11.dp),
                            border = BorderStroke(1.dp, c.borderSolid),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Icon(Icons.Rounded.Edit, contentDescription = null, tint = c.accent, modifier = Modifier.size(15.dp))
                            Spacer(Modifier.width(5.dp))
                            Text(if (isEn) "Edit" else "Ubah", color = c.ink, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                        OutlinedButton(
                            onClick = { onToggleAutoSyncPlaylist(managedPl.id) },
                            shape = RoundedCornerShape(11.dp),
                            border = BorderStroke(1.dp, if (isSynced) c.vaultBorder else c.borderSolid),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Icon(Icons.Rounded.Sync, contentDescription = null, tint = if (isSynced) c.vault else c.soft, modifier = Modifier.size(15.dp))
                            Spacer(Modifier.width(5.dp))
                            Text(
                                text = if (isSynced) "Sync ON" else "Auto-Sync",
                                color = if (isSynced) c.vault else c.soft,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                        Spacer(Modifier.weight(1f))
                        OutlinedButton(
                            onClick = { deletePlaylistTarget = managedPl },
                            shape = RoundedCornerShape(11.dp),
                            border = BorderStroke(1.dp, c.error.copy(alpha = 0.45f)),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                            modifier = Modifier.height(36.dp),
                        ) {
                            Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = c.error, modifier = Modifier.size(15.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(if (isEn) "Delete" else "Hapus", color = c.error, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                    }

                    // Multi-select Toolbar
                    if (tracks.isNotEmpty()) {
                        SelectionActionBar(
                            selectedCount = selectedPositions.size,
                            allSelected = allSelected,
                            busy = state.collectionsBulkBusy,
                            onSelectAll = { selectedPositions = tracks.indices.toSet() },
                            onClearSelection = { selectedPositions = emptySet() },
                            onRemoveSelected = { confirmRemovePlaylistTracks = true },
                        )
                    }

                    if (state.managedPlaylistLoading && tracks.isEmpty()) {
                        Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
                        }
                    } else if (tracks.isEmpty()) {
                        Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Text(
                                text = if (isEn) "No tracks in this playlist yet." else "Belum ada lagu di playlist ini.",
                                color = c.soft,
                                fontSize = 13.sp,
                            )
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 2.dp, bottom = 24.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            itemsIndexed(tracks, key = { pos, t -> "mpl_${t.id}_$pos" }) { pos, track ->
                                val checked = pos in selectedPositions
                                SelectableManageTrackRow(
                                    index = pos,
                                    track = track,
                                    coverPath = state.coverPaths[track.coverHash],
                                    checked = checked,
                                    enabled = !state.collectionsBulkBusy,
                                    onToggle = {
                                        selectedPositions = if (checked) selectedPositions - pos else selectedPositions + pos
                                    },
                                )
                            }
                        }
                    }
                }
            } else {
                // ── Top-level Collections Manager (Playlists | Favorites) ────────
                Column(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // Search bar + New Playlist button
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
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
                                if (searchQuery.isEmpty()) {
                                    Text(
                                        text = if (isEn) "Search playlists or favorites..." else "Cari playlist atau favorit...",
                                        color = c.placeholder,
                                        fontSize = 13.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                BasicTextField(
                                    value = searchQuery,
                                    onValueChange = { searchQuery = it },
                                    singleLine = true,
                                    textStyle = TextStyle(color = c.ink, fontSize = 13.sp),
                                    cursorBrush = SolidColor(c.accent),
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                            if (searchQuery.isNotEmpty()) {
                                Icon(
                                    imageVector = Icons.Rounded.Close,
                                    contentDescription = if (isEn) "Clear search" else "Bersihkan pencarian",
                                    tint = c.soft,
                                    modifier = Modifier
                                        .size(18.dp)
                                        .clickable { searchQuery = "" },
                                )
                            }
                        }

                        if (activeTab == CollectionsSubtab.PLAYLISTS) {
                            RoundIconButton(
                                icon = Icons.Rounded.Add,
                                contentDescription = if (isEn) "Create playlist" else "Buat playlist",
                                onClick = { showCreateDialog = true },
                                size = 40.dp,
                                primary = true,
                            )
                        }
                    }

                    // Sub-tab switcher: Playlists | Favorites
                    val subTrayMod = if (neu) {
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp)
                            .height(38.dp)
                            .neuRecessed(
                                cornerRadius = 12.dp,
                                depth = 3.5.dp,
                                backgroundColor = if (c.isDark) c.low else c.lowest,
                                shadowColor = c.neuRecessShadow,
                                highlightColor = c.neuRecessHighlight,
                                borderColor = c.border,
                            )
                            .clip(RoundedCornerShape(12.dp))
                            .padding(4.dp)
                    } else {
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp)
                            .height(36.dp)
                            .clip(RoundedCornerShape(11.dp))
                            .background(c.lowest)
                            .border(1.dp, c.border, RoundedCornerShape(11.dp))
                            .padding(3.dp)
                    }
                    Row(
                        modifier = subTrayMod,
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        listOf(
                            CollectionsSubtab.PLAYLISTS to "${str.playlistsLabel} (${filteredPlaylists.size})",
                            CollectionsSubtab.FAVORITES to "${str.favoritesLabel} (${filteredFavs.size})",
                        ).forEach { (tab, label) ->
                            val active = activeTab == tab
                            val itemMod = if (neu && active) {
                                Modifier
                                    .weight(1f)
                                    .fillMaxSize()
                                    .neuRaised(
                                        cornerRadius = 8.dp,
                                        elevation = 3.5.dp,
                                        topColor = if (c.isDark) c.high else c.highest,
                                        bottomColor = if (c.isDark) c.base else c.surface,
                                        shadowColor = c.neuRaiseShadow,
                                        highlightColor = c.neuRaiseHighlight,
                                        rimColor = c.neuRim,
                                        borderColor = c.accentBorder,
                                        borderWidth = 1.dp,
                                    )
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable { activeTab = tab }
                            } else if (active) {
                                Modifier
                                    .weight(1f)
                                    .fillMaxSize()
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(c.surface)
                                    .border(1.dp, c.accentBorder, RoundedCornerShape(8.dp))
                                    .clickable { activeTab = tab }
                            } else {
                                Modifier
                                    .weight(1f)
                                    .fillMaxSize()
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable { activeTab = tab }
                            }
                            Box(modifier = itemMod, contentAlignment = Alignment.Center) {
                                Text(
                                    text = label,
                                    color = if (active) c.accent else c.soft,
                                    fontSize = 12.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
                                    maxLines = 1,
                                )
                            }
                        }
                    }

                    // Multi-select toolbar for Favorites tab
                    if (activeTab == CollectionsSubtab.FAVORITES && filteredFavs.isNotEmpty()) {
                        val visibleSelectedFavIds = selectedFavIds.intersect(filteredFavIdSet)
                        val allFavsSelected = filteredFavIdSet.isNotEmpty() && visibleSelectedFavIds.size == filteredFavIdSet.size
                        SelectionActionBar(
                            selectedCount = visibleSelectedFavIds.size,
                            allSelected = allFavsSelected,
                            busy = state.collectionsBulkBusy,
                            onSelectAll = { selectedFavIds = filteredFavIdSet },
                            onClearSelection = { selectedFavIds = emptySet() },
                            onRemoveSelected = { confirmRemoveFavorites = true },
                        )
                    }

                    PullToRefreshBox(
                        isRefreshing = isPullRefreshing,
                        onRefresh = {
                            isPullRefreshing = true
                            onRefresh()
                            refreshScope.launch {
                                delay(650)
                                isPullRefreshing = false
                            }
                        },
                        modifier = Modifier.weight(1f),
                    ) {
                        if (state.collectionsLoading && filteredPlaylists.isEmpty() && filteredFavs.isEmpty()) {
                            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
                            }
                        } else if (activeTab == CollectionsSubtab.PLAYLISTS) {
                            if (filteredPlaylists.isEmpty()) {
                                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    Column(
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                            contentDescription = null,
                                            tint = c.placeholder,
                                            modifier = Modifier.size(36.dp),
                                        )
                                        Text(
                                            text = if (isEn) "No playlists yet." else "Belum ada playlist.",
                                            color = c.soft,
                                            fontSize = 13.5.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                        Button(
                                            onClick = { showCreateDialog = true },
                                            shape = RoundedCornerShape(12.dp),
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = c.primary,
                                                contentColor = c.onPrimary,
                                            ),
                                        ) {
                                            Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                                            Spacer(Modifier.width(6.dp))
                                            Text(
                                                if (isEn) "Create playlist" else "Buat playlist",
                                                fontSize = 12.5.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                    }
                                }
                            } else {
                                LazyColumn(
                                    modifier = Modifier.fillMaxSize(),
                                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 2.dp, bottom = 24.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    items(filteredPlaylists, key = { it.id }) { pl ->
                                        val density = LocalDensity.current
                                        val scope = rememberCoroutineScope()
                                        val revealWidthPx = with(density) { 78.dp.toPx() }
                                        val offsetX = remember(pl.id) { Animatable(0f) }
                                        Box(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .height(IntrinsicSize.Min)
                                                .clip(RoundedCornerShape(15.dp)),
                                        ) {
                                            if (offsetX.value > 2f) {
                                                Row(
                                                    modifier = Modifier
                                                        .align(Alignment.CenterStart)
                                                        .fillMaxHeight()
                                                        .padding(end = 6.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                ) {
                                                    Box(
                                                        modifier = Modifier
                                                            .width(72.dp)
                                                            .fillMaxHeight()
                                                            .clip(RoundedCornerShape(14.dp))
                                                            .background(c.accentSoft)
                                                            .border(1.dp, c.accentBorder, RoundedCornerShape(14.dp))
                                                            .clickable {
                                                                scope.launch {
                                                                    offsetX.animateTo(0f, spring(stiffness = Spring.StiffnessMediumLow))
                                                                }
                                                                editTarget = pl
                                                            },
                                                        contentAlignment = Alignment.Center,
                                                    ) {
                                                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                                            Icon(
                                                                imageVector = Icons.Rounded.Edit,
                                                                contentDescription = if (isEn) "Edit playlist" else "Ubah playlist",
                                                                tint = c.accent,
                                                                modifier = Modifier.size(18.dp),
                                                            )
                                                            Text(
                                                                text = if (isEn) "Edit" else "Ubah",
                                                                color = c.accent,
                                                                fontSize = 10.5.sp,
                                                                fontWeight = FontWeight.Bold,
                                                            )
                                                        }
                                                    }
                                                }
                                            }
                                            Box(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .offset { IntOffset(offsetX.value.roundToInt(), 0) }
                                                    .pointerInput(revealWidthPx) {
                                                        detectHorizontalDragGestures(
                                                            onDragEnd = {
                                                                scope.launch {
                                                                    val target = if (offsetX.value > revealWidthPx * 0.42f) revealWidthPx else 0f
                                                                    offsetX.animateTo(target, spring(stiffness = Spring.StiffnessMediumLow))
                                                                }
                                                            },
                                                            onDragCancel = {
                                                                scope.launch {
                                                                    offsetX.animateTo(0f, spring(stiffness = Spring.StiffnessMediumLow))
                                                                }
                                                            },
                                                            onHorizontalDrag = { _, dragAmount ->
                                                                scope.launch {
                                                                    val next = (offsetX.value + dragAmount).coerceIn(0f, revealWidthPx * 1.1f)
                                                                    offsetX.snapTo(next)
                                                                }
                                                            },
                                                        )
                                                    },
                                            ) {
                                                BanksalCard(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .clickable { onOpenManagedPlaylist(pl) },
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
                                                        val isSynced = pl.id in state.autoSyncPlaylistIds
                                                        IconButton(
                                                            onClick = { onToggleAutoSyncPlaylist(pl.id) },
                                                            modifier = Modifier.size(32.dp),
                                                        ) {
                                                            Icon(
                                                                imageVector = Icons.Rounded.Sync,
                                                                contentDescription = "Auto-Sync",
                                                                tint = if (isSynced) c.vault else c.placeholder,
                                                                modifier = Modifier.size(18.dp),
                                                            )
                                                        }
                                                        IconButton(
                                                            onClick = { editTarget = pl },
                                                            modifier = Modifier.size(32.dp),
                                                        ) {
                                                            Icon(
                                                                imageVector = Icons.Rounded.Edit,
                                                                contentDescription = if (isEn) "Edit playlist" else "Ubah playlist",
                                                                tint = c.soft,
                                                                modifier = Modifier.size(18.dp),
                                                            )
                                                        }
                                                        IconButton(
                                                            onClick = { deletePlaylistTarget = pl },
                                                            modifier = Modifier.size(32.dp),
                                                        ) {
                                                            Icon(
                                                                imageVector = Icons.Rounded.DeleteOutline,
                                                                contentDescription = if (isEn) "Delete playlist" else "Hapus playlist",
                                                                tint = c.error,
                                                                modifier = Modifier.size(18.dp),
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
                                }
                            }
                        } else {
                            // Favorites management tab
                            if (filteredFavs.isEmpty()) {
                                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    Column(
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Favorite,
                                            contentDescription = null,
                                            tint = c.placeholder,
                                            modifier = Modifier.size(34.dp),
                                        )
                                        Text(
                                            text = if (isEn) "No favorite tracks yet." else "Belum ada lagu favorit.",
                                            color = c.soft,
                                            fontSize = 13.5.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                    }
                                }
                            } else {
                                LazyColumn(
                                    modifier = Modifier.fillMaxSize(),
                                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 2.dp, bottom = 24.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    itemsIndexed(filteredFavs, key = { idx, t -> "mfav_${t.id}_$idx" }) { idx, track ->
                                        val checked = track.id in selectedFavIds
                                        SelectableManageTrackRow(
                                            index = idx,
                                            track = track,
                                            coverPath = state.coverPaths[track.coverHash],
                                            checked = checked,
                                            enabled = !state.collectionsBulkBusy,
                                            onToggle = {
                                                selectedFavIds = if (checked) selectedFavIds - track.id else selectedFavIds + track.id
                                            },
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

    if (showSyncDialog) {
        AlertDialog(
            onDismissRequest = { showSyncDialog = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isEn) "Offline Auto-Sync" else "Auto-Sync Offline",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                            Text(if (isEn) "Sync Favorites" else "Sinkronkan Favorit", color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            Text(if (isEn) "Auto-download liked tracks" else "Unduh otomatis lagu favorit", color = c.soft, fontSize = 11.sp)
                        }
                        Switch(
                            checked = state.autoSyncFavorites,
                            onCheckedChange = { onToggleAutoSyncFavorites() },
                            colors = SwitchDefaults.colors(checkedThumbColor = c.onPrimary, checkedTrackColor = c.vault),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                            Text(if (isEn) "Wi-Fi Only" else "Hanya Wi-Fi", color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            Text(if (isEn) "Skip mobile data downloads" else "Hemat kuota seluler", color = c.soft, fontSize = 11.sp)
                        }
                        Switch(
                            checked = state.autoSyncWifiOnly,
                            onCheckedChange = onSetAutoSyncWifiOnly,
                            colors = SwitchDefaults.colors(checkedThumbColor = c.onPrimary, checkedTrackColor = c.accent),
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                            Text(if (isEn) "Auto-Clean Removed" else "Bersihkan Otomatis", color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            Text(if (isEn) "Remove tracks dropped from sync" else "Hapus lagu yang keluar dari daftar sync", color = c.soft, fontSize = 11.sp)
                        }
                        Switch(
                            checked = state.autoSyncCleanupRemoved,
                            onCheckedChange = onSetAutoSyncCleanupRemoved,
                            colors = SwitchDefaults.colors(checkedThumbColor = c.onPrimary, checkedTrackColor = c.error),
                        )
                    }
                    if (state.favoriteTracks.isNotEmpty()) {
                        OutlinedButton(
                            onClick = {
                                showSyncDialog = false
                                onBatchDownloadOffline(state.favoriteTracks)
                            },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(11.dp),
                            border = BorderStroke(1.dp, c.vaultBorder),
                        ) {
                            Icon(Icons.Rounded.Download, contentDescription = null, tint = c.vault, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = if (isEn) "Save All Favorites Offline" else "Simpan Semua Favorit Offline",
                                color = c.vault,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showSyncDialog = false
                        if (hasAnySync) onRunAutoSyncNow()
                    },
                ) {
                    Text(
                        text = if (hasAnySync) (if (isEn) "Sync Now" else "Sinkron Sekarang") else (if (isEn) "Done" else "Selesai"),
                        color = c.vault,
                        fontWeight = FontWeight.Bold,
                    )
                }
            },
            dismissButton = {
                TextButton(onClick = { showSyncDialog = false }) {
                    Text(if (isEn) "Close" else "Tutup", color = c.soft)
                }
            },
        )
    }

    if (showCreateDialog) {
        CreatePlaylistDialog(
            isEnglish = isEn,
            onDismiss = { showCreateDialog = false },
            onCreate = { name, desc ->
                showCreateDialog = false
                onCreatePlaylist(name, desc)
            },
        )
    }

    val editingPl = editTarget
    if (editingPl != null) {
        EditPlaylistDialog(
            initialName = editingPl.name,
            initialDescription = editingPl.description,
            isEnglish = isEn,
            onDismiss = { editTarget = null },
            onSave = { name, desc ->
                editTarget = null
                onUpdatePlaylist(editingPl.id, name, desc)
            },
        )
    }

    val delPl = deletePlaylistTarget
    if (delPl != null) {
        AlertDialog(
            onDismissRequest = { deletePlaylistTarget = null },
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
                    if (isEn) "Playlist \"${delPl.name}\" will be removed permanently."
                    else "Playlist \"${delPl.name}\" akan dihapus permanen.",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        deletePlaylistTarget = null
                        onDeletePlaylist(delPl.id)
                    },
                ) {
                    Text(if (isEn) "Delete" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { deletePlaylistTarget = null }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    if (confirmRemovePlaylistTracks && managedPl != null && selectedPositions.isNotEmpty()) {
        val count = selectedPositions.size
        AlertDialog(
            onDismissRequest = { confirmRemovePlaylistTracks = false },
            containerColor = c.surface,
            title = {
                Text(
                    if (isEn) "Remove $count track(s)?" else "Hapus $count lagu?",
                    color = c.ink,
                    fontWeight = FontWeight.Bold,
                )
            },
            text = {
                Text(
                    if (isEn) "Selected track(s) will be removed from \"${managedPl.name}\"."
                    else "Lagu terpilih akan dihapus dari playlist \"${managedPl.name}\".",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val toRemove = selectedPositions
                        confirmRemovePlaylistTracks = false
                        selectedPositions = emptySet()
                        onRemovePlaylistTracks(managedPl.id, toRemove)
                    },
                ) {
                    Text(if (isEn) "Remove" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemovePlaylistTracks = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    val visibleFavsToRemove = selectedFavIds.intersect(filteredFavIdSet)
    if (confirmRemoveFavorites && visibleFavsToRemove.isNotEmpty()) {
        val count = visibleFavsToRemove.size
        AlertDialog(
            onDismissRequest = { confirmRemoveFavorites = false },
            containerColor = c.surface,
            title = {
                Text(
                    if (isEn) "Remove $count favorite(s)?" else "Hapus $count favorit?",
                    color = c.ink,
                    fontWeight = FontWeight.Bold,
                )
            },
            text = {
                Text(
                    if (isEn) "Selected track(s) will be removed from your Favorites."
                    else "Lagu terpilih akan dihapus dari daftar Favorit Anda.",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val toRemove = visibleFavsToRemove
                        confirmRemoveFavorites = false
                        selectedFavIds = selectedFavIds - toRemove
                        onRemoveFavorites(toRemove)
                    },
                ) {
                    Text(if (isEn) "Remove" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemoveFavorites = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }
}

@Composable
private fun SelectionActionBar(
    selectedCount: Int,
    allSelected: Boolean,
    busy: Boolean,
    onSelectAll: () -> Unit,
    onClearSelection: () -> Unit,
    onRemoveSelected: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = if (selectedCount > 0) {
                if (isEn) "$selectedCount selected" else "$selectedCount dipilih"
            } else {
                if (isEn) "Tap tracks to select" else "Ketuk lagu untuk memilih"
            },
            color = if (selectedCount > 0) c.accent else c.soft,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (!allSelected) {
            Surface(
                onClick = onSelectAll,
                enabled = !busy,
                shape = RoundedCornerShape(999.dp),
                color = c.lowest,
                border = BorderStroke(1.dp, c.borderSolid),
            ) {
                Text(
                    text = str.selectAllLabel,
                    color = c.ink,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                )
            }
        }
        if (selectedCount > 0) {
            Surface(
                onClick = onClearSelection,
                enabled = !busy,
                shape = RoundedCornerShape(999.dp),
                color = c.accentSoft,
                border = BorderStroke(1.dp, c.accentBorder),
            ) {
                Text(
                    text = str.clearSelectionLabel,
                    color = c.accent,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                )
            }
        }
        Surface(
            onClick = onRemoveSelected,
            enabled = selectedCount > 0 && !busy,
            shape = RoundedCornerShape(999.dp),
            color = if (selectedCount > 0) c.error.copy(alpha = 0.16f) else c.lowest,
            border = BorderStroke(1.dp, if (selectedCount > 0) c.error.copy(alpha = 0.55f) else c.border),
        ) {
            Text(
                text = if (busy) {
                    if (isEn) "Removing..." else "Menghapus..."
                } else {
                    str.removeSelectedLabel(selectedCount)
                },
                color = if (selectedCount > 0) c.error else c.placeholder,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            )
        }
    }
}

@Composable
private fun SelectableManageTrackRow(
    index: Int,
    track: PlayerTrack,
    coverPath: String?,
    checked: Boolean,
    enabled: Boolean,
    onToggle: () -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(enabled = enabled, onClick = onToggle),
        radius = 14.dp,
        backgroundColor = if (checked) c.accentSoft else c.surface,
        borderColor = if (checked) c.accentBorder else c.border,
        borderWidth = if (checked) 1.3.dp else 1.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(20.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(if (checked) c.accent else c.lowest)
                    .border(1.2.dp, if (checked) c.accent else c.borderSolid, RoundedCornerShape(6.dp)),
                contentAlignment = Alignment.Center,
            ) {
                if (checked) {
                    Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = null,
                        tint = c.onPrimary,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
            CoverThumb(
                coverPath = coverPath,
                size = 42.dp,
                cornerRadius = 9.dp,
                isPlayingOverlay = false,
                isAnimating = false,
            )
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = track.title,
                    color = if (checked) c.accent else c.ink,
                    fontSize = 13.5.sp,
                    fontWeight = if (checked) FontWeight.ExtraBold else FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = "${index + 1}. ${track.artist} · ${formatMs(track.durationMs)} · ${track.shortSpec}",
                    color = c.soft,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
