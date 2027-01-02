package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ThemeMode
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.data.local.PhotoEntity
import com.faketoys.photomosaic.data.local.ProjectEntity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EntityAndSettingsCodecTest {
    @Test
    fun settingsCodec_defaultsMissingAndUnknownValues() {
        assertEquals(AppSettings(), SettingsCodec.decode(null, null, null))
        assertEquals(
            AppSettings(onboardingSeen = true, themeMode = ThemeMode.DARK, lastExportTier = ExportTier.HIGH),
            SettingsCodec.decode(true, "DARK", "HIGH"),
        )
        assertEquals(
            AppSettings(onboardingSeen = false, themeMode = ThemeMode.SYSTEM, lastExportTier = null),
            SettingsCodec.decode(false, "dark", "ULTRA"),
        )
        assertNull(SettingsCodec.parseEnumName<ExportTier>(""))
        assertNull(SettingsCodec.parseEnumName<ExportTier>("HIGH "))
        assertEquals(ExportTier.MEMORY_SAVER, SettingsCodec.parseEnumName<ExportTier>("MEMORY_SAVER"))
    }

    @Test
    fun newProjectRecord_usesModeSpecificDefaultNameAndDefaultSettings() {
        val mosaic = newProjectRecord("p1", ProjectMode.MOSAIC, 123L)
        assertEquals(MOSAIC_DEFAULT_NAME, mosaic.name)
        assertEquals(ProjectMode.MOSAIC, mosaic.mode)
        assertEquals(ProjectSettings(), mosaic.settings)
        assertEquals(123L, mosaic.createdAtMillis)
        assertEquals(123L, mosaic.updatedAtMillis)

        val wall = newProjectRecord("p2", ProjectMode.WALL, 456L)
        assertEquals(WALL_DEFAULT_NAME, wall.name)
        assertEquals(ProjectMode.WALL, wall.mode)
        assertTrue(MOSAIC_DEFAULT_NAME != WALL_DEFAULT_NAME)
    }

    @Test
    fun projectRecord_roundTripsEveryPersistedField() {
        val record = ProjectRecord(
            id = "project-1",
            name = "测试",
            mode = ProjectMode.WALL,
            settings = ProjectSettings(
                frame = FrameRatio.PORTRAIT_3_4,
                density = Density.MEDIUM,
                mosaicMainPhotoId = "photo-main",
                mainFocalX = 0.25f,
                mainFocalY = 0.75f,
                wallSpacing = WallSpacing.LOOSE,
                wallBackground = BackgroundPreset.NEAR_BLACK,
                wallShuffleSeed = -42L,
            ),
            createdAtMillis = 1000L,
            updatedAtMillis = 2000L,
        )
        val entity = record.toEntity()
        assertEquals("WALL", entity.mode)
        assertEquals("PORTRAIT_3_4", entity.frame)
        assertEquals("NEAR_BLACK", entity.wallBackground)
        assertEquals(-42L, entity.wallShuffleSeed)
        assertEquals(record, entity.toRecord())
    }

    @Test
    fun projectEntity_withUnknownEnumStoredTextFallsBackSafely() {
        val entity = newProjectRecord("p1", ProjectMode.MOSAIC, 1L).toEntity().copy(
            name = "x",
            mode = "FUTURE",
            frame = "BROKEN",
            density = "BROKEN",
            wallSpacing = "BROKEN",
            wallBackground = "BROKEN",
        )
        val record = entity.toRecord()
        assertEquals(ProjectMode.MOSAIC, record.mode)
        assertEquals(FrameRatio.SQUARE, record.settings.frame)
        assertEquals(Density.FULL, record.settings.density)
        assertEquals(WallSpacing.STANDARD, record.settings.wallSpacing)
        assertEquals(BackgroundPreset.PAPER_WHITE, record.settings.wallBackground)
        assertEquals("x", record.name)
    }

    @Test
    fun photoRecord_roundTripsAllStatesAndFailureReasons() {
        for (state in PhotoState.entries) {
            for (reason in listOf<PhotoFailureReason?>(null) + PhotoFailureReason.entries) {
                val record = PhotoRecord(
                    id = "photo-1",
                    projectId = "project-1",
                    orderIndex = 9,
                    state = state,
                    width = if (state == PhotoState.READY) 123 else null,
                    height = if (state == PhotoState.READY) 45 else null,
                    sourceMime = "image/png",
                    sourceUriHash = "a".repeat(64),
                    failureReason = reason,
                    createdAtMillis = 10L,
                    updatedAtMillis = 20L,
                )
                assertEquals(record, record.toEntity().toRecord())
            }
        }
        val broken = PhotoEntity(
            id = "p",
            projectId = "x",
            orderIndex = 0,
            state = "NEW_STATE",
            width = null,
            height = null,
            sourceMime = null,
            sourceUriHash = null,
            failureReason = "NEW_REASON",
            createdAtMillis = 0L,
            updatedAtMillis = 0L,
        ).toRecord()
        assertEquals(PhotoState.UNAVAILABLE, broken.state)
        assertNull(broken.failureReason)
    }

    @Test
    fun withSettingsAndMarkedUnavailable_arePureUpdatedCopies() {
        val original = newProjectRecord("p1", ProjectMode.MOSAIC, 1L).toEntity()
        val settings = ProjectSettings(
            frame = FrameRatio.LANDSCAPE_16_9,
            density = Density.LOW,
            mosaicMainPhotoId = "m",
            mainFocalX = 0.1f,
            mainFocalY = 0.9f,
            wallSpacing = WallSpacing.NONE,
            wallBackground = BackgroundPreset.LIGHT_GRAY,
            wallShuffleSeed = 99L,
        )
        val updated = original.withSettings(settings, 500L)
        assertEquals("p1", original.id)
        assertNull(original.mosaicMainPhotoId)
        assertEquals(500L, updated.updatedAtMillis)
        assertEquals(1L, updated.createdAtMillis)
        assertEquals(settings, updated.toRecord().settings)

        val photo = PhotoRecord(
            id = "p",
            projectId = "p1",
            orderIndex = 0,
            state = PhotoState.READY,
            width = 10,
            height = 20,
            sourceMime = "image/jpeg",
            sourceUriHash = null,
            failureReason = null,
            createdAtMillis = 1L,
            updatedAtMillis = 2L,
        ).toEntity()
        val missing = photo.markedUnavailable(PhotoFailureReason.INTERNAL_COPY_MISSING, 700L)
        assertEquals(PhotoState.UNAVAILABLE.name, missing.state)
        assertEquals(PhotoFailureReason.INTERNAL_COPY_MISSING.name, missing.failureReason)
        assertEquals(700L, missing.updatedAtMillis)
        assertEquals(PhotoState.READY.name, photo.state)
        assertEquals(10, missing.width)
    }

    @Test
    fun shouldClearMainPhoto_onlyWhenRemovedSetContainsCurrentMain() {
        assertFalse(shouldClearMainPhoto(null, listOf("a")))
        assertFalse(shouldClearMainPhoto(null, emptyList()))
        assertFalse(shouldClearMainPhoto("main", emptyList()))
        assertFalse(shouldClearMainPhoto("main", listOf("other")))
        assertTrue(shouldClearMainPhoto("main", listOf("other", "main")))
    }

    @Test
    fun summarizeProject_mosaicCoverPrefersReadyMainAndCountsAllAcceptedRows() {
        val project = newProjectRecord("p1", ProjectMode.MOSAIC, 1L).toEntity()
            .withSettings(ProjectSettings(mosaicMainPhotoId = "main"), 2L)
        val photos = listOf(
            photo("first", "p1", orderIndex = 0, state = PhotoState.READY),
            photo("importing", "p1", orderIndex = 1, state = PhotoState.IMPORTING),
            photo("failed", "p1", orderIndex = 2, state = PhotoState.UNAVAILABLE, reason = PhotoFailureReason.DECODE_FAILED),
            photo("main", "p1", orderIndex = 3, state = PhotoState.READY),
            photo("other-project", "p2", orderIndex = 0, state = PhotoState.READY),
        )
        val summary = summarizeProject(project, photos)
        assertEquals(project.toRecord(), summary.project)
        assertEquals(4, summary.acceptedCount) // all rows of this project, including failed/importing
        assertEquals(2, summary.validCount) // READY only: first + main
        assertEquals("main", summary.coverPhotoId)
    }

    @Test
    fun summarizeProject_mosaicFallsBackWhenMainIsUnavailableOrAbsent() {
        val project = newProjectRecord("p1", ProjectMode.MOSAIC, 1L).toEntity()
            .withSettings(ProjectSettings(mosaicMainPhotoId = "main"), 2L)
        val photos = listOf(
            photo("zeta", "p1", orderIndex = 2, state = PhotoState.READY),
            photo("main", "p1", orderIndex = 0, state = PhotoState.UNAVAILABLE, reason = PhotoFailureReason.INTERNAL_COPY_MISSING),
            photo("alpha", "p1", orderIndex = 1, state = PhotoState.READY),
        )
        val summary = summarizeProject(project, photos)
        assertEquals(3, summary.acceptedCount)
        assertEquals(2, summary.validCount)
        assertEquals("alpha", summary.coverPhotoId) // orderIndex ascending, not list order

        val wall = newProjectRecord("p1", ProjectMode.WALL, 1L).toEntity()
            .withSettings(ProjectSettings(mosaicMainPhotoId = "main"), 2L)
        val wallSummary = summarizeProject(wall, photos)
        assertEquals("alpha", wallSummary.coverPhotoId) // WALL ignores a lingering mosaicMainPhotoId
        assertEquals(2, wallSummary.validCount)
        assertEquals(3, wallSummary.acceptedCount)
    }

    @Test
    fun summarizeProject_noReadyPhotosHasNullCoverAndZeroValid() {
        val project = newProjectRecord("p1", ProjectMode.WALL, 1L).toEntity()
        val photos = listOf(
            photo("a", "p1", orderIndex = 0, state = PhotoState.IMPORTING),
            photo("b", "p1", orderIndex = 1, state = PhotoState.UNAVAILABLE, reason = PhotoFailureReason.READ_FAILED),
        )
        val summary = summarizeProject(project, photos)
        assertEquals(2, summary.acceptedCount)
        assertEquals(0, summary.validCount)
        assertNull(summary.coverPhotoId)
        assertEquals(0, summarizeProject(project, emptyList()).acceptedCount)
        assertNull(summarizeProject(project, emptyList()).coverPhotoId)
    }

    @Test
    fun summarizeProject_readyTiesBreakByPhotoIdDeterministically() {
        val project = newProjectRecord("p1", ProjectMode.WALL, 1L).toEntity()
        val photos = listOf(
            photo("bbbb", "p1", orderIndex = 1, state = PhotoState.READY),
            photo("aaaa", "p1", orderIndex = 1, state = PhotoState.READY),
        )
        assertEquals("aaaa", summarizeProject(project, photos).coverPhotoId)
        // Input order must not matter: the smallest ready photo id wins every invocation.
        assertEquals("aaaa", summarizeProject(project, photos.reversed()).coverPhotoId)
    }

    private fun photo(
        id: String,
        projectId: String,
        orderIndex: Int,
        state: PhotoState,
        reason: PhotoFailureReason? = null,
    ): PhotoEntity = PhotoEntity(
        id = id,
        projectId = projectId,
        orderIndex = orderIndex,
        state = state.name,
        width = if (state == PhotoState.READY) 10 else null,
        height = if (state == PhotoState.READY) 10 else null,
        sourceMime = "image/jpeg",
        sourceUriHash = id,
        failureReason = reason?.name,
        createdAtMillis = 1L,
        updatedAtMillis = 1L,
    )
}
