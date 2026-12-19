package id.banksal.player.ui.components

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import id.banksal.player.ui.theme.BanksalTheme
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

@Composable
fun PillChip(
    label: String,
    active: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    activeColor: Color = BanksalTheme.colors.accent,
) {
    val c = BanksalTheme.colors
    val bg = if (active) activeColor.copy(alpha = 0.18f) else c.base
    val border = if (active) activeColor.copy(alpha = 0.65f) else c.border
    val txt = if (active) activeColor else c.soft
    Box(
        modifier = modifier
            .height(34.dp)
            .clip(RoundedCornerShape(11.dp))
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(11.dp))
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
    val bg = when {
        primary -> c.primary
        active -> c.accentSoft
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
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(bg)
            .border(1.dp, border, CircleShape)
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
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(cornerRadius))
            .background(c.base),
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

@Composable
fun BanksalMeterBar(
    label: String,
    valueText: String,
    ratio: Float,
    fillColor: Color,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(label, color = c.soft, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
            Text(valueText, color = c.ink, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(3.dp))
                .background(c.lowest),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(ratio.coerceIn(0f, 1f))
                    .height(6.dp)
                    .clip(RoundedCornerShape(3.dp))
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
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (badgeActive) c.vaultSoft else c.base),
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
    val activeTrack = if (accentVault) c.vault else c.primary
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            if (!subtitle.isNullOrBlank()) {
                Text(subtitle, color = c.soft, fontSize = 10.5.sp, lineHeight = 14.sp)
            }
        }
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
