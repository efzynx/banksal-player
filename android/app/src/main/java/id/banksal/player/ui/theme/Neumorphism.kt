package id.banksal.player.ui.theme

import android.graphics.Paint
import android.graphics.Path as AndroidPath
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
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Bold tactile Figcraft v2 Neumorphism modifier (raised / extruded surface).
 * Casts dual directional shadows (deep bottom-right drop + crisp top-left lift)
 * plus a convex surface gradient and dual specular/shade inner bevels.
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
    val elevPx = elevation.toPx()
    val blurPx = (elevPx * 1.95f).coerceAtLeast(10f)
    val darkOffset = elevPx * 0.78f
    val lightOffset = -elevPx * 0.62f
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

    // Secondary tight ambient shadow directly beneath the bottom-right lip for crisp physical thickness
    val lipPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = bottomColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                (elevPx * 0.65f).coerceAtLeast(3f),
                darkOffset * 0.42f,
                darkOffset * 0.50f,
                shadowColor.copy(alpha = (shadowColor.alpha * 0.72f).coerceAtMost(0.95f)).toArgb(),
            )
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
        end = Offset(size.width * 0.68f, size.height * 0.68f),
    )
    val shadeBevelBrush = Brush.linearGradient(
        colors = listOf(Color.Transparent, shadowColor.copy(alpha = (shadowColor.alpha * 0.36f).coerceAtMost(0.45f))),
        start = Offset(size.width * 0.38f, size.height * 0.38f),
        end = Offset(size.width, size.height),
    )
    val inset = borderWidth.toPx().coerceAtLeast(1.dp.toPx())
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerRadius = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val outerRadius = CornerRadius(radiusPx, radiusPx)
    val rimStroke = Stroke(width = 1.35.dp.toPx())
    val shadeStroke = Stroke(width = 1.1.dp.toPx())
    val borderStroke = if (borderColor.alpha > 0f && borderWidth > 0.dp) Stroke(width = borderWidth.toPx()) else null

    onDrawBehind {
        if (useShadowLayer && darkPaint != null && lightPaint != null && lipPaint != null) {
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                if (isCircle) {
                    native.drawOval(rectF, darkPaint)
                    native.drawOval(rectF, lipPaint)
                    native.drawOval(rectF, lightPaint)
                } else {
                    native.drawRoundRect(rectF, radiusPx, radiusPx, darkPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, lipPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, lightPaint)
                }
            }
        } else {
            // API 26-27 fallback: multi-layer soft offset shadows
            val steps = 4
            for (i in steps downTo 1) {
                val frac = i / steps.toFloat()
                val alphaScale = (1f - frac * 0.62f) * 0.52f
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

        // Top-left bright specular bevel
        drawRoundRect(
            brush = rimBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerRadius,
            style = rimStroke,
        )

        // Bottom-right subtle depth bevel
        drawRoundRect(
            brush = shadeBevelBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerRadius,
            style = shadeStroke,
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
 * Bold tactile Figcraft v2 Neumorphism modifier (recessed / carved-in well).
 * Uses clipped inverted-frame Gaussian shadow layers on API 28+ for genuine CSS-inset
 * cavity depth on active chips, pressed keycaps, switches, sliders, and selected tiles.
 */
fun Modifier.neuRecessed(
    cornerRadius: Dp = 12.dp,
    depth: Dp = 5.dp,
    backgroundColor: Color,
    shadowColor: Color,
    highlightColor: Color,
    borderColor: Color,
    borderWidth: Dp = 1.dp,
    isCircle: Boolean = false,
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    val depthPx = depth.toPx().coerceAtLeast(3.dp.toPx())
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val clip = Path().apply {
        addRoundRect(RoundRect(rect = Rect(Offset.Zero, size), cornerRadius = corner))
    }

    // Concave floor gradient: slightly deeper shade top-left -> softly lit bottom-right floor
    val concaveFloor = Brush.linearGradient(
        colors = listOf(
            lerp(backgroundColor, shadowColor.copy(alpha = 1f), 0.10f),
            backgroundColor,
            lerp(backgroundColor, highlightColor.copy(alpha = 1f), 0.08f),
        ),
        start = Offset.Zero,
        end = Offset(size.width, size.height),
    )

    // Inverted outer frame path for true blurred inset shadows inside clipPath
    val pad = depthPx * 4f
    val ringPath = if (useShadowLayer) {
        AndroidPath().apply {
            fillType = AndroidPath.FillType.EVEN_ODD
            addRect(-pad, -pad, size.width + pad, size.height + pad, AndroidPath.Direction.CW)
            addRoundRect(
                RectF(0f, 0f, size.width, size.height),
                radiusPx,
                radiusPx,
                AndroidPath.Direction.CCW,
            )
        }
    } else null

    val innerDarkPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = backgroundColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                depthPx * 1.45f,
                depthPx * 0.65f,
                depthPx * 0.65f,
                shadowColor.toArgb(),
            )
        }
    } else null

    val innerLightPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = backgroundColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                depthPx * 1.25f,
                -depthPx * 0.55f,
                -depthPx * 0.55f,
                highlightColor.toArgb(),
            )
        }
    } else null

    // Crisp rim accent strokes inside the cavity (also serves as rich fallback on API 26-27)
    val edgeDarkStroke = Stroke(width = if (useShadowLayer) 2.2.dp.toPx() else 5.dp.toPx())
    val edgeHiStroke = Stroke(width = if (useShadowLayer) 1.8.dp.toPx() else 3.5.dp.toPx())
    val topShadowBrush = Brush.linearGradient(
        colors = listOf(
            shadowColor.copy(alpha = (shadowColor.alpha * if (useShadowLayer) 0.55f else 0.85f).coerceAtMost(0.92f)),
            Color.Transparent,
        ),
        start = Offset.Zero,
        end = Offset(size.width * 0.52f, size.height * 0.52f),
    )
    val bottomHiBrush = Brush.linearGradient(
        colors = listOf(
            Color.Transparent,
            highlightColor.copy(alpha = (highlightColor.alpha * if (useShadowLayer) 0.68f else 0.88f).coerceAtMost(0.95f)),
        ),
        start = Offset(size.width * 0.48f, size.height * 0.48f),
        end = Offset(size.width, size.height),
    )
    val borderStroke = if (borderColor.alpha > 0f && borderWidth > 0.dp) Stroke(width = borderWidth.toPx()) else null

    onDrawWithContent {
        drawRoundRect(brush = concaveFloor, cornerRadius = corner)
        drawContent()
        clipPath(clip) {
            if (useShadowLayer && ringPath != null && innerDarkPaint != null && innerLightPaint != null) {
                drawIntoCanvas { canvas ->
                    val native = canvas.nativeCanvas
                    native.drawPath(ringPath, innerDarkPaint)
                    native.drawPath(ringPath, innerLightPaint)
                }
            }
            drawRoundRect(
                brush = topShadowBrush,
                topLeft = Offset(0.5.dp.toPx(), 0.5.dp.toPx()),
                size = size,
                cornerRadius = corner,
                style = edgeDarkStroke,
            )
            drawRoundRect(
                brush = bottomHiBrush,
                topLeft = Offset(-0.5.dp.toPx(), -0.5.dp.toPx()),
                size = size,
                cornerRadius = corner,
                style = edgeHiStroke,
            )
        }
        if (borderStroke != null) {
            drawRoundRect(color = borderColor, cornerRadius = corner, style = borderStroke)
        }
    }
}

/**
 * Bold tactile primary accent button surface (sculpted convex dome + ambient glow + specular rim).
 */
fun Modifier.neuPrimary(
    cornerRadius: Dp = 14.dp,
    elevation: Dp = 6.dp,
    accentColor: Color,
    primaryColor: Color,
    shadowColor: Color,
    highlightColor: Color = Color(0x66FFFFFF),
    isCircle: Boolean = false,
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    val rectF = RectF(0f, 0f, size.width, size.height)
    val elevPx = elevation.toPx()
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    // Sculpted convex tonal range so primary buttons look 3D molded, never flat
    val convexTop = lerp(accentColor, Color.White, 0.18f)
    val convexBottom = lerp(primaryColor, Color.Black, 0.20f)

    val depthPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = convexBottom.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 1.85f,
                elevPx * 0.72f,
                elevPx * 0.85f,
                shadowColor.toArgb(),
            )
        }
    } else null

    val glowPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 2.2f,
                0f,
                elevPx * 0.65f,
                accentColor.copy(alpha = 0.48f).toArgb(),
            )
        }
    } else null

    val liftPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = convexTop.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 1.35f,
                -elevPx * 0.52f,
                -elevPx * 0.52f,
                highlightColor.toArgb(),
            )
        }
    } else null

    val fillBrush = Brush.linearGradient(
        colors = listOf(convexTop, accentColor, convexBottom),
        start = Offset.Zero,
        end = Offset(size.width, size.height),
    )
    val rimBrush = Brush.linearGradient(
        colors = listOf(Color.White.copy(alpha = 0.48f), Color.Transparent),
        start = Offset.Zero,
        end = Offset(size.width * 0.62f, size.height * 0.62f),
    )
    val bottomBevelBrush = Brush.linearGradient(
        colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.28f)),
        start = Offset(size.width * 0.42f, size.height * 0.42f),
        end = Offset(size.width, size.height),
    )
    val inset = 1.25.dp.toPx()
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerCorner = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val rimStroke = Stroke(width = 1.5.dp.toPx())
    val bottomStroke = Stroke(width = 1.25.dp.toPx())

    onDrawBehind {
        if (useShadowLayer && depthPaint != null && glowPaint != null && liftPaint != null) {
            drawIntoCanvas { canvas ->
                val native = canvas.nativeCanvas
                if (isCircle) {
                    native.drawOval(rectF, depthPaint)
                    native.drawOval(rectF, glowPaint)
                    native.drawOval(rectF, liftPaint)
                } else {
                    native.drawRoundRect(rectF, radiusPx, radiusPx, depthPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, glowPaint)
                    native.drawRoundRect(rectF, radiusPx, radiusPx, liftPaint)
                }
            }
        } else {
            // API 26-27 fallback: soft ambient halo + dark offset
            drawRoundRect(
                color = shadowColor.copy(alpha = shadowColor.alpha * 0.48f),
                topLeft = Offset(3.dp.toPx(), 4.dp.toPx()),
                size = size,
                cornerRadius = corner,
            )
            drawRoundRect(
                color = accentColor.copy(alpha = 0.28f),
                topLeft = Offset(0f, 4.dp.toPx()),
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
        drawRoundRect(
            brush = bottomBevelBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerCorner,
            style = bottomStroke,
        )
    }
}
