package com.faketoys.photomosaic.ui.components

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.ui.ConfirmRequest

/** Renders whichever destructive confirmation the view model is waiting on. */
@Composable
fun ConfirmHost(
    request: ConfirmRequest?,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    when (request) {
        null -> Unit
        is ConfirmRequest.RemoveSelected -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_remove_selected_title, request.photoIds.size),
            confirmText = stringResource(R.string.ui_remove_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            val note = if (request.includesMain) stringResource(R.string.ui_remove_selected_main_note) else ""
            Text(stringResource(R.string.ui_remove_selected_body, note), style = MaterialTheme.typography.bodyMedium)
        }
        is ConfirmRequest.RemoveUnavailable -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_remove_unavailable_title, request.photoIds.size),
            confirmText = stringResource(R.string.ui_remove_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            Text(stringResource(R.string.ui_remove_unavailable_body), style = MaterialTheme.typography.bodyMedium)
        }
        is ConfirmRequest.RemoveOne -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_remove_photo_title),
            confirmText = stringResource(R.string.ui_remove_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            Text(stringResource(R.string.ui_remove_photo_body), style = MaterialTheme.typography.bodyMedium)
            if (request.isMain) {
                Spacer(Modifier.height(8.dp))
                Text(
                    stringResource(R.string.ui_remove_photo_main_note),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
        is ConfirmRequest.ClearPhotos -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_clear_photos_title, request.count),
            confirmText = stringResource(R.string.ui_clear_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            Text(stringResource(R.string.ui_clear_photos_body), style = MaterialTheme.typography.bodyMedium)
        }
        is ConfirmRequest.DeleteProject -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_delete_project_title),
            confirmText = stringResource(R.string.ui_delete_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            Text(stringResource(R.string.ui_delete_project_body, request.name), style = MaterialTheme.typography.bodyMedium)
        }
        is ConfirmRequest.ClearAll -> AppDialog(
            onDismissRequest = onDismiss,
            title = stringResource(R.string.ui_clear_data_title),
            confirmText = stringResource(R.string.ui_clear_data_confirm),
            onConfirm = onConfirm,
            dismissText = stringResource(R.string.ui_cancel),
            destructive = true,
        ) {
            Text(stringResource(R.string.ui_clear_data_body), style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/** First-run welcome / privacy notice. Both confirming and dismissing mark onboarding as seen. */
@Composable
fun WelcomeDialog(onDismiss: () -> Unit) {
    AppDialog(
        onDismissRequest = onDismiss,
        title = stringResource(R.string.ui_welcome_title),
        confirmText = stringResource(R.string.ui_welcome_confirm),
        onConfirm = onDismiss,
    ) {
        Text(
            text = stringResource(R.string.ui_welcome_body),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
    }
}

/** Context actions for one photo in the materials pool. */
@Composable
fun PhotoActionDialog(
    photo: PhotoRecord,
    orderNumber: Int,
    isMain: Boolean,
    mode: ProjectMode,
    onDismiss: () -> Unit,
    onSetMain: () -> Unit,
    onRetry: () -> Unit,
    onRemove: () -> Unit,
) {
    AppDialog(onDismissRequest = onDismiss, title = stringResource(R.string.ui_photo_actions_title)) {
        val info = when (photo.state) {
            PhotoState.READY -> stringResource(R.string.ui_photo_actions_info_ready, photo.width ?: 0, photo.height ?: 0)
            PhotoState.IMPORTING -> stringResource(R.string.ui_photo_actions_info_importing)
            PhotoState.UNAVAILABLE -> stringResource(
                R.string.ui_photo_actions_info_unavailable,
                photo.failureReason?.let { stringResource(failureReasonLabelRes(it)) } ?: stringResource(R.string.ui_tile_unavailable),
            )
        }
        Text(
            text = info,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurface,
            fontWeight = FontWeight.Medium,
        )
        Text(
            text = stringResource(R.string.ui_photo_actions_order, orderNumber.coerceAtLeast(1)),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (mode == ProjectMode.MOSAIC && photo.state == PhotoState.READY) {
            Spacer(Modifier.height(6.dp))
            HintText(stringResource(R.string.ui_photo_actions_hint))
        }
        Spacer(Modifier.height(14.dp))

        if (mode == ProjectMode.MOSAIC && photo.state == PhotoState.READY) {
            if (isMain) {
                Text(
                    text = "✓ " + stringResource(R.string.ui_photo_actions_current_main),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.primary,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                )
            } else {
                Button(
                    onClick = onSetMain,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                ) { Text(stringResource(R.string.ui_photo_actions_set_main)) }
                Spacer(Modifier.height(8.dp))
            }
        }
        if (photo.state == PhotoState.UNAVAILABLE) {
            OutlinedButton(
                onClick = onRetry,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.ui_photo_actions_retry)) }
            Spacer(Modifier.height(8.dp))
        }
        if (photo.state != PhotoState.IMPORTING) {
            OutlinedButton(
                onClick = onRemove,
                colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.ui_photo_actions_remove)) }
            Spacer(Modifier.height(8.dp))
        }
        TextButton(
            onClick = onDismiss,
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_close)) }
    }
}
