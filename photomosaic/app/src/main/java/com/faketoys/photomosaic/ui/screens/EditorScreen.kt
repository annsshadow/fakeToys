package com.faketoys.photomosaic.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.GenerationStage
import com.faketoys.photomosaic.contract.GenerationState
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.ui.PhotoMosaicViewModel
import com.faketoys.photomosaic.ui.ProjectLoad
import com.faketoys.photomosaic.ui.components.ExportSheet
import com.faketoys.photomosaic.ui.components.ExportStatusBanner
import com.faketoys.photomosaic.ui.components.HintText
import com.faketoys.photomosaic.ui.components.PhotoActionDialog
import com.faketoys.photomosaic.ui.preview.PlanPreview
import com.faketoys.photomosaic.ui.preview.PreviewMath
import com.faketoys.photomosaic.ui.preview.ViewTransform
import com.faketoys.photomosaic.ui.state.GenBlockerKind
import com.faketoys.photomosaic.ui.state.GenFailureUi
import com.faketoys.photomosaic.ui.state.PhotoCounts
import com.faketoys.photomosaic.ui.state.PreviewDisplay
import com.faketoys.photomosaic.ui.state.displayedPlan
import com.faketoys.photomosaic.ui.state.exportablePlan
import com.faketoys.photomosaic.ui.state.localGenerationBlocker
import com.faketoys.photomosaic.ui.state.mosaicCandidates
import com.faketoys.photomosaic.ui.state.tierOptions
import com.faketoys.photomosaic.ui.state.toCounts
import com.faketoys.photomosaic.ui.state.toPreviewDisplay
import com.faketoys.photomosaic.ui.state.toUi
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Editor: top bar (back / project name / export), export status banner, zoomable plan canvas with
 * generation status, and the "调整 / 素材" tabs. All behaviour lives in [PhotoMosaicViewModel].
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EditorScreen(vm: PhotoMosaicViewModel) {
    val projectId by vm.editorProjectId.collectAsStateWithLifecycle()
    val load by vm.projectLoad.collectAsStateWithLifecycle()
    val appSettings by vm.appSettings.collectAsStateWithLifecycle()
    val settings by vm.settings.collectAsStateWithLifecycle()
    val photos by vm.photos.collectAsStateWithLifecycle()
    val generation by vm.generationState.collectAsStateWithLifecycle()
    val exportState by vm.exportState.collectAsStateWithLifecycle()
    val importState by vm.importState.collectAsStateWithLifecycle()
    val selectionMode by vm.selectionMode.collectAsStateWithLifecycle()
    val selectedIds by vm.selectedIds.collectAsStateWithLifecycle()
    val actionTargetId by vm.photoActionTargetId.collectAsStateWithLifecycle()
    val exportSheetVisible by vm.exportSheetVisible.collectAsStateWithLifecycle()
    val selectedTier by vm.selectedTier.collectAsStateWithLifecycle()

    val loaded = load as? ProjectLoad.Loaded
    val record = loaded?.record
    val pid = projectId
    val runningExport = exportState as? ExportState.Running

    Scaffold(
        topBar = {
            TopAppBar(
                navigationIcon = {
                    TextButton(onClick = { vm.goBackToLibrary() }) { Text(stringResource(R.string.ui_back)) }
                },
                title = {
                    Text(
                        text = record?.name ?: stringResource(R.string.app_name),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        fontWeight = FontWeight.SemiBold,
                    )
                },
                actions = {
                    val exportingHere = runningExport != null && runningExport.projectId == pid
                    TextButton(
                        onClick = { vm.openExportSheet() },
                        enabled = record != null,
                        modifier = Modifier.testTag("editor_export_button"),
                    ) {
                        Text(
                            text = stringResource(if (exportingHere) R.string.ui_export_running_short else R.string.ui_export),
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                },
            )
        },
    ) { padding ->
        Box(modifier = Modifier.fillMaxSize().padding(padding)) {
            when {
                load is ProjectLoad.Loading -> EditorLoading()
                record == null -> EditorMissing(onBack = { vm.goBackToLibrary() })
                pid == null || settings == null -> EditorLoading()
                else -> EditorBody(
                    vm = vm,
                    projectId = pid,
                    projectName = record.name,
                    mode = record.mode,
                    settings = settings!!,
                    photos = photos,
                    importState = importState,
                    generation = generation,
                    exportState = exportState,
                    appSettings = appSettings,
                    selectionMode = selectionMode,
                    selectedIds = selectedIds,
                    exportSheetVisible = exportSheetVisible,
                    selectedTier = selectedTier,
                )
            }
        }
    }

    val target = actionTargetId?.let { id -> photos.firstOrNull { it.id == id } }
    if (target != null && record != null && settings != null) {
        val s = settings!!
        PhotoActionDialog(
            photo = target,
            orderNumber = photos.indexOfFirst { it.id == target.id } + 1,
            isMain = record.mode == ProjectMode.MOSAIC && s.mosaicMainPhotoId == target.id,
            mode = record.mode,
            onDismiss = { vm.dismissPhotoActions() },
            onSetMain = {
                vm.setMainPhoto(target.id)
                vm.dismissPhotoActions()
            },
            onRetry = {
                vm.retryUnavailable(target.id)
                vm.dismissPhotoActions()
            },
            onRemove = {
                vm.requestRemovePhoto(target.id)
                vm.dismissPhotoActions()
            },
        )
    }

    if (exportSheetVisible && record != null && pid != null && settings != null) {
        val s = settings!!
        val display = generation.toPreviewDisplay(pid)
        ExportSheet(
            exportState = exportState,
            projectId = pid,
            mode = record.mode,
            settings = s,
            previewDisplay = display,
            plan = generation.exportablePlan(pid),
            options = tierOptions(vm.deviceProfile, s.frame, appSettings.lastExportTier),
            selectedTier = selectedTier,
            onDismiss = { vm.dismissExportSheet() },
            onSelectTier = { vm.selectExportTier(it) },
            onStartGallery = { vm.startGalleryExport() },
            onStartDocument = { vm.requestDocumentExport() },
            onCancelExport = { vm.cancelExport() },
            onRetry = { vm.retryLastExport() },
            onNotifyShareUnavailable = { vm.notifyShareUnavailable() },
        )
    }
}

@Composable
private fun EditorLoading() {
    Column(
        modifier = Modifier.fillMaxSize(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CircularProgressIndicator()
        Spacer(Modifier.height(14.dp))
        Text(
            text = stringResource(R.string.ui_project_loading),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun EditorMissing(onBack: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = stringResource(R.string.ui_project_missing),
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(16.dp))
        Button(onClick = onBack, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(stringResource(R.string.ui_project_missing_action))
        }
    }
}

@Composable
private fun EditorBody(
    vm: PhotoMosaicViewModel,
    projectId: String,
    projectName: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    photos: List<PhotoRecord>,
    importState: ImportState,
    generation: GenerationState,
    exportState: ExportState,
    appSettings: AppSettings,
    selectionMode: Boolean,
    selectedIds: Set<String>,
    exportSheetVisible: Boolean,
    selectedTier: com.faketoys.photomosaic.contract.ExportTier?,
) {
    val counts = remember(photos) { photos.toCounts() }
    val display = remember(generation, projectId) { generation.toPreviewDisplay(projectId) }
    var tab by rememberSaveable(projectId) { mutableIntStateOf(0) }
    var transform by remember(projectId) { mutableStateOf(ViewTransform()) }

    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val isWide = maxWidth >= 840.dp
        if (isWide) {
            // Expanded width: preview and controls side by side, both visible.
            Row(modifier = Modifier.fillMaxSize()) {
                Column(
                    modifier = Modifier
                        .weight(0.58f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                ) {
                    PreviewPane(
                        vm = vm,
                        projectId = projectId,
                        projectName = projectName,
                        mode = mode,
                        settings = settings,
                        photos = photos,
                        counts = counts,
                        display = display,
                        exportState = exportState,
                        exportSheetVisible = exportSheetVisible,
                        transform = transform,
                        onTransformChange = { transform = it },
                        onGoMaterials = { tab = 1 },
                    )
                    Spacer(Modifier.height(16.dp))
                }
                Surface(color = MaterialTheme.colorScheme.outlineVariant, modifier = Modifier.fillMaxHeight().width(1.dp)) {}
                Column(modifier = Modifier.weight(0.42f).fillMaxHeight()) {
                    ControlPane(
                        vm = vm,
                        projectId = projectId,
                        mode = mode,
                        settings = settings,
                        photos = photos,
                        counts = counts,
                        importState = importState,
                        display = display,
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        tab = tab,
                        onTabChange = { tab = it },
                    )
                }
            }
        } else {
            // Compact: fixed preview above, always-visible control sheet + dock below.
            // Controls never push the canvas off-screen or hide behind a long single-column scroll.
            Column(modifier = Modifier.fillMaxSize()) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                ) {
                    PreviewPane(
                        vm = vm,
                        projectId = projectId,
                        projectName = projectName,
                        mode = mode,
                        settings = settings,
                        photos = photos,
                        counts = counts,
                        display = display,
                        exportState = exportState,
                        exportSheetVisible = exportSheetVisible,
                        transform = transform,
                        onTransformChange = { transform = it },
                        onGoMaterials = { tab = 1 },
                    )
                    Spacer(Modifier.height(12.dp))
                }
                // Leave enough height above the sheet for the full preview plus zoom row.
                val sheetHeight = (this@BoxWithConstraints.maxHeight * 0.34f).coerceIn(264.dp, 360.dp)
                Surface(
                    tonalElevation = 3.dp,
                    modifier = Modifier.fillMaxWidth().height(sheetHeight),
                ) {
                    ControlPane(
                        vm = vm,
                        projectId = projectId,
                        mode = mode,
                        settings = settings,
                        photos = photos,
                        counts = counts,
                        importState = importState,
                        display = display,
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        tab = tab,
                        onTabChange = { tab = it },
                    )
                }
            }
        }
    }
}

@Composable
private fun PreviewPane(
    vm: PhotoMosaicViewModel,
    projectId: String,
    projectName: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    photos: List<PhotoRecord>,
    counts: PhotoCounts,
    display: PreviewDisplay,
    exportState: ExportState,
    exportSheetVisible: Boolean,
    transform: ViewTransform,
    onTransformChange: (ViewTransform) -> Unit,
    onGoMaterials: () -> Unit,
) {
    var viewport by remember { mutableStateOf(IntSize.Zero) }
    if (!exportSheetVisible) {
        val showBanner = when (exportState) {
            is ExportState.Running -> true
            is ExportState.Succeeded -> exportState.result.projectId == projectId
            is ExportState.Failed -> exportState.projectId == projectId
            is ExportState.Cancelled -> exportState.projectId == projectId
            else -> false
        }
        if (showBanner) {
            val running = exportState as? ExportState.Running
            ExportStatusBanner(
                exportState = exportState,
                projectName = if (running == null || running.projectId == projectId) projectName else null,
                onCancel = if (running != null) ({ vm.cancelExport() }) else null,
                onOpenProgress = if (running != null && running.projectId != projectId) null else ({ vm.openExportSheet() }),
                modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 6.dp),
            )
        }
    }

    PreviewSection(
        vm = vm,
        projectId = projectId,
        mode = mode,
        settings = settings,
        photos = photos,
        counts = counts,
        display = display,
        transform = transform,
        onTransformChange = onTransformChange,
        onViewportChanged = { viewport = it },
        onGoMaterials = onGoMaterials,
        modifier = Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp),
    )

    Spacer(Modifier.height(8.dp))

    val freshPlan = (display as? PreviewDisplay.Fresh)?.plan
    if (freshPlan != null) {
        PreviewZoomRow(
            transform = transform,
            viewport = viewport,
            aspect = freshPlan.canvasAspect.coerceAtLeast(0.01f),
            onTransformChange = onTransformChange,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp),
        )
        HintText(
            text = stringResource(R.string.ui_preview_gesture_hint),
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 2.dp),
        )
    }
}

@Composable
private fun ControlPane(
    vm: PhotoMosaicViewModel,
    projectId: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    photos: List<PhotoRecord>,
    counts: PhotoCounts,
    importState: ImportState,
    display: PreviewDisplay,
    selectionMode: Boolean,
    selectedIds: Set<String>,
    tab: Int,
    onTabChange: (Int) -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        TabRow(selectedTabIndex = tab, modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
            Tab(
                selected = tab == 0,
                onClick = { onTabChange(0) },
                modifier = Modifier.heightIn(min = 48.dp).testTag("editor_tab_adjust"),
                text = { Text(stringResource(R.string.ui_panel_adjust), fontWeight = if (tab == 0) FontWeight.SemiBold else FontWeight.Normal) },
            )
            Tab(
                selected = tab == 1,
                onClick = { onTabChange(1) },
                modifier = Modifier.heightIn(min = 48.dp).testTag("editor_tab_materials"),
                text = {
                    Text(
                        text = stringResource(R.string.ui_panel_materials, counts.accepted),
                        fontWeight = if (tab == 1) FontWeight.SemiBold else FontWeight.Normal,
                    )
                },
            )
        }

        Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
            if (tab == 0) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp),
                ) {
                    Spacer(Modifier.height(10.dp))
                    AdjustPanel(
                        vm = vm,
                        projectId = projectId,
                        mode = mode,
                        settings = settings,
                        display = display,
                        counts = counts,
                    )
                    Spacer(Modifier.height(20.dp))
                }
            } else {
                MaterialsPanel(
                    vm = vm,
                    projectId = projectId,
                    mode = mode,
                    counts = counts,
                    photos = photos,
                    importState = importState,
                    selectionMode = selectionMode,
                    selectedIds = selectedIds,
                )
            }
        }

        EditorDock(
            vm = vm,
            activeTab = tab,
            onTabChange = onTabChange,
            exportEnabled = true,
        )
    }
}

@Composable
private fun EditorDock(
    vm: PhotoMosaicViewModel,
    activeTab: Int,
    onTabChange: (Int) -> Unit,
    exportEnabled: Boolean,
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth().height(62.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxSize().padding(horizontal = 6.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            DockAction(
                label = stringResource(R.string.ui_dock_adjust),
                active = activeTab == 0,
                modifier = Modifier.testTag("editor_tab_adjust"),
                onClick = { onTabChange(0) },
            )
            DockAction(
                label = stringResource(R.string.ui_dock_materials),
                active = activeTab == 1,
                modifier = Modifier.testTag("editor_tab_materials"),
                onClick = { onTabChange(1) },
            )
            DockAction(
                label = stringResource(R.string.ui_dock_add),
                active = false,
                onClick = { vm.requestAddPhotos() },
            )
            DockAction(
                label = stringResource(R.string.ui_dock_export),
                active = false,
                enabled = exportEnabled,
                modifier = Modifier.testTag("editor_export_button"),
                onClick = { vm.openExportSheet() },
            )
        }
    }
}

@Composable
private fun DockAction(
    label: String,
    active: Boolean,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    TextButton(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = 48.dp).padding(horizontal = 2.dp),
    ) {
        Text(
            text = label,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
        )
    }
}

@Composable
private fun PreviewZoomRow(
    transform: ViewTransform,
    viewport: IntSize,
    aspect: Float,
    onTransformChange: (ViewTransform) -> Unit,
    modifier: Modifier = Modifier,
) {
    fun zoomBy(factor: Float) {
        val vw = viewport.width
        val vh = viewport.height
        if (vw <= 0 || vh <= 0) return
        val target = (transform.zoom * factor).coerceIn(PreviewMath.MIN_ZOOM, PreviewMath.MAX_ZOOM)
        if (abs(target - transform.zoom) < 0.0001f) return
        onTransformChange(
            PreviewMath.zoomAround(
                current = transform,
                focusX = vw / 2f,
                focusY = vh / 2f,
                newZoom = target,
                viewportW = vw.toFloat(),
                viewportH = vh.toFloat(),
                aspect = aspect,
            ),
        )
    }
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        OutlinedButton(
            onClick = { zoomBy(1f / 1.4f) },
            enabled = transform.zoom > PreviewMath.MIN_ZOOM + 0.001f,
            modifier = Modifier.heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_zoom_out)) }
        Text(
            text = stringResource(R.string.ui_zoom_percent, (transform.zoom * 100f).roundToInt()),
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Medium,
            color = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.weight(1f),
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        OutlinedButton(
            onClick = { zoomBy(1.4f) },
            enabled = transform.zoom < PreviewMath.MAX_ZOOM - 0.001f,
            modifier = Modifier.heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_zoom_in)) }
        TextButton(
            onClick = { onTransformChange(ViewTransform()) },
            enabled = transform.zoom != 1f || transform.panX != 0f || transform.panY != 0f,
            modifier = Modifier.heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_zoom_reset)) }
    }
}

@Composable
private fun PreviewSection(
    vm: PhotoMosaicViewModel,
    projectId: String,
    mode: ProjectMode,
    settings: ProjectSettings,
    photos: List<PhotoRecord>,
    counts: PhotoCounts,
    display: PreviewDisplay,
    transform: ViewTransform,
    onTransformChange: (ViewTransform) -> Unit,
    onViewportChanged: (IntSize) -> Unit,
    onGoMaterials: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val plan = display.displayedPlan()
    val frameAspect = settings.frame.widthRatio.toFloat() / settings.frame.heightRatio.toFloat()
    val aspect = (plan?.canvasAspect ?: frameAspect.coerceIn(0.55f, 1.9f)).coerceIn(0.45f, 2.6f)
    val mainId = settings.mosaicMainPhotoId
    val mainReady = mainId != null && photos.any { it.id == mainId && it.state == PhotoState.READY }
    val mainModel = if (mainReady && mainId != null) vm.workingCopyModel(projectId, mainId) else null
    val candidates = counts.mosaicCandidates(mainId, mainReady)
    val stageText: String? = (display as? PreviewDisplay.Updating)?.stage?.let { stringResource(generationStageLabelRes(it)) }
    val shape = RoundedCornerShape(20.dp)

    Column(modifier = modifier) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceContainerLow)
                .padding(6.dp),
        ) {
            if (plan != null) {
                Box(modifier = Modifier.fillMaxWidth()) {
                    PlanPreview(
                        plan = plan,
                        projectId = projectId,
                        previewTiles = vm.previewTiles,
                        transform = transform,
                        onTransformChange = onTransformChange,
                        onViewportChanged = onViewportChanged,
                        modifier = Modifier.fillMaxWidth().aspectRatio(aspect).clip(RoundedCornerShape(14.dp)),
                    )
                    when (display) {
                        is PreviewDisplay.Updating -> PreviewOverlayScrim(modifier = Modifier.matchParentSize()) {
                            Surface(
                                color = MaterialTheme.colorScheme.surface,
                                contentColor = MaterialTheme.colorScheme.onSurface,
                                shape = RoundedCornerShape(14.dp),
                                shadowElevation = 2.dp,
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
                                    Spacer(Modifier.width(12.dp))
                                    Column {
                                        Text(
                                            text = stringResource(R.string.ui_preview_generating),
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                        if (stageText != null) {
                                            Text(
                                                text = stageText,
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                        is PreviewDisplay.Outdated -> PreviewOverlayScrim(modifier = Modifier.matchParentSize()) {
                            PreviewOverlayPill(stringResource(R.string.ui_preview_stale))
                        }
                        is PreviewDisplay.Failed -> PreviewOverlayScrim(modifier = Modifier.matchParentSize()) {
                            PreviewOverlayPill(stringResource(R.string.ui_preview_stale))
                        }
                        is PreviewDisplay.Fresh -> {
                            Surface(
                                color = MaterialTheme.colorScheme.surface.copy(alpha = 0.92f),
                                contentColor = MaterialTheme.colorScheme.onSurface,
                                shape = RoundedCornerShape(8.dp),
                                modifier = Modifier.align(Alignment.TopStart).padding(8.dp),
                            ) {
                                Text(
                                    text = stringResource(
                                        if (mode == ProjectMode.MOSAIC) R.string.ui_mode_badge_mosaic else R.string.ui_mode_badge_wall,
                                    ),
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                                )
                            }
                            if (mode == ProjectMode.MOSAIC && mainModel != null) {
                                Surface(
                                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.92f),
                                    shape = RoundedCornerShape(10.dp),
                                    modifier = Modifier.align(Alignment.TopEnd).padding(8.dp),
                                ) {
                                    Column(modifier = Modifier.padding(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                                        AsyncImage(
                                            model = mainModel,
                                            contentDescription = stringResource(R.string.ui_preview_main_reference),
                                            contentScale = ContentScale.Crop,
                                            modifier = Modifier.size(52.dp).clip(RoundedCornerShape(6.dp)),
                                        )
                                        Text(
                                            text = stringResource(R.string.ui_preview_main_reference),
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                }
                            }
                        }
                        PreviewDisplay.Blank -> Unit
                    }
                }
            } else {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(aspect)
                        .clip(RoundedCornerShape(14.dp))
                        .background(Color(0xFF161618)),
                    contentAlignment = Alignment.Center,
                ) {
                    if (display is PreviewDisplay.Updating) {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(28.dp),
                                strokeWidth = 3.dp,
                                color = MaterialTheme.colorScheme.primary,
                            )
                            Spacer(Modifier.height(10.dp))
                            Text(
                                text = stageText ?: stringResource(R.string.ui_preview_generating_first),
                                style = MaterialTheme.typography.bodyMedium,
                                color = Color(0xFFE1E3DF),
                            )
                        }
                    } else {
                        Text(
                            text = stringResource(R.string.ui_preview_badge),
                            style = MaterialTheme.typography.labelMedium,
                            color = Color(0xFF9AA09C),
                        )
                    }
                }
            }
        }

        Spacer(Modifier.height(8.dp))

        // ---- status / guidance below the canvas ------------------------------------------------
        when (display) {
            is PreviewDisplay.Fresh -> {
                val detail = if (mode == ProjectMode.MOSAIC) {
                    stringResource(
                        R.string.ui_preview_ready_detail_mosaic,
                        plan!!.gridCols,
                        plan.gridRows,
                        plan.usedPhotoIds.size,
                        candidates,
                    )
                } else {
                    stringResource(
                        R.string.ui_preview_ready_detail_wall,
                        plan!!.usedPhotoIds.size,
                        plan.gridRows,
                        plan.gridCols,
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = stringResource(R.string.ui_preview_ready),
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    Spacer(Modifier.width(10.dp))
                    Text(
                        text = detail,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                    )
                }
                Text(
                    text = stringResource(R.string.ui_preview_ready_export_ok),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            is PreviewDisplay.Updating -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stageText ?: stringResource(R.string.ui_preview_generating),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(
                        onClick = { vm.cancelGeneration() },
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.ui_cancel_generation)) }
                }
            }
            is PreviewDisplay.Outdated -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.ui_preview_stale),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(
                        onClick = { vm.generateNow() },
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) { Text(stringResource(R.string.ui_generate_now)) }
                }
            }
            is PreviewDisplay.Failed -> {
                if (display.previousPlan != null) {
                    HintText(stringResource(R.string.ui_gen_prev_failed_note))
                    Spacer(Modifier.height(6.dp))
                }
                GenerationGuidance(
                    ui = display.error.toUi(),
                    mode = mode,
                    onChooseMain = { vm.requestReplaceMain() },
                    onAddPhotos = { vm.requestAddPhotos() },
                    onGoMaterials = onGoMaterials,
                    onRetry = { vm.generateNow() },
                )
            }
            PreviewDisplay.Blank -> {
                val blocker = localGenerationBlocker(mode, counts, mainId, mainReady)
                if (blocker != null) {
                    GenerationGuidance(
                        ui = blocker,
                        mode = mode,
                        onChooseMain = { vm.requestReplaceMain() },
                        onAddPhotos = { vm.requestAddPhotos() },
                        onGoMaterials = onGoMaterials,
                        onRetry = { vm.generateNow() },
                    )
                } else if (counts.importing > 0) {
                    NoticeInline(
                        text = stringResource(
                            R.string.ui_preview_empty_wait,
                        ) + " " + stringResource(R.string.ui_tile_importing),
                        showSpinner = true,
                    )
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = stringResource(R.string.ui_preview_empty_wait),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(
                            onClick = { vm.generateNow() },
                            modifier = Modifier.heightIn(min = 48.dp),
                        ) { Text(stringResource(R.string.ui_generate_now)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun PreviewOverlayScrim(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Box(
        modifier = modifier.background(Color.Black.copy(alpha = 0.42f)),
        contentAlignment = Alignment.Center,
    ) { content() }
}

@Composable
private fun PreviewOverlayPill(text: String) {
    Surface(
        color = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
        shape = RoundedCornerShape(14.dp),
        shadowElevation = 2.dp,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
        )
    }
}

@Composable
private fun NoticeInline(text: String, showSpinner: Boolean) {
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        if (showSpinner) {
            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun GenerationGuidance(
    ui: GenFailureUi,
    mode: ProjectMode,
    onChooseMain: () -> Unit,
    onAddPhotos: () -> Unit,
    onGoMaterials: () -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val title: String
    val body: String
    val actionLabel: String
    val onAction: () -> Unit
    when (ui.kind) {
        GenBlockerKind.MAIN_MISSING -> {
            title = stringResource(R.string.ui_gen_guidance_main_title)
            body = stringResource(R.string.ui_gen_error_main_missing)
            actionLabel = stringResource(R.string.ui_gen_error_choose_main)
            onAction = onChooseMain
        }
        GenBlockerKind.INSUFFICIENT -> {
            if (mode == ProjectMode.MOSAIC) {
                title = stringResource(R.string.ui_gen_guidance_short_title, ui.shortfall.coerceAtLeast(1))
                body = stringResource(R.string.ui_gen_error_insufficient_mosaic, ui.validCount, ui.required, ui.shortfall)
            } else {
                title = stringResource(R.string.ui_gen_guidance_wall_title)
                body = stringResource(R.string.ui_gen_error_insufficient_wall)
            }
            actionLabel = stringResource(R.string.ui_gen_error_add_materials)
            onAction = onAddPhotos
        }
        GenBlockerKind.MATERIAL_UNREADABLE -> {
            title = stringResource(R.string.ui_generation_failed_title)
            body = stringResource(R.string.ui_gen_error_material_unreadable)
            actionLabel = stringResource(R.string.ui_gen_error_go_materials)
            onAction = onGoMaterials
        }
        GenBlockerKind.INTERNAL -> {
            title = stringResource(R.string.ui_generation_failed_title)
            body = stringResource(R.string.ui_gen_error_internal)
            actionLabel = stringResource(R.string.ui_gen_error_retry)
            onAction = onRetry
        }
    }
    Surface(
        color = MaterialTheme.colorScheme.errorContainer,
        contentColor = MaterialTheme.colorScheme.onErrorContainer,
        shape = MaterialTheme.shapes.medium,
        modifier = modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = body,
                style = MaterialTheme.typography.bodyMedium,
            )
            Spacer(Modifier.height(10.dp))
            Button(
                onClick = onAction,
                modifier = Modifier.heightIn(min = 48.dp),
            ) { Text(actionLabel) }
        }
    }
}

internal fun generationStageLabelRes(stage: GenerationStage): Int = when (stage) {
    GenerationStage.PREPARING_MATERIALS -> R.string.ui_generation_stage_preparing
    GenerationStage.MATCHING -> R.string.ui_generation_stage_matching
    GenerationStage.BUILDING_PLAN -> R.string.ui_generation_stage_building
}
