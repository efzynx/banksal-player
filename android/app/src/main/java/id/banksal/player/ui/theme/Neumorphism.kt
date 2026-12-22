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
 * Tactile Figcraft v2 Neumorphism modifier (raised / extruded surface).
 * Mirrors Desktop's soft-tactile matte Hi-Fi lighting: balanced directional drop +
 * subtle top-left lift with contained blur spread so scroll boundaries don't hard-clip.
 */
fun Modifier.neuRaised(
    cornerRadius: Dp = 20.dp,
    elevation: Dp = 5.5.dp,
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
    // Keep blur & highlight offset tight enough that adjacent cards & scroll edges stay crisp
    val darkBlurPx = (elevPx * 1.65f).coerceIn(6f, 18.dp.toPx())
    val lightBlurPx = (elevPx * 1.25f).coerceIn(5f, 12.dp.toPx())
    val darkOffset = elevPx * 0.68f
    val lightOffset = -elevPx * 0.44f
    val rectF = RectF(0f, 0f, size.width, size.height)
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val darkPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = bottomColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(darkBlurPx, darkOffset, darkOffset, shadowColor.toArgb())
        }
    } else null

    val lightPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = topColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(lightBlurPx, lightOffset, lightOffset, highlightColor.toArgb())
        }
    } else null

    // Secondary tight contact shadow directly under bottom-right lip for tactile depth
    val lipPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = bottomColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                (elevPx * 0.52f).coerceAtLeast(2.5f),
                darkOffset * 0.36f,
                darkOffset * 0.44f,
                shadowColor.copy(alpha = (shadowColor.alpha * 0.62f).coerceAtMost(0.85f)).toArgb(),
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
        end = Offset(size.width * 0.65f, size.height * 0.65f),
    )
    val shadeBevelBrush = Brush.linearGradient(
        colors = listOf(Color.Transparent, shadowColor.copy(alpha = (shadowColor.alpha * 0.28f).coerceAtMost(0.32f))),
        start = Offset(size.width * 0.42f, size.height * 0.42f),
        end = Offset(size.width, size.height),
    )
    val inset = borderWidth.toPx().coerceAtLeast(1.dp.toPx())
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerRadius = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val outerRadius = CornerRadius(radiusPx, radiusPx)
    val rimStroke = Stroke(width = 1.15.dp.toPx())
    val shadeStroke = Stroke(width = 0.95.dp.toPx())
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
            val steps = 4
            for (i in steps downTo 1) {
                val frac = i / steps.toFloat()
                val alphaScale = (1f - frac * 0.62f) * 0.48f
                val dOff = darkOffset * frac * 1.1f
                val lOff = lightOffset * frac * 1.1f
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

        // Delicate top-left specular bevel
        drawRoundRect(
            brush = rimBrush,
            topLeft = Offset(inset, inset),
            size = innerSize,
            cornerRadius = innerRadius,
            style = rimStroke,
        )

        // Subtle bottom-right depth bevel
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
 * Tactile Figcraft v2 Neumorphism modifier (inset / recessed / debossed well).
 * Scales inner shadow proportionally to element dimensions so small icon tiles and
 * wide track rows alike get clean, refined Desktop-matched inset depth without blackening.
 */
fun Modifier.neuRecessed(
    cornerRadius: Dp = 12.dp,
    depth: Dp = 4.5.dp,
    backgroundColor: Color,
    shadowColor: Color,
    highlightColor: Color,
    borderColor: Color,
    borderWidth: Dp = 1.dp,
    tintOverlay: Color = Color.Transparent,
    isCircle: Boolean = false,
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    // Scale recess depth proportionally to element height/width so 36dp icon tiles stay crisp
    val maxProportionalDepth = (size.minDimension * 0.135f).coerceAtLeast(2.2.dp.toPx())
    val depthPx = depth.toPx().coerceIn(2.2.dp.toPx(), maxProportionalDepth)
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val clip = Path().apply {
        addRoundRect(RoundRect(rect = Rect(Offset.Zero, size), cornerRadius = corner))
    }

    // Gentle concave floor gradient (avoids crushing dark matte surfaces into pitch black)
    val floorDarkness = if (backgroundColor.red < 0.25f) 0.03f else 0.06f
    val floorLift = if (backgroundColor.red < 0.25f) 0.035f else 0.06f
    val concaveFloor = Brush.linearGradient(
        colors = listOf(
            lerp(backgroundColor, shadowColor.copy(alpha = 1f), floorDarkness),
            backgroundColor,
            lerp(backgroundColor, highlightColor.copy(alpha = 1f), floorLift),
        ),
        start = Offset.Zero,
        end = Offset(size.width, size.height),
    )

    // Inverted outer frame path for true Gaussian inset shadows inside clipPath
    val pad = depthPx * 4.5f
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
                depthPx * 0.62f,
                depthPx * 0.62f,
                shadowColor.toArgb(),
            )
        }
    } else null

    val innerLightPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = backgroundColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                depthPx * 1.15f,
                -depthPx * 0.48f,
                -depthPx * 0.48f,
                highlightColor.toArgb(),
            )
        }
    } else null

    // Fallback directional strokes only on API 26-27 (API 28+ relies purely on clean Gaussian inset)
    val fallbackDarkStroke = if (!useShadowLayer) Stroke(width = 4.5.dp.toPx()) else null
    val fallbackHiStroke = if (!useShadowLayer) Stroke(width = 3.dp.toPx()) else null
    val topShadowBrush = if (!useShadowLayer) {
        Brush.linearGradient(
            colors = listOf(shadowColor.copy(alpha = (shadowColor.alpha * 0.8f).coerceAtMost(0.9f)), Color.Transparent),
            start = Offset.Zero,
            end = Offset(size.width * 0.5f, size.height * 0.5f),
        )
    } else null
    val bottomHiBrush = if (!useShadowLayer) {
        Brush.linearGradient(
            colors = listOf(Color.Transparent, highlightColor.copy(alpha = (highlightColor.alpha * 0.85f).coerceAtMost(0.92f))),
            start = Offset(size.width * 0.5f, size.height * 0.5f),
            end = Offset(size.width, size.height),
        )
    } else null
    val borderStroke = if (borderColor.alpha > 0f && borderWidth > 0.dp) Stroke(width = borderWidth.toPx()) else null

    onDrawWithContent {
        drawRoundRect(brush = concaveFloor, cornerRadius = corner)
        if (tintOverlay.alpha > 0f) {
            drawRoundRect(color = tintOverlay, cornerRadius = corner)
        }
        drawContent()
        clipPath(clip) {
            if (useShadowLayer && ringPath != null && innerDarkPaint != null && innerLightPaint != null) {
                drawIntoCanvas { canvas ->
                    val native = canvas.nativeCanvas
                    native.drawPath(ringPath, innerDarkPaint)
                    native.drawPath(ringPath, innerLightPaint)
                }
            } else if (topShadowBrush != null && bottomHiBrush != null && fallbackDarkStroke != null && fallbackHiStroke != null) {
                drawRoundRect(
                    brush = topShadowBrush,
                    topLeft = Offset(0.5.dp.toPx(), 0.5.dp.toPx()),
                    size = size,
                    cornerRadius = corner,
                    style = fallbackDarkStroke,
                )
                drawRoundRect(
                    brush = bottomHiBrush,
                    topLeft = Offset(-0.5.dp.toPx(), -0.5.dp.toPx()),
                    size = size,
                    cornerRadius = corner,
                    style = fallbackHiStroke,
                )
            }
        }
        if (borderStroke != null) {
            drawRoundRect(color = borderColor, cornerRadius = corner, style = borderStroke)
        }
    }
}

/**
 * Tactile primary accent button surface (sculpted convex dome + warm ambient glow + specular rim).
 */
fun Modifier.neuPrimary(
    cornerRadius: Dp = 14.dp,
    elevation: Dp = 5.5.dp,
    accentColor: Color,
    primaryColor: Color,
    shadowColor: Color,
    highlightColor: Color = Color(0x44FFFFFF),
    isCircle: Boolean = false,
): Modifier = this.drawWithCache {
    val radiusPx = if (isCircle) size.minDimension / 2f else cornerRadius.toPx()
    val corner = CornerRadius(radiusPx, radiusPx)
    val rectF = RectF(0f, 0f, size.width, size.height)
    val elevPx = elevation.toPx()
    val useShadowLayer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P

    val convexTop = lerp(accentColor, Color.White, 0.14f)
    val convexBottom = lerp(primaryColor, Color.Black, 0.16f)

    val depthPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = convexBottom.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 1.65f,
                elevPx * 0.62f,
                elevPx * 0.72f,
                shadowColor.toArgb(),
            )
        }
    } else null

    val glowPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 2.0f,
                0f,
                elevPx * 0.55f,
                accentColor.copy(alpha = 0.42f).toArgb(),
            )
        }
    } else null

    val liftPaint = if (useShadowLayer) {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = convexTop.toArgb()
            style = Paint.Style.FILL
            setShadowLayer(
                elevPx * 1.15f,
                -elevPx * 0.42f,
                -elevPx * 0.42f,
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
        colors = listOf(Color.White.copy(alpha = 0.36f), Color.Transparent),
        start = Offset.Zero,
        end = Offset(size.width * 0.62f, size.height * 0.62f),
    )
    val bottomBevelBrush = Brush.linearGradient(
        colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.22f)),
        start = Offset(size.width * 0.45f, size.height * 0.45f),
        end = Offset(size.width, size.height),
    )
    val inset = 1.15.dp.toPx()
    val innerSize = size.copy(
        width = (size.width - inset * 2f).coerceAtLeast(0f),
        height = (size.height - inset * 2f).coerceAtLeast(0f),
    )
    val innerCorner = CornerRadius((radiusPx - inset).coerceAtLeast(0f), (radiusPx - inset).coerceAtLeast(0f))
    val rimStroke = Stroke(width = 1.3.dp.toPx())
    val bottomStroke = Stroke(width = 1.1.dp.toPx())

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
            drawRoundRect(
                color = shadowColor.copy(alpha = shadowColor.alpha * 0.44f),
                topLeft = Offset(2.5.dp.toPx(), 3.5.dp.toPx()),
                size = size,
                cornerRadius = corner,
            )
            drawRoundRect(
                color = accentColor.copy(alpha = 0.24f),
                topLeft = Offset(0f, 3.5.dp.toPx()),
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
