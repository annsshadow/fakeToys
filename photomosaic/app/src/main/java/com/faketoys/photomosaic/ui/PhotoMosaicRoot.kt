package com.faketoys.photomosaic.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.di.AppContainer
import com.faketoys.photomosaic.ui.components.AppDialog
import com.faketoys.photomosaic.ui.components.ConfirmHost
import com.faketoys.photomosaic.ui.components.WelcomeDialog
import com.faketoys.photomosaic.ui.image.ImageLoaderFactory
import com.faketoys.photomosaic.ui.screens.EditorScreen
import com.faketoys.photomosaic.ui.screens.LibraryScreen
import com.faketoys.photomosaic.ui.screens.NewProjectScreen
import com.faketoys.photomosaic.ui.theme.PhotoMosaicTheme
import com.faketoys.photomosaic.ui.theme.rememberSystemDarkTheme
import com.faketoys.photomosaic.ui.theme.resolveDarkTheme
import kotlinx.coroutines.flow.receiveAsFlow

/**
 * Application root: owns the single [PhotoMosaicViewModel], theme, navigation between the library,
 * creation form and editor, system pickers, global dialogs and snackbar messages.
 */
@Composable
fun PhotoMosaicRoot(container: AppContainer) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val vm: PhotoMosaicViewModel = viewModel(factory = PhotoMosaicViewModel.factory(container))
    // Install the local-only Coil loader before any AsyncImage composes.
    remember(context) { runCatching { ImageLoaderFactory.install(context.applicationContext) } }

    val appSettings by vm.appSettings.collectAsStateWithLifecycle()
    val projects by vm.projects.collectAsStateWithLifecycle()
    val settingsLoaded by vm.settingsLoaded.collectAsStateWithLifecycle()
    val editorProjectId by vm.editorProjectId.collectAsStateWithLifecycle()
    val creating by vm.creating.collectAsStateWithLifecycle()
    val exportState by vm.exportState.collectAsStateWithLifecycle()
    val confirmRequest by vm.confirmRequest.collectAsStateWithLifecycle()
    val pickerRequest by vm.pickerRequest.collectAsStateWithLifecycle()
    val pendingDocument by vm.pendingDocumentRequest.collectAsStateWithLifecycle()
    val exportSheetVisible by vm.exportSheetVisible.collectAsStateWithLifecycle()

    var showNewProject by rememberSaveable { mutableStateOf(false) }
    val snackbarHost = remember { SnackbarHostState() }
    val darkTheme = resolveDarkTheme(appSettings.themeMode, rememberSystemDarkTheme())

    // Leaving the creation form once a project was created and opened.
    LaunchedEffect(editorProjectId) {
        if (editorProjectId != null) showNewProject = false
    }

    // One-shot UI messages -> snackbar.
    LaunchedEffect(vm) {
        vm.messages.receiveAsFlow().collect { msg ->
            val text = runCatching {
                if (msg.args.isEmpty()) resources.getString(msg.resId) else resources.getString(msg.resId, *msg.args.toTypedArray())
            }.getOrDefault("")
            if (text.isNotEmpty()) {
                snackbarHost.currentSnackbarData?.dismiss()
                snackbarHost.showSnackbar(
                    message = text,
                    withDismissAction = true,
                    duration = if (msg.long) SnackbarDuration.Long else SnackbarDuration.Short,
                )
            }
        }
    }

    // ---- system photo pickers ------------------------------------------------------------------
    val singleMainLauncher = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        vm.onSinglePickerResult(listOfNotNull(uri?.toString()))
    }
    val singleAddLauncher = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        vm.onMultiPickerResult(listOfNotNull(uri?.toString()))
    }
    val multiLimit = ((pickerRequest as? PickerRequest.MultiAdd)?.limit ?: 2).coerceAtLeast(2)
    val multiContract = remember(multiLimit) { ActivityResultContracts.PickMultipleVisualMedia(multiLimit) }
    val multiLauncher = rememberLauncherForActivityResult(multiContract) { uris ->
        vm.onMultiPickerResult(uris.map { it.toString() })
    }
    LaunchedEffect(pickerRequest) {
        when (val req = pickerRequest) {
            null -> Unit
            is PickerRequest.SingleMain -> {
                vm.onPickerLaunched()
                runCatching { singleMainLauncher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }
            }
            is PickerRequest.MultiAdd -> {
                val limit = req.limit
                vm.onPickerLaunched()
                runCatching {
                    if (limit <= 1) {
                        singleAddLauncher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                    } else {
                        multiLauncher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                    }
                }
            }
        }
    }

    // ---- document creation picker for "save to file" -------------------------------------------
    // The MIME type follows the pending request's chosen format (image/jpeg or image/png) so SAF creates a matching
    // .jpg/.png document; the suggested name already carries the same extension.
    val pendingDocumentMime = pendingDocument?.options?.format?.mimeType ?: ExportImageFormat.JPEG.mimeType
    val createDocumentContract = remember(pendingDocumentMime) { ActivityResultContracts.CreateDocument(pendingDocumentMime) }
    val createDocumentLauncher = rememberLauncherForActivityResult(createDocumentContract) { uri ->
        vm.onDocumentPickerResult(uri?.toString())
    }
    LaunchedEffect(pendingDocument) {
        val req = pendingDocument ?: return@LaunchedEffect
        val launched = runCatching { createDocumentLauncher.launch(req.suggestedName) }.isSuccess
        if (!launched) vm.onDocumentPickerResult(null)
    }

    // ---- system back ---------------------------------------------------------------------------
    BackHandler(enabled = editorProjectId != null && !exportSheetVisible) {
        vm.goBackToLibrary()
    }
    BackHandler(enabled = editorProjectId == null && showNewProject) {
        if (!creating) showNewProject = false
    }

    PhotoMosaicTheme(darkTheme = darkTheme) {
        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Box(modifier = Modifier.fillMaxSize()) {
                val target = editorProjectId
                when {
                    target != null -> EditorScreen(vm)
                    showNewProject -> NewProjectScreen(
                        creating = creating,
                        onBack = { if (!creating) showNewProject = false },
                        onCreate = { mode -> vm.createProject(mode) },
                    )
                    else -> LibraryScreen(
                        projects = projects,
                        loading = !settingsLoaded,
                        appSettings = appSettings,
                        exportState = exportState,
                        coverModel = { projectId, photoId -> vm.workingCopyModel(projectId, photoId) },
                        onOpenProject = { id -> vm.openProject(id) },
                        onCreateProject = { showNewProject = true },
                        onRenameProject = { id, name -> vm.renameProject(id, name) },
                        onDeleteProject = { summary -> vm.requestDeleteProject(summary) },
                        onClearAllData = { vm.requestClearAllData() },
                        onSetTheme = { mode -> vm.setThemeMode(mode) },
                        onCancelExport = { vm.cancelExport() },
                    )
                }
                SnackbarHost(
                    hostState = snackbarHost,
                    modifier = Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(12.dp),
                )
            }

            if (settingsLoaded && !appSettings.onboardingSeen) {
                WelcomeDialog(onDismiss = { vm.dismissWelcome() })
            }

            ConfirmHost(
                request = confirmRequest,
                onDismiss = { vm.dismissConfirm() },
                onConfirm = { vm.confirmPending() },
            )

            val interrupted = exportState as? ExportState.Interrupted
            if (interrupted != null) {
                AppDialog(
                    onDismissRequest = { vm.dismissInterruptedExport() },
                    title = stringResource(R.string.ui_export_interrupted_title),
                    confirmText = stringResource(R.string.ui_dismiss),
                    onConfirm = { vm.dismissInterruptedExport() },
                ) {
                    Text(
                        text = stringResource(R.string.ui_export_interrupted_body),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
    }
}
