package id.banksal.player.ui.components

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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.PlaylistSummary
import id.banksal.player.core.formatMs
import id.banksal.player.ui.CollectionsSubtab
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed

/**
 * Konten tab Koleksi (Favorit & Playlist) pada BrowseScreen Android.
 */
@Composable
fun CollectionsTabContent(
    state: MainUiState,
    bottomPadding: Dp,
    onSelectSubtab: (CollectionsSubtab) -> Unit,
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
    onShuffleTracks: (List<PlayerTrack>) -> Unit,
    onBatchDownloadOffline: (List<PlayerTrack>) -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onToggleCache: (PlayerTrack) -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
    onEnqueueNext: (PlayerTrack) -> Unit,
    onAddToPlaylist: (PlayerTrack) -> Unit = {},
    onOpenPlaylist: (PlaylistSummary) -> Unit,
    onCreatePlaylist: (String, String) -> Unit,
    onUpdatePlaylist: (String, String, String) -> Unit = { _, _, _ -> },
    onDeletePlaylist: (String) -> Unit,
    onToggleAutoSyncFavorites: () -> Unit = {},
    onToggleAutoSyncPlaylist: (String) -> Unit = {},
    onSetAutoSyncWifiOnly: (Boolean) -> Unit = {},
    onSetAutoSyncCleanupRemoved: (Boolean) -> Unit = {},
    onRunAutoSyncNow: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val curTrackId = state.player.currentTrack?.id
    val isActivelyPlaying = state.player.snapshot.isPlaying && !state.settings.reduceMotion

    var showCreateDialog by remember { mutableStateOf(false) }
    var showSyncDialog by remember { mutableStateOf(false) }
    var editTarget by remember { mutableStateOf<PlaylistSummary?>(null) }
    var deleteConfirmTarget by remember { mutableStateOf<PlaylistSummary?>(null) }
    val hasAnySync = state.autoSyncFavorites || state.autoSyncPlaylistIds.isNotEmpty()

    val q = state.searchQuery.trim()
    val filteredFavs = remember(state.favoriteTracks, q) {
        if (q.isEmpty()) state.favoriteTracks
        else state.favoriteTracks.filter {
            it.title.contains(q, true) || it.artist.contains(q, true) || it.album.contains(q, true)
        }
    }
    val filteredPlaylists = remember(state.playlists, q) {
        if (q.isEmpty()) state.playlists
        else state.playlists.filter { it.name.contains(q, true) || it.description.contains(q, true) }
    }

    val neu = BanksalTheme.isNeumorphism
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // Sub-tab switcher: Favorit | Playlist + Tombol Aksi Cepat
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val subTrayMod = if (neu) {
                Modifier
                    .weight(1f)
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
                    .weight(1f)
                    .height(34.dp)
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
                    CollectionsSubtab.FAVORITES to "${if (isEn) "Favorites" else "Favorit"} (${filteredFavs.size})",
                    CollectionsSubtab.PLAYLISTS to "Playlist (${filteredPlaylists.size})",
                ).forEach { (tab, label) ->
                    val active = state.collectionsSubtab == tab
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
                            .clickable { onSelectSubtab(tab) }
                    } else if (active) {
                        Modifier
                            .weight(1f)
                            .fillMaxSize()
                            .clip(RoundedCornerShape(8.dp))
                            .background(c.surface)
                            .border(1.dp, c.accentBorder, RoundedCornerShape(8.dp))
                            .clickable { onSelectSubtab(tab) }
                    } else {
                        Modifier
                            .weight(1f)
                            .fillMaxSize()
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { onSelectSubtab(tab) }
                    }
                    Box(
                        modifier = itemMod,
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            color = if (active) c.accent else c.soft,
                            fontSize = 11.5.sp,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
                            maxLines = 1,
                        )
                    }
                }
            }

            RoundIconButton(
                icon = Icons.Rounded.Sync,
                contentDescription = if (isEn) "Auto-Sync settings" else "Pengaturan Auto-Sync",
                onClick = { showSyncDialog = true },
                size = 34.dp,
                primary = hasAnySync,
            )

            if (state.collectionsSubtab == CollectionsSubtab.PLAYLISTS) {
                RoundIconButton(
                    icon = Icons.Rounded.Add,
                    contentDescription = if (isEn) "Create playlist" else "Buat playlist",
                    onClick = { showCreateDialog = true },
                    size = 34.dp,
                    primary = true,
                )
            } else if (filteredFavs.isNotEmpty()) {
                RoundIconButton(
                    icon = Icons.Rounded.Shuffle,
                    contentDescription = if (isEn) "Shuffle favorites" else "Acak favorit",
                    onClick = { onShuffleTracks(filteredFavs) },
                    size = 34.dp,
                )
                RoundIconButton(
                    icon = Icons.Rounded.PlayArrow,
                    contentDescription = if (isEn) "Play favorites" else "Putar favorit",
                    onClick = { onPlayTracks(filteredFavs, 0) },
                    size = 34.dp,
                    primary = true,
                )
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
                        if (filteredFavs.isNotEmpty() && state.collectionsSubtab == CollectionsSubtab.FAVORITES) {
                            OutlinedButton(
                                onClick = {
                                    showSyncDialog = false
                                    onBatchDownloadOffline(filteredFavs)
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

        if (state.collectionsLoading && filteredFavs.isEmpty() && filteredPlaylists.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
            }
        } else if (state.collectionsSubtab == CollectionsSubtab.FAVORITES) {
            if (filteredFavs.isEmpty()) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentAlignment = Alignment.Center,
                ) {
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
                        Text(
                            text = if (isEn) "Swipe right on any track to mark it as favorite."
                            else "Geser kanan pada baris lagu untuk menambahkan ke favorit.",
                            color = c.placeholder,
                            fontSize = 11.5.sp,
                        )
                    }
                }
            } else {
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    itemsIndexed(filteredFavs, key = { idx, t -> "fav_${t.id}_$idx" }) { idx, track ->
                        val isActive = curTrackId == track.id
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
                            BanksalTrackCard(
                                isActive = isActive,
                                onClick = { onPlayTracks(filteredFavs, idx) },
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
                                        coverPath = state.coverPaths[track.coverHash],
                                        size = 44.dp,
                                        cornerRadius = 10.dp,
                                        isPlayingOverlay = isActive,
                                        isAnimating = isActive && isActivelyPlaying,
                                    )
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = track.title,
                                            color = if (isActive) c.accent else c.ink,
                                            fontSize = 13.5.sp,
                                            fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.Bold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = "${track.artist} · ${formatMs(track.durationMs)} · ${track.shortSpec}",
                                            color = c.soft,
                                            fontSize = 11.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Icon(
                                        imageVector = Icons.Rounded.Favorite,
                                        contentDescription = null,
                                        tint = c.accent,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        } else {
            if (filteredPlaylists.isEmpty()) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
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
                            colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                        ) {
                            Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(if (isEn) "Create playlist" else "Buat playlist", fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            } else {
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPadding),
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
                                        val isSynced = pl.id in state.autoSyncPlaylistIds
                                        IconButton(
                                            onClick = { onToggleAutoSyncPlaylist(pl.id) },
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(
                                                imageVector = Icons.Rounded.Sync,
                                                contentDescription = if (isEn) "Auto-Sync offline" else "Auto-Sync offline",
                                                tint = if (isSynced) c.vault else c.placeholder,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                        IconButton(
                                            onClick = { deleteConfirmTarget = pl },
                                            modifier = Modifier.size(32.dp),
                                        ) {
                                            Icon(
                                                imageVector = Icons.Rounded.DeleteOutline,
                                                contentDescription = if (isEn) "Delete playlist" else "Hapus playlist",
                                                tint = c.soft,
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
        }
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

    val delPl = deleteConfirmTarget
    if (delPl != null) {
        AlertDialog(
            onDismissRequest = { deleteConfirmTarget = null },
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
                        deleteConfirmTarget = null
                        onDeletePlaylist(delPl.id)
                    },
                ) {
                    Text(if (isEn) "Delete" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { deleteConfirmTarget = null }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }
}

@Composable
fun CreatePlaylistDialog(
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onCreate: (String, String) -> Unit,
) {
    val c = BanksalTheme.colors
    var name by remember { mutableStateOf("") }
    var desc by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        title = {
            Text(
                if (isEnglish) "New Playlist" else "Playlist Baru",
                color = c.ink,
                fontWeight = FontWeight.Bold,
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(if (isEnglish) "Playlist name" else "Nama playlist") },
                    singleLine = true,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedLabelColor = c.accent,
                        unfocusedLabelColor = c.soft,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = desc,
                    onValueChange = { desc = it },
                    label = { Text(if (isEnglish) "Description (optional)" else "Deskripsi (opsional)") },
                    singleLine = true,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedLabelColor = c.accent,
                        unfocusedLabelColor = c.soft,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { if (name.isNotBlank()) onCreate(name.trim(), desc.trim()) },
                enabled = name.isNotBlank(),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Text(if (isEnglish) "Create" else "Buat", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isEnglish) "Cancel" else "Batal", color = c.soft)
            }
        },
    )
}

@Composable
fun EditPlaylistDialog(
    initialName: String,
    initialDescription: String,
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onSave: (String, String) -> Unit,
) {
    val c = BanksalTheme.colors
    var name by remember(initialName) { mutableStateOf(initialName) }
    var desc by remember(initialDescription) { mutableStateOf(initialDescription) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        title = {
            Text(
                if (isEnglish) "Edit Playlist" else "Ubah Playlist",
                color = c.ink,
                fontWeight = FontWeight.Bold,
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(if (isEnglish) "Playlist name" else "Nama playlist") },
                    singleLine = true,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedLabelColor = c.accent,
                        unfocusedLabelColor = c.soft,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = desc,
                    onValueChange = { desc = it },
                    label = { Text(if (isEnglish) "Description (optional)" else "Deskripsi (opsional)") },
                    singleLine = true,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedLabelColor = c.accent,
                        unfocusedLabelColor = c.soft,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { if (name.isNotBlank()) onSave(name.trim(), desc.trim()) },
                enabled = name.isNotBlank(),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Text(if (isEnglish) "Save" else "Simpan", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isEnglish) "Cancel" else "Batal", color = c.soft)
            }
        },
    )
}

/**
 * Dialog pemilih playlist untuk menambahkan 1 lagu ke playlist yang ada (atau membuat playlist baru).
 */
@Composable
fun AddToPlaylistDialog(
    track: PlayerTrack,
    playlists: List<PlaylistSummary>,
    onDismiss: () -> Unit,
    onSelectPlaylist: (String) -> Unit,
    onCreatePlaylist: (String, String) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    var showNew by remember { mutableStateOf(false) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.90f)
                .heightIn(max = 500.dp),
            shape = RoundedCornerShape(22.dp),
            color = c.surface,
            border = BorderStroke(1.dp, c.borderSolid),
            shadowElevation = 16.dp,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.PlaylistAdd,
                        contentDescription = null,
                        tint = c.accent,
                        modifier = Modifier.size(22.dp),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (isEn) "Add to Playlist" else "Tambah ke Playlist",
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        Text(
                            text = "${track.title} · ${track.artist}",
                            color = c.soft,
                            fontSize = 11.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    RoundIconButton(
                        icon = Icons.Rounded.Close,
                        contentDescription = str.closeDesc,
                        onClick = onDismiss,
                        size = 30.dp,
                    )
                }

                HorizontalDivider(color = c.border)

                if (playlists.isEmpty()) {
                    Text(
                        text = if (isEn) "You don't have any playlists yet." else "Anda belum memiliki playlist.",
                        color = c.soft,
                        fontSize = 12.5.sp,
                        modifier = Modifier.padding(vertical = 12.dp),
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.weight(1f, fill = false),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        items(playlists, key = { it.id }) { pl ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(c.base)
                                    .border(1.dp, c.border, RoundedCornerShape(12.dp))
                                    .clickable { onSelectPlaylist(pl.id) }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                    contentDescription = null,
                                    tint = c.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = pl.name,
                                        color = c.ink,
                                        fontSize = 13.5.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = str.songsCount(pl.trackCount.toInt()),
                                        color = c.soft,
                                        fontSize = 11.sp,
                                    )
                                }
                                Icon(
                                    imageVector = Icons.Rounded.Add,
                                    contentDescription = null,
                                    tint = c.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }
                }

                OutlinedButton(
                    onClick = { showNew = true },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(40.dp),
                    shape = RoundedCornerShape(12.dp),
                    border = BorderStroke(1.dp, c.accentBorder),
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = null, tint = c.accent, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        if (isEn) "Create new playlist" else "Buat playlist baru",
                        color = c.accent,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }
    }

    if (showNew) {
        CreatePlaylistDialog(
            isEnglish = isEn,
            onDismiss = { showNew = false },
            onCreate = { name, desc ->
                showNew = false
                onCreatePlaylist(name, desc)
            },
        )
    }
}
