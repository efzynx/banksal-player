package id.banksal.player.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MoreHoriz
import androidx.compose.material.icons.rounded.WorkspacePremium
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import id.banksal.player.core.DownloadDenial
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatHzKhz
import id.banksal.player.core.formatMs
import id.banksal.player.ui.theme.BanksalTheme
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * Wadah baris lagu berbasis gestur geser kanan & kiri (khusus Android, tanpa tombol titik tiga):
 * - Geser Kanan: menampilkan 1 tombol **Aksi** yang membuka menu lengkap (Tambah ke Playlist,
 *   Favorit, Antrekan Berikutnya, Simpan/Hapus Offline, Inspeksi Metadata).
 * - Geser Kiri: menampilkan 1 tombol cepat (**Antrekan**, atau **Hapus** di layar Offline).
 */
@Composable
fun SwipeableTrackContainer(
    isLocal: Boolean,
    isFavorite: Boolean,
    isCached: Boolean,
    onInspect: () -> Unit,
    onEnqueueNext: () -> Unit,
    onToggleFavorite: (() -> Unit)? = null,
    onToggleOffline: (() -> Unit)? = null,
    onAddToPlaylist: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null,
    trackTitle: String = "",
    trackArtist: String = "",
    isOfflineRemoveOnly: Boolean = false,
    canDownload: Boolean = true,
    downloadDenial: DownloadDenial = if (canDownload) DownloadDenial.ALLOWED else DownloadDenial.TIER_UPGRADE_REQUIRED,
    content: @Composable () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()

    val hasFavAction = !isLocal && onToggleFavorite != null
    val hasOfflineAction = (!isLocal || isOfflineRemoveOnly) && onToggleOffline != null
    val hasPlaylistAction = !isLocal && onAddToPlaylist != null
    val revealWidthPx = with(density) { 78.dp.toPx() }

    val offsetX = remember { Animatable(0f) }
    var showActionsMenu by remember { mutableStateOf(false) }

    fun closeSwipe() {
        scope.launch {
            offsetX.animateTo(0f, spring(stiffness = Spring.StiffnessMediumLow))
        }
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .clip(RoundedCornerShape(15.dp)),
    ) {
        // Latar kiri (terbuka saat digeser ke KANAN -> 1 tombol "Aksi" membuka menu lengkap)
        if (offsetX.value > 2f) {
            Row(
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .fillMaxHeight()
                    .padding(end = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SwipeActionButton(
                    icon = Icons.Rounded.MoreHoriz,
                    label = if (isEn) "Actions" else "Aksi",
                    bg = c.accentSoft,
                    fg = c.accent,
                    onClick = {
                        closeSwipe()
                        showActionsMenu = true
                    },
                )
            }
        }

        // Latar kanan (terbuka saat digeser ke KIRI -> 1 tombol cepat Antrekan / Hapus)
        if (offsetX.value < -2f) {
            Row(
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .fillMaxHeight()
                    .padding(start = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (isOfflineRemoveOnly && hasOfflineAction) {
                    SwipeActionButton(
                        icon = Icons.Rounded.DeleteOutline,
                        label = if (isEn) "Remove" else "Hapus",
                        bg = c.errorBg,
                        fg = c.onError,
                        onClick = {
                            closeSwipe()
                            onToggleOffline?.invoke()
                        },
                    )
                } else {
                    SwipeActionButton(
                        icon = Icons.AutoMirrored.Rounded.QueueMusic,
                        label = str.swipePlayNextLabel,
                        bg = c.vaultSoft,
                        fg = c.vault,
                        onClick = {
                            closeSwipe()
                            onEnqueueNext()
                        },
                    )
                }
            }
        }

        // Konten utama baris lagu yang bisa digeser mulus ke kiri / kanan
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .offset { IntOffset(offsetX.value.roundToInt(), 0) }
                .pointerInput(revealWidthPx) {
                    detectHorizontalDragGestures(
                        onDragEnd = {
                            scope.launch {
                                val target = when {
                                    offsetX.value > revealWidthPx * 0.42f -> revealWidthPx
                                    offsetX.value < -revealWidthPx * 0.42f -> -revealWidthPx
                                    else -> 0f
                                }
                                offsetX.animateTo(target, spring(stiffness = Spring.StiffnessMediumLow))
                            }
                        },
                        onDragCancel = { closeSwipe() },
                        onHorizontalDrag = { _, dragAmount ->
                            scope.launch {
                                val next = (offsetX.value + dragAmount)
                                    .coerceIn(-revealWidthPx * 1.1f, revealWidthPx * 1.1f)
                                offsetX.snapTo(next)
                            }
                        },
                    )
                },
        ) {
            content()
        }
    }

    if (showActionsMenu) {
        TrackQuickActionsDialog(
            title = trackTitle,
            artist = trackArtist,
            isEnglish = isEn,
            isFavorite = isFavorite,
            isCached = isCached,
            canDownload = canDownload,
            downloadDenial = downloadDenial,
            isOfflineRemoveOnly = isOfflineRemoveOnly,
            hasPlaylistAction = hasPlaylistAction,
            hasFavAction = hasFavAction,
            hasOfflineAction = hasOfflineAction,
            hasRemoveFromPlaylistAction = onRemoveFromPlaylist != null,
            onDismiss = { showActionsMenu = false },
            onAddToPlaylist = {
                showActionsMenu = false
                onAddToPlaylist?.invoke()
            },
            onToggleFavorite = {
                showActionsMenu = false
                onToggleFavorite?.invoke()
            },
            onEnqueueNext = {
                showActionsMenu = false
                onEnqueueNext()
            },
            onToggleOffline = {
                showActionsMenu = false
                onToggleOffline?.invoke()
            },
            onRemoveFromPlaylist = {
                showActionsMenu = false
                onRemoveFromPlaylist?.invoke()
            },
            onInspect = {
                showActionsMenu = false
                onInspect()
            },
        )
    }
}

@Composable
private fun TrackQuickActionsDialog(
    title: String,
    artist: String,
    isEnglish: Boolean,
    isFavorite: Boolean,
    isCached: Boolean,
    canDownload: Boolean,
    downloadDenial: DownloadDenial,
    isOfflineRemoveOnly: Boolean,
    hasPlaylistAction: Boolean,
    hasFavAction: Boolean,
    hasOfflineAction: Boolean,
    hasRemoveFromPlaylistAction: Boolean,
    onDismiss: () -> Unit,
    onAddToPlaylist: () -> Unit,
    onToggleFavorite: () -> Unit,
    onEnqueueNext: () -> Unit,
    onToggleOffline: () -> Unit,
    onRemoveFromPlaylist: () -> Unit,
    onInspect: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    Dialog(
        onDismissRequest = onDismiss,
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
                            text = title.ifBlank { if (isEnglish) "Track Actions" else "Menu Lagu" },
                            color = c.ink,
                            fontSize = 14.5.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (artist.isNotBlank()) {
                            Text(
                                text = artist,
                                color = c.soft,
                                fontSize = 11.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    RoundIconButton(
                        icon = Icons.Rounded.Close,
                        contentDescription = if (isEnglish) "Close" else "Tutup",
                        onClick = onDismiss,
                        size = 30.dp,
                    )
                }

                HorizontalDivider(color = c.border)

                if (hasPlaylistAction) {
                    QuickActionMenuRow(
                        icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                        label = if (isEnglish) "Add to Playlist" else "Tambah ke Playlist",
                        tint = c.accent,
                        onClick = onAddToPlaylist,
                    )
                }
                if (hasFavAction) {
                    QuickActionMenuRow(
                        icon = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        label = if (isFavorite) {
                            if (isEnglish) "Remove from Favorites" else "Hapus dari Favorit"
                        } else {
                            if (isEnglish) "Add to Favorites" else "Tambah ke Favorit"
                        },
                        tint = if (isFavorite) c.accent else c.ink,
                        onClick = onToggleFavorite,
                    )
                }
                QuickActionMenuRow(
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    label = if (isEnglish) "Play Next (Queue)" else "Putar Berikutnya (Antrean)",
                    tint = c.ink,
                    onClick = onEnqueueNext,
                )
                if (hasOfflineAction) {
                    val removeMode = isOfflineRemoveOnly || isCached
                    val effectiveDenial = when {
                        removeMode -> DownloadDenial.ALLOWED
                        downloadDenial == DownloadDenial.ALLOWED && !canDownload -> DownloadDenial.TIER_UPGRADE_REQUIRED
                        else -> downloadDenial
                    }
                    QuickActionMenuRow(
                        icon = when {
                            isOfflineRemoveOnly -> Icons.Rounded.DeleteOutline
                            isCached -> Icons.Rounded.CheckCircle
                            effectiveDenial == DownloadDenial.OWNER_STREAM_ONLY -> Icons.Rounded.Lock
                            effectiveDenial == DownloadDenial.TIER_UPGRADE_REQUIRED -> Icons.Rounded.WorkspacePremium
                            else -> Icons.Rounded.Download
                        },
                        label = when {
                            removeMode -> if (isEnglish) "Remove Offline Copy" else "Hapus dari Offline"
                            effectiveDenial == DownloadDenial.OWNER_STREAM_ONLY -> str.dlOwnerStreamOnlyShort
                            effectiveDenial == DownloadDenial.TIER_UPGRADE_REQUIRED -> str.dlTierUpgradeShort
                            else -> if (isEnglish) "Save Offline (Music/banksal/)" else "Simpan Offline (Music/banksal/)"
                        },
                        tint = when {
                            isOfflineRemoveOnly -> c.error
                            effectiveDenial == DownloadDenial.OWNER_STREAM_ONLY -> c.placeholder
                            effectiveDenial == DownloadDenial.TIER_UPGRADE_REQUIRED -> c.accent
                            else -> c.vault
                        },
                        onClick = onToggleOffline,
                    )
                }
                if (hasRemoveFromPlaylistAction) {
                    QuickActionMenuRow(
                        icon = Icons.Rounded.DeleteOutline,
                        label = str.removeFromPlaylistDesc,
                        tint = c.error,
                        onClick = onRemoveFromPlaylist,
                    )
                }
                QuickActionMenuRow(
                    icon = Icons.Rounded.Info,
                    label = if (isEnglish) "Inspect Metadata" else "Inspeksi Metadata",
                    tint = c.soft,
                    onClick = onInspect,
                )
            }
        }
    }
}

@Composable
fun QuickActionMenuRow(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(c.base)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = label,
            color = c.ink,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun SwipeActionButton(
    icon: ImageVector,
    label: String,
    bg: Color,
    fg: Color,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(64.dp)
            .fillMaxHeight()
            .clip(RoundedCornerShape(13.dp))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 4.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Icon(imageVector = icon, contentDescription = label, tint = fg, modifier = Modifier.size(18.dp))
        Spacer(Modifier.height(2.dp))
        Text(
            text = label,
            color = fg,
            fontSize = 9.5.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Dialog Inspeksi Metadata Lengkap untuk setiap lagu (judul, artis, album, codec,
 * sample rate, bit depth, bitrate, ukuran berkas, cakupan, status lirik, & path lokal).
 */
@Composable
fun TrackMetadataDialog(
    track: PlayerTrack,
    coverPath: String?,
    localFilePath: String?,
    isCached: Boolean,
    canDownload: Boolean = true,
    isOwnVault: Boolean = false,
    ownUsername: String = "",
    onDismiss: () -> Unit,
    onEnqueueNext: () -> Unit,
    onToggleOffline: () -> Unit,
    onEditVaultMetadata: ((title: String, artist: String, album: String, albumArtist: String, trackNo: Int) -> Unit)? = null,
    onDeleteVaultTrack: (() -> Unit)? = null,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val isLocal = track.scope == "local" || track.id.startsWith("local::")
    val denial = track.downloadDenial(canDownload, isOwnVault)
    val canOffline = isCached || denial == DownloadDenial.ALLOWED || denial == DownloadDenial.LOCAL
    var showEditDialog by remember { mutableStateOf(false) }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    val resolvedPath = localFilePath?.takeIf { it.isNotBlank() }
        ?: track.id.removePrefix("local::").takeIf { track.id.startsWith("local::") }
    val bitrateKbps = when {
        track.bitrate > 0 -> "${(track.bitrate + 500) / 1000} kbps"
        track.sizeBytes > 0 && track.durationMs > 0 -> "${((track.sizeBytes * 8 * 1000) / track.durationMs + 500) / 1000} kbps"
        else -> "—"
    }
    val qualityLabel = track.displayQualityLabel
    val sampleSpec = buildString {
        if (track.bitDepth > 0) append("${track.bitDepth}-bit / ")
        append(if (track.sampleRate > 0) formatHzKhz(track.sampleRate) else "—")
    }
    val scopeLabel = when {
        isLocal -> str.scopeLocalFull
        track.isPublicVaultTrack -> str.scopePublicVaultFull
        track.scope == "personal" -> str.scopeVaultFull
        else -> str.scopeGlobalFull
    }
    val ownerLabel = when {
        track.ownerUsername.isNotBlank() -> track.ownerUsername.trim()
        isOwnVault && ownUsername.isNotBlank() -> ownUsername.trim()
        isLocal -> str.scopeLocalFull
        track.scope == "global" -> str.scopeGlobalFull
        else -> "—"
    }
    val trackDiscLabel = buildString {
        if (track.trackNo > 0) append("#${track.trackNo}")
        if (track.discNo > 0) {
            if (isNotEmpty()) append(" · ")
            append("Disc ${track.discNo}")
        }
    }.ifBlank { "—" }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.92f)
                .heightIn(max = 620.dp),
            shape = RoundedCornerShape(24.dp),
            color = c.surface,
            border = BorderStroke(1.dp, c.borderSolid),
            shadowElevation = 18.dp,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    CoverThumb(coverPath = coverPath, size = 52.dp, cornerRadius = 13.dp)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = str.inspectMetadataTitle,
                            color = c.accent,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        Text(
                            text = track.title.ifBlank { "—" },
                            color = c.ink,
                            fontSize = 15.5.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = track.artist.ifBlank { "—" },
                            color = c.soft,
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    RoundIconButton(
                        icon = Icons.Rounded.Close,
                        contentDescription = str.closeDesc,
                        onClick = onDismiss,
                        size = 32.dp,
                    )
                }

                HorizontalDivider(color = c.border)

                Column(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    PipelineSpecRow(str.metaAlbum, track.album.ifBlank { str.singleNoAlbumLabel })
                    if (track.albumArtist.isNotBlank() && track.albumArtist != track.artist) {
                        PipelineSpecRow(str.metaAlbumArtist, track.albumArtist)
                    }
                    PipelineSpecRow(str.metaTrackDisc, trackDiscLabel)
                    PipelineSpecRow(str.metaYear, if (track.year > 0) track.year.toString() else "—")
                    PipelineSpecRow(str.metaDuration, formatMs(track.durationMs))
                    HorizontalDivider(color = c.border)
                    PipelineSpecRow(str.metaQuality, qualityLabel, highlight = track.isHiRes)
                    PipelineSpecRow(
                        str.metaCodec,
                        listOf(track.codec.uppercase(), track.container.uppercase())
                            .filter { it.isNotBlank() }
                            .distinct()
                            .joinToString(" / ")
                            .ifBlank { "FLAC" },
                    )
                    PipelineSpecRow(str.metaSampleRate, sampleSpec, highlight = track.isHiRes)
                    PipelineSpecRow(str.metaBitrate, bitrateKbps)
                    PipelineSpecRow(
                        str.metaChannels,
                        if (track.channels > 0) "${track.channels} ch (${if (track.channels == 1) "Mono" else "Stereo"})" else "—",
                    )
                    PipelineSpecRow(str.metaFileSize, if (track.sizeBytes > 0) formatBytes(track.sizeBytes) else "—")
                    if (track.replayGainTrackDb != null || track.replayGainAlbumDb != null) {
                        val rgText = buildList {
                            track.replayGainTrackDb?.let { add("Track ${String.format(java.util.Locale.US, "%+.1f", it)} dB") }
                            track.replayGainAlbumDb?.let { add("Album ${String.format(java.util.Locale.US, "%+.1f", it)} dB") }
                        }.joinToString(" · ")
                        PipelineSpecRow("ReplayGain", rgText, highlight = true)
                    }
                    HorizontalDivider(color = c.border)
                    PipelineSpecRow(str.metaSource, scopeLabel, highlight = isLocal || track.scope == "personal")
                    PipelineSpecRow(str.ownerLabel, ownerLabel)
                    PipelineSpecRow(
                        str.metaLyrics,
                        when {
                            track.lyricsSynced -> str.metaLyricsSynced
                            track.hasLyrics -> str.metaLyricsAvailable
                            else -> str.metaLyricsAuto
                        },
                    )
                    if (!resolvedPath.isNullOrBlank()) {
                        PipelineSpecRow(str.metaLocalPath, resolvedPath, highlight = true)
                    }
                    if (track.isrc.isNotBlank()) {
                        PipelineSpecRow("ISRC", track.isrc)
                    }
                    PipelineSpecRow(str.metaTrackId, track.id)
                }

                HorizontalDivider(color = c.border)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = {
                            onEnqueueNext()
                            onDismiss()
                        },
                        modifier = Modifier
                            .weight(if (isLocal) 1f else 0.78f)
                            .height(40.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                        contentPadding = PaddingValues(horizontal = 10.dp),
                    ) {
                        Text(str.swipePlayNextLabel, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                    }
                    if (!isLocal) {
                        OutlinedButton(
                            onClick = {
                                onToggleOffline()
                                onDismiss()
                            },
                            modifier = Modifier
                                .weight(1.22f)
                                .height(40.dp),
                            shape = RoundedCornerShape(12.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp),
                            border = BorderStroke(
                                1.dp,
                                when {
                                    isCached -> c.vaultBorder
                                    denial == DownloadDenial.TIER_UPGRADE_REQUIRED -> c.accentBorder
                                    canOffline -> c.borderSolid
                                    else -> c.border
                                },
                            ),
                        ) {
                            Icon(
                                imageVector = when {
                                    isCached -> Icons.Rounded.CheckCircle
                                    denial == DownloadDenial.OWNER_STREAM_ONLY -> Icons.Rounded.Lock
                                    denial == DownloadDenial.TIER_UPGRADE_REQUIRED -> Icons.Rounded.WorkspacePremium
                                    else -> Icons.Rounded.Download
                                },
                                contentDescription = null,
                                tint = when {
                                    isCached -> c.vault
                                    denial == DownloadDenial.OWNER_STREAM_ONLY -> c.placeholder
                                    denial == DownloadDenial.TIER_UPGRADE_REQUIRED -> c.accent
                                    else -> c.ink
                                },
                                modifier = Modifier.size(14.dp),
                            )
                            Spacer(Modifier.width(5.dp))
                            Text(
                                text = when {
                                    isCached -> str.removeThisTrack
                                    denial == DownloadDenial.OWNER_STREAM_ONLY -> str.dlOwnerStreamOnlyShort
                                    denial == DownloadDenial.TIER_UPGRADE_REQUIRED -> str.dlTierUpgradeShort
                                    else -> str.saveOfflineDesc
                                },
                                color = when {
                                    isCached -> c.vault
                                    denial == DownloadDenial.OWNER_STREAM_ONLY -> c.placeholder
                                    denial == DownloadDenial.TIER_UPGRADE_REQUIRED -> c.accent
                                    else -> c.ink
                                },
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }

                if (isOwnVault && (onEditVaultMetadata != null || onDeleteVaultTrack != null)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (onEditVaultMetadata != null) {
                            OutlinedButton(
                                onClick = { showEditDialog = true },
                                modifier = Modifier
                                    .weight(1f)
                                    .height(38.dp),
                                shape = RoundedCornerShape(12.dp),
                                border = BorderStroke(1.dp, c.accentBorder),
                            ) {
                                Icon(Icons.Rounded.Edit, contentDescription = null, tint = c.accent, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    text = str.editMetadataBtn,
                                    color = c.accent,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                )
                            }
                        }
                        if (onDeleteVaultTrack != null) {
                            OutlinedButton(
                                onClick = { showDeleteConfirm = true },
                                modifier = Modifier
                                    .weight(1f)
                                    .height(38.dp),
                                shape = RoundedCornerShape(12.dp),
                                border = BorderStroke(1.dp, c.error.copy(alpha = 0.5f)),
                            ) {
                                Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = c.error, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    text = str.deleteVaultBtn,
                                    color = c.error,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (showEditDialog && onEditVaultMetadata != null) {
        VaultMetadataEditDialog(
            track = track,
            isEnglish = isEn,
            onDismiss = { showEditDialog = false },
            onSave = { ti, ar, al, aa, no ->
                showEditDialog = false
                onEditVaultMetadata(ti, ar, al, aa, no)
            },
        )
    }

    if (showDeleteConfirm && onDeleteVaultTrack != null) {
        AlertDialog(
            onDismissRequest = { showDeleteConfirm = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isEn) "Delete from Personal Vault?" else "Hapus dari Vault Pribadi?",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Text(
                    text = if (isEn) "\"${track.title}\" will be deleted from your Personal Vault and your quota will be recalculated."
                    else "\"${track.title}\" akan dihapus dari Personal Vault dan kuota penyimpanan Anda akan diperbarui.",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeleteConfirm = false
                        onDeleteVaultTrack()
                        onDismiss()
                    },
                ) {
                    Text(if (isEn) "Delete" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteConfirm = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }
}

@Composable
fun VaultMetadataEditDialog(
    track: PlayerTrack,
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onSave: (title: String, artist: String, album: String, albumArtist: String, trackNo: Int) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    var title by remember(track.id) { mutableStateOf(track.title) }
    var artist by remember(track.id) { mutableStateOf(track.artist) }
    var album by remember(track.id) { mutableStateOf(track.album) }
    var albumArtist by remember(track.id) { mutableStateOf(track.albumArtist) }
    var trackNoDraft by remember(track.id) { mutableStateOf(if (track.trackNo > 0) track.trackNo.toString() else "") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        title = {
            Text(
                text = if (isEnglish) "Edit Vault Metadata" else "Edit Metadata Vault",
                color = c.ink,
                fontWeight = FontWeight.ExtraBold,
                fontSize = 16.sp,
            )
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val fieldColors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = c.accent,
                    unfocusedBorderColor = c.borderSolid,
                    focusedTextColor = c.ink,
                    unfocusedTextColor = c.ink,
                )
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text(if (isEnglish) "Title" else "Judul") },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = artist,
                    onValueChange = { artist = it },
                    label = { Text(if (isEnglish) "Artist" else "Artis") },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = album,
                    onValueChange = { album = it },
                    label = { Text("Album") },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = albumArtist,
                    onValueChange = { albumArtist = it },
                    label = { Text(str.vaultAlbumArtistLabel) },
                    supportingText = { Text(str.vaultAlbumArtistHint, fontSize = 11.sp, color = c.soft) },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = trackNoDraft,
                    onValueChange = { trackNoDraft = it.filter { ch -> ch.isDigit() } },
                    label = { Text(if (isEnglish) "Track Number" else "Nomor Track") },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = {
                    val t = title.trim()
                    if (t.isNotEmpty()) {
                        onSave(
                            t,
                            artist.trim(),
                            album.trim(),
                            albumArtist.trim(),
                            trackNoDraft.toIntOrNull() ?: 0,
                        )
                    }
                },
            ) {
                Text(if (isEnglish) "Save" else "Simpan", color = c.accent, fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isEnglish) "Cancel" else "Batal", color = c.soft)
            }
        },
    )
}
