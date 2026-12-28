package id.banksal.player.core

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelsTest {
    private val json = Json {
        ignoreUnknownKeys = true
        coerceInputValues = true
    }

    @Test
    fun formatHelpersWorkCorrectly() {
        assertEquals("00:00", formatMs(0))
        assertEquals("03:45", formatMs(225_000))
        assertEquals("512 B", formatBytes(512))
        assertEquals("10 MB", formatBytes(10L * 1024L * 1024L))
        assertEquals("1.5 GB", formatBytes((1.5 * 1024 * 1024 * 1024).toLong()))
        assertEquals("44.1 kHz", formatHzKhz(44100))
        assertEquals("96 kHz", formatHzKhz(96000))
    }

    @Test
    fun decodesAudioSnapshotFromRustSnakeCase() {
        val raw = """
            {
              "status": "playing",
              "position_ms": 12500,
              "duration_ms": 210000,
              "codec_name": "FLAC",
              "sample_rate": 96000,
              "source_bit_depth": 24,
              "channels": 2,
              "pcm_data_rate_kbps": 4608,
              "output_sample_rate": 96000,
              "output_bit_depth": 24,
              "output_channels": 2,
              "output_format": "I24_3LE",
              "output_api": "USB Direct UAC2",
              "bit_perfect_active": true,
              "direct_exclusive_active": true,
              "resampling": false,
              "output_device": "JadeAudio JA11"
            }
        """.trimIndent()
        val snap = json.decodeFromString(AudioSnapshot.serializer(), raw)
        assertTrue(snap.isPlaying)
        assertTrue(snap.bitPerfectActive)
        assertTrue(snap.directExclusiveActive)
        assertEquals(96000, snap.outputSampleRate)
        assertEquals("USB Direct UAC2", snap.outputApi)
    }

    @Test
    fun trackShortSpecFormatsBitDepthAndRate() {
        val t1 = PlayerTrack(bitDepth = 24, sampleRate = 96000)
        val t2 = PlayerTrack(bitDepth = 16, sampleRate = 44100)
        assertEquals("24/96", t1.shortSpec)
        assertEquals("16/44.1", t2.shortSpec)
    }

    @Test
    fun resolvesIndonesianAndEnglishStrings() {
        val idStr = id.banksal.player.ui.theme.resolveBanksalStrings("id")
        val enStr = id.banksal.player.ui.theme.resolveBanksalStrings("en")
        assertEquals("Jelajah", idStr.navBrowse)
        assertEquals("Browse", enStr.navBrowse)
        assertEquals("Setelan", idStr.navSettings)
        assertEquals("Settings", enStr.navSettings)
    }

    @Test
    fun downloadPermissionRespectsTierAndVisibility() {
        val local = PlayerTrack(id = "local::1", scope = "local", downloadAllowed = false)
        assertTrue(local.isDownloadPermitted(false))

        val global = PlayerTrack(id = "t1", scope = "global", downloadAllowed = true)
        assertTrue(global.isDownloadPermitted(true))
        assertEquals(false, global.isDownloadPermitted(false))

        val streamOnly = PlayerTrack(
            id = "v1",
            scope = "personal",
            visibility = "public_stream",
            downloadAllowed = true,
        )
        assertEquals(false, streamOnly.isDownloadPermitted(true))
        assertEquals(DownloadDenial.OWNER_STREAM_ONLY, streamOnly.downloadDenial(true))
        assertTrue(streamOnly.isDownloadPermitted(false, isOwnVault = true))
        assertEquals(DownloadDenial.ALLOWED, streamOnly.downloadDenial(false, isOwnVault = true))

        val privateVault = PlayerTrack(
            id = "v2",
            scope = "personal",
            visibility = "private",
            downloadAllowed = true,
        )
        assertTrue(privateVault.isDownloadPermitted(true))
        assertEquals(false, privateVault.isDownloadPermitted(false))

        val noDownload = PlayerTrack(
            id = "v3",
            scope = "personal",
            visibility = "public_download",
            downloadAllowed = false,
        )
        assertEquals(false, noDownload.isDownloadPermitted(true))
        assertEquals(DownloadDenial.OWNER_STREAM_ONLY, noDownload.downloadDenial(true))

        val tierDenied = PlayerTrack(
            id = "v4",
            scope = "global",
            downloadAllowed = false,
            downloadDenyReason = "tier_upgrade_required",
        )
        assertEquals(false, tierDenied.isDownloadPermitted(false))
        assertEquals(DownloadDenial.TIER_UPGRADE_REQUIRED, tierDenied.downloadDenial(true))

        val ownerDenied = PlayerTrack(
            id = "v5",
            scope = "personal",
            visibility = "public_download",
            downloadAllowed = false,
            downloadDenyReason = "owner_stream_only",
        )
        assertEquals(DownloadDenial.OWNER_STREAM_ONLY, ownerDenied.downloadDenial(false))
        assertEquals(DownloadDenial.LOCAL, local.downloadDenial(false))
        assertEquals(DownloadDenial.ALLOWED, global.downloadDenial(true))
        assertEquals(DownloadDenial.TIER_UPGRADE_REQUIRED, global.downloadDenial(false))
    }

    @Test
    fun lossyAacWithHighQualityIsNeverHiRes() {
        val aac = PlayerTrack(
            codec = "aac",
            container = "mp4",
            quality = "HIGH",
            bitDepth = 0,
            sampleRate = 0,
            bitrate = 141_000,
        )
        assertEquals(false, aac.isLossless)
        assertEquals(false, aac.isHiRes)
        assertEquals("AAC", aac.displayQualityLabel)

        val flacCd = PlayerTrack(codec = "flac", bitDepth = 16, sampleRate = 44100, quality = "LOSSLESS")
        assertTrue(flacCd.isLossless)
        assertEquals(false, flacCd.isHiRes)
        assertEquals("Lossless", flacCd.displayQualityLabel)

        val flacHi = PlayerTrack(codec = "flac", bitDepth = 24, sampleRate = 96000, quality = "LOSSLESS")
        assertTrue(flacHi.isLossless)
        assertTrue(flacHi.isHiRes)
        assertEquals("Hi-Res Lossless", flacHi.displayQualityLabel)
    }

    @Test
    fun tierNormalizationMapsLegacyVvipToPremiumAndPreservesCustomSlugs() {
        assertEquals("premium", normalizeTier("vvip"))
        assertEquals("premium", normalizeTier("Premium"))
        assertEquals("pro", normalizeTier("pro"))
        assertEquals("family", normalizeTier(" Family "))
        assertEquals("member", normalizeTier("member"))
        assertEquals("free", normalizeTier(""))
    }

    @Test
    fun publicVaultCreditOnlyExposedForPublishedVaultTracks() {
        val publicStream = PlayerTrack(
            id = "v1",
            scope = "personal",
            visibility = "public_stream",
            ownerUsername = "alice",
            ownerDisplay = "Alice",
        )
        assertTrue(publicStream.isPublicVaultTrack)
        assertEquals("@alice", publicStream.publicVaultCredit)

        val sameName = PlayerTrack(
            id = "v2",
            scope = "personal",
            visibility = "public_download",
            ownerUsername = "bob",
            ownerDisplay = "bob",
        )
        assertEquals("@bob", sameName.publicVaultCredit)

        val privateVault = PlayerTrack(
            id = "v3",
            scope = "personal",
            visibility = "private",
            ownerUsername = "alice",
            ownerDisplay = "Alice",
        )
        assertEquals("", privateVault.publicVaultCredit)

        val global = PlayerTrack(id = "g1", scope = "global", ownerUsername = "alice")
        assertEquals("", global.publicVaultCredit)
    }

    @Test
    fun albumArtistUpdateHelperPreservesCompilationsAndTracksClears() {
        assertEquals(true, shouldSendAlbumArtistUpdate("Artist A", "Various Artists", ""))
        assertEquals(true, shouldSendAlbumArtistUpdate("Artist A", "Various Artists", "Various Artists"))
        assertEquals(false, shouldSendAlbumArtistUpdate("Artist A", "Artist A", "Artist A"))
        assertEquals(false, shouldSendAlbumArtistUpdate("Artist A", "", ""))
        assertEquals(true, shouldSendAlbumArtistUpdate("Artist A", "", "Collab Lead"))

        val updated = VaultMetadataUpdateResult(
            syncedToServer = true,
            title = "Song",
            artist = "Artist B",
            album = "Comp",
            albumArtist = "Various Artists",
            albumArtistUpdated = true,
            trackNo = 2,
        )
        assertEquals("Various Artists", resolveNextAlbumArtist("Artist A", "Various Artists", "Artist B", updated))

        val cleared = updated.copy(albumArtist = "", albumArtistUpdated = true)
        assertEquals("", resolveNextAlbumArtist("Artist A", "Various Artists", "Artist A", cleared))

        val omittedArtistChanged = updated.copy(albumArtist = "", albumArtistUpdated = false)
        assertEquals("Artist B", resolveNextAlbumArtist("Artist A", "Artist A", "Artist B", omittedArtistChanged))

        val omittedArtistSame = updated.copy(albumArtist = "", albumArtistUpdated = false)
        assertEquals("Keep Me", resolveNextAlbumArtist("Artist A", "Keep Me", "Artist A", omittedArtistSame))
    }

    @Test
    fun adaptiveUploadCooldownMatchesCoreThresholds() {
        val slow = UploadResumeResult(avgBps = 4L * 1024L * 1024L, hadSlowChunk = true)
        assertEquals(3_000L, slow.adaptiveCooldownMs(1024L))
        assertEquals(3_000L, slow.adaptiveCooldownMs(40L * 1024L * 1024L))

        val retried = UploadResumeResult(avgBps = 4L * 1024L * 1024L, hadRetry = true)
        assertEquals(3_000L, retried.adaptiveCooldownMs(40L * 1024L * 1024L))

        val fast = UploadResumeResult(avgBps = 3L * 1024L * 1024L)
        assertEquals(0L, fast.adaptiveCooldownMs(1024L * 1024L))
        assertEquals(500L, fast.adaptiveCooldownMs(40L * 1024L * 1024L))

        val steady = UploadResumeResult(avgBps = 900L * 1024L)
        assertEquals(1_000L, steady.adaptiveCooldownMs(10L * 1024L * 1024L))
    }

    @Test
    fun emptyCodecLosslessCheckMatchesNativeRules() {
        val emptyMp3 = PlayerTrack(codec = "", container = "mp3", bitDepth = 24, sampleRate = 96000)
        assertEquals(false, emptyMp3.isLossless)
        assertEquals(false, emptyMp3.isHiRes)

        val emptyOgg = PlayerTrack(codec = "", container = "ogg", bitDepth = 24, sampleRate = 96000)
        assertEquals(false, emptyOgg.isLossless)

        val ambiguousHighM4a = PlayerTrack(codec = "", container = "m4a", quality = "HIGH", bitDepth = 24, sampleRate = 96000)
        assertEquals(false, ambiguousHighM4a.isLossless)
        assertEquals(false, ambiguousHighM4a.isHiRes)

        val explicitLosslessM4a = PlayerTrack(codec = "", container = "m4a", quality = "Hi-Res Lossless", bitDepth = 24, sampleRate = 96000)
        assertTrue(explicitLosslessM4a.isLossless)
        assertTrue(explicitLosslessM4a.isHiRes)
    }
}
