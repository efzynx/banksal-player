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
    fun `filterAndSortAlbums keeps compilation albums under lossless and recently added`() {
        val compTrack = PlayerTrack(
            id = "comp-1",
            title = "Collab Track",
            artist = "Guest Singer",
            album = "Compilation Vol 1",
            albumArtist = "Various Artists",
            codec = "flac",
            bitDepth = 16,
            sampleRate = 44100,
            addedAt = 5000L,
        )
        val albums = listOf(
            AlbumSummary(album = "Early", artist = "Beta", year = 2019, addedAt = 1000L),
            AlbumSummary(album = "Compilation Vol 1", artist = "Various Artists", year = 2025, addedAt = 1000L),
        )

        val lossless = filterAndSortAlbums(
            albums = albums,
            scopeMatchedTracks = listOf(cdTrack.copy(addedAt = 2000L), compTrack),
            sortMode = BrowseSortMode.RECENTLY_ADDED,
            hiResOnly = false,
            losslessOnly = true,
        )
        assertEquals(listOf("Compilation Vol 1", "Early"), lossless.map { it.album })
    }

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
    fun `filterAndSortTracks and Albums support multi-select lossless and hi-res`() {
        val lossyTrack = PlayerTrack(
            id = "4",
            title = "Lossy",
            artist = "Gamma",
            album = "AAC Single",
            codec = "aac",
            bitDepth = 0,
            sampleRate = 44100,
        )
        val allTracks = listOf(cdTrack, hiresTrack, hiRateTrack, lossyTrack)
        val albums = listOf(
            AlbumSummary(album = "Early", artist = "Beta", year = 2019),
            AlbumSummary(album = "Master", artist = "Alfa", year = 2024),
            AlbumSummary(album = "AAC Single", artist = "Gamma", year = 2023),
        )

        assertEquals(
            listOf("1"),
            filterAndSortTracks(allTracks, BrowseSortMode.DEFAULT, hiResOnly = false, losslessOnly = true).map { it.id },
        )
        assertEquals(
            listOf("2", "3"),
            filterAndSortTracks(allTracks, BrowseSortMode.DEFAULT, hiResOnly = true, losslessOnly = false).map { it.id },
        )
        assertEquals(
            listOf("1", "2", "3"),
            filterAndSortTracks(allTracks, BrowseSortMode.DEFAULT, hiResOnly = true, losslessOnly = true).map { it.id },
        )
        assertEquals(
            listOf("Early"),
            filterAndSortAlbums(albums, allTracks, BrowseSortMode.DEFAULT, hiResOnly = false, losslessOnly = true).map { it.album },
        )
        assertEquals(
            listOf("Early", "Master"),
            filterAndSortAlbums(albums, allTracks, BrowseSortMode.DEFAULT, hiResOnly = true, losslessOnly = true).map { it.album },
        )
    }

    @Test
    fun `filterAndSortTracks and Albums sort recently added newest first`() {
        val older = cdTrack.copy(id = "old", title = "Old", addedAt = 1_000L)
        val newer = hiresTrack.copy(id = "new", title = "New", addedAt = 5_000L)
        val newest = hiRateTrack.copy(id = "newest", title = "Newest", addedAt = 9_000L)
        assertEquals(
            listOf("newest", "new", "old"),
            filterAndSortTracks(listOf(older, newer, newest), BrowseSortMode.RECENTLY_ADDED, hiResOnly = false).map { it.id },
        )

        val albums = listOf(
            AlbumSummary(album = "Early", artist = "Beta", addedAt = 1_000L),
            AlbumSummary(album = "Master", artist = "Alfa", addedAt = 2_000L),
        )
        assertEquals(
            listOf("Master", "Early"),
            filterAndSortAlbums(albums, listOf(older, newest), BrowseSortMode.RECENTLY_ADDED, hiResOnly = false).map { it.album },
        )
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
