package id.banksal.player.ui.theme

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color as AndroidColor
import androidx.compose.ui.graphics.Color
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.ConcurrentHashMap

/**
 * Ekstraktor warna dominan ringan dari berkas sampul album (24×24 downsample, tanpa dependensi
 * tambahan) untuk efek ambient glow dinamis di bawah sampul album pada Now Playing mobile.
 */
object CoverColorExtractor {
    private val cache = ConcurrentHashMap<String, Color>()

    suspend fun extractDominantColor(coverPath: String?, fallback: Color): Color {
        if (coverPath.isNullOrBlank()) return fallback
        cache[coverPath]?.let { return it }

        return withContext(Dispatchers.Default) {
            val extracted = computeDominantColor(coverPath) ?: fallback
            if (cache.size > 96) {
                cache.clear()
            }
            cache[coverPath] = extracted
            extracted
        }
    }

    private fun computeDominantColor(path: String): Color? {
        val file = File(path)
        if (!file.isFile) return null

        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null

        var sample = 1
        while (bounds.outWidth / sample > 48 || bounds.outHeight / sample > 48) {
            sample *= 2
        }
        val opts = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val raw = BitmapFactory.decodeFile(path, opts) ?: return null
        val bmp = if (raw.width > 24 || raw.height > 24) {
            Bitmap.createScaledBitmap(raw, 24, 24, true).also { raw.recycle() }
        } else {
            raw
        }

        val pixels = IntArray(bmp.width * bmp.height)
        bmp.getPixels(pixels, 0, bmp.width, 0, 0, bmp.width, bmp.height)
        bmp.recycle()

        // Kuantisasi 12-bit (4 bit per kanal) dengan bobot saturasi agar warna sampul yang hidup menang
        val bucketCount = IntArray(4096)
        val bucketR = LongArray(4096)
        val bucketG = LongArray(4096)
        val bucketB = LongArray(4096)
        val hsv = FloatArray(3)

        var bestBucket = -1
        var bestScore = -1f
        var sumR = 0L
        var sumG = 0L
        var sumB = 0L
        var totalPixels = 0

        for (px in pixels) {
            val a = AndroidColor.alpha(px)
            if (a < 180) continue
            val r = AndroidColor.red(px)
            val g = AndroidColor.green(px)
            val b = AndroidColor.blue(px)
            sumR += r
            sumG += g
            sumB += b
            totalPixels++

            AndroidColor.RGBToHSV(r, g, b, hsv)
            val sat = hsv[1]
            val value = hsv[2]
            // Abaikan hitam pekat / putih silau agar glow tetap berwarna harmonis
            if (value < 0.14f || (value > 0.94f && sat < 0.12f)) continue

            val key = ((r shr 4) shl 8) or ((g shr 4) shl 4) or (b shr 4)
            bucketCount[key]++
            bucketR[key] += r.toLong()
            bucketG[key] += g.toLong()
            bucketB[key] += b.toLong()

            val vibrancy = (0.35f + sat * 1.65f) * (0.45f + (1f - kotlin.math.abs(value - 0.58f)))
            val score = bucketCount[key] * vibrancy
            if (score > bestScore) {
                bestScore = score
                bestBucket = key
            }
        }

        val (rOut, gOut, bOut) = if (bestBucket >= 0 && bucketCount[bestBucket] > 0) {
            val n = bucketCount[bestBucket].toLong()
            Triple(
                (bucketR[bestBucket] / n).toInt(),
                (bucketG[bestBucket] / n).toInt(),
                (bucketB[bestBucket] / n).toInt(),
            )
        } else if (totalPixels > 0) {
            Triple(
                (sumR / totalPixels).toInt(),
                (sumG / totalPixels).toInt(),
                (sumB / totalPixels).toInt(),
            )
        } else {
            return null
        }

        // Haluskan saturasi & luminance supaya warna sampul jelas dan elegan di tema Dark & Light
        AndroidColor.RGBToHSV(rOut, gOut, bOut, hsv)
        hsv[1] = hsv[1].coerceIn(0.42f, 0.90f)
        hsv[2] = hsv[2].coerceIn(0.55f, 0.92f)
        return Color(AndroidColor.HSVToColor(hsv))
    }
}
