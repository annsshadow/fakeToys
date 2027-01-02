package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.data.local.PhotoEntity
import com.faketoys.photomosaic.data.local.ProjectEntity

internal const val MOSAIC_DEFAULT_NAME = "未命名马赛克"
internal const val WALL_DEFAULT_NAME = "未命名照片墙"

internal fun defaultProjectName(mode: ProjectMode): String = when (mode) {
    ProjectMode.MOSAIC -> MOSAIC_DEFAULT_NAME
    ProjectMode.WALL -> WALL_DEFAULT_NAME
}

internal fun newProjectRecord(id: String, mode: ProjectMode, nowMillis: Long): ProjectRecord =
    ProjectRecord(
        id = id,
        name = defaultProjectName(mode),
        mode = mode,
        settings = ProjectSettings(),
        createdAtMillis = nowMillis,
        updatedAtMillis = nowMillis,
    )

internal fun ProjectRecord.toEntity(): ProjectEntity = ProjectEntity(
    id = id,
    name = name,
    mode = mode.name,
    frame = settings.frame.name,
    density = settings.density.name,
    mosaicMainPhotoId = settings.mosaicMainPhotoId,
    mainFocalX = settings.mainFocalX,
    mainFocalY = settings.mainFocalY,
    wallSpacing = settings.wallSpacing.name,
    wallBackground = settings.wallBackground.name,
    wallShuffleSeed = settings.wallShuffleSeed,
    createdAtMillis = createdAtMillis,
    updatedAtMillis = updatedAtMillis,
)

internal fun PhotoRecord.toEntity(): PhotoEntity = PhotoEntity(
    id = id,
    projectId = projectId,
    orderIndex = orderIndex,
    state = state.name,
    width = width,
    height = height,
    sourceMime = sourceMime,
    sourceUriHash = sourceUriHash,
    failureReason = failureReason?.name,
    createdAtMillis = createdAtMillis,
    updatedAtMillis = updatedAtMillis,
)

internal fun ProjectEntity.toRecord(): ProjectRecord = ProjectRecord(
    id = id,
    name = name,
    mode = SettingsCodec.parseEnumName<ProjectMode>(mode) ?: ProjectMode.MOSAIC,
    settings = ProjectSettings(
        frame = SettingsCodec.parseEnumName<FrameRatio>(frame) ?: FrameRatio.SQUARE,
        density = SettingsCodec.parseEnumName<Density>(density) ?: Density.FULL,
        mosaicMainPhotoId = mosaicMainPhotoId,
        mainFocalX = mainFocalX,
        mainFocalY = mainFocalY,
        wallSpacing = SettingsCodec.parseEnumName<WallSpacing>(wallSpacing) ?: WallSpacing.STANDARD,
        wallBackground = SettingsCodec.parseEnumName<BackgroundPreset>(wallBackground)
            ?: BackgroundPreset.PAPER_WHITE,
        wallShuffleSeed = wallShuffleSeed,
    ),
    createdAtMillis = createdAtMillis,
    updatedAtMillis = updatedAtMillis,
)

internal fun PhotoEntity.toRecord(): PhotoRecord = PhotoRecord(
    id = id,
    projectId = projectId,
    orderIndex = orderIndex,
    state = SettingsCodec.parseEnumName<PhotoState>(state) ?: PhotoState.UNAVAILABLE,
    width = width,
    height = height,
    sourceMime = sourceMime,
    sourceUriHash = sourceUriHash,
    failureReason = SettingsCodec.parseEnumName<PhotoFailureReason>(failureReason),
    createdAtMillis = createdAtMillis,
    updatedAtMillis = updatedAtMillis,
)

internal fun ProjectEntity.withSettings(settings: ProjectSettings, updatedAtMillis: Long): ProjectEntity =
    copy(
        frame = settings.frame.name,
        density = settings.density.name,
        mosaicMainPhotoId = settings.mosaicMainPhotoId,
        mainFocalX = settings.mainFocalX,
        mainFocalY = settings.mainFocalY,
        wallSpacing = settings.wallSpacing.name,
        wallBackground = settings.wallBackground.name,
        wallShuffleSeed = settings.wallShuffleSeed,
        updatedAtMillis = updatedAtMillis,
    )

internal fun PhotoEntity.markedUnavailable(reason: PhotoFailureReason, updatedAtMillis: Long): PhotoEntity =
    copy(
        state = PhotoState.UNAVAILABLE.name,
        failureReason = reason.name,
        updatedAtMillis = updatedAtMillis,
    )

internal fun shouldClearMainPhoto(currentMainPhotoId: String?, removedPhotoIds: Collection<String>): Boolean =
    currentMainPhotoId != null && removedPhotoIds.contains(currentMainPhotoId)

/** Project summary counts and cover rules, independent of Room so they can be unit-tested on the JVM. */
internal fun summarizeProject(project: ProjectEntity, photos: List<PhotoEntity>): ProjectSummary {
    val record = project.toRecord()
    val projectPhotos = photos.filter { it.projectId == project.id }
    val ready = projectPhotos
        .filter { it.state == PhotoState.READY.name }
        .sortedWith(compareBy<PhotoEntity> { it.orderIndex }.thenBy { it.id })
    val mainPhotoId = record.settings.mosaicMainPhotoId
    val coverPhotoId = when {
        record.mode == ProjectMode.MOSAIC && mainPhotoId != null && ready.any { it.id == mainPhotoId } -> mainPhotoId
        else -> ready.firstOrNull()?.id
    }
    return ProjectSummary(
        project = record,
        acceptedCount = projectPhotos.size,
        validCount = ready.size,
        coverPhotoId = coverPhotoId,
    )
}
