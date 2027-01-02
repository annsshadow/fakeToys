package com.faketoys.photomosaic.ui.state

import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.contract.FrameRatio
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Specs for the export sheet's device-safe resolution presets and format-aware suggested file names. */
class ExportUiOptionsTest {

    private val gib = 1024L * 1024L * 1024L

    @Test
    fun resolutionOptions_emulator4gbWith576mHeap_offers6kButRecommends4k() {
        val options = exportResolutionOptions(DeviceProfile(512, 576, false), 4L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(6144, 4096, 3072, 2048), options.map { it.longEdge })
        assertEquals(listOf(4096), options.filter { it.recommended }.map { it.longEdge })
        assertTrue(options.none { it.experimental })
        assertEquals(4096, initialSelectedLongEdge(options))
        val sixK = options.first { it.longEdge == 6144 }
        assertEquals(6144, sixK.width)
        assertEquals(6144, sixK.height)
        val twoK = options.first { it.longEdge == 2048 }
        assertEquals(2048, twoK.width)
        assertEquals(2048, twoK.height)
    }

    @Test
    fun resolutionOptions_followFrameAspectAndDescendingOrder() {
        val options = exportResolutionOptions(DeviceProfile(512, 576, false), 4L * gib, FrameRatio.LANDSCAPE_16_9)
        assertEquals(listOf(6144, 4096, 3072, 2048), options.map { it.longEdge })
        val sixK = options.first { it.longEdge == 6144 }
        assertEquals(6144, sixK.width)
        assertEquals(3456, sixK.height)
        val fourK = options.first { it.longEdge == 4096 }
        assertEquals(4096, fourK.width)
        assertEquals(2304, fourK.height)
        val portrait = exportResolutionOptions(DeviceProfile(512, 576, false), 4L * gib, FrameRatio.PORTRAIT_4_5)
        val portraitSixK = portrait.first { it.longEdge == 6144 }
        assertEquals(4915, portraitSixK.width)
        assertEquals(6144, portraitSixK.height)
    }

    @Test
    fun resolutionOptions_hideUnsafeSizesForSmallAndLowRamDevices() {
        val fourGb = exportResolutionOptions(DeviceProfile(256, 256, false), 4L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(4096, 3072, 2048), fourGb.map { it.longEdge })
        assertEquals(listOf(4096), fourGb.filter { it.recommended }.map { it.longEdge })

        val lowRam = exportResolutionOptions(DeviceProfile(512, 512, true), 8L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(2048), lowRam.map { it.longEdge })
        assertTrue(lowRam.single().recommended)

        val tiny = exportResolutionOptions(DeviceProfile(128, 96, false), 8L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(2048), tiny.map { it.longEdge })
        assertTrue(tiny.single().recommended)
    }

    @Test
    fun resolutionOptions_expose8k10k12kOnlyWhenDeviceCanTryThem() {
        val eight = exportResolutionOptions(DeviceProfile(512, 512, false), 8L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(8192, 6144, 4096, 3072, 2048), eight.map { it.longEdge })
        assertEquals(8192, initialSelectedLongEdge(eight))
        assertTrue(eight.none { it.experimental })

        val twelve = exportResolutionOptions(DeviceProfile(512, 1024, false), 12L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(10000, 8192, 6144, 4096, 3072, 2048), twelve.map { it.longEdge })
        val tenK = twelve.first { it.longEdge == 10000 }
        assertTrue(tenK.recommended)
        assertTrue(tenK.experimental)

        val sixteen = exportResolutionOptions(DeviceProfile(512, 1536, false), 16L * gib, FrameRatio.SQUARE)
        assertEquals(listOf(12288, 10000, 8192, 6144, 4096, 3072, 2048), sixteen.map { it.longEdge })
        val twelveK = sixteen.first { it.longEdge == 12288 }
        assertTrue(twelveK.recommended)
        assertTrue(twelveK.experimental)
        assertEquals(12288, twelveK.width)
    }

    @Test
    fun resolutionOptions_alwaysContainRecommendedPreset() {
        val profiles = listOf(
            DeviceProfile(0, 0, false),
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
                for (frame in FrameRatio.entries) {
                    val options = exportResolutionOptions(profile, memory, frame)
                    assertTrue("no options for $profile/$memory/$frame", options.isNotEmpty())
                    assertEquals("recommended must be shown", 1, options.count { it.recommended })
                    assertTrue("descending order", options.map { it.longEdge }.sortedDescending() == options.map { it.longEdge })
                    assertTrue("long edge must equal max dimension", options.all { maxOf(it.width, it.height) == it.longEdge })
                    assertTrue("always at least 2048 available", options.none { it.longEdge < 2048 })
                    assertEquals("no duplicate presets", options.size, options.map { it.longEdge }.distinct().size)
                }
            }
        }
    }

    @Test
    fun suggestExportFileName_usesChosenFormatExtension() {
        val jpg = suggestExportFileName(0L)
        assertEquals("PhotoMosaic_19700101_000000_000.jpg", jpg)
        val png = suggestExportFileName(0L, ExportImageFormat.PNG)
        assertEquals("PhotoMosaic_19700101_000000_000.png", png)
        val jpeg = suggestExportFileName(0L, ExportImageFormat.JPEG)
        assertEquals(jpg, jpeg)
    }
}
