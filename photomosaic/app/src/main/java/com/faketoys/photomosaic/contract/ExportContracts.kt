package com.faketoys.photomosaic.contract

import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.coroutines.flow.StateFlow

// Frozen v1.0 public contract. See docs/work/photomosaic/engineering-contract.md section 4.6.

interface PreviewTileProvider {
    /** 立即返回可画的位图（精确档或较低档放大）；未命中则异步调度加载并返回 null。requiredPx = 目标物理像素（取较长边）。 */
    fun get(projectId: String, photoId: String, requiredPx: Int): ImageBitmap?
    /** 每次有瓦片加载完成/缓存清空后自增；预览在绘制时读取以触发重绘。 */
    val version: StateFlow<Int>
    /** ComponentCallbacks2 的 onTrimMemory level：>=10 驱逐到 0.5×预算；>=20 清空。 */
    fun trim(level: Int)
    fun clear()
}

sealed interface ExportTarget {
    data object Gallery : ExportTarget
    data class Document(val documentUri: String) : ExportTarget
}

enum class ExportStage { PREPARING, RENDERING, ENCODING, SAVING }

enum class ExportErrorCode {
    OUT_OF_MEMORY, MATERIAL_UNAVAILABLE, STORAGE_FULL, ENCODE_FAILED, SAVE_FAILED, INVALID_REQUEST
}

data class ExportFailure(
    val code: ExportErrorCode,
    val detail: String? = null,                 // 技术短码，不含 URI/路径/文件名
    val affectedPhotoIds: List<String> = emptyList()
)

/**
 * Optional high-resolution export settings. The default instance describes the legacy v1.0 behaviour
 * (JPEG quality 92 at the requested [ExportTier]'s long edge) so 3-argument [ExportRequest] calls keep the exact old
 * pipeline. New exports may choose PNG lossless, a higher JPEG quality and/or a larger long edge (2048..12288).
 */
data class ExportOptions(
    val format: ExportImageFormat = ExportImageFormat.JPEG,
    val jpegQuality: Int = EXPORT_JPEG_QUALITY,
    val longEdge: Int? = null,                  // null = use the requested ExportTier.longEdge
) {
    val isLegacy: Boolean get() = this == DEFAULT

    companion object {
        val DEFAULT = ExportOptions()
    }
}

data class ExportRequest(
    val projectId: String,
    val plan: RenderPlan,
    val tier: ExportTier,
    val options: ExportOptions = ExportOptions(),
)

data class ExportSuccess(
    val projectId: String,
    val outputUri: String,
    val displayName: String,
    val relativeLocation: String?,              // Gallery: "Pictures/PhotoMosaic"；Document: null（用户选择的位置）
    val width: Int,
    val height: Int,
    val tier: ExportTier,
    val requestedTier: ExportTier,
    val autoDowngraded: Boolean,
    val format: ExportFormat,
    val byteCount: Long,
    val elapsedMillis: Long,
    val outputFormat: ExportImageFormat = ExportImageFormat.JPEG,   // actual encoding (format stays the legacy JPEG descriptor)
    val jpegQuality: Int = EXPORT_JPEG_QUALITY,                     // applied JPEG quality; 0 for PNG (lossless)
    val actualLongEdge: Int = 0,                                    // 0 = legacy result, use tier.longEdge
    val requestedLongEdge: Int = 0,                                 // 0 = legacy result, use requestedTier.longEdge
)

sealed interface ExportState {
    data object Idle : ExportState
    data class Running(
        val projectId: String,
        val requestedTier: ExportTier,
        val activeTier: ExportTier,
        val stage: ExportStage,
        val completedCells: Int,
        val totalCells: Int,
        val isRetryAfterOom: Boolean,
        val requestedLongEdge: Int = 0,                             // 0 = legacy running state, use requestedTier.longEdge
        val activeLongEdge: Int = 0,                                // 0 = legacy running state, use activeTier.longEdge
        val outputFormat: ExportImageFormat = ExportImageFormat.JPEG,
        val jpegQuality: Int = EXPORT_JPEG_QUALITY,
    ) : ExportState
    data class Succeeded(val result: ExportSuccess) : ExportState
    data class Failed(val projectId: String, val failure: ExportFailure) : ExportState
    data class Cancelled(val projectId: String) : ExportState
    data class Interrupted(val projectId: String?) : ExportState
}

interface ExportCoordinator {
    val state: StateFlow<ExportState>
    /** 非挂起、应用作用域执行；Running 时或请求无效返回 false。 */
    fun startExport(request: ExportRequest, target: ExportTarget): Boolean
    fun cancelExport()
    /** Succeeded/Failed/Cancelled/Interrupted -> Idle；其它状态 no-op。 */
    fun acknowledgeTerminal()
}

/**
 * Device-safe policy for the high-resolution export options. Legacy [ExportTierPolicy] stays untouched; this object
 * only governs requests that carry non-default [ExportOptions].
 *
 * Caps combine the device's total RAM band with the per-app heap budget ([DeviceProfile.maxHeapMiB]) and the low-RAM
 * flag so the UI never offers a size the process cannot allocate. A generous-heap device (for example a 4 GB emulator
 * with a 576 MiB heap) may try one preset above its RAM band; an OutOfMemoryError falls back to the next lower preset.
 */
object ExportOptionsPolicy {
    val JPEG_QUALITY_PRESETS: List<Int> = listOf(
        EXPORT_JPEG_QUALITY_BALANCED,
        EXPORT_JPEG_QUALITY_HIGH,
        EXPORT_JPEG_QUALITY_ULTRA,
    )

    /** All recognised long-edge presets, ascending. */
    val PRESET_LONG_EDGES: List<Int> = listOf(2048, 3072, 4096, 6144, 8192, 10000, 12288)

    private const val MIB = 1024L * 1024L
    private const val GIB = 1024L * MIB

    fun isValidJpegQuality(quality: Int): Boolean = quality in 1..100

    fun isValidLongEdge(longEdge: Int): Boolean = longEdge in EXPORT_LONG_EDGE_MIN..EXPORT_LONG_EDGE_MAX

    fun isValidOptions(options: ExportOptions): Boolean =
        isValidJpegQuality(options.jpegQuality) && (options.longEdge == null || isValidLongEdge(options.longEdge))

    /** Long edge requested by [request]: explicit option first, otherwise the requested legacy tier. */
    fun requestedLongEdge(request: ExportRequest): Int = request.options.longEdge ?: request.tier.longEdge

    /** A 16 GB-class flagship with largeHeap may attempt the 12K preset; OOM falls back safely. */
    private fun isFlagshipLargeHeap(profile: DeviceProfile, totalMemBytes: Long?): Boolean =
        !profile.isLowRam && totalMemBytes != null && totalMemBytes > 12L * GIB && profile.maxHeapMiB >= 512

    /** Total-RAM ceiling in long-edge pixels, or null when the device did not report total memory. */
    fun totalMemoryCapLongEdge(totalMemBytes: Long?): Int? = when {
        totalMemBytes == null || totalMemBytes <= 0L -> null
        totalMemBytes <= 4L * GIB -> 4096
        totalMemBytes <= 6L * GIB -> 6144
        totalMemBytes <= 8L * GIB -> 8192
        totalMemBytes <= 12L * GIB -> 10000
        else -> 12288
    }

    /** Largest preset whose ARGB_8888 output fits the app heap budget; low-RAM devices are capped at 2048. */
    fun heapCapLongEdge(profile: DeviceProfile): Int {
        if (profile.isLowRam) return EXPORT_LONG_EDGE_MIN
        val heap = profile.maxHeapMiB
        return when {
            heap >= 1536 -> 12288
            heap >= 1024 -> 10000
            heap >= 512 -> 8192
            heap >= 384 -> 6144
            heap >= 256 -> 4096
            heap >= 192 -> 3072
            else -> EXPORT_LONG_EDGE_MIN
        }
    }

    /** Highest long edge this device may attempt. */
    fun maxAllowedLongEdge(profile: DeviceProfile, totalMemBytes: Long?): Int {
        val heapCap = heapCapLongEdge(profile)
        if (profile.isLowRam) return EXPORT_LONG_EDGE_MIN
        if (isFlagshipLargeHeap(profile, totalMemBytes)) return 12288
        val totalCap = totalMemoryCapLongEdge(totalMemBytes) ?: return heapCap
        if (heapCap > totalCap && profile.maxHeapMiB >= 576) {
            val next = PRESET_LONG_EDGES.firstOrNull { it > totalCap } ?: totalCap
            return minOf(heapCap, next)
        }
        return minOf(totalCap, heapCap)
    }

    /** Preset the UI marks as recommended: highest safe preset within both the RAM band and the heap cap. */
    fun recommendedLongEdge(profile: DeviceProfile, totalMemBytes: Long?): Int {
        val allowed = maxAllowedLongEdge(profile, totalMemBytes)
        val totalCap = totalMemoryCapLongEdge(totalMemBytes) ?: return allowed
        val target = minOf(allowed, totalCap)
        return PRESET_LONG_EDGES.lastOrNull { it <= target } ?: EXPORT_LONG_EDGE_MIN
    }

    /** Maximum number of output pixels this device may allocate for one export bitmap. */
    fun maxOutputPixels(profile: DeviceProfile, totalMemBytes: Long?): Long {
        val edge = maxAllowedLongEdge(profile, totalMemBytes).toLong()
        return edge * edge
    }

    fun dimensions(frame: FrameRatio, longEdge: Int): PixelSize {
        return if (frame.widthRatio >= frame.heightRatio) {
            PixelSize(longEdge, Math.round(longEdge.toDouble() * frame.heightRatio / frame.widthRatio).toInt())
        } else {
            PixelSize(Math.round(longEdge.toDouble() * frame.widthRatio / frame.heightRatio).toInt(), longEdge)
        }
    }

    /** True when [longEdge] is a valid request and its output dimensions fit this device's pixel budget. */
    fun fitsDeviceBudget(profile: DeviceProfile, totalMemBytes: Long?, frame: FrameRatio, longEdge: Int): Boolean {
        if (!isValidLongEdge(longEdge)) return false
        if (longEdge > maxAllowedLongEdge(profile, totalMemBytes)) return false
        val size = dimensions(frame, longEdge)
        return size.width.toLong() * size.height.toLong() <= maxOutputPixels(profile, totalMemBytes)
    }

    /**
     * Attempt chain for a high-resolution request: the requested long edge (or the highest safe preset not above it),
     * then every lower preset down to 2048. Never contains a size above [maxAllowedLongEdge].
     */
    fun attemptLongEdges(profile: DeviceProfile, totalMemBytes: Long?, requestedLongEdge: Int): List<Int> {
        val allowedMax = maxAllowedLongEdge(profile, totalMemBytes)
        val top = minOf(requestedLongEdge, allowedMax)
        val result = ArrayList<Int>(PRESET_LONG_EDGES.size + 1)
        if (requestedLongEdge <= allowedMax && requestedLongEdge !in PRESET_LONG_EDGES) result += requestedLongEdge
        for (edge in PRESET_LONG_EDGES.asReversed()) {
            if (edge <= top) result += edge
        }
        if (result.isEmpty()) result += EXPORT_LONG_EDGE_MIN
        return result
    }

    /** Legacy [ExportTier] bucket reported alongside the exact long edge for compatibility with existing UI. */
    fun tierForLongEdge(longEdge: Int): ExportTier = when {
        longEdge >= ExportTier.HIGH.longEdge -> ExportTier.HIGH
        longEdge >= ExportTier.BALANCED.longEdge -> ExportTier.BALANCED
        else -> ExportTier.MEMORY_SAVER
    }
}
