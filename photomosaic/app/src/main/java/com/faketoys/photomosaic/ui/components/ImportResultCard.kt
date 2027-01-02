package com.faketoys.photomosaic.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.ui.state.toSummaryUi

/**
 * Terminal import report. Shows accepted / duplicate / over-quota / failed / cancelled counts and
 * wraps the synchronous result of the most recent batch. Never displays source URIs.
 */
@Composable
fun ImportResultCard(
    summary: com.faketoys.photomosaic.contract.ImportBatchResult,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ui = summary.toSummaryUi()
    OutlinedCard(modifier = modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = stringResource(R.string.ui_import_result_title),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.ui_dismiss)) }
            }
            Spacer(Modifier.height(4.dp))
            if (ui.overQuotaCount > 0) {
                Text(
                    text = stringResource(R.string.ui_import_over_quota, ui.selectedTotal, ui.acceptedCount + ui.cancelledCount, ui.overQuotaCount),
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.error,
                )
                Spacer(Modifier.height(4.dp))
            }
            Text(
                text = stringResource(
                    R.string.ui_import_summary_processed,
                    ui.receivedCount,
                    ui.acceptedCount,
                    ui.duplicateCount,
                    ui.overQuotaCount,
                ),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (ui.readyCount > 0) {
                Text(
                    text = stringResource(R.string.ui_import_summary_ready, ui.readyCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            if (ui.duplicateCount > 0) {
                Text(
                    text = stringResource(R.string.ui_import_duplicates, ui.duplicateCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            if (ui.cancelledCount > 0) {
                Text(
                    text = stringResource(R.string.ui_import_summary_cancelled, ui.cancelledCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            if (ui.failedCount > 0) {
                Spacer(Modifier.height(6.dp))
                Text(
                    text = stringResource(R.string.ui_import_summary_failed, ui.failedCount),
                    style = MaterialTheme.typography.bodyMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.error,
                )
                Spacer(Modifier.height(2.dp))
                for (line in ui.failureLines) {
                    Text(
                        text = stringResource(R.string.ui_import_failure_reason, stringResource(failureReasonLabelRes(line.reason)), line.count),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (ui.hiddenFailureCount > 0) {
                    Text(
                        text = stringResource(R.string.ui_import_failed_too_many, ui.hiddenFailureCount, ui.failedCount),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                HintText(stringResource(R.string.ui_import_failure_note), modifier = Modifier.padding(top = 4.dp))
            }
        }
    }
}
