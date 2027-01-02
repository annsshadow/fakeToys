package com.faketoys.photomosaic.contract

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Locks the frozen export-tier policy. These rules decide what resolution a device is allowed
 * to export at, so a silent change could make the app OOM on low-memory phones or downgrade
 * output unexpectedly.
 */
class ExportTierPolicyTest {

    @Test
    fun availableTiers_followsMemoryThresholdsAndLowRamOptOut() {
        val cases = listOf(
            Triple(DeviceProfile(256, 256, false), listOf(ExportTier.HIGH, ExportTier.BALANCED, ExportTier.MEMORY_SAVER), "exact HIGH thresholds"),
            Triple(DeviceProfile(512, 512, false), listOf(ExportTier.HIGH, ExportTier.BALANCED, ExportTier.MEMORY_SAVER), "flagship"),
            Triple(DeviceProfile(255, 256, false), listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER), "memoryClass below HIGH"),
            Triple(DeviceProfile(256, 255, false), listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER), "maxHeap below HIGH"),
            Triple(DeviceProfile(192, 192, false), listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER), "exact BALANCED thresholds"),
            Triple(DeviceProfile(191, 192, false), listOf(ExportTier.MEMORY_SAVER), "memoryClass below BALANCED"),
            Triple(DeviceProfile(192, 191, false), listOf(ExportTier.MEMORY_SAVER), "maxHeap below BALANCED"),
            Triple(DeviceProfile(128, 96, false), listOf(ExportTier.MEMORY_SAVER), "entry level"),
            Triple(DeviceProfile(512, 512, true), listOf(ExportTier.MEMORY_SAVER), "low-RAM device is always capped"),
            Triple(DeviceProfile(256, 256, true), listOf(ExportTier.MEMORY_SAVER), "low-RAM at HIGH thresholds"),
        )
        for ((profile, expected, label) in cases) {
            assertEquals(label, expected, ExportTierPolicy.availableTiers(profile))
        }
    }

    @Test
    fun availableTiers_hasNoDuplicatesAndEndsWithMemorySaver() {
        val profiles = listOf(
            DeviceProfile(512, 512, false),
            DeviceProfile(192, 192, false),
            DeviceProfile(64, 64, true),
        )
        for (profile in profiles) {
            val tiers = ExportTierPolicy.availableTiers(profile)
            assertEquals("tiers must be unique", tiers.distinct(), tiers)
            assertEquals(ExportTier.MEMORY_SAVER, tiers.last())
            assertEquals("tiers must be descending", tiers.sortedByDescending { it.longEdge }, tiers)
            assertTrue(tiers.isNotEmpty())
        }
    }

    @Test
    fun defaultTier_isHighestAvailableTier() {
        assertEquals(ExportTier.HIGH, ExportTierPolicy.defaultTier(DeviceProfile(384, 384, false)))
        assertEquals(ExportTier.BALANCED, ExportTierPolicy.defaultTier(DeviceProfile(192, 192, false)))
        assertEquals(ExportTier.MEMORY_SAVER, ExportTierPolicy.defaultTier(DeviceProfile(128, 96, false)))
        assertEquals(ExportTier.MEMORY_SAVER, ExportTierPolicy.defaultTier(DeviceProfile(512, 512, true)))
    }

    @Test
    fun attemptTiers_neverExceedsRequestedTierAndFallsBackDownward() {
        val highEnd = DeviceProfile(512, 512, false)
        assertEquals(
            listOf(ExportTier.HIGH, ExportTier.BALANCED, ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(highEnd, ExportTier.HIGH),
        )
        assertEquals(
            listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(highEnd, ExportTier.BALANCED),
        )
        assertEquals(
            listOf(ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(highEnd, ExportTier.MEMORY_SAVER),
        )

        // A tier that is unavailable on this device starts at the highest available tier <= request.
        val midRange = DeviceProfile(192, 192, false)
        assertEquals(
            listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(midRange, ExportTier.HIGH),
        )
        val memoryBelowHighThreshold = DeviceProfile(255, 256, false)
        assertEquals(
            listOf(ExportTier.BALANCED, ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(memoryBelowHighThreshold, ExportTier.HIGH),
        )

        val lowRam = DeviceProfile(512, 512, true)
        assertEquals(
            listOf(ExportTier.MEMORY_SAVER),
            ExportTierPolicy.attemptTiers(lowRam, ExportTier.HIGH),
        )
        for (requested in ExportTier.entries) {
            val attempts = ExportTierPolicy.attemptTiers(lowRam, requested)
            assertTrue("requested=$requested must have a fallback", attempts.isNotEmpty())
            assertTrue(attempts.all { it.longEdge <= requested.longEdge })
        }
    }

    @Test
    fun attemptTiers_neverEmptyForAnyValidProfileAndRequest() {
        val profiles = listOf(
            DeviceProfile(0, 0, false),
            DeviceProfile(512, 512, false),
            DeviceProfile(512, 512, true),
            DeviceProfile(192, 256, false),
        )
        for (profile in profiles) {
            for (requested in ExportTier.entries) {
                val attempts = ExportTierPolicy.attemptTiers(profile, requested)
                assertTrue("no attempts for $profile/$requested", attempts.isNotEmpty())
                assertEquals(ExportTier.MEMORY_SAVER, attempts.last())
                assertTrue(attempts.all { it.longEdge <= requested.longEdge })
            }
        }
    }

    @Test
    fun dimensions_matchFrozenTable() {
        val expected = mapOf(
            ExportTier.HIGH to mapOf(
                FrameRatio.SQUARE to PixelSize(4096, 4096),
                FrameRatio.PORTRAIT_4_5 to PixelSize(3277, 4096),
                FrameRatio.PORTRAIT_3_4 to PixelSize(3072, 4096),
                FrameRatio.LANDSCAPE_16_9 to PixelSize(4096, 2304),
            ),
            ExportTier.BALANCED to mapOf(
                FrameRatio.SQUARE to PixelSize(3072, 3072),
                FrameRatio.PORTRAIT_4_5 to PixelSize(2458, 3072),
                FrameRatio.PORTRAIT_3_4 to PixelSize(2304, 3072),
                FrameRatio.LANDSCAPE_16_9 to PixelSize(3072, 1728),
            ),
            ExportTier.MEMORY_SAVER to mapOf(
                FrameRatio.SQUARE to PixelSize(2048, 2048),
                FrameRatio.PORTRAIT_4_5 to PixelSize(1638, 2048),
                FrameRatio.PORTRAIT_3_4 to PixelSize(1536, 2048),
                FrameRatio.LANDSCAPE_16_9 to PixelSize(2048, 1152),
            ),
        )
        for ((tier, frames) in expected) {
            assertEquals("table must cover every frame for $tier", FrameRatio.entries.toSet(), frames.keys)
            for ((frame, size) in frames) {
                assertEquals("$frame @ $tier", size, ExportTierPolicy.dimensions(frame, tier))
            }
        }
    }

    @Test
    fun dimensions_longEdgeEqualsTierAndAspectMatchesFrame() {
        for (tier in ExportTier.entries) {
            for (frame in FrameRatio.entries) {
                val size = ExportTierPolicy.dimensions(frame, tier)
                assertEquals("long edge for $frame @ $tier", tier.longEdge, maxOf(size.width, size.height))
                assertTrue(size.width > 0 && size.height > 0)
                if (frame.widthRatio >= frame.heightRatio) {
                    assertEquals("width is long edge for $frame @ $tier", tier.longEdge, size.width)
                    assertFalse("landscape height must not exceed width", size.height > size.width)
                } else {
                    assertEquals("height is long edge for $frame @ $tier", tier.longEdge, size.height)
                    assertFalse("portrait width must not exceed height", size.width > size.height)
                }
                val expectedAspect = frame.widthRatio.toDouble() / frame.heightRatio
                val actualAspect = size.width.toDouble() / size.height
                assertTrue(
                    "aspect drifted for $frame @ $tier: $actualAspect vs $expectedAspect",
                    kotlin.math.abs(actualAspect - expectedAspect) < 0.001,
                )
            }
        }
    }
}
