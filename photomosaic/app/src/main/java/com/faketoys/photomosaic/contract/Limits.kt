package com.faketoys.photomosaic.contract

// Frozen v1.0 public contract. See docs/work/photomosaic/engineering-contract.md section 4.1.

const val MAX_PHOTOS = 1000
const val MIN_MOSAIC_VALID_PHOTOS = 4          // 主图 + 至少 3 张素材
const val WORKING_COPY_MAX_EDGE_PX = 2048
const val WORKING_COPY_JPEG_QUALITY = 90
const val EXPORT_JPEG_QUALITY = 92
const val MAX_SOURCE_PIXELS = 100_000_000L
const val FALLBACK_PICKER_BATCH_LIMIT = 100    // 仅 API < 33 的保守请求上界，非平台返回值
const val GENERATION_DEBOUNCE_MILLIS = 120L
const val L3_MAX_BYTES = 12L * 1024 * 1024
const val L3_MAX_ENTRIES = 16
const val L2_HARD_CAP_BYTES = 32L * 1024 * 1024

enum class ProjectMode { MOSAIC, WALL }

enum class FrameRatio(val widthRatio: Int, val heightRatio: Int) {
    SQUARE(1, 1), PORTRAIT_4_5(4, 5), PORTRAIT_3_4(3, 4), LANDSCAPE_16_9(16, 9)
}

enum class Density(val numerator: Int, val denominator: Int) {
    LOW(1, 4), MEDIUM(1, 2), FULL(1, 1)
}

enum class WallSpacing(val gapFraction: Float) {
    NONE(0f), STANDARD(0.012f), LOOSE(0.024f)
}

enum class BackgroundPreset(val argb: Int) {
    PAPER_WHITE(0xFFFBF8F1.toInt()),
    WARM_BEIGE(0xFFEDE0CC.toInt()),
    LIGHT_GRAY(0xFFE6E6E8.toInt()),
    NEAR_BLACK(0xFF161618.toInt())
}

enum class ExportTier(val longEdge: Int) {
    HIGH(4096), BALANCED(3072), MEMORY_SAVER(2048)
}

enum class ExportFormat(val mimeType: String, val extension: String) {
    JPEG("image/jpeg", "jpg")
}

/**
 * User-selectable export encodings. Kept separate from the frozen v1.0 [ExportFormat] enum (which only lists the
 * legacy JPEG descriptor) so existing contracts and snapshot tests remain unchanged.
 */
enum class ExportImageFormat(val mimeType: String, val extension: String) {
    JPEG("image/jpeg", "jpg"),
    PNG("image/png", "png"),
}

const val EXPORT_LONG_EDGE_MIN = 2048
const val EXPORT_LONG_EDGE_MAX = 12288
const val EXPORT_JPEG_QUALITY_BALANCED = 92
const val EXPORT_JPEG_QUALITY_HIGH = 97
const val EXPORT_JPEG_QUALITY_ULTRA = 100

enum class ThemeMode { SYSTEM, LIGHT, DARK }
