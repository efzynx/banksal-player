package id.banksal.player.ui.theme

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.core.graphics.ColorUtils
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Immutable
data class ChromaAccentTokens(
    val topGradient: Color,
    val bottomGradient: Color,
    val outlineColor: Color,
    val pastelButton: Color,
    val deepActionBg: Color,
)

/**
 * Lightweight Android 11+-safe cover color extraction without OS-restricted blur APIs.
 * Falls back to cool slate-cobalt tones when artwork is unavailable.
 */
object ChromaTheme {
    val Default = ChromaAccentTokens(
        topGradient = Color(0xFF284878),
        bottomGradient = Color(0xFF0E1118),
        outlineColor = Color(0x80B7C8F2),
        pastelButton = Color(0xFFC5D3FA),
        deepActionBg = Color(0xFF1A2844),
    )

    fun extractFromBitmap(bitmap: Bitmap?): ChromaAccentTokens {
        if (bitmap == null || bitmap.isRecycled || bitmap.width <= 0 || bitmap.height <= 0) {
            return Default
        }
        return runCatching {
            val scaled = Bitmap.createScaledBitmap(bitmap, 16, 16, true)
            var rSum = 0L
            var gSum = 0L
            var bSum = 0L
            var count = 0L
            for (y in 0 until scaled.height) {
                for (x in 0 until scaled.width) {
                    val px = scaled.getPixel(x, y)
                    val a = android.graphics.Color.alpha(px)
                    if (a < 128) continue
                    rSum += android.graphics.Color.red(px)
                    gSum += android.graphics.Color.green(px)
                    bSum += android.graphics.Color.blue(px)
                    count++
                }
            }
            if (scaled !== bitmap) scaled.recycle()
            if (count == 0L) return Default
            val avg = android.graphics.Color.rgb(
                (rSum / count).toInt(),
                (gSum / count).toInt(),
                (bSum / count).toInt(),
            )
            val hsl = FloatArray(3)
            ColorUtils.colorToHSL(avg, hsl)
            hsl[1] = hsl[1].coerceIn(0.28f, 0.70f)
            hsl[2] = hsl[2].coerceIn(0.26f, 0.44f)
            val base = Color(ColorUtils.HSLToColor(hsl))
            val pastel = lerp(base, Color.White, 0.68f)
            val deep = lerp(base, Color(0xFF0E1118), 0.60f)
            val outline = lerp(base, Color(0xFFDDE7FF), 0.56f).copy(alpha = 0.58f)
            ChromaAccentTokens(
                topGradient = base,
                bottomGradient = Color(0xFF0E1118),
                outlineColor = outline,
                pastelButton = pastel,
                deepActionBg = deep,
            )
        }.getOrDefault(Default)
    }
}

@Composable
fun rememberChromaTokens(coverPath: String?): ChromaAccentTokens {
    val tokens by produceState(initialValue = ChromaTheme.Default, key1 = coverPath) {
        if (coverPath.isNullOrBlank()) {
            value = ChromaTheme.Default
            return@produceState
        }
        value = withContext(Dispatchers.IO) {
            runCatching {
                val opts = BitmapFactory.Options().apply { inSampleSize = 8 }
                val bmp = BitmapFactory.decodeFile(coverPath, opts)
                val extracted = ChromaTheme.extractFromBitmap(bmp)
                bmp?.recycle()
                extracted
            }.getOrDefault(ChromaTheme.Default)
        }
    }
    return tokens
}
