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

data class ExportRequest(val projectId: String, val plan: RenderPlan, val tier: ExportTier)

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
    val elapsedMillis: Long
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
        val isRetryAfterOom: Boolean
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
