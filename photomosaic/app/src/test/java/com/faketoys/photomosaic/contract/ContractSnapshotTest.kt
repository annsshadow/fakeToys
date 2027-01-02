package com.faketoys.photomosaic.contract

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Guards the frozen v1.0 contract values that cross owner boundaries (importer, renderer, exporter,
 * persistence). Changing any of these values is a contract change and must go through change control.
 */
class ContractSnapshotTest {

    @Test
    fun limits_matchFrozenV1() {
        assertEquals(1000, MAX_PHOTOS)
        assertEquals(4, MIN_MOSAIC_VALID_PHOTOS)
        assertEquals(2048, WORKING_COPY_MAX_EDGE_PX)
        assertEquals(90, WORKING_COPY_JPEG_QUALITY)
        assertEquals(92, EXPORT_JPEG_QUALITY)
        assertEquals(100_000_000L, MAX_SOURCE_PIXELS)
        assertEquals(100, FALLBACK_PICKER_BATCH_LIMIT)
        assertEquals(120L, GENERATION_DEBOUNCE_MILLIS)
        assertEquals(12L * 1024 * 1024, L3_MAX_BYTES)
        assertEquals(16, L3_MAX_ENTRIES)
        assertEquals(32L * 1024 * 1024, L2_HARD_CAP_BYTES)
    }

    @Test
    fun projectAndPhotoEnums_exposeFrozenNames() {
        assertEquals(listOf("MOSAIC", "WALL"), ProjectMode.entries.map { it.name })
        assertEquals(listOf("IMPORTING", "READY", "UNAVAILABLE"), PhotoState.entries.map { it.name })
        assertEquals(
            listOf(
                "UNSUPPORTED_FORMAT", "DECODE_FAILED", "READ_FAILED", "TOO_LARGE",
                "OUT_OF_SPACE", "WRITE_FAILED", "INTERNAL_COPY_MISSING",
            ),
            PhotoFailureReason.entries.map { it.name },
        )
        assertEquals(listOf("SYSTEM", "LIGHT", "DARK"), ThemeMode.entries.map { it.name })
    }

    @Test
    fun frameRatios_matchFrozenTable() {
        assertEquals(
            listOf(
                FrameRatio.SQUARE to (1 to 1),
                FrameRatio.PORTRAIT_4_5 to (4 to 5),
                FrameRatio.PORTRAIT_3_4 to (3 to 4),
                FrameRatio.LANDSCAPE_16_9 to (16 to 9),
            ),
            FrameRatio.entries.map { it to (it.widthRatio to it.heightRatio) },
        )
    }

    @Test
    fun densityAndWallSpacing_matchFrozenValues() {
        assertEquals(1 to 4, Density.LOW.numerator to Density.LOW.denominator)
        assertEquals(1 to 2, Density.MEDIUM.numerator to Density.MEDIUM.denominator)
        assertEquals(1 to 1, Density.FULL.numerator to Density.FULL.denominator)

        assertEquals(0f, WallSpacing.NONE.gapFraction, 0f)
        assertEquals(0.012f, WallSpacing.STANDARD.gapFraction, 0f)
        assertEquals(0.024f, WallSpacing.LOOSE.gapFraction, 0f)
    }

    @Test
    fun backgroundPresets_matchFrozenArgbValues() {
        assertEquals(0xFFFBF8F1.toInt(), BackgroundPreset.PAPER_WHITE.argb)
        assertEquals(0xFFEDE0CC.toInt(), BackgroundPreset.WARM_BEIGE.argb)
        assertEquals(0xFFE6E6E8.toInt(), BackgroundPreset.LIGHT_GRAY.argb)
        assertEquals(0xFF161618.toInt(), BackgroundPreset.NEAR_BLACK.argb)
    }

    @Test
    fun exportTiersAndFormat_matchFrozenValues() {
        assertEquals(listOf("HIGH", "BALANCED", "MEMORY_SAVER"), ExportTier.entries.map { it.name })
        assertEquals(4096, ExportTier.HIGH.longEdge)
        assertEquals(3072, ExportTier.BALANCED.longEdge)
        assertEquals(2048, ExportTier.MEMORY_SAVER.longEdge)

        assertEquals(listOf(ExportFormat.JPEG), ExportFormat.entries)
        assertEquals("image/jpeg", ExportFormat.JPEG.mimeType)
        assertEquals("jpg", ExportFormat.JPEG.extension)
    }

    @Test
    fun defaultModels_matchFrozenDefaults() {
        val settings = ProjectSettings()
        assertEquals(FrameRatio.SQUARE, settings.frame)
        assertEquals(Density.FULL, settings.density)
        assertNull(settings.mosaicMainPhotoId)
        assertEquals(0.5f, settings.mainFocalX, 0f)
        assertEquals(0.5f, settings.mainFocalY, 0f)
        assertEquals(WallSpacing.STANDARD, settings.wallSpacing)
        assertEquals(BackgroundPreset.PAPER_WHITE, settings.wallBackground)
        assertNull(settings.wallShuffleSeed)

        val appSettings = AppSettings()
        assertEquals(false, appSettings.onboardingSeen)
        assertEquals(ThemeMode.SYSTEM, appSettings.themeMode)
        assertNull(appSettings.lastExportTier)
    }
}
