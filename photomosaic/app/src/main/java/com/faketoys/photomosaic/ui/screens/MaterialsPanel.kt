package com.faketoys.photomosaic.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemSpanScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.MAX_PHOTOS
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.ui.PhotoMosaicViewModel
import com.faketoys.photomosaic.ui.components.HintText
import com.faketoys.photomosaic.ui.components.ImportResultCard
import com.faketoys.photomosaic.ui.components.SectionCard
import com.faketoys.photomosaic.ui.components.failureReasonLabelRes
import com.faketoys.photomosaic.ui.state.PhotoCounts
import com.faketoys.photomosaic.ui.state.isAtQuota
import com.faketoys.photomosaic.ui.state.mosaicCandidates

/**
 * "素材" tab: import progress / result, add / multi-select / remove actions and a lazily built grid of
 * photo tiles (up to 1000 items). Thumbnails are decoded from local working copies only.
 */
@Composable
fun MaterialsPanel(
    vm: PhotoMosaicViewModel,
    projectId: String,
    mode: ProjectMode,
    counts: PhotoCounts,
    photos: List<PhotoRecord>,
    importState: ImportState,
    selectionMode: Boolean,
    selectedIds: Set<String>,
    modifier: Modifier = Modifier,
) {
    val settings by vm.settings.collectAsStateWithLifecycle()
    val mainId = if (mode == ProjectMode.MOSAIC) settings?.mosaicMainPhotoId else null
    val running = (importState as? ImportState.Running)?.takeIf { it.projectId == projectId }
    val finished = (importState as? ImportState.Finished)?.result?.takeIf { it.projectId == projectId }
    val lastFailedCount = finished?.failedCount ?: 0
    val candidates = counts.mosaicCandidates(mainId, counts.ready > 0 && mainId != null)
    val fullSpan: LazyGridItemSpanScope.() -> GridItemSpan = { GridItemSpan(maxLineSpan) }

    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = 92.dp),
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 28.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item(key = "summary", span = fullSpan) {
            SectionCard(title = stringResource(R.string.ui_materials_title)) {
                Text(
                    text = if (mode == ProjectMode.MOSAIC) {
                        stringResource(R.string.ui_count_mosaic, counts.accepted, counts.ready, candidates)
                    } else {
                        stringResource(R.string.ui_count_wall, counts.accepted, counts.ready)
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                )
                if (counts.unavailable > 0 || lastFailedCount > 0) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = stringResource(R.string.ui_materials_anomaly, counts.unavailable, lastFailedCount),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }
        }

        if (running != null) {
            item(key = "import-running", span = fullSpan) {
                Surface(
                    color = MaterialTheme.colorScheme.secondaryContainer,
                    contentColor = MaterialTheme.colorScheme.onSecondaryContainer,
                    shape = MaterialTheme.shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(modifier = Modifier.padding(14.dp)) {
                        Text(
                            text = stringResource(R.string.ui_import_running, running.processed, running.total),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Spacer(Modifier.height(8.dp))
                        val fraction = if (running.total > 0) running.processed.toFloat() / running.total.toFloat() else 0f
                        LinearProgressIndicator(
                            progress = { fraction.coerceIn(0f, 1f) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(8.dp))
                        HintText(stringResource(R.string.ui_import_running_detail))
                        Spacer(Modifier.height(8.dp))
                        OutlinedButton(
                            onClick = { vm.cancelImport() },
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_cancel_import)) }
                    }
                }
            }
        }

        if (finished != null) {
            item(key = "import-finished", span = fullSpan) {
                ImportResultCard(
                    summary = finished,
                    onDismiss = { vm.dismissImportResult() },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        item(key = "actions", span = fullSpan) {
            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Button(
                        onClick = { vm.requestAddPhotos() },
                        enabled = running == null && !isAtQuota(counts),
                        modifier = Modifier.weight(1f).heightIn(min = 48.dp),
                    ) {
                        Text(
                            stringResource(if (counts.accepted > 0) R.string.ui_add_photos_more else R.string.ui_add_photos),
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    if (photos.isNotEmpty()) {
                        OutlinedButton(
                            onClick = { vm.toggleSelectionMode() },
                            enabled = running == null || selectionMode,
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) {
                            Text(stringResource(if (selectionMode) R.string.ui_pool_select_done else R.string.ui_pool_select))
                        }
                    }
                }
                Spacer(Modifier.height(6.dp))
                when {
                    running != null -> Unit
                    isAtQuota(counts) -> HintText(stringResource(R.string.ui_quota_reached))
                    else -> HintText(stringResource(R.string.ui_add_remaining, (MAX_PHOTOS - counts.accepted).coerceAtLeast(0)))
                }
            }
        }

        if (selectionMode) {
            item(key = "selection-bar", span = fullSpan) {
                Surface(
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    contentColor = MaterialTheme.colorScheme.onSurface,
                    shape = MaterialTheme.shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text(
                            text = stringResource(R.string.ui_pool_hint_select),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = stringResource(R.string.ui_pool_selected_count, selectedIds.size),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Spacer(Modifier.height(8.dp))
                        Button(
                            onClick = { vm.requestRemoveSelected() },
                            enabled = selectedIds.isNotEmpty(),
                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_pool_remove_selected, selectedIds.size)) }
                        if (counts.unavailable > 0) {
                            Spacer(Modifier.height(8.dp))
                            OutlinedButton(
                                onClick = { vm.requestRemoveUnavailable() },
                                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                            ) { Text(stringResource(R.string.ui_pool_remove_unavailable, counts.unavailable)) }
                        }
                        Spacer(Modifier.height(8.dp))
                        OutlinedButton(
                            onClick = { vm.requestClearPhotos() },
                            enabled = counts.accepted > 0,
                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                            colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                        ) { Text(stringResource(R.string.ui_pool_clear_all)) }
                    }
                }
            }
        } else {
            item(key = "hint", span = fullSpan) {
                HintText(stringResource(R.string.ui_pool_hint_tap), modifier = Modifier.padding(top = 2.dp))
            }
        }

        if (photos.isEmpty() && running == null) {
            item(key = "empty", span = fullSpan) {
                Text(
                    text = stringResource(R.string.ui_pool_empty),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp, horizontal = 8.dp),
                )
            }
        }

        itemsIndexed(items = photos, key = { _, photo -> photo.id }) { index, photo ->
            PhotoTile(
                photo = photo,
                orderNumber = index + 1,
                isMain = mode == ProjectMode.MOSAIC && photo.id == mainId,
                selectionMode = selectionMode,
                selected = photo.id in selectedIds,
                model = if (photo.state == PhotoState.READY) vm.workingCopyModel(projectId, photo.id) else null,
                onClick = { vm.onPhotoClick(photo.id) },
                modifier = Modifier.aspectRatio(1f),
            )
        }
    }
}

@Composable
private fun PhotoTile(
    photo: PhotoRecord,
    orderNumber: Int,
    isMain: Boolean,
    selectionMode: Boolean,
    selected: Boolean,
    model: Any?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(12.dp)
    val mainSuffix = if (isMain) stringResource(R.string.ui_tile_main_suffix) else ""
    val selectedSuffix = if (selectionMode && selected) stringResource(R.string.ui_tile_selected_suffix) else ""
    val unavailableLabel = stringResource(R.string.ui_tile_unavailable)
    val reasonLabel = photo.failureReason?.let { stringResource(failureReasonLabelRes(it)) }
    val desc = when (photo.state) {
        PhotoState.READY -> stringResource(R.string.ui_tile_cd_ready, orderNumber, mainSuffix, selectedSuffix)
        PhotoState.IMPORTING -> stringResource(R.string.ui_tile_cd_importing, orderNumber)
        PhotoState.UNAVAILABLE -> stringResource(R.string.ui_tile_cd_unavailable, orderNumber, reasonLabel ?: unavailableLabel, selectedSuffix)
    }
    var imageFailed by remember(photo.id, photo.updatedAtMillis) { mutableStateOf(false) }
    val bg = when (photo.state) {
        PhotoState.UNAVAILABLE -> MaterialTheme.colorScheme.errorContainer
        else -> MaterialTheme.colorScheme.surfaceVariant
    }
    Box(
        modifier = modifier
            .clip(shape)
            .background(bg)
            .then(
                if (selectionMode && selected) Modifier.border(2.dp, MaterialTheme.colorScheme.primary, shape) else Modifier,
            )
            .semantics { contentDescription = desc }
            .clickable(role = Role.Button, onClick = onClick),
    ) {
        when (photo.state) {
            PhotoState.READY -> {
                if (model == null || imageFailed) {
                    Box(
                        modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceVariant),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = unavailableLabel,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    AsyncImage(
                        model = model,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize(),
                        onError = { imageFailed = true },
                    )
                }
            }
            PhotoState.IMPORTING -> {
                Column(
                    modifier = Modifier.fillMaxSize().padding(4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = stringResource(R.string.ui_tile_importing),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            PhotoState.UNAVAILABLE -> {
                Column(
                    modifier = Modifier.fillMaxSize().padding(4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Text(
                        text = "!",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onErrorContainer,
                    )
                    Text(
                        text = unavailableLabel,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Medium,
                        color = MaterialTheme.colorScheme.onErrorContainer,
                    )
                    if (reasonLabel != null) {
                        Text(
                            text = reasonLabel,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
        if (isMain) {
            Surface(
                color = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary,
                shape = RoundedCornerShape(6.dp),
                modifier = Modifier.align(Alignment.TopStart).padding(4.dp),
            ) {
                Text(
                    text = stringResource(R.string.ui_tile_main),
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 5.dp, vertical = 2.dp),
                )
            }
        }
        if (selectionMode && selected) {
            Box(modifier = Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.28f)))
            Surface(
                color = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary,
                shape = RoundedCornerShape(50),
                modifier = Modifier.align(Alignment.TopEnd).padding(4.dp),
            ) {
                Text(
                    text = "✓",
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
            Surface(
                color = MaterialTheme.colorScheme.primary,
                contentColor = MaterialTheme.colorScheme.onPrimary,
                shape = RoundedCornerShape(6.dp),
                modifier = Modifier.align(Alignment.BottomStart).padding(4.dp),
            ) {
                Text(
                    text = stringResource(R.string.ui_tile_selected),
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 5.dp, vertical = 2.dp),
                )
            }
        }
    }
}
