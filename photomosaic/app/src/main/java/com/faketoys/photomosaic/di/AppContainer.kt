package com.faketoys.photomosaic.di

import android.content.Context
import com.faketoys.photomosaic.contract.DeviceProfileProvider
import com.faketoys.photomosaic.contract.ExportCoordinator
import com.faketoys.photomosaic.contract.GenerationCoordinator
import com.faketoys.photomosaic.contract.ImportCoordinator
import com.faketoys.photomosaic.contract.PreviewTileProvider
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.SettingsRepository
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.data.DefaultImportCoordinator
import com.faketoys.photomosaic.data.FileWorkingCopyStore
import com.faketoys.photomosaic.data.PreferencesSettingsRepository
import com.faketoys.photomosaic.data.RoomProjectRepository
import com.faketoys.photomosaic.export.DefaultExportCoordinator
import com.faketoys.photomosaic.media.DefaultPreviewTileProvider
import com.faketoys.photomosaic.platform.AndroidDeviceProfileProvider
import com.faketoys.photomosaic.render.DefaultGenerationCoordinator
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/**
 * Manual dependency container. Constructor and property signatures are frozen by the v1.0 contract;
 * t6/t7 replace the placeholder implementations behind these interfaces without changing wiring.
 */
class AppContainer(context: Context) {
    private val appContext: Context = context.applicationContext
    private val appScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    val deviceProfile: DeviceProfileProvider = AndroidDeviceProfileProvider(appContext)
    val workingCopies: WorkingCopyStore = FileWorkingCopyStore(appContext)
    val settings: SettingsRepository = PreferencesSettingsRepository(appContext, appScope)
    val projects: ProjectRepository = RoomProjectRepository(appContext, workingCopies, appScope)
    val importer: ImportCoordinator = DefaultImportCoordinator(appContext, projects, workingCopies, appScope)
    val generation: GenerationCoordinator = DefaultGenerationCoordinator(projects, workingCopies, appScope)
    val exporter: ExportCoordinator = DefaultExportCoordinator(appContext, projects, workingCopies, deviceProfile, appScope)
    val previewTiles: PreviewTileProvider = DefaultPreviewTileProvider(workingCopies, appScope)
}
