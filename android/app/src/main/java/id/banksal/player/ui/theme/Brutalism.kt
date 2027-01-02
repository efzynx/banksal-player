package id.banksal.player.ui.theme

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * High-contrast Brutalism surface modifier: crisp small radius, thick solid border,
 * and zero-blur hard offset shadow. Safe on Android 8.0+.
 */
fun Modifier.brutalSurface(
    fillColor: Color,
    borderColor: Color,
    shadowColor: Color,
    cornerRadius: Dp = 3.dp,
    borderWidth: Dp = 2.dp,
    shadowOffset: Dp = 4.dp,
): Modifier = this
    .drawBehind {
        val off = shadowOffset.toPx()
        val r = cornerRadius.toPx()
        drawRoundRect(
            color = shadowColor,
            topLeft = Offset(off, off),
            size = size,
            cornerRadius = CornerRadius(r, r),
        )
    }
    .background(fillColor, RoundedCornerShape(cornerRadius))
    .border(borderWidth, borderColor, RoundedCornerShape(cornerRadius))
