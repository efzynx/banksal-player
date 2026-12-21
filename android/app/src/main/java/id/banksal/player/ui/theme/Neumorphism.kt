package id.banksal.player.ui.theme

import android.graphics.Paint
import android.graphics.RectF
import android.os.Build
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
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
 * Tactile Figcraft v2 Neumorphism modifier (raised surface).
 * Uses hardware-accelerated Paint.setShadowLayer on API 28+ (Android 9+) and
 * layered soft offset shadows on API 26-27 (Android 8.x), caching Paint/Brush allocations.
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
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val blurPx = (elevation.toPx() * 1.9f).coerceAtLeast(4f)
    val darkOffset = elevation.toPx() * 0.72f
    val lightOffset = -elevation.toPx() * 0.52f
    val rectF = RectF(0f, 0f, size.width, size.height)
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val darkPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = bottomColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(blurPx, darkOffset, darkOffset, shadowColor.toArgb())
        }
    } else null

    val lightPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = topColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(blurPx * 0.85f, lightOffset, lightOffset, highlightColor.toArgb())
        }
    } else null

    val surfaceBrush = Brush.linearGradient(
        colors = listOf(topColor, bottomColor),
        start = Offset.Zero,
        end = Offset(size.width, size.height),
    )
    val rimBrush = Brush.linearGradient(
        colors = listOf(rimColor, Color.Transparent),
        start = Offset.Zero,
        end = Offset(size.width * 0.65f, size.height * 0.65f),
    )
    val inset = borderWidth.toPx().coerceAtLeast(1f)
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerRadius = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val outerRadius = CornerRadius(radiusPx, radiusPx)
    val rimStroke = Stroke(width = 1.dp.toPx())
    val borderStroke = if (borderColor.alpha > 0f && borderWidth > 0.dp) Stroke(width = borderWidth.toPx()) else null

    onDrawBehind {
        if (useShadowLayer && darkPaint != null && lightPaint != null) {
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                if (isCircle) {
                    native.drawOval(rectF, darkPaint)
                    native.drawOval(rectF, lightPaint)
                } else {
                    native.drawRoundRect(rectF, radiusPx, radiusPx, darkPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, lightPaint)
                }
            }
        } else {
            // API 26-27 fallback: multi-layer soft offset shadows
            val steps = 3
            for (i in steps downTo 1) {
                val frac = i / steps.toFloat()
                val alphaScale = (1f - frac * 0.65f) * 0.42f
                val dOff = darkOffset * frac * 1.15f
                val lOff = lightOffset * frac * 1.15f
                drawRoundRect(
                    color = shadowColor.copy(alpha = shadowColor.alpha * alphaScale),
                    topLeft = Offset(dOff, dOff),
                    size = size,
                    cornerRadius = outerRadius,
                )
                drawRoundRect(
                    color = highlightColor.copy(alpha = highlightColor.alpha * alphaScale),
                    topLeft = Offset(lOff, lOff),
                    size = size,
                    cornerRadius = outerRadius,
                )
            }
        }

        drawRoundRect(brush = surfaceBrush, cornerRadius = outerRadius)

        drawRoundRect(
            brush = rimBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerRadius,
            style = rimStroke,
        )

        if (borderStroke != null) {
            drawRoundRect(
                color = borderColor,
                cornerRadius = outerRadius,
                style = borderStroke,
            )
        }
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
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    val clip = Path().apply {
        addRoundRect(RoundRect(rect = Rect(Offset.Zero, size), cornerRadius = corner))
    }
    val strokePx = 4.dp.toPx()
    val topShadowBrush = Brush.linearGradient(
        colors = listOf(shadowColor.copy(alpha = shadowColor.alpha * 0.72f), Color.Transparent),
        start = Offset.Zero,
        end = Offset(size.width * 0.55f, size.height * 0.55f),
    )
    val bottomHiBrush = Brush.linearGradient(
        colors = listOf(Color.Transparent, highlightColor.copy(alpha = highlightColor.alpha * 0.75f)),
        start = Offset(size.width * 0.45f, size.height * 0.45f),
        end = Offset(size.width, size.height),
    )
    val shadowStroke = Stroke(width = strokePx)
    val hiStroke = Stroke(width = 2.dp.toPx())
    val borderStroke = if (borderColor.alpha > 0f && borderWidth > 0.dp) Stroke(width = borderWidth.toPx()) else null

    onDrawWithContent {
        drawRoundRect(color = backgroundColor, cornerRadius = corner)
        drawContent()
        clipPath(clip) {
            drawRoundRect(
                brush = topShadowBrush,
                topLeft = Offset(-strokePx * 0.35f, -strokePx * 0.35f),
                size = size.copy(
                    width = size.width + strokePx * 0.7f,
                    height = size.height + strokePx * 0.7f,
                ),
                cornerRadius = corner,
                style = shadowStroke,
            )
            drawRoundRect(
                brush = bottomHiBrush,
                topLeft = Offset(-strokePx * 0.2f, -strokePx * 0.2f),
                size = size.copy(
                    width = size.width + strokePx * 0.4f,
                    height = size.height + strokePx * 0.4f,
                ),
                cornerRadius = corner,
                style = hiStroke,
            )
        }
        if (borderStroke != null) {
            drawRoundRect(color = borderColor, cornerRadius = corner, style = borderStroke)
        }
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
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    val rectF = RectF(0f, 0f, size.width, size.height)
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val glowPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                12.dp.toPx(),
                0f,
                4.dp.toPx(),
                accentColor.copy(alpha = 0.38f).toArgb(),
            )
        }
    } else null

    val depthPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                8.dp.toPx(),
                3.dp.toPx(),
                3.dp.toPx(),
                shadowColor.toArgb(),
            )
        }
    } else null

    val fillBrush = Brush.linearGradient(
        colors = listOf(accentColor, primaryColor),
        start = Offset.Zero,
        end = Offset(size.width, size.height),
    )
    val rimBrush = Brush.linearGradient(
        colors = listOf(Color.White.copy(alpha = 0.32f), Color.Transparent),
        start = Offset.Zero,
        end = Offset(size.width * 0.6f, size.height * 0.6f),
    )
    val inset = 1.dp.toPx()
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerCorner = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val rimStroke = Stroke(width = inset)

    onDrawBehind {
        if (useShadowLayer && depthPaint != null && glowPaint != null) {
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                if (isCircle) {
                    native.drawOval(rectF, depthPaint)
                    native.drawOval(rectF, glowPaint)
                } else {
                    native.drawRoundRect(rectF, radiusPx, radiusPx, depthPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, glowPaint)
                }
            }
        } else {
            // API 26-27 fallback: soft accent ambient halo + dark offset
            drawRoundRect(
                color = shadowColor.copy(alpha = shadowColor.alpha * 0.32f),
                topLeft = Offset(2.dp.toPx(), 3.dp.toPx()),
                size = size,
                cornerRadius = corner,
            )
            drawRoundRect(
                color = accentColor.copy(alpha = 0.22f),
                topLeft = Offset(0f, 3.dp.toPx()),
                size = size,
                cornerRadius = corner,
            )
        }

        drawRoundRect(brush = fillBrush, cornerRadius = corner)
        drawRoundRect(
            brush = rimBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerCorner,
            style = rimStroke,
        )
    }
}
