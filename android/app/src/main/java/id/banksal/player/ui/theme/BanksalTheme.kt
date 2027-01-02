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
 * Token warna BANKSAL: mendukung 2 tema (Dark / Light / Auto) × 5 skema warna audiophile.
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
) {
    // Calibrated 1:1 with Figcraft v2 Desktop matte Hi-Fi Dark & Retro Sage tokens:
    // Dark mode uses subtle warm specular rims and soft charcoal depth (never pitch-black holes),
    // while Light mode uses balanced sage cast shadows and crisp white top-left light catches.
    val neuRaiseShadow: Color
        get() = if (isDark) Color(0x8A000000) else Color(0x7A65776F)
    val neuRaiseHighlight: Color
        get() = if (isDark) Color(0x10FFF8EC) else Color(0xD8FFFFFF)
    val neuRecessShadow: Color
        get() = if (isDark) Color(0x99000000) else Color(0x8C5D7068)
    val neuRecessHighlight: Color
        get() = if (isDark) Color(0x0FFFF8EC) else Color(0xD2FFFFFF)
    val neuRim: Color
        get() = if (isDark) Color(0x16FFF8EC) else Color(0xD4FFFFFF)
    val neuInnerDark: Color
        get() = if (isDark) Color(0x47000000) else Color(0x365D7068)
}

@Immutable
data class UiStyleMeta(
    val id: String,
    val labelId: String,
    val labelEn: String,
    val descId: String,
    val descEn: String,
)

@Immutable
data class AppThemeMeta(
    val id: String,
    val labelId: String,
    val labelEn: String,
    val descId: String,
    val descEn: String,
    val lockedDarkMode: Boolean?,
)

val AvailableAppThemes = listOf(
    AppThemeMeta(
        id = "default",
        labelId = "Default",
        labelEn = "Default",
        descId = "Tata letak klasik BANKSAL dengan pilihan Style & warna penuh",
        descEn = "Classic BANKSAL layout with full Style & color scheme controls",
        lockedDarkMode = null,
    ),
    AppThemeMeta(
        id = "chroma",
        labelId = "Chroma",
        labelEn = "Chroma",
        descId = "Mode gelap dinamis mengikuti cover lagu dengan outline tipis",
        descEn = "Cover-synced dark theme with crisp hairline outlines",
        lockedDarkMode = true,
    ),
    AppThemeMeta(
        id = "airwave",
        labelId = "Airwave",
        labelEn = "Airwave",
        descId = "Mode terang bersih dengan aksen biru & kartu lembut",
        descEn = "Clean light theme with vivid blue accents & soft shadows",
        lockedDarkMode = false,
    ),
)

val AvailableUiStyles = listOf(
    UiStyleMeta(
        id = "default",
        labelId = "Default",
        labelEn = "Default",
        descId = "Permukaan datar modern dengan garis halus",
        descEn = "Clean modern flat surfaces with crisp hairlines",
    ),
    UiStyleMeta(
        id = "neumorphism",
        labelId = "Neumorphism",
        labelEn = "Neumorphism",
        descId = "Efek timbul & cekung taktil ala konsol Hi-Fi",
        descEn = "Tactile raised & recessed Hi-Fi console surfaces",
    ),
    UiStyleMeta(
        id = "brutalism",
        labelId = "Brutalism",
        labelEn = "Brutalism",
        descId = "Sudut tajam, garis tebal tegas & bayangan offset keras",
        descEn = "Sharp corners, bold borders & hard offset shadows",
    ),
)

@Immutable
data class ColorSchemeMeta(
    val id: String,
    val labelId: String,
    val labelEn: String,
    val swatchDark: Color,
    val swatchLight: Color,
    val secondarySwatch: Color,
)

val AvailableColorSchemes = listOf(
    ColorSchemeMeta("amber", "Amber", "Amber", Color(0xFFE0A75E), Color(0xFFA16622), Color(0xFF7CD4B7)),
    ColorSchemeMeta("emerald", "Emerald", "Emerald", Color(0xFF34D399), Color(0xFF0F766E), Color(0xFF6EE7B7)),
    ColorSchemeMeta("cobalt", "Cobalt", "Cobalt", Color(0xFF60A5FA), Color(0xFF1D4ED8), Color(0xFF38BDF8)),
    ColorSchemeMeta("rose", "Rose", "Rose", Color(0xFFFB7185), Color(0xFFBE123C), Color(0xFFFDA4AF)),
    ColorSchemeMeta("monochrome", "Mono", "Mono", Color(0xFFE4E4E7), Color(0xFF27272A), Color(0xFFA1A1AA)),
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

fun resolveBanksalPalette(useDark: Boolean, scheme: String): BanksalColors {
    val norm = scheme.trim().lowercase()
    return if (useDark) {
        when (norm) {
            "emerald" -> HiFiDarkColors.copy(
                canvas = Color(0xFF09100E),
                surface = Color(0xFF101916),
                glassStrong = Color(0xDB121D1A),
                floatingGlass = Color(0xD913201C),
                lowest = Color(0xFF0C1412),
                low = Color(0xFF131E1B),
                base = Color(0xFF192622),
                high = Color(0xFF21312C),
                highest = Color(0xFF2A3D37),
                ink = Color(0xFFEBF7F2),
                soft = Color(0xFF95B0A6),
                placeholder = Color(0xFF698078),
                accent = Color(0xFF34D399),
                primary = Color(0xFF10B981),
                onPrimary = Color(0xFF051A12),
                accentSoft = Color(0x2834D399),
                accentBorder = Color(0x7334D399),
                vault = Color(0xFF6EE7B7),
                vaultSoft = Color(0x246EE7B7),
                vaultBorder = Color(0x526EE7B7),
                border = Color(0x18D1FAE5),
                borderSolid = Color(0xFF23352F),
            )
            "cobalt" -> HiFiDarkColors.copy(
                canvas = Color(0xFF0A0D14),
                surface = Color(0xFF111622),
                glassStrong = Color(0xDB141A29),
                floatingGlass = Color(0xD9151C2B),
                lowest = Color(0xFF0D111B),
                low = Color(0xFF141B29),
                base = Color(0xFF1B2336),
                high = Color(0xFF222D45),
                highest = Color(0xFF2C3957),
                ink = Color(0xFFEEF3FC),
                soft = Color(0xFF98A7C2),
                placeholder = Color(0xFF6C7A94),
                accent = Color(0xFF60A5FA),
                primary = Color(0xFF3B82F6),
                onPrimary = Color(0xFF081426),
                accentSoft = Color(0x2860A5FA),
                accentBorder = Color(0x7360A5FA),
                vault = Color(0xFF38BDF8),
                vaultSoft = Color(0x2438BDF8),
                vaultBorder = Color(0x5238BDF8),
                border = Color(0x18DBEAFE),
                borderSolid = Color(0xFF24304A),
            )
            "rose" -> HiFiDarkColors.copy(
                canvas = Color(0xFF110B0E),
                surface = Color(0xFF1A1216),
                glassStrong = Color(0xDB20151A),
                floatingGlass = Color(0xD921161C),
                lowest = Color(0xFF150E12),
                low = Color(0xFF1E1419),
                base = Color(0xFF271B21),
                high = Color(0xFF32222A),
                highest = Color(0xFF3E2B34),
                ink = Color(0xFFFBF0F3),
                soft = Color(0xFFB89DA5),
                placeholder = Color(0xFF876F76),
                accent = Color(0xFFFB7185),
                primary = Color(0xFFF43F5E),
                onPrimary = Color(0xFF1F080E),
                accentSoft = Color(0x28FB7185),
                accentBorder = Color(0x73FB7185),
                vault = Color(0xFFFDA4AF),
                vaultSoft = Color(0x24FDA4AF),
                vaultBorder = Color(0x52FDA4AF),
                border = Color(0x18FFE4E6),
                borderSolid = Color(0xFF38242D),
            )
            "monochrome" -> HiFiDarkColors.copy(
                canvas = Color(0xFF09090B),
                surface = Color(0xFF121215),
                glassStrong = Color(0xDB17171B),
                floatingGlass = Color(0xD918181C),
                lowest = Color(0xFF0E0E11),
                low = Color(0xFF16161A),
                base = Color(0xFF1E1E24),
                high = Color(0xFF27272F),
                highest = Color(0xFF32323C),
                ink = Color(0xFFFAFAFA),
                soft = Color(0xFFA1A1AA),
                placeholder = Color(0xFF71717A),
                accent = Color(0xFFE4E4E7),
                primary = Color(0xFFD4D4D8),
                onPrimary = Color(0xFF09090B),
                accentSoft = Color(0x26E4E4E7),
                accentBorder = Color(0x66E4E4E7),
                vault = Color(0xFF7CD4B7),
                vaultSoft = Color(0x247CD4B7),
                vaultBorder = Color(0x527CD4B7),
                border = Color(0x18FFFFFF),
                borderSolid = Color(0xFF27272A),
            )
            else -> HiFiDarkColors
        }
    } else {
        when (norm) {
            "emerald" -> RetroSageColors.copy(
                canvas = Color(0xFFD5E5DF),
                surface = Color(0xFFDFECE7),
                glassStrong = Color(0xE0E2EFEA),
                floatingGlass = Color(0xDDE4F0EC),
                lowest = Color(0xFFCADCD6),
                low = Color(0xFFD7E6E0),
                base = Color(0xFFE1EEE9),
                high = Color(0xFFEBF5F1),
                highest = Color(0xFFF4FAF8),
                accent = Color(0xFF0F766E),
                primary = Color(0xFF0D6861),
                onPrimary = Color(0xFFF4FDFA),
                accentSoft = Color(0x220F766E),
                accentBorder = Color(0x660F766E),
                vault = Color(0xFF047857),
                vaultSoft = Color(0x22047857),
                vaultBorder = Color(0x4D047857),
            )
            "cobalt" -> RetroSageColors.copy(
                canvas = Color(0xFFDCE4F0),
                surface = Color(0xFFE5ECF6),
                glassStrong = Color(0xE0E7EEF7),
                floatingGlass = Color(0xDDEAF0F9),
                lowest = Color(0xFFD1DCEA),
                low = Color(0xFFDDE5F2),
                base = Color(0xFFE6EDF8),
                high = Color(0xFFEEF3FB),
                highest = Color(0xFFF6F9FE),
                ink = Color(0xFF1C2433),
                soft = Color(0xFF4B5970),
                placeholder = Color(0xFF66758C),
                accent = Color(0xFF1D4ED8),
                primary = Color(0xFF1E40AF),
                onPrimary = Color(0xFFF8FAFF),
                accentSoft = Color(0x221D4ED8),
                accentBorder = Color(0x661D4ED8),
                vault = Color(0xFF0369A1),
                vaultSoft = Color(0x220369A1),
                vaultBorder = Color(0x4D0369A1),
                border = Color(0x1C1C2433),
                borderSolid = Color(0xFFBAC6D9),
            )
            "rose" -> RetroSageColors.copy(
                canvas = Color(0xFFECDCE0),
                surface = Color(0xFFF3E6E9),
                glassStrong = Color(0xE0F5E9EC),
                floatingGlass = Color(0xDDF7ECEF),
                lowest = Color(0xFFE4D1D6),
                low = Color(0xFFEDDDE1),
                base = Color(0xFFF4E7EA),
                high = Color(0xFFF9EFF1),
                highest = Color(0xFFFDF7F8),
                ink = Color(0xFF2E1E23),
                soft = Color(0xFF664D54),
                placeholder = Color(0xFF826870),
                accent = Color(0xFFBE123C),
                primary = Color(0xFF9F1239),
                onPrimary = Color(0xFFFFF5F7),
                accentSoft = Color(0x22BE123C),
                accentBorder = Color(0x66BE123C),
                vault = Color(0xFF0F766E),
                vaultSoft = Color(0x220F766E),
                vaultBorder = Color(0x4D0F766E),
                border = Color(0x1C2E1E23),
                borderSolid = Color(0xFFD6BDC4),
            )
            "monochrome" -> RetroSageColors.copy(
                canvas = Color(0xFFE4E4E7),
                surface = Color(0xFFECECEF),
                glassStrong = Color(0xE0F0F0F2),
                floatingGlass = Color(0xDDF2F2F5),
                lowest = Color(0xFFD9D9DE),
                low = Color(0xFFE5E5E9),
                base = Color(0xFFEEEEF1),
                high = Color(0xFFF4F4F6),
                highest = Color(0xFFFAFAFC),
                ink = Color(0xFF18181B),
                soft = Color(0xFF52525B),
                placeholder = Color(0xFF71717A),
                accent = Color(0xFF27272A),
                primary = Color(0xFF18181B),
                onPrimary = Color(0xFFFAFAFA),
                accentSoft = Color(0x2027272A),
                accentBorder = Color(0x6627272A),
                vault = Color(0xFF1D7A5E),
                vaultSoft = Color(0x221D7A5E),
                vaultBorder = Color(0x4D1D7A5E),
                border = Color(0x1C18181B),
                borderSolid = Color(0xFFC4C4CC),
            )
            else -> RetroSageColors
        }
    }
}

val LocalBanksalColors = staticCompositionLocalOf { HiFiDarkColors }
val LocalBanksalUiStyle = staticCompositionLocalOf { "default" }
val LocalBanksalAppTheme = staticCompositionLocalOf { "default" }

object BanksalTheme {
    val colors: BanksalColors
        @Composable get() = LocalBanksalColors.current
    val strings: BanksalStrings
        @Composable get() = LocalBanksalStrings.current
    val uiStyle: String
        @Composable get() = LocalBanksalUiStyle.current
    val appTheme: String
        @Composable get() = LocalBanksalAppTheme.current
    val isNeumorphism: Boolean
        @Composable get() = LocalBanksalAppTheme.current.equals("default", true) &&
            LocalBanksalUiStyle.current.equals("neumorphism", ignoreCase = true)
    val isBrutalism: Boolean
        @Composable get() = LocalBanksalAppTheme.current.equals("default", true) &&
            LocalBanksalUiStyle.current.equals("brutalism", ignoreCase = true)
    val isChroma: Boolean
        @Composable get() = LocalBanksalAppTheme.current.equals("chroma", ignoreCase = true)
    val isAirwave: Boolean
        @Composable get() = LocalBanksalAppTheme.current.equals("airwave", ignoreCase = true)
}

@Composable
fun BanksalPlayerTheme(
    themeMode: String,
    colorScheme: String = "amber",
    languageMode: String = "system",
    uiStyle: String = "default",
    appTheme: String = "default",
    content: @Composable () -> Unit,
) {
    val resolvedAppTheme = when (appTheme.trim().lowercase()) {
        "chroma" -> "chroma"
        "airwave" -> "airwave"
        else -> "default"
    }
    val useDark = when (resolvedAppTheme) {
        "chroma" -> true
        "airwave" -> false
        else -> when (themeMode) {
            "dark" -> true
            "light" -> false
            else -> isSystemInDarkTheme()
        }
    }
    val basePalette = when (resolvedAppTheme) {
        "chroma" -> HiFiDarkColors.copy(
            isDark = true,
            canvas = Color(0xFF0E1118),
            surface = Color(0xFF141824),
            glassStrong = Color(0xEB131826),
            floatingGlass = Color(0xCC121724),
            lowest = Color(0xFF0B0E14),
            low = Color(0xFF121620),
            base = Color(0xFF181E2C),
            high = Color(0xFF20283B),
            highest = Color(0xFF2B354D),
            ink = Color(0xFFF4F7FF),
            soft = Color(0xFFA7B4CE),
            accent = Color(0xFFC5D3FA),
            primary = Color(0xFFC5D3FA),
            onPrimary = Color(0xFF0E1118),
            accentSoft = Color(0x28C5D3FA),
            accentBorder = Color(0x7AB7C8F2),
            border = Color(0x45B7C8F2),
            borderSolid = Color(0x7AB7C8F2),
        )
        "airwave" -> RetroSageColors.copy(
            isDark = false,
            canvas = Color(0xFFF8F9FC),
            surface = Color(0xFFFFFFFF),
            glassStrong = Color(0xF5FFFFFF),
            floatingGlass = Color(0xE8FFFFFF),
            lowest = Color(0xFFEEF2F8),
            low = Color(0xFFF3F6FB),
            base = Color(0xFFFFFFFF),
            high = Color(0xFFEAF0FA),
            highest = Color(0xFFDCE6F7),
            ink = Color(0xFF141824),
            soft = Color(0xFF667085),
            accent = Color(0xFF1B75EC),
            primary = Color(0xFF1B75EC),
            onPrimary = Color(0xFFFFFFFF),
            accentSoft = Color(0x1E1B75EC),
            accentBorder = Color(0x661B75EC),
            border = Color(0x1A141824),
            borderSolid = Color(0xFFD0D7E5),
        )
        else -> {
            val raw = resolveBanksalPalette(useDark, colorScheme)
            if (uiStyle.trim().equals("brutalism", ignoreCase = true)) {
                raw.copy(
                    border = raw.ink.copy(alpha = if (useDark) 0.90f else 1f),
                    borderSolid = raw.ink,
                )
            } else {
                raw
            }
        }
    }
    val palette = basePalette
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
    val resolvedUiStyle = uiStyle.trim().lowercase().ifEmpty { "default" }
    CompositionLocalProvider(
        LocalBanksalColors provides palette,
        LocalBanksalStrings provides strings,
        LocalBanksalUiStyle provides resolvedUiStyle,
        LocalBanksalAppTheme provides resolvedAppTheme,
    ) {
        MaterialTheme(
            colorScheme = m3Scheme,
            typography = Typography(),
            content = content,
        )
    }
}
