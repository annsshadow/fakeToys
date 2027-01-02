package com.faketoys.photomosaic.contract

// Frozen v1.0 public contract. See docs/work/photomosaic/engineering-contract.md section 4.2.

data class PixelSize(val width: Int, val height: Int)

data class PhotoRecord(
    val id: String,
    val projectId: String,
    val orderIndex: Int,
    val state: PhotoState,
    val width: Int?,                 // 方向校正后的工作副本像素；READY 时非空
    val height: Int?,
    val sourceMime: String?,
    val sourceUriHash: String?,      // SHA-256(uri.toString()) hex；仅去重，绝不用于读取
    val failureReason: PhotoFailureReason?,
    val createdAtMillis: Long,
    val updatedAtMillis: Long
)

enum class PhotoState { IMPORTING, READY, UNAVAILABLE }

enum class PhotoFailureReason {
    UNSUPPORTED_FORMAT, DECODE_FAILED, READ_FAILED, TOO_LARGE,
    OUT_OF_SPACE, WRITE_FAILED, INTERNAL_COPY_MISSING
}

data class ProjectSettings(
    val frame: FrameRatio = FrameRatio.SQUARE,
    val density: Density = Density.FULL,              // MOSAIC 使用
    val mosaicMainPhotoId: String? = null,             // MOSAIC：项目内 READY 照片 id
    val mainFocalX: Float = 0.5f,                      // 0..1，主图 cover 焦点
    val mainFocalY: Float = 0.5f,
    val wallSpacing: WallSpacing = WallSpacing.STANDARD, // WALL 使用
    val wallBackground: BackgroundPreset = BackgroundPreset.PAPER_WHITE,
    val wallShuffleSeed: Long? = null                  // null = 导入顺序；非 null = 确定性打乱
)

data class ProjectRecord(
    val id: String,
    val name: String,
    val mode: ProjectMode,
    val settings: ProjectSettings,
    val createdAtMillis: Long,
    val updatedAtMillis: Long
)

data class ProjectSummary(
    val project: ProjectRecord,
    val acceptedCount: Int,          // N
    val validCount: Int,             // V
    val coverPhotoId: String?        // 主图（MOSAIC 且可用）或第一张 READY 照片
)

data class AppSettings(
    val onboardingSeen: Boolean = false,
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val lastExportTier: ExportTier? = null
)

data class DeviceProfile(
    val memoryClassMiB: Int,
    val maxHeapMiB: Int,
    val isLowRam: Boolean
)
