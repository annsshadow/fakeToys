package com.faketoys.photomosaic.data

import android.content.Context
import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.SettingsRepository
import com.faketoys.photomosaic.contract.ThemeMode
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import java.io.IOException

/** DataStore Preferences implementation; stores only the three contract settings keys. */
class PreferencesSettingsRepository(
    context: Context,
    appScope: CoroutineScope,
) : SettingsRepository {
    private val dataStore = SettingsDataStore.get(context, appScope)

    override val settings: Flow<AppSettings> = dataStore.data
        .catch { error ->
            if (error is IOException) emit(emptyPreferences()) else throw error
        }
        .map { preferences ->
            SettingsCodec.decode(
                onboardingSeen = preferences[ONBOARDING_SEEN_KEY],
                themeModeName = preferences[THEME_MODE_KEY],
                lastExportTierName = preferences[LAST_EXPORT_TIER_KEY],
            )
        }

    override suspend fun setOnboardingSeen(seen: Boolean) {
        dataStore.edit { preferences -> preferences[ONBOARDING_SEEN_KEY] = seen }
    }

    override suspend fun setThemeMode(mode: ThemeMode) {
        dataStore.edit { preferences -> preferences[THEME_MODE_KEY] = mode.name }
    }

    override suspend fun setLastExportTier(tier: ExportTier) {
        dataStore.edit { preferences -> preferences[LAST_EXPORT_TIER_KEY] = tier.name }
    }

    override suspend fun clear() {
        dataStore.edit { preferences -> preferences.clear() }
    }
}
