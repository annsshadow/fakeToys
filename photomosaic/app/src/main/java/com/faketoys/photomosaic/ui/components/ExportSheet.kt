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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportFailure
import com.faketoys.photomosaic.contract.ExportFormat
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportSuccess
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.ui.state.ByteSizeValue
import com.faketoys.photomosaic.ui.state.ElapsedValue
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

private fun launchShare(context: Context, uriString: String): Boolean = try {
    val uri = Uri.parse(uriString)
    val send = Intent(Intent.ACTION_SEND).apply {
        type = ExportFormat.JPEG.mimeType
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
                    onShare = { if (!launchShare(context, exportState.result.outputUri)) onNotifyShareUnavailable() },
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

    Spacer(Modifier.height(20.dp))
    val canExport = selectedTier != null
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
    Text(
        text = stringResource(R.string.ui_export_progress_tier, tierDisplayName(state.activeTier), state.activeTier.longEdge),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    if (state.isRetryAfterOom || state.activeTier != state.requestedTier) {
        Spacer(Modifier.height(8.dp))
        NoticeBanner(
            text = stringResource(
                R.string.ui_export_progress_downgrade,
                tierDisplayName(state.requestedTier),
                tierDisplayName(state.activeTier),
            ),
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
    Text(
        text = stringResource(R.string.ui_export_success_size, byteSizeText(result.byteCount), elapsedText(result.elapsedMillis)),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    if (result.autoDowngraded || result.tier != result.requestedTier) {
        Spacer(Modifier.height(8.dp))
        NoticeBanner(
            text = stringResource(
                R.string.ui_export_success_downgraded,
                tierDisplayName(result.requestedTier),
                tierDisplayName(result.tier),
            ),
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
