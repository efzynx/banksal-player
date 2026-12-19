package id.banksal.player.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.normalizeTier
import id.banksal.player.ui.theme.BanksalStrings
import id.banksal.player.ui.theme.BanksalTheme

enum class TierBadgeStyle { FREE, PRO, PREMIUM, OWNER }

fun tierStyleFor(tier: String): TierBadgeStyle = when (normalizeTier(tier)) {
    "premium" -> TierBadgeStyle.PREMIUM
    "pro" -> TierBadgeStyle.PRO
    else -> TierBadgeStyle.FREE
}

fun tierDisplayLabel(tier: String, str: BanksalStrings): String = when (normalizeTier(tier)) {
    "premium" -> str.tierLabelPremium
    "pro" -> str.tierLabelPro
    else -> str.tierLabelFree
}

private data class TierBadgeVisual(
    val brush: Brush,
    val border: Color,
    val foreground: Color,
    val icon: ImageVector?,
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
        TierBadgeStyle.PREMIUM -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(
                    c.accent.copy(alpha = 0.34f),
                    c.accent.copy(alpha = 0.12f),
                    c.surface.copy(alpha = 0.24f),
                ),
            ),
            border = c.accent.copy(alpha = 0.78f),
            foreground = c.accent,
            icon = Icons.Rounded.Verified,
        )
        TierBadgeStyle.OWNER -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(
                    c.vault.copy(alpha = 0.34f),
                    c.accent.copy(alpha = 0.18f),
                    c.surface.copy(alpha = 0.20f),
                ),
            ),
            border = c.vault.copy(alpha = 0.72f),
            foreground = c.vault,
            icon = Icons.Rounded.Verified,
        )
        TierBadgeStyle.PRO -> TierBadgeVisual(
            brush = Brush.linearGradient(
                listOf(c.vaultSoft, c.vault.copy(alpha = 0.08f)),
            ),
            border = c.vaultBorder,
            foreground = c.vault,
            icon = Icons.Rounded.Verified,
        )
        TierBadgeStyle.FREE -> TierBadgeVisual(
            brush = Brush.linearGradient(listOf(c.base, c.low)),
            border = c.borderSolid,
            foreground = c.soft,
            icon = null,
        )
    }

    Row(
        modifier = modifier
            .clip(shape)
            .background(visual.brush, shape)
            .border(1.dp, visual.border, shape)
            .padding(
                horizontal = if (compact) 7.dp else 9.dp,
                vertical = if (compact) 1.5.dp else 2.5.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 4.dp),
    ) {
        val icon = visual.icon
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = visual.foreground,
                modifier = Modifier.size(if (compact) 11.dp else 12.dp),
            )
        }
        Text(
            text = label,
            color = visual.foreground,
            fontSize = if (compact) 8.5.sp else 9.5.sp,
            fontWeight = FontWeight.ExtraBold,
            letterSpacing = 0.7.sp,
            maxLines = 1,
        )
    }
}
