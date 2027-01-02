package com.faketoys.photomosaic.contract

import kotlinx.coroutines.flow.StateFlow

// Frozen v1.0 public contract. See docs/work/photomosaic/engineering-contract.md section 4.5.

data class NormRect(val left: Float, val top: Float, val right: Float, val bottom: Float)
data class SourceCrop(val left: Float, val top: Float, val right: Float, val bottom: Float)

/**
 * Per-tile colour transfer computed by the perceptual mosaic matcher.
 * Out_c = gain_c * in_c + offset_c, with channels normalised to [0,1].
 * Renderers translate offsets to the 0..255 colour-matrix units they consume.
 */
data class ColorGrade(
    val redGain: Float,
    val greenGain: Float,
    val blueGain: Float,
    val redOffset: Float,
    val greenOffset: Float,
    val blueOffset: Float,
)

data class DrawOp(
    val photoId: String?,            // null 仅用于纯色填充（背景）
    val dst: NormRect,               // 相对输出画布宽高归一化 [0,1]
    val srcCrop: SourceCrop?,        // 相对方向校正后的源位图归一化 [0,1]；纯色填充为 null
    val fillArgb: Int? = null,       // 非 null 表示纯色填充
    val colorGrade: ColorGrade? = null // 感知马赛克的逐格色彩迁移；旧方案为 null
)

data class RenderPlan(
    val projectId: String,
    val mode: ProjectMode,
    val frame: FrameRatio,
    val canvasAspect: Float,         // width/height = widthRatio/heightRatio
    val gridCols: Int,               // WALL = 最大行单元格数；MOSAIC = c
    val gridRows: Int,               // WALL = r；MOSAIC = r
    val ops: List<DrawOp>,           // 背景填充在首位；其后按行优先的单元格绘制指令
    val usedPhotoIds: List<String>,  // 实际参与绘制的照片 id（不重复）；WALL=打乱/导入顺序全部 V 张；MOSAIC=按格顺序的 G 张不同素材
    val cellCount: Int,              // 照片单元数（不含背景 op）
    val layoutHash: String           // SHA-256 hex，见 §5.7
)

enum class GenerationStage { PREPARING_MATERIALS, MATCHING, BUILDING_PLAN }

sealed interface GenerationError {
    data class MainMissing(val validCount: Int) : GenerationError
    data class InsufficientMaterials(val validCount: Int, val requiredValidPhotos: Int) : GenerationError
    data class MaterialUnreadable(val photoId: String) : GenerationError
    data class Internal(val detail: String) : GenerationError
}

sealed interface GenerationState {
    data object Idle : GenerationState
    data class Stale(val projectId: String, val plan: RenderPlan) : GenerationState
    data class Generating(val projectId: String, val previousPlan: RenderPlan?, val stage: GenerationStage) : GenerationState
    data class Ready(val plan: RenderPlan) : GenerationState
    data class Failed(val projectId: String, val previousPlan: RenderPlan?, val error: GenerationError) : GenerationState
}

interface GenerationCoordinator {
    val state: StateFlow<GenerationState>
    fun observeProject(projectId: String)    // 开始观察项目与照片；切换项目时取消旧任务
    fun requestNow()                         // 跳过防抖立即生成/重试当前输入
    fun cancelGeneration()                   // 仅作用于 Generating
    fun close()                              // 停止观察、取消任务、Idle
}
