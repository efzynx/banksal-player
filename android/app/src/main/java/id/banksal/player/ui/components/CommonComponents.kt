package id.banksal.player.ui.components

import android.provider.Settings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.delay
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.brutalSurface
import id.banksal.player.ui.theme.neuPrimary
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
import java.io.File

@Composable
fun BanksalCard(
    modifier: Modifier = Modifier,
    radius: Dp = 20.dp,
    borderColor: Color = BanksalTheme.colors.border,
    borderWidth: Dp = 1.dp,
    elevation: Dp = 2.dp,
    backgroundColor: Color = BanksalTheme.colors.surface,
    content: @Composable () -> Unit,
) {
    val c = BanksalTheme.colors
    if (BanksalTheme.isBrutalism) {
        Box(
            modifier = modifier
                .brutalSurface(
                    fillColor = backgroundColor,
                    borderColor = c.borderSolid,
                    shadowColor = if (c.isDark) c.accent.copy(alpha = 0.88f) else c.ink,
                    cornerRadius = 3.dp,
                    borderWidth = 2.dp,
                    shadowOffset = 4.dp,
                )
                .clip(RoundedCornerShape(3.dp)),
        ) {
            content()
        }
    } else if (BanksalTheme.isNeumorphism) {
        val topBg = if (backgroundColor == c.surface) (if (c.isDark) c.base else c.surface) else backgroundColor
        val bottomBg = if (backgroundColor == c.surface) (if (c.isDark) c.surface else c.low) else backgroundColor
        Box(
            modifier = modifier
                .neuRaised(
                    cornerRadius = radius,
                    elevation = (elevation + 3.5.dp).coerceIn(5.5.dp, 8.dp),
                    topColor = topBg,
                    bottomColor = bottomBg,
                    shadowColor = c.neuRaiseShadow,
                    highlightColor = c.neuRaiseHighlight,
                    rimColor = c.neuRim,
                    borderColor = borderColor,
                    borderWidth = borderWidth,
                )
                .clip(RoundedCornerShape(radius)),
        ) {
            content()
        }
    } else {
        Surface(
            modifier = modifier,
            shape = RoundedCornerShape(radius),
            color = backgroundColor,
            border = BorderStroke(borderWidth, borderColor),
            shadowElevation = elevation,
        ) {
            content()
        }
    }
}

@Composable
fun PillChip(
    label: String,
    active: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    activeColor: Color = BanksalTheme.colors.accent,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val bg = if (active) {
        if (neu) (if (c.isDark) c.low else c.lowest) else activeColor.copy(alpha = 0.18f)
    } else {
        c.base
    }
    val border = if (active) activeColor.copy(alpha = if (neu) 0.65f else 0.65f) else c.border
    val txt = if (active) activeColor else c.soft
    val shape = RoundedCornerShape(12.dp)
    val surfaceMod = if (neu) {
        if (active) {
            Modifier.neuRecessed(
                cornerRadius = 12.dp,
                depth = 4.2.dp,
                backgroundColor = bg,
                tintOverlay = activeColor.copy(alpha = if (c.isDark) 0.08f else 0.06f),
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = border,
                borderWidth = 1.25.dp,
            )
        } else {
            Modifier.neuRaised(
                cornerRadius = 12.dp,
                elevation = 4.5.dp,
                topColor = if (c.isDark) c.high else c.highest,
                bottomColor = c.base,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = c.border,
            )
        }
    } else {
        Modifier
            .background(bg, shape)
            .border(1.dp, border, shape)
    }
    Box(
        modifier = modifier
            .height(if (neu) 38.dp else 34.dp)
            .then(surfaceMod)
            .clip(shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = txt,
            fontSize = 12.sp,
            fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun RoundIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 38.dp,
    primary: Boolean = false,
    active: Boolean = false,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val bg = when {
        primary -> c.primary
        active -> if (neu) c.lowest else c.accentSoft
        else -> c.base
    }
    val fg = when {
        !enabled -> c.placeholder
        primary -> c.onPrimary
        active -> c.accent
        else -> c.ink
    }
    val border = when {
        primary -> Color.Transparent
        active -> c.accentBorder
        else -> c.border
    }
    val interactionModifier = if (onLongClick != null) {
        Modifier.combinedClickable(enabled = enabled, onClick = onClick, onLongClick = onLongClick)
    } else {
        Modifier.clickable(enabled = enabled, onClick = onClick)
    }
    val surfaceMod = if (neu) {
        when {
            primary -> Modifier.neuPrimary(
                elevation = 5.5.dp,
                accentColor = c.accent,
                primaryColor = c.primary,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                isCircle = true,
            )
            active -> Modifier.neuRecessed(
                depth = 4.2.dp,
                backgroundColor = if (c.isDark) c.low else c.lowest,
                tintOverlay = c.accent.copy(alpha = if (c.isDark) 0.08f else 0.06f),
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = border,
                borderWidth = 1.25.dp,
                isCircle = true,
            )
            else -> Modifier.neuRaised(
                elevation = 5.dp,
                topColor = if (c.isDark) c.high else c.highest,
                bottomColor = c.base,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = c.border,
                isCircle = true,
            )
        }
    } else {
        Modifier
            .background(bg, CircleShape)
            .border(1.dp, border, CircleShape)
    }
    Box(
        modifier = modifier
            .size(size)
            .then(surfaceMod)
            .clip(CircleShape)
            .then(interactionModifier),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = fg,
            modifier = Modifier.size(size * 0.52f),
        )
    }
}

@Composable
fun CoverThumb(
    coverPath: String?,
    size: Dp,
    cornerRadius: Dp = 12.dp,
    isPlayingOverlay: Boolean = false,
    isAnimating: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val shape = RoundedCornerShape(cornerRadius)
    val frameMod = if (neu) {
        modifier
            .size(size)
            .neuRaised(
                cornerRadius = cornerRadius,
                elevation = 4.5.dp,
                topColor = c.high,
                bottomColor = c.lowest,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = c.neuRim,
            )
            .clip(shape)
            .background(c.base)
    } else {
        modifier
            .size(size)
            .clip(shape)
            .background(c.base)
    }
    Box(
        modifier = frameMod,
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
                tint = if (isPlayingOverlay) c.accent else c.soft,
                modifier = Modifier.size(size * 0.48f),
            )
        }
        if (isPlayingOverlay) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.46f)),
                contentAlignment = Alignment.Center,
            ) {
                AnimatedEqualizerBars(
                    isPlaying = isAnimating,
                    color = Color.White,
                    barWidth = 3.dp,
                    maxHeight = (size * 0.40f).coerceIn(14.dp, 22.dp),
                )
            }
        }
    }
}

/**
 * Animasi bar equalizer bergerak (3 batang vertikal halus) untuk menandai
 * lagu/album/artis yang sedang aktif tanpa badge teks "Diputar".
 */
@Composable
fun AnimatedEqualizerBars(
    isPlaying: Boolean,
    color: Color = BanksalTheme.colors.accent,
    barWidth: Dp = 2.8.dp,
    maxHeight: Dp = 14.dp,
    modifier: Modifier = Modifier,
) {
    val transition = rememberInfiniteTransition(label = "eqBars")
    val f1 by transition.animateFloat(
        initialValue = 0.28f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 420, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "eq1",
    )
    val f2 by transition.animateFloat(
        initialValue = 0.92f,
        targetValue = 0.22f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 540, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "eq2",
    )
    val f3 by transition.animateFloat(
        initialValue = 0.36f,
        targetValue = 0.88f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 480, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "eq3",
    )

    val h1 = if (isPlaying) maxHeight * f1 else maxHeight * 0.36f
    val h2 = if (isPlaying) maxHeight * f2 else maxHeight * 0.56f
    val h3 = if (isPlaying) maxHeight * f3 else maxHeight * 0.32f

    Row(
        modifier = modifier.height(maxHeight),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(2.5.dp),
    ) {
        Box(
            modifier = Modifier
                .width(barWidth)
                .height(h1)
                .clip(RoundedCornerShape(barWidth))
                .background(color),
        )
        Box(
            modifier = Modifier
                .width(barWidth)
                .height(h2)
                .clip(RoundedCornerShape(barWidth))
                .background(color),
        )
        Box(
            modifier = Modifier
                .width(barWidth)
                .height(h3)
                .clip(RoundedCornerShape(barWidth))
                .background(color),
        )
    }
}

@Composable
fun PlayingTag(
    isPlaying: Boolean = true,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    AnimatedEqualizerBars(
        isPlaying = isPlaying,
        color = c.accent,
        barWidth = 2.8.dp,
        maxHeight = 13.dp,
        modifier = modifier,
    )
}

/**
 * Embossed metallic gold Hi-Res emblem (pill shape) with periodic sliding sheen.
 * Callers must only render this for genuine Hi-Res lossless tracks (`track.isHiRes`).
 * Skips animation when `reduceMotion` is enabled or system animator scale is 0,
 * and pauses with zero frame requests during the idle interval between sweeps.
 */
@Composable
fun HiResEmblemBadge(
    label: String = "Hi-Res",
    compact: Boolean = true,
    reduceMotion: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(999.dp)
    val context = LocalContext.current
    val systemReduced = remember(context) {
        runCatching {
            Settings.Global.getFloat(
                context.contentResolver,
                Settings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            ) == 0f
        }.getOrDefault(false)
    }
    val shouldAnimate = !reduceMotion && !systemReduced
    val sheenAnim = remember { Animatable(-0.6f) }
    LaunchedEffect(shouldAnimate) {
        if (!shouldAnimate) {
            sheenAnim.snapTo(-0.6f)
            return@LaunchedEffect
        }
        while (true) {
            sheenAnim.snapTo(-0.6f)
            sheenAnim.animateTo(
                targetValue = 1.8f,
                animationSpec = tween(durationMillis = 1760, easing = LinearEasing),
            )
            sheenAnim.snapTo(-0.6f)
            delay(3740L)
        }
    }
    val phase = sheenAnim.value
    val goldBrush = Brush.linearGradient(
        colors = listOf(
            Color(0xFFFCE39C),
            Color(0xFFE3A93E),
            Color(0xFFB97619),
        ),
    )
    val darkInk = Color(0xFF1B1103)
    val borderCol = if (BanksalTheme.colors.isDark) Color(0xAAFFEBB0) else Color(0xFF8E560D)

    Box(
        modifier = modifier
            .height(if (compact) 18.dp else 22.dp)
            .clip(shape)
            .background(goldBrush, shape)
            .drawWithContent {
                drawContent()
                // Smooth capsule inner bevel following the rounded border cleanly
                val inset = 1.dp.toPx()
                val r = (size.height - inset * 2f) / 2f
                drawRoundRect(
                    brush = Brush.verticalGradient(
                        colors = listOf(
                            Color(0x99FFF6D1),
                            Color.Transparent,
                            Color(0x555E3404),
                        ),
                    ),
                    topLeft = Offset(inset, inset),
                    size = Size(size.width - inset * 2f, size.height - inset * 2f),
                    cornerRadius = CornerRadius(r, r),
                    style = Stroke(width = 1.dp.toPx()),
                )
                if (shouldAnimate && phase in -0.25f..1.35f) {
                    val centerX = size.width * phase
                    val bandW = size.width * 0.34f
                    drawRect(
                        brush = Brush.linearGradient(
                            colors = listOf(
                                Color.Transparent,
                                Color(0x80FFF6D8),
                                Color.Transparent,
                            ),
                            start = Offset(centerX - bandW, 0f),
                            end = Offset(centerX + bandW, size.height),
                        ),
                    )
                }
            }
            .border(0.9.dp, borderCol, shape)
            .padding(horizontal = if (compact) 6.dp else 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        val textSize = if (compact) 8.5.sp else 9.5.sp
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 4.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.GraphicEq,
                contentDescription = null,
                tint = darkInk,
                modifier = Modifier.size(if (compact) 10.dp else 12.dp),
            )
            Text(
                text = label,
                color = darkInk,
                style = TextStyle(
                    fontSize = textSize,
                    lineHeight = textSize,
                    fontWeight = FontWeight.ExtraBold,
                    letterSpacing = 0.3.sp,
                    platformStyle = PlatformTextStyle(includeFontPadding = false),
                    lineHeightStyle = LineHeightStyle(
                        alignment = LineHeightStyle.Alignment.Center,
                        trim = LineHeightStyle.Trim.Both,
                    ),
                ),
                maxLines = 1,
            )
        }
    }
}

@Composable
fun BanksalMeterBar(
    label: String,
    valueText: String,
    ratio: Float,
    fillColor: Color,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val trackMod = if (neu) {
        Modifier
            .fillMaxWidth()
            .height(7.dp)
            .neuRecessed(
                cornerRadius = 4.dp,
                backgroundColor = c.lowest,
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = c.border,
                borderWidth = 0.5.dp,
            )
            .clip(RoundedCornerShape(4.dp))
    } else {
        Modifier
            .fillMaxWidth()
            .height(6.dp)
            .clip(RoundedCornerShape(3.dp))
            .background(c.lowest)
    }
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(label, color = c.soft, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
            Text(valueText, color = c.ink, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
        }
        Box(modifier = trackMod) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(ratio.coerceIn(0f, 1f))
                    .height(if (neu) 7.dp else 6.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(fillColor),
            )
        }
    }
}

@Composable
fun SettingsCategoryRow(
    icon: ImageVector,
    title: String,
    subtitle: String,
    badge: String? = null,
    badgeActive: Boolean = false,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    BanksalCard(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        radius = 16.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val iconTileMod = if (neu) {
                Modifier
                    .size(38.dp)
                    .neuRecessed(
                        cornerRadius = 12.dp,
                        depth = 3.2.dp,
                        backgroundColor = if (badgeActive) c.vaultSoft else (if (c.isDark) c.base else c.lowest),
                        tintOverlay = if (badgeActive) c.vault.copy(alpha = 0.06f) else Color.Transparent,
                        shadowColor = c.neuRecessShadow,
                        highlightColor = c.neuRecessHighlight,
                        borderColor = if (badgeActive) c.vaultBorder else c.border,
                    )
                    .clip(RoundedCornerShape(12.dp))
            } else {
                Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (badgeActive) c.vaultSoft else c.base)
            }
            Box(
                modifier = iconTileMod,
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = if (badgeActive) c.vault else c.accent,
                    modifier = Modifier.size(20.dp),
                )
            }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    color = c.ink,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    color = c.soft,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (!badge.isNullOrBlank()) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (badgeActive) c.vaultSoft else c.base)
                        .border(1.dp, if (badgeActive) c.vaultBorder else c.border, RoundedCornerShape(10.dp))
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                ) {
                    Text(
                        text = badge,
                        color = if (badgeActive) c.vault else c.soft,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
            Icon(
                imageVector = Icons.Rounded.ChevronRight,
                contentDescription = null,
                tint = c.placeholder,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
fun SettingSwitchRow(
    title: String,
    subtitle: String? = null,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    accentVault: Boolean = false,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val activeTrack = if (accentVault) c.vault else c.primary
    val collapseToInfo = !subtitle.isNullOrBlank() && subtitle.length > 46
    var showInfoDialog by remember { mutableStateOf(false) }

    if (showInfoDialog && !subtitle.isNullOrBlank()) {
        AlertDialog(
            onDismissRequest = { showInfoDialog = false },
            containerColor = c.surface,
            title = { Text(title, color = c.ink, fontWeight = FontWeight.Bold, fontSize = 16.sp) },
            text = { Text(subtitle, color = c.soft, fontSize = 13.sp, lineHeight = 19.sp) },
            confirmButton = {
                TextButton(onClick = { showInfoDialog = false }) {
                    Text(if (BanksalTheme.strings.isIndonesian) "Mengerti" else "Got it", color = c.accent, fontWeight = FontWeight.Bold)
                }
            },
        )
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    title,
                    color = c.ink,
                    fontSize = 14.2.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (collapseToInfo) {
                    Box(
                        modifier = Modifier
                            .size(22.dp)
                            .clip(CircleShape)
                            .clickable { showInfoDialog = true },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Info,
                            contentDescription = title,
                            tint = c.placeholder,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
            if (!subtitle.isNullOrBlank() && !collapseToInfo) {
                Text(subtitle, color = c.soft, fontSize = 11.sp, lineHeight = 14.5.sp)
            }
        }
        if (neu) {
            val thumbOffset by animateDpAsState(
                targetValue = if (checked) 28.dp else 4.dp,
                animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
                label = "neuSwitch",
            )
            Box(
                modifier = Modifier
                    .width(58.dp)
                    .height(30.dp)
                    .neuRecessed(
                        cornerRadius = 10.dp,
                        depth = 5.dp,
                        backgroundColor = c.lowest,
                        shadowColor = c.neuRecessShadow,
                        highlightColor = c.neuRecessHighlight,
                        borderColor = if (checked) activeTrack.copy(alpha = 0.55f) else c.borderSolid,
                        borderWidth = 1.1.dp,
                    )
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { onCheckedChange(!checked) },
                contentAlignment = Alignment.CenterStart,
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 9.dp)
                        .height(3.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(if (checked) activeTrack.copy(alpha = 0.35f) else c.borderSolid),
                )
                val thumbMod = if (checked) {
                    Modifier
                        .offset(x = thumbOffset)
                        .width(26.dp)
                        .height(22.dp)
                        .neuPrimary(
                            cornerRadius = 7.dp,
                            elevation = 3.5.dp,
                            accentColor = activeTrack,
                            primaryColor = activeTrack,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                        )
                        .clip(RoundedCornerShape(7.dp))
                } else {
                    Modifier
                        .offset(x = thumbOffset)
                        .width(26.dp)
                        .height(22.dp)
                        .neuRaised(
                            cornerRadius = 7.dp,
                            elevation = 3.5.dp,
                            topColor = c.highest,
                            bottomColor = c.base,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                            rimColor = c.neuRim,
                            borderColor = c.borderSolid,
                        )
                        .clip(RoundedCornerShape(7.dp))
                }
                Box(
                    modifier = thumbMod,
                    contentAlignment = Alignment.Center,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                        Box(
                            modifier = Modifier
                                .width(2.dp)
                                .height(10.dp)
                                .clip(RoundedCornerShape(1.dp))
                                .background(if (checked) c.onPrimary.copy(alpha = 0.55f) else c.soft.copy(alpha = 0.45f)),
                        )
                        Box(
                            modifier = Modifier
                                .width(2.dp)
                                .height(10.dp)
                                .clip(RoundedCornerShape(1.dp))
                                .background(if (checked) c.onPrimary.copy(alpha = 0.55f) else c.soft.copy(alpha = 0.45f)),
                        )
                    }
                }
            }
        } else {
            Switch(
                checked = checked,
                onCheckedChange = onCheckedChange,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = c.onPrimary,
                    checkedTrackColor = activeTrack,
                    uncheckedThumbColor = c.soft,
                    uncheckedTrackColor = c.base,
                    uncheckedBorderColor = c.borderSolid,
                ),
            )
        }
    }
}

@Composable
fun PipelineSpecRow(label: String, value: String, highlight: Boolean = false) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            color = c.placeholder,
            fontSize = 11.sp,
            modifier = Modifier.width(92.dp),
        )
        Spacer(Modifier.width(8.dp))
        Text(
            text = value.ifBlank { "—" },
            color = if (highlight) c.vault else c.ink,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * Tactile action button (primary, secondary, or danger) that automatically switches
 * between bold sculpted Neumorphism and clean flat Default styling.
 */
@Composable
fun BanksalActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    primary: Boolean = false,
    danger: Boolean = false,
    enabled: Boolean = true,
    height: Dp = 42.dp,
    cornerRadius: Dp = 12.dp,
    horizontalPadding: Dp = 14.dp,
    iconTint: Color? = null,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val shape = RoundedCornerShape(cornerRadius)
    val contentColor = when {
        !enabled -> c.placeholder
        primary -> c.onPrimary
        danger -> c.error
        else -> c.ink
    }
    val resolvedIconTint = when {
        !enabled -> c.placeholder
        iconTint != null -> iconTint
        primary -> c.onPrimary
        danger -> c.error
        else -> c.accent
    }
    val border = when {
        !enabled -> c.border
        primary -> Color.Transparent
        danger -> c.error.copy(alpha = 0.62f)
        else -> c.borderSolid
    }
    val surfaceMod = if (neu) {
        when {
            !enabled -> Modifier.neuRecessed(
                cornerRadius = cornerRadius,
                depth = 3.5.dp,
                backgroundColor = c.lowest,
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = c.border,
            )
            primary -> Modifier.neuPrimary(
                cornerRadius = cornerRadius,
                elevation = 6.dp,
                accentColor = c.accent,
                primaryColor = c.primary,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
            )
            else -> Modifier.neuRaised(
                cornerRadius = cornerRadius,
                elevation = 5.5.dp,
                topColor = c.highest,
                bottomColor = c.base,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = border,
                borderWidth = if (danger) 1.2.dp else 1.dp,
            )
        }
    } else {
        Modifier
            .background(if (primary && enabled) c.primary else Color.Transparent, shape)
            .border(
                width = if (primary && enabled) 0.dp else 1.dp,
                color = if (primary && enabled) Color.Transparent else border,
                shape = shape,
            )
    }

    Box(
        modifier = modifier
            .height(height)
            .then(surfaceMod)
            .clip(shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = horizontalPadding),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = resolvedIconTint,
                    modifier = Modifier.size(16.dp),
                )
            }
            Text(
                text = text,
                color = contentColor,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * Tactile selectable card/tile for device pickers, output profiles, and option rows.
 * Renders deeply carved-in when selected and boldly extruded when unselected in Neumorphism mode.
 */
@Composable
fun BanksalSelectableTile(
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    activeBorderColor: Color = BanksalTheme.colors.vault,
    cornerRadius: Dp = 15.dp,
    content: @Composable () -> Unit,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val shape = RoundedCornerShape(cornerRadius)
    val surfaceMod = if (neu) {
        if (selected) {
            Modifier.neuRecessed(
                cornerRadius = cornerRadius,
                depth = 4.5.dp,
                backgroundColor = if (c.isDark) c.low else c.lowest,
                tintOverlay = activeBorderColor.copy(alpha = if (c.isDark) 0.07f else 0.06f),
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = activeBorderColor,
                borderWidth = 1.35.dp,
            )
        } else {
            Modifier.neuRaised(
                cornerRadius = cornerRadius,
                elevation = 4.5.dp,
                topColor = if (c.isDark) c.high else c.highest,
                bottomColor = if (c.isDark) c.surface else c.low,
                shadowColor = c.neuRaiseShadow,
                highlightColor = c.neuRaiseHighlight,
                rimColor = c.neuRim,
                borderColor = c.border,
            )
        }
    } else {
        Modifier
            .background(if (selected) c.surface else c.lowest, shape)
            .border(
                width = if (selected) 1.6.dp else 1.dp,
                color = if (selected) activeBorderColor else c.border,
                shape = shape,
            )
    }
    Box(
        modifier = modifier
            .then(surfaceMod)
            .clip(shape)
            .clickable(onClick = onClick),
    ) {
        content()
    }
}

/**
 * Tactile track row card that matches Desktop's recessed/inset active track treatment
 * when playing (`neuRecessed` + subtle warm accent wash + crisp accent hairline border).
 */
@Composable
fun BanksalTrackCard(
    isActive: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    radius: Dp = 14.dp,
    nestedInCard: Boolean = false,
    content: @Composable () -> Unit,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val shape = RoundedCornerShape(radius)
    if (neu && isActive) {
        Box(
            modifier = modifier
                .neuRecessed(
                    cornerRadius = radius,
                    depth = 4.2.dp,
                    backgroundColor = if (c.isDark) c.low else c.lowest,
                    tintOverlay = c.accent.copy(alpha = if (c.isDark) 0.075f else 0.07f),
                    shadowColor = c.neuRecessShadow,
                    highlightColor = c.neuRecessHighlight,
                    borderColor = c.accentBorder,
                    borderWidth = 1.25.dp,
                )
                .clip(shape)
                .clickable(onClick = onClick),
        ) {
            content()
        }
    } else if (nestedInCard) {
        Box(
            modifier = modifier
                .clip(shape)
                .background(if (isActive) c.accentSoft else Color.Transparent)
                .border(
                    width = if (isActive) 1.4.dp else 0.dp,
                    color = if (isActive) c.accent else Color.Transparent,
                    shape = shape,
                )
                .clickable(onClick = onClick),
        ) {
            content()
        }
    } else {
        BanksalCard(
            modifier = modifier.clickable(onClick = onClick),
            radius = radius,
            backgroundColor = c.surface,
            borderColor = if (isActive) c.accent else c.border,
            borderWidth = if (isActive) 1.5.dp else 1.dp,
            elevation = 1.dp,
        ) {
            content()
        }
    }
}
