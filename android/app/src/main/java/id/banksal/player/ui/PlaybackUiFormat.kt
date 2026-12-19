package id.banksal.player.ui

import id.banksal.player.core.AudioSnapshot
import id.banksal.player.core.formatMs

/** Label indikator "Dilanjutkan dari mm:ss" saat resume per-lagu diterapkan. */
fun resumeIndicatorLabel(resumeAppliedMs: Long?, isIndonesian: Boolean): String? {
    if (resumeAppliedMs == null || resumeAppliedMs <= 0L) return null
    return if (isIndonesian) {
        "Dilanjutkan dari ${formatMs(resumeAppliedMs)}"
    } else {
        "Resumed from ${formatMs(resumeAppliedMs)}"
    }
}

/** Ringkasan buffer/cache streaming untuk modal pipeline audio. */
fun streamBufferLabel(snapshot: AudioSnapshot, isIndonesian: Boolean): String? {
    if (snapshot.streamBufferedAheadMs <= 0L && !snapshot.streamFromCache) return null
    val bufferSecs = String.format(java.util.Locale.US, "%.1f", snapshot.streamBufferedAheadMs / 1000.0)
    val parts = mutableListOf<String>()
    parts.add(if (isIndonesian) "Buffer $bufferSecs detik" else "Buffer $bufferSecs s")
    if (snapshot.streamFromCache) parts.add(if (isIndonesian) "dari cache" else "from cache")
    if (!snapshot.streamRangeSupported) parts.add(if (isIndonesian) "Range tidak didukung" else "Range unsupported")
    return parts.joinToString(" · ")
}

/** Teks share track: judul — artis (album) + direct link opsional + footer aplikasi. */
fun buildTrackShareText(
    title: String,
    artist: String,
    album: String,
    link: String?,
    footer: String,
): String {
    return buildString {
        append(title)
        if (artist.isNotBlank()) append(" — $artist")
        if (album.isNotBlank()) append(" ($album)")
        if (!link.isNullOrBlank()) append("\n$link")
        append(footer)
    }
}

/**
 * Direct link ke web player BANKSAL berdasarkan server akun.
 * `https://api.banksal.my.id` → `https://banksal.my.id/player?track=<id>`.
 */
fun webShareTrackUrl(serverUrl: String?, trackId: String): String? {
    if (serverUrl.isNullOrBlank() || trackId.isBlank()) return null
    if (trackId.startsWith("local::")) return null
    return try {
        val uri = java.net.URI(serverUrl.trim())
        val host = uri.host ?: return null
        val webHost = if (host.startsWith("api.")) host.removePrefix("api.") else host
        val scheme = uri.scheme ?: "https"
        val port = if (uri.port > 0 && uri.port != 80 && uri.port != 443) ":${uri.port}" else ""
        val enc = java.net.URLEncoder.encode(trackId, "UTF-8").replace("+", "%20")
        "$scheme://$webHost$port/player?track=$enc"
    } catch (_: Throwable) {
        null
    }
}
