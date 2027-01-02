package com.faketoys.photomosaic.ui

import android.app.ActivityManager
import android.app.Application
import android.content.Context
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.ExportRequest
import com.faketoys.photomosaic.contract.EXPORT_JPEG_QUALITY_HIGH
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.contract.ExportOptions
import com.faketoys.photomosaic.contract.ExportOptionsPolicy
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportTarget
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.GenerationState
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.ThemeMode
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.di.AppContainer
import com.faketoys.photomosaic.ui.image.ImageLoaderFactory
import com.faketoys.photomosaic.ui.state.SettingsHistory
import com.faketoys.photomosaic.ui.state.ExportResolutionOption
import com.faketoys.photomosaic.ui.state.exportablePlan
import com.faketoys.photomosaic.ui.state.exportResolutionOptions as buildExportResolutionOptions
import com.faketoys.photomosaic.ui.state.initialSelectedLongEdge
import com.faketoys.photomosaic.ui.state.initialSelectedTier
import com.faketoys.photomosaic.ui.state.isAtQuota
import com.faketoys.photomosaic.ui.state.projectNameError
import com.faketoys.photomosaic.ui.state.remainingSlots
import com.faketoys.photomosaic.ui.state.suggestExportFileName
import com.faketoys.photomosaic.ui.state.tierOptions
import com.faketoys.photomosaic.ui.state.toCounts
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlin.random.Random
import okio.Path.Companion.toOkioPath

/** One-shot text for the snackbar host. */
data class UiMessage(val resId: Int, val args: List<Any> = emptyList(), val long: Boolean = false)

/** Bottom / top navigation between the library, the creation form and the editor. */
sealed interface ProjectLoad {
    data object Idle : ProjectLoad
    data object Loading : ProjectLoad
    data class Loaded(val record: ProjectRecord?) : ProjectLoad
}

enum class ExportTargetKind { GALLERY, DOCUMENT }

sealed interface PickerRequest {
    val projectId: String

    data class SingleMain(override val projectId: String, val replacing: Boolean) : PickerRequest
    data class MultiAdd(override val projectId: String, val limit: Int) : PickerRequest
}

data class PendingDocument(
    val projectId: String,
    val plan: RenderPlan,
    val tier: ExportTier,
    val suggestedName: String,
    val options: ExportOptions = ExportOptions(),
)

data class PendingMainPick(val projectId: String, val beforePhotoIds: Set<String>)

sealed interface ConfirmRequest {
    data class RemoveSelected(val photoIds: List<String>, val includesMain: Boolean) : ConfirmRequest
    data class RemoveUnavailable(val photoIds: List<String>) : ConfirmRequest
    data class RemoveOne(val photoId: String, val isMain: Boolean) : ConfirmRequest
    data class ClearPhotos(val count: Int) : ConfirmRequest
    data class DeleteProject(val projectId: String, val name: String) : ConfirmRequest
    data object ClearAll : ConfirmRequest
}

@OptIn(ExperimentalCoroutinesApi::class)
class PhotoMosaicViewModel(
    application: Application,
    private val container: AppContainer,
) : AndroidViewModel(application) {

    private val repo = container.projects
    private val importer = container.importer
    private val generation = container.generation
    private val exporter = container.exporter

    // ------------------------------------------------------------------ global flows

    val deviceProfile: DeviceProfile = container.deviceProfile.current()

    /** Device total RAM used only for the high-resolution option caps (null when unavailable). */
    val deviceTotalMemBytes: Long? = runCatching {
        val activityManager = getApplication<Application>().getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        if (activityManager == null) {
            null
        } else {
            val info = ActivityManager.MemoryInfo()
            activityManager.getMemoryInfo(info)
            info.totalMem.takeIf { it > 0L }
        }
    }.getOrNull()

    val projects: StateFlow<List<ProjectSummary>> = repo.observeProjects()
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    val settingsLoaded = MutableStateFlow(false)

    val appSettings: StateFlow<AppSettings> = container.settings.settings
        .onEach { settingsLoaded.value = true }
        .stateIn(viewModelScope, SharingStarted.Eagerly, AppSettings())

    val importState: StateFlow<ImportState> = importer.state
    val generationState: StateFlow<GenerationState> = generation.state
    val exportState: StateFlow<ExportState> = exporter.state

    val messages = Channel<UiMessage>(Channel.BUFFERED)

    // ------------------------------------------------------------------ navigation

    private val _editorProjectId = MutableStateFlow<String?>(null)
    val editorProjectId: StateFlow<String?> = _editorProjectId

    val projectLoad: StateFlow<ProjectLoad> = _editorProjectId
        .flatMapLatest { id ->
            if (id == null) {
                flowOf<ProjectLoad>(ProjectLoad.Idle)
            } else {
                repo.observeProject(id)
                    .map<ProjectRecord?, ProjectLoad> { ProjectLoad.Loaded(it) }
                    .onStart { emit(ProjectLoad.Loading) }
            }
        }
        .stateIn(viewModelScope, SharingStarted.Eagerly, ProjectLoad.Idle)

    val photos: StateFlow<List<PhotoRecord>> = _editorProjectId
        .flatMapLatest { id ->
            if (id == null) flowOf(emptyList()) else repo.observePhotos(id).map { list -> list.sortedWith(compareBy({ it.orderIndex }, { it.id })) }
        }
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    // ------------------------------------------------------------------ transient UI state

    val creating = MutableStateFlow(false)
    val pickerRequest = MutableStateFlow<PickerRequest?>(null)

    val selectionMode = MutableStateFlow(false)
    val selectedIds = MutableStateFlow<Set<String>>(emptySet())

    val photoActionTargetId = MutableStateFlow<String?>(null)
    val confirmRequest = MutableStateFlow<ConfirmRequest?>(null)

    val exportSheetVisible = MutableStateFlow(false)
    val selectedTier = MutableStateFlow<ExportTier?>(null)
    val selectedLongEdge = MutableStateFlow<Int?>(null)
    val exportFormat = MutableStateFlow(ExportImageFormat.JPEG)
    val exportJpegQuality = MutableStateFlow(EXPORT_JPEG_QUALITY_HIGH)
    val pendingDocumentRequest = MutableStateFlow<PendingDocument?>(null)
    val lastExportKind = MutableStateFlow<ExportTargetKind?>(null)

    private val settingsOverride = MutableStateFlow<ProjectSettings?>(null)

    /** Effective settings shown in the editor (optimistic local value while writes are in flight). */
    val settings: StateFlow<ProjectSettings?> = combine(projectLoad, settingsOverride) { load, override ->
        override ?: (load as? ProjectLoad.Loaded)?.record?.settings
    }.stateIn(viewModelScope, SharingStarted.Eagerly, null)

    /** Device-safe resolution presets for the current frame, recomputed when the project settings change. */
    val exportResolutionOptions: StateFlow<List<ExportResolutionOption>> =
        combine(settings, appSettings) { s, _ ->
            buildExportResolutionOptions(deviceProfile, deviceTotalMemBytes, s?.frame ?: FrameRatio.SQUARE)
        }.stateIn(
            viewModelScope,
            SharingStarted.Eagerly,
            buildExportResolutionOptions(deviceProfile, deviceTotalMemBytes, FrameRatio.SQUARE),
        )

    private val history = SettingsHistory(maxSteps = 30)
    val canUndo = MutableStateFlow(false)
    val canRedo = MutableStateFlow(false)

    private var gestureBase: ProjectSettings? = null
    private var pendingMainPick: PendingMainPick? = null
    private var lastExportTierUsed: ExportTier? = null
    private var lastExportOptionsUsed: ExportOptions? = null

    init {
        viewModelScope.launch {
            importer.state.collect { state ->
                if (state is ImportState.Finished) onImportFinished(state)
            }
        }
        // Drop selection entries for photos that no longer exist.
        viewModelScope.launch {
            photos.collect { list ->
                val existing = list.map { it.id }.toSet()
                val selected = selectedIds.value
                if (selected.any { it !in existing }) selectedIds.value = selected.intersect(existing)
            }
        }
    }

    // ------------------------------------------------------------------ settings / theme

    fun dismissWelcome() {
        launchAction(R.string.ui_welcome_save_failed) { container.settings.setOnboardingSeen(true) }
    }

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch {
            try {
                container.settings.setThemeMode(mode)
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_theme_failed, long = true))
            }
        }
    }

    // ------------------------------------------------------------------ library actions

    fun createProject(mode: ProjectMode) {
        if (creating.value || _editorProjectId.value != null) return
        creating.value = true
        viewModelScope.launch {
            try {
                val created = repo.createProject(mode)
                creating.value = false
                openEditor(created.id, requestPick = true)
            } catch (c: CancellationException) {
                creating.value = false
                throw c
            } catch (t: Throwable) {
                creating.value = false
                messages.trySend(UiMessage(R.string.ui_create_failed, long = true))
            }
        }
    }

    fun openProject(projectId: String) {
        if (creating.value || _editorProjectId.value != null) return
        openEditor(projectId, requestPick = false)
    }

    private fun openEditor(projectId: String, requestPick: Boolean) {
        resetEditorState()
        _editorProjectId.value = projectId
        pendingMainPick = null
        if (importer.state.value is ImportState.Finished) importer.clearTerminalState()
        generation.observeProject(projectId)
        if (requestPick) {
            val mode = projects.value.firstOrNull { it.project.id == projectId }?.project?.mode
            // The library flow may not have refreshed yet; new projects are identified by their mode below.
            launchWhenModeKnown(projectId, requestPick, mode)
        }
    }

    private fun launchWhenModeKnown(projectId: String, requestPick: Boolean, knownMode: ProjectMode?) {
        viewModelScope.launch {
            var mode = knownMode
            if (mode == null) {
                mode = try {
                    repo.getProject(projectId)?.mode
                } catch (c: CancellationException) {
                    throw c
                } catch (t: Throwable) {
                    null
                }
            }
            if (!requestPick || _editorProjectId.value != projectId) return@launch
            when (mode) {
                ProjectMode.MOSAIC -> requestSinglePicker(projectId, replacing = false)
                ProjectMode.WALL -> requestMultiPicker(projectId)
                null -> Unit
            }
        }
    }

    fun goBackToLibrary() {
        leaveEditor()
    }

    private fun leaveEditor() {
        if (_editorProjectId.value == null) return
        _editorProjectId.value = null
        runCatching { generation.close() }
        resetEditorState()
        pendingMainPick = null
        if (importer.state.value is ImportState.Finished) importer.clearTerminalState()
    }

    private fun resetEditorState() {
        settingsOverride.value = null
        gestureBase = null
        history.clear()
        canUndo.value = false
        canRedo.value = false
        selectionMode.value = false
        selectedIds.value = emptySet()
        photoActionTargetId.value = null
        confirmRequest.value = null
        exportSheetVisible.value = false
        selectedTier.value = null
        pendingDocumentRequest.value = null
        pickerRequest.value = null
    }

    fun renameProject(projectId: String, rawName: String) {
        val trimmed = rawName.trim()
        if (projectNameError(rawName) != null) return
        viewModelScope.launch {
            try {
                repo.renameProject(projectId, trimmed)
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_rename_failed, long = true))
            }
        }
    }

    fun requestDeleteProject(summary: ProjectSummary) {
        confirmRequest.value = ConfirmRequest.DeleteProject(summary.project.id, summary.project.name)
    }

    fun requestClearAllData() {
        if (importer.state.value is ImportState.Running || exporter.state.value is ExportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        confirmRequest.value = ConfirmRequest.ClearAll
    }

    // ------------------------------------------------------------------ picker & import

    private fun requestSinglePicker(projectId: String, replacing: Boolean) {
        val current = importer.state.value
        if (current is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_picker_busy, long = true))
            return
        }
        pickerRequest.value = PickerRequest.SingleMain(projectId, replacing)
    }

    private fun requestMultiPicker(projectId: String) {
        val current = importer.state.value
        if (current is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_picker_busy, long = true))
            return
        }
        val counts = countsFor(projectId)
        val remaining = remainingSlots(counts)
        if (remaining <= 0) {
            messages.trySend(UiMessage(R.string.ui_quota_reached))
            return
        }
        val limit = importer.nextBatchLimit(remaining)
        if (limit <= 0) {
            messages.trySend(UiMessage(R.string.ui_quota_reached))
            return
        }
        pickerRequest.value = PickerRequest.MultiAdd(projectId, limit)
    }

    /** Called by the UI right before handing the request to the ActivityResultLauncher. */
    fun onPickerLaunched() {
        pickerRequest.value = null
    }

    fun requestAddPhotos() {
        val id = _editorProjectId.value ?: return
        requestMultiPicker(id)
    }

    fun requestReplaceMain() {
        val id = _editorProjectId.value ?: return
        val settings = settings.value ?: return
        val current = importer.state.value
        if (current is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_picker_busy, long = true))
            return
        }
        val project = (projectLoad.value as? ProjectLoad.Loaded)?.record ?: return
        if (project.mode != ProjectMode.MOSAIC) return
        val counts = countsFor(id)
        if (isAtQuota(counts) && !settings.mosaicMainPhotoId.isNullOrEmpty()) {
            messages.trySend(UiMessage(R.string.ui_main_photo_quota_hint, long = true))
            return
        }
        pickerRequest.value = PickerRequest.SingleMain(id, replacing = true)
    }

    /** Result of the single-item photo picker; [uris] is empty when the user cancelled. */
    fun onSinglePickerResult(uris: List<String>) {
        val id = _editorProjectId.value ?: return
        val uri = uris.firstOrNull() ?: return
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_picker_busy, long = true))
            return
        }
        viewModelScope.launch {
            val before = try {
                repo.getPhotos(id).map { it.id }.toSet()
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                emptySet()
            }
            pendingMainPick = PendingMainPick(id, before)
            val ok = try {
                importer.startImport(id, listOf(uri))
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                false
            }
            if (!ok) {
                pendingMainPick = null
                messages.trySend(UiMessage(R.string.ui_import_start_failed, long = true))
            }
        }
    }

    /** Result of the multi-item photo picker; [uris] is empty when the user cancelled. */
    fun onMultiPickerResult(uris: List<String>) {
        val id = _editorProjectId.value ?: return
        if (uris.isEmpty()) return
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_picker_busy, long = true))
            return
        }
        val remaining = remainingSlots(countsFor(id))
        if (remaining <= 0) {
            messages.trySend(UiMessage(R.string.ui_quota_reached))
            return
        }
        val ok = try {
            importer.startImport(id, uris)
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            false
        }
        if (!ok) messages.trySend(UiMessage(R.string.ui_import_start_failed, long = true))
    }

    fun cancelImport() {
        runCatching { importer.cancelImport() }
    }

    fun dismissImportResult() {
        if (importer.state.value is ImportState.Finished) runCatching { importer.clearTerminalState() }
    }

    private fun onImportFinished(state: ImportState.Finished) {
        val result = state.result
        val pending = pendingMainPick ?: return
        if (pending.projectId != result.projectId) return
        pendingMainPick = null
        viewModelScope.launch {
            if (result.readyCount <= 0) {
                messages.trySend(UiMessage(R.string.ui_pick_main_import_failed, long = true))
                return@launch
            }
            try {
                val all = repo.getPhotos(result.projectId)
                val chosen = all.filter { it.state == PhotoState.READY && it.id !in pending.beforePhotoIds }
                    .minByOrNull { it.orderIndex }
                if (chosen == null) {
                    messages.trySend(UiMessage(R.string.ui_pick_main_import_failed, long = true))
                    return@launch
                }
                val ok = repo.setMainPhoto(result.projectId, chosen.id)
                if (_editorProjectId.value == result.projectId) {
                    settingsOverride.value = null
                    gestureBase = null
                }
                messages.trySend(
                    if (ok) UiMessage(R.string.ui_pick_main_success) else UiMessage(R.string.ui_pick_main_import_failed, long = true)
                )
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_pick_main_import_failed, long = true))
            }
        }
    }

    // ------------------------------------------------------------------ pool interactions

    fun countsFor(projectId: String): com.faketoys.photomosaic.ui.state.PhotoCounts =
        if (_editorProjectId.value == projectId) photos.value.toCounts() else com.faketoys.photomosaic.ui.state.PhotoCounts()

    fun toggleSelectionMode() {
        val next = !selectionMode.value
        selectionMode.value = next
        if (!next) selectedIds.value = emptySet()
    }

    fun onPhotoClick(photoId: String) {
        if (selectionMode.value) {
            toggleSelected(photoId)
        } else {
            val photo = photos.value.firstOrNull { it.id == photoId } ?: return
            if (photo.state == PhotoState.IMPORTING) {
                messages.trySend(UiMessage(R.string.ui_photo_busy))
                return
            }
            photoActionTargetId.value = photoId
        }
    }

    fun toggleSelected(photoId: String) {
        val photo = photos.value.firstOrNull { it.id == photoId } ?: return
        if (photo.state == PhotoState.IMPORTING) {
            messages.trySend(UiMessage(R.string.ui_photo_busy))
            return
        }
        val current = selectedIds.value
        selectedIds.value = if (photoId in current) current - photoId else current + photoId
    }

    fun dismissPhotoActions() {
        photoActionTargetId.value = null
    }

    fun requestRemoveSelected() {
        val id = _editorProjectId.value ?: return
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        val selectable = photos.value.filter { it.state != PhotoState.IMPORTING }.map { it.id }.toSet()
        val ids = selectedIds.value.filter { it in selectable }
        if (ids.isEmpty()) return
        val main = settings.value?.mosaicMainPhotoId
        confirmRequest.value = ConfirmRequest.RemoveSelected(ids, includesMain = main != null && main in ids)
    }

    fun requestRemoveUnavailable() {
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        val ids = photos.value.filter { it.state == PhotoState.UNAVAILABLE }.map { it.id }
        if (ids.isEmpty()) return
        confirmRequest.value = ConfirmRequest.RemoveUnavailable(ids)
    }

    fun requestRemovePhoto(photoId: String) {
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        val photo = photos.value.firstOrNull { it.id == photoId } ?: return
        if (photo.state == PhotoState.IMPORTING) {
            messages.trySend(UiMessage(R.string.ui_photo_busy))
            return
        }
        val main = settings.value?.mosaicMainPhotoId
        confirmRequest.value = ConfirmRequest.RemoveOne(photoId, isMain = photoId == main)
    }

    fun requestClearPhotos() {
        val id = _editorProjectId.value ?: return
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        val count = countsFor(id).accepted
        if (count <= 0) return
        confirmRequest.value = ConfirmRequest.ClearPhotos(count)
    }

    fun dismissConfirm() {
        confirmRequest.value = null
    }

    fun confirmPending() {
        val request = confirmRequest.value ?: return
        confirmRequest.value = null
        when (request) {
            is ConfirmRequest.RemoveSelected -> {
                val id = _editorProjectId.value ?: return
                launchAction(R.string.ui_remove_failed, long = true) {
                    importer.removePhotos(id, request.photoIds)
                    afterPhotosRemoved(request.photoIds)
                }
            }
            is ConfirmRequest.RemoveUnavailable -> {
                val id = _editorProjectId.value ?: return
                launchAction(R.string.ui_remove_failed, long = true) {
                    importer.removeUnavailable(id)
                    afterPhotosRemoved(request.photoIds)
                }
            }
            is ConfirmRequest.RemoveOne -> {
                val id = _editorProjectId.value ?: return
                launchAction(R.string.ui_remove_failed, long = true) {
                    importer.removePhotos(id, listOf(request.photoId))
                    afterPhotosRemoved(listOf(request.photoId))
                }
            }
            is ConfirmRequest.ClearPhotos -> {
                val id = _editorProjectId.value ?: return
                launchAction(R.string.ui_clear_photos_failed, long = true) {
                    importer.clearPhotos(id)
                    selectionMode.value = false
                    selectedIds.value = emptySet()
                    photoActionTargetId.value = null
                    settingsOverride.value = null
                    gestureBase = null
                }
            }
            is ConfirmRequest.DeleteProject -> {
                viewModelScope.launch {
                    try {
                        repo.deleteProject(request.projectId)
                    } catch (c: CancellationException) {
                        throw c
                    } catch (t: Throwable) {
                        messages.trySend(UiMessage(R.string.ui_delete_failed, long = true))
                    }
                }
            }
            ConfirmRequest.ClearAll -> clearAllLocalData()
        }
    }

    private fun afterPhotosRemoved(ids: List<String>) {
        selectedIds.value = selectedIds.value - ids.toSet()
        photoActionTargetId.value = photoActionTargetId.value?.takeIf { it !in ids }
        if (selectedIds.value.isEmpty() && selectionMode.value) {
            // Keep the user in selection mode for further picks, but nothing is selected.
        }
    }

    private fun clearAllLocalData() {
        viewModelScope.launch {
            try {
                if (_editorProjectId.value != null) leaveEditor()
                pendingMainPick = null
                pendingDocumentRequest.value = null
                pickerRequest.value = null
                repo.deleteAllLocalData()
                runCatching { container.settings.clear() }
                runCatching { container.previewTiles.clear() }
                runCatching { ImageLoaderFactory.clearCaches(getApplication()) }
                if (importer.state.value is ImportState.Finished) runCatching { importer.clearTerminalState() }
                selectionMode.value = false
                selectedIds.value = emptySet()
                messages.trySend(UiMessage(R.string.ui_clear_data_done))
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_clear_failed, long = true))
            }
        }
    }

    // ------------------------------------------------------------------ main photo / retry

    fun setMainPhoto(photoId: String) {
        val id = _editorProjectId.value ?: return
        val photo = photos.value.firstOrNull { it.id == photoId } ?: return
        if (photo.state != PhotoState.READY) {
            messages.trySend(UiMessage(R.string.ui_set_main_failed, long = true))
            return
        }
        if (importer.state.value is ImportState.Running) {
            messages.trySend(UiMessage(R.string.ui_photo_busy, long = true))
            return
        }
        viewModelScope.launch {
            try {
                val ok = repo.setMainPhoto(id, photoId)
                pendingMainPick = null
                photoActionTargetId.value = null
                settingsOverride.value = null
                gestureBase = null
                if (ok) {
                    messages.trySend(UiMessage(R.string.ui_set_main_success))
                } else {
                    messages.trySend(UiMessage(R.string.ui_set_main_failed, long = true))
                }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_main_failed, long = true))
            }
        }
    }

    fun retryUnavailable(photoId: String) {
        val id = _editorProjectId.value ?: return
        viewModelScope.launch {
            try {
                val ok = importer.retryUnavailable(id, photoId)
                photoActionTargetId.value = null
                messages.trySend(
                    if (ok) UiMessage(R.string.ui_retry_unavailable_success) else UiMessage(R.string.ui_retry_unavailable_failed, long = true)
                )
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(R.string.ui_main_failed, long = true))
            }
        }
    }

    // ------------------------------------------------------------------ parameter edits

    private fun currentSettings(): ProjectSettings? = settings.value

    private fun refreshHistoryFlags() {
        canUndo.value = history.canUndo
        canRedo.value = history.canRedo
    }

    private fun failSettings(id: String) {
        if (_editorProjectId.value == id) {
            settingsOverride.value = null
            gestureBase = null
            history.clear()
            refreshHistoryFlags()
        }
        messages.trySend(UiMessage(R.string.ui_settings_failed, long = true))
    }

    private fun pushSettings(transform: (ProjectSettings) -> ProjectSettings) {
        val id = _editorProjectId.value ?: return
        val base = settings.value ?: return
        val next = transform(base)
        if (next == base) return
        settingsOverride.value = next
        history.record(base, next)
        refreshHistoryFlags()
        viewModelScope.launch {
            try {
                repo.updateSettings(id) { current -> transform(current) }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                failSettings(id)
            }
        }
    }

    /** Starts a continuous gesture (slider / drag); edits until [endSettingsGesture] form one undo step. */
    fun beginSettingsGesture() {
        if (gestureBase == null) gestureBase = settings.value
    }

    /** Persists an intermediate gesture value without creating an undo step. */
    fun updateSettingsLive(transform: (ProjectSettings) -> ProjectSettings) {
        val id = _editorProjectId.value ?: return
        val base = settings.value ?: return
        val next = transform(base)
        if (next == base) return
        settingsOverride.value = next
        viewModelScope.launch {
            try {
                repo.updateSettings(id) { current -> transform(current) }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                failSettings(id)
            }
        }
    }

    /** Finishes a continuous gesture and pushes a single history entry if anything changed. */
    fun endSettingsGesture() {
        val base = gestureBase ?: return
        gestureBase = null
        val final = settings.value ?: return
        if (history.record(base, final)) refreshHistoryFlags()
    }

    fun setFrame(frame: FrameRatio) = pushSettings { it.copy(frame = frame) }

    fun setDensity(density: Density) = pushSettings { it.copy(density = density) }

    fun setWallSpacing(spacing: WallSpacing) = pushSettings { it.copy(wallSpacing = spacing) }

    fun setWallBackground(background: BackgroundPreset) = pushSettings { it.copy(wallBackground = background) }

    fun setFocal(x: Float, y: Float) = pushSettings { it.copy(mainFocalX = x.coerceIn(0f, 1f), mainFocalY = y.coerceIn(0f, 1f)) }

    fun resetFocal() = pushSettings { it.copy(mainFocalX = 0.5f, mainFocalY = 0.5f) }

    fun setShuffleEnabled(enabled: Boolean) {
        val base = settings.value ?: return
        val currentlyEnabled = base.wallShuffleSeed != null
        if (enabled == currentlyEnabled) return
        if (enabled) {
            pushSettings { it.copy(wallShuffleSeed = freshSeed(previous = null)) }
        } else {
            pushSettings { it.copy(wallShuffleSeed = null) }
        }
    }

    fun reshuffle() {
        val base = settings.value ?: return
        if (base.wallShuffleSeed == null) return
        pushSettings { it.copy(wallShuffleSeed = freshSeed(previous = it.wallShuffleSeed)) }
    }

    private fun freshSeed(previous: Long?): Long {
        var seed: Long
        do {
            seed = Random.nextLong(1L, Long.MAX_VALUE)
        } while (seed == previous)
        return seed
    }

    fun undo() {
        val id = _editorProjectId.value ?: return
        val current = settings.value ?: return
        val target = history.undo(current) ?: return
        applyHistoryTarget(id, current, target)
    }

    fun redo() {
        val id = _editorProjectId.value ?: return
        val current = settings.value ?: return
        val target = history.redo(current) ?: return
        applyHistoryTarget(id, current, target)
    }

    private fun applyHistoryTarget(id: String, current: ProjectSettings, target: ProjectSettings) {
        refreshHistoryFlags()
        val applied = target.copy(mosaicMainPhotoId = current.mosaicMainPhotoId)
        if (applied == current) return
        gestureBase = null
        settingsOverride.value = applied
        viewModelScope.launch {
            try {
                repo.updateSettings(id) { latest -> applied.copy(mosaicMainPhotoId = latest.mosaicMainPhotoId) }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                failSettings(id)
            }
        }
    }

    // ------------------------------------------------------------------ generation

    fun generateNow() {
        runCatching { generation.requestNow() }
    }

    fun cancelGeneration() {
        runCatching { generation.cancelGeneration() }
    }

    // ------------------------------------------------------------------ export

    private fun optionsForCurrentFrame(): List<com.faketoys.photomosaic.ui.state.TierOption> =
        tierOptions(deviceProfile, settings.value?.frame ?: FrameRatio.SQUARE, appSettings.value.lastExportTier)

    private fun currentResolutionOptions(): List<ExportResolutionOption> {
        val current = exportResolutionOptions.value
        if (current.isNotEmpty()) return current
        return buildExportResolutionOptions(deviceProfile, deviceTotalMemBytes, settings.value?.frame ?: FrameRatio.SQUARE)
    }

    /** Mirrors the exact long-edge selection into the legacy tier flow so old callers keep highlighting a row. */
    private fun syncLegacyTier(longEdge: Int?) {
        if (longEdge == null) {
            selectedTier.value = null
            return
        }
        val bucket = ExportOptionsPolicy.tierForLongEdge(longEdge)
        selectedTier.value = optionsForCurrentFrame().firstOrNull { it.tier == bucket }?.tier
    }

    private fun currentExportOptions(): ExportOptions {
        val edge = selectedLongEdge.value?.takeIf { selected -> currentResolutionOptions().any { it.longEdge == selected } }
            ?: initialSelectedLongEdge(currentResolutionOptions())
        return ExportOptions(
            format = exportFormat.value,
            jpegQuality = exportJpegQuality.value,
            longEdge = edge,
        )
    }

    fun openExportSheet() {
        val presets = currentResolutionOptions()
        if (selectedLongEdge.value == null || presets.none { it.longEdge == selectedLongEdge.value }) {
            val initialEdge = initialSelectedLongEdge(presets)
            selectedLongEdge.value = initialEdge
            syncLegacyTier(initialEdge)
        }
        val legacyOptions = optionsForCurrentFrame()
        if (legacyOptions.none { it.tier == selectedTier.value }) {
            selectedTier.value = initialSelectedTier(legacyOptions)
        }
        exportSheetVisible.value = true
    }

    fun dismissExportSheet() {
        exportSheetVisible.value = false
        val state = exportState.value
        if (state !is ExportState.Idle && state !is ExportState.Running) {
            runCatching { exporter.acknowledgeTerminal() }
        }
    }

    fun selectExportTier(tier: ExportTier) {
        if (exportState.value is ExportState.Running) return
        if (optionsForCurrentFrame().any { it.tier == tier }) {
            selectedTier.value = tier
            val presets = currentResolutionOptions()
            val mapped = presets.firstOrNull { it.longEdge == tier.longEdge }
                ?: presets.firstOrNull { it.longEdge <= tier.longEdge }
                ?: presets.lastOrNull()
            if (mapped != null) selectedLongEdge.value = mapped.longEdge
        }
    }

    fun selectExportLongEdge(longEdge: Int) {
        if (exportState.value is ExportState.Running) return
        if (currentResolutionOptions().any { it.longEdge == longEdge }) {
            selectedLongEdge.value = longEdge
            syncLegacyTier(longEdge)
        }
    }

    fun selectExportFormat(format: ExportImageFormat) {
        if (exportState.value is ExportState.Running) return
        exportFormat.value = format
    }

    fun selectExportJpegQuality(quality: Int) {
        if (exportState.value is ExportState.Running) return
        if (ExportOptionsPolicy.isValidJpegQuality(quality)) exportJpegQuality.value = quality
    }

    private fun launchExport(
        plan: RenderPlan,
        tier: ExportTier,
        target: ExportTarget,
        kind: ExportTargetKind,
        options: ExportOptions,
    ): Boolean {
        val state = exportState.value
        if (state !is ExportState.Idle && state !is ExportState.Running) runCatching { exporter.acknowledgeTerminal() }
        val ok = try {
            exporter.startExport(ExportRequest(plan.projectId, plan, tier, options), target)
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            false
        }
        if (ok) {
            lastExportTierUsed = tier
            lastExportOptionsUsed = options
            lastExportKind.value = kind
            viewModelScope.launch { runCatching { container.settings.setLastExportTier(tier) } }
        }
        return ok
    }

    fun startGalleryExport() {
        val id = _editorProjectId.value ?: return
        if (exportState.value is ExportState.Running) {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
            return
        }
        val plan = generation.state.value.exportablePlan(id) ?: run {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
            return
        }
        val options = currentExportOptions()
        val tier = options.longEdge?.let { ExportOptionsPolicy.tierForLongEdge(it) }
            ?: selectedTier.value
            ?: initialSelectedTier(optionsForCurrentFrame())
            ?: return
        if (!launchExport(plan, tier, ExportTarget.Gallery, ExportTargetKind.GALLERY, options)) {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
        }
    }

    fun requestDocumentExport() {
        val id = _editorProjectId.value ?: return
        if (exportState.value is ExportState.Running) {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
            return
        }
        val plan = generation.state.value.exportablePlan(id) ?: run {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
            return
        }
        val options = currentExportOptions()
        val tier = options.longEdge?.let { ExportOptionsPolicy.tierForLongEdge(it) }
            ?: selectedTier.value
            ?: initialSelectedTier(optionsForCurrentFrame())
            ?: return
        pendingDocumentRequest.value = PendingDocument(
            plan.projectId,
            plan,
            tier,
            suggestExportFileName(format = options.format),
            options,
        )
    }

    fun onDocumentPickerResult(uriString: String?) {
        val pending = pendingDocumentRequest.value ?: return
        pendingDocumentRequest.value = null
        if (uriString == null) {
            messages.trySend(UiMessage(R.string.ui_document_picker_cancelled))
            return
        }
        if (!launchExport(pending.plan, pending.tier, ExportTarget.Document(uriString), ExportTargetKind.DOCUMENT, pending.options)) {
            messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
        }
    }

    fun cancelExport() {
        runCatching { exporter.cancelExport() }
    }

    fun acknowledgeExport() {
        runCatching { exporter.acknowledgeTerminal() }
    }

    fun dismissInterruptedExport() {
        if (exportState.value is ExportState.Interrupted) runCatching { exporter.acknowledgeTerminal() }
    }

    /** Retry the last failed export, or export once more after a success. */
    fun retryLastExport() {
        val id = _editorProjectId.value ?: return
        val plan = generation.state.value.exportablePlan(id)
        val tier = lastExportTierUsed
        val options = lastExportOptionsUsed
        if (plan == null || tier == null || options == null) {
            messages.trySend(UiMessage(R.string.ui_export_retry_plan_changed, long = true))
            return
        }
        val kind = lastExportKind.value ?: ExportTargetKind.GALLERY
        when (kind) {
            ExportTargetKind.GALLERY -> {
                if (!launchExport(plan, tier, ExportTarget.Gallery, ExportTargetKind.GALLERY, options)) {
                    messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
                }
            }
            ExportTargetKind.DOCUMENT -> {
                if (exportState.value is ExportState.Running) {
                    messages.trySend(UiMessage(R.string.ui_export_start_failed, long = true))
                    return
                }
                pendingDocumentRequest.value = PendingDocument(
                    plan.projectId,
                    plan,
                    tier,
                    suggestExportFileName(format = options.format),
                    options,
                )
            }
        }
    }

    fun notifyShareUnavailable() {
        messages.trySend(UiMessage(R.string.ui_share_unavailable, long = true))
    }

    /**
     * Local Coil model for a photo's working copy (never the original content URI, never the network).
     * Returns null when the id is empty or the path cannot be resolved so callers can show a placeholder.
     */
    /** Local preview-tile provider used by the plan canvas (tiles come only from working copies). */
    val previewTiles: com.faketoys.photomosaic.contract.PreviewTileProvider
        get() = container.previewTiles

    fun workingCopyModel(projectId: String, photoId: String?): Any? {
        if (photoId.isNullOrEmpty()) return null
        return runCatching { container.workingCopies.fileFor(projectId, photoId).toOkioPath() }.getOrNull()
    }

    // ------------------------------------------------------------------ helpers

    private fun launchAction(errorRes: Int, long: Boolean = false, block: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                block()
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                messages.trySend(UiMessage(errorRes, long = long))
            }
        }
    }

    override fun onCleared() {
        runCatching { generation.close() }
        super.onCleared()
    }

    companion object {
        fun factory(container: AppContainer): ViewModelProvider.Factory = viewModelFactory {
            initializer {
                val application = this[ViewModelProvider.AndroidViewModelFactory.APPLICATION_KEY] as Application
                PhotoMosaicViewModel(application, container)
            }
        }

    }
}
