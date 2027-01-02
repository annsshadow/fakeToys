package com.faketoys.photomosaic.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.core.handlers.ReplaceFileCorruptionHandler
import androidx.datastore.preferences.core.PreferenceDataStoreFactory
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStoreFile
import kotlinx.coroutines.CoroutineScope

internal const val SETTINGS_DATASTORE_NAME = "settings"

internal val ONBOARDING_SEEN_KEY = booleanPreferencesKey("onboarding_seen")
internal val THEME_MODE_KEY = stringPreferencesKey("theme_mode")
internal val LAST_EXPORT_TIER_KEY = stringPreferencesKey("last_export_tier")

/**
 * Process-wide single Preferences DataStore for file `settings`. The repository and
 * deleteAllLocalData share this instance so clearing settings also updates active collectors.
 */
internal object SettingsDataStore {
    @Volatile
    private var instance: DataStore<Preferences>? = null
    private val lock = Any()

    fun get(context: Context, appScope: CoroutineScope): DataStore<Preferences> {
        instance?.let { return it }
        synchronized(lock) {
            instance?.let { return it }
            val appContext = context.applicationContext
            val created = PreferenceDataStoreFactory.create(
                corruptionHandler = ReplaceFileCorruptionHandler { emptyPreferences() },
                scope = appScope,
                produceFile = { appContext.preferencesDataStoreFile(SETTINGS_DATASTORE_NAME) },
            )
            instance = created
            return created
        }
    }

    suspend fun clearIfInitialized(context: Context) {
        val store = synchronized(lock) { instance }
        if (store != null) {
            store.edit { preferences -> preferences.clear() }
            return
        }
        val file = context.applicationContext.preferencesDataStoreFile(SETTINGS_DATASTORE_NAME)
        runCatching { if (file.exists()) file.delete() }
    }
}
