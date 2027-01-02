package com.faketoys.photomosaic.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.ui.PhotoMosaicViewModel
import com.faketoys.photomosaic.ui.components.ChipFlow
import com.faketoys.photomosaic.ui.components.ChoiceChip
import com.faketoys.photomosaic.ui.components.HintText
import com.faketoys.photomosaic.ui.components.SectionCard
import com.faketoys.photomosaic.ui.state.PhotoCounts
import com.faketoys.photomosaic.ui.state.PreviewDisplay
import com.faketoys.photomosaic.ui.state.estimatedTargetCells
import com.faketoys.photomosaic.ui.state.isAtQuota
import com.faketoys.photomosaic.ui.state.mosaicCandidates
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * "调整" tab: live grid summary, main-photo framing, frame / density / wall styling, shuffle and undo/redo.
 * Every change goes through [PhotoMosaicViewModel] which persists it and marks the preview stale.
 */
@Composable
fun AdjustPanel(
    vm: PhotoMosaicViewModel,
    projectId: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    display: PreviewDisplay,
    counts: PhotoCounts,
    modifier: Modifier = Modifier,
) {
    val photos by vm.photos.collectAsStateWithLifecycle()
    val canUndo by vm.canUndo.collectAsStateWithLifecycle()
    val canRedo by vm.canRedo.collectAsStateWithLifecycle()

    val freshPlan = (display as? PreviewDisplay.Fresh)?.plan
    val mainId = settings.mosaicMainPhotoId
    val mainPhoto = if (mainId != null) photos.firstOrNull { it.id == mainId } else null
    val mainReady = mainPhoto?.state == PhotoState.READY
    val mainOrder = if (mainPhoto != null) photos.indexOfFirst { it.id == mainId } + 1 else 0
    val mainModel = if (mainReady) vm.workingCopyModel(projectId, mainId) else null
    val candidates = counts.mosaicCandidates(mainId, mainReady)
    val frameAspect = settings.frame.widthRatio.toFloat() / settings.frame.heightRatio.toFloat()

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        // ---- current grid summary ---------------------------------------------------------------
        SectionCard(title = stringResource(R.string.ui_grid_title)) {
            val gridText = when {
                freshPlan != null && mode == ProjectMode.MOSAIC -> stringResource(
                    R.string.ui_grid_mosaic_ready,
                    freshPlan.gridCols,
                    freshPlan.gridRows,
                    freshPlan.usedPhotoIds.size,
                    candidates,
                )
                freshPlan != null -> stringResource(
                    R.string.ui_grid_wall_ready,
                    freshPlan.usedPhotoIds.size,
                    freshPlan.gridRows,
                    freshPlan.gridCols,
                )
                mode == ProjectMode.MOSAIC -> stringResource(
                    R.string.ui_grid_mosaic_pending,
                    candidates,
                    estimatedTargetCells(mode, counts),
                )
                else -> stringResource(R.string.ui_grid_wall_pending, counts.ready)
            }
            Text(
                text = gridText,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
        }

        // ---- main photo + focal framing (mosaic only) ------------------------------------------
        if (mode == ProjectMode.MOSAIC) {
            SectionCard(title = stringResource(R.string.ui_section_main_photo)) {
                if (mainId.isNullOrEmpty() || !mainReady) {
                    Text(
                        text = stringResource(R.string.ui_main_photo_missing),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(10.dp))
                    Button(
                        onClick = { vm.requestReplaceMain() },
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.ui_preview_choose_main)) }
                    Spacer(Modifier.height(8.dp))
                    HintText(stringResource(R.string.ui_main_photo_pool_hint))
                } else {
                    Text(
                        text = stringResource(R.string.ui_focal_title),
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.Medium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FocalPad(
                            model = mainModel,
                            fx = settings.mainFocalX,
                            fy = settings.mainFocalY,
                            frameAspect = frameAspect,
                            orderNumber = mainOrder,
                            onBegin = { vm.beginSettingsGesture() },
                            onUpdate = { x, y ->
                                vm.updateSettingsLive { it.copy(mainFocalX = x, mainFocalY = y) }
                            },
                            onEnd = { vm.endSettingsGesture() },
                            modifier = Modifier.widthIn(max = 240.dp).weight(1f),
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    HintText(stringResource(R.string.ui_focal_hint))
                    Spacer(Modifier.height(10.dp))
                    FocalSlider(
                        label = stringResource(R.string.ui_focal_horizontal),
                        value = settings.mainFocalX,
                        onValueChange = { v -> vm.beginSettingsGesture(); vm.updateSettingsLive { it.copy(mainFocalX = v) } },
                        onValueChangeFinished = { vm.endSettingsGesture() },
                    )
                    FocalSlider(
                        label = stringResource(R.string.ui_focal_vertical),
                        value = settings.mainFocalY,
                        onValueChange = { v -> vm.beginSettingsGesture(); vm.updateSettingsLive { it.copy(mainFocalY = v) } },
                        onValueChangeFinished = { vm.endSettingsGesture() },
                    )
                    Spacer(Modifier.height(6.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        OutlinedButton(
                            onClick = { vm.resetFocal() },
                            enabled = abs(settings.mainFocalX - 0.5f) > 0.0001f || abs(settings.mainFocalY - 0.5f) > 0.0001f,
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_focal_reset)) }
                        OutlinedButton(
                            onClick = { vm.requestReplaceMain() },
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_main_photo_replace)) }
                    }
                    Spacer(Modifier.height(8.dp))
                    HintText(
                        stringResource(
                            if (isAtQuota(counts)) R.string.ui_main_photo_quota_hint else R.string.ui_main_photo_pool_hint,
                        ),
                    )
                }
            }
        }

        // ---- frame ------------------------------------------------------------------------------
        SectionCard(title = stringResource(R.string.ui_section_frame)) {
            ChipFlow {
                for (frame in FrameRatio.entries) {
                    ChoiceChip(
                        label = stringResource(frameLabelRes(frame)),
                        selected = settings.frame == frame,
                        onClick = { vm.setFrame(frame) },
                    )
                }
            }
        }

        // ---- density (mosaic) -------------------------------------------------------------------
        if (mode == ProjectMode.MOSAIC) {
            SectionCard(title = stringResource(R.string.ui_section_density)) {
                ChipFlow {
                    for (density in Density.entries) {
                        ChoiceChip(
                            label = stringResource(densityLabelRes(density)),
                            selected = settings.density == density,
                            onClick = { vm.setDensity(density) },
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                HintText(stringResource(R.string.ui_density_hint))
            }
        }

        // ---- spacing + background + shuffle (wall) ----------------------------------------------
        if (mode == ProjectMode.WALL) {
            SectionCard(title = stringResource(R.string.ui_section_spacing)) {
                ChipFlow {
                    for (spacing in WallSpacing.entries) {
                        ChoiceChip(
                            label = stringResource(spacingLabelRes(spacing)),
                            selected = settings.wallSpacing == spacing,
                            onClick = { vm.setWallSpacing(spacing) },
                        )
                    }
                }
            }
            SectionCard(title = stringResource(R.string.ui_section_background)) {
                ChipFlow {
                    for (background in BackgroundPreset.entries) {
                        ChoiceChip(
                            label = stringResource(backgroundLabelRes(background)),
                            selected = settings.wallBackground == background,
                            onClick = { vm.setWallBackground(background) },
                        )
                    }
                }
            }
            SectionCard(title = stringResource(R.string.ui_section_shuffle)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.ui_shuffle_switch),
                        style = MaterialTheme.typography.bodyLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(12.dp))
                    Switch(
                        checked = settings.wallShuffleSeed != null,
                        onCheckedChange = { vm.setShuffleEnabled(it) },
                    )
                }
                Spacer(Modifier.height(6.dp))
                HintText(
                    stringResource(
                        if (settings.wallShuffleSeed != null) R.string.ui_shuffle_on_hint else R.string.ui_shuffle_off_hint,
                    ),
                )
                if (settings.wallShuffleSeed != null) {
                    Spacer(Modifier.height(8.dp))
                    OutlinedButton(
                        onClick = { vm.reshuffle() },
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.ui_shuffle_again)) }
                }
            }
        }

        // ---- undo / redo ------------------------------------------------------------------------
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OutlinedButton(
                onClick = { vm.undo() },
                enabled = canUndo,
                modifier = Modifier.weight(1f).heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.ui_undo)) }
            OutlinedButton(
                onClick = { vm.redo() },
                enabled = canRedo,
                modifier = Modifier.weight(1f).heightIn(min = 48.dp),
            ) { Text(stringResource(R.string.ui_redo)) }
        }
        HintText(stringResource(R.string.ui_undo_hint))
        Spacer(Modifier.height(4.dp))
        HintText(stringResource(R.string.ui_settings_saved_note))
    }
}

@Composable
private fun FocalSlider(
    label: String,
    value: Float,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.weight(1f))
            Text(
                text = "${(value * 100).roundToInt()}%",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurface,
            )
        }
        Slider(
            value = value.coerceIn(0f, 1f),
            onValueChange = onValueChange,
            onValueChangeFinished = onValueChangeFinished,
            valueRange = 0f..1f,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/**
 * Interactive crop preview for the main photo: drag or tap to move the focal point; the source is
 * cropped (never stretched) to the selected frame aspect.
 */
@Composable
private fun FocalPad(
    model: Any?,
    fx: Float,
    fy: Float,
    frameAspect: Float,
    orderNumber: Int,
    onBegin: () -> Unit,
    onUpdate: (Float, Float) -> Unit,
    onEnd: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val begin by rememberUpdatedState(onBegin)
    val update by rememberUpdatedState(onUpdate)
    val end by rememberUpdatedState(onEnd)
    var padSize by remember { mutableStateOf(IntSize.Zero) }
    val currentSize by rememberUpdatedState(padSize)
    val padShape = RoundedCornerShape(14.dp)
    val desc = stringResource(
        R.string.ui_focal_pad_desc,
        (fx.coerceIn(0f, 1f) * 100f).roundToInt(),
        (fy.coerceIn(0f, 1f) * 100f).roundToInt(),
    )
    val markerRadiusPx = with(LocalDensity.current) { 7.dp.toPx() }
    Box(
        modifier = modifier
            .aspectRatio(frameAspect.coerceIn(0.4f, 3f))
            .clip(padShape)
            .background(Color(0xFF161618))
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, padShape)
            .semantics { contentDescription = desc }
            .onSizeChanged { padSize = it }
            .pointerInput(Unit) {
                detectTapGestures { pos ->
                    val s = currentSize
                    if (s.width > 0 && s.height > 0) {
                        begin()
                        update((pos.x / s.width).coerceIn(0f, 1f), (pos.y / s.height).coerceIn(0f, 1f))
                        end()
                    }
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val s = currentSize
                        if (s.width > 0 && s.height > 0) {
                            begin()
                            update((pos.x / s.width).coerceIn(0f, 1f), (pos.y / s.height).coerceIn(0f, 1f))
                        }
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        val s = currentSize
                        if (s.width > 0 && s.height > 0) {
                            update((change.position.x / s.width).coerceIn(0f, 1f), (change.position.y / s.height).coerceIn(0f, 1f))
                        }
                    },
                    onDragEnd = { end() },
                    onDragCancel = { end() },
                )
            },
    ) {
        if (model != null) {
            AsyncImage(
                model = model,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                alignment = BiasAlignment(fx.coerceIn(0f, 1f) * 2f - 1f, fy.coerceIn(0f, 1f) * 2f - 1f),
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Box(modifier = Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surfaceVariant))
        }
        Canvas(modifier = Modifier.fillMaxSize()) {
            val cx = fx.coerceIn(0f, 1f) * size.width
            val cy = fy.coerceIn(0f, 1f) * size.height
            val r = markerRadiusPx.coerceAtMost(size.minDimension * 0.12f)
            drawLine(
                color = Color.White.copy(alpha = 0.55f),
                start = Offset(cx, 0f),
                end = Offset(cx, size.height),
                strokeWidth = 1f,
            )
            drawLine(
                color = Color.White.copy(alpha = 0.55f),
                start = Offset(0f, cy),
                end = Offset(size.width, cy),
                strokeWidth = 1f,
            )
            drawCircle(color = Color.Black.copy(alpha = 0.35f), radius = r + 2f, center = Offset(cx, cy))
            drawCircle(color = Color.White, radius = r, center = Offset(cx, cy))
            drawCircle(
                color = Color.Black.copy(alpha = 0.65f),
                radius = r,
                center = Offset(cx, cy),
                style = Stroke(width = 2f),
            )
        }
    }
}

internal fun frameLabelRes(frame: FrameRatio): Int = when (frame) {
    FrameRatio.SQUARE -> R.string.ui_frame_square
    FrameRatio.PORTRAIT_4_5 -> R.string.ui_frame_portrait_4_5
    FrameRatio.PORTRAIT_3_4 -> R.string.ui_frame_portrait_3_4
    FrameRatio.LANDSCAPE_16_9 -> R.string.ui_frame_landscape_16_9
}

internal fun densityLabelRes(density: Density): Int = when (density) {
    Density.LOW -> R.string.ui_density_low
    Density.MEDIUM -> R.string.ui_density_medium
    Density.FULL -> R.string.ui_density_full
}

internal fun spacingLabelRes(spacing: WallSpacing): Int = when (spacing) {
    WallSpacing.NONE -> R.string.ui_spacing_none
    WallSpacing.STANDARD -> R.string.ui_spacing_standard
    WallSpacing.LOOSE -> R.string.ui_spacing_loose
}

internal fun backgroundLabelRes(background: BackgroundPreset): Int = when (background) {
    BackgroundPreset.PAPER_WHITE -> R.string.ui_bg_paper_white
    BackgroundPreset.WARM_BEIGE -> R.string.ui_bg_warm_beige
    BackgroundPreset.LIGHT_GRAY -> R.string.ui_bg_light_gray
    BackgroundPreset.NEAR_BLACK -> R.string.ui_bg_near_black
}
