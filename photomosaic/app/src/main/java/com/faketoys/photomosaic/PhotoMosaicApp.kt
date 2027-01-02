package com.faketoys.photomosaic

import android.app.Application
import com.faketoys.photomosaic.di.AppContainer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

class PhotoMosaicApp : Application() {
    lateinit var container: AppContainer
        private set

    private val appScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
        // Placeholder importer returns immediately; t6 implements crash-safe startup recovery.
        appScope.launch { container.importer.recoverOnStartup() }
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (::container.isInitialized) {
            container.previewTiles.trim(level)
        }
    }
}
