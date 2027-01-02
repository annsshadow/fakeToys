package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.AppSettings
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.ThemeMode

/** Pure DataStore value mapping with defaults for missing or unknown enum names. */
internal object SettingsCodec {
    fun decode(
        onboardingSeen: Boolean?,
        themeModeName: String?,
        lastExportTierName: String?,
    ): AppSettings {
        val theme = parseEnumName<ThemeMode>(themeModeName) ?: ThemeMode.SYSTEM
        val tier = parseEnumName<ExportTier>(lastExportTierName)
        return AppSettings(
            onboardingSeen = onboardingSeen ?: false,
            themeMode = theme,
            lastExportTier = tier,
        )
    }

    inline fun <reified T : Enum<T>> parseEnumName(name: String?): T? {
        if (name == null) return null
        return enumValues<T>().firstOrNull { it.name == name }
    }
}
