package com.faketoys.photomosaic.contract

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Locks the high-resolution export policy: device-safe caps (RAM band + heap + low-RAM), the attempt chain used for
 * OOM downgrades, frame dimensions and option validation. Legacy ExportTierPolicy is covered separately.
 */
class ExportOptionsPolicyTest {

    private val gib = 1024L * 1024L * 1024L

    @Test
    fun imageFormats_exposeCorrectMimeAndExtension() {
        assertEquals("image/jpeg", ExportImageFormat.JPEG.mimeType)
        assertEquals("jpg", ExportImageFormat.JPEG.extension)
        assertEquals("image/png", ExportImageFormat.PNG.mimeType)
        assertEquals("png", ExportImageFormat.PNG.extension)
        // Frozen legacy enum must remain JPEG-only.
        assertEquals(listOf(ExportFormat.JPEG), ExportFormat.entries)
    }

    @Test
    fun totalMemoryCaps_followRamBands() {
        assertNull(ExportOptionsPolicy.totalMemoryCapLongEdge(null))
        assertNull(ExportOptionsPolicy.totalMemoryCapLongEdge(0L))
        assertEquals(4096, ExportOptionsPolicy.totalMemoryCapLongEdge(2L * gib))
        assertEquals(4096, ExportOptionsPolicy.totalMemoryCapLongEdge(4L * gib))
        assertEquals(6144, ExportOptionsPolicy.totalMemoryCapLongEdge(6L * gib))
        assertEquals(8192, ExportOptionsPolicy.totalMemoryCapLongEdge(8L * gib))
        assertEquals(10000, ExportOptionsPolicy.totalMemoryCapLongEdge(12L * gib))
        assertEquals(12288, ExportOptionsPolicy.totalMemoryCapLongEdge(16L * gib))
    }

    @Test
    fun maxAllowedLongEdge_combinesRamHeapAndLowRam() {
        // 4 GB / 256 MiB heap: 4K ceiling.
        assertEquals(4096, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(256, 256, false), 4L * gib))
        // 6 GB / 512 MiB heap: 6K ceiling.
        assertEquals(6144, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), 6L * gib))
        // 8 GB / 512 MiB heap: 8K ceiling.
        assertEquals(8192, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), 8L * gib))
        // 12 GB device only gets 10K when the app heap can hold a 10000px bitmap.
        assertEquals(8192, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), 12L * gib))
        assertEquals(10000, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 1024, false), 12L * gib))
        // 16 GB / 1.5 GB heap: experimental 12K.
        assertEquals(12288, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 1536, false), 16L * gib))
        // 16 GB flagship with largeHeap: 12K is unlocked even when the reported heap is 512 MiB.
        assertEquals(12288, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), 16L * gib))
        assertEquals(12288, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 768, false), 16L * gib))
        // 16 GB with a small 384 MiB heap stays at its 6K heap cap, not the 12K flagship tier.
        assertEquals(6144, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 384, false), 16L * gib))
        // Generous-heap 4 GB emulator (576 MiB heap) may try 6K, one preset above its RAM band.
        assertEquals(6144, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 576, false), 4L * gib))
        // A 4 GB phone with a 512 MiB heap stays at 4K.
        assertEquals(4096, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), 4L * gib))
        // Low-RAM devices are always capped at 2K regardless of reported RAM/heap.
        assertEquals(2048, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, true), 8L * gib))
        // Tiny heaps stay at 2K even when total RAM is large.
        assertEquals(2048, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(128, 96, false), 8L * gib))
        // Unknown total RAM falls back to the heap cap.
        assertEquals(8192, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(512, 512, false), null))
        assertEquals(2048, ExportOptionsPolicy.maxAllowedLongEdge(DeviceProfile(128, 96, false), null))
    }

    @Test
    fun recommendedLongEdge_neverExceedsSafePreset() {
        assertEquals(4096, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 576, false), 4L * gib))
        assertEquals(4096, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(256, 256, false), 4L * gib))
        assertEquals(6144, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 512, false), 6L * gib))
        assertEquals(8192, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 512, false), 8L * gib))
        assertEquals(10000, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 1024, false), 12L * gib))
        assertEquals(12288, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 1536, false), 16L * gib))
        assertEquals(2048, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(512, 512, true), 8L * gib))
        assertEquals(2048, ExportOptionsPolicy.recommendedLongEdge(DeviceProfile(128, 96, false), null))
    }

    @Test
    fun attemptLongEdges_startsAtRequestThenFallsBackToLowerPresets() {
        val emulator = DeviceProfile(512, 576, false)
        assertEquals(
            listOf(6144, 4096, 3072, 2048),
            ExportOptionsPolicy.attemptLongEdges(emulator, 4L * gib, 6144),
        )
        // Request above the device ceiling starts at the highest allowed preset and reports a downgrade.
        assertEquals(
            listOf(6144, 4096, 3072, 2048),
            ExportOptionsPolicy.attemptLongEdges(emulator, 4L * gib, 8192),
        )
        val flagship = DeviceProfile(512, 512, false)
        assertEquals(
            listOf(8192, 6144, 4096, 3072, 2048),
            ExportOptionsPolicy.attemptLongEdges(flagship, 8L * gib, 8192),
        )
        assertEquals(listOf(2048), ExportOptionsPolicy.attemptLongEdges(flagship, 8L * gib, 2048))
        assertEquals(listOf(2048), ExportOptionsPolicy.attemptLongEdges(DeviceProfile(512, 512, true), 8L * gib, 4096))
        // Non-preset request inside the budget is tried verbatim first, then standard presets below it.
        assertEquals(
            listOf(5000, 4096, 3072, 2048),
            ExportOptionsPolicy.attemptLongEdges(flagship, 8L * gib, 5000),
        )
    }

    @Test
    fun attemptLongEdges_neverContainsUnsafeOrDuplicateSizes() {
        val profiles = listOf(
            DeviceProfile(128, 96, false),
            DeviceProfile(192, 192, false),
            DeviceProfile(256, 256, false),
            DeviceProfile(512, 512, false),
            DeviceProfile(512, 576, false),
            DeviceProfile(512, 1024, false),
            DeviceProfile(512, 1536, false),
            DeviceProfile(512, 512, true),
        )
        val memories = listOf(null, 2L * gib, 4L * gib, 6L * gib, 8L * gib, 12L * gib, 16L * gib)
        for (profile in profiles) {
            for (memory in memories) {
                val allowed = ExportOptionsPolicy.maxAllowedLongEdge(profile, memory)
                for (requested in ExportOptionsPolicy.PRESET_LONG_EDGES) {
                    val attempts = ExportOptionsPolicy.attemptLongEdges(profile, memory, requested)
                    assertTrue("empty attempts for $profile/$memory/$requested", attempts.isNotEmpty())
                    assertEquals("duplicates for $profile/$memory/$requested", attempts.distinct(), attempts)
                    assertEquals("must end at 2048", 2048, attempts.last())
                    assertEquals("must be descending", attempts.sortedDescending(), attempts)
                    assertTrue("exceeds allowed $allowed: $attempts", attempts.all { it <= allowed })
                    assertTrue("must not exceed requested", attempts.all { it <= requested })
                }
            }
        }
    }

    @Test
    fun dimensions_keepFrameAspectAtHighResolution() {
        assertEquals(PixelSize(6144, 6144), ExportOptionsPolicy.dimensions(FrameRatio.SQUARE, 6144))
        assertEquals(PixelSize(6144, 3456), ExportOptionsPolicy.dimensions(FrameRatio.LANDSCAPE_16_9, 6144))
        assertEquals(PixelSize(4915, 6144), ExportOptionsPolicy.dimensions(FrameRatio.PORTRAIT_4_5, 6144))
        assertEquals(PixelSize(4608, 6144), ExportOptionsPolicy.dimensions(FrameRatio.PORTRAIT_3_4, 6144))
        assertEquals(PixelSize(10000, 5625), ExportOptionsPolicy.dimensions(FrameRatio.LANDSCAPE_16_9, 10000))
        assertEquals(PixelSize(12288, 12288), ExportOptionsPolicy.dimensions(FrameRatio.SQUARE, 12288))
        assertEquals(PixelSize(2048, 1152), ExportOptionsPolicy.dimensions(FrameRatio.LANDSCAPE_16_9, 2048))
    }

    @Test
    fun fitsDeviceBudget_checksRangeDeviceCapAndPixelBudget() {
        val emulator = DeviceProfile(512, 576, false)
        assertTrue(ExportOptionsPolicy.fitsDeviceBudget(emulator, 4L * gib, FrameRatio.SQUARE, 6144))
        assertTrue(ExportOptionsPolicy.fitsDeviceBudget(emulator, 4L * gib, FrameRatio.LANDSCAPE_16_9, 6144))
        assertFalse(ExportOptionsPolicy.fitsDeviceBudget(emulator, 4L * gib, FrameRatio.SQUARE, 8192))
        assertFalse(ExportOptionsPolicy.fitsDeviceBudget(emulator, 4L * gib, FrameRatio.SQUARE, 2047))
        assertFalse(ExportOptionsPolicy.fitsDeviceBudget(emulator, 4L * gib, FrameRatio.SQUARE, 12289))
        assertFalse(ExportOptionsPolicy.fitsDeviceBudget(DeviceProfile(512, 512, true), 8L * gib, FrameRatio.SQUARE, 3072))
        assertTrue(ExportOptionsPolicy.fitsDeviceBudget(DeviceProfile(512, 512, true), 8L * gib, FrameRatio.SQUARE, 2048))
        assertFalse(ExportOptionsPolicy.fitsDeviceBudget(DeviceProfile(512, 1024, false), 12L * gib, FrameRatio.SQUARE, 12288))
        assertTrue(ExportOptionsPolicy.fitsDeviceBudget(DeviceProfile(512, 1536, false), 16L * gib, FrameRatio.SQUARE, 12288))
        assertEquals(6144L * 6144L, ExportOptionsPolicy.maxOutputPixels(emulator, 4L * gib))
    }

    @Test
    fun optionsValidation_guardsQualityAndLongEdge() {
        assertTrue(ExportOptionsPolicy.isValidOptions(ExportOptions()))
        assertTrue(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.PNG, 92, 12288)))
        assertTrue(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.JPEG, 100, 2048)))
        assertTrue(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.JPEG, 1, null)))
        assertFalse(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.JPEG, 0, 4096)))
        assertFalse(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.JPEG, 101, 4096)))
        assertFalse(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.PNG, 92, 2047)))
        assertFalse(ExportOptionsPolicy.isValidOptions(ExportOptions(ExportImageFormat.PNG, 92, 12289)))
        assertFalse(ExportOptionsPolicy.isValidJpegQuality(0))
        assertTrue(ExportOptionsPolicy.isValidJpegQuality(100))
    }

    @Test
    fun legacyDefaultsAndTierMapping_areStable() {
        val options = ExportOptions()
        assertTrue(options.isLegacy)
        assertEquals(ExportImageFormat.JPEG, options.format)
        assertEquals(EXPORT_JPEG_QUALITY, options.jpegQuality)
        assertNull(options.longEdge)
        assertFalse(ExportOptions(ExportImageFormat.JPEG, EXPORT_JPEG_QUALITY, 4096).isLegacy)
        assertFalse(ExportOptions(ExportImageFormat.JPEG, 97, null).isLegacy)
        assertFalse(ExportOptions(ExportImageFormat.PNG, EXPORT_JPEG_QUALITY, null).isLegacy)

        assertEquals(listOf(92, 97, 100), ExportOptionsPolicy.JPEG_QUALITY_PRESETS)
        assertEquals(ExportTier.MEMORY_SAVER, ExportOptionsPolicy.tierForLongEdge(2048))
        assertEquals(ExportTier.BALANCED, ExportOptionsPolicy.tierForLongEdge(3072))
        assertEquals(ExportTier.HIGH, ExportOptionsPolicy.tierForLongEdge(4096))
        assertEquals(ExportTier.HIGH, ExportOptionsPolicy.tierForLongEdge(6144))
        assertEquals(ExportTier.HIGH, ExportOptionsPolicy.tierForLongEdge(12288))

        val request = ExportRequest("p", RenderPlan("p", ProjectMode.WALL, FrameRatio.SQUARE, 1f, 1, 1, emptyList(), emptyList(), 0, "h"), ExportTier.BALANCED)
        assertTrue(request.options.isLegacy)
        assertEquals(3072, ExportOptionsPolicy.requestedLongEdge(request))
        assertEquals(8192, ExportOptionsPolicy.requestedLongEdge(request.copy(options = ExportOptions(longEdge = 8192))))
    }
}
