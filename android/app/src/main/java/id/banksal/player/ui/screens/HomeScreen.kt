package id.banksal.player.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Cloud
import androidx.compose.material.icons.rounded.DownloadDone
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.HighQuality
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Usb
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatMs
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.HiResEmblemBadge
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.rememberChromaTokens

/**
 * Halaman Beranda (`HomeScreen`): seluruh kartu diisi data nyata dari server & penyimpanan lokal.
 * Bagian yang kosong otomatis disembunyikan (tanpa data dummy).
 */
@Composable
fun HomeScreen(
    state: MainUiState,
    bottomPadding: Dp,
    onOpenNowPlaying: () -> Unit,
    onTogglePlay: () -> Unit,
    onOpenFavorites: () -> Unit,
    onOpenOffline: () -> Unit,
    onOpenVault: () -> Unit,
    onOpenLocal: () -> Unit,
    onOpenPipelineSettings: () -> Unit,
    onOpenAlbum: (AlbumSummary) -> Unit,
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val player = state.player
    val curTrack = player.currentTrack
    val snap = player.snapshot
    val isActivelyPlaying = snap.isPlaying && !state.settings.reduceMotion

    val recentAlbums = remember(state.serverAlbums) {
        state.serverAlbums.take(12)
    }
    val topSongs = remember(state.profileStats.topSongs) {
        state.profileStats.topSongs.take(6)
    }
    val hiResHighlights = remember(state.serverTracks, state.localTracks) {
        (state.serverTracks + state.localTracks)
            .filter { it.isHiRes }
            .distinctBy { it.id }
            .take(8)
    }
    val vaultCount = remember(state.vaultTracks) {
        state.vaultTracks.size
    }

    if (BanksalTheme.isChroma) {
        ChromaHomeBody(
            state = state,
            bottomPadding = bottomPadding,
            recentAlbums = recentAlbums,
            onOpenFavorites = onOpenFavorites,
            onOpenOffline = onOpenOffline,
            onOpenVault = onOpenVault,
            onOpenLocal = onOpenLocal,
            onOpenAlbum = onOpenAlbum,
            onPlayTracks = onPlayTracks,
        )
        return
    }
    if (BanksalTheme.isAirwave) {
        AirwaveHomeBody(
            state = state,
            bottomPadding = bottomPadding,
            recentAlbums = recentAlbums,
            hiResHighlights = hiResHighlights,
            onOpenNowPlaying = onOpenNowPlaying,
            onTogglePlay = onTogglePlay,
            onOpenFavorites = onOpenFavorites,
            onOpenOffline = onOpenOffline,
            onOpenVault = onOpenVault,
            onOpenLocal = onOpenLocal,
            onOpenAlbum = onOpenAlbum,
            onPlayTracks = onPlayTracks,
        )
        return
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // ── Status Audio Output Ringkas (bila USB DAC / Bit-Perfect aktif) ──
        if (snap.bitPerfectActive || snap.directExclusiveActive) {
            item(key = "home_audio_pill") {
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = c.vaultSoft,
                    border = BorderStroke(1.dp, c.vaultBorder),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(onClick = onOpenPipelineSettings),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = if (snap.directExclusiveActive) Icons.Rounded.Usb else Icons.Rounded.GraphicEq,
                            contentDescription = null,
                            tint = c.vault,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(
                            text = buildString {
                                append(if (snap.directExclusiveActive) "Bit-Perfect USB DAC" else "Bit-Perfect")
                                if (snap.outputDevice.isNotBlank()) {
                                    append(" · ")
                                    append(snap.outputDevice)
                                }
                            },
                            color = c.vault,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = if (isEn) "Pipeline" else "Pipeline",
                            color = c.vault,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
        }

        // ── Lanjutkan Pemutaran ──────────────────────────────────────────────
        if (curTrack != null) {
            item(key = "home_continue") {
                BanksalCard(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(onClick = onOpenNowPlaying),
                    radius = 18.dp,
                    borderColor = if (snap.bitPerfectActive) c.vaultBorder else c.accentBorder,
                    borderWidth = 1.2.dp,
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        CoverThumb(
                            coverPath = state.coverPaths[curTrack.coverHash] ?: player.currentCoverPath,
                            size = 56.dp,
                            cornerRadius = 13.dp,
                            isPlayingOverlay = true,
                            isAnimating = isActivelyPlaying,
                        )
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = if (isEn) "CONTINUE LISTENING" else "LANJUTKAN PEMUTARAN",
                                color = if (snap.bitPerfectActive) c.vault else c.accent,
                                fontSize = 9.5.sp,
                                fontWeight = FontWeight.ExtraBold,
                                letterSpacing = 0.6.sp,
                            )
                            Text(
                                text = curTrack.title,
                                color = c.ink,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.ExtraBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = "${curTrack.artist} · ${curTrack.displayQualityLabel}",
                                color = c.soft,
                                fontSize = 11.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        RoundIconButton(
                            icon = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = if (snap.isPlaying) "Pause" else "Play",
                            onClick = onTogglePlay,
                            size = 42.dp,
                            primary = true,
                        )
                    }
                }
            }
        }

        // ── Akses Cepat Grid 2×2 ─────────────────────────────────────────────
        item(key = "home_quick_grid") {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    QuickAccessTile(
                        title = if (isEn) "Favorites" else "Favorit",
                        subtitle = str.songsCount(state.favoriteTracks.size),
                        icon = Icons.Rounded.Favorite,
                        accent = c.accent,
                        modifier = Modifier.weight(1f),
                        onClick = onOpenFavorites,
                    )
                    QuickAccessTile(
                        title = str.navOffline,
                        subtitle = str.savedTracksCount(state.offlineEntries.size),
                        icon = Icons.Rounded.DownloadDone,
                        accent = c.vault,
                        modifier = Modifier.weight(1f),
                        onClick = onOpenOffline,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    QuickAccessTile(
                        title = if (isEn) "Personal Vault" else "Vault Pribadi",
                        subtitle = str.songsCount(vaultCount),
                        icon = Icons.Rounded.Cloud,
                        accent = c.vault,
                        modifier = Modifier.weight(1f),
                        onClick = onOpenVault,
                    )
                    QuickAccessTile(
                        title = if (isEn) "Local Music" else "Musik Lokal",
                        subtitle = str.songsCount(state.localTracks.size),
                        icon = Icons.Rounded.Folder,
                        accent = c.accent,
                        modifier = Modifier.weight(1f),
                        onClick = onOpenLocal,
                    )
                }
            }
        }

        // ── Baru Ditambahkan (Carousel Album) ────────────────────────────────
        if (recentAlbums.isNotEmpty()) {
            item(key = "home_recent_albums") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    HomeSectionTitle(
                        title = if (isEn) "Recently Added Albums" else "Album Baru Ditambahkan",
                        subtitle = if (isEn) "${recentAlbums.size} albums" else "${recentAlbums.size} album",
                    )
                    LazyRow(
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(recentAlbums, key = { "${it.artist}|${it.album}|${it.scope}" }) { album ->
                            BanksalCard(
                                modifier = Modifier
                                    .width(136.dp)
                                    .clickable { onOpenAlbum(album) },
                                radius = 15.dp,
                            ) {
                                Column(
                                    modifier = Modifier.padding(8.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .aspectRatio(1f)
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(c.base),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        val cover = state.coverPaths[album.coverHash]
                                        if (cover != null) {
                                            CoverThumb(
                                                coverPath = cover,
                                                size = 120.dp,
                                                cornerRadius = 10.dp,
                                                modifier = Modifier.fillMaxSize(),
                                            )
                                        } else {
                                            Icon(
                                                imageVector = Icons.Rounded.Album,
                                                contentDescription = null,
                                                tint = c.placeholder,
                                                modifier = Modifier.size(34.dp),
                                            )
                                        }
                                    }
                                    Text(
                                        text = album.album,
                                        color = c.ink,
                                        fontSize = 12.5.sp,
                                        fontWeight = FontWeight.Bold,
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
                    }
                }
            }
        }

        // ── Sering Diputar (Statistik Nyata) ─────────────────────────────────
        if (topSongs.isNotEmpty()) {
            item(key = "home_top_songs") {
                val trackList = topSongs.map { it.track }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        HomeSectionTitle(
                            title = if (isEn) "Frequently Played" else "Sering Diputar",
                            subtitle = if (state.profileStats.historyCapped) {
                                if (isEn) "From last 200 plays" else "Dari 200 putaran terakhir"
                            } else {
                                if (isEn) "${state.profileStats.totalPlays} plays" else "${state.profileStats.totalPlays}x diputar"
                            },
                        )
                        RoundIconButton(
                            icon = Icons.Rounded.PlayArrow,
                            contentDescription = str.playAllDesc,
                            onClick = { onPlayTracks(trackList, 0) },
                            size = 32.dp,
                            primary = true,
                        )
                    }
                    topSongs.forEachIndexed { idx, stat ->
                        val t = stat.track
                        val isActive = curTrack?.id == t.id
                        BanksalCard(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onPlayTracks(trackList, idx) },
                            radius = 14.dp,
                            borderColor = if (isActive) c.accent else c.border,
                            borderWidth = if (isActive) 1.4.dp else 1.dp,
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                CoverThumb(
                                    coverPath = state.coverPaths[t.coverHash],
                                    size = 42.dp,
                                    cornerRadius = 10.dp,
                                    isPlayingOverlay = isActive,
                                    isAnimating = isActive && isActivelyPlaying,
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = t.title,
                                        color = if (isActive) c.accent else c.ink,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${t.artist} · ${t.displayQualityLabel}",
                                        color = c.soft,
                                        fontSize = 11.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Text(
                                    text = "${stat.plays}x",
                                    color = c.accent,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                        }
                    }
                }
            }
        }

        // ── Sorotan Hi-Res Lossless (Hanya Lossless Asli 24-bit / >48 kHz) ──
        if (hiResHighlights.isNotEmpty()) {
            item(key = "home_hires") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.HighQuality,
                            contentDescription = null,
                            tint = c.vault,
                            modifier = Modifier.size(18.dp),
                        )
                        HomeSectionTitle(
                            title = if (isEn) "Hi-Res Lossless Picks" else "Pilihan Hi-Res Lossless",
                            subtitle = if (isEn) "True 24-bit / >48 kHz" else "Asli 24-bit / >48 kHz",
                        )
                    }
                    LazyRow(
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(hiResHighlights, key = { it.id }) { track ->
                            val idx = hiResHighlights.indexOf(track).coerceAtLeast(0)
                            BanksalCard(
                                modifier = Modifier
                                    .width(196.dp)
                                    .clickable { onPlayTracks(hiResHighlights, idx) },
                                radius = 14.dp,
                                borderColor = c.vaultBorder.copy(alpha = 0.65f),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    CoverThumb(
                                        coverPath = state.coverPaths[track.coverHash],
                                        size = 44.dp,
                                        cornerRadius = 10.dp,
                                    )
                                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Text(
                                            text = track.title,
                                            color = c.ink,
                                            fontSize = 12.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = track.artist,
                                            color = c.soft,
                                            fontSize = 10.5.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            HiResEmblemBadge(
                                                label = "Hi-Res",
                                                compact = true,
                                                reduceMotion = state.settings.reduceMotion,
                                            )
                                            Text(
                                                text = "${track.shortSpec} · ${formatMs(track.durationMs)}",
                                                color = c.vault,
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                                maxLines = 1,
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
    }
}

@Composable
private fun HomeSectionTitle(
    title: String,
    subtitle: String = "",
) {
    val c = BanksalTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
        Text(
            text = title,
            color = c.ink,
            fontSize = 15.sp,
            fontWeight = FontWeight.ExtraBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (subtitle.isNotBlank()) {
            Text(
                text = subtitle,
                color = c.placeholder,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun QuickAccessTile(
    title: String,
    subtitle: String,
    icon: ImageVector,
    accent: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    BanksalCard(
        modifier = modifier.clickable(onClick = onClick),
        radius = 15.dp,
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
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(accent.copy(alpha = 0.14f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(18.dp),
                )
            }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                Text(
                    text = title,
                    color = c.ink,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    color = c.soft,
                    fontSize = 10.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun ChromaHomeBody(
    state: MainUiState,
    bottomPadding: Dp,
    recentAlbums: List<AlbumSummary>,
    onOpenFavorites: () -> Unit,
    onOpenOffline: () -> Unit,
    onOpenVault: () -> Unit,
    onOpenLocal: () -> Unit,
    onOpenAlbum: (AlbumSummary) -> Unit,
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
) {
    val c = BanksalTheme.colors
    val isEn = !BanksalTheme.strings.isIndonesian
    val curCover = state.player.currentTrack?.let { state.coverPaths[it.coverHash] ?: state.player.currentCoverPath }
        ?: state.player.currentCoverPath
    val chroma = rememberChromaTokens(curCover)
    val recentTracks = remember(state.serverTracks, state.localTracks) {
        (state.serverTracks + state.localTracks).distinctBy { it.id }.take(6)
    }

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    listOf(chroma.topGradient.copy(alpha = 0.44f), c.canvas, c.canvas),
                ),
            ),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "chroma_quick_actions") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(
                    Triple(if (isEn) "Favorites" else "Favorit", Icons.Rounded.Favorite, onOpenFavorites),
                    Triple(BanksalTheme.strings.navOffline, Icons.Rounded.DownloadDone, onOpenOffline),
                    Triple("Vault", Icons.Rounded.Cloud, onOpenVault),
                    Triple(if (isEn) "Local" else "Lokal", Icons.Rounded.Folder, onOpenLocal),
                ).forEach { (label, icon, action) ->
                    Surface(
                        modifier = Modifier
                            .weight(1f)
                            .clickable(onClick = action),
                        shape = RoundedCornerShape(14.dp),
                        color = chroma.deepActionBg.copy(alpha = 0.72f),
                        border = BorderStroke(1.dp, chroma.outlineColor),
                    ) {
                        Column(
                            modifier = Modifier.padding(vertical = 10.dp, horizontal = 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(icon, contentDescription = null, tint = chroma.pastelButton, modifier = Modifier.size(18.dp))
                            Text(label, color = c.ink, fontSize = 10.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
        }

        if (state.favoriteTracks.isNotEmpty()) {
            item(key = "chroma_favorites") {
                Surface(
                    shape = RoundedCornerShape(20.dp),
                    color = chroma.deepActionBg.copy(alpha = 0.42f),
                    border = BorderStroke(1.dp, chroma.outlineColor),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = if (isEn) "Favorites" else "Favorit",
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            items(state.favoriteTracks.take(10), key = { it.id }) { t ->
                                val idx = state.favoriteTracks.indexOf(t).coerceAtLeast(0)
                                Surface(
                                    modifier = Modifier
                                        .width(138.dp)
                                        .clickable { onPlayTracks(state.favoriteTracks, idx) },
                                    shape = RoundedCornerShape(16.dp),
                                    color = chroma.deepActionBg,
                                    border = BorderStroke(1.dp, chroma.outlineColor),
                                ) {
                                    Column(
                                        modifier = Modifier.padding(8.dp),
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        CoverThumb(
                                            coverPath = state.coverPaths[t.coverHash],
                                            size = 122.dp,
                                            cornerRadius = 12.dp,
                                            modifier = Modifier.fillMaxWidth().aspectRatio(0.92f),
                                        )
                                        Text(t.title, color = c.ink, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        Text(t.artist, color = c.soft, fontSize = 10.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if (recentTracks.isNotEmpty()) {
            item(key = "chroma_recent_grid") {
                Surface(
                    shape = RoundedCornerShape(20.dp),
                    color = chroma.deepActionBg.copy(alpha = 0.42f),
                    border = BorderStroke(1.dp, chroma.outlineColor),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = if (isEn) "Quick Picks" else "Pilihan Cepat",
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        recentTracks.chunked(3).forEach { rowItems ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                rowItems.forEach { t ->
                                    val idx = recentTracks.indexOf(t).coerceAtLeast(0)
                                    Column(
                                        modifier = Modifier
                                            .weight(1f)
                                            .clickable { onPlayTracks(recentTracks, idx) },
                                        verticalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        CoverThumb(
                                            coverPath = state.coverPaths[t.coverHash],
                                            size = 96.dp,
                                            cornerRadius = 10.dp,
                                            modifier = Modifier.fillMaxWidth().aspectRatio(1f),
                                        )
                                        Text(t.title, color = c.ink, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                }
                                repeat(3 - rowItems.size) {
                                    Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                    }
                }
            }
        }

        if (recentAlbums.isNotEmpty()) {
            item(key = "chroma_albums") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    HomeSectionTitle(title = if (isEn) "Albums" else "Album")
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        items(recentAlbums, key = { "${it.artist}|${it.album}|${it.scope}" }) { album ->
                            Surface(
                                modifier = Modifier
                                    .width(126.dp)
                                    .clickable { onOpenAlbum(album) },
                                shape = RoundedCornerShape(14.dp),
                                color = chroma.deepActionBg.copy(alpha = 0.65f),
                                border = BorderStroke(1.dp, chroma.outlineColor),
                            ) {
                                Column(modifier = Modifier.padding(7.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                                    CoverThumb(coverPath = state.coverPaths[album.coverHash], size = 112.dp, cornerRadius = 10.dp, modifier = Modifier.fillMaxWidth().aspectRatio(1f))
                                    Text(album.album, color = c.ink, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AirwaveHomeBody(
    state: MainUiState,
    bottomPadding: Dp,
    recentAlbums: List<AlbumSummary>,
    hiResHighlights: List<PlayerTrack>,
    onOpenNowPlaying: () -> Unit,
    onTogglePlay: () -> Unit,
    onOpenFavorites: () -> Unit,
    onOpenOffline: () -> Unit,
    onOpenVault: () -> Unit,
    onOpenLocal: () -> Unit,
    onOpenAlbum: (AlbumSummary) -> Unit,
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
) {
    val c = BanksalTheme.colors
    val isEn = !BanksalTheme.strings.isIndonesian
    val curTrack = state.player.currentTrack
    val heroTrack = curTrack ?: hiResHighlights.firstOrNull() ?: state.serverTracks.firstOrNull()
    val topSongs = state.profileStats.topSongs.take(6)

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 14.dp, bottom = bottomPadding),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(key = "airwave_header") {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = if (isEn) "Discover" else "Jelajah",
                    color = c.ink,
                    fontSize = 24.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item {
                        AirwaveFilterChip(if (isEn) "Favorites" else "Favorit", onOpenFavorites)
                    }
                    item {
                        AirwaveFilterChip(BanksalTheme.strings.navOffline, onOpenOffline)
                    }
                    item {
                        AirwaveFilterChip("Vault", onOpenVault)
                    }
                    item {
                        AirwaveFilterChip(if (isEn) "Local" else "Lokal", onOpenLocal)
                    }
                }
            }
        }

        if (heroTrack != null) {
            item(key = "airwave_hero") {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .shadow(14.dp, RoundedCornerShape(20.dp), ambientColor = c.accent.copy(alpha = 0.22f), spotColor = Color(0x1F141824))
                        .clip(RoundedCornerShape(20.dp))
                        .background(
                            Brush.linearGradient(
                                listOf(Color(0xFF1B75EC), Color(0xFF0E4FA8)),
                            ),
                        )
                        .clickable {
                            if (curTrack != null) {
                                onOpenNowPlaying()
                            } else {
                                onPlayTracks(listOf(heroTrack), 0)
                            }
                        }
                        .padding(16.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        CoverThumb(
                            coverPath = state.coverPaths[heroTrack.coverHash] ?: state.player.currentCoverPath,
                            size = 64.dp,
                            cornerRadius = 14.dp,
                        )
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Text(
                                text = if (curTrack != null) {
                                    if (isEn) "NOW PLAYING" else "SEDANG DIPUTAR"
                                } else if (isEn) {
                                    "FEATURED TRACK"
                                } else {
                                    "PILIHAN UTAMA"
                                },
                                color = Color.White.copy(alpha = 0.80f),
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                                letterSpacing = 0.6.sp,
                            )
                            Text(heroTrack.title, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.ExtraBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(heroTrack.artist, color = Color.White.copy(alpha = 0.86f), fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Box(
                            modifier = Modifier
                                .size(46.dp)
                                .shadow(8.dp, CircleShape, spotColor = Color.Black.copy(alpha = 0.25f))
                                .clip(CircleShape)
                                .background(Color.White)
                                .clickable {
                                    if (curTrack != null) onTogglePlay() else onPlayTracks(listOf(heroTrack), 0)
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = if (curTrack != null && state.player.snapshot.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                contentDescription = "Play",
                                tint = c.accent,
                                modifier = Modifier.size(24.dp),
                            )
                        }
                    }
                }
            }
        }

        if (recentAlbums.isNotEmpty()) {
            item(key = "airwave_albums") {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    HomeSectionTitle(title = if (isEn) "Recently Added" else "Baru Ditambahkan")
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(recentAlbums, key = { "${it.artist}|${it.album}|${it.scope}" }) { album ->
                            Column(
                                modifier = Modifier
                                    .width(136.dp)
                                    .clickable { onOpenAlbum(album) },
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .aspectRatio(1f)
                                        .shadow(10.dp, RoundedCornerShape(16.dp), spotColor = Color(0x18141824))
                                        .clip(RoundedCornerShape(16.dp))
                                        .background(c.surface),
                                ) {
                                    CoverThumb(
                                        coverPath = state.coverPaths[album.coverHash],
                                        size = 136.dp,
                                        cornerRadius = 16.dp,
                                        modifier = Modifier.fillMaxSize(),
                                    )
                                }
                                Text(album.album, color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(album.artist, color = c.soft, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }
            }
        }

        if (topSongs.isNotEmpty()) {
            item(key = "airwave_top") {
                val trackList = topSongs.map { it.track }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    HomeSectionTitle(title = if (isEn) "Frequently Played" else "Sering Diputar")
                    topSongs.forEachIndexed { idx, stat ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(14.dp))
                                .background(c.surface)
                                .clickable { onPlayTracks(trackList, idx) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            CoverThumb(coverPath = state.coverPaths[stat.track.coverHash], size = 44.dp, cornerRadius = 12.dp)
                            Column(modifier = Modifier.weight(1f)) {
                                Text(stat.track.title, color = c.ink, fontSize = 13.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text("${stat.track.artist} · ${formatMs(stat.track.durationMs)}", color = c.soft, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            Text("${stat.plays}x", color = c.accent, fontSize = 11.5.sp, fontWeight = FontWeight.ExtraBold)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AirwaveFilterChip(
    label: String,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    Surface(
        modifier = Modifier.clickable(onClick = onClick),
        shape = RoundedCornerShape(999.dp),
        color = c.surface,
        border = BorderStroke(1.dp, c.borderSolid),
        shadowElevation = 2.dp,
    ) {
        Text(
            text = label,
            color = c.ink,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp),
        )
    }
}
