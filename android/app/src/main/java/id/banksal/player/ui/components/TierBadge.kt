package id.banksal.player.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.normalizeTier
import id.banksal.player.ui.theme.BanksalStrings
import id.banksal.player.ui.theme.BanksalTheme

enum class TierBadgeStyle { FREE, PRO, PREMIUM, EMERALD, VIOLET, ROSE, OWNER }

fun tierStyleFor(tier: String, color: String = ""): TierBadgeStyle {
    when (color.trim().lowercase()) {
        "gold" -> return TierBadgeStyle.PREMIUM
        "blue" -> return TierBadgeStyle.PRO
        "emerald" -> return TierBadgeStyle.EMERALD
        "violet" -> return TierBadgeStyle.VIOLET
        "rose" -> return TierBadgeStyle.ROSE
        "neutral" -> return TierBadgeStyle.FREE
    }
    return when (normalizeTier(tier)) {
        "premium" -> TierBadgeStyle.PREMIUM
        "pro" -> TierBadgeStyle.PRO
        else -> TierBadgeStyle.FREE
    }
}

fun tierDisplayLabel(tier: String, str: BanksalStrings, customName: String = ""): String {
    if (customName.isNotBlank()) return customName.trim().uppercase()
    return when (val norm = normalizeTier(tier)) {
        "premium" -> str.tierLabelPremium
        "pro" -> str.tierLabelPro
        "free" -> str.tierLabelFree
        else -> norm.uppercase()
    }
}

private data class TierBadgeVisual(
    val brush: Brush,
    val border: Color,
    val foreground: Color,
    val topRim: Color,
    val hasSheen: Boolean,
)

@Composable
fun TierBadge(
    label: String,
    style: TierBadgeStyle = TierBadgeStyle.FREE,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
) {
    val c = BanksalTheme.colors
    val shape = RoundedCornerShape(999.dp)

    val visual = when (style) {
        // PREMIUM / VVIP — Brushed Champagne Gold Foil (matches Desktop TierBadge.svelte)
        TierBadgeStyle.PREMIUM -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(
                    Color(0xFFF7D996),
                    Color(0xFFDFA145),
                    Color(0xFFAD6F1E),
                ),
            ),
            border = Color(0xB8FFECB3),
            foreground = Color(0xFF1C1205),
            topRim = Color(0xA6FFFAE8),
            hasSheen = true,
        )
        // PRO — Royal Sapphire / Crystal Indigo
        TierBadgeStyle.PRO -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(
                    Color(0xFF2B5BE8),
                    Color(0xFF4B3FE0),
                    Color(0xFF1D3FB8),
                ),
            ),
            border = Color(0x8C93C5FD),
            foreground = Color(0xFFEFF6FF),
            topRim = Color(0x61FFFFFF),
            hasSheen = true,
        )
        // EMERALD — Satin Emerald
        TierBadgeStyle.EMERALD -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(Color(0xFF10B981), Color(0xFF059669)),
            ),
            border = Color(0x886EE7B7),
            foreground = Color(0xFFECFDF5),
            topRim = Color(0x55FFFFFF),
            hasSheen = true,
        )
        // VIOLET — Velvet Violet
        TierBadgeStyle.VIOLET -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(Color(0xFF8B5CF6), Color(0xFF6D28D9)),
            ),
            border = Color(0x88C4B5FD),
            foreground = Color(0xFFF5F3FF),
            topRim = Color(0x55FFFFFF),
            hasSheen = true,
        )
        // ROSE — Crimson Rose
        TierBadgeStyle.ROSE -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(Color(0xFFF43F5E), Color(0xFFBE123C)),
            ),
            border = Color(0x88FDA4AF),
            foreground = Color(0xFFFFF1F2),
            topRim = Color(0x55FFFFFF),
            hasSheen = true,
        )
        // OWNER — Obsidian Emerald-Jade Royal Seal
        TierBadgeStyle.OWNER -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(
                    Color(0xFF165E4A),
                    Color(0xFF1E8165),
                    Color(0xFF104537),
                ),
            ),
            border = Color(0x8586EFCA),
            foreground = Color(0xFFD4FCE9),
            topRim = Color(0x57C3FFE8),
            hasSheen = false,
        )
        // FREE — Brushed Satin Platinum / Silver
        TierBadgeStyle.FREE -> if (c.isDark) {
            TierBadgeVisual(
                brush = Brush.linearGradient(
                    listOf(Color(0x33A4AEBA), Color(0x24707884)),
                ),
                border = Color(0x52BCC6D2),
                foreground = c.soft,
                topRim = Color(0x29FFFFFF),
                hasSheen = false,
            )
        } else {
            TierBadgeVisual(
                brush = Brush.linearGradient(
                    listOf(Color(0xFFEDF2F0), Color(0xFFD8E1DD)),
                ),
                border = Color(0x474F5A56),
                foreground = Color(0xFF42504C),
                topRim = Color(0xD9FFFFFF),
                hasSheen = false,
            )
        }
    }

    val sheenProgress = if (visual.hasSheen) {
        val transition = rememberInfiniteTransition(label = "tierSheen")
        val p by transition.animateFloat(
            initialValue = -0.6f,
            targetValue = 1.8f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 4600, easing = LinearEasing),
                repeatMode = RepeatMode.Restart,
            ),
            label = "sheenX",
        )
        p
    } else {
        -1f
    }

    Box(
        modifier = modifier
            .height(if (compact) 20.dp else 24.dp)
            .clip(shape)
            .background(visual.brush, shape)
            .drawWithContent {
                drawContent()
                // Subtle top specular highlight line
                drawLine(
                    color = visual.topRim,
                    start = Offset(size.height * 0.45f, 1.dp.toPx()),
                    end = Offset(size.width - size.height * 0.45f, 1.dp.toPx()),
                    strokeWidth = 1.dp.toPx(),
                )
                // Metallic diagonal sheen sweep for PRO & PREMIUM
                if (visual.hasSheen && sheenProgress in -0.25f..1.35f) {
                    val centerX = size.width * sheenProgress
                    val bandW = size.width * 0.34f
                    drawRect(
                        brush = Brush.linearGradient(
                            colors = listOf(
                                Color.Transparent,
                                Color.White.copy(alpha = 0.28f),
                                Color.Transparent,
                            ),
                            start = Offset(centerX - bandW, 0f),
                            end = Offset(centerX + bandW, size.height),
                        ),
                    )
                }
            }
            .border(1.dp, visual.border, shape)
            .padding(
                start = if (compact) 6.dp else 8.dp,
                end = if (compact) 7.dp else 10.dp,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (compact) 4.dp else 5.dp),
        ) {
            val emblemSize = if (compact) 11.dp else 12.5.dp
            Canvas(modifier = Modifier.size(emblemSize)) {
                drawTierEmblem(style = style, tint = visual.foreground)
            }
            Text(
                text = label,
                color = visual.foreground,
                fontSize = if (compact) 8.5.sp else 9.5.sp,
                fontWeight = FontWeight.ExtraBold,
                letterSpacing = if (compact) 0.6.sp else 0.8.sp,
                maxLines = 1,
            )
        }
    }
}

private fun DrawScope.drawTierEmblem(style: TierBadgeStyle, tint: Color) {
    val w = size.width
    val h = size.height
    val sx = w / 24f
    val sy = h / 24f

    when (style) {
        TierBadgeStyle.PREMIUM -> {
            // Crown emblem (matches Desktop TierBadge.svelte)
            val crown = Path().apply {
                moveTo(3f * sx, 17f * sy)
                lineTo(4.6f * sx, 7.8f * sy)
                lineTo(9.2f * sx, 11.9f * sy)
                lineTo(12f * sx, 5.5f * sy)
                lineTo(14.8f * sx, 11.9f * sy)
                lineTo(19.4f * sx, 7.8f * sy)
                lineTo(21f * sx, 17f * sy)
                close()
            }
            drawPath(crown, color = tint)
            drawRect(
                color = tint,
                topLeft = Offset(4f * sx, 19f * sy),
                size = androidx.compose.ui.geometry.Size(16f * sx, 2f * sy),
            )
        }
        TierBadgeStyle.PRO,
        TierBadgeStyle.EMERALD,
        TierBadgeStyle.VIOLET,
        TierBadgeStyle.ROSE -> {
            // Faceted diamond emblem
            val diamond = Path().apply {
                moveTo(6f * sx, 3f * sy)
                lineTo(18f * sx, 3f * sy)
                lineTo(22f * sx, 9f * sy)
                lineTo(12f * sx, 21f * sy)
                lineTo(2f * sx, 9f * sy)
                close()
            }
            drawPath(diamond, color = tint)
        }
        TierBadgeStyle.OWNER -> {
            // Royal shield emblem
            val shield = Path().apply {
                moveTo(12f * sx, 2f * sy)
                lineTo(20f * sx, 5.5f * sy)
                lineTo(20f * sx, 11.5f * sy)
                cubicTo(20f * sx, 16.5f * sy, 16.6f * sx, 20.6f * sy, 12f * sx, 22f * sy)
                cubicTo(7.4f * sx, 20.6f * sy, 4f * sx, 16.5f * sy, 4f * sx, 11.5f * sy)
                lineTo(4f * sx, 5.5f * sy)
                close()
            }
            drawPath(shield, color = tint)
        }
        TierBadgeStyle.FREE -> {
            // Vinyl ring emblem
            drawCircle(
                color = tint,
                radius = 9f * sx,
                style = androidx.compose.ui.graphics.drawscope.Stroke(width = 2.6f * sx),
            )
            drawCircle(
                color = tint,
                radius = 2.6f * sx,
            )
        }
    }
}
