package id.banksal.player.ui

import id.banksal.player.core.AudioSnapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PlaybackUiFormatTest {
    @Test
    fun resumeIndicatorOnlyShownWhenPositive() {
        assertNull(resumeIndicatorLabel(null, true))
        assertNull(resumeIndicatorLabel(0L, true))
        assertEquals("Dilanjutkan dari 01:05", resumeIndicatorLabel(65_000L, true))
        assertEquals("Resumed from 01:05", resumeIndicatorLabel(65_000L, false))
    }

    @Test
    fun streamBufferLabelDescribesCacheAndRange() {
        val plain = AudioSnapshot()
        assertNull(streamBufferLabel(plain, true))

        val cached = AudioSnapshot(
            streamBufferedAheadMs = 6_400L,
            streamFromCache = true,
            streamRangeSupported = true,
        )
        assertEquals("Buffer 6.4 detik · dari cache", streamBufferLabel(cached, true))
        assertEquals("Buffer 6.4 s · from cache", streamBufferLabel(cached, false))

        val noRange = AudioSnapshot(
            streamBufferedAheadMs = 2_000L,
            streamFromCache = false,
            streamRangeSupported = false,
        )
        assertEquals("Buffer 2.0 detik · Range tidak didukung", streamBufferLabel(noRange, true))
    }
}
