package id.banksal.player.ui.theme

import android.graphics.Paint
import android.graphics.RectF
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Tactile Figcraft v2 Neumorphism modifier (raised surface) — Android 11+ hardware-accelerated.
 * Draws dual directional soft shadows (bottom-right depth + top-left light highlight),
 * subtle diagonal bevel gradient, and thin specular rim.
 */
fun Modifier.neuRaised(
    cornerRadius: Dp = 20.dp,
    elevation: Dp = 6.dp,
    topColor: Color,
    bottomColor: Color,
    shadowColor: Color,
    highlightColor: Color,
    rimColor: Color,
    borderColor: Color,
    borderWidth: Dp = 1.dp,
    isCircle: Boolean = false,
): Modifier = this.drawBehind {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val blurPx = (elevation.toPx() * 1.9f).coerceAtLeast(4f)
    val darkOffset = elevation.toPx() * 0.72f
    val lightOffset = -elevation.toPx() * 0.52f
    val rectF = RectF(0f, 0f, size.width, size.height)

    drawIntoCanvas { canvas ->
        val native = canvas.nativeCanvas

        val darkPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = bottomColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(blurPx, darkOffset, darkOffset, shadowColor.toArgb())
        }
        val lightPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = topColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(blurPx * 0.85f, lightOffset, lightOffset, highlightColor.toArgb())
        }

        if (isCircle) {
            native.drawOval(rectF, darkPaint)
            native.drawOval(rectF, lightPaint)
        } else {
            native.drawRoundRect(rectF, radiusPx, radiusPx, darkPaint)
            native.drawRoundRect(rectF, radiusPx, radiusPx, lightPaint)
        }
    }

    // Diagonal raised surface gradient
    drawRoundRect(
        brush = Brush.linearGradient(
            colors = listOf(topColor, bottomColor),
            start = Offset.Zero,
            end = Offset(size.width, size.height),
        ),
        cornerRadius = CornerRadius(radiusPx, radiusPx),
    )

    // Top-left specular inner rim
    val inset = borderWidth.toPx().coerceAtLeast(1f)
    drawRoundRect(
        brush = Brush.linearGradient(
            colors = listOf(rimColor, Color.Transparent),
            start = Offset.Zero,
            end = Offset(size.width * 0.65f, size.height * 0.65f),
        ),
        topLeft = Offset(inset, inset),
        size = size.copy(
            width = (size.width - inset * 2f).coerceAtLeast(0f),
            height = (size.height - inset * 2f).coerceAtLeast(0f),
        ),
        cornerRadius = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f)),
        style = Stroke(width = 1.dp.toPx()),
    )

    if (borderColor.alpha > 0f && borderWidth > 0.dp) {
        drawRoundRect(
            color = borderColor,
            cornerRadius = CornerRadius(radiusPx, radiusPx),
            style = Stroke(width = borderWidth.toPx()),
        )
    }
}

/**
 * Tactile Figcraft v2 Neumorphism modifier (recessed / pressed-in well).
 * Ideal for active chips, pressed keycaps, recessed meter tracks, and input fields.
 */
fun Modifier.neuRecessed(
    cornerRadius: Dp = 12.dp,
    backgroundColor: Color,
    shadowColor: Color,
    highlightColor: Color,
    borderColor: Color,
    borderWidth: Dp = 1.dp,
    isCircle: Boolean = false,
): Modifier = this.drawWithContent {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()

    // Base recessed well fill
    drawRoundRect(
        color = backgroundColor,
        cornerRadius = CornerRadius(radiusPx, radiusPx),
    )

    drawContent()

    // Clipped inner top-left dark bevel + bottom-right highlight bevel
    val clip = Path().apply {
        addRoundRect(
            RoundRect(
                rect = Rect(Offset.Zero, size),
                cornerRadius = CornerRadius(radiusPx, radiusPx),
            ),
        )
    }
    clipPath(clip) {
        val strokePx = 4.dp.toPx()
        drawRoundRect(
            brush = Brush.linearGradient(
                colors = listOf(shadowColor.copy(alpha = shadowColor.alpha * 0.72f), Color.Transparent),
                start = Offset.Zero,
                end = Offset(size.width * 0.55f, size.height * 0.55f),
            ),
            topLeft = Offset(-strokePx * 0.35f, -strokePx * 0.35f),
            size = size.copy(
                width = size.width + strokePx * 0.7f,
                height = size.height + strokePx * 0.7f,
            ),
            cornerRadius = CornerRadius(radiusPx, radiusPx),
            style = Stroke(width = strokePx),
        )
        drawRoundRect(
            brush = Brush.linearGradient(
                colors = listOf(Color.Transparent, highlightColor.copy(alpha = highlightColor.alpha * 0.75f)),
                start = Offset(size.width * 0.45f, size.height * 0.45f),
                end = Offset(size.width, size.height),
            ),
            topLeft = Offset(-strokePx * 0.2f, -strokePx * 0.2f),
            size = size.copy(
                width = size.width + strokePx * 0.4f,
                height = size.height + strokePx * 0.4f,
            ),
            cornerRadius = CornerRadius(radiusPx, radiusPx),
            style = Stroke(width = 2.dp.toPx()),
        )
    }

    if (borderColor.alpha > 0f && borderWidth > 0.dp) {
        drawRoundRect(
            color = borderColor,
            cornerRadius = CornerRadius(radiusPx, radiusPx),
            style = Stroke(width = borderWidth.toPx()),
        )
    }
}

/**
 * Tactile primary accent button surface (warm ambient glow + specular rim).
 */
fun Modifier.neuPrimary(
    cornerRadius: Dp = 14.dp,
    accentColor: Color,
    primaryColor: Color,
    shadowColor: Color,
    isCircle: Boolean = false,
): Modifier = this.drawBehind {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val rectF = RectF(0f, 0f, size.width, size.height)

    drawIntoCanvas { canvas ->
        val native = canvas.nativeCanvas
        val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                12.dp.toPx(),
                0f,
                4.dp.toPx(),
                accentColor.copy(alpha = 0.38f).toArgb(),
            )
        }
        val depthPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                8.dp.toPx(),
                3.dp.toPx(),
                3.dp.toPx(),
                shadowColor.toArgb(),
            )
        }
        if (isCircle) {
            native.drawOval(rectF, depthPaint)
            native.drawOval(rectF, glowPaint)
        } else {
            native.drawRoundRect(rectF, radiusPx, radiusPx, depthPaint)
            native.drawRoundRect(rectF, radiusPx, radiusPx, glowPaint)
        }
    }

    drawRoundRect(
        brush = Brush.linearGradient(
            colors = listOf(accentColor, primaryColor),
            start = Offset.Zero,
            end = Offset(size.width, size.height),
        ),
        cornerRadius = CornerRadius(radiusPx, radiusPx),
    )

    drawRoundRect(
        brush = Brush.linearGradient(
            colors = listOf(Color.White.copy(alpha = 0.32f), Color.Transparent),
            start = Offset.Zero,
            end = Offset(size.width * 0.6f, size.height * 0.6f),
        ),
        topLeft = Offset(1.dp.toPx(), 1.dp.toPx()),
        size = size.copy(
            width = (size.width - 2.dp.toPx()).coerceAtLeast(0f),
            height = (size.height - 2.dp.toPx()).coerceAtLeast(0f),
        ),
        cornerRadius = CornerRadius((radiusPx - 1.dp.toPx()).coerceAtLeast(0f), (radiusPx - 1.dp.toPx()).coerceAtLeast(0f)),
        style = Stroke(width = 1.dp.toPx()),
    )
}
