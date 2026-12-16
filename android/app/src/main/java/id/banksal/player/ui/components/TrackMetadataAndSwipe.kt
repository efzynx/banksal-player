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
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatHzKhz
import id.banksal.player.core.formatMs
import id.banksal.player.ui.theme.BanksalTheme
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/**
 * Wadah baris lagu berbasis gestur geser kanan & kiri (khusus Android, menggantikan tombol titik tiga):
 * - Geser Kanan: menampilkan aksi cepat **Inspeksi Metadata** & **Favorit**
 * - Geser Kiri: menampilkan aksi cepat **Antrekan Berikutnya** & **Simpan/Hapus Offline**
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
    isOfflineRemoveOnly: Boolean = false,
    content: @Composable () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()

    val hasFavAction = !isLocal && onToggleFavorite != null
    val hasOfflineAction = (!isLocal || isOfflineRemoveOnly) && onToggleOffline != null
    val rightRevealWidthPx = with(density) { (if (hasFavAction) 136.dp else 72.dp).toPx() }
    val leftRevealWidthPx = with(density) { (if (hasOfflineAction) 136.dp else 72.dp).toPx() }

    val offsetX = remember { Animatable(0f) }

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
        // Latar kiri (terbuka saat digeser ke KANAN -> Inspeksi & Favorit)
        if (offsetX.value > 2f) {
            Row(
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .fillMaxHeight()
                    .padding(end = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SwipeActionButton(
                    icon = Icons.Rounded.Info,
                    label = str.swipeInspectLabel,
                    bg = c.accentSoft,
                    fg = c.accent,
                    onClick = {
                        closeSwipe()
                        onInspect()
                    },
                )
                if (hasFavAction) {
                    SwipeActionButton(
                        icon = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        label = str.swipeFavoriteLabel,
                        bg = if (isFavorite) c.accent else c.base,
                        fg = if (isFavorite) c.onPrimary else c.ink,
                        onClick = {
                            closeSwipe()
                            onToggleFavorite?.invoke()
                        },
                    )
                }
            }
        }

        // Latar kanan (terbuka saat digeser ke KIRI -> Antrekan & Offline)
        if (offsetX.value < -2f) {
            Row(
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .fillMaxHeight()
                    .padding(start = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SwipeActionButton(
                    icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                    label = str.swipePlayNextLabel,
                    bg = c.base,
                    fg = c.ink,
                    onClick = {
                        closeSwipe()
                        onEnqueueNext()
                    },
                )
                if (hasOfflineAction) {
                    val offlineIcon = when {
                        isOfflineRemoveOnly -> Icons.Rounded.DeleteOutline
                        isCached -> Icons.Rounded.CheckCircle
                        else -> Icons.Rounded.Download
                    }
                    SwipeActionButton(
                        icon = offlineIcon,
                        label = if (isOfflineRemoveOnly) (if (str.cancelBtn == "Cancel") "Remove" else "Hapus") else str.swipeOfflineLabel,
                        bg = if (isOfflineRemoveOnly) c.errorBg else if (isCached) c.vaultSoft else c.vault,
                        fg = if (isOfflineRemoveOnly) c.onError else if (isCached) c.vault else c.onPrimary,
                        onClick = {
                            closeSwipe()
                            onToggleOffline?.invoke()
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
                .pointerInput(rightRevealWidthPx, leftRevealWidthPx) {
                    detectHorizontalDragGestures(
                        onDragEnd = {
                            scope.launch {
                                val target = when {
                                    offsetX.value > rightRevealWidthPx * 0.42f -> rightRevealWidthPx
                                    offsetX.value < -leftRevealWidthPx * 0.42f -> -leftRevealWidthPx
                                    else -> 0f
                                }
                                offsetX.animateTo(target, spring(stiffness = Spring.StiffnessMediumLow))
                            }
                        },
                        onDragCancel = { closeSwipe() },
                        onHorizontalDrag = { _, dragAmount ->
                            scope.launch {
                                val next = (offsetX.value + dragAmount)
                                    .coerceIn(-leftRevealWidthPx * 1.08f, rightRevealWidthPx * 1.08f)
                                offsetX.snapTo(next)
                            }
                        },
                    )
                },
        ) {
            content()
        }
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
    onDismiss: () -> Unit,
    onEnqueueNext: () -> Unit,
    onToggleOffline: () -> Unit,
    onAddToPlaylist: (() -> Unit)? = null,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isLocal = track.scope == "local" || track.id.startsWith("local::")
    val resolvedPath = localFilePath?.takeIf { it.isNotBlank() }
        ?: track.id.removePrefix("local::").takeIf { track.id.startsWith("local::") }
    val bitrateKbps = when {
        track.bitrate > 0 -> "${(track.bitrate + 500) / 1000} kbps"
        track.sizeBytes > 0 && track.durationMs > 0 -> "${((track.sizeBytes * 8 * 1000) / track.durationMs + 500) / 1000} kbps"
        else -> "—"
    }
    val qualityLabel = when {
        track.isHiRes -> "Hi-Res Lossless"
        track.codec.lowercase() in setOf("flac", "alac", "wav", "aiff", "pcm", "") -> "Lossless"
        else -> track.codec.uppercase()
    }
    val sampleSpec = buildString {
        if (track.bitDepth > 0) append("${track.bitDepth}-bit / ")
        append(if (track.sampleRate > 0) formatHzKhz(track.sampleRate) else "—")
    }
    val scopeLabel = when {
        isLocal -> str.scopeLocalFull
        track.scope == "personal" -> str.scopeVaultFull
        else -> str.scopeGlobalFull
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
                    PipelineSpecRow(str.metaAlbum, track.album.ifBlank { "Single / Tanpa Album" })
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
                    HorizontalDivider(color = c.border)
                    PipelineSpecRow(str.metaSource, scopeLabel, highlight = isLocal || track.scope == "personal")
                    PipelineSpecRow(
                        str.metaLyrics,
                        when {
                            track.lyricsSynced -> "Tersinkron (LRC)"
                            track.hasLyrics -> "Tersedia"
                            else -> "Otomatis Online"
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
                            .weight(1f)
                            .height(40.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                    ) {
                        Text(str.swipePlayNextLabel, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                    if (!isLocal) {
                        if (onAddToPlaylist != null) {
                            OutlinedButton(
                                onClick = {
                                    onDismiss()
                                    onAddToPlaylist()
                                },
                                modifier = Modifier.height(40.dp),
                                shape = RoundedCornerShape(12.dp),
                                border = BorderStroke(1.dp, c.accentBorder),
                                contentPadding = PaddingValues(horizontal = 12.dp),
                            ) {
                                Text(
                                    text = "+ Playlist",
                                    color = c.accent,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                )
                            }
                        }
                        OutlinedButton(
                            onClick = {
                                onToggleOffline()
                                onDismiss()
                            },
                            modifier = Modifier
                                .weight(1f)
                                .height(40.dp),
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, if (isCached) c.vaultBorder else c.borderSolid),
                        ) {
                            Text(
                                text = if (isCached) str.removeThisTrack else str.saveOfflineDesc,
                                color = if (isCached) c.vault else c.ink,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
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
