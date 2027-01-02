package id.banksal.player.ui.screens

import android.content.res.Configuration
import android.os.Build
import android.os.SystemClock
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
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
import androidx.compose.material.icons.rounded.AvTimer
import androidx.compose.material.icons.rounded.BrightnessAuto
import androidx.compose.material.icons.rounded.Check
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
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import android.content.Intent
import androidx.compose.material.icons.rounded.Share
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import id.banksal.player.ui.buildTrackShareText
import id.banksal.player.ui.resumeIndicatorLabel
import id.banksal.player.ui.webShareTrackUrl
import id.banksal.player.ui.streamBufferLabel
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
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
import id.banksal.player.ui.theme.neuPrimary
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.HiResEmblemBadge
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.PipelineSpecRow
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.theme.AvailableColorSchemes
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.CoverColorExtractor
import id.banksal.player.ui.theme.rememberChromaTokens
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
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
    onUpdateColorScheme: (String) -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val player = state.player
    val track = player.currentTrack
    val context = LocalContext.current
    val shareTrackDescText = BanksalTheme.strings.shareTrackDesc
    val shareTrackFooterText = BanksalTheme.strings.shareTrackFooter
    val snap = player.snapshot

    var panel by remember { mutableStateOf(NowPlayingPanel.WHEEL) }
    var colorSchemeMenuOpen by remember { mutableStateOf(false) }
    var utilityMode by remember { mutableStateOf(false) }
    var showPipelineModal by remember { mutableStateOf(false) }
    var showSleepModal by remember { mutableStateOf(false) }
    var showOffsetModal by remember { mutableStateOf(false) }
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val config = LocalConfiguration.current
    val isLandscapeLayout = config.orientation == Configuration.ORIENTATION_LANDSCAPE || config.screenWidthDp >= 600

    // Gestur swipe-down untuk menutup NowPlayingSheet ke Mini Player tanpa konflik scroll inner panel
    var sheetDragY by remember { mutableFloatStateOf(0f) }
    val closeThresholdPx = with(density) { 88.dp.toPx() }
    val animatedSheetOffsetY by animateFloatAsState(
        targetValue = sheetDragY.coerceAtLeast(0f),
        animationSpec = if (sheetDragY == 0f) spring(stiffness = Spring.StiffnessMediumLow) else tween(0),
        label = "sheetDragY",
    )

    val durationMs = snap.durationMs.coerceAtLeast(track?.durationMs ?: 0L).coerceAtLeast(1L)
    val livePosMs = snap.positionMs.coerceIn(0L, durationMs)

    var isSeeking by remember { mutableStateOf(false) }
    var seekFraction by remember { mutableFloatStateOf(0f) }
    val displayFraction = if (isSeeking) seekFraction else (livePosMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    val displayPosMs = if (isSeeking) (seekFraction * durationMs).toLong() else livePosMs

    val coverPath = track?.let {
        state.coverPaths[it.coverHash] ?: player.currentCoverPath
    } ?: player.currentCoverPath
    val isBuffering = snap.isLoading ||
        (snap.isPlaying && snap.streamRangeSupported && snap.streamBufferedAheadMs in 0..500L)
    val canCacheCurrent = track != null && !track.id.startsWith("local::") &&
        (player.currentCached || track.isDownloadPermitted(state.userCanDownload, state.isOwnVaultTrack(track)))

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
        if (!player.isHires) {
            append(player.qualityLabel.ifBlank { "Lossless" })
            append(" · ")
        }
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
    val isChroma = BanksalTheme.isChroma
    val isAirwave = BanksalTheme.isAirwave
    val chromaTokens = if (isChroma) rememberChromaTokens(coverPath) else id.banksal.player.ui.theme.ChromaTheme.Default

    Box(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer {
                translationY = animatedSheetOffsetY
                val dismissProgress = (animatedSheetOffsetY / (closeThresholdPx * 3f)).coerceIn(0f, 0.25f)
                alpha = 1f - dismissProgress
            }
            .background(
                if (isChroma) {
                    Brush.verticalGradient(listOf(chromaTokens.topGradient, chromaTokens.bottomGradient))
                } else {
                    Brush.verticalGradient(listOf(c.canvas, c.canvas))
                },
            )
            .drawBehind {
                if (isChroma || isAirwave) return@drawBehind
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
                                0.0f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.52f else 0.38f),
                                0.42f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.28f else 0.20f),
                                0.78f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.09f else 0.06f),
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
                                0.0f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.38f else 0.30f),
                                0.62f to animatedCoverGlow.copy(alpha = if (c.isDark) 0.13f else 0.09f),
                                1.0f to Color.Transparent,
                            ),
                            center = underCoverCenter,
                            radius = size.width * 0.68f,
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
                .padding(horizontal = if (isLandscapeLayout) 20.dp else 18.dp, vertical = if (isLandscapeLayout) 6.dp else 10.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            // ── Header bar (swipe-down di area header untuk menutup pemutar) ──
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .pointerInput(Unit) {
                        detectVerticalDragGestures(
                            onVerticalDrag = { _, dragAmount ->
                                sheetDragY = (sheetDragY + dragAmount).coerceAtLeast(0f)
                            },
                            onDragEnd = {
                                if (sheetDragY >= closeThresholdPx) {
                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                    onClose()
                                }
                                sheetDragY = 0f
                            },
                            onDragCancel = { sheetDragY = 0f },
                        )
                    },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(if (isLandscapeLayout) 4.dp else 6.dp),
            ) {
                Box(
                    modifier = Modifier
                        .width(36.dp)
                        .height(3.5.dp)
                        .clip(CircleShape)
                        .background(c.borderSolid),
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    RoundIconButton(
                        icon = Icons.Rounded.KeyboardArrowDown,
                        contentDescription = if (str.isIndonesian) "Tutup pemutar" else "Close player",
                        onClick = {
                            if (!isLandscapeLayout && panel != NowPlayingPanel.WHEEL) {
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
                        if (player.isHires) {
                            HiResEmblemBadge(
                                label = "Hi-Res",
                                compact = true,
                                reduceMotion = state.settings.reduceMotion,
                            )
                            Spacer(Modifier.width(7.dp))
                        } else {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(if (snap.bitPerfectActive) pillInk else c.placeholder),
                            )
                            Spacer(Modifier.width(7.dp))
                        }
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

                if (track != null) {
                    RoundIconButton(
                        icon = Icons.Rounded.Share,
                        contentDescription = shareTrackDescText,
                        onClick = {
                            val shareLink = webShareTrackUrl(state.account?.serverUrl, track.id)
                            val shareText = buildTrackShareText(
                                title = track.title,
                                artist = track.artist,
                                album = track.album,
                                link = shareLink,
                                footer = shareTrackFooterText,
                            )
                            val send = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_TEXT, shareText)
                            }
                            context.startActivity(Intent.createChooser(send, null))
                        },
                        size = 38.dp,
                    )
                }
                Box {
                    RoundIconButton(
                        icon = when (state.settings.theme) {
                            "dark" -> Icons.Rounded.DarkMode
                            "light" -> Icons.Rounded.LightMode
                            else -> Icons.Rounded.BrightnessAuto
                        },
                        contentDescription = if (str.isIndonesian) {
                            "Ganti tema (tahan untuk skema warna)"
                        } else {
                            "Switch theme (hold for color scheme)"
                        },
                        onClick = onToggleTheme,
                        onLongClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            colorSchemeMenuOpen = true
                        },
                        size = 38.dp,
                    )
                    DropdownMenu(
                        expanded = colorSchemeMenuOpen,
                        onDismissRequest = { colorSchemeMenuOpen = false },
                        containerColor = c.surface,
                        shape = RoundedCornerShape(16.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Text(
                            text = if (str.isIndonesian) "SKEMA WARNA" else "COLOR SCHEME",
                            color = c.placeholder,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                        )
                        AvailableColorSchemes.forEach { scheme ->
                            val active = state.settings.colorScheme.equals(scheme.id, ignoreCase = true) ||
                                (state.settings.colorScheme.isBlank() && scheme.id == "amber")
                            val swatch = if (c.isDark) scheme.swatchDark else scheme.swatchLight
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = if (str.isIndonesian) scheme.labelId else scheme.labelEn,
                                        color = if (active) c.accent else c.ink,
                                        fontSize = 13.sp,
                                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                    )
                                },
                                leadingIcon = {
                                    Box(
                                        modifier = Modifier
                                            .size(18.dp)
                                            .clip(CircleShape)
                                            .background(swatch)
                                            .border(1.dp, c.borderSolid, CircleShape),
                                    )
                                },
                                trailingIcon = if (active) {
                                    {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(17.dp),
                                        )
                                    }
                                } else null,
                                onClick = {
                                    colorSchemeMenuOpen = false
                                    onUpdateColorScheme(scheme.id)
                                },
                            )
                        }
                    }
                }
                }
            }

            Spacer(Modifier.height(if (isLandscapeLayout) 6.dp else 8.dp))

            val handleSheetDragDelta: (Float) -> Unit = { dy ->
                sheetDragY = (sheetDragY + dy).coerceAtLeast(0f)
            }
            val handleSheetDragEnd = {
                if (sheetDragY >= closeThresholdPx) {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    onClose()
                }
                sheetDragY = 0f
            }

            if (isLandscapeLayout) {
                // ── Tata Letak Lanskap / Tablet 2-Kolom ─────────────────────
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(20.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Kolom Kiri: Cover Art (Swipe/Double-Tap) + Info Lagu + Seek & Volume
                    Column(
                        modifier = Modifier
                            .weight(0.46f)
                            .fillMaxHeight(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.SpaceBetween,
                    ) {
                        InteractiveCoverArtCard(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth()
                                .padding(vertical = 4.dp),
                            track = track,
                            coverPath = coverPath,
                            showCoverGlow = showCoverGlow,
                            animatedCoverGlow = animatedCoverGlow,
                            reduceMotion = state.settings.reduceMotion,
                            maxCardSize = 230.dp,
                            onInspectTrack = onInspectTrack,
                            onToggleFavorite = onToggleFavorite,
                            onNext = onNext,
                            onPrev = onPrev,
                            buffering = isBuffering,
                            onSheetVerticalDrag = handleSheetDragDelta,
                            onSheetVerticalEnd = handleSheetDragEnd,
                        )

                        TrackTitleAndSlidersBlock(
                            state = state,
                            track = track,
                            snap = snap,
                            player = player,
                            displayFraction = displayFraction,
                            displayPosMs = displayPosMs,
                            durationMs = durationMs,
                            compact = true,
                            onInspectTrack = onInspectTrack,
                            onSeekDragging = { frac ->
                                isSeeking = true
                                seekFraction = frac
                            },
                            onSeekCommitted = {
                                isSeeking = false
                                onSeekMs((seekFraction * durationMs).toLong())
                            },
                            onOpenSleepModal = { showSleepModal = true },
                            onUnlockBitPerfectVolume = onUnlockBitPerfectVolume,
                            onToggleMute = onToggleMute,
                            onSetVolume = onSetVolume,
                        )
                    }

                    // Kolom Kanan: Switcher Panel + Click-Wheel / Lirik / Antrean
                    Column(
                        modifier = Modifier
                            .weight(0.54f)
                            .fillMaxHeight(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        // Switcher Panel Ringkas Lanskap
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(34.dp)
                                .clip(RoundedCornerShape(11.dp))
                                .background(c.lowest)
                                .border(1.dp, c.border, RoundedCornerShape(11.dp))
                                .padding(3.dp),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            listOf(
                                NowPlayingPanel.WHEEL to (if (str.isIndonesian) "Pemutar" else "Wheel"),
                                NowPlayingPanel.LYRICS to str.lyricsTitle,
                                NowPlayingPanel.QUEUE to (if (str.isIndonesian) "Antrean" else "Queue"),
                            ).forEach { (p, label) ->
                                val selected = panel == p
                                Surface(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxSize()
                                        .clip(RoundedCornerShape(8.dp))
                                        .clickable {
                                            utilityMode = false
                                            panel = p
                                        },
                                    shape = RoundedCornerShape(8.dp),
                                    color = if (selected) c.surface else Color.Transparent,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .then(
                                                if (selected) {
                                                    Modifier.border(1.dp, c.accentBorder, RoundedCornerShape(8.dp))
                                                } else {
                                                    Modifier
                                                },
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

                        when (panel) {
                            NowPlayingPanel.WHEEL -> {
                                BoxWithConstraints(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxWidth(),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    val targetDial = minOf(216.dp, (maxHeight - 8.dp).coerceAtLeast(164.dp))
                                    ClickWheelDial(
                                        dialSize = targetDial,
                                        isPlaying = snap.isPlaying,
                                        isLoading = snap.isLoading,
                                        utilityMode = utilityMode,
                                        shuffleOn = player.shuffleOn,
                                        repeatMode = player.repeatMode.ifBlank { if (player.repeatOn) "all" else "off" },
                                        isFavorite = track?.favorite == true,
                                        isCached = player.currentCached,
                                        canFavoriteOrCache = track != null && !track.id.startsWith("local::"),
                                        canCache = canCacheCurrent,
                                        onToggleUtilityMode = { utilityMode = !utilityMode },
                                        onLongPressCenter = {
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            showSleepModal = true
                                        },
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
                                }
                            }

                            NowPlayingPanel.QUEUE -> {
                                QueuePanel(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxWidth(),
                                    state = state,
                                    onPlayQueueIndex = onPlayQueueIndex,
                                    onRemoveQueueIndex = onRemoveQueueIndex,
                                    onMoveQueueItem = onMoveQueueItem,
                                    onClearUpcomingQueue = onClearUpcomingQueue,
                                    onSaveQueueAsPlaylist = onSaveQueueAsPlaylist,
                                    onBackToWheel = { panel = NowPlayingPanel.WHEEL },
                                    onSwitchToLyrics = { panel = NowPlayingPanel.LYRICS },
                                    onToggleShuffle = onToggleShuffle,
                                    onOpenSleepTimer = { showSleepModal = true },
                                    onTogglePlay = onTogglePlay,
                                    onNext = onNext,
                                    onPrev = onPrev,
                                )
                            }

                            NowPlayingPanel.LYRICS -> {
                                LyricsPanel(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxWidth(),
                                    state = state,
                                    coverPath = coverPath,
                                    posMs = displayPosMs,
                                    durationMs = durationMs,
                                    onSeekMs = onSeekMs,
                                    onBackToWheel = { panel = NowPlayingPanel.WHEEL },
                                    onSwitchToQueue = { panel = NowPlayingPanel.QUEUE },
                                    onSwitchLyricsSource = onSwitchLyricsSource,
                                    onOpenOffsetModal = { showOffsetModal = true },
                                    onOpenSleepTimer = { showSleepModal = true },
                                    onTogglePlay = onTogglePlay,
                                    onNext = onNext,
                                    onPrev = onPrev,
                                )
                            }
                        }
                    }
                }
            } else {
                // ── Tata Letak Potret Standar / Chroma / Airwave ───────────
                when (panel) {
                    NowPlayingPanel.WHEEL -> {
                        if (isChroma) {
                            ChromaNowPlayingBody(
                                modifier = Modifier.weight(1f),
                                chroma = chromaTokens,
                                track = track,
                                coverPath = coverPath,
                                snap = snap,
                                qualityLabel = player.qualityLabel,
                                isBuffering = isBuffering,
                                displayFraction = displayFraction,
                                displayPosMs = displayPosMs,
                                durationMs = durationMs,
                                onSeekDragging = { frac ->
                                    isSeeking = true
                                    seekFraction = frac
                                },
                                onSeekCommitted = {
                                    isSeeking = false
                                    onSeekMs((seekFraction * durationMs).toLong())
                                },
                                onTogglePlay = onTogglePlay,
                                onPrev = onPrev,
                                onNext = onNext,
                                onToggleFavorite = onToggleFavorite,
                                onAddToPlaylist = onAddToPlaylist,
                                onOpenLyrics = { panel = NowPlayingPanel.LYRICS },
                                onOpenQueue = { panel = NowPlayingPanel.QUEUE },
                                onOpenPipeline = { showPipelineModal = true },
                                onInspectTrack = onInspectTrack,
                                shuffleOn = player.shuffleOn,
                                repeatMode = player.repeatMode.ifBlank { if (player.repeatOn) "all" else "off" },
                                muted = player.muted,
                                volume = player.volume,
                                onToggleShuffle = onToggleShuffle,
                                onToggleRepeat = onToggleRepeat,
                                onToggleMute = onToggleMute,
                                onSetVolume = onSetVolume,
                            )
                        } else if (isAirwave) {
                            AirwaveNowPlayingBody(
                                modifier = Modifier.weight(1f),
                                state = state,
                                track = track,
                                coverPath = coverPath,
                                snap = snap,
                                isBuffering = isBuffering,
                                displayFraction = displayFraction,
                                displayPosMs = displayPosMs,
                                durationMs = durationMs,
                                onSeekDragging = { frac ->
                                    isSeeking = true
                                    seekFraction = frac
                                },
                                onSeekCommitted = {
                                    isSeeking = false
                                    onSeekMs((seekFraction * durationMs).toLong())
                                },
                                onTogglePlay = onTogglePlay,
                                onPrev = onPrev,
                                onNext = onNext,
                                onToggleShuffle = onToggleShuffle,
                                onToggleRepeat = onToggleRepeat,
                                onSetVolume = onSetVolume,
                                onToggleMute = onToggleMute,
                                onOpenLyrics = { panel = NowPlayingPanel.LYRICS },
                                onOpenQueue = { panel = NowPlayingPanel.QUEUE },
                                onOpenPipeline = { showPipelineModal = true },
                                onInspectTrack = onInspectTrack,
                            )
                        } else {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.SpaceBetween,
                        ) {
                            InteractiveCoverArtCard(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxWidth()
                                    .padding(vertical = 8.dp),
                                track = track,
                                coverPath = coverPath,
                                showCoverGlow = showCoverGlow,
                                animatedCoverGlow = animatedCoverGlow,
                                reduceMotion = state.settings.reduceMotion,
                                maxCardSize = 280.dp,
                                onInspectTrack = onInspectTrack,
                                onToggleFavorite = onToggleFavorite,
                                onNext = onNext,
                                onPrev = onPrev,
                                buffering = isBuffering,
                                onSheetVerticalDrag = handleSheetDragDelta,
                                onSheetVerticalEnd = handleSheetDragEnd,
                            )

                            TrackTitleAndSlidersBlock(
                                state = state,
                                track = track,
                                snap = snap,
                                player = player,
                                displayFraction = displayFraction,
                                displayPosMs = displayPosMs,
                                durationMs = durationMs,
                                compact = false,
                                onInspectTrack = onInspectTrack,
                                onSeekDragging = { frac ->
                                    isSeeking = true
                                    seekFraction = frac
                                },
                                onSeekCommitted = {
                                    isSeeking = false
                                    onSeekMs((seekFraction * durationMs).toLong())
                                },
                                onOpenSleepModal = { showSleepModal = true },
                                onUnlockBitPerfectVolume = onUnlockBitPerfectVolume,
                                onToggleMute = onToggleMute,
                                onSetVolume = onSetVolume,
                            )

                            // Circular Click-Wheel Dial
                            ClickWheelDial(
                                isPlaying = snap.isPlaying,
                                isLoading = snap.isLoading,
                                utilityMode = utilityMode,
                                shuffleOn = player.shuffleOn,
                                repeatMode = player.repeatMode.ifBlank { if (player.repeatOn) "all" else "off" },
                                isFavorite = track?.favorite == true,
                                isCached = player.currentCached,
                                canFavoriteOrCache = track != null && !track.id.startsWith("local::"),
                                canCache = canCacheCurrent,
                                onToggleUtilityMode = { utilityMode = !utilityMode },
                                onLongPressCenter = {
                                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                    showSleepModal = true
                                },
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
                            onToggleShuffle = onToggleShuffle,
                            onOpenSleepTimer = { showSleepModal = true },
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
                            onOpenOffsetModal = { showOffsetModal = true },
                            onOpenSleepTimer = { showSleepModal = true },
                            onTogglePlay = onTogglePlay,
                            onNext = onNext,
                            onPrev = onPrev,
                        )
                    }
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
                    sleepMode = state.sleepTimerMode,
                    sleepRemainingSecs = state.sleepTimerRemainingSecs,
                    onDismiss = { showPipelineModal = false },
                    onOpenAudioSettings = {
                        showPipelineModal = false
                        onOpenAudioSettings()
                    },
                    onOpenEqualizer = {
                        showPipelineModal = false
                        onOpenEqualizer()
                    },
                    onOpenSleepTimer = {
                        showPipelineModal = false
                        showSleepModal = true
                    },
                )
            }
        }

        // ── Lyrics Timing Offset Overlay Modal ───────────────────────────────
        AnimatedVisibility(
            visible = showOffsetModal,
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
                    ) { showOffsetModal = false }
                    .padding(horizontal = 20.dp, vertical = 72.dp),
                contentAlignment = Alignment.BottomCenter,
            ) {
                LyricsOffsetModalCard(
                    offsetMs = state.lyricsOffsetMs,
                    onAdjust = onAdjustLyricsOffset,
                    onReset = onResetLyricsOffset,
                    onDismiss = { showOffsetModal = false },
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
private fun InteractiveCoverArtCard(
    modifier: Modifier,
    track: PlayerTrack?,
    coverPath: String?,
    showCoverGlow: Boolean,
    animatedCoverGlow: Color,
    reduceMotion: Boolean,
    maxCardSize: Dp,
    onInspectTrack: (PlayerTrack) -> Unit,
    onToggleFavorite: (PlayerTrack) -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    buffering: Boolean = false,
    onSheetVerticalDrag: (Float) -> Unit,
    onSheetVerticalEnd: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val swipeSkipThresholdPx = with(density) { 68.dp.toPx() }

    var coverDragX by remember(track?.id) { mutableFloatStateOf(0f) }
    var dragAxis by remember(track?.id) { mutableIntStateOf(0) } // 0=undecided, 1=horizontal, 2=vertical
    val animCoverX by animateFloatAsState(
        targetValue = coverDragX,
        animationSpec = if (coverDragX == 0f) spring(stiffness = Spring.StiffnessMediumLow) else tween(0),
        label = "coverSwipeX",
    )

    var heartBurstToken by remember { mutableIntStateOf(0) }
    var showHeartBurst by remember { mutableStateOf(false) }
    var burstIsFavorited by remember { mutableStateOf(true) }
    LaunchedEffect(heartBurstToken) {
        if (heartBurstToken > 0) {
            showHeartBurst = true
            delay(650)
            showHeartBurst = false
        }
    }

    Box(
        modifier = modifier,
        contentAlignment = Alignment.Center,
    ) {
        // Petunjuk arah saat menggeser sampul kiri / kanan
        if (abs(animCoverX) > 22f) {
            val goingNext = animCoverX < 0f
            Surface(
                shape = CircleShape,
                color = c.surface.copy(alpha = 0.85f),
                border = BorderStroke(1.dp, c.accentBorder),
                modifier = Modifier
                    .align(if (goingNext) Alignment.CenterEnd else Alignment.CenterStart)
                    .padding(horizontal = 12.dp)
                    .size(40.dp),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = if (goingNext) Icons.Rounded.SkipNext else Icons.Rounded.SkipPrevious,
                        contentDescription = null,
                        tint = if (abs(coverDragX) >= swipeSkipThresholdPx) c.accent else c.soft,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }
        }

        Surface(
            modifier = Modifier
                .widthIn(max = maxCardSize)
                .aspectRatio(1f, matchHeightConstraintsFirst = true)
                .graphicsLayer {
                    translationX = animCoverX
                    rotationZ = if (reduceMotion) 0f else (animCoverX / 45f).coerceIn(-6f, 6f)
                }
                .pointerInput(track?.id) {
                    detectTapGestures(
                        onTap = { track?.let(onInspectTrack) },
                        onDoubleTap = {
                            if (track != null && !track.id.startsWith("local::")) {
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                burstIsFavorited = !track.favorite
                                heartBurstToken += 1
                                onToggleFavorite(track)
                            }
                        },
                    )
                }
                .pointerInput(track?.id) {
                    detectDragGestures(
                        onDragStart = { dragAxis = 0 },
                        onDrag = { change, dragAmount ->
                            if (dragAxis == 0) {
                                dragAxis = if (abs(dragAmount.x) >= abs(dragAmount.y)) 1 else 2
                            }
                            if (dragAxis == 1) {
                                change.consume()
                                coverDragX = (coverDragX + dragAmount.x).coerceIn(-swipeSkipThresholdPx * 1.6f, swipeSkipThresholdPx * 1.6f)
                            } else if (dragAxis == 2) {
                                change.consume()
                                onSheetVerticalDrag(dragAmount.y)
                            }
                        },
                        onDragEnd = {
                            if (dragAxis == 1) {
                                when {
                                    coverDragX <= -swipeSkipThresholdPx -> {
                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                        onNext()
                                    }
                                    coverDragX >= swipeSkipThresholdPx -> {
                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                        onPrev()
                                    }
                                }
                                coverDragX = 0f
                            } else if (dragAxis == 2) {
                                onSheetVerticalEnd()
                            }
                            dragAxis = 0
                        },
                        onDragCancel = {
                            coverDragX = 0f
                            if (dragAxis == 2) onSheetVerticalEnd()
                            dragAxis = 0
                        },
                    )
                },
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
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CoverThumb(
                    coverPath = coverPath,
                    size = maxCardSize,
                    cornerRadius = 26.dp,
                    modifier = Modifier.fillMaxSize(),
                )
                AnimatedVisibility(
                    visible = showHeartBurst,
                    enter = fadeIn(tween(120)) + scaleIn(initialScale = 0.55f, animationSpec = spring(stiffness = Spring.StiffnessMediumLow)),
                    exit = fadeOut(tween(240)) + scaleOut(targetScale = 1.25f, animationSpec = tween(240)),
                ) {
                    Surface(
                        shape = CircleShape,
                        color = Color.Black.copy(alpha = 0.48f),
                        modifier = Modifier.size(72.dp),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = if (burstIsFavorited) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                contentDescription = null,
                                tint = if (burstIsFavorited) c.accent else Color.White,
                                modifier = Modifier.size(40.dp),
                            )
                        }
                    }
                }
            }
        }
        if (buffering) {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = c.floatingGlass.copy(alpha = 0.92f),
                border = BorderStroke(1.dp, c.borderSolid),
                shadowElevation = 6.dp,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(14.dp),
                        strokeWidth = 2.dp,
                        color = c.accent,
                    )
                    Text(
                        text = str.bufferingLabel,
                        color = c.ink,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TrackTitleAndSlidersBlock(
    state: MainUiState,
    track: PlayerTrack?,
    snap: AudioSnapshot,
    player: id.banksal.player.core.PlayerStatePayload,
    displayFraction: Float,
    displayPosMs: Long,
    durationMs: Long,
    compact: Boolean,
    onInspectTrack: (PlayerTrack) -> Unit,
    onSeekDragging: (Float) -> Unit,
    onSeekCommitted: () -> Unit,
    onOpenSleepModal: () -> Unit,
    onUnlockBitPerfectVolume: () -> Unit,
    onToggleMute: () -> Unit,
    onSetVolume: (Float) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Title & Artist (tap untuk inspeksi metadata lengkap)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .clickable(enabled = track != null) { track?.let(onInspectTrack) }
                .padding(horizontal = 6.dp, vertical = if (compact) 1.dp else 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(if (compact) 1.dp else 2.dp),
        ) {
            Text(
                text = track?.title?.ifBlank { str.noTrackYet } ?: str.noTrackYet,
                color = c.ink,
                fontSize = if (compact) 16.sp else 20.sp,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
            )
            Text(
                text = track?.artist?.ifBlank { str.pickTrackHint } ?: str.pickTrackHint,
                color = c.soft,
                fontSize = if (compact) 12.sp else 13.5.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
            )
            val vaultCredit = track?.publicVaultCredit.orEmpty()
            if (vaultCredit.isNotBlank()) {
                Text(
                    text = str.publicVaultCreditLabel(vaultCredit),
                    color = c.vault,
                    fontSize = if (compact) 10.sp else 11.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
            }
            val resumedLabel = resumeIndicatorLabel(player.resumeAppliedMs, str.isIndonesian)
            if (resumedLabel != null) {
                Text(
                    text = resumedLabel,
                    color = c.accent,
                    fontSize = if (compact) 10.sp else 11.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
            }
        }

        if (!compact) {
            Spacer(Modifier.height(6.dp))
        }

        // Seek Slider + Timestamps
        val neu = BanksalTheme.isNeumorphism
        Column(modifier = Modifier.fillMaxWidth()) {
            if (neu) {
                Slider(
                    value = displayFraction,
                    onValueChange = onSeekDragging,
                    onValueChangeFinished = onSeekCommitted,
                    thumb = {
                        Box(
                            modifier = Modifier
                                .size(20.dp)
                                .neuPrimary(
                                    elevation = 4.dp,
                                    accentColor = c.accent,
                                    primaryColor = c.primary,
                                    shadowColor = c.neuRaiseShadow,
                                    highlightColor = c.neuRaiseHighlight,
                                    isCircle = true,
                                ),
                        )
                    },
                    track = { sliderState ->
                        val frac = ((sliderState.value - sliderState.valueRange.start) /
                            (sliderState.valueRange.endInclusive - sliderState.valueRange.start).coerceAtLeast(0.0001f))
                            .coerceIn(0f, 1f)
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(11.dp)
                                .neuRecessed(
                                    cornerRadius = 6.dp,
                                    depth = 4.5.dp,
                                    backgroundColor = c.lowest,
                                    shadowColor = c.neuRecessShadow,
                                    highlightColor = c.neuRecessHighlight,
                                    borderColor = c.border,
                                    borderWidth = 0.8.dp,
                                )
                                .clip(RoundedCornerShape(6.dp)),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth(frac)
                                    .fillMaxHeight()
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(c.vault),
                            )
                        }
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(if (compact) 24.dp else 30.dp),
                )
            } else {
                Slider(
                    value = displayFraction,
                    onValueChange = onSeekDragging,
                    onValueChangeFinished = onSeekCommitted,
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.vault,
                        inactiveTrackColor = c.highest,
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(if (compact) 22.dp else 28.dp),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(formatMs(displayPosMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                if (state.sleepTimerMode != SleepTimerMode.OFF) {
                    val sleepLabel = when (state.sleepTimerMode) {
                        SleepTimerMode.END_OF_TRACK -> if (str.isIndonesian) "Akhir Lagu" else "End Track"
                        SleepTimerMode.COUNTDOWN -> {
                            val m = state.sleepTimerRemainingSecs / 60
                            val s = state.sleepTimerRemainingSecs % 60
                            String.format(java.util.Locale.US, "%d:%02d", m, s)
                        }
                        SleepTimerMode.OFF -> ""
                    }
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = c.accentSoft,
                        border = BorderStroke(1.dp, c.accentBorder),
                        modifier = Modifier.clickable(onClick = onOpenSleepModal),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Timer,
                                contentDescription = "Sleep Timer",
                                tint = c.accent,
                                modifier = Modifier.size(12.dp),
                            )
                            Text(
                                text = sleepLabel,
                                color = c.accent,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                    }
                }
                Text(formatMs(durationMs), color = c.soft, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
        }

        // Volume Slider + Mute (dengan 1-tap unlock bila terkunci 0 dB untuk DAC tanpa knob)
        val volumeLocked = snap.bitPerfectActive && !state.settings.bitPerfectAppVolume
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 2.dp, bottom = if (compact) 2.dp else 6.dp),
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
                    .size(if (compact) 18.dp else 20.dp)
                    .clickable {
                        if (volumeLocked) onUnlockBitPerfectVolume() else onToggleMute()
                    },
            )
            val volValue = if (volumeLocked) 1f else if (player.muted) 0f else player.volume
            if (neu) {
                Slider(
                    value = volValue,
                    onValueChange = { if (!volumeLocked) onSetVolume(it) },
                    enabled = !volumeLocked,
                    thumb = {
                        Box(
                            modifier = Modifier
                                .size(19.dp)
                                .neuRaised(
                                    elevation = 4.dp,
                                    topColor = c.highest,
                                    bottomColor = c.base,
                                    shadowColor = c.neuRaiseShadow,
                                    highlightColor = c.neuRaiseHighlight,
                                    rimColor = c.neuRim,
                                    borderColor = if (volumeLocked) c.vault else c.accent,
                                    borderWidth = 1.6.dp,
                                    isCircle = true,
                                ),
                        )
                    },
                    track = { sliderState ->
                        val frac = ((sliderState.value - sliderState.valueRange.start) /
                            (sliderState.valueRange.endInclusive - sliderState.valueRange.start).coerceAtLeast(0.0001f))
                            .coerceIn(0f, 1f)
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(10.dp)
                                .neuRecessed(
                                    cornerRadius = 5.dp,
                                    depth = 4.5.dp,
                                    backgroundColor = c.lowest,
                                    shadowColor = c.neuRecessShadow,
                                    highlightColor = c.neuRecessHighlight,
                                    borderColor = c.border,
                                    borderWidth = 0.8.dp,
                                )
                                .clip(RoundedCornerShape(5.dp)),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth(frac)
                                    .fillMaxHeight()
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(if (volumeLocked) c.vault else c.accent),
                            )
                        }
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(if (compact) 24.dp else 28.dp),
                )
            } else {
                Slider(
                    value = volValue,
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
                        .height(if (compact) 22.dp else 26.dp),
                )
            }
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
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ClickWheelDial(
    dialSize: Dp = 216.dp,
    isPlaying: Boolean,
    isLoading: Boolean,
    utilityMode: Boolean,
    shuffleOn: Boolean,
    repeatMode: String,
    isFavorite: Boolean,
    isCached: Boolean,
    canFavoriteOrCache: Boolean,
    canCache: Boolean = true,
    onToggleUtilityMode: () -> Unit,
    onLongPressCenter: () -> Unit,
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
    val neu = BanksalTheme.isNeumorphism
    val isId = BanksalTheme.strings.isIndonesian
    val str = BanksalTheme.strings
    val offlineAllowed = isCached || canCache
    val dialContent: @Composable () -> Unit = {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            if (!utilityMode) {
                // Default 4 transport controls
                WheelIconAction(
                    icon = Icons.Rounded.Shuffle,
                    contentDescription = if (isId) "Acak" else "Shuffle",
                    active = shuffleOn,
                    onClick = onToggleShuffle,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .padding(top = 14.dp),
                )
                WheelIconAction(
                    icon = Icons.Rounded.SkipPrevious,
                    contentDescription = if (isId) "Sebelumnya" else "Previous",
                    onClick = onPrev,
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .padding(start = 14.dp),
                )
                WheelIconAction(
                    icon = Icons.Rounded.SkipNext,
                    contentDescription = if (isId) "Berikutnya" else "Next",
                    onClick = onNext,
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .padding(end = 14.dp),
                )
                val playMod = if (neu) {
                    Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 12.dp)
                        .size(52.dp)
                        .neuPrimary(
                            elevation = 7.dp,
                            accentColor = c.accent,
                            primaryColor = c.primary,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                            isCircle = true,
                        )
                        .clip(CircleShape)
                        .clickable(onClick = onTogglePlay)
                } else {
                    Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 12.dp)
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(c.primary)
                        .clickable(onClick = onTogglePlay)
                }
                Box(
                    modifier = playMod,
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
                            contentDescription = if (isPlaying) (if (isId) "Jeda" else "Pause") else (if (isId) "Putar" else "Play"),
                            tint = c.onPrimary,
                            modifier = Modifier.size(26.dp),
                        )
                    }
                }
            } else {
                // 6 Utility controls tersusun simetris heksagonal mengelilingi tombol tengah:
                // Atas: Repeat | Kanan-Atas: Lirik | Kanan-Bawah: Antrean
                // Bawah: Tambah ke Playlist | Kiri-Bawah: Offline | Kiri-Atas: Favorit
                val scale = (dialSize.value / 216.0).coerceIn(0.75, 1.0)
                val r = 74.0 * scale
                fun hexOffset(deg: Double): Modifier {
                    val rad = Math.toRadians(deg)
                    return Modifier.offset(x = (r * cos(rad)).dp, y = (r * sin(rad)).dp)
                }

                WheelIconAction(
                    icon = if (repeatMode == "one") Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                    contentDescription = when (repeatMode) {
                        "one" -> if (isId) "Ulangi 1 lagu" else "Repeat One"
                        "all" -> if (isId) "Ulangi semua" else "Repeat All"
                        else -> if (isId) "Ulangi (Mati)" else "Repeat Off"
                    },
                    active = repeatMode != "off",
                    onClick = onToggleRepeat,
                    modifier = hexOffset(-90.0),
                )
                WheelIconAction(
                    icon = Icons.Rounded.Lyrics,
                    contentDescription = str.lyricsTitle,
                    onClick = onOpenLyrics,
                    modifier = hexOffset(-30.0),
                )
                WheelIconAction(
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    contentDescription = if (isId) "Antrean" else "Queue",
                    onClick = onOpenQueue,
                    modifier = hexOffset(30.0),
                )
                WheelIconAction(
                    icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                    contentDescription = if (isId) "Tambah ke Playlist" else "Add to Playlist",
                    enabled = canFavoriteOrCache,
                    onClick = onAddToPlaylist,
                    modifier = hexOffset(90.0),
                )
                WheelIconAction(
                    icon = if (isCached) Icons.Rounded.DownloadDone else Icons.Rounded.Download,
                    contentDescription = when {
                        isCached -> str.removeThisTrack
                        offlineAllowed -> str.saveOfflineDesc
                        else -> str.saveOfflineDisabledDesc
                    },
                    active = isCached,
                    enabled = canFavoriteOrCache,
                    muted = !offlineAllowed,
                    onClick = onToggleCache,
                    modifier = hexOffset(150.0),
                )
                WheelIconAction(
                    icon = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    contentDescription = str.favoriteDesc,
                    active = isFavorite,
                    enabled = canFavoriteOrCache,
                    onClick = onToggleFavorite,
                    modifier = hexOffset(-150.0),
                )
            }

            // Center toggle button (Tap: menu utilitas | Tekan-tahan: Sleep Timer)
            if (neu) {
                val centerMod = if (utilityMode) {
                    Modifier
                        .size(68.dp)
                        .neuRecessed(
                            depth = 6.dp,
                            backgroundColor = c.lowest,
                            shadowColor = c.neuRecessShadow,
                            highlightColor = c.neuRecessHighlight,
                            borderColor = c.accentBorder,
                            borderWidth = 1.5.dp,
                            isCircle = true,
                        )
                        .clip(CircleShape)
                        .combinedClickable(
                            onClick = onToggleUtilityMode,
                            onLongClick = onLongPressCenter,
                        )
                } else {
                    Modifier
                        .size(68.dp)
                        .neuRaised(
                            elevation = 7.dp,
                            topColor = c.highest,
                            bottomColor = c.base,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                            rimColor = c.neuRim,
                            borderColor = c.border,
                            isCircle = true,
                        )
                        .clip(CircleShape)
                        .combinedClickable(
                            onClick = onToggleUtilityMode,
                            onLongClick = onLongPressCenter,
                        )
                }
                Box(modifier = centerMod, contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = if (utilityMode) Icons.Rounded.Close else Icons.Rounded.Tune,
                        contentDescription = if (utilityMode) (if (isId) "Kembali ke kontrol putar" else "Back to transport controls") else (if (isId) "Menu utilitas" else "Utility menu"),
                        tint = if (utilityMode) c.accent else c.ink,
                        modifier = Modifier.size(26.dp),
                    )
                }
            } else {
                Surface(
                    modifier = Modifier
                        .size(66.dp)
                        .clip(CircleShape)
                        .combinedClickable(
                            onClick = onToggleUtilityMode,
                            onLongClick = onLongPressCenter,
                        ),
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
                            contentDescription = if (utilityMode) (if (isId) "Kembali ke kontrol putar" else "Back to transport controls") else (if (isId) "Menu utilitas" else "Utility menu"),
                            tint = if (utilityMode) c.accent else c.ink,
                            modifier = Modifier.size(26.dp),
                        )
                    }
                }
            }
        }
    }
    if (neu) {
        Box(
            modifier = Modifier
                .size(dialSize)
                .neuRaised(
                    elevation = 12.dp,
                    topColor = c.highest,
                    bottomColor = c.low,
                    shadowColor = c.neuRaiseShadow,
                    highlightColor = c.neuRaiseHighlight,
                    rimColor = c.neuRim,
                    borderColor = c.border,
                    isCircle = true,
                ),
        ) {
            dialContent()
        }
    } else {
        Surface(
            modifier = Modifier.size(dialSize),
            shape = CircleShape,
            color = c.surface,
            border = BorderStroke(1.dp, c.borderSolid),
            shadowElevation = 6.dp,
        ) {
            dialContent()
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
    muted: Boolean = false,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val actionMod = if (neu) {
        val surface = if (active) {
            Modifier.neuRecessed(
                depth = 4.5.dp,
                backgroundColor = c.lowest,
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = c.accentBorder,
                borderWidth = 1.3.dp,
                isCircle = true,
            )
        } else {
            Modifier.neuRaised(
                elevation = 4.5.dp,
                topColor = c.highest,
                bottomColor = c.base,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = c.border,
                isCircle = true,
            )
        }
        modifier
            .size(44.dp)
            .then(surface)
            .clip(CircleShape)
            .clickable(enabled = enabled, onClick = onClick)
    } else {
        modifier
            .size(44.dp)
            .clip(CircleShape)
            .background(if (active) c.accentSoft else Color.Transparent)
            .clickable(enabled = enabled, onClick = onClick)
    }
    Box(
        modifier = actionMod,
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = when {
                !enabled || muted -> c.placeholder.copy(alpha = if (enabled) 0.75f else 0.45f)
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
    onToggleShuffle: () -> Unit,
    onOpenSleepTimer: () -> Unit,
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
            val queueListState = rememberLazyListState()
            LaunchedEffect(activeIdx, queue.size) {
                if (activeIdx in queue.indices) {
                    val target = (activeIdx - 1).coerceAtLeast(0)
                    runCatching { queueListState.animateScrollToItem(target) }
                }
            }
            LazyColumn(
                state = queueListState,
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
            leadingSlot = {
                RoundIconButton(
                    icon = Icons.Rounded.Shuffle,
                    contentDescription = if (isId) "Acak" else "Shuffle",
                    onClick = onToggleShuffle,
                    size = 38.dp,
                    primary = state.player.shuffleOn,
                )
            },
            trailingSlot = {
                RoundIconButton(
                    icon = Icons.Rounded.Timer,
                    contentDescription = "Sleep Timer",
                    onClick = onOpenSleepTimer,
                    size = 38.dp,
                    primary = state.sleepTimerMode != SleepTimerMode.OFF,
                )
            },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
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
    onOpenOffsetModal: () -> Unit,
    onOpenSleepTimer: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val density = LocalDensity.current
    val track = state.player.currentTrack
    val trackId = track?.id.orEmpty()
    val lines = state.lyrics
    val plain = state.plainLyrics
    val offsetMs = state.lyricsOffsetMs
    val isPlaying = state.player.snapshot.isPlaying && !state.player.snapshot.isLoading

    // Vsync-driven 60fps/120fps interpolated lyrics clock (eliminates 250ms polling steps)
    var smoothPosMs by remember(trackId) { mutableLongStateOf(posMs) }
    var anchorPosMs by remember(trackId) { mutableLongStateOf(posMs) }
    var anchorRealtimeMs by remember(trackId) { mutableLongStateOf(SystemClock.elapsedRealtime()) }

    LaunchedEffect(posMs, isPlaying, trackId) {
        val now = SystemClock.elapsedRealtime()
        if (!isPlaying) {
            smoothPosMs = posMs
            anchorPosMs = posMs
            anchorRealtimeMs = now
        } else {
            val est = anchorPosMs + (now - anchorRealtimeMs)
            val drift = posMs - est
            if (kotlin.math.abs(drift) > 420L) {
                // Seek, track change, or reopen: snap immediately
                smoothPosMs = posMs
                anchorPosMs = posMs
                anchorRealtimeMs = now
            } else {
                // Gently steer anchor toward polled engine clock without visible jumps
                anchorPosMs = est + (drift * 0.35f).toLong()
                anchorRealtimeMs = now
            }
        }
    }

    LaunchedEffect(isPlaying, trackId, lines.isNotEmpty()) {
        if (!isPlaying || lines.isEmpty()) return@LaunchedEffect
        while (true) {
            withFrameNanos {
                val now = SystemClock.elapsedRealtime()
                val rawEst = (anchorPosMs + (now - anchorRealtimeMs)).coerceAtLeast(0L)
                smoothPosMs = if (durationMs > 0L) rawEst.coerceAtMost(durationMs) else rawEst
            }
        }
    }

    val effectivePosMs = (smoothPosMs + offsetMs).coerceAtLeast(0L)

    val activeIdx = remember(lines, effectivePosMs) {
        if (lines.isEmpty()) -1
        else lines.indexOfLast { it.timeMs <= effectivePosMs + 160L }
    }
    val listState = rememberLazyListState()
    LaunchedEffect(activeIdx) {
        if (activeIdx >= 0 && !state.settings.reduceMotion) {
            listState.animateScrollToItem(index = (activeIdx - 1).coerceAtLeast(0), scrollOffset = -36)
        } else if (activeIdx >= 0) {
            listState.scrollToItem(index = (activeIdx - 1).coerceAtLeast(0), scrollOffset = -36)
        }
    }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
                contentDescription = if (str.isIndonesian) "Buka antrean" else "Open queue",
                onClick = onSwitchToQueue,
                size = 36.dp,
            )
            RoundIconButton(
                icon = Icons.Rounded.Close,
                contentDescription = if (str.isIndonesian) "Kembali ke pemutar" else "Back to player",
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

        // Apple Music Full-Bleed Synced Lyrics View (kompatibel Android 8–16 termasuk Android 11!)
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)
                .drawWithContent {
                    drawContent()
                    drawRect(
                        brush = Brush.verticalGradient(
                            colorStops = arrayOf(
                                0.0f to Color.Transparent,
                                0.10f to Color.Black,
                                0.86f to Color.Black,
                                1.0f to Color.Transparent,
                            ),
                        ),
                        blendMode = BlendMode.DstIn,
                    )
                },
        ) {
            when {
                lines.isNotEmpty() -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 210.dp, bottom = 240.dp),
                        verticalArrangement = Arrangement.spacedBy(22.dp),
                    ) {
                        itemsIndexed(lines, key = { i, l -> "${i}_${l.timeMs}" }) { idx, line ->
                            val isActive = idx == activeIdx
                            val isPast = activeIdx >= 0 && idx < activeIdx
                            val distance = if (activeIdx >= 0) kotlin.math.abs(idx - activeIdx) else 0
                            val blurMul = state.settings.lyricBlurPct.coerceIn(0, 100) / 100f
                            val distFactor = (distance.coerceAtMost(3) / 2f).coerceIn(0.55f, 1.35f)
                            val targetAlpha = when {
                                isActive -> 1.0f
                                isPast -> 0.24f
                                distance == 1 -> 0.44f
                                distance == 2 -> 0.28f
                                else -> 0.17f
                            } * if (!isActive && Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
                                1f - 0.25f * blurMul
                            } else {
                                1f
                            }
                            val targetScale = when {
                                isActive -> 1.03f
                                distance == 1 -> 0.98f
                                else -> 0.95f
                            }
                            val animAlpha by animateFloatAsState(
                                targetValue = targetAlpha,
                                animationSpec = if (state.settings.reduceMotion) tween(0) else tween(320),
                                label = "lyricAlpha",
                            )
                            val animScale by animateFloatAsState(
                                targetValue = targetScale,
                                animationSpec = if (state.settings.reduceMotion) {
                                    tween(0)
                                } else {
                                    spring(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = Spring.StiffnessLow)
                                },
                                label = "lyricScale",
                            )
                            val blurMod = if (
                                !isActive &&
                                blurMul > 0.02f &&
                                !state.settings.reduceMotion &&
                                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                            ) {
                                Modifier.blur(((0.6f + 2.4f * blurMul) * distFactor).dp)
                            } else {
                                Modifier
                            }

                            val rawText = line.text.ifBlank { "♪" }
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onSeekMs((line.timeMs - offsetMs).coerceAtLeast(0L)) }
                                    .graphicsLayer {
                                        alpha = animAlpha
                                        scaleX = animScale
                                        scaleY = animScale
                                        transformOrigin = TransformOrigin(0f, 0.5f)
                                    }
                                    .then(blurMod)
                                    .padding(vertical = 2.dp),
                            ) {
                                if (isActive) {
                                    val latencyCompMs = (state.player.snapshot.bufferMs.coerceAtMost(120) / 2L)
                                    val syncPosMs = effectivePosMs - latencyCompMs
                                    val glowScale = state.settings.lyricGlowPct.coerceIn(0, 150) / 100f
                                    val glowMode = if (state.settings.lyricGlowMode == "char") "char" else "word"
                                    val liftMode = when (state.settings.lyricLiftMode) {
                                        "off", "char", "wave" -> state.settings.lyricLiftMode
                                        else -> "word"
                                    }
                                    val isWave = liftMode == "wave"
                                    val maxGlowAlpha = ((if (c.isDark) 0.42f else 0.18f) * glowScale).coerceIn(0f, 0.85f)
                                    val glowBlurBase = 6f * glowScale
                                    val glowBlurPeak = 14f * glowScale
                                    if (line.words.isNotEmpty()) {
                                        val dimInk = c.ink.copy(alpha = 0.34f)
                                        val litInk = if (c.isDark) Color(0xFFFFFAF0) else c.ink
                                        val liftMaxPx = with(density) { 2.8.dp.toPx() }
                                        val waveMaxPx = with(density) { 4.8.dp.toPx() }
                                        val wordClusters = if (isWave) {
                                            remember(line.words) { line.words.map { splitGraphemeClusters(it.text) } }
                                        } else {
                                            emptyList()
                                        }
                                        val wordStarts = if (isWave) {
                                            IntArray(line.words.size).also { arr ->
                                                var cursor = 0
                                                for (wi in line.words.indices) {
                                                    arr[wi] = cursor
                                                    cursor += wordClusters[wi].size.coerceAtLeast(1) + 1
                                                }
                                            }
                                        } else {
                                            IntArray(0)
                                        }
                                        val wavePos = if (isWave) {
                                            var wp = -4f
                                            var found = false
                                            var totalCursor = 0
                                            for (wi in line.words.indices) {
                                                totalCursor += wordClusters[wi].size.coerceAtLeast(1) + 1
                                            }
                                            for (wi in line.words.indices) {
                                                val w = line.words[wi]
                                                val gLen = wordClusters[wi].size.coerceAtLeast(1).toFloat()
                                                val ws = wordStarts[wi].toFloat()
                                                if (syncPosMs < w.startMs) {
                                                    wp = if (wi == 0) {
                                                        val pre = ((w.startMs - syncPosMs).toFloat() / 350f).coerceIn(0f, 1f)
                                                        ws - pre * 4f
                                                    } else {
                                                        val prev = line.words[wi - 1]
                                                        val gap = (w.startMs - prev.endMs).coerceAtLeast(1L).toFloat()
                                                        val t = ((syncPosMs - prev.endMs).toFloat() / gap).coerceIn(0f, 1f)
                                                        val prevEnd = wordStarts[wi - 1].toFloat() + wordClusters[wi - 1].size.coerceAtLeast(1).toFloat()
                                                        prevEnd + (ws - prevEnd) * t
                                                    }
                                                    found = true
                                                    break
                                                } else if (syncPosMs <= w.endMs) {
                                                    val spanW = (w.endMs - w.startMs).coerceAtLeast(100L).toFloat()
                                                    val pW = ((syncPosMs - w.startMs).toFloat() / spanW).coerceIn(0f, 1f)
                                                    wp = ws + pW * gLen
                                                    found = true
                                                    break
                                                }
                                            }
                                            if (!found) {
                                                val last = line.words.last()
                                                val tail = ((syncPosMs - last.endMs).toFloat() / 350f).coerceIn(0f, 1f)
                                                wp = totalCursor.toFloat() + tail * 4f
                                            }
                                            wp
                                        } else {
                                            -10f
                                        }
                                        FlowRow(
                                            horizontalArrangement = Arrangement.spacedBy(7.dp),
                                            verticalArrangement = Arrangement.spacedBy(2.dp),
                                            modifier = Modifier.fillMaxWidth(),
                                        ) {
                                            line.words.forEachIndexed { wi, w ->
                                                val span = (w.endMs - w.startMs).coerceAtLeast(110L).toFloat()
                                                val rawProg = ((syncPosMs - w.startMs).toFloat() / span).coerceIn(0f, 1f)
                                                // Smoothstep easing prevents harsh snap at word start & end
                                                val eased = rawProg * rawProg * (3f - 2f * rawProg)
                                                val perChar = glowMode == "char" || liftMode == "char" || isWave
                                                val usePerChar = perChar && !requiresWordShaping(w.text)
                                                val wordLiftY = if (liftMode == "word" && !state.settings.reduceMotion) {
                                                    -(sin(eased * Math.PI).toFloat() * liftMaxPx)
                                                } else {
                                                    0f
                                                }
                                                if (usePerChar) {
                                                    val chars = if (isWave) wordClusters[wi] else splitGraphemeClusters(w.text)
                                                    val count = chars.size.coerceAtLeast(1)
                                                    val pad = 0.25f / count
                                                    val gStart = if (isWave) wordStarts[wi] else 0
                                                    Row(
                                                        horizontalArrangement = Arrangement.Start,
                                                        verticalAlignment = Alignment.CenterVertically,
                                                        modifier = Modifier.graphicsLayer {
                                                            translationY = wordLiftY
                                                        },
                                                    ) {
                                                        chars.forEachIndexed { ci, grapheme ->
                                                            val cStart = (ci.toFloat() / count) - pad
                                                            val cEnd = ((ci + 1).toFloat() / count) + pad
                                                            val cSpan = (cEnd - cStart).coerceAtLeast(0.08f)
                                                            val cRaw = ((rawProg - cStart) / cSpan).coerceIn(0f, 1f)
                                                            val cEased = cRaw * cRaw * (3f - 2f * cRaw)
                                                            val crest = if (isWave && !state.settings.reduceMotion) {
                                                                val d = (gStart + ci) - wavePos
                                                                exp(-(d * d) / 6.5f)
                                                            } else {
                                                                0f
                                                            }
                                                            val cLiftY = when {
                                                                state.settings.reduceMotion -> 0f
                                                                isWave -> -(crest * waveMaxPx)
                                                                liftMode == "char" -> -(sin(cEased * Math.PI).toFloat() * liftMaxPx)
                                                                else -> 0f
                                                            }
                                                            val cScale = if (isWave && !state.settings.reduceMotion) 1f + 0.05f * crest else 1f
                                                            val tColor = if (glowMode == "char") cEased else eased
                                                            val charShadow = if (glowScale > 0.01f) {
                                                                Shadow(
                                                                    color = c.accent.copy(alpha = (tColor * maxGlowAlpha).coerceIn(0f, 0.85f)),
                                                                    blurRadius = glowBlurBase + glowBlurPeak * tColor,
                                                                )
                                                            } else {
                                                                Shadow.None
                                                            }
                                                            Text(
                                                                text = grapheme,
                                                                style = TextStyle(
                                                                    color = androidx.compose.ui.graphics.lerp(dimInk, litInk, tColor),
                                                                    fontSize = 25.sp,
                                                                    lineHeight = 33.sp,
                                                                    fontWeight = FontWeight.ExtraBold,
                                                                    shadow = charShadow,
                                                                ),
                                                                modifier = Modifier.graphicsLayer {
                                                                    translationY = cLiftY
                                                                    scaleX = cScale
                                                                    scaleY = cScale
                                                                },
                                                            )
                                                        }
                                                    }
                                                } else {
                                                    val liftY = if (liftMode != "off" && !state.settings.reduceMotion) {
                                                        -(sin(eased * Math.PI).toFloat() * liftMaxPx)
                                                    } else {
                                                        0f
                                                    }
                                                    val glowAlpha = (eased * maxGlowAlpha).coerceIn(0f, 0.85f)
                                                    val wordShadow = if (glowScale > 0.01f) {
                                                        Shadow(
                                                            color = c.accent.copy(alpha = glowAlpha),
                                                            blurRadius = glowBlurBase + glowBlurPeak * eased,
                                                        )
                                                    } else {
                                                        Shadow.None
                                                    }
                                                    val wordStyle = if (glowMode == "word") {
                                                        TextStyle(
                                                            color = androidx.compose.ui.graphics.lerp(dimInk, litInk, eased),
                                                            fontSize = 25.sp,
                                                            lineHeight = 33.sp,
                                                            fontWeight = FontWeight.ExtraBold,
                                                            shadow = wordShadow,
                                                        )
                                                    } else {
                                                        // Keep one unified TextStyle/brush across 0..1 to avoid layer popping
                                                        val edge = 0.34f
                                                        val sweepHead = -edge + eased * (1f + edge * 2f)
                                                        val s0 = (sweepHead - edge).coerceIn(0f, 1f)
                                                        val s1 = (sweepHead + edge).coerceIn(0f, 1f)
                                                        val wordBrush = Brush.horizontalGradient(
                                                            colorStops = if (s1 <= s0 + 0.001f) {
                                                                val col = if (eased >= 0.5f) litInk else dimInk
                                                                arrayOf(0.0f to col, 1.0f to col)
                                                            } else {
                                                                arrayOf(
                                                                    0.0f to litInk,
                                                                    s0 to litInk,
                                                                    s1 to dimInk,
                                                                    1.0f to dimInk,
                                                                )
                                                            },
                                                        )
                                                        TextStyle(
                                                            brush = wordBrush,
                                                            fontSize = 25.sp,
                                                            lineHeight = 33.sp,
                                                            fontWeight = FontWeight.ExtraBold,
                                                            shadow = wordShadow,
                                                        )
                                                    }
                                                    Text(
                                                        text = w.text,
                                                        style = wordStyle,
                                                        modifier = Modifier.graphicsLayer {
                                                            translationY = liftY
                                                        },
                                                    )
                                                }
                                            }
                                        }
                                    } else {
                                        // Line-synced only (e.g. LRCLIB): illuminate whole line accurately without fake word drift
                                        Text(
                                            text = rawText,
                                            style = TextStyle(
                                                color = c.ink,
                                                fontSize = 25.sp,
                                                lineHeight = 33.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                                shadow = if (glowScale > 0.01f) {
                                                    Shadow(
                                                        color = c.accent.copy(alpha = ((if (c.isDark) 0.34f else 0.16f) * glowScale).coerceIn(0f, 0.85f)),
                                                        blurRadius = 14f * glowScale,
                                                    )
                                                } else {
                                                    Shadow.None
                                                },
                                            ),
                                        )
                                    }
                                } else {
                                    Text(
                                        text = rawText,
                                        color = c.ink,
                                        fontSize = 22.sp,
                                        lineHeight = 30.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }
                }

                plain.isNotBlank() -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .padding(horizontal = 8.dp, vertical = 40.dp),
                    ) {
                        Text(
                            text = plain,
                            color = c.ink.copy(alpha = 0.92f),
                            fontSize = 19.sp,
                            lineHeight = 29.sp,
                            fontWeight = FontWeight.SemiBold,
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

        // Compact Seek + Transport (dengan tombol Offset di kiri Prev & Sleep Timer di kanan Next)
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
                leadingSlot = {
                    RoundIconButton(
                        icon = Icons.Rounded.AvTimer,
                        contentDescription = "Atur Offset Lirik",
                        onClick = onOpenOffsetModal,
                        size = 38.dp,
                        primary = offsetMs != 0L,
                    )
                },
                trailingSlot = {
                    RoundIconButton(
                        icon = Icons.Rounded.Timer,
                        contentDescription = "Sleep Timer",
                        onClick = onOpenSleepTimer,
                        size = 38.dp,
                        primary = state.sleepTimerMode != SleepTimerMode.OFF,
                    )
                },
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
    leadingSlot: (@Composable () -> Unit)? = null,
    trailingSlot: (@Composable () -> Unit)? = null,
) {
    val isId = BanksalTheme.strings.isIndonesian
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leadingSlot != null) {
            leadingSlot()
        }
        RoundIconButton(
            icon = Icons.Rounded.SkipPrevious,
            contentDescription = if (isId) "Sebelumnya" else "Previous",
            onClick = onPrev,
            size = 42.dp,
        )
        RoundIconButton(
            icon = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
            contentDescription = if (isPlaying) (if (isId) "Jeda" else "Pause") else (if (isId) "Putar" else "Play"),
            onClick = onTogglePlay,
            size = 54.dp,
            primary = true,
        )
        RoundIconButton(
            icon = Icons.Rounded.SkipNext,
            contentDescription = if (isId) "Berikutnya" else "Next",
            onClick = onNext,
            size = 42.dp,
        )
        if (trailingSlot != null) {
            trailingSlot()
        }
    }
}

@Composable
fun AudioPipelineModalCard(
    qualityLabel: String,
    snapshot: AudioSnapshot,
    sleepMode: SleepTimerMode = SleepTimerMode.OFF,
    sleepRemainingSecs: Int = 0,
    onDismiss: () -> Unit,
    onOpenAudioSettings: () -> Unit,
    onOpenEqualizer: () -> Unit = {},
    onOpenSleepTimer: () -> Unit = {},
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

            val bufferLabel = streamBufferLabel(snapshot, str.isIndonesian)
            if (bufferLabel != null) {
                Text(
                    text = bufferLabel,
                    color = if (snapshot.streamFromCache) c.vault else c.soft,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            HorizontalDivider(color = c.border)

            PipelineSpecRow(
                label = str.pipelineSource,
                value = "${snapshot.codecName} · ${snapshot.sourceBitDepth}-bit / ${formatHzKhz(snapshot.sampleRate)} · ${snapshot.channels}ch",
            )
            PipelineSpecRow(
                label = str.pipelineOutputHal,
                value = "${snapshot.outputApi} · ${formatHzKhz(snapshot.outputSampleRate)} · ${snapshot.outputFormat}",
                highlight = snapshot.bitPerfectActive,
            )
            PipelineSpecRow(
                label = str.pipelineResampling,
                value = if (snapshot.resampling) {
                    "${formatHzKhz(snapshot.sampleRate)} → ${formatHzKhz(snapshot.outputSampleRate)}"
                } else {
                    "1:1 ${formatHzKhz(snapshot.outputSampleRate)}"
                },
                highlight = !snapshot.resampling && snapshot.outputSampleRate > 0,
            )
            PipelineSpecRow(
                label = str.pipelineVolume,
                value = if (snapshot.uacHwVolume) {
                    "UAC2 Hardware"
                } else {
                    snapshot.volumeStatus
                },
                highlight = snapshot.uacHwVolume,
            )
            PipelineSpecRow(
                label = "EQ",
                value = snapshot.eqStatus.ifBlank { "Bypass" },
                highlight = snapshot.bitPerfectActive,
            )
            PipelineSpecRow(
                label = str.pipelineBuffer,
                value = "${snapshot.bufferMs} ms",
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

            Button(
                onClick = onOpenSleepTimer,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(40.dp),
                shape = RoundedCornerShape(13.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = if (sleepMode != SleepTimerMode.OFF) c.accentSoft else c.lowest,
                    contentColor = if (sleepMode != SleepTimerMode.OFF) c.accent else c.ink,
                ),
                border = BorderStroke(
                    1.dp,
                    if (sleepMode != SleepTimerMode.OFF) c.accentBorder else c.border,
                ),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Timer,
                    contentDescription = null,
                    tint = if (sleepMode != SleepTimerMode.OFF) c.accent else c.soft,
                    modifier = Modifier.size(16.dp),
                )
                Spacer(Modifier.width(7.dp))
                val sleepBtnLabel = when (sleepMode) {
                    SleepTimerMode.OFF -> "Sleep Timer"
                    SleepTimerMode.END_OF_TRACK -> if (str.isIndonesian) "Sleep Timer · Akhir Lagu Ini" else "Sleep Timer · End of Track"
                    SleepTimerMode.COUNTDOWN -> {
                        val m = sleepRemainingSecs / 60
                        val s = sleepRemainingSecs % 60
                        val t = String.format(java.util.Locale.US, "%02d:%02d", m, s)
                        "Sleep Timer · $t"
                    }
                }
                Text(
                    text = sleepBtnLabel,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun LyricsOffsetModalCard(
    offsetMs: Long,
    onAdjust: (Long) -> Unit,
    onReset: () -> Unit,
    onDismiss: () -> Unit,
) {
    val c = BanksalTheme.colors
    val isId = BanksalTheme.strings.isIndonesian
    val offsetLabel = String.format(java.util.Locale.US, "%+.1f s", offsetMs / 1000.0)
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) {},
        radius = 22.dp,
        borderColor = if (offsetMs != 0L) c.accentBorder else c.borderSolid,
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
                        imageVector = Icons.Rounded.AvTimer,
                        contentDescription = null,
                        tint = c.accent,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = if (isId) "Sinkronisasi Offset Lirik" else "Lyrics Timing Offset",
                        color = c.ink,
                        fontSize = 15.5.sp,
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

            Text(
                text = if (isId) {
                    "Geser waktu lirik bila sedikit lebih cepat atau lambat dari master FLAC. Tersimpan otomatis per lagu."
                } else {
                    "Shift lyric timing if slightly ahead or behind the FLAC master. Saved automatically per track."
                },
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(c.lowest)
                    .border(1.dp, c.border, RoundedCornerShape(14.dp))
                    .padding(vertical = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = offsetLabel,
                    color = if (offsetMs != 0L) c.accent else c.ink,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PillChip(
                    label = "-0.5s",
                    active = false,
                    onClick = { onAdjust(-500L) },
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    label = "-0.2s",
                    active = false,
                    onClick = { onAdjust(-200L) },
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    label = "+0.2s",
                    active = false,
                    onClick = { onAdjust(200L) },
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    label = "+0.5s",
                    active = false,
                    onClick = { onAdjust(500L) },
                    modifier = Modifier.weight(1f),
                )
            }

            if (offsetMs != 0L) {
                PillChip(
                    label = if (isId) "Reset ke 0.0s" else "Reset to 0.0s",
                    active = true,
                    onClick = onReset,
                    modifier = Modifier.fillMaxWidth(),
                )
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
                        imageVector = Icons.Rounded.Timer,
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

private fun requiresWordShaping(word: String): Boolean {
    var i = 0
    while (i < word.length) {
        val cp = word.codePointAt(i)
        val joined = cp in 0x0600..0x074F || // Arabic, Syriac
            cp in 0x0750..0x077F || // Arabic Supplement
            cp in 0x08A0..0x08FF || // Arabic Extended-A
            cp in 0x0900..0x0DFF || // Indic & Sinhala
            cp in 0x0E00..0x0EFF || // Thai & Lao
            cp in 0x1000..0x109F || // Myanmar
            cp in 0x1780..0x17FF || // Khmer
            cp in 0xFB50..0xFDFF || // Arabic Presentation Forms-A
            cp in 0xFE70..0xFEFF    // Arabic Presentation Forms-B
        if (joined) return true
        i += Character.charCount(cp)
    }
    return false
}

private fun splitGraphemeClusters(word: String): List<String> {
    if (word.isEmpty()) return emptyList()
    val it = java.text.BreakIterator.getCharacterInstance()
    it.setText(word)
    val result = mutableListOf<String>()
    var start = it.first()
    var end = it.next()
    while (end != java.text.BreakIterator.DONE) {
        result.add(word.substring(start, end))
        start = end
        end = it.next()
    }
    return if (result.isEmpty()) listOf(word) else result
}
