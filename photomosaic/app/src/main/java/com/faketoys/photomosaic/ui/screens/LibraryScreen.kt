package com.faketoys.photomosaic.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.ThemeMode
import com.faketoys.photomosaic.ui.components.AppDialog
import com.faketoys.photomosaic.ui.components.AppBrandFooter
import com.faketoys.photomosaic.ui.components.ExportStatusBanner
import com.faketoys.photomosaic.ui.components.HintText
import com.faketoys.photomosaic.ui.components.NoticeBanner
import com.faketoys.photomosaic.ui.state.NameError
import com.faketoys.photomosaic.ui.state.projectNameError
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Local project library: cover cards, create / rename / delete, appearance, privacy, clear-all and the
 * global export progress banner.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryScreen(
    projects: List<ProjectSummary>,
    loading: Boolean,
    appSettings: AppSettings,
    exportState: ExportState,
    coverModel: (projectId: String, photoId: String) -> Any?,
    onOpenProject: (String) -> Unit,
    onCreateProject: () -> Unit,
    onRenameProject: (projectId: String, name: String) -> Unit,
    onDeleteProject: (ProjectSummary) -> Unit,
    onClearAllData: () -> Unit,
    onSetTheme: (ThemeMode) -> Unit,
    onCancelExport: () -> Unit,
) {
    var showAppearance by rememberSaveable { mutableStateOf(false) }
    var showPrivacy by rememberSaveable { mutableStateOf(false) }
    var showAbout by rememberSaveable { mutableStateOf(false) }
    var renameTarget by remember { mutableStateOf<ProjectSummary?>(null) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    TextButton(
                        onClick = { showAbout = true },
                        contentPadding = PaddingValues(0.dp),
                    ) {
                        Text(stringResource(R.string.ui_library_title), fontWeight = FontWeight.SemiBold)
                    }
                },
                actions = {
                    TextButton(onClick = { showAppearance = true }) { Text(stringResource(R.string.ui_appearance)) }
                    TextButton(onClick = { showPrivacy = true }) { Text(stringResource(R.string.ui_privacy)) }
                },
            )
        },
        bottomBar = { AppBrandFooter() },
        floatingActionButton = {
            if (!loading && projects.isNotEmpty()) {
                ExtendedFloatingActionButton(onClick = onCreateProject) {
                    Text(stringResource(R.string.ui_new_project), fontWeight = FontWeight.SemiBold)
                }
            }
        },
    ) { padding ->
        Box(modifier = Modifier.fillMaxSize().padding(padding)) {
            when {
                loading -> LoadingState()
                projects.isEmpty() -> EmptyLibraryState(onCreateProject = onCreateProject)
                else -> ProjectList(
                    projects = projects,
                    exportState = exportState,
                    coverModel = coverModel,
                    onOpenProject = onOpenProject,
                    onRename = { renameTarget = it },
                    onDeleteProject = onDeleteProject,
                    onClearAllData = onClearAllData,
                    onCancelExport = onCancelExport,
                )
            }
        }
    }

    if (showAppearance) {
        AppearanceDialog(
            current = appSettings.themeMode,
            onSelect = onSetTheme,
            onDismiss = { showAppearance = false },
        )
    }
    if (showPrivacy) {
        AppDialog(
            onDismissRequest = { showPrivacy = false },
            title = stringResource(R.string.ui_privacy_title),
            confirmText = stringResource(R.string.ui_close),
            onConfirm = { showPrivacy = false },
        ) {
            Text(
                text = stringResource(R.string.ui_privacy_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
        }
    }
    if (showAbout) {
        AppDialog(
            onDismissRequest = { showAbout = false },
            title = stringResource(R.string.ui_about_title),
            confirmText = stringResource(R.string.ui_close),
            onConfirm = { showAbout = false },
        ) {
            Text(
                text = stringResource(R.string.ui_about_body),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            Spacer(Modifier.height(12.dp))
            HintText(stringResource(R.string.ui_brand_footer, stringResource(R.string.app_version)))
        }
    }
    renameTarget?.let { target ->
        RenameDialog(
            target = target,
            onDismiss = { renameTarget = null },
            onConfirm = { newName ->
                onRenameProject(target.project.id, newName)
                renameTarget = null
            },
        )
    }
}

@Composable
private fun LoadingState() {
    Column(
        modifier = Modifier.fillMaxSize(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CircularProgressIndicator()
        Spacer(Modifier.height(14.dp))
        Text(
            text = stringResource(R.string.ui_library_loading),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun EmptyLibraryState(onCreateProject: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 28.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(
            text = stringResource(R.string.ui_library_empty_title),
            style = MaterialTheme.typography.headlineSmall,
            fontWeight = FontWeight.SemiBold,
            color = MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = stringResource(R.string.ui_library_empty_body),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(22.dp))
        Button(
            onClick = onCreateProject,
            modifier = Modifier.heightIn(min = 48.dp),
        ) { Text(stringResource(R.string.ui_new_project)) }
    }
}

@Composable
private fun ProjectList(
    projects: List<ProjectSummary>,
    exportState: ExportState,
    coverModel: (projectId: String, photoId: String) -> Any?,
    onOpenProject: (String) -> Unit,
    onRename: (ProjectSummary) -> Unit,
    onDeleteProject: (ProjectSummary) -> Unit,
    onClearAllData: () -> Unit,
    onCancelExport: () -> Unit,
) {
    val running = exportState as? ExportState.Running
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(key = "export-banner") {
            val runningName = running?.let { r -> projects.firstOrNull { it.project.id == r.projectId }?.project?.name }
            val bannerProjectName = if (running != null) runningName else null
            val terminalForKnownProject = when (exportState) {
                is ExportState.Succeeded -> projects.any { it.project.id == exportState.result.projectId }
                is ExportState.Failed -> projects.any { it.project.id == exportState.projectId }
                is ExportState.Cancelled -> projects.any { it.project.id == exportState.projectId }
                else -> false
            }
            if (running != null || terminalForKnownProject) {
                ExportStatusBanner(
                    exportState = exportState,
                    projectName = bannerProjectName,
                    onCancel = if (running != null) onCancelExport else null,
                    onOpenProgress = if (running != null) ({ onOpenProject(running.projectId) }) else null,
                )
            }
        }
        item(key = "header") {
            Text(
                text = stringResource(R.string.ui_library_projects_header, projects.size),
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
        items(items = projects, key = { it.project.id }) { summary ->
            ProjectCard(
                summary = summary,
                coverModel = coverModel,
                onOpen = { onOpenProject(summary.project.id) },
                onRename = { onRename(summary) },
                onDelete = { onDeleteProject(summary) },
            )
        }
        item(key = "clear-all") {
            Column(modifier = Modifier.fillMaxWidth().padding(top = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                TextButton(
                    onClick = onClearAllData,
                    enabled = running == null,
                    modifier = Modifier.heightIn(min = 48.dp),
                ) {
                    Text(stringResource(R.string.ui_clear_all_data), color = MaterialTheme.colorScheme.error)
                }
            }
        }
    }
}

@Composable
private fun ProjectCard(
    summary: ProjectSummary,
    coverModel: (projectId: String, photoId: String) -> Any?,
    onOpen: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
) {
    val project = summary.project
    val coverId = summary.coverPhotoId
    var coverFailed by remember(project.id, coverId) { mutableStateOf(false) }
    val model = remember(project.id, coverId) { coverId?.let { coverModel(project.id, it) } }
    OutlinedCard(onClick = onOpen, modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(18.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(168.dp)
                .background(MaterialTheme.colorScheme.surfaceVariant),
        ) {
            if (coverId == null || model == null || coverFailed) {
                Text(
                    text = stringResource(R.string.ui_project_no_cover),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.align(Alignment.Center),
                )
            } else {
                AsyncImage(
                    model = model,
                    contentDescription = stringResource(R.string.ui_project_cover_desc),
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                    onError = { coverFailed = true },
                )
            }
            Surface(
                color = MaterialTheme.colorScheme.primaryContainer,
                contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                shape = RoundedCornerShape(8.dp),
                modifier = Modifier.align(Alignment.BottomStart).padding(10.dp),
            ) {
                Text(
                    text = stringResource(if (project.mode == com.faketoys.photomosaic.contract.ProjectMode.MOSAIC) R.string.ui_mode_mosaic else R.string.ui_mode_wall),
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                )
            }
        }
        Column(modifier = Modifier.fillMaxWidth().padding(start = 14.dp, end = 8.dp, top = 10.dp, bottom = 6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = project.name,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onRename, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.ui_rename_title))
                }
            }
            Text(
                text = stringResource(R.string.ui_project_photo_counts, summary.acceptedCount, summary.validCount),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            Text(
                text = stringResource(R.string.ui_project_updated_at, formatUpdatedAt(project.updatedAtMillis)),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(
                    onClick = onDelete,
                    modifier = Modifier.heightIn(min = 48.dp),
                ) { Text(stringResource(R.string.ui_delete), color = MaterialTheme.colorScheme.error) }
            }
        }
    }
}

private fun formatUpdatedAt(millis: Long): String =
    SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(Date(millis))

@Composable
private fun RenameDialog(
    target: ProjectSummary,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var text by rememberSaveable(target.project.id) { mutableStateOf(target.project.name) }
    val error = projectNameError(text)
    val errorText = when (error) {
        NameError.EMPTY -> stringResource(R.string.ui_rename_empty_error)
        NameError.TOO_LONG -> stringResource(R.string.ui_rename_too_long)
        null -> null
    }
    AppDialog(
        onDismissRequest = onDismiss,
        title = stringResource(R.string.ui_rename_title),
        confirmText = stringResource(R.string.ui_rename_confirm),
        confirmEnabled = error == null && text.trim() != target.project.name,
        onConfirm = { if (error == null) onConfirm(text.trim()) },
        dismissText = stringResource(R.string.ui_cancel),
        destructive = false,
    ) {
        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            singleLine = true,
            label = { Text(stringResource(R.string.ui_rename_hint)) },
            isError = error != null,
            supportingText = {
                if (errorText != null) Text(errorText)
                else Text("${text.trim().length} / 60")
            },
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun AppearanceDialog(
    current: ThemeMode,
    onSelect: (ThemeMode) -> Unit,
    onDismiss: () -> Unit,
) {
    val options = listOf(
        ThemeMode.SYSTEM to stringResource(R.string.ui_theme_system),
        ThemeMode.LIGHT to stringResource(R.string.ui_theme_light),
        ThemeMode.DARK to stringResource(R.string.ui_theme_dark),
    )
    AppDialog(
        onDismissRequest = onDismiss,
        title = stringResource(R.string.ui_appearance_title),
        confirmText = stringResource(R.string.ui_close),
        onConfirm = onDismiss,
    ) {
        Column(modifier = Modifier.fillMaxWidth().selectableGroup()) {
            for ((mode, label) in options) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(MaterialTheme.shapes.medium)
                        .selectable(selected = current == mode, role = Role.RadioButton, onClick = { onSelect(mode) }),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = current == mode, onClick = null)
                    Spacer(Modifier.width(8.dp))
                    Text(label, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurface)
                }
            }
        }
        Spacer(Modifier.height(4.dp))
        HintText(stringResource(R.string.ui_settings_saved_note))
    }
}
