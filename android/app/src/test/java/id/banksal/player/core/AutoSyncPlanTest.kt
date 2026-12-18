package id.banksal.player.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AutoSyncPlanTest {
    private fun trk(id: String) = PlayerTrack(id = id, title = "Song $id", artist = "Artist")

    @Test
    fun `computeAutoSyncPlan downloads missing non-local tracks only`() {
        val plan = computeAutoSyncPlan(
            desiredTracks = listOf(trk("a"), trk("b"), trk("local::/music/x.flac"), trk("b")),
            cachedIds = setOf("a"),
            managedIds = setOf("a"),
            cleanupRemoved = false,
        )
        assertEquals(listOf("b"), plan.toDownload.map { it.id })
        assertTrue(plan.toRemoveIds.isEmpty())
        assertEquals(setOf("a", "b"), plan.nextManagedIds)
    }

    @Test
    fun `computeAutoSyncPlan cleans only managed tracks when cleanup enabled`() {
        val plan = computeAutoSyncPlan(
            desiredTracks = listOf(trk("a")),
            cachedIds = setOf("a", "old_managed", "manual_only"),
            managedIds = setOf("a", "old_managed"),
            cleanupRemoved = true,
        )
        assertTrue(plan.toDownload.isEmpty())
        assertEquals(setOf("old_managed"), plan.toRemoveIds)
        assertEquals(setOf("a"), plan.nextManagedIds)
    }
}
