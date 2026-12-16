package id.banksal.player.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/**
 * Token warna BANKSAL sesuai desain Hi-Fi Dark & Retro Sage (theme.slint).
 */
@Immutable
data class BanksalColors(
    val isDark: Boolean,
    val canvas: Color,
    val surface: Color,
    val glassStrong: Color,
    val floatingGlass: Color,
    val lowest: Color,
    val low: Color,
    val base: Color,
    val high: Color,
    val highest: Color,
    val ink: Color,
    val soft: Color,
    val placeholder: Color,
    val accent: Color,
    val primary: Color,
    val onPrimary: Color,
    val accentSoft: Color,
    val accentBorder: Color,
    val vault: Color,
    val vaultSoft: Color,
    val vaultBorder: Color,
    val hiResBitPerfectBg: Color,
    val hiResBitPerfectInk: Color,
    val border: Color,
    val borderSolid: Color,
    val error: Color,
    val errorBg: Color,
    val onError: Color,
)

val HiFiDarkColors = BanksalColors(
    isDark = true,
    canvas = Color(0xFF0C0C0E),
    surface = Color(0xFF131317),
    glassStrong = Color(0xDB16151B),
    floatingGlass = Color(0xD916161C),
    lowest = Color(0xFF0F0F13),
    low = Color(0xFF15151A),
    base = Color(0xFF1B1A20),
    high = Color(0xFF23222A),
    highest = Color(0xFF2D2B35),
    ink = Color(0xFFF6F1EA),
    soft = Color(0xFFA9A196),
    placeholder = Color(0xFF7A736A),
    accent = Color(0xFFE0A75E),
    primary = Color(0xFFD89B4D),
    onPrimary = Color(0xFF141009),
    accentSoft = Color(0x28E0A75E),
    accentBorder = Color(0x73E0A75E),
    vault = Color(0xFF7CD4B7),
    vaultSoft = Color(0x247CD4B7),
    vaultBorder = Color(0x527CD4B7),
    hiResBitPerfectBg = Color(0xFF262E1E),
    hiResBitPerfectInk = Color(0xFFB7EE80),
    border = Color(0x18FFF5E8),
    borderSolid = Color(0xFF2A2831),
    error = Color(0xFFF87171),
    errorBg = Color(0xFF4B151E),
    onError = Color(0xFFFEE2E2),
)

val RetroSageColors = BanksalColors(
    isDark = false,
    canvas = Color(0xFFD7E0DC),
    surface = Color(0xFFDFE7E3),
    glassStrong = Color(0xE0E2E9E6),
    floatingGlass = Color(0xDDE4ECE9),
    lowest = Color(0xFFCDD7D2),
    low = Color(0xFFD9E2DE),
    base = Color(0xFFE2E9E6),
    high = Color(0xFFEBF1EE),
    highest = Color(0xFFF4F8F6),
    ink = Color(0xFF242A28),
    soft = Color(0xFF4F5A56),
    placeholder = Color(0xFF67736E),
    accent = Color(0xFFA16622),
    primary = Color(0xFF9A5F1D),
    onPrimary = Color(0xFFFCFAF6),
    accentSoft = Color(0x24A16622),
    accentBorder = Color(0x6BA16622),
    vault = Color(0xFF1D7A5E),
    vaultSoft = Color(0x241D7A5E),
    vaultBorder = Color(0x4D1D7A5E),
    hiResBitPerfectBg = Color(0xFF213122),
    hiResBitPerfectInk = Color(0xFFA3E66E),
    border = Color(0x1C242A28),
    borderSolid = Color(0xFFBCC8C2),
    error = Color(0xFFB93848),
    errorBg = Color(0xFFF1CFD4),
    onError = Color(0xFF6C1622),
)

val LocalBanksalColors = staticCompositionLocalOf { HiFiDarkColors }

object BanksalTheme {
    val colors: BanksalColors
        @Composable get() = LocalBanksalColors.current
    val strings: BanksalStrings
        @Composable get() = LocalBanksalStrings.current
}

@Composable
fun BanksalPlayerTheme(
    themeMode: String,
    languageMode: String = "system",
    content: @Composable () -> Unit,
) {
    val useDark = when (themeMode) {
        "dark" -> true
        "light" -> false
        else -> isSystemInDarkTheme()
    }
    val palette = if (useDark) HiFiDarkColors else RetroSageColors
    val m3Scheme = if (useDark) {
        darkColorScheme(
            primary = palette.primary,
            onPrimary = palette.onPrimary,
            secondary = palette.vault,
            background = palette.canvas,
            onBackground = palette.ink,
            surface = palette.surface,
            onSurface = palette.ink,
            surfaceVariant = palette.base,
            onSurfaceVariant = palette.soft,
            outline = palette.borderSolid,
            error = palette.error,
            onError = palette.onError,
        )
    } else {
        lightColorScheme(
            primary = palette.primary,
            onPrimary = palette.onPrimary,
            secondary = palette.vault,
            background = palette.canvas,
            onBackground = palette.ink,
            surface = palette.surface,
            onSurface = palette.ink,
            surfaceVariant = palette.base,
            onSurfaceVariant = palette.soft,
            outline = palette.borderSolid,
            error = palette.error,
            onError = palette.onError,
        )
    }

    val strings = resolveBanksalStrings(languageMode)
    CompositionLocalProvider(
        LocalBanksalColors provides palette,
        LocalBanksalStrings provides strings,
    ) {
        MaterialTheme(
            colorScheme = m3Scheme,
            typography = Typography(),
            content = content,
        )
    }
}
