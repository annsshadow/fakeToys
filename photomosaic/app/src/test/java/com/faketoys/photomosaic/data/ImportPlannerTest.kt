package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.FALLBACK_PICKER_BATCH_LIMIT
import com.faketoys.photomosaic.contract.MAX_PHOTOS
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ImportPlannerTest {
    @Test
    fun sha256_isLowercaseHexOfUtf8Uri() {
        assertEquals(
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            sha256Hex(""),
        )
        assertEquals(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            sha256Hex("abc"),
        )
        val first = sha256Hex("content://media/external/images/media/42")
        val second = sha256Hex("content://media/external/images/media/43")
        assertEquals(64, first.length)
        assertTrue(first.matches(Regex("^[0-9a-f]{64}$")))
        assertTrue(first != second)
    }

    @Test
    fun nextBatchLimit_neverAsksForMoreThanRemainingOrPlatformMax() {
        assertEquals(0, ImportPlanner.nextBatchLimit(0, 100))
        assertEquals(0, ImportPlanner.nextBatchLimit(-7, 100))
        assertEquals(1, ImportPlanner.nextBatchLimit(1, 100))
        assertEquals(37, ImportPlanner.nextBatchLimit(37, 100))
        assertEquals(100, ImportPlanner.nextBatchLimit(100, 100))
        assertEquals(100, ImportPlanner.nextBatchLimit(1000, 100))
        assertEquals(15, ImportPlanner.nextBatchLimit(50, 15))
        assertEquals(1, ImportPlanner.nextBatchLimit(50, 0))
    }

    @Test
    fun platformMaxBatch_queriesOnlyApi33AndFallsBackWhenNonPositive() {
        var queryCalls = 0
        assertEquals(
            FALLBACK_PICKER_BATCH_LIMIT,
            ImportPlanner.platformMaxBatch(32) {
                queryCalls++
                50
            },
        )
        assertEquals(0, queryCalls)
        assertEquals(250, ImportPlanner.platformMaxBatch(33) { 250 })
        assertEquals(FALLBACK_PICKER_BATCH_LIMIT, ImportPlanner.platformMaxBatch(34) { 0 })
        assertEquals(FALLBACK_PICKER_BATCH_LIMIT, ImportPlanner.platformMaxBatch(34) { -1 })
    }

    @Test
    fun explicitMime_blocksNonImagesAndSvgButAllowsNullSniffing() {
        assertFalse(isUnsupportedExplicitMime(null))
        assertFalse(isUnsupportedExplicitMime("image/jpeg"))
        assertFalse(isUnsupportedExplicitMime("IMAGE/PNG"))
        assertFalse(isUnsupportedExplicitMime("image/webp"))
        assertFalse(isUnsupportedExplicitMime("image/heic"))
        assertFalse(isUnsupportedExplicitMime("image/heif"))
        assertFalse(isUnsupportedExplicitMime("image/avif"))
        assertTrue(isUnsupportedExplicitMime("image/svg+xml"))
        assertTrue(isUnsupportedExplicitMime("IMAGE/SVG+XML"))
        assertTrue(isUnsupportedExplicitMime("image/svg+xml; charset=utf-8"))
        assertTrue(isUnsupportedExplicitMime("text/plain"))
        assertTrue(isUnsupportedExplicitMime("application/pdf"))
        assertTrue(isUnsupportedExplicitMime("video/mp4"))
        assertTrue(isUnsupportedExplicitMime(""))
    }

    @Test
    fun planRegistration_preservesOrderAndAssignsImportingRecords() {
        var now = 100L
        var nextId = 0
        val plan = ImportPlanner.planRegistration(
            projectId = "p1",
            existingPhotos = listOf(readyPhoto("old", "p1", orderIndex = 7, uriHash = sha256Hex("old-uri"))),
            sourceUris = listOf("a", "b", "c"),
            resolveMime = { uri -> "image/${uri}" },
            hash = ::sha256Hex,
            newId = { "new-${nextId++}" },
            now = { now++ },
        )
        assertEquals(0, plan.duplicateCount)
        assertEquals(0, plan.overQuotaCount)
        assertEquals(listOf("a", "b", "c"), plan.accepted.map { it.sourceUri })
        assertEquals(listOf("new-0", "new-1", "new-2"), plan.accepted.map { it.record.id })
        assertEquals(listOf(8, 9, 10), plan.accepted.map { it.record.orderIndex })
        plan.accepted.forEachIndexed { index, planned ->
            val record = planned.record
            assertEquals("p1", record.projectId)
            assertEquals(PhotoState.IMPORTING, record.state)
            assertNull(record.width)
            assertNull(record.height)
            assertNull(record.failureReason)
            assertEquals("image/${planned.sourceUri}", record.sourceMime)
            assertEquals(sha256Hex(planned.sourceUri), record.sourceUriHash)
            assertEquals(100L + index, record.createdAtMillis)
            assertEquals(record.createdAtMillis, record.updatedAtMillis)
        }
    }

    @Test
    fun planRegistration_countsExistingAndInBatchDuplicatesBeforeQuota() {
        val existing = listOf(readyPhoto("old", "p1", orderIndex = 0, uriHash = sha256Hex("dup-existing")))
        val plan = ImportPlanner.planRegistration(
            projectId = "p1",
            existingPhotos = existing,
            sourceUris = listOf("dup-existing", "fresh", "fresh", "also-fresh"),
            maxPhotos = 2,
            hash = ::sha256Hex,
        )
        // One existing row leaves one slot: fresh takes it, the repeated fresh is a batch duplicate, and
        // also-fresh is over quota. Duplicates never consume quota.
        assertEquals(listOf("fresh"), plan.accepted.map { it.sourceUri })
        assertEquals(1, plan.accepted.single().record.orderIndex)
        assertEquals(2, plan.duplicateCount)
        assertEquals(1, plan.overQuotaCount)
        val total = plan.accepted.size + plan.duplicateCount + plan.overQuotaCount
        assertEquals(4, total)
    }

    @Test
    fun planRegistration_fullProjectAcceptsNothingButClassifiesDuplicatesSeparately() {
        val existing = (0 until MAX_PHOTOS).map {
            readyPhoto("photo-$it", "p1", orderIndex = it, uriHash = sha256Hex("existing-$it"))
        }
        val plan = ImportPlanner.planRegistration(
            projectId = "p1",
            existingPhotos = existing,
            sourceUris = listOf("existing-0", "new-1", "new-2"),
            hash = ::sha256Hex,
        )
        assertTrue(plan.accepted.isEmpty())
        assertEquals(1, plan.duplicateCount)
        assertEquals(2, plan.overQuotaCount)
    }

    @Test
    fun planRegistration_emptyExistingStartsWithZeroAndHandlesNoInput() {
        val empty = ImportPlanner.planRegistration("p1", emptyList(), emptyList())
        assertTrue(empty.accepted.isEmpty())
        assertEquals(0, empty.duplicateCount)
        assertEquals(0, empty.overQuotaCount)

        var generated = 0
        val plan = ImportPlanner.planRegistration(
            projectId = "p1",
            existingPhotos = emptyList(),
            sourceUris = listOf("x", "y"),
            maxPhotos = 1,
            hash = ::sha256Hex,
            newId = { "id-${generated++}" },
        )
        assertEquals(listOf("x"), plan.accepted.map { it.sourceUri })
        assertEquals(0, plan.accepted.single().record.orderIndex)
        assertEquals(1, plan.overQuotaCount)
    }

    private fun readyPhoto(id: String, projectId: String, orderIndex: Int, uriHash: String): PhotoRecord =
        PhotoRecord(
            id = id,
            projectId = projectId,
            orderIndex = orderIndex,
            state = PhotoState.READY,
            width = 10,
            height = 20,
            sourceMime = "image/jpeg",
            sourceUriHash = uriHash,
            failureReason = null,
            createdAtMillis = 1L,
            updatedAtMillis = 1L,
        )
}
