package id.banksal.player.ui

import id.banksal.player.core.AlbumSummary
import id.banksal.player.core.PlayerTrack
import org.junit.Assert.assertEquals
import org.junit.Test

class BrowseSortingTest {
    private val cdTrack = PlayerTrack(
        id = "1",
        title = "Zebra",
        artist = "Beta",
        album = "Early",
        year = 2019,
        bitDepth = 16,
        sampleRate = 44100,
    )
    private val hiresTrack = PlayerTrack(
        id = "2",
        title = "Alpha",
        artist = "Alfa",
        album = "Master",
        year = 2024,
        bitDepth = 24,
        sampleRate = 96000,
        quality = "Hi-Res Lossless",
    )
    private val hiRateTrack = PlayerTrack(
        id = "3",
        title = "Middle",
        artist = "Alfa",
        album = "Master",
        year = 2022,
        bitDepth = 24,
        sampleRate = 192000,
    )

    @Test
    fun `filterAndSortTracks filters Hi-Res and sorts by quality descending`() {
        val result = filterAndSortTracks(
            tracks = listOf(cdTrack, hiresTrack, hiRateTrack),
            sortMode = BrowseSortMode.QUALITY_DESC,
            hiResOnly = true,
        )
        assertEquals(listOf("3", "2"), result.map { it.id })
    }

    @Test
    fun `filterAndSortTracks sorts title A-Z and year descending`() {
        val byTitle = filterAndSortTracks(
            tracks = listOf(cdTrack, hiRateTrack, hiresTrack),
            sortMode = BrowseSortMode.TITLE_ASC,
            hiResOnly = false,
        )
        assertEquals(listOf("Alpha", "Middle", "Zebra"), byTitle.map { it.title })

        val byYear = filterAndSortTracks(
            tracks = listOf(cdTrack, hiRateTrack, hiresTrack),
            sortMode = BrowseSortMode.YEAR_DESC,
            hiResOnly = false,
        )
        assertEquals(listOf(2024, 2022, 2019), byYear.map { it.year })
    }

    @Test
    fun `filterAndSortAlbums excludes non-Hi-Res albums and sorts by quality`() {
        val albums = listOf(
            AlbumSummary(album = "Early", artist = "Beta", year = 2019),
            AlbumSummary(album = "Master", artist = "Alfa", year = 2024),
        )
        val filtered = filterAndSortAlbums(
            albums = albums,
            scopeMatchedTracks = listOf(cdTrack, hiresTrack, hiRateTrack),
            sortMode = BrowseSortMode.QUALITY_DESC,
            hiResOnly = true,
        )
        assertEquals(listOf("Master"), filtered.map { it.album })
    }

    @Test
    fun `recordSearchHistory deduplicates case-insensitively and caps at maxEntries`() {
        val initial = listOf("Flac", "Ambient", "Jazz", "Rock", "Classical", "Blues", "Soul", "Pop")
        val updated = recordSearchHistory(initial, "jazz", maxEntries = 8)
        assertEquals(8, updated.size)
        assertEquals("jazz", updated.first())
        assertEquals(1, updated.count { it.equals("jazz", ignoreCase = true) })
        assertEquals("Pop", updated.last())
    }
}
