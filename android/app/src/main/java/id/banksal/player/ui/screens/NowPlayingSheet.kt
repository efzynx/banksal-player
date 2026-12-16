package id.banksal.player.ui.screens

import android.os.Build
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.automirrored.rounded.VolumeOff
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Bedtime
import androidx.compose.material.icons.rounded.BrightnessAuto
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.DownloadDone
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.Lyrics
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.AudioSnapshot
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatHzKhz
import id.banksal.player.core.formatMs
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.SleepTimerMode
import id.banksal.player.ui.components.AnimatedEqualizerBars
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.PipelineSpecRow
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.CoverColorExtractor
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

private enum class NowPlayingPanel { WHEEL, QUEUE, LYRICS }

@Composable
fun NowPlayingSheet(
    state: MainUiState,
    onClose: () -> Unit,
    onToggleTheme: () -> Unit,
    onOpenAudioSettings: () -> Unit,
    onOpenEqualizer: () -> Unit = {},
    onStartSleepMinutes: (Int) -> Unit = {},
    onStartSleepEndOfTrack: () -> Unit = {},
    onCancelSleepTimer: () -> Unit = {},
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onSeekMs: (Long) -> Unit,
    onSetVolume: (Float) -> Unit,
    onToggleMute: () -> Unit,
    onUnlockBitPerfectVolume: () -> Unit = {},
    onToggleShuffle: () -> Unit,
    onToggleRepeat: () -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onToggleCache: (PlayerTrack) -> Unit,
    onPlayQueueIndex: (Int) -> Unit,
    onRemoveQueueIndex: (Int) -> Unit = {},
    onMoveQueueItem: (Int, Int) -> Unit = { _, _ -> },
    onClearUpcomingQueue: () -> Unit = {},
    onSaveQueueAsPlaylist: (String) -> Unit = {},
    onSwitchLyricsSource: (String) -> Unit = {},
    onAdjustLyricsOffset: (Long) -> Unit = {},
    onResetLyricsOffset: () -> Unit = {},
    onInspectTrack: (PlayerTrack) -> Unit = {},
    onAddToPlaylist: (PlayerTrack) -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val player = state.player
    val track = player.currentTrack
    val snap = player.snapshot

    var panel by remember { mutableStateOf(NowPlayingPanel.WHEEL) }
    var utilityMode by remember { mutableStateOf(false) }
    var showPipelineModal by remember { mutableStateOf(false) }
    var showSleepModal by remember { mutableStateOf(false) }

    val durationMs = snap.durationMs.coerceAtLeast(track?.durationMs ?: 0L).coerceAtLeast(1L)
    val livePosMs = snap.positionMs.coerceIn(0L, durationMs)

    var isSeeking by remember { mutableStateOf(false) }
    var seekFraction by remember { mutableFloatStateOf(0f) }
    val displayFraction = if (isSeeking) seekFraction else (livePosMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    val displayPosMs = if (isSeeking) (seekFraction * durationMs).toLong() else livePosMs

    val coverPath = track?.let {
        state.coverPaths[it.coverHash] ?: player.currentCoverPath
    } ?: player.currentCoverPath

    val pillBg = when {
        snap.bitPerfectActive && player.isHires -> c.hiResBitPerfectBg
        snap.bitPerfectActive -> c.vaultSoft
        else -> c.base
    }
    val pillInk = when {
        snap.bitPerfectActive && player.isHires -> c.hiResBitPerfectInk
        snap.bitPerfectActive -> c.vault
        else -> c.soft
    }
    val pillBorder = when {
        snap.bitPerfectActive && player.isHires -> c.hiResBitPerfectInk.copy(alpha = 0.45f)
        snap.bitPerfectActive -> c.vaultBorder
        else -> c.border
    }
    val pillSummary = buildString {
        append(player.qualityLabel.ifBlank { "Lossless" })
        append(" · ")
        if (snap.bitPerfectActive) {
            append(if (snap.directExclusiveActive) "Bit-Perfect USB" else "Bit-Perfect")
        } else {
            append(snap.outputApi.ifBlank { "AAudio" })
        }
        if (snap.outputDevice.isNotBlank()) {
            append(" · ")
            append(snap.outputDevice)
        }
    }

    val auraTopColor = if (state.settings.depthAura) {
        if (snap.bitPerfectActive) c.vault.copy(alpha = 0.14f) else c.accent.copy(alpha = 0.12f)
    } else {
        Color.Transparent
    }
    val rawCoverColor by produceState(initialValue = c.accent, key1 = coverPath, key2 = state.settings.coverGlowEnabled) {
        value = if (state.settings.coverGlowEnabled && !coverPath.isNullOrBlank()) {
            CoverColorExtractor.extractDominantColor(coverPath, c.accent)
        } else {
            Color.Transparent
        }
    }
    val animatedCoverGlow by animateColorAsState(
        targetValue = if (state.settings.coverGlowEnabled) rawCoverColor else Color.Transparent,
        animationSpec = tween(durationMillis = if (state.settings.reduceMotion) 0 else 520),
        label = "coverGlowColor",
    )

    val showCoverGlow = state.settings.coverGlowEnabled && animatedCoverGlow.alpha > 0.01f

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .drawBehind {
                // 1. Gradasi atas mengikuti indikator kualitas / Bit-Perfect
                if (auraTopColor.alpha > 0.005f) {
                    drawRect(
                        brush = Brush.verticalGradient(
                            colorStops = arrayOf(
                                0.0f to auraTopColor,
                                0.34f to Color.Transparent,
                                1.0f to Color.Transparent,
                            ),
                        ),
                    )
                }
                // 2. Ambient Cover Glow yang menyebar lembut dari bawah sampul album
                if (showCoverGlow) {
                    val glowCenter = Offset(size.width * 0.5f, size.height * 0.44f)
                    val outerRadius = size.width * 0.96f
                    drawRect(
                        brush = Brush.radialGradient(
                            colorStops = arrayOf(
                                0.0f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.34f else 0.28f),
                                0.45f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.17f else 0.13f),
                                0.82f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.05f else 0.03f),
                                1.0f to Color.Transparent,
                            ),
                            center = glowCenter,
                            radius = outerRadius,
                        ),
                    )
                    val underCoverCenter = Offset(size.width * 0.5f, size.height * 0.50f)
                    drawRect(
                        brush = Brush.radialGradient(
                            colorStops = arrayOf(
                                0.0f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.24f else 0.20f),
                                0.65f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.07f else 0.05f),
                                1.0f to Color.Transparent,
                            ),
                            center = underCoverCenter,
                            radius = size.width * 0.62f,
                        ),
                    )
                }
            }
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 18.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            // ── Header bar ──────────────────────────────────────────────────
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                RoundIconButton(
                    icon = Icons.Rounded.KeyboardArrowDown,
                    contentDescription = "Tutup pemutar",
                    onClick = {
                        if (panel != NowPlayingPanel.WHEEL) {
                            panel = NowPlayingPanel.WHEEL
                        } else {
                            onClose()
                        }
                    },
                    size = 38.dp,
                )

                Surface(
                    modifier = Modifier
                        .weight(1f)
                        .height(36.dp)
                        .clickable { showPipelineModal = !showPipelineModal },
                    shape = RoundedCornerShape(18.dp),
                    color = pillBg,
                    border = BorderStroke(1.dp, pillBorder),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(horizontal = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(if (snap.bitPerfectActive) pillInk else c.placeholder),
                        )
                        Spacer(Modifier.width(7.dp))
                        Text(
                            text = pillSummary,
                            color = pillInk,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }

                // Sleep Timer button / countdown pill
                if (state.sleepTimerMode == SleepTimerMode.OFF) {
                    RoundIconButton(
                        icon = Icons.Rounded.Bedtime,
                        contentDescription = "Sleep Timer",
                        onClick = { showSleepModal = true },
                        size = 38.dp,
                    )
                } else {
                    val sleepLabel = when (state.sleepTimerMode) {
                        SleepTimerMode.END_OF_TRACK -> if (str.isIndonesian) "Akhir" else "End"
                        SleepTimerMode.COUNTDOWN -> {
                            val m = state.sleepTimerRemainingSecs / 60
                            val s = state.sleepTimerRemainingSecs % 60
                            String.format(java.util.Locale.US, "%d:%02d", m, s)
                        }
                        SleepTimerMode.OFF -> ""
                    }
                    Surface(
                        modifier = Modifier
                            .height(36.dp)
                            .clickable { showSleepModal = true },
                        shape = RoundedCornerShape(18.dp),
                        color = c.accentSoft,
                        border = BorderStroke(1.dp, c.accentBorder),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Bedtime,
                                contentDescription = "Sleep Timer",
                                tint = c.accent,
                                modifier = Modifier.size(15.dp),
                            )
                            Text(
                                text = sleepLabel,
                                color = c.accent,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                    }
                }

                RoundIconButton(
                    icon = when (state.settings.theme) {
                        "dark" -> Icons.Rounded.DarkMode
                        "light" -> Icons.Rounded.LightMode
                        else -> Icons.Rounded.BrightnessAuto
                    },
                    contentDescription = "Ganti tema",
                    onClick = onToggleTheme,
                    size = 38.dp,
                )
            }

            Spacer(Modifier.height(8.dp))

            // ── Body by Panel ───────────────────────────────────────────────
            when (panel) {
                NowPlayingPanel.WHEEL -> {
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.SpaceBetween,
                    ) {
                        // Cover Art + Subtle Glow Border
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth()
                                .padding(vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Surface(
                                modifier = Modifier
                                    .widthIn(max = 280.dp)
                                    .aspectRatio(1f, matchHeightConstraintsFirst = true)
                                    .clickable(enabled = track != null) { track?.let(onInspectTrack) },
                                shape = RoundedCornerShape(26.dp),
                                color = c.base,
                                border = BorderStroke(
                                    1.2.dp,
                                    if (showCoverGlow) {
                                        animatedCoverGlow.copy(alpha = 0.52f)
                                    } else {
                                        c.border
                                    },
                                ),
                                shadowElevation = 14.dp,
                            ) {
                                CoverThumb(
                                    coverPath = coverPath,
                                    size = 280.dp,
                                    cornerRadius = 26.dp,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            }
                        }

                        // Title & Artist (tap untuk inspeksi metadata lengkap)
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .clickable(enabled = track != null) { track?.let(onInspectTrack) }
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                text = track?.title?.ifBlank { str.noTrackYet } ?: str.noTrackYet,
                                color = c.ink,
                                fontSize = 20.sp,
                                fontWeight = FontWeight.ExtraBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center,
                            )
                            Text(
                                text = track?.artist?.ifBlank { str.pickTrackHint }
                                    ?: str.pickTrackHint,
                                color = c.soft,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                textAlign = TextAlign.Center,
                            )
                        }

                        Spacer(Modifier.height(6.dp))

                        // Seek Slider + Timestamps
                        Column(modifier = Modifier.fillMaxWidth()) {
                            Slider(
                                value = displayFraction,
                                onValueChange = {
                                    isSeeking = true
                                    seekFraction = it
                                },
                                onValueChangeFinished = {
                                    isSeeking = false
                                    onSeekMs((seekFraction * durationMs).toLong())
                                },
                                colors = SliderDefaults.colors(
                                    thumbColor = c.accent,
                                    activeTrackColor = c.vault,
                                    inactiveTrackColor = c.highest,
                                ),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(28.dp),
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(formatMs(displayPosMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                                Text(formatMs(durationMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }

                        // Volume Slider + Mute (dengan 1-tap unlock bila terkunci 0 dB untuk DAC tanpa knob)
                        val volumeLocked = snap.bitPerfectActive && !state.settings.bitPerfectAppVolume
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(top = 2.dp, bottom = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = if (player.muted || player.volume <= 0.001f) {
                                    Icons.AutoMirrored.Rounded.VolumeOff
                                } else {
                                    Icons.AutoMirrored.Rounded.VolumeUp
                                },
                                contentDescription = "Bisukan",
                                tint = if (volumeLocked) c.vault else c.soft,
                                modifier = Modifier
                                    .size(20.dp)
                                    .clickable {
                                        if (volumeLocked) onUnlockBitPerfectVolume() else onToggleMute()
                                    },
                            )
                            Slider(
                                value = if (volumeLocked) 1f else if (player.muted) 0f else player.volume,
                                onValueChange = { if (!volumeLocked) onSetVolume(it) },
                                enabled = !volumeLocked,
                                colors = SliderDefaults.colors(
                                    thumbColor = if (volumeLocked) c.vault else c.ink,
                                    activeTrackColor = if (volumeLocked) c.vault else c.accent,
                                    inactiveTrackColor = c.highest,
                                    disabledThumbColor = c.vault,
                                    disabledActiveTrackColor = c.vault.copy(alpha = 0.6f),
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(26.dp),
                            )
                            if (volumeLocked) {
                                Surface(
                                    shape = RoundedCornerShape(9.dp),
                                    color = c.vaultSoft,
                                    border = BorderStroke(1.dp, c.vaultBorder),
                                    modifier = Modifier.clickable(onClick = onUnlockBitPerfectVolume),
                                ) {
                                    Text(
                                        text = if (str.isIndonesian) "Buka" else "Unlock",
                                        color = c.vault,
                                        fontSize = 10.5.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                    )
                                }
                            } else {
                                Text(
                                    text = if (player.muted) {
                                        "0%"
                                    } else {
                                        "${(player.volume * 100f).roundToInt()}%"
                                    },
                                    color = c.soft,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.Bold,
                                    textAlign = TextAlign.End,
                                    modifier = Modifier.width(38.dp),
                                )
                            }
                        }

                        // Circular Click-Wheel Dial
                        ClickWheelDial(
                            isPlaying = snap.isPlaying,
                            isLoading = snap.isLoading,
                            utilityMode = utilityMode,
                            shuffleOn = player.shuffleOn,
                            repeatOn = player.repeatOn,
                            isFavorite = track?.favorite == true,
                            isCached = player.currentCached,
                            canFavoriteOrCache = track != null && !track.id.startsWith("local::"),
                            onToggleUtilityMode = { utilityMode = !utilityMode },
                            onTogglePlay = onTogglePlay,
                            onNext = onNext,
                            onPrev = onPrev,
                            onToggleShuffle = onToggleShuffle,
                            onToggleRepeat = onToggleRepeat,
                            onToggleFavorite = { track?.let(onToggleFavorite) },
                            onToggleCache = { track?.let(onToggleCache) },
                            onAddToPlaylist = { track?.let(onAddToPlaylist) },
                            onOpenLyrics = {
                                utilityMode = false
                                panel = NowPlayingPanel.LYRICS
                            },
                            onOpenQueue = {
                                utilityMode = false
                                panel = NowPlayingPanel.QUEUE
                            },
                        )

                        Spacer(Modifier.height(6.dp))
                    }
                }

                NowPlayingPanel.QUEUE -> {
                    QueuePanel(
                        modifier = Modifier.weight(1f),
                        state = state,
                        onPlayQueueIndex = onPlayQueueIndex,
                        onRemoveQueueIndex = onRemoveQueueIndex,
                        onMoveQueueItem = onMoveQueueItem,
                        onClearUpcomingQueue = onClearUpcomingQueue,
                        onSaveQueueAsPlaylist = onSaveQueueAsPlaylist,
                        onBackToWheel = { panel = NowPlayingPanel.WHEEL },
                        onSwitchToLyrics = { panel = NowPlayingPanel.LYRICS },
                        onTogglePlay = onTogglePlay,
                        onNext = onNext,
                        onPrev = onPrev,
                    )
                }

                NowPlayingPanel.LYRICS -> {
                    LyricsPanel(
                        modifier = Modifier.weight(1f),
                        state = state,
                        coverPath = coverPath,
                        posMs = displayPosMs,
                        durationMs = durationMs,
                        onSeekMs = onSeekMs,
                        onBackToWheel = { panel = NowPlayingPanel.WHEEL },
                        onSwitchToQueue = { panel = NowPlayingPanel.QUEUE },
                        onSwitchLyricsSource = onSwitchLyricsSource,
                        onAdjustLyricsOffset = onAdjustLyricsOffset,
                        onResetLyricsOffset = onResetLyricsOffset,
                        onTogglePlay = onTogglePlay,
                        onNext = onNext,
                        onPrev = onPrev,
                    )
                }
            }
        }

        // ── Audio Pipeline Overlay Modal (tidak menggeser layout!) ──────────
        AnimatedVisibility(
            visible = showPipelineModal,
            enter = fadeIn(tween(160)),
            exit = fadeOut(tween(140)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.56f))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) { showPipelineModal = false }
                    .padding(horizontal = 16.dp, vertical = 58.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                AudioPipelineModalCard(
                    qualityLabel = player.qualityLabel,
                    snapshot = snap,
                    onDismiss = { showPipelineModal = false },
                    onOpenAudioSettings = {
                        showPipelineModal = false
                        onOpenAudioSettings()
                    },
                    onOpenEqualizer = {
                        showPipelineModal = false
                        onOpenEqualizer()
                    },
                )
            }
        }

        // ── Sleep Timer Overlay Modal ────────────────────────────────────────
        AnimatedVisibility(
            visible = showSleepModal,
            enter = fadeIn(tween(160)),
            exit = fadeOut(tween(140)),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.56f))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) { showSleepModal = false }
                    .padding(horizontal = 20.dp, vertical = 68.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                SleepTimerModalCard(
                    mode = state.sleepTimerMode,
                    remainingSecs = state.sleepTimerRemainingSecs,
                    onSelectMinutes = { mins ->
                        onStartSleepMinutes(mins)
                        showSleepModal = false
                    },
                    onSelectEndOfTrack = {
                        onStartSleepEndOfTrack()
                        showSleepModal = false
                    },
                    onCancel = {
                        onCancelSleepTimer()
                        showSleepModal = false
                    },
                    onDismiss = { showSleepModal = false },
                )
            }
        }
    }
}

@Composable
private fun ClickWheelDial(
    isPlaying: Boolean,
    isLoading: Boolean,
    utilityMode: Boolean,
    shuffleOn: Boolean,
    repeatOn: Boolean,
    isFavorite: Boolean,
    isCached: Boolean,
    canFavoriteOrCache: Boolean,
    onToggleUtilityMode: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onToggleShuffle: () -> Unit,
    onToggleRepeat: () -> Unit,
    onToggleFavorite: () -> Unit,
    onToggleCache: () -> Unit,
    onAddToPlaylist: () -> Unit,
    onOpenLyrics: () -> Unit,
    onOpenQueue: () -> Unit,
) {
    val c = BanksalTheme.colors
    Surface(
        modifier = Modifier.size(216.dp),
        shape = CircleShape,
        color = c.surface,
        border = BorderStroke(1.dp, c.borderSolid),
        shadowElevation = 6.dp,
    ) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            if (!utilityMode) {
                // Default 4 transport controls
                WheelIconAction(
                    icon = Icons.Rounded.Shuffle,
                    contentDescription = "Acak",
                    active = shuffleOn,
                    onClick = onToggleShuffle,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 14.dp),
                )
                WheelIconAction(
                    icon = Icons.Rounded.SkipPrevious,
                    contentDescription = "Sebelumnya",
                    onClick = onPrev,
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .padding(start = 14.dp),
                )
                WheelIconAction(
                    icon = Icons.Rounded.SkipNext,
                    contentDescription = "Berikutnya",
                    onClick = onNext,
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .padding(end = 14.dp),
                )
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 12.dp)
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(c.primary)
                        .clickable(onClick = onTogglePlay),
                    contentAlignment = Alignment.Center,
                ) {
                    if (isLoading) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(20.dp),
                            color = c.onPrimary,
                            strokeWidth = 2.2.dp,
                        )
                    } else {
                        Icon(
                            imageVector = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = if (isPlaying) "Jeda" else "Putar",
                            tint = c.onPrimary,
                            modifier = Modifier.size(26.dp),
                        )
                    }
                }
            } else {
                // 6 Utility controls tersusun simetris heksagonal mengelilingi tombol tengah:
                // Atas: Repeat | Kanan-Atas: Lirik | Kanan-Bawah: Antrean
                // Bawah: Tambah ke Playlist | Kiri-Bawah: Offline | Kiri-Atas: Favorit
                val r = 74.0
                fun hexOffset(deg: Double): Modifier {
                    val rad = Math.toRadians(deg)
                    return Modifier.offset(x = (r * cos(rad)).dp, y = (r * sin(rad)).dp)
                }

                WheelIconAction(
                    icon = Icons.Rounded.Repeat,
                    contentDescription = "Ulangi",
                    active = repeatOn,
                    onClick = onToggleRepeat,
                    modifier = hexOffset(-90.0),
                )
                WheelIconAction(
                    icon = Icons.Rounded.Lyrics,
                    contentDescription = "Lirik",
                    onClick = onOpenLyrics,
                    modifier = hexOffset(-30.0),
                )
                WheelIconAction(
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    contentDescription = "Antrean",
                    onClick = onOpenQueue,
                    modifier = hexOffset(30.0),
                )
                WheelIconAction(
                    icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                    contentDescription = "Tambah ke Playlist",
                    enabled = canFavoriteOrCache,
                    onClick = onAddToPlaylist,
                    modifier = hexOffset(90.0),
                )
                WheelIconAction(
                    icon = if (isCached) Icons.Rounded.DownloadDone else Icons.Rounded.Download,
                    contentDescription = "Simpan offline",
                    active = isCached,
                    enabled = canFavoriteOrCache,
                    onClick = onToggleCache,
                    modifier = hexOffset(150.0),
                )
                WheelIconAction(
                    icon = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = "Favorit",
                    active = isFavorite,
                    enabled = canFavoriteOrCache,
                    onClick = onToggleFavorite,
                    modifier = hexOffset(-150.0),
                )
            }

            // Center toggle button
            Surface(
                modifier = Modifier
                    .size(66.dp)
                    .clickable(onClick = onToggleUtilityMode),
                shape = CircleShape,
                color = c.base,
                border = BorderStroke(
                    width = 1.2.dp,
                    color = if (utilityMode) c.accentBorder else c.borderSolid,
                ),
                shadowElevation = 3.dp,
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = if (utilityMode) Icons.Rounded.Close else Icons.Rounded.Tune,
                        contentDescription = if (utilityMode) "Kembali ke kontrol putar" else "Menu utilitas",
                        tint = if (utilityMode) c.accent else c.ink,
                        modifier = Modifier.size(26.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun WheelIconAction(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    active: Boolean = false,
    enabled: Boolean = true,
) {
    val c = BanksalTheme.colors
    Box(
        modifier = modifier
            .size(44.dp)
            .clip(CircleShape)
            .background(if (active) c.accentSoft else Color.Transparent)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = when {
                !enabled -> c.placeholder.copy(alpha = 0.45f)
                active -> c.accent
                else -> c.ink
            },
            modifier = Modifier.size(23.dp),
        )
    }
}

@Composable
private fun QueuePanel(
    modifier: Modifier,
    state: MainUiState,
    onPlayQueueIndex: (Int) -> Unit,
    onRemoveQueueIndex: (Int) -> Unit,
    onMoveQueueItem: (Int, Int) -> Unit,
    onClearUpcomingQueue: () -> Unit,
    onSaveQueueAsPlaylist: (String) -> Unit,
    onBackToWheel: () -> Unit,
    onSwitchToLyrics: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isId = str.isIndonesian
    val queue = state.player.queue
    val activeIdx = state.player.queueIndex
    var saveDialogOpen by remember { mutableStateOf(false) }
    var playlistNameDraft by remember { mutableStateOf("") }

    if (saveDialogOpen) {
        AlertDialog(
            onDismissRequest = { saveDialogOpen = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isId) "Simpan Antrean sebagai Playlist" else "Save Queue as Playlist",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                OutlinedTextField(
                    value = playlistNameDraft,
                    onValueChange = { playlistNameDraft = it },
                    label = { Text(if (isId) "Nama playlist" else "Playlist name") },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val nm = playlistNameDraft.trim()
                        if (nm.isNotEmpty()) {
                            onSaveQueueAsPlaylist(nm)
                            playlistNameDraft = ""
                            saveDialogOpen = false
                        }
                    },
                ) {
                    Text(if (isId) "Simpan" else "Save", color = c.accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { saveDialogOpen = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(str.playbackQueueTitle, color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold)
                Text(str.tracksInQueue(queue.size), color = c.soft, fontSize = 12.sp)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (queue.any { !it.id.startsWith("local::") }) {
                    RoundIconButton(
                        icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                        contentDescription = if (isId) "Simpan antrean ke playlist" else "Save queue as playlist",
                        onClick = { saveDialogOpen = true },
                        size = 34.dp,
                    )
                }
                if (queue.size > 1) {
                    RoundIconButton(
                        icon = Icons.Rounded.DeleteSweep,
                        contentDescription = if (isId) "Kosongkan antrean berikutnya" else "Clear upcoming queue",
                        onClick = onClearUpcomingQueue,
                        size = 34.dp,
                    )
                }
                RoundIconButton(
                    icon = Icons.Rounded.Lyrics,
                    contentDescription = str.lyricsTitle,
                    onClick = onSwitchToLyrics,
                    size = 34.dp,
                )
                RoundIconButton(
                    icon = Icons.Rounded.Close,
                    contentDescription = str.closeDesc,
                    onClick = onBackToWheel,
                    size = 34.dp,
                )
            }
        }

        if (queue.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Text(str.queueEmpty, color = c.soft, fontSize = 13.sp)
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                contentPadding = PaddingValues(bottom = 8.dp),
            ) {
                itemsIndexed(queue, key = { idx, t -> "${idx}_${t.id}" }) { idx, track ->
                    val isCurrent = idx == activeIdx
                    val isAnimating = isCurrent && state.player.snapshot.isPlaying && !state.settings.reduceMotion
                    BanksalCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onPlayQueueIndex(idx) },
                        radius = 14.dp,
                        borderColor = if (isCurrent) c.accent else c.border,
                        borderWidth = if (isCurrent) 1.6.dp else 1.dp,
                        backgroundColor = c.surface,
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 10.dp, vertical = 9.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            CoverThumb(
                                coverPath = state.coverPaths[track.coverHash],
                                size = 40.dp,
                                cornerRadius = 10.dp,
                                isPlayingOverlay = isCurrent,
                                isAnimating = isAnimating,
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = track.title,
                                    color = if (isCurrent) c.accent else c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = "${track.artist} · ${track.shortSpec}",
                                    color = c.soft,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (isCurrent) {
                                AnimatedEqualizerBars(
                                    isPlaying = isAnimating,
                                    color = c.accent,
                                    barWidth = 2.6.dp,
                                    maxHeight = 14.dp,
                                )
                            } else {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                                ) {
                                    if (idx > 0) {
                                        Box(
                                            modifier = Modifier
                                                .size(28.dp)
                                                .clip(CircleShape)
                                                .clickable { onMoveQueueItem(idx, idx - 1) },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(
                                                imageVector = Icons.Rounded.KeyboardArrowUp,
                                                contentDescription = if (isId) "Naikkan" else "Move up",
                                                tint = c.soft,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    }
                                    if (idx < queue.lastIndex) {
                                        Box(
                                            modifier = Modifier
                                                .size(28.dp)
                                                .clip(CircleShape)
                                                .clickable { onMoveQueueItem(idx, idx + 1) },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(
                                                imageVector = Icons.Rounded.KeyboardArrowDown,
                                                contentDescription = if (isId) "Turunkan" else "Move down",
                                                tint = c.soft,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    }
                                    Box(
                                        modifier = Modifier
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .clickable { onRemoveQueueIndex(idx) },
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Close,
                                            contentDescription = if (isId) "Hapus dari antrean" else "Remove from queue",
                                            tint = c.placeholder,
                                            modifier = Modifier.size(16.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        CompactTransportBar(
            isPlaying = state.player.snapshot.isPlaying,
            onPrev = onPrev,
            onTogglePlay = onTogglePlay,
            onNext = onNext,
        )
    }
}

@Composable
private fun LyricsPanel(
    modifier: Modifier,
    state: MainUiState,
    coverPath: String?,
    posMs: Long,
    durationMs: Long,
    onSeekMs: (Long) -> Unit,
    onBackToWheel: () -> Unit,
    onSwitchToQueue: () -> Unit,
    onSwitchLyricsSource: (String) -> Unit,
    onAdjustLyricsOffset: (Long) -> Unit,
    onResetLyricsOffset: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val track = state.player.currentTrack
    val lines = state.lyrics
    val plain = state.plainLyrics
    val offsetMs = state.lyricsOffsetMs
    val effectivePosMs = (posMs + offsetMs).coerceAtLeast(0L)

    val activeIdx = remember(lines, effectivePosMs) {
        if (lines.isEmpty()) -1
        else lines.indexOfLast { it.timeMs <= effectivePosMs + 160L }
    }
    val listState = rememberLazyListState()
    LaunchedEffect(activeIdx) {
        if (activeIdx >= 0 && !state.settings.reduceMotion) {
            listState.animateScrollToItem(index = (activeIdx - 2).coerceAtLeast(0))
        } else if (activeIdx >= 0) {
            listState.scrollToItem(index = (activeIdx - 2).coerceAtLeast(0))
        }
    }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // Mini Track Header
        var showSourcePicker by remember { mutableStateOf(false) }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            CoverThumb(coverPath = coverPath, size = 44.dp, cornerRadius = 11.dp)
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track?.title ?: str.lyricsTitle,
                    color = c.ink,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = track?.artist.orEmpty(),
                        color = c.soft,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    Surface(
                        shape = RoundedCornerShape(8.dp),
                        color = if (showSourcePicker) c.accentSoft else c.vaultSoft,
                        border = BorderStroke(1.dp, if (showSourcePicker) c.accentBorder else c.vaultBorder),
                        modifier = Modifier.clickable { showSourcePicker = !showSourcePicker },
                    ) {
                        Text(
                            text = (state.lyricsSource.ifBlank { "Auto" }) + " ▾",
                            color = if (showSourcePicker) c.accent else c.vault,
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                        )
                    }
                }
            }
            RoundIconButton(
                icon = Icons.AutoMirrored.Rounded.QueueMusic,
                contentDescription = "Buka antrean",
                onClick = onSwitchToQueue,
                size = 36.dp,
            )
            RoundIconButton(
                icon = Icons.Rounded.Close,
                contentDescription = "Kembali ke pemutar",
                onClick = onBackToWheel,
                size = 36.dp,
            )
        }

        AnimatedVisibility(visible = showSourcePicker) {
            val providers = listOf(
                "auto" to "Auto",
                "server" to "Server",
                "lrclib" to "LRCLIB",
                "lyricsplus" to "LyricsPlus",
                "betterlyrics" to "BetterLyrics",
                "kugou" to "KuGou",
                "lyricsovh" to "Lyrics.ovh",
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                providers.forEach { (id, label) ->
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = c.surface,
                        border = BorderStroke(1.dp, c.borderSolid),
                        modifier = Modifier.clickable {
                            showSourcePicker = false
                            onSwitchLyricsSource(id)
                        },
                    ) {
                        Text(
                            text = label,
                            color = c.ink,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        )
                    }
                }
            }
        }

        // Kontrol Offset Lirik Cepat (±0.2s) untuk lirik tersinkronisasi
        if (lines.isNotEmpty()) {
            val offsetSecLabel = String.format(java.util.Locale.US, "%+.1fs", offsetMs / 1000.0)
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = if (str.isIndonesian) "Offset:" else "Offset:",
                    color = c.soft,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Surface(
                    shape = RoundedCornerShape(9.dp),
                    color = c.surface,
                    border = BorderStroke(1.dp, c.borderSolid),
                    modifier = Modifier.clickable { onAdjustLyricsOffset(-200L) },
                ) {
                    Text(
                        text = "-0.2s",
                        color = c.ink,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                    )
                }
                Surface(
                    shape = RoundedCornerShape(9.dp),
                    color = if (offsetMs != 0L) c.accentSoft else c.lowest,
                    border = BorderStroke(1.dp, if (offsetMs != 0L) c.accentBorder else c.border),
                    modifier = Modifier.clickable(enabled = offsetMs != 0L) { onResetLyricsOffset() },
                ) {
                    Text(
                        text = if (offsetMs == 0L) "0.0s" else "$offsetSecLabel · Reset",
                        color = if (offsetMs != 0L) c.accent else c.soft,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                    )
                }
                Surface(
                    shape = RoundedCornerShape(9.dp),
                    color = c.surface,
                    border = BorderStroke(1.dp, c.borderSolid),
                    modifier = Modifier.clickable { onAdjustLyricsOffset(200L) },
                ) {
                    Text(
                        text = "+0.2s",
                        color = c.ink,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                    )
                }
            }
        }

        // Apple Music Style Synced Lyrics View
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .clip(RoundedCornerShape(20.dp))
                .background(c.surface.copy(alpha = 0.65f))
                .border(1.dp, c.border, RoundedCornerShape(20.dp)),
        ) {
            when {
                lines.isNotEmpty() -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 44.dp),
                        verticalArrangement = Arrangement.spacedBy(18.dp),
                    ) {
                        itemsIndexed(lines, key = { i, l -> "${i}_${l.timeMs}" }) { idx, line ->
                            val isActive = idx == activeIdx
                            val isPast = activeIdx >= 0 && idx < activeIdx
                            val distance = if (activeIdx >= 0) kotlin.math.abs(idx - activeIdx) else 0
                            val textColor by animateColorAsState(
                                targetValue = when {
                                    isActive -> c.ink
                                    isPast -> c.placeholder.copy(alpha = 0.48f)
                                    distance == 1 -> c.soft.copy(alpha = 0.80f)
                                    else -> c.soft.copy(alpha = 0.56f)
                                },
                                animationSpec = tween(220),
                                label = "lyricColor",
                            )
                            val blurMod = if (
                                !isActive &&
                                distance >= 2 &&
                                !state.settings.reduceMotion &&
                                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                            ) {
                                Modifier.blur(1.4.dp)
                            } else {
                                Modifier
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable { onSeekMs((line.timeMs - offsetMs).coerceAtLeast(0L)) }
                                    .then(blurMod)
                                    .padding(vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .width(4.dp)
                                        .height(if (isActive) 28.dp else 0.dp)
                                        .clip(RoundedCornerShape(2.dp))
                                        .background(c.accent),
                                )
                                Text(
                                    text = line.text.ifBlank { "♪" },
                                    color = textColor,
                                    fontSize = if (isActive) 22.sp else 17.5.sp,
                                    lineHeight = if (isActive) 30.sp else 24.sp,
                                    fontWeight = if (isActive) FontWeight.ExtraBold else FontWeight.SemiBold,
                                )
                            }
                        }
                    }
                }

                plain.isNotBlank() -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .padding(20.dp),
                    ) {
                        Text(
                            text = plain,
                            color = c.ink,
                            fontSize = 17.sp,
                            lineHeight = 27.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }

                state.lyricsLoading -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(28.dp),
                            color = c.accent,
                            strokeWidth = 2.5.dp,
                        )
                        Spacer(Modifier.height(12.dp))
                        Text(
                            text = str.lyricsSearching,
                            color = c.soft,
                            fontSize = 13.sp,
                            textAlign = TextAlign.Center,
                        )
                    }
                }

                else -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Lyrics,
                            contentDescription = null,
                            tint = c.placeholder,
                            modifier = Modifier.size(34.dp),
                        )
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = str.lyricsNotAvailable,
                            color = c.soft,
                            fontSize = 13.5.sp,
                            textAlign = TextAlign.Center,
                        )
                    }
                }
            }
        }

        // Compact Seek + Transport
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(formatMs(posMs), color = c.soft, fontSize = 11.sp)
                Text(formatMs(durationMs), color = c.soft, fontSize = 11.sp)
            }
            CompactTransportBar(
                isPlaying = state.player.snapshot.isPlaying,
                onPrev = onPrev,
                onTogglePlay = onTogglePlay,
                onNext = onNext,
            )
        }
    }
}

@Composable
private fun CompactTransportBar(
    isPlaying: Boolean,
    onPrev: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RoundIconButton(
            icon = Icons.Rounded.SkipPrevious,
            contentDescription = "Sebelumnya",
            onClick = onPrev,
            size = 42.dp,
        )
        Spacer(Modifier.width(20.dp))
        RoundIconButton(
            icon = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
            contentDescription = if (isPlaying) "Jeda" else "Putar",
            onClick = onTogglePlay,
            size = 52.dp,
            primary = true,
        )
        Spacer(Modifier.width(20.dp))
        RoundIconButton(
            icon = Icons.Rounded.SkipNext,
            contentDescription = "Berikutnya",
            onClick = onNext,
            size = 42.dp,
        )
    }
}

@Composable
fun AudioPipelineModalCard(
    qualityLabel: String,
    snapshot: AudioSnapshot,
    onDismiss: () -> Unit,
    onOpenAudioSettings: () -> Unit,
    onOpenEqualizer: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val modeLabel = when {
        snapshot.directExclusiveActive -> str.bitPerfectUsbDirect
        snapshot.bitPerfectActive -> str.bitPerfectExclusive
        else -> str.sharedMode
    }
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) {},
        radius = 22.dp,
        borderColor = if (snapshot.bitPerfectActive) c.vaultBorder else c.borderSolid,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "${qualityLabel.ifBlank { "Lossless" }} · $modeLabel",
                    color = if (snapshot.bitPerfectActive) c.vault else c.ink,
                    fontSize = 15.5.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Tutup",
                    tint = c.soft,
                    modifier = Modifier
                        .size(22.dp)
                        .clickable(onClick = onDismiss),
                )
            }

            if (snapshot.bitPerfectReason.isNotBlank()) {
                Text(
                    text = snapshot.bitPerfectReason,
                    color = c.soft,
                    fontSize = 11.5.sp,
                    lineHeight = 16.sp,
                )
            }

            HorizontalDivider(color = c.border)

            PipelineSpecRow(
                label = str.pipelineSource,
                value = "${snapshot.codecName} · ${snapshot.sourceBitDepth}-bit / ${formatHzKhz(snapshot.sampleRate)} · ${snapshot.channels}ch",
            )
            PipelineSpecRow(
                label = str.pipelineBitrate,
                value = if (snapshot.pcmDataRateKbps > 0) "${snapshot.pcmDataRateKbps} kbps (PCM Uncompressed)" else "—",
            )
            PipelineSpecRow(
                label = str.pipelineOutputHal,
                value = "${snapshot.outputApi} · ${snapshot.outputDevice.ifBlank { "Auto" }} · ${formatHzKhz(snapshot.outputSampleRate)} · ${snapshot.outputFormat}",
                highlight = snapshot.bitPerfectActive,
            )
            PipelineSpecRow(
                label = str.pipelineResampling,
                value = if (snapshot.resampling) {
                    str.pipelineActiveResampling(formatHzKhz(snapshot.sampleRate), formatHzKhz(snapshot.outputSampleRate))
                } else {
                    str.pipelineNoResampling(formatHzKhz(snapshot.outputSampleRate))
                },
                highlight = !snapshot.resampling && snapshot.outputSampleRate > 0,
            )
            PipelineSpecRow(
                label = str.pipelineOsMixer,
                value = snapshot.osMixerStatus,
                highlight = snapshot.bitPerfectActive,
            )
            PipelineSpecRow(
                label = str.pipelineVolume,
                value = snapshot.volumeStatus,
                highlight = snapshot.uacHwVolume,
            )
            PipelineSpecRow(
                label = "DSP Equalizer",
                value = snapshot.eqStatus.ifBlank { "Bypassed" },
                highlight = snapshot.bitPerfectActive,
            )
            PipelineSpecRow(
                label = "Gapless",
                value = if (snapshot.gaplessReady) {
                    if (str.isIndonesian) "Pre-Buffered (0 ms)" else "Pre-Buffered (0 ms)"
                } else {
                    "Standby"
                },
                highlight = snapshot.gaplessReady,
            )
            PipelineSpecRow(
                label = str.pipelineBuffer,
                value = "${snapshot.bufferMs} ms (${snapshot.bufferFrames} frames)",
            )

            Spacer(Modifier.height(2.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = onOpenAudioSettings,
                    modifier = Modifier
                        .weight(1f)
                        .height(44.dp),
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = c.base,
                        contentColor = c.ink,
                    ),
                    border = BorderStroke(1.dp, c.borderSolid),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = null,
                        tint = c.accent,
                        modifier = Modifier.size(17.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = if (str.isIndonesian) "Audio & DAC" else "Audio & DAC",
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
                }
                Button(
                    onClick = onOpenEqualizer,
                    modifier = Modifier
                        .weight(1f)
                        .height(44.dp),
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = c.base,
                        contentColor = c.ink,
                    ),
                    border = BorderStroke(1.dp, c.borderSolid),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Equalizer,
                        contentDescription = null,
                        tint = c.vault,
                        modifier = Modifier.size(17.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "Equalizer",
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@Composable
private fun SleepTimerModalCard(
    mode: SleepTimerMode,
    remainingSecs: Int,
    onSelectMinutes: (Int) -> Unit,
    onSelectEndOfTrack: () -> Unit,
    onCancel: () -> Unit,
    onDismiss: () -> Unit,
) {
    val c = BanksalTheme.colors
    val isId = BanksalTheme.strings.isIndonesian
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) {},
        radius = 22.dp,
        borderColor = if (mode != SleepTimerMode.OFF) c.accentBorder else c.borderSolid,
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
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Bedtime,
                        contentDescription = null,
                        tint = c.accent,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = "Sleep Timer",
                        color = c.ink,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Tutup",
                    tint = c.soft,
                    modifier = Modifier
                        .size(22.dp)
                        .clickable(onClick = onDismiss),
                )
            }

            val statusLine = when (mode) {
                SleepTimerMode.OFF -> if (isId) {
                    "Jeda otomatis dengan fade-out lembut 5 detik & lepas USB DAC."
                } else {
                    "Auto-pause with gentle 5s fade-out & release USB DAC."
                }
                SleepTimerMode.END_OF_TRACK -> if (isId) {
                    "Aktif · Pemutaran akan berhenti setelah lagu ini selesai."
                } else {
                    "Active · Playback will pause after the current track finishes."
                }
                SleepTimerMode.COUNTDOWN -> {
                    val m = remainingSecs / 60
                    val s = remainingSecs % 60
                    val t = String.format(java.util.Locale.US, "%02d:%02d", m, s)
                    if (isId) "Aktif · Sisa waktu $t sebelum fade-out & jeda." else "Active · $t remaining before fade-out & pause."
                }
            }
            Text(
                text = statusLine,
                color = if (mode != SleepTimerMode.OFF) c.accent else c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(15, 30, 45, 60).forEach { mins ->
                    val active = mode == SleepTimerMode.COUNTDOWN &&
                        remainingSecs in ((mins - 1) * 60 + 1)..(mins * 60)
                    PillChip(
                        label = "${mins} mnt",
                        active = active,
                        onClick = { onSelectMinutes(mins) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PillChip(
                    label = if (isId) "Akhir Lagu Ini" else "End of Track",
                    active = mode == SleepTimerMode.END_OF_TRACK,
                    onClick = onSelectEndOfTrack,
                    modifier = Modifier.weight(1f),
                )
                if (mode != SleepTimerMode.OFF) {
                    PillChip(
                        label = if (isId) "Matikan Timer" else "Turn Off",
                        active = false,
                        onClick = onCancel,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }
}
