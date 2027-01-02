package com.faketoys.photomosaic.ui.state

import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.ExportFormat
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.contract.ExportOptionsPolicy
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.ExportTierPolicy
import com.faketoys.photomosaic.contract.ExportSuccess
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.GenerationError
import com.faketoys.photomosaic.contract.GenerationStage
import com.faketoys.photomosaic.contract.GenerationState
import com.faketoys.photomosaic.contract.ImportBatchResult
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.MAX_PHOTOS
import com.faketoys.photomosaic.contract.MIN_MOSAIC_VALID_PHOTOS
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.RenderPlan
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

// ---------------------------------------------------------------------------
// Counts / quota
// ---------------------------------------------------------------------------

data class PhotoCounts(
    val accepted: Int = 0,
    val ready: Int = 0,
    val importing: Int = 0,
    val unavailable: Int = 0,
) {
    val total: Int get() = ready + importing + unavailable
}

fun List<PhotoRecord>.toCounts(): PhotoCounts {
    var ready = 0
    var importing = 0
    var unavailable = 0
    for (photo in this) {
        when (photo.state) {
            PhotoState.READY -> ready++
            PhotoState.IMPORTING -> importing++
            PhotoState.UNAVAILABLE -> unavailable++
        }
    }
    return PhotoCounts(accepted = ready + importing + unavailable, ready = ready, importing = importing, unavailable = unavailable)
}

/** Number of usable material candidates for the mosaic (main photo excluded while it is usable). */
fun PhotoCounts.mosaicCandidates(mainPhotoId: String?, mainUsable: Boolean): Int =
    (ready - if (mainPhotoId != null && mainUsable) 1 else 0).coerceAtLeast(0)

fun remainingSlots(counts: PhotoCounts): Int = (MAX_PHOTOS - counts.accepted).coerceAtLeast(0)

fun isAtQuota(counts: PhotoCounts): Boolean = counts.accepted >= MAX_PHOTOS

/** How many more photos the picker should offer, or null when nothing more can be added. */
fun pickerLimit(counts: PhotoCounts, singleSelection: Boolean): Int? {
    val remaining = remainingSlots(counts)
    if (remaining <= 0) return null
    return if (singleSelection) 1 else remaining
}

// ---------------------------------------------------------------------------
// Generation -> preview display
// ---------------------------------------------------------------------------

sealed interface PreviewDisplay {
    /** Nothing to show: no plan yet. */
    data object Blank : PreviewDisplay

    /** Latest plan is fresh and can be exported. */
    data class Fresh(val plan: RenderPlan) : PreviewDisplay

    /** A plan exists but a newer generation is running. Not exportable. */
    data class Updating(val previousPlan: RenderPlan?, val stage: GenerationStage?) : PreviewDisplay

    /** A previous plan is shown but it is outdated. Not exportable. */
    data class Outdated(val plan: RenderPlan) : PreviewDisplay

    /** Last generation failed; an older plan may still be shown for reference. Not exportable. */
    data class Failed(val previousPlan: RenderPlan?, val error: GenerationError) : PreviewDisplay
}

/** Maps the raw generation state onto what the editor can safely present for [projectId]. */
fun GenerationState.toPreviewDisplay(projectId: String): PreviewDisplay = when (this) {
    GenerationState.Idle -> PreviewDisplay.Blank
    is GenerationState.Ready ->
        if (plan.projectId == projectId) PreviewDisplay.Fresh(plan) else PreviewDisplay.Blank
    is GenerationState.Stale ->
        if (this.projectId == projectId) PreviewDisplay.Outdated(plan) else PreviewDisplay.Blank
    is GenerationState.Generating -> {
        if (this.projectId == projectId) {
            PreviewDisplay.Updating(previousPlan?.takeIf { it.projectId == projectId }, stage)
        } else {
            PreviewDisplay.Blank
        }
    }
    is GenerationState.Failed -> {
        if (this.projectId == projectId) {
            PreviewDisplay.Failed(previousPlan?.takeIf { it.projectId == projectId }, error)
        } else {
            PreviewDisplay.Blank
        }
    }
}

/** The only plan that may be exported: the fresh, ready plan of this project. */
fun GenerationState.exportablePlan(projectId: String): RenderPlan? =
    (this as? GenerationState.Ready)?.plan?.takeIf { it.projectId == projectId }

/** The plan whose pixels should be drawn as a reference (fresh, updating, outdated or failed). */
fun PreviewDisplay.displayedPlan(): RenderPlan? = when (this) {
    PreviewDisplay.Blank -> null
    is PreviewDisplay.Fresh -> plan
    is PreviewDisplay.Updating -> previousPlan
    is PreviewDisplay.Outdated -> plan
    is PreviewDisplay.Failed -> previousPlan
}

fun PreviewDisplay.isFresh(): Boolean = this is PreviewDisplay.Fresh

enum class GenBlockerKind { MAIN_MISSING, INSUFFICIENT, MATERIAL_UNREADABLE, INTERNAL }

data class GenFailureUi(
    val kind: GenBlockerKind,
    val validCount: Int = 0,
    val required: Int = 0,
    val shortfall: Int = 0,
    val detail: String? = null,
)

fun GenerationError.toUi(): GenFailureUi = when (this) {
    is GenerationError.MainMissing -> GenFailureUi(GenBlockerKind.MAIN_MISSING, validCount = validCount)
    is GenerationError.InsufficientMaterials -> GenFailureUi(
        kind = GenBlockerKind.INSUFFICIENT,
        validCount = validCount,
        required = requiredValidPhotos,
        shortfall = (requiredValidPhotos - validCount).coerceAtLeast(0),
    )
    is GenerationError.MaterialUnreadable -> GenFailureUi(GenBlockerKind.MATERIAL_UNREADABLE)
    is GenerationError.Internal -> GenFailureUi(GenBlockerKind.INTERNAL, detail = detail)
}

/** Local, immediate guidance before/without waiting for a coordinator failure. */
fun localGenerationBlocker(mode: ProjectMode, counts: PhotoCounts, mainPhotoId: String?, mainUsable: Boolean): GenFailureUi? =
    when (mode) {
        ProjectMode.MOSAIC -> when {
            mainPhotoId == null -> GenFailureUi(GenBlockerKind.MAIN_MISSING, validCount = counts.ready)
            !mainUsable -> GenFailureUi(GenBlockerKind.MAIN_MISSING, validCount = counts.ready)
            counts.ready < MIN_MOSAIC_VALID_PHOTOS -> GenFailureUi(
                kind = GenBlockerKind.INSUFFICIENT,
                validCount = counts.ready,
                required = MIN_MOSAIC_VALID_PHOTOS,
                shortfall = MIN_MOSAIC_VALID_PHOTOS - counts.ready,
            )
            else -> null
        }
        ProjectMode.WALL ->
            if (counts.ready < 1) GenFailureUi(GenBlockerKind.INSUFFICIENT, validCount = 0, required = 1, shortfall = 1) else null
    }

// ---------------------------------------------------------------------------
// Import summaries
// ---------------------------------------------------------------------------

data class ImportFailureLine(val reason: PhotoFailureReason, val count: Int)

data class ImportSummaryUi(
    val titleIsOverQuotaOnly: Boolean,
    val receivedCount: Int,
    val acceptedCount: Int,
    val readyCount: Int,
    val failedCount: Int,
    val duplicateCount: Int,
    val overQuotaCount: Int,
    val cancelledCount: Int,
    val failureLines: List<ImportFailureLine>,
    val hiddenFailureCount: Int,
    val selectedTotal: Int,
)

private const val MAX_FAILURE_LINES = 5

fun ImportBatchResult.toSummaryUi(): ImportSummaryUi {
    val grouped = failures.groupingBy { it.reason }.eachCount()
        .entries.sortedWith(compareByDescending<Map.Entry<PhotoFailureReason, Int>> { it.value }.thenBy { it.key.ordinal })
    val lines = grouped.take(MAX_FAILURE_LINES).map { ImportFailureLine(it.key, it.value) }
    val shown = lines.sumOf { it.count }
    return ImportSummaryUi(
        titleIsOverQuotaOnly = overQuotaCount > 0,
        receivedCount = receivedCount,
        acceptedCount = acceptedCount,
        readyCount = readyCount,
        failedCount = failedCount,
        duplicateCount = duplicateCount,
        overQuotaCount = overQuotaCount,
        cancelledCount = cancelledCount,
        failureLines = lines,
        hiddenFailureCount = (failures.size - shown).coerceAtLeast(0),
        selectedTotal = receivedCount + overQuotaCount,
    )
}

// ---------------------------------------------------------------------------
// Project names
// ---------------------------------------------------------------------------

enum class NameError { EMPTY, TOO_LONG }

const val PROJECT_NAME_MAX_LENGTH = 60

fun projectNameError(raw: String): NameError? {
    val trimmed = raw.trim()
    return when {
        trimmed.isEmpty() -> NameError.EMPTY
        trimmed.length > PROJECT_NAME_MAX_LENGTH -> NameError.TOO_LONG
        else -> null
    }
}

// ---------------------------------------------------------------------------
// Settings history (parameter-level undo / redo)
// ---------------------------------------------------------------------------

/**
 * Bounded in-memory undo/redo stack for tunable project parameters. Photo membership is never touched.
 * The main photo id is preserved by the caller when a snapshot is applied.
 */
class SettingsHistory(private val maxSteps: Int = 30) {
    private val undoStack = ArrayDeque<ProjectSettings>()
    private val redoStack = ArrayDeque<ProjectSettings>()

    val canUndo: Boolean get() = undoStack.isNotEmpty()
    val canRedo: Boolean get() = redoStack.isNotEmpty()

    /** Records a transition from [previous] to [next]; no-op transitions are ignored. */
    fun record(previous: ProjectSettings, next: ProjectSettings): Boolean {
        if (previous == next) return false
        undoStack.addLast(previous)
        while (undoStack.size > maxSteps) undoStack.removeFirst()
        redoStack.clear()
        return true
    }

    fun undo(current: ProjectSettings): ProjectSettings? {
        val target = undoStack.removeLastOrNull() ?: return null
        redoStack.addLast(current)
        return target
    }

    fun redo(current: ProjectSettings): ProjectSettings? {
        val target = redoStack.removeLastOrNull() ?: return null
        undoStack.addLast(current)
        return target
    }

    fun clear() {
        undoStack.clear()
        redoStack.clear()
    }
}

// ---------------------------------------------------------------------------
// Export presentation helpers
// ---------------------------------------------------------------------------

data class TierOption(
    val tier: ExportTier,
    val width: Int,
    val height: Int,
    val recommended: Boolean,
)

/**
 * Resolution tiers selectable on this device, highest first. Tiers above the device capability are hidden.
 * The remembered last-used tier is recommended when still available; otherwise the default tier is.
 */
fun tierOptions(profile: DeviceProfile, frame: FrameRatio, lastUsed: ExportTier?): List<TierOption> {
    val available = ExportTierPolicy.availableTiers(profile)
    val preferred = lastUsed?.takeIf { it in available } ?: ExportTierPolicy.defaultTier(profile)
    return available.map { tier ->
        val size = ExportTierPolicy.dimensions(frame, tier)
        TierOption(tier = tier, width = size.width, height = size.height, recommended = tier == preferred)
    }
}

/** Picks the tier to preselect for a fresh export session. */
fun initialSelectedTier(options: List<TierOption>): ExportTier? = options.firstOrNull { it.recommended }?.tier ?: options.firstOrNull()?.tier

/** One selectable high-resolution export preset (long edge in pixels) with its frame-specific output dimensions. */
data class ExportResolutionOption(
    val longEdge: Int,
    val width: Int,
    val height: Int,
    val recommended: Boolean,
    val experimental: Boolean,
)

/**
 * Device-safe resolution presets for the high-resolution export sheet, highest first. Presets above the device's
 * RAM/heap budget are hidden; the recommended preset is always present. Low-RAM devices only see 2048.
 */
fun exportResolutionOptions(profile: DeviceProfile, totalMemBytes: Long?, frame: FrameRatio): List<ExportResolutionOption> {
    val maxAllowed = ExportOptionsPolicy.maxAllowedLongEdge(profile, totalMemBytes)
    val recommended = ExportOptionsPolicy.recommendedLongEdge(profile, totalMemBytes)
    val options = ExportOptionsPolicy.PRESET_LONG_EDGES.asReversed()
        .filter { it <= maxAllowed }
        .map { edge ->
            val size = ExportOptionsPolicy.dimensions(frame, edge)
            ExportResolutionOption(
                longEdge = edge,
                width = size.width,
                height = size.height,
                recommended = edge == recommended,
                experimental = edge >= 10000,
            )
        }
    if (options.isNotEmpty()) return options
    val fallback = ExportOptionsPolicy.dimensions(frame, ExportOptionsPolicy.PRESET_LONG_EDGES.first())
    return listOf(
        ExportResolutionOption(
            longEdge = ExportOptionsPolicy.PRESET_LONG_EDGES.first(),
            width = fallback.width,
            height = fallback.height,
            recommended = true,
            experimental = false,
        ),
    )
}

/** Preselects the recommended resolution preset for a fresh export session. */
fun initialSelectedLongEdge(options: List<ExportResolutionOption>): Int? =
    options.firstOrNull { it.recommended }?.longEdge ?: options.firstOrNull()?.longEdge

sealed interface ByteSizeValue {
    data class RawBytes(val bytes: Long) : ByteSizeValue
    data class Kilobytes(val text: String) : ByteSizeValue
    data class Megabytes(val text: String) : ByteSizeValue
}

fun byteSizeValue(bytes: Long): ByteSizeValue {
    val safe = bytes.coerceAtLeast(0)
    return when {
        safe < 1024 -> ByteSizeValue.RawBytes(safe)
        safe < 1024 * 1024 -> ByteSizeValue.Kilobytes(String.format(Locale.US, "%.1f", safe / 1024.0))
        else -> ByteSizeValue.Megabytes(String.format(Locale.US, "%.1f", safe / (1024.0 * 1024.0)))
    }
}

sealed interface ElapsedValue {
    data class Millis(val millis: Long) : ElapsedValue
    data class Seconds(val text: String) : ElapsedValue
}

fun elapsedValue(millis: Long): ElapsedValue {
    val safe = millis.coerceAtLeast(0)
    return if (safe < 1000) ElapsedValue.Millis(safe) else ElapsedValue.Seconds(String.format(Locale.US, "%.1f", safe / 1000.0))
}

fun exportProgressPercent(completedCells: Int, totalCells: Int): Int {
    if (totalCells <= 0) return 0
    return ((completedCells.toLong() * 100L) / totalCells.toLong()).toInt().coerceIn(0, 100)
}

fun formatDensity(density: Density): String = when (density) {
    Density.LOW -> "1/4"
    Density.MEDIUM -> "1/2"
    Density.FULL -> "1/1"
}

fun formatFrame(frame: FrameRatio): String = "${frame.widthRatio}:${frame.heightRatio}"

fun suggestExportFileName(
    nowMillis: Long = System.currentTimeMillis(),
    format: ExportImageFormat = ExportImageFormat.JPEG,
): String {
    val formatter = SimpleDateFormat("yyyyMMdd_HHmmss_SSS", Locale.US)
    formatter.timeZone = TimeZone.getTimeZone("UTC")
    return "PhotoMosaic_${formatter.format(Date(nowMillis))}.${format.extension}"
}

fun exportFailureLabelRes(code: com.faketoys.photomosaic.contract.ExportErrorCode): Int = when (code) {
    com.faketoys.photomosaic.contract.ExportErrorCode.OUT_OF_MEMORY -> com.faketoys.photomosaic.R.string.ui_export_fail_out_of_memory
    com.faketoys.photomosaic.contract.ExportErrorCode.MATERIAL_UNAVAILABLE -> com.faketoys.photomosaic.R.string.ui_export_fail_material_unavailable_none
    com.faketoys.photomosaic.contract.ExportErrorCode.STORAGE_FULL -> com.faketoys.photomosaic.R.string.ui_export_fail_storage_full
    com.faketoys.photomosaic.contract.ExportErrorCode.ENCODE_FAILED -> com.faketoys.photomosaic.R.string.ui_export_fail_encode
    com.faketoys.photomosaic.contract.ExportErrorCode.SAVE_FAILED -> com.faketoys.photomosaic.R.string.ui_export_fail_save
    com.faketoys.photomosaic.contract.ExportErrorCode.INVALID_REQUEST -> com.faketoys.photomosaic.R.string.ui_export_fail_invalid
}

/** Human-readable summary of a finished export for banners outside the export sheet. */
fun ExportSuccess.shortSummary(): String {
    val where = relativeLocation?.let { "$it/$displayName" } ?: displayName
    return "$where（${width} × ${height}）"
}

fun formatExportDuration(millis: Long): Double = (millis.coerceAtLeast(0) / 1000.0)

fun exportStageProgressFloor(stage: ExportStage, totalCells: Int): Int = when (stage) {
    ExportStage.PREPARING -> 0
    ExportStage.RENDERING -> 0
    ExportStage.ENCODING, ExportStage.SAVING -> totalCells
}
