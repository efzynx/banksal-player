package id.banksal.player.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.automirrored.rounded.VolumeOff
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.AudioSnapshot
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatMs
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.AirwaveWaveformSeekbar
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.ChromaAccentTokens

@Composable
internal fun ChromaNowPlayingBody(
    modifier: Modifier = Modifier,
    chroma: ChromaAccentTokens,
    track: PlayerTrack?,
    coverPath: String?,
    snap: AudioSnapshot,
    qualityLabel: String,
    isBuffering: Boolean,
    displayFraction: Float,
    displayPosMs: Long,
    durationMs: Long,
    onSeekDragging: (Float) -> Unit,
    onSeekCommitted: () -> Unit,
    onTogglePlay: () -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onAddToPlaylist: (PlayerTrack) -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenQueue: () -> Unit,
    onOpenPipeline: () -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
    shuffleOn: Boolean = false,
    repeatMode: String = "off",
    muted: Boolean = false,
    volume: Float = 1f,
    onToggleShuffle: () -> Unit = {},
    onToggleRepeat: () -> Unit = {},
    onToggleMute: () -> Unit = {},
    onSetVolume: (Float) -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val canFav = track != null && !track.id.startsWith("local::")

    Column(
        modifier = modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Surface(
                modifier = Modifier
                    .widthIn(max = 310.dp)
                    .aspectRatio(1f)
                    .clickable(enabled = track != null) { track?.let(onInspectTrack) },
                shape = RoundedCornerShape(26.dp),
                color = chroma.deepActionBg,
                border = BorderStroke(1.dp, chroma.outlineColor),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    CoverThumb(
                        coverPath = coverPath,
                        size = 310.dp,
                        cornerRadius = 26.dp,
                        modifier = Modifier.fillMaxSize(),
                    )
                    if (isBuffering) {
                        Box(
                            modifier = Modifier
                                .size(52.dp)
                                .clip(CircleShape)
                                .background(Color.Black.copy(alpha = 0.52f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            CircularProgressIndicator(
                                color = chroma.pastelButton,
                                strokeWidth = 2.5.dp,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                    }
                }
            }
        }

        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = track?.title ?: (if (isEn) "Nothing playing" else "Belum ada lagu"),
                        color = c.ink,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = track?.let {
                            if (it.album.isNotBlank()) "${it.artist} · ${it.album}" else it.artist
                        } ?: "BANKSAL",
                        color = c.soft,
                        fontSize = 13.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (canFav) {
                    val isFav = track!!.favorite
                    Surface(
                        modifier = Modifier
                            .size(40.dp)
                            .clickable { onToggleFavorite(track) },
                        shape = CircleShape,
                        color = if (isFav) chroma.pastelButton.copy(alpha = 0.22f) else chroma.deepActionBg,
                        border = BorderStroke(1.dp, chroma.outlineColor),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = if (isFav) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                contentDescription = if (isEn) "Favorite" else "Favorit",
                                tint = if (isFav) chroma.pastelButton else c.ink,
                                modifier = Modifier.size(19.dp),
                            )
                        }
                    }
                }
                if (track != null && !track.id.startsWith("local::")) {
                    Surface(
                        modifier = Modifier
                            .size(40.dp)
                            .clickable { onAddToPlaylist(track) },
                        shape = CircleShape,
                        color = chroma.deepActionBg,
                        border = BorderStroke(1.dp, chroma.outlineColor),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.AutoMirrored.Rounded.PlaylistAdd,
                                contentDescription = if (isEn) "Add to playlist" else "Tambah ke playlist",
                                tint = c.ink,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Slider(
                    value = displayFraction,
                    onValueChange = onSeekDragging,
                    onValueChangeFinished = onSeekCommitted,
                    modifier = Modifier.fillMaxWidth(),
                    colors = SliderDefaults.colors(
                        thumbColor = chroma.pastelButton,
                        activeTrackColor = chroma.pastelButton,
                        inactiveTrackColor = chroma.outlineColor.copy(alpha = 0.34f),
                    ),
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = formatMs(displayPosMs),
                        color = c.soft,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = chroma.deepActionBg,
                        border = BorderStroke(1.dp, chroma.outlineColor),
                        modifier = Modifier.clickable(onClick = onOpenPipeline),
                    ) {
                        Text(
                            text = qualityLabel.ifBlank { track?.displayQualityLabel ?: "Lossless" },
                            color = chroma.pastelButton,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.ExtraBold,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 3.dp),
                            maxLines = 1,
                        )
                    }
                    Text(
                        text = formatMs(durationMs),
                        color = c.soft,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Surface(
                    modifier = Modifier
                        .size(width = 64.dp, height = 58.dp)
                        .clickable(onClick = onPrev),
                    shape = RoundedCornerShape(18.dp),
                    color = chroma.pastelButton.copy(alpha = 0.22f),
                    border = BorderStroke(1.dp, chroma.outlineColor),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Rounded.SkipPrevious,
                            contentDescription = if (isEn) "Previous" else "Sebelumnya",
                            tint = chroma.pastelButton,
                            modifier = Modifier.size(28.dp),
                        )
                    }
                }
                Surface(
                    modifier = Modifier
                        .weight(1f)
                        .height(62.dp)
                        .clickable(onClick = onTogglePlay),
                    shape = RoundedCornerShape(22.dp),
                    color = chroma.pastelButton,
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.35f)),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = if (snap.isPlaying) "Pause" else "Play",
                            tint = Color(0xFF0E1118),
                            modifier = Modifier.size(32.dp),
                        )
                    }
                }
                Surface(
                    modifier = Modifier
                        .size(width = 64.dp, height = 58.dp)
                        .clickable(onClick = onNext),
                    shape = RoundedCornerShape(18.dp),
                    color = chroma.pastelButton.copy(alpha = 0.22f),
                    border = BorderStroke(1.dp, chroma.outlineColor),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Rounded.SkipNext,
                            contentDescription = if (isEn) "Next" else "Berikutnya",
                            tint = chroma.pastelButton,
                            modifier = Modifier.size(28.dp),
                        )
                    }
                }
            }

            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(999.dp),
                color = chroma.deepActionBg.copy(alpha = 0.85f),
                border = BorderStroke(1.dp, chroma.outlineColor),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    ChromaActionPillItem(
                        icon = Icons.Rounded.Lyrics,
                        label = if (isEn) "Lyrics" else "Lirik",
                        onClick = onOpenLyrics,
                    )
                    ChromaActionPillItem(
                        icon = Icons.Rounded.Tune,
                        label = if (snap.bitPerfectActive) "Bit-Perfect" else "Output",
                        onClick = onOpenPipeline,
                    )
                    ChromaActionPillItem(
                        icon = Icons.AutoMirrored.Rounded.QueueMusic,
                        label = if (isEn) "Queue" else "Antrean",
                        onClick = onOpenQueue,
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Shuffle,
                    contentDescription = "Shuffle",
                    tint = if (shuffleOn) chroma.pastelButton else c.soft,
                    modifier = Modifier
                        .size(20.dp)
                        .clickable(onClick = onToggleShuffle),
                )
                Icon(
                    imageVector = if (repeatMode == "one") Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                    contentDescription = "Repeat",
                    tint = if (repeatMode != "off") chroma.pastelButton else c.soft,
                    modifier = Modifier
                        .size(20.dp)
                        .clickable(onClick = onToggleRepeat),
                )
                Icon(
                    imageVector = if (muted || volume <= 0.001f) {
                        Icons.AutoMirrored.Rounded.VolumeOff
                    } else {
                        Icons.AutoMirrored.Rounded.VolumeUp
                    },
                    contentDescription = "Volume",
                    tint = c.soft,
                    modifier = Modifier
                        .size(19.dp)
                        .clickable(onClick = onToggleMute),
                )
                Slider(
                    value = if (muted) 0f else volume.coerceIn(0f, 1f),
                    onValueChange = onSetVolume,
                    enabled = !snap.bitPerfectActive,
                    modifier = Modifier.weight(1f),
                    colors = SliderDefaults.colors(
                        thumbColor = chroma.pastelButton,
                        activeTrackColor = chroma.pastelButton,
                        inactiveTrackColor = chroma.outlineColor.copy(alpha = 0.34f),
                    ),
                )
            }
        }
    }
}

@Composable
private fun ChromaActionPillItem(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(999.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(icon, contentDescription = null, tint = c.ink, modifier = Modifier.size(16.dp))
        Text(text = label, color = c.ink, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
internal fun AirwaveNowPlayingBody(
    modifier: Modifier = Modifier,
    state: MainUiState,
    track: PlayerTrack?,
    coverPath: String?,
    snap: AudioSnapshot,
    isBuffering: Boolean,
    displayFraction: Float,
    displayPosMs: Long,
    durationMs: Long,
    onSeekDragging: (Float) -> Unit,
    onSeekCommitted: () -> Unit,
    onTogglePlay: () -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onToggleShuffle: () -> Unit,
    onToggleRepeat: () -> Unit,
    onSetVolume: (Float) -> Unit,
    onToggleMute: () -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenQueue: () -> Unit,
    onOpenPipeline: () -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit,
) {
    val c = BanksalTheme.colors
    val isEn = !BanksalTheme.strings.isIndonesian
    val queue = state.player.queue
    val idx = state.player.queueIndex
    val prevTrack = if (idx > 0 && idx - 1 < queue.size) queue[idx - 1] else null
    val nextTrack = if (idx >= 0 && idx + 1 < queue.size) queue[idx + 1] else null
    val repeatMode = state.player.repeatMode.ifBlank { if (state.player.repeatOn) "all" else "off" }

    Column(
        modifier = modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        // Peeking cover carousel matching the clean Airwave layout.
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center,
        ) {
            Box(
                modifier = Modifier
                    .width(42.dp)
                    .height(176.dp)
                    .alpha(if (prevTrack != null) 0.55f else 0.16f)
                    .clip(RoundedCornerShape(topEnd = 16.dp, bottomEnd = 16.dp))
                    .clickable(enabled = prevTrack != null, onClick = onPrev),
                contentAlignment = Alignment.CenterEnd,
            ) {
                CoverThumb(
                    coverPath = prevTrack?.let { state.coverPaths[it.coverHash] },
                    size = 176.dp,
                    cornerRadius = 16.dp,
                )
            }
            Spacer(Modifier.width(12.dp))
            Box(
                modifier = Modifier
                    .weight(1f)
                    .widthIn(max = 264.dp)
                    .aspectRatio(1f)
                    .shadow(18.dp, RoundedCornerShape(22.dp), ambientColor = c.accent.copy(alpha = 0.22f), spotColor = Color(0x28141824))
                    .clip(RoundedCornerShape(22.dp))
                    .background(c.surface)
                    .clickable(enabled = track != null) { track?.let(onInspectTrack) },
                contentAlignment = Alignment.Center,
            ) {
                CoverThumb(
                    coverPath = coverPath,
                    size = 264.dp,
                    cornerRadius = 22.dp,
                    modifier = Modifier.fillMaxSize(),
                )
                if (isBuffering) {
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .background(Color.White.copy(alpha = 0.85f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(
                            color = c.accent,
                            strokeWidth = 2.5.dp,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                }
            }
            Spacer(Modifier.width(12.dp))
            Box(
                modifier = Modifier
                    .width(42.dp)
                    .height(176.dp)
                    .alpha(if (nextTrack != null) 0.55f else 0.16f)
                    .clip(RoundedCornerShape(topStart = 16.dp, bottomStart = 16.dp))
                    .clickable(enabled = nextTrack != null, onClick = onNext),
                contentAlignment = Alignment.CenterStart,
            ) {
                CoverThumb(
                    coverPath = nextTrack?.let { state.coverPaths[it.coverHash] },
                    size = 176.dp,
                    cornerRadius = 16.dp,
                )
            }
        }

        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Text(
                    text = track?.title ?: (if (isEn) "Nothing playing" else "Belum ada lagu"),
                    color = c.ink,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
                Text(
                    text = track?.artist ?: "BANKSAL",
                    color = c.soft,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
            }

            Column(modifier = Modifier.fillMaxWidth()) {
                // Uses real amplitudes when available; falls back to clean linear slider for streams.
                AirwaveWaveformSeekbar(
                    progress = displayFraction,
                    amplitudes = null,
                    onSeekFraction = { frac ->
                        onSeekDragging(frac)
                        onSeekCommitted()
                    },
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(formatMs(displayPosMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.Medium)
                    Text(formatMs(durationMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.Medium)
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Shuffle,
                    contentDescription = "Shuffle",
                    tint = if (state.player.shuffleOn) c.accent else c.soft,
                    modifier = Modifier
                        .size(24.dp)
                        .clickable(onClick = onToggleShuffle),
                )
                Icon(
                    imageVector = Icons.Rounded.SkipPrevious,
                    contentDescription = if (isEn) "Previous" else "Sebelumnya",
                    tint = c.ink,
                    modifier = Modifier
                        .size(32.dp)
                        .clickable(onClick = onPrev),
                )
                Box(
                    modifier = Modifier
                        .size(66.dp)
                        .shadow(16.dp, CircleShape, ambientColor = c.accent.copy(alpha = 0.4f), spotColor = c.accent.copy(alpha = 0.45f))
                        .clip(CircleShape)
                        .background(c.accent)
                        .clickable(onClick = onTogglePlay),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = if (snap.isPlaying) "Pause" else "Play",
                        tint = Color.White,
                        modifier = Modifier.size(34.dp),
                    )
                }
                Icon(
                    imageVector = Icons.Rounded.SkipNext,
                    contentDescription = if (isEn) "Next" else "Berikutnya",
                    tint = c.ink,
                    modifier = Modifier
                        .size(32.dp)
                        .clickable(onClick = onNext),
                )
                Icon(
                    imageVector = if (repeatMode == "one") Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                    contentDescription = "Repeat",
                    tint = if (repeatMode != "off") c.accent else c.soft,
                    modifier = Modifier
                        .size(24.dp)
                        .clickable(onClick = onToggleRepeat),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = if (state.player.muted || state.player.volume <= 0.001f) {
                        Icons.AutoMirrored.Rounded.VolumeOff
                    } else {
                        Icons.AutoMirrored.Rounded.VolumeUp
                    },
                    contentDescription = "Volume",
                    tint = c.soft,
                    modifier = Modifier
                        .size(20.dp)
                        .clickable(onClick = onToggleMute),
                )
                Slider(
                    value = if (state.player.muted) 0f else state.player.volume.coerceIn(0f, 1f),
                    onValueChange = onSetVolume,
                    enabled = !snap.bitPerfectActive,
                    modifier = Modifier.weight(1f),
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.accent,
                        inactiveTrackColor = c.borderSolid,
                    ),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                Text(
                    text = if (isEn) "Lyrics" else "Lirik",
                    color = c.accent,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .clickable(onClick = onOpenLyrics)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                )
                Text(
                    text = if (snap.bitPerfectActive) "Bit-Perfect" else (if (isEn) "Output" else "Output"),
                    color = c.soft,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .clickable(onClick = onOpenPipeline)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                )
                Text(
                    text = if (isEn) "Queue" else "Antrean",
                    color = c.accent,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(999.dp))
                        .clickable(onClick = onOpenQueue)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                )
            }
        }
    }
}
