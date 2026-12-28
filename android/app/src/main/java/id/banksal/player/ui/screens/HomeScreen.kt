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
