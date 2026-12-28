package id.banksal.player.ui

import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.PlayerTrack

enum class BrowseSortMode {
    DEFAULT,
    RECENTLY_ADDED,
    TITLE_ASC,
    ARTIST_ASC,
    YEAR_DESC,
    QUALITY_DESC,
}

fun filterAndSortTracks(
    tracks: List<PlayerTrack>,
    sortMode: BrowseSortMode,
    hiResOnly: Boolean,
    losslessOnly: Boolean = false,
): List<PlayerTrack> {
    val filtered = when {
        losslessOnly && hiResOnly -> tracks.filter { it.isLossless }
        losslessOnly -> tracks.filter { it.isLossless && !it.isHiRes }
        hiResOnly -> tracks.filter { it.isHiRes }
        else -> tracks
    }
    return when (sortMode) {
        BrowseSortMode.DEFAULT -> filtered
        BrowseSortMode.RECENTLY_ADDED -> filtered.sortedWith(
            compareByDescending<PlayerTrack> { it.addedAt }
                .thenBy { it.title.lowercase() },
        )
        BrowseSortMode.TITLE_ASC -> filtered.sortedBy { it.title.lowercase() }
        BrowseSortMode.ARTIST_ASC -> filtered.sortedWith(
            compareBy<PlayerTrack>(
                { it.artist.lowercase() },
                { it.album.lowercase() },
                { it.discNo },
                { it.trackNo },
                { it.title.lowercase() },
            ),
        )
        BrowseSortMode.YEAR_DESC -> filtered.sortedWith(
            compareByDescending<PlayerTrack> { it.year }
                .thenBy { it.album.lowercase() }
                .thenBy { it.discNo }
                .thenBy { it.trackNo }
                .thenBy { it.title.lowercase() },
        )
        BrowseSortMode.QUALITY_DESC -> filtered.sortedWith(
            compareByDescending<PlayerTrack> { it.bitDepth }
                .thenByDescending { it.sampleRate }
                .thenBy { it.title.lowercase() },
        )
    }
}

fun filterAndSortAlbums(
    albums: List<AlbumSummary>,
    scopeMatchedTracks: List<PlayerTrack>,
    sortMode: BrowseSortMode,
    hiResOnly: Boolean,
    losslessOnly: Boolean = false,
): List<AlbumSummary> {
    val matchingAlbumKeys = mutableSetOf<Pair<String, String>>()
    val albumMaxQuality = mutableMapOf<Pair<String, String>, Long>()
    val albumMaxAddedAt = mutableMapOf<Pair<String, String>, Long>()
    for (t in scopeMatchedTracks) {
        val primaryArtist = t.albumArtist.ifBlank { t.artist }.lowercase()
        val albumKey = t.album.lowercase()
        val keys = buildSet {
            add(primaryArtist to albumKey)
            add(t.artist.lowercase() to albumKey)
        }
        val matchesQuality = when {
            losslessOnly && hiResOnly -> t.isLossless
            losslessOnly -> t.isLossless && !t.isHiRes
            hiResOnly -> t.isHiRes
            else -> true
        }
        val score = t.bitDepth.toLong() * 1_000_000L + t.sampleRate.toLong()
        for (key in keys) {
            if (matchesQuality) {
                matchingAlbumKeys.add(key)
            }
            val prev = albumMaxQuality[key] ?: 0L
            if (score > prev) {
                albumMaxQuality[key] = score
            }
            val prevAdded = albumMaxAddedAt[key] ?: 0L
            if (t.addedAt > prevAdded) {
                albumMaxAddedAt[key] = t.addedAt
            }
        }
    }

    val filtered = if (hiResOnly || losslessOnly) {
        albums.filter { (it.artist.lowercase() to it.album.lowercase()) in matchingAlbumKeys }
    } else {
        albums
    }

    return when (sortMode) {
        BrowseSortMode.DEFAULT -> filtered
        BrowseSortMode.RECENTLY_ADDED -> filtered.sortedWith(
            compareByDescending<AlbumSummary> {
                maxOf(
                    it.addedAt,
                    albumMaxAddedAt[it.artist.lowercase() to it.album.lowercase()] ?: 0L,
                )
            }.thenBy { it.album.lowercase() },
        )
        BrowseSortMode.TITLE_ASC -> filtered.sortedBy { it.album.lowercase() }
        BrowseSortMode.ARTIST_ASC -> filtered.sortedWith(
            compareBy<AlbumSummary>({ it.artist.lowercase() }, { it.album.lowercase() }),
        )
        BrowseSortMode.YEAR_DESC -> filtered.sortedWith(
            compareByDescending<AlbumSummary> { it.year }.thenBy { it.album.lowercase() },
        )
        BrowseSortMode.QUALITY_DESC -> filtered.sortedWith(
            compareByDescending<AlbumSummary> {
                albumMaxQuality[it.artist.lowercase() to it.album.lowercase()] ?: 0L
            }.thenBy { it.album.lowercase() },
        )
    }
}

fun recordSearchHistory(
    existing: List<String>,
    query: String,
    maxEntries: Int = 8,
): List<String> {
    val trimmed = query.trim()
    if (trimmed.isEmpty()) return existing
    val deduped = existing.filterNot { it.equals(trimmed, ignoreCase = true) }
    return (listOf(trimmed) + deduped).take(maxEntries.coerceAtLeast(1))
}
