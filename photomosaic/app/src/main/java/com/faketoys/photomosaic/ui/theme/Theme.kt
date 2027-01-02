package com.faketoys.photomosaic.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.Shapes
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

private val LightColors = lightColorScheme(
    primary = Color(0xFF35685A),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFB8EEDB),
    onPrimaryContainer = Color(0xFF00201A),
    secondary = Color(0xFF4B635B),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFCDE8DE),
    onSecondaryContainer = Color(0xFF07201A),
    tertiary = Color(0xFF7A5A2E),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFFFDFB1),
    onTertiaryContainer = Color(0xFF2B1A00),
    background = Color(0xFFF7F8F5),
    onBackground = Color(0xFF191C1B),
    surface = Color(0xFFF7F8F5),
    onSurface = Color(0xFF191C1B),
    surfaceVariant = Color(0xFFDCE5E0),
    onSurfaceVariant = Color(0xFF404944),
    outline = Color(0xFF707974),
    outlineVariant = Color(0xFFC0C9C4),
    error = Color(0xFFBA1A1A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
    surfaceContainer = Color(0xFFECEFEA),
    surfaceContainerHigh = Color(0xFFE6E9E4),
    surfaceContainerHighest = Color(0xFFE0E3DF),
    surfaceContainerLow = Color(0xFFF1F3EE),
    surfaceContainerLowest = Color(0xFFFFFFFF),
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF9CD1BF),
    onPrimary = Color(0xFF00382C),
    primaryContainer = Color(0xFF1B5043),
    onPrimaryContainer = Color(0xFFB8EEDB),
    secondary = Color(0xFFB2CCC2),
    onSecondary = Color(0xFF1D352D),
    secondaryContainer = Color(0xFF344C44),
    onSecondaryContainer = Color(0xFFCDE8DE),
    tertiary = Color(0xFFEBC58D),
    onTertiary = Color(0xFF452B02),
    tertiaryContainer = Color(0xFF5F4114),
    onTertiaryContainer = Color(0xFFFFDFB1),
    background = Color(0xFF111412),
    onBackground = Color(0xFFE1E3DF),
    surface = Color(0xFF111412),
    onSurface = Color(0xFFE1E3DF),
    surfaceVariant = Color(0xFF404944),
    onSurfaceVariant = Color(0xFFC0C9C4),
    outline = Color(0xFF8A938E),
    outlineVariant = Color(0xFF404944),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A),
    onErrorContainer = Color(0xFFFFDAD6),
    surfaceContainer = Color(0xFF1B1F1D),
    surfaceContainerHigh = Color(0xFF252927),
    surfaceContainerHighest = Color(0xFF303432),
    surfaceContainerLow = Color(0xFF191C1B),
    surfaceContainerLowest = Color(0xFF0C0F0E),
)

/** Resolves the app theme mode against the system setting. Pure, so it can be tested. */
fun resolveDarkTheme(mode: com.faketoys.photomosaic.contract.ThemeMode, systemDark: Boolean): Boolean =
    when (mode) {
        com.faketoys.photomosaic.contract.ThemeMode.SYSTEM -> systemDark
        com.faketoys.photomosaic.contract.ThemeMode.LIGHT -> false
        com.faketoys.photomosaic.contract.ThemeMode.DARK -> true
    }

private val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(20.dp),
)

@Composable
fun PhotoMosaicTheme(
    darkTheme: Boolean,
    content: @Composable () -> Unit,
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        shapes = AppShapes,
        content = content,
    )
}

@Composable
fun rememberSystemDarkTheme(): Boolean = isSystemInDarkTheme()
