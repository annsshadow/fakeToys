package com.faketoys.photomosaic.ui.components

import android.app.Activity
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.EXPORT_JPEG_QUALITY
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportFailure
import com.faketoys.photomosaic.contract.ExportFormat
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.contract.ExportOptionsPolicy
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportSuccess
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.ui.state.ByteSizeValue
import com.faketoys.photomosaic.ui.state.ElapsedValue
import com.faketoys.photomosaic.ui.state.ExportResolutionOption
import com.faketoys.photomosaic.ui.state.PreviewDisplay
import com.faketoys.photomosaic.ui.state.TierOption
import com.faketoys.photomosaic.ui.state.byteSizeValue
import com.faketoys.photomosaic.ui.state.elapsedValue
import com.faketoys.photomosaic.ui.state.exportFailureLabelRes
import com.faketoys.photomosaic.ui.state.exportProgressPercent
import com.faketoys.photomosaic.ui.state.formatDensity
import com.faketoys.photomosaic.ui.state.formatFrame
import com.faketoys.photomosaic.ui.state.isFresh
import com.faketoys.photomosaic.ui.state.toUi

// ---------------------------------------------------------------------------
// Small presentation helpers shared by the sheet and the editor banners
// ---------------------------------------------------------------------------

@Composable
fun tierDisplayName(tier: ExportTier): String = stringResource(
    when (tier) {
        ExportTier.HIGH -> R.string.ui_export_tier_high
        ExportTier.BALANCED -> R.string.ui_export_tier_balanced
        ExportTier.MEMORY_SAVER -> R.string.ui_export_tier_saver
    },
)

private fun resolutionLabel(longEdge: Int): String = when (longEdge) {
    2048 -> "标准 2K"
    3072 -> "清晰 3K"
    4096 -> "高清 4K"
    6144 -> "超清 6K"
    8192 -> "极限 8K"
    10000 -> "极限 10K"
    12288 -> "极限 12K"
    else -> "${longEdge}px"
}

private fun formatSummary(format: ExportImageFormat, jpegQuality: Int): String = when (format) {
    ExportImageFormat.PNG -> "PNG 无损"
    ExportImageFormat.JPEG -> "JPG（质量 $jpegQuality）"
}

@Composable
private fun FormatChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val background = if (selected) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceVariant
    val foreground = if (selected) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant
    Box(
        modifier = modifier
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(background)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            color = foreground,
        )
    }
}

@Composable
fun exportStageLabel(stage: ExportStage): String = stringResource(
    when (stage) {
        ExportStage.PREPARING -> R.string.ui_export_stage_preparing
        ExportStage.RENDERING -> R.string.ui_export_stage_rendering
        ExportStage.ENCODING -> R.string.ui_export_stage_encoding
        ExportStage.SAVING -> R.string.ui_export_stage_saving
    },
)

@Composable
private fun byteSizeText(bytes: Long): String = when (val value = byteSizeValue(bytes)) {
    is ByteSizeValue.RawBytes -> stringResource(R.string.ui_unit_bytes_b, value.bytes)
    is ByteSizeValue.Kilobytes -> stringResource(R.string.ui_unit_bytes_kb, value.text)
    is ByteSizeValue.Megabytes -> stringResource(R.string.ui_unit_bytes_mb, value.text)
}

@Composable
private fun elapsedText(millis: Long): String = when (val value = elapsedValue(millis)) {
    is ElapsedValue.Millis -> stringResource(R.string.ui_unit_ms, value.millis)
    is ElapsedValue.Seconds -> stringResource(R.string.ui_unit_seconds, value.text)
}

@Composable
private fun exportSummaryLine(mode: ProjectMode, settings: ProjectSettings): String = when (mode) {
    ProjectMode.MOSAIC -> stringResource(R.string.ui_export_summary_mosaic, formatFrame(settings.frame), formatDensity(settings.density))
    ProjectMode.WALL -> stringResource(R.string.ui_export_summary_wall, formatFrame(settings.frame))
}

private fun launchShare(
    context: Context,
    uriString: String,
    mimeType: String = ExportImageFormat.JPEG.mimeType,
): Boolean = try {
    val uri = Uri.parse(uriString)
    val send = Intent(Intent.ACTION_SEND).apply {
        type = mimeType
        putExtra(Intent.EXTRA_STREAM, uri)
        clipData = ClipData.newRawUri("", uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    val chooser = Intent.createChooser(send, context.getString(R.string.ui_share_chooser_title)).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (context !is Activity) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
    context.startActivity(chooser)
    true
} catch (t: Throwable) {
    false
}

// ---------------------------------------------------------------------------
// Export sheet
// ---------------------------------------------------------------------------

/**
 * Modal export sheet. One panel is chosen from the coordinator state:
 * options -> running -> succeeded / failed / cancelled. The sheet never fabricates a plan or picks a tier on its
 * own: the view model owns selection and the only exportable plan.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExportSheet(
    exportState: ExportState,
    projectId: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    previewDisplay: PreviewDisplay,
    plan: RenderPlan?,
    options: List<TierOption>,
    selectedTier: ExportTier?,
    onDismiss: () -> Unit,
    onSelectTier: (ExportTier) -> Unit,
    onStartGallery: () -> Unit,
    onStartDocument: () -> Unit,
    onCancelExport: () -> Unit,
    onRetry: () -> Unit,
    onNotifyShareUnavailable: () -> Unit,
    resolutionOptions: List<ExportResolutionOption>? = null,
    selectedLongEdge: Int? = null,
    outputFormat: ExportImageFormat = ExportImageFormat.JPEG,
    jpegQuality: Int = EXPORT_JPEG_QUALITY,
    onSelectLongEdge: ((Int) -> Unit)? = null,
    onSelectFormat: ((ExportImageFormat) -> Unit)? = null,
    onSelectJpegQuality: ((Int) -> Unit)? = null,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val context = LocalContext.current
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
        ) {
            val runningHere = exportState is ExportState.Running && exportState.projectId == projectId
            val runningElsewhere = exportState is ExportState.Running && exportState.projectId != projectId
            when {
                runningHere -> RunningPanel(
                    state = exportState as ExportState.Running,
                    onCancel = onCancelExport,
                    onHide = onDismiss,
                )
                runningElsewhere -> NotReadyPanel(
                    title = stringResource(R.string.ui_export_not_ready_title),
                    message = stringResource(R.string.ui_export_other_running),
                    onDismiss = onDismiss,
                )
                exportState is ExportState.Succeeded && exportState.result.projectId == projectId -> SuccessPanel(
                    result = exportState.result,
                    onShare = {
                        if (!launchShare(context, exportState.result.outputUri, exportState.result.outputFormat.mimeType)) {
                            onNotifyShareUnavailable()
                        }
                    },
                    onAgain = onRetry,
                    onBack = onDismiss,
                )
                exportState is ExportState.Failed && exportState.projectId == projectId -> FailurePanel(
                    failure = exportState.failure,
                    onRetry = onRetry,
                    onBack = onDismiss,
                )
                exportState is ExportState.Cancelled && exportState.projectId == projectId -> CancelledPanel(
                    onAgain = onRetry,
                    onBack = onDismiss,
                )
                else -> OptionsPanel(
                    mode = mode,
                    settings = settings,
                    previewDisplay = previewDisplay,
                    plan = plan,
                    options = options,
                    selectedTier = selectedTier,
                    onSelectTier = onSelectTier,
                    onStartGallery = onStartGallery,
                    onStartDocument = onStartDocument,
                    onDismiss = onDismiss,
                    resolutionOptions = resolutionOptions,
                    selectedLongEdge = selectedLongEdge,
                    outputFormat = outputFormat,
                    jpegQuality = jpegQuality,
                    onSelectLongEdge = onSelectLongEdge,
                    onSelectFormat = onSelectFormat,
                    onSelectJpegQuality = onSelectJpegQuality,
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Options / not-ready
// ---------------------------------------------------------------------------

@Composable
private fun OptionsPanel(
    mode: ProjectMode,
    settings: ProjectSettings,
    previewDisplay: PreviewDisplay,
    plan: RenderPlan?,
    options: List<TierOption>,
    selectedTier: ExportTier?,
    onSelectTier: (ExportTier) -> Unit,
    onStartGallery: () -> Unit,
    onStartDocument: () -> Unit,
    onDismiss: () -> Unit,
    resolutionOptions: List<ExportResolutionOption>?,
    selectedLongEdge: Int?,
    outputFormat: ExportImageFormat,
    jpegQuality: Int,
    onSelectLongEdge: ((Int) -> Unit)?,
    onSelectFormat: ((ExportImageFormat) -> Unit)?,
    onSelectJpegQuality: ((Int) -> Unit)?,
) {
    val fresh = previewDisplay.isFresh() && plan != null && plan.projectId.isNotEmpty()
    if (!fresh || plan == null) {
        val message = when (previewDisplay) {
            is PreviewDisplay.Updating -> stringResource(R.string.ui_export_not_ready_generating)
            is PreviewDisplay.Outdated -> stringResource(R.string.ui_export_not_ready_stale)
            is PreviewDisplay.Failed -> stringResource(R.string.ui_export_not_ready_failed)
            else -> stringResource(R.string.ui_export_not_ready_empty)
        }
        NotReadyPanel(title = stringResource(R.string.ui_export_not_ready_title), message = message, onDismiss = onDismiss)
        return
    }

    Text(
        text = stringResource(R.string.ui_export_title),
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(12.dp))
    Text(
        text = exportSummaryLine(mode, settings),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Text(
        text = stringResource(R.string.ui_export_used_photos, plan.usedPhotoIds.size, plan.gridCols, plan.gridRows),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )

    val highResMode = resolutionOptions != null && onSelectLongEdge != null
    val canExport: Boolean
    if (highResMode) {
        val presets = resolutionOptions.orEmpty()
        Spacer(Modifier.height(16.dp))
        Text(
            text = "导出格式",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth().selectableGroup(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FormatChip(
                label = "JPG 高清",
                selected = outputFormat == ExportImageFormat.JPEG,
                onClick = { onSelectFormat?.invoke(ExportImageFormat.JPEG) },
                modifier = Modifier.weight(1f).testTag("export_format_jpeg"),
            )
            FormatChip(
                label = "PNG 无损",
                selected = outputFormat == ExportImageFormat.PNG,
                onClick = { onSelectFormat?.invoke(ExportImageFormat.PNG) },
                modifier = Modifier.weight(1f).testTag("export_format_png"),
            )
        }
        Spacer(Modifier.height(4.dp))
        HintText(
            if (outputFormat == ExportImageFormat.PNG) {
                "PNG 无损：完整保留每个像素，文件体积更大、编码更慢。"
            } else {
                "JPG：体积小、兼容性好；质量越高细节越多。"
            },
        )

        Spacer(Modifier.height(16.dp))
        Text(
            text = "导出分辨率（长边像素）",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(6.dp))
        Column(modifier = Modifier.fillMaxWidth().selectableGroup()) {
            for (option in presets) {
                val suffix = when {
                    option.recommended -> "（推荐）"
                    option.experimental -> "（实验）"
                    else -> ""
                }
                val label = "${resolutionLabel(option.longEdge)} · ${option.width} × ${option.height}$suffix"
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(MaterialTheme.shapes.medium)
                        .selectable(
                            selected = option.longEdge == selectedLongEdge,
                            role = Role.RadioButton,
                            onClick = { onSelectLongEdge?.invoke(option.longEdge) },
                        )
                        .testTag("export_resolution_${option.longEdge}")
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = option.longEdge == selectedLongEdge, onClick = null)
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = label,
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
        val capEdge = presets.maxOfOrNull { it.longEdge } ?: ExportOptionsPolicy.PRESET_LONG_EDGES.first()
        Spacer(Modifier.height(4.dp))
        HintText("本机可用上限：长边 $capEdge 像素。更高档位已按设备内存与低内存标记隐藏。")

        Spacer(Modifier.height(16.dp))
        Text(
            text = "JPG 质量",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
        )
        if (outputFormat == ExportImageFormat.PNG) {
            Spacer(Modifier.height(6.dp))
            HintText("PNG 无损不支持质量档：始终无损保存，无需选择压缩质量。")
        } else {
            Spacer(Modifier.height(6.dp))
            Column(modifier = Modifier.fillMaxWidth().selectableGroup()) {
                for (quality in ExportOptionsPolicy.JPEG_QUALITY_PRESETS) {
                    val qualityLabel = when (quality) {
                        ExportOptionsPolicy.JPEG_QUALITY_PRESETS[0] -> "均衡（$quality）"
                        ExportOptionsPolicy.JPEG_QUALITY_PRESETS[1] -> "极高（$quality）"
                        ExportOptionsPolicy.JPEG_QUALITY_PRESETS[2] -> "极致（$quality）"
                        else -> "$quality"
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clip(MaterialTheme.shapes.medium)
                            .selectable(
                                selected = quality == jpegQuality,
                                role = Role.RadioButton,
                                onClick = { onSelectJpegQuality?.invoke(quality) },
                            )
                            .testTag("export_quality_$quality")
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        RadioButton(selected = quality == jpegQuality, onClick = null)
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = qualityLabel,
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
            HintText("质量 100 仍为有损 JPEG 压缩；需要逐像素无损请选择 PNG。")
        }
        Spacer(Modifier.height(6.dp))
        HintText("分辨率越高导出越慢、占用内存越大；若内存不足会自动降低档位重试。应用不添加水印，导出重新编码不含 EXIF/GPS。")
        canExport = selectedLongEdge != null
    } else {
        Spacer(Modifier.height(16.dp))
        Text(
            text = stringResource(R.string.ui_export_tier_section),
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(6.dp))
        Column(modifier = Modifier.fillMaxWidth().selectableGroup()) {
            for (option in options) {
                val label = if (option.recommended) {
                    stringResource(R.string.ui_tier_option_recommended, tierDisplayName(option.tier), option.width, option.height)
                } else {
                    stringResource(R.string.ui_tier_option_label, tierDisplayName(option.tier), option.width, option.height)
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(MaterialTheme.shapes.medium)
                        .selectable(
                            selected = option.tier == selectedTier,
                            role = Role.RadioButton,
                            onClick = { onSelectTier(option.tier) },
                        )
                        .padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = option.tier == selectedTier, onClick = null)
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = label,
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
        // Highest available tier = widest long edge among the available options.
        val capEdge = options.maxOfOrNull { it.tier.longEdge } ?: ExportTier.MEMORY_SAVER.longEdge
        Spacer(Modifier.height(4.dp))
        HintText(stringResource(R.string.ui_export_cap_note, capEdge))
        Spacer(Modifier.height(4.dp))
        HintText(stringResource(R.string.ui_export_format_note))
        canExport = selectedTier != null
    }

    Spacer(Modifier.height(20.dp))
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        Button(
            onClick = onStartGallery,
            enabled = canExport,
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_export_save_gallery)) }
        Spacer(Modifier.height(4.dp))
        HintText(stringResource(R.string.ui_export_save_gallery_hint), modifier = Modifier.padding(start = 4.dp))
        Spacer(Modifier.height(12.dp))
    } else {
        HintText(stringResource(R.string.ui_export_legacy_note))
        Spacer(Modifier.height(12.dp))
    }
    OutlinedButton(
        onClick = onStartDocument,
        enabled = canExport,
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
    ) { Text(stringResource(R.string.ui_export_save_document)) }
    Spacer(Modifier.height(4.dp))
    HintText(stringResource(R.string.ui_export_save_document_hint), modifier = Modifier.padding(start = 4.dp))
    Spacer(Modifier.height(16.dp))
    HintText(stringResource(R.string.ui_export_background_note))
    Spacer(Modifier.height(8.dp))
    TextButton(onClick = onDismiss, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_back_edit))
    }
}

@Composable
private fun NotReadyPanel(title: String, message: String, onDismiss: () -> Unit) {
    Text(
        text = title,
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(12.dp))
    NoticeBanner(text = message)
    Spacer(Modifier.height(16.dp))
    Button(onClick = onDismiss, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_back_edit))
    }
}

// ---------------------------------------------------------------------------
// Running
// ---------------------------------------------------------------------------

@Composable
private fun RunningPanel(
    state: ExportState.Running,
    onCancel: () -> Unit,
    onHide: () -> Unit,
) {
    Text(
        text = stringResource(R.string.ui_export_running_title),
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(14.dp))
    val percent = exportProgressPercent(state.completedCells, state.totalCells)
    LinearProgressIndicator(
        progress = { percent / 100f },
        modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)),
    )
    Spacer(Modifier.height(8.dp))
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(
            text = exportStageLabel(state.stage),
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Text(
            text = "$percent%",
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    Spacer(Modifier.height(10.dp))
    Text(
        text = stringResource(R.string.ui_export_progress_cells, state.completedCells, state.totalCells),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(4.dp))
    val activeEdge = if (state.activeLongEdge > 0) state.activeLongEdge else state.activeTier.longEdge
    val requestedEdge = if (state.requestedLongEdge > 0) state.requestedLongEdge else state.requestedTier.longEdge
    val extended = state.activeLongEdge > 0 || state.requestedLongEdge > 0
    if (extended) {
        Text(
            text = "当前分辨率：长边 $activeEdge 像素 · ${formatSummary(state.outputFormat, state.jpegQuality)}",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        Text(
            text = stringResource(R.string.ui_export_progress_tier, tierDisplayName(state.activeTier), state.activeTier.longEdge),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    val downgrading = if (extended) activeEdge != requestedEdge else state.activeTier != state.requestedTier
    if (state.isRetryAfterOom || downgrading) {
        Spacer(Modifier.height(8.dp))
        NoticeBanner(
            text = if (extended) {
                "内存不足，正在自动降档重试：长边 $requestedEdge → $activeEdge 像素"
            } else {
                stringResource(
                    R.string.ui_export_progress_downgrade,
                    tierDisplayName(state.requestedTier),
                    tierDisplayName(state.activeTier),
                )
            },
        )
    }
    Spacer(Modifier.height(14.dp))
    HintText(stringResource(R.string.ui_export_background_note))
    Spacer(Modifier.height(18.dp))
    Button(
        onClick = onHide,
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
    ) { Text(stringResource(R.string.ui_export_hide)) }
    Spacer(Modifier.height(8.dp))
    OutlinedButton(
        onClick = onCancel,
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
    ) { Text(stringResource(R.string.ui_export_cancel)) }
}

// ---------------------------------------------------------------------------
// Success
// ---------------------------------------------------------------------------

@Composable
private fun SuccessPanel(
    result: ExportSuccess,
    onShare: () -> Unit,
    onAgain: () -> Unit,
    onBack: () -> Unit,
) {
    var thumbFailed by remember(result.outputUri) { mutableStateOf(false) }
    Text(
        text = stringResource(R.string.ui_export_success_title),
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(12.dp))
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 220.dp)
            .clip(MaterialTheme.shapes.medium)
            .background(MaterialTheme.colorScheme.surfaceVariant),
        contentAlignment = Alignment.Center,
    ) {
        if (thumbFailed) {
            Text(
                text = stringResource(R.string.ui_export_thumb_failed),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(12.dp),
            )
        } else {
            AsyncImage(
                model = result.outputUri,
                contentDescription = stringResource(R.string.ui_export_thumb_desc),
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp, max = 220.dp),
                onError = { thumbFailed = true },
            )
        }
    }
    Spacer(Modifier.height(14.dp))
    val location = if (result.relativeLocation != null) {
        stringResource(R.string.ui_export_success_location_gallery, result.displayName)
    } else {
        stringResource(R.string.ui_export_success_location_document, result.displayName)
    }
    Text(text = location, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurface)
    Spacer(Modifier.height(6.dp))
    val actualEdge = if (result.actualLongEdge > 0) result.actualLongEdge else result.tier.longEdge
    val requestedEdge = if (result.requestedLongEdge > 0) result.requestedLongEdge else result.requestedTier.longEdge
    val extended = result.actualLongEdge > 0 || result.requestedLongEdge > 0 ||
        result.outputFormat == ExportImageFormat.PNG || result.jpegQuality != EXPORT_JPEG_QUALITY
    if (extended) {
        Text(
            text = "实际尺寸：${result.width} × ${result.height} · 格式：${formatSummary(result.outputFormat, result.jpegQuality)} · 长边：$actualEdge 像素",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        Text(
            text = stringResource(
                R.string.ui_export_success_dims,
                result.width,
                result.height,
                result.format.name,
                tierDisplayName(result.tier),
            ),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    Text(
        text = stringResource(R.string.ui_export_success_size, byteSizeText(result.byteCount), elapsedText(result.elapsedMillis)),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    val downgraded = if (extended) {
        result.autoDowngraded || actualEdge != requestedEdge
    } else {
        result.autoDowngraded || result.tier != result.requestedTier
    }
    if (downgraded) {
        Spacer(Modifier.height(8.dp))
        NoticeBanner(
            text = if (extended) {
                "因内存不足已自动降低分辨率：请求长边 $requestedEdge 像素，实际 $actualEdge 像素。"
            } else {
                stringResource(
                    R.string.ui_export_success_downgraded,
                    tierDisplayName(result.requestedTier),
                    tierDisplayName(result.tier),
                )
            },
        )
    }
    Spacer(Modifier.height(16.dp))
    Button(onClick = onShare, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_share))
    }
    Spacer(Modifier.height(4.dp))
    HintText(stringResource(R.string.ui_share_note), modifier = Modifier.padding(horizontal = 4.dp))
    Spacer(Modifier.height(12.dp))
    OutlinedButton(onClick = onAgain, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_again))
    }
    Spacer(Modifier.height(8.dp))
    TextButton(onClick = onBack, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_back_edit))
    }
}

// ---------------------------------------------------------------------------
// Failure / cancelled
// ---------------------------------------------------------------------------

@Composable
private fun FailurePanel(
    failure: ExportFailure,
    onRetry: () -> Unit,
    onBack: () -> Unit,
) {
    val affected = failure.affectedPhotoIds.size
    Text(
        text = stringResource(R.string.ui_export_fail_title),
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(12.dp))
    val message = when (failure.code) {
        ExportErrorCode.MATERIAL_UNAVAILABLE ->
            if (affected > 0) stringResource(R.string.ui_export_fail_material_unavailable, affected)
            else stringResource(R.string.ui_export_fail_material_unavailable_none)
        else -> stringResource(exportFailureLabelRes(failure.code))
    }
    ErrorBanner(text = message)
    if (affected > 0 && failure.code != ExportErrorCode.MATERIAL_UNAVAILABLE) {
        Spacer(Modifier.height(6.dp))
        HintText(stringResource(R.string.ui_export_fail_affected, affected))
    }
    if (!failure.detail.isNullOrBlank()) {
        Spacer(Modifier.height(6.dp))
        HintText(stringResource(R.string.ui_export_tech_code, failure.detail))
    }
    Spacer(Modifier.height(16.dp))
    // INVALID_REQUEST / MATERIAL_UNAVAILABLE cannot succeed by retrying the same request: send the user back to edit.
    val retryable = failure.code != ExportErrorCode.INVALID_REQUEST && failure.code != ExportErrorCode.MATERIAL_UNAVAILABLE
    if (retryable) {
        Button(onClick = onRetry, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
            Text(stringResource(R.string.ui_export_fail_retry))
        }
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = onBack, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
            Text(stringResource(R.string.ui_export_back_edit))
        }
    } else {
        Button(onClick = onBack, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
            Text(stringResource(R.string.ui_export_fail_back))
        }
    }
}

@Composable
private fun CancelledPanel(onAgain: () -> Unit, onBack: () -> Unit) {
    Text(
        text = stringResource(R.string.ui_export_cancelled_title),
        style = MaterialTheme.typography.headlineSmall,
        fontWeight = FontWeight.SemiBold,
        color = MaterialTheme.colorScheme.onSurface,
    )
    Spacer(Modifier.height(12.dp))
    Text(
        text = stringResource(R.string.ui_export_cancel_done),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(16.dp))
    Button(onClick = onAgain, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_again))
    }
    Spacer(Modifier.height(8.dp))
    OutlinedButton(onClick = onBack, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.ui_export_back_edit))
    }
}
