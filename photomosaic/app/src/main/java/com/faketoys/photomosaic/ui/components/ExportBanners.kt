package com.faketoys.photomosaic.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.ui.state.exportFailureLabelRes

/**
 * Export progress / terminal banner shown outside the export sheet (editor and project library).
 *
 * Running: shows project + rendered cells, with optional "view progress" and "cancel export".
 * Succeeded / Failed / Cancelled: summarises the finished attempt; [onOpenProgress] reopens the sheet's terminal panel.
 * Interrupted is intentionally not rendered here: it is surfaced as a global dialog.
 */
@Composable
fun ExportStatusBanner(
    exportState: ExportState,
    projectName: String?,
    onCancel: (() -> Unit)?,
    onOpenProgress: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val message: String
    val container: androidx.compose.ui.graphics.Color
    val content: androidx.compose.ui.graphics.Color
    var running = false
    when (exportState) {
        ExportState.Idle, is ExportState.Interrupted -> return
        is ExportState.Running -> {
            running = true
            message = if (projectName != null) {
                stringResource(R.string.ui_export_running_banner, projectName, exportState.completedCells, exportState.totalCells)
            } else {
                stringResource(R.string.ui_export_running_banner_generic)
            }
            container = MaterialTheme.colorScheme.secondaryContainer
            content = MaterialTheme.colorScheme.onSecondaryContainer
        }
        is ExportState.Succeeded -> {
            val result = exportState.result
            message = stringResource(
                R.string.ui_export_terminal_success_banner,
                result.relativeLocation ?: result.displayName,
                result.width,
                result.height,
            )
            container = MaterialTheme.colorScheme.tertiaryContainer
            content = MaterialTheme.colorScheme.onTertiaryContainer
        }
        is ExportState.Failed -> {
            message = stringResource(R.string.ui_export_terminal_failed_banner, stringResource(exportFailureLabelRes(exportState.failure.code)))
            container = MaterialTheme.colorScheme.errorContainer
            content = MaterialTheme.colorScheme.onErrorContainer
        }
        is ExportState.Cancelled -> {
            message = stringResource(R.string.ui_export_terminal_cancelled_banner)
            container = MaterialTheme.colorScheme.surfaceVariant
            content = MaterialTheme.colorScheme.onSurfaceVariant
        }
    }
    Surface(
        color = container,
        contentColor = content,
        shape = MaterialTheme.shapes.medium,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.Medium,
            )
            if (onOpenProgress != null || (running && onCancel != null)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (running && onCancel != null) {
                        TextButton(
                            onClick = onCancel,
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_export_cancel), color = content) }
                    }
                    if (onOpenProgress != null) {
                        TextButton(
                            onClick = onOpenProgress,
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_export_open_running), color = content) }
                    }
                }
            }
        }
    }
}
