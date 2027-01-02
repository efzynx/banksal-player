package id.banksal.player.ui.screens

import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BatteryChargingFull
import androidx.compose.material.icons.rounded.BluetoothAudio
import androidx.compose.material.icons.rounded.BugReport
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Eject
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlayCircleOutline
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SdStorage
import androidx.compose.material.icons.rounded.Speaker
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.Usb
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.AppSettings
import id.banksal.player.core.CrashLogStore
import id.banksal.player.core.OutputDeviceProfile
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatHzKhz
import id.banksal.player.core.formatMs
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.SettingsSubpage
import id.banksal.player.ui.SleepTimerMode
import id.banksal.player.ui.components.BanksalActionButton
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.BanksalMeterBar
import id.banksal.player.ui.components.BanksalSelectableTile
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.PipelineSpecRow
import id.banksal.player.ui.components.SettingSwitchRow
import id.banksal.player.ui.components.SettingsCategoryRow
import id.banksal.player.ui.components.BanksalUpdatesAndGuideCard
import id.banksal.player.ui.theme.AvailableAppThemes
import id.banksal.player.ui.theme.AvailableColorSchemes
import id.banksal.player.ui.theme.AvailableUiStyles
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
import androidx.compose.ui.draw.alpha

@Composable
fun SettingsScreen(
    state: MainUiState,
    onNavigateSubpage: (SettingsSubpage) -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onSelectDac: (String) -> Unit,
    onRefreshDac: () -> Unit,
    onPickLocalFolder: () -> Unit,
    onScanLocalMusic: () -> Unit,
    onTogglePlay: () -> Unit,
    onStopPlayback: () -> Unit,
    onClearCache: () -> Unit,
    onClearStreamCache: () -> Unit = {},
    onSetEqEnabled: (Boolean) -> Unit = {},
    onSetEqPreset: (String) -> Unit = {},
    onSetEqPreamp: (Float) -> Unit = {},
    onSetEqBand: (Int, Float) -> Unit = { _, _ -> },
    onStartSleepMinutes: (Int) -> Unit = {},
    onStartSleepEndOfTrack: () -> Unit = {},
    onCancelSleepTimer: () -> Unit = {},
    onActivateOutputProfile: (OutputDeviceProfile) -> Unit = {},
    onSaveOutputProfile: (OutputDeviceProfile) -> Unit = {},
    onDeleteOutputProfile: (String) -> Unit = {},
    onEjectUsbDac: () -> Unit = {},
    onSetEqMode: (String) -> Unit = {},
    onPickAutoEqFile: () -> Unit = {},
    onImportAutoEqText: (String, String) -> Unit = { _, _ -> },
    onTogglePeqFilter: (Int, Boolean) -> Unit = { _, _ -> },
    onSetPeqFilterGain: (Int, Float) -> Unit = { _, _ -> },
    onSetBalanceLrDb: (Float) -> Unit = {},
    onSetCrossfeedEnabled: (Boolean) -> Unit = {},
    onSetCrossfeedLevel: (Float) -> Unit = {},
    isBatteryOptimizationIgnored: Boolean = true,
    onRequestBatteryOptimization: () -> Unit = {},
    onBillingSettled: () -> Unit = {},
    onOpenAnnouncements: () -> Unit = {},
) {
    val scroll = rememberScrollState()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(scroll)
            .padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 172.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        when (state.settingsSubpage) {
            SettingsSubpage.ROOT -> SettingsRoot(
                state = state,
                onNavigateSubpage = onNavigateSubpage,
            )

            SettingsSubpage.AUDIO -> SettingsAudioPage(
                state = state,
                onUpdateSettings = onUpdateSettings,
                onSelectDac = onSelectDac,
                onRefreshDac = onRefreshDac,
                onActivateOutputProfile = onActivateOutputProfile,
                onSaveOutputProfile = onSaveOutputProfile,
                onDeleteOutputProfile = onDeleteOutputProfile,
                onEjectUsbDac = onEjectUsbDac,
            )

            SettingsSubpage.EQUALIZER -> EqualizerScreen(
                state = state,
                onSetEqEnabled = onSetEqEnabled,
                onSetEqPreset = onSetEqPreset,
                onSetEqPreamp = onSetEqPreamp,
                onSetEqBand = onSetEqBand,
                onSetEqMode = onSetEqMode,
                onPickAutoEqFile = onPickAutoEqFile,
                onImportAutoEqText = onImportAutoEqText,
                onTogglePeqFilter = onTogglePeqFilter,
                onSetPeqFilterGain = onSetPeqFilterGain,
                onSetBalanceLrDb = onSetBalanceLrDb,
                onSetCrossfeedEnabled = onSetCrossfeedEnabled,
                onSetCrossfeedLevel = onSetCrossfeedLevel,
            )

            SettingsSubpage.PIPELINE -> SettingsPipelinePage(
                state = state,
                onOpenAudio = { onNavigateSubpage(SettingsSubpage.AUDIO) },
            )

            SettingsSubpage.LOCAL -> SettingsLocalMusicPage(
                state = state,
                onUpdateSettings = onUpdateSettings,
                onPickLocalFolder = onPickLocalFolder,
                onScanLocalMusic = onScanLocalMusic,
            )

            SettingsSubpage.APPEARANCE -> SettingsAppearancePage(
                state = state,
                onUpdateSettings = onUpdateSettings,
            )

            SettingsSubpage.PLAYBACK -> SettingsPlaybackPage(
                state = state,
                onTogglePlay = onTogglePlay,
                onStopPlayback = onStopPlayback,
                onClearCache = onClearCache,
                onClearStreamCache = onClearStreamCache,
                onUpdateSettings = onUpdateSettings,
                onStartSleepMinutes = onStartSleepMinutes,
                onStartSleepEndOfTrack = onStartSleepEndOfTrack,
                onCancelSleepTimer = onCancelSleepTimer,
                isBatteryOptimizationIgnored = isBatteryOptimizationIgnored,
                onRequestBatteryOptimization = onRequestBatteryOptimization,
            )

            SettingsSubpage.CRASH_REPORTS -> SettingsCrashReportsPage()
            SettingsSubpage.ABOUT -> SettingsAboutPage(
                state = state,
                onUpdateSettings = onUpdateSettings,
                onStopPlayback = onStopPlayback,
                onBillingSettled = onBillingSettled,
                onOpenAnnouncements = onOpenAnnouncements,
            )
        }
    }
}

@Composable
private fun SettingsRoot(
    state: MainUiState,
    onNavigateSubpage: (SettingsSubpage) -> Unit,
) {
    val str = BanksalTheme.strings
    val snap = state.player.snapshot
    val s = state.settings

    val themeLabel = when (s.theme) {
        "dark" -> str.themeDark
        "light" -> str.themeLight
        else -> str.themeAuto
    }

    val eqBypass = snap.bitPerfectActive || s.exclusiveBitPerfect
    val eqBadge = when {
        eqBypass -> "Bypass"
        s.eqEnabled -> s.eqPreset.replace('_', ' ').replaceFirstChar { it.uppercase() }
        else -> str.offBadge
    }
    val eqSubtitle = when {
        eqBypass -> if (str.isIndonesian) "Auto-bypass aktif untuk menjaga Bit-Perfect 1:1" else "Auto-bypassed to preserve Bit-Perfect 1:1"
        s.eqEnabled -> if (str.isIndonesian) "10-Band Biquad IIR aktif · Preamp ${s.eqPreampDb} dB" else "10-Band Biquad IIR active · Preamp ${s.eqPreampDb} dB"
        else -> if (str.isIndonesian) "Equalizer 10-Band ISO (31 Hz – 16 kHz) & preset" else "10-Band ISO Equalizer (31 Hz – 16 kHz) & presets"
    }

    SettingsCategoryRow(
        icon = Icons.Rounded.Headphones,
        title = str.settingsAudioTitle,
        subtitle = str.settingsAudioSub,
        badge = if (snap.bitPerfectActive) "Bit-Perfect" else if (s.exclusiveBitPerfect) str.usbReadyBadge else str.sharedMode,
        badgeActive = snap.bitPerfectActive,
        onClick = { onNavigateSubpage(SettingsSubpage.AUDIO) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.Equalizer,
        title = "Equalizer 10-Band",
        subtitle = eqSubtitle,
        badge = eqBadge,
        badgeActive = s.eqEnabled && !eqBypass,
        onClick = { onNavigateSubpage(SettingsSubpage.EQUALIZER) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.GraphicEq,
        title = str.settingsPipelineTitle,
        subtitle = "${snap.outputApi} · ${formatHzKhz(snap.outputSampleRate)} · ${snap.outputFormat}",
        badge = if (snap.bitPerfectActive) "1:1" else "Live",
        badgeActive = snap.bitPerfectActive,
        onClick = { onNavigateSubpage(SettingsSubpage.PIPELINE) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.SdStorage,
        title = str.settingsLocalTitle,
        subtitle = if (s.localMusicEnabled) {
            state.localScanStatus.ifBlank { if (str.isIndonesian) "Belum dipindai" else "Not scanned yet" }
        } else str.disabledLabel,
        badge = if (s.localMusicEnabled) str.songsCount(state.localTracks.size) else str.offBadge,
        badgeActive = s.localMusicEnabled && state.localTracks.isNotEmpty(),
        onClick = { onNavigateSubpage(SettingsSubpage.LOCAL) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.Palette,
        title = str.settingsAppearanceTitle,
        subtitle = str.settingsAppearanceSub,
        badge = themeLabel,
        onClick = { onNavigateSubpage(SettingsSubpage.APPEARANCE) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.PlayCircleOutline,
        title = str.settingsPlaybackTitle,
        subtitle = str.settingsPlaybackSub,
        badge = formatBytes(state.offlineTotalBytes),
        onClick = { onNavigateSubpage(SettingsSubpage.PLAYBACK) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.BugReport,
        title = str.crashTitle,
        subtitle = if (str.isIndonesian) "Simpan & bagikan log crash lokal" else "Save & share local crash logs",
        onClick = { onNavigateSubpage(SettingsSubpage.CRASH_REPORTS) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.Info,
        title = str.settingsAboutTitle,
        subtitle = str.settingsAboutSub,
        badge = "v${state.appVersion}",
        onClick = { onNavigateSubpage(SettingsSubpage.ABOUT) },
    )
}

@Composable
private fun SettingsAudioPage(
    state: MainUiState,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onSelectDac: (String) -> Unit,
    onRefreshDac: () -> Unit,
    onActivateOutputProfile: (OutputDeviceProfile) -> Unit,
    onSaveOutputProfile: (OutputDeviceProfile) -> Unit,
    onDeleteOutputProfile: (String) -> Unit,
    onEjectUsbDac: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val s = state.settings
    val snap = state.player.snapshot

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(str.audioModeHeading, color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)

            SettingSwitchRow(
                title = str.exclusiveBitPerfectTitle,
                subtitle = str.exclusiveBitPerfectSub,
                checked = s.exclusiveBitPerfect,
                onCheckedChange = { v -> onUpdateSettings { it.copy(exclusiveBitPerfect = v) } },
                accentVault = true,
            )
            SettingSwitchRow(
                title = if (str.isIndonesian) "Kontrol Volume Aplikasi & Tombol HP" else "In-App & Phone Volume Keys",
                subtitle = if (str.isIndonesian) {
                    "Aktifkan untuk USB DAC tanpa knob volume fisik agar slider & tombol fisik HP bisa menurunkan suara."
                } else {
                    "Enable for USB DACs without a physical volume knob so the in-app slider & phone volume buttons work."
                },
                checked = s.bitPerfectAppVolume,
                onCheckedChange = { v -> onUpdateSettings { it.copy(bitPerfectAppVolume = v) } },
            )
            if (s.bitPerfectAppVolume) {
                ChipSettingGroup(
                    label = if (str.isIndonesian) "Mode Volume Bit-Perfect" else "Bit-Perfect Volume Mode",
                    options = listOf(
                        "auto" to "Auto",
                        "software" to "Software 32-bit",
                        "hardware" to "Hardware DAC",
                    ),
                    selected = s.bitPerfectVolumeMode.ifBlank { "auto" },
                    onSelect = { v -> onUpdateSettings { it.copy(bitPerfectVolumeMode = v) } },
                )
                Text(
                    text = if (str.isIndonesian) {
                        "Auto memakai Hardware UAC2 DAC bila terverifikasi lalu fallback otomatis ke Software 32-bit. Pilih Software 32-bit bila dongle tidak merespons volume hardware."
                    } else {
                        "Auto uses verified UAC2 hardware DAC volume and falls back to 32-bit software. Pick Software 32-bit if your dongle ignores hardware volume."
                    },
                    color = c.soft,
                    fontSize = 11.sp,
                    lineHeight = 15.5.sp,
                )
            }
            SettingSwitchRow(
                title = str.gaplessTitle,
                subtitle = str.gaplessSub,
                checked = s.gaplessPlayback,
                onCheckedChange = { v -> onUpdateSettings { it.copy(gaplessPlayback = v) } },
            )
            Text(
                text = "${str.activeOutputPrefix} ${snap.outputApi} · ${snap.outputDevice.ifBlank { str.themeAuto }}",
                color = if (snap.bitPerfectActive) c.vault else c.soft,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }

    // DAC Selector Card
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(str.outputDevicesHeading, color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)
                BanksalActionButton(
                    text = str.scanBtn,
                    icon = Icons.Rounded.Refresh,
                    onClick = onRefreshDac,
                    height = 36.dp,
                    cornerRadius = 11.dp,
                    horizontalPadding = 12.dp,
                )
            }

            if (state.dacDevices.isEmpty()) {
                Text(
                    text = str.noDacDetected,
                    color = c.soft,
                    fontSize = 12.sp,
                )
            } else {
                val neu = BanksalTheme.isNeumorphism
                state.dacDevices.forEach { dev ->
                    val selected = s.directDacDevice == dev.hwId
                    BanksalSelectableTile(
                        selected = selected,
                        onClick = { onSelectDac(dev.hwId) },
                        modifier = Modifier.fillMaxWidth(),
                        activeBorderColor = c.vault,
                        cornerRadius = 15.dp,
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            val iconWellMod = if (neu) {
                                if (selected) {
                                    Modifier
                                        .size(38.dp)
                                        .neuRaised(
                                            cornerRadius = 11.dp,
                                            elevation = 4.dp,
                                            topColor = c.highest,
                                            bottomColor = c.base,
                                            shadowColor = c.neuRaiseShadow,
                                            highlightColor = c.neuRaiseHighlight,
                                            rimColor = c.neuRim,
                                            borderColor = c.vaultBorder,
                                        )
                                        .clip(RoundedCornerShape(11.dp))
                                } else {
                                    Modifier
                                        .size(38.dp)
                                        .neuRecessed(
                                            cornerRadius = 11.dp,
                                            depth = 4.5.dp,
                                            backgroundColor = c.lowest,
                                            shadowColor = c.neuRecessShadow,
                                            highlightColor = c.neuRecessHighlight,
                                            borderColor = c.border,
                                        )
                                        .clip(RoundedCornerShape(11.dp))
                                }
                            } else {
                                Modifier
                                    .size(36.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (selected) c.vaultSoft else c.base)
                            }
                            Box(
                                modifier = iconWellMod,
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (dev.isUsb) Icons.Rounded.Usb else Icons.Rounded.Headphones,
                                    contentDescription = null,
                                    tint = if (selected) c.vault else c.accent,
                                    modifier = Modifier.size(19.dp),
                                )
                            }
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                Text(
                                    text = dev.name,
                                    color = if (selected) c.vault else c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = if (selected) FontWeight.ExtraBold else FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = listOf(dev.subtitle, dev.ratesLabel).filter { it.isNotBlank() }.joinToString(" · "),
                                    color = c.soft,
                                    fontSize = 11.sp,
                                    lineHeight = 14.5.sp,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (selected) {
                                Icon(
                                    imageVector = Icons.Rounded.CheckCircle,
                                    contentDescription = if (str.isIndonesian) "Terpilih" else "Selected",
                                    tint = c.vault,
                                    modifier = Modifier.size(21.dp),
                                )
                            } else {
                                Box(
                                    modifier = if (neu) {
                                        Modifier
                                            .size(20.dp)
                                            .neuRecessed(
                                                depth = 3.5.dp,
                                                backgroundColor = c.lowest,
                                                shadowColor = c.neuRecessShadow,
                                                highlightColor = c.neuRecessHighlight,
                                                borderColor = c.borderSolid,
                                                isCircle = true,
                                            )
                                    } else {
                                        Modifier
                                            .size(18.dp)
                                            .border(1.5.dp, c.borderSolid, CircleShape)
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    // Technical Audio Controls
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(str.advancedAudioHeading, color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)

            ChipSettingGroup(
                label = str.pcmFormatLabel,
                options = listOf("auto" to "Auto", "i16" to "16-bit", "i32" to "32-bit", "f32" to "Float32"),
                selected = s.androidPcmFormat,
                onSelect = { v -> onUpdateSettings { it.copy(androidPcmFormat = v) } },
            )
            ChipSettingGroup(
                label = str.perfModeLabel,
                options = listOf("low_latency" to "Low Latency", "none" to str.perfBalanced, "power_saving" to str.perfPowerSaving),
                selected = s.androidPerfMode,
                onSelect = { v -> onUpdateSettings { it.copy(androidPerfMode = v) } },
            )
            ChipSettingGroup(
                label = str.channelModeLabel,
                options = listOf("auto" to "Auto", "stereo" to "Stereo", "mono" to "Mono"),
                selected = s.channelMode,
                onSelect = { v -> onUpdateSettings { it.copy(channelMode = v) } },
            )
            ChipSettingGroup(
                label = str.bufferSizeLabel,
                options = listOf("32" to "32 ms", "64" to "64 ms", "128" to "128 ms", "256" to "256 ms"),
                selected = s.bufferMs.toString(),
                onSelect = { v -> onUpdateSettings { it.copy(bufferMs = v.toIntOrNull() ?: 64) } },
            )
            ChipSettingGroup(
                label = str.replayGainLabel,
                options = listOf("off" to str.replayGainOff, "track" to "Track", "album" to "Album"),
                selected = s.replayGainMode,
                onSelect = { v -> onUpdateSettings { it.copy(replayGainMode = v) } },
            )
            SettingSwitchRow(
                title = if (str.isIndonesian) "Bypass ReplayGain saat Bit-Perfect 1:1" else "Bypass ReplayGain in Bit-Perfect 1:1",
                subtitle = if (str.isIndonesian) {
                    "Jaga PCM tetap murni 1:1 tanpa koreksi gain saat USB Direct Bit-Perfect aktif."
                } else {
                    "Keep PCM 100% untouched without ReplayGain scaling during Bit-Perfect 1:1."
                },
                checked = s.replayGainBypassBitPerfect,
                onCheckedChange = { v -> onUpdateSettings { it.copy(replayGainBypassBitPerfect = v) } },
                accentVault = true,
            )
            ChipSettingGroup(
                label = if (str.isIndonesian) "Crossfade (Mode Shared)" else "Crossfade (Shared Mode)",
                options = listOf("0" to "Off", "2" to "2 s", "4" to "4 s", "6" to "6 s", "10" to "10 s"),
                selected = s.crossfadeSecs.toString(),
                onSelect = { v -> onUpdateSettings { it.copy(crossfadeSecs = v.toIntOrNull() ?: 0) } },
            )
        }
    }

    // ── Hotplug Otomatis USB DAC & Profil Per-Perangkat Output (Fase 9) ─────
    var editingProfile by remember { mutableStateOf<OutputDeviceProfile?>(null) }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        val isId = str.isIndonesian
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (isId) "Hotplug & Profil Output" else "Hotplug & Device Profiles",
                    color = c.ink,
                    fontSize = 14.5.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                if (state.activeOutputRouteLabel.isNotBlank()) {
                    Text(
                        text = state.activeOutputRouteLabel,
                        color = c.vault,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            SettingSwitchRow(
                title = if (isId) "Auto-Switch USB DAC saat Dicolok" else "Auto-Switch on USB DAC Attach",
                subtitle = if (isId) {
                    "Otomatis meminta izin USB & beralih ke USB Direct Bit-Perfect saat DAC dicolok."
                } else {
                    "Automatically prompt USB permission & switch to USB Direct Bit-Perfect when plugged in."
                },
                checked = s.usbHotplugAutoSwitch,
                onCheckedChange = { v -> onUpdateSettings { it.copy(usbHotplugAutoSwitch = v) } },
                accentVault = true,
            )
            SettingSwitchRow(
                title = if (isId) "Jeda Aman saat USB DAC Dicabut" else "Safe Auto-Pause on DAC Unplug",
                subtitle = if (isId) {
                    "Otomatis menjeda pemutaran ketika kabel DAC tercabut agar suara tidak kaget lewat speaker."
                } else {
                    "Automatically pause playback when USB DAC is unplugged to prevent loud speaker blasts."
                },
                checked = s.usbDetachAutoPause,
                onCheckedChange = { v -> onUpdateSettings { it.copy(usbDetachAutoPause = v) } },
            )
            SettingSwitchRow(
                title = if (isId) "Auto-Eject USB DAC saat Tutup App" else "Auto-Eject USB DAC on App Close",
                subtitle = if (isId) {
                    "Otomatis lepas USB DAC ke sistem Android saat app dihapus dari Recent Apps agar app lain langsung berbunyi."
                } else {
                    "Release USB DAC back to Android OS automatically when swiping app from Recents."
                },
                checked = s.autoEjectDacOnClose,
                onCheckedChange = { v -> onUpdateSettings { it.copy(autoEjectDacOnClose = v) } },
                accentVault = true,
            )
            SettingSwitchRow(
                title = if (isId) "Profil Otomatis Per-Perangkat" else "Per-Device Audio Profiles",
                subtitle = if (isId) {
                    "Simpan dan terapkan otomatis volume aman, mode Bit-Perfect, serta preset EQ per perangkat."
                } else {
                    "Remember and auto-apply safe volume, Bit-Perfect mode, and EQ preset per device."
                },
                checked = s.outputProfilesEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(outputProfilesEnabled = v) } },
                accentVault = true,
            )

            BanksalActionButton(
                text = if (isId) "Eject / Lepas USB DAC Sekarang" else "Eject / Release USB DAC Now",
                icon = Icons.Rounded.Eject,
                onClick = onEjectUsbDac,
                modifier = Modifier.fillMaxWidth(),
                height = 44.dp,
            )

            if (state.outputProfiles.isNotEmpty()) {
                HorizontalDivider(color = c.border)
                Text(
                    text = if (isId) "Profil Tersimpan (Tap pilih · Ikon pensil untuk edit manual)" else "Saved Profiles (Tap to apply · Pencil to edit manually)",
                    color = c.soft,
                    fontSize = 11.sp,
                )
                state.outputProfiles.forEach { prof ->
                    val isActive = s.activeOutputProfileKey == prof.profileKey
                    val icon = when (prof.outputKind) {
                        "usb_dac" -> Icons.Rounded.Usb
                        "bluetooth" -> Icons.Rounded.BluetoothAudio
                        "wired" -> Icons.Rounded.Headphones
                        else -> Icons.Rounded.Speaker
                    }
                    val volPct = (prof.safeVolume * 100f).toInt().coerceIn(0, 100)
                    val summaryParts = buildList {
                        add(if (prof.exclusiveBitPerfect) "Bit-Perfect" else "Shared")
                        add("Vol $volPct%")
                        if (!prof.exclusiveBitPerfect && prof.eqEnabled) {
                            add("EQ ${prof.eqPreset}")
                        }
                    }.joinToString(" · ")

                    BanksalSelectableTile(
                        selected = isActive,
                        onClick = { onActivateOutputProfile(prof) },
                        modifier = Modifier.fillMaxWidth(),
                        activeBorderColor = c.vault,
                        cornerRadius = 15.dp,
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (isActive) c.vaultSoft else c.base),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = icon,
                                    contentDescription = null,
                                    tint = if (isActive) c.vault else c.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(
                                    text = prof.displayName.ifBlank { prof.profileKey },
                                    color = if (isActive) c.vault else c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = summaryParts,
                                    color = c.soft,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Icon(
                                imageVector = Icons.Rounded.Edit,
                                contentDescription = if (isId) "Edit profil" else "Edit profile",
                                tint = c.accent,
                                modifier = Modifier
                                    .size(20.dp)
                                    .clickable { editingProfile = prof },
                            )
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = if (isId) "Hapus profil" else "Delete profile",
                                tint = c.placeholder,
                                modifier = Modifier
                                    .size(20.dp)
                                    .clickable { onDeleteOutputProfile(prof.profileKey) },
                            )
                        }
                    }
                }
            }
        }
    }

    editingProfile?.let { target ->
        EditOutputProfileDialog(
            profile = target,
            isIndonesian = str.isIndonesian,
            onDismiss = { editingProfile = null },
            onSave = { updated ->
                onSaveOutputProfile(updated)
                editingProfile = null
            },
        )
    }
}

@Composable
private fun EditOutputProfileDialog(
    profile: OutputDeviceProfile,
    isIndonesian: Boolean,
    onDismiss: () -> Unit,
    onSave: (OutputDeviceProfile) -> Unit,
) {
    val c = BanksalTheme.colors
    var name by remember(profile.profileKey) { mutableStateOf(profile.displayName) }
    var exclusive by remember(profile.profileKey) { mutableStateOf(profile.exclusiveBitPerfect) }
    var appVol by remember(profile.profileKey) { mutableStateOf(profile.bitPerfectAppVolume) }
    var volMode by remember(profile.profileKey) { mutableStateOf(profile.bitPerfectVolumeMode.ifBlank { "auto" }) }
    var safeVol by remember(profile.profileKey) { mutableFloatStateOf(profile.safeVolume.coerceIn(0f, 1f)) }
    var eqEnabled by remember(profile.profileKey) { mutableStateOf(profile.eqEnabled) }
    var eqPreset by remember(profile.profileKey) { mutableStateOf(profile.eqPreset.ifBlank { "flat" }) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        title = {
            Text(
                text = if (isIndonesian) "Edit Profil Perangkat" else "Edit Device Profile",
                color = c.ink,
                fontSize = 16.sp,
                fontWeight = FontWeight.ExtraBold,
            )
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(if (isIndonesian) "Nama Perangkat" else "Device Name") },
                    singleLine = true,
                    shape = RoundedCornerShape(12.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                SettingSwitchRow(
                    title = "Exclusive Bit-Perfect",
                    subtitle = if (isIndonesian) "Bypass AudioFlinger ke DAC" else "Bypass AudioFlinger to DAC",
                    checked = exclusive,
                    onCheckedChange = { exclusive = it },
                    accentVault = true,
                )
                if (exclusive) {
                    SettingSwitchRow(
                        title = if (isIndonesian) "Kontrol Volume Aplikasi & Tombol HP" else "In-App & Hardware Volume Control",
                        subtitle = if (isIndonesian) "Atur volume lewat chip DAC / 32-bit" else "Adjust via DAC chip / 32-bit",
                        checked = appVol,
                        onCheckedChange = { appVol = it },
                    )
                    if (appVol) {
                        ChipSettingGroup(
                            label = if (isIndonesian) "Mode Volume DAC" else "DAC Volume Mode",
                            options = listOf("auto" to "Auto", "uac_hw" to "HW Chip", "sw_32bit" to "SW 32-bit"),
                            selected = volMode,
                            onSelect = { volMode = it },
                        )
                    }
                }
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = if (isIndonesian) "Volume Aman Awal" else "Safe Default Volume",
                            color = c.soft,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "${(safeVol * 100f).roundToInt()}%",
                            color = c.accent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                    }
                    Slider(
                        value = safeVol,
                        onValueChange = { safeVol = (it * 20f).roundToInt() / 20f },
                        valueRange = 0f..1f,
                        colors = SliderDefaults.colors(
                            thumbColor = c.accent,
                            activeTrackColor = c.accent,
                            inactiveTrackColor = c.lowest,
                        ),
                    )
                }
                SettingSwitchRow(
                    title = if (isIndonesian) "Equalizer (Mode Shared)" else "Equalizer (Shared Mode)",
                    subtitle = if (isIndonesian) "Aktif otomatis saat tidak Bit-Perfect" else "Active when not in Bit-Perfect",
                    checked = eqEnabled,
                    onCheckedChange = { eqEnabled = it },
                )
                if (eqEnabled) {
                    ChipSettingGroup(
                        label = "Preset EQ",
                        options = listOf(
                            "flat" to "Flat",
                            "harman" to "Harman",
                            "warm_vocal" to "Vocal",
                            "bass_boost" to "Bass",
                            "acoustic" to "Acoustic",
                        ),
                        selected = eqPreset,
                        onSelect = { eqPreset = it },
                    )
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        profile.copy(
                            displayName = name.trim().ifBlank { profile.profileKey },
                            exclusiveBitPerfect = exclusive,
                            bitPerfectAppVolume = appVol,
                            bitPerfectVolumeMode = volMode,
                            safeVolume = safeVol.coerceIn(0f, 1f),
                            eqEnabled = eqEnabled,
                            eqPreset = eqPreset,
                        ),
                    )
                },
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Text(if (isIndonesian) "Simpan" else "Save", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(if (isIndonesian) "Batal" else "Cancel", color = c.soft)
            }
        },
    )
}

@Composable
private fun SettingsPipelinePage(
    state: MainUiState,
    onOpenAudio: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isId = str.isIndonesian
    val snap = state.player.snapshot
    val curTrack = state.player.currentTrack
    val durMs = snap.durationMs.coerceAtLeast(curTrack?.durationMs ?: 0L)

    // ── 1. Live Signal Path Header + Real-Time Telemetry ────────────────────
    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 20.dp,
        borderColor = if (snap.bitPerfectActive) c.vaultBorder else c.border,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(
                                when {
                                    snap.isPlaying && snap.bitPerfectActive -> c.vault
                                    snap.isPlaying -> c.accent
                                    else -> c.placeholder
                                }
                            ),
                    )
                    Text(
                        text = str.liveDiagnosticsTitle,
                        color = c.ink,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (snap.bitPerfectActive) c.vaultSoft else c.base)
                        .border(1.dp, if (snap.bitPerfectActive) c.vaultBorder else c.borderSolid, RoundedCornerShape(10.dp))
                        .padding(horizontal = 9.dp, vertical = 3.dp),
                ) {
                    Text(
                        text = when {
                            snap.isPlaying && snap.bitPerfectActive -> "LIVE · Bit-Perfect 1:1"
                            snap.bitPerfectActive -> "Bit-Perfect 1:1"
                            snap.isPlaying -> "LIVE · ${str.sharedMode}"
                            else -> str.sharedMode
                        },
                        color = if (snap.bitPerfectActive) c.vault else c.soft,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
            }

            // Visual Signal Flow Nodes (Source -> DSP -> HAL -> Volume)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(c.lowest)
                    .border(1.dp, c.border, RoundedCornerShape(14.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                SignalFlowStageRow(
                    step = "1",
                    title = if (isId) "Sumber" else "Source",
                    detail = "${snap.codecName} · ${snap.sourceBitDepth}-bit / ${formatHzKhz(snap.sampleRate)} · ${snap.channels}ch" +
                        if (snap.pcmDataRateKbps > 0) " · ${snap.pcmDataRateKbps} kbps" else "",
                    active = snap.isPlaying,
                    vaultHighlight = false,
                )
                SignalFlowStageRow(
                    step = "2",
                    title = "DSP",
                    detail = "EQ: ${snap.eqStatus.ifBlank { "Bypass" }} · " +
                        if (snap.resampling) "${formatHzKhz(snap.sampleRate)} → ${formatHzKhz(snap.outputSampleRate)}"
                        else "1:1 ${formatHzKhz(snap.outputSampleRate)}",
                    active = snap.isPlaying,
                    vaultHighlight = snap.bitPerfectActive,
                )
                SignalFlowStageRow(
                    step = "3",
                    title = "Output",
                    detail = "${snap.outputApi} · ${snap.outputFormat} · ${formatHzKhz(snap.outputSampleRate)} · ${snap.outputChannels}ch",
                    active = snap.isPlaying,
                    vaultHighlight = snap.bitPerfectActive,
                )
                SignalFlowStageRow(
                    step = "4",
                    title = "Volume",
                    detail = if (snap.uacHwVolume) "UAC2 Hardware" else snap.volumeStatus,
                    active = snap.isPlaying,
                    vaultHighlight = snap.uacHwVolume,
                )
            }

            val posText = if (durMs > 0) "${formatMs(snap.positionMs)} / ${formatMs(durMs)}" else formatMs(snap.positionMs)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (isId) "Posisi" else "Position",
                    color = c.soft,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = posText,
                    color = c.ink,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            BanksalMeterBar(
                label = "PCM Buffer",
                valueText = "${snap.bufferFillPct}% · ${snap.bufferMs} ms",
                ratio = (snap.bufferFillPct / 100f).coerceIn(0f, 1f),
                fillColor = if (snap.bitPerfectActive) c.vault else c.accent,
            )
            Button(
                onClick = onOpenAudio,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(42.dp),
                shape = RoundedCornerShape(14.dp),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Text(str.openAudioDacSettingsBtn, fontWeight = FontWeight.Bold)
            }
        }
    }

    // ── 2. USB DAC Chip & Hardware Volume Telemetry (Detail Lengkap) ────────
    if (snap.directExclusiveActive || snap.uacHwVolume || snap.usbBusSpeed.isNotBlank()) {
        BanksalCard(
            modifier = Modifier.fillMaxWidth(),
            radius = 20.dp,
            borderColor = if (snap.uacHwVolume) c.vaultBorder else c.border,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = if (isId) "Telemetri Chip USB DAC" else "USB DAC Chip Telemetry",
                    color = c.ink,
                    fontSize = 14.5.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                HorizontalDivider(color = c.border)
                if (snap.usbBusSpeed.isNotBlank()) {
                    DetailedPipelineSpecRow(
                        label = if (isId) "Kecepatan Bus USB" else "USB Bus Speed",
                        value = snap.usbBusSpeed,
                    )
                }
                if (snap.usbSyncMode.isNotBlank()) {
                    DetailedPipelineSpecRow(
                        label = if (isId) "Sinkronisasi Clock" else "Clock Sync Mode",
                        value = snap.usbSyncMode,
                        highlight = true,
                    )
                }
                if (snap.uacHwVolume) {
                    val rangeText = String.format(
                        java.util.Locale.US,
                        "%.1f dB .. %.1f dB (Step %.2f dB)",
                        snap.uacHwVolMinDb,
                        snap.uacHwVolMaxDb,
                        snap.uacHwVolStepDb,
                    )
                    val curDbText = String.format(java.util.Locale.US, "%.1f dB", snap.uacHwVolCurDb)
                    DetailedPipelineSpecRow(
                        label = if (isId) "Feature Unit DAC" else "DAC Feature Unit",
                        value = snap.uacHwVolChannels.ifBlank { "UAC2 Hardware Attenuator" },
                        highlight = true,
                    )
                    DetailedPipelineSpecRow(
                        label = if (isId) "Rentang dB Chip" else "Chip dB Range",
                        value = rangeText,
                    )
                    val span = (snap.uacHwVolMaxDb - snap.uacHwVolMinDb).coerceAtLeast(1f)
                    val ratio = ((snap.uacHwVolCurDb - snap.uacHwVolMinDb) / span).coerceIn(0f, 1f)
                    BanksalMeterBar(
                        label = if (isId) "Level Hardware DAC Live" else "Live DAC Hardware Level",
                        valueText = "$curDbText (GET_CUR Verified)",
                        ratio = ratio,
                        fillColor = c.vault,
                    )
                }
            }
        }
    }

    // ── 3. Ringkasan Tambahan (tanpa duplikasi) ──────────────────────────────
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            DetailedPipelineSpecRow(
                label = if (isId) "Mode Kanal" else "Channels",
                value = "${snap.channelMode} (${snap.channels}ch → ${snap.outputChannels}ch)",
            )
            DetailedPipelineSpecRow(
                label = "ReplayGain",
                value = snap.replayGainStatus.ifBlank { "Standby" },
                highlight = snap.bitPerfectActive,
            )
            DetailedPipelineSpecRow(
                label = "Spatial DSP",
                value = snap.dspFxStatus.ifBlank { "Bypass" },
                highlight = snap.bitPerfectActive,
            )
            DetailedPipelineSpecRow(
                label = "Gapless",
                value = if (snap.gaplessReady) "Ready" else "Standby",
                highlight = snap.gaplessReady,
            )
        }
    }
}

@Composable
private fun SignalFlowStageRow(
    step: String,
    title: String,
    detail: String,
    active: Boolean,
    vaultHighlight: Boolean,
) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier
                .padding(top = 2.dp)
                .size(22.dp)
                .clip(CircleShape)
                .background(
                    when {
                        vaultHighlight -> c.vaultSoft
                        active -> c.accentSoft
                        else -> c.base
                    }
                )
                .border(
                    1.dp,
                    when {
                        vaultHighlight -> c.vaultBorder
                        active -> c.accentBorder
                        else -> c.borderSolid
                    },
                    CircleShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = step,
                color = if (vaultHighlight) c.vault else if (active) c.accent else c.soft,
                fontSize = 11.sp,
                fontWeight = FontWeight.ExtraBold,
            )
        }
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                color = c.soft,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
            )
            Text(
                text = detail,
                color = if (vaultHighlight) c.vault else c.ink,
                fontSize = 12.sp,
                lineHeight = 16.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun DetailedPipelineSpecRow(
    label: String,
    value: String,
    highlight: Boolean = false,
) {
    val c = BanksalTheme.colors
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = label,
            color = c.soft,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
        )
        Text(
            text = value,
            color = if (highlight) c.vault else c.ink,
            fontSize = 12.5.sp,
            lineHeight = 17.5.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun SettingsLocalMusicPage(
    state: MainUiState,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onPickLocalFolder: () -> Unit,
    onScanLocalMusic: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val s = state.settings
    var folderDraft by remember(s.localMusicFolder) { mutableStateOf(s.localMusicFolder) }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            SettingSwitchRow(
                title = str.localMusicSwitchTitle,
                subtitle = str.localMusicSwitchSub,
                checked = s.localMusicEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(localMusicEnabled = v) } },
                accentVault = true,
            )

            ChipSettingGroup(
                label = str.folderSourceLabel,
                options = listOf("auto" to str.folderAutoOption, "custom" to str.folderCustomOption),
                selected = s.localMusicMode,
                onSelect = { v -> onUpdateSettings { it.copy(localMusicMode = v) } },
            )

            if (s.localMusicMode == "custom") {
                BanksalActionButton(
                    text = str.pickFolderAndroidBtn,
                    icon = Icons.Rounded.FolderOpen,
                    onClick = onPickLocalFolder,
                    modifier = Modifier.fillMaxWidth(),
                    height = 44.dp,
                    cornerRadius = 13.dp,
                )

                OutlinedTextField(
                    value = folderDraft,
                    onValueChange = {
                        folderDraft = it
                        onUpdateSettings { st -> st.copy(localMusicFolder = it) }
                    },
                    label = { Text(str.folderPathLabel) },
                    singleLine = true,
                    shape = RoundedCornerShape(13.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = c.accent,
                        unfocusedBorderColor = c.borderSolid,
                        focusedContainerColor = c.lowest,
                        unfocusedContainerColor = c.lowest,
                        focusedTextColor = c.ink,
                        unfocusedTextColor = c.ink,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf(
                        "/storage/emulated/0/Music" to "/Music",
                        "/storage/emulated/0/Download" to "/Download",
                        "/storage/emulated/0/FLAC" to "/FLAC",
                    ).forEach { (path, label) ->
                        PillChip(
                            label = label,
                            active = s.localMusicFolder == path,
                            onClick = {
                                folderDraft = path
                                onUpdateSettings { it.copy(localMusicFolder = path) }
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }

            HorizontalDivider(color = c.border)

            SettingSwitchRow(
                title = str.skipShortTitle,
                subtitle = str.skipShortSub,
                checked = s.localSkipShortEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(localSkipShortEnabled = v) } },
            )

            if (s.localSkipShortEnabled) {
                ChipSettingGroup(
                    label = str.minDurationLabel,
                    options = listOf("30" to "30 ${str.secsUnit}", "45" to "45 ${str.secsUnit}", "60" to "60 ${str.secsUnit}"),
                    selected = s.localMinDurationSecs.toString(),
                    onSelect = { v -> onUpdateSettings { it.copy(localMinDurationSecs = v.toIntOrNull() ?: 45) } },
                )
            }

            SettingSwitchRow(
                title = if (!str.isIndonesian) "Exclude Music/banksal/ offline folder" else "Kecualikan folder offline Music/banksal/",
                subtitle = if (!str.isIndonesian) {
                    "Prevent offline-downloaded tracks from appearing twice in All library"
                } else {
                    "Cegah lagu unduhan offline muncul ganda di filter Semua"
                },
                checked = s.localSkipBanksalFolder,
                onCheckedChange = { v -> onUpdateSettings { it.copy(localSkipBanksalFolder = v) } },
            )

            Text(
                text = state.localScanStatus.ifBlank { if (str.isIndonesian) "Belum dipindai" else "Not scanned yet" },
                color = c.soft,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )

            BanksalActionButton(
                text = str.scanLocalNowBtn,
                icon = Icons.Rounded.Refresh,
                onClick = onScanLocalMusic,
                enabled = s.localMusicEnabled,
                primary = true,
                modifier = Modifier.fillMaxWidth(),
                height = 46.dp,
                cornerRadius = 14.dp,
            )
        }
    }
}

@Composable
private fun SettingsAppearancePage(
    state: MainUiState,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val s = state.settings
    val isDefaultAppTheme = s.appTheme.isBlank() || s.appTheme.equals("default", ignoreCase = true)

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = if (str.isIndonesian) "Tema Aplikasi" else "App Theme",
                    color = c.soft,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    AvailableAppThemes.forEach { t ->
                        val active = s.appTheme.equals(t.id, ignoreCase = true) ||
                            (s.appTheme.isBlank() && t.id == "default")
                        PillChip(
                            label = if (str.isIndonesian) t.labelId else t.labelEn,
                            active = active,
                            onClick = { onUpdateSettings { it.copy(appTheme = t.id) } },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                val activeThemeMeta = AvailableAppThemes.firstOrNull {
                    it.id.equals(s.appTheme, ignoreCase = true)
                } ?: AvailableAppThemes.first()
                Text(
                    text = if (str.isIndonesian) activeThemeMeta.descId else activeThemeMeta.descEn,
                    color = c.soft,
                    fontSize = 11.5.sp,
                )
            }
            HorizontalDivider(color = c.border)
            Column(
                modifier = Modifier.alpha(if (isDefaultAppTheme) 1f else 0.45f),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                if (!isDefaultAppTheme) {
                    Text(
                        text = if (str.isIndonesian) {
                            "Mode, Style, dan Skema Warna hanya berlaku pada Tema Default. Pilihan Anda tetap tersimpan."
                        } else {
                            "Mode, Style, and Color Scheme only apply to the Default theme. Your saved selections are preserved."
                        },
                        color = c.accent,
                        fontSize = 11.5.sp,
                    )
                }
                ChipSettingGroup(
                    label = str.appThemeLabel,
                    options = listOf("system" to str.themeAuto, "dark" to str.themeDark, "light" to str.themeLight),
                    selected = s.theme,
                    onSelect = { v -> if (isDefaultAppTheme) onUpdateSettings { it.copy(theme = v) } },
                )
                Text(
                    text = str.themeAutoHint,
                    color = c.soft,
                    fontSize = 11.5.sp,
                )
            }
            HorizontalDivider(color = c.border)
            Column(
                modifier = Modifier.alpha(if (isDefaultAppTheme) 1f else 0.45f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(str.uiStyleLabel, color = c.soft, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                var styleMenuOpen by remember { mutableStateOf(false) }
                val activeStyleMeta = AvailableUiStyles.firstOrNull {
                    it.id.equals(s.uiStyle, ignoreCase = true)
                } ?: AvailableUiStyles.first()
                val triggerMod = if (BanksalTheme.isNeumorphism) {
                    Modifier
                        .fillMaxWidth()
                        .neuRaised(
                            cornerRadius = 14.dp,
                            elevation = 5.5.dp,
                            topColor = c.highest,
                            bottomColor = c.base,
                            shadowColor = c.neuRaiseShadow,
                            highlightColor = c.neuRaiseHighlight,
                            rimColor = c.neuRim,
                            borderColor = c.accentBorder,
                            borderWidth = 1.2.dp,
                        )
                        .clip(RoundedCornerShape(14.dp))
                        .clickable(enabled = isDefaultAppTheme) { styleMenuOpen = true }
                } else {
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(13.dp))
                        .background(c.lowest)
                        .border(1.dp, c.borderSolid, RoundedCornerShape(13.dp))
                        .clickable(enabled = isDefaultAppTheme) { styleMenuOpen = true }
                }
                Box(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = triggerMod.padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                text = if (str.isIndonesian) activeStyleMeta.labelId else activeStyleMeta.labelEn,
                                color = c.ink,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Text(
                                text = if (str.isIndonesian) activeStyleMeta.descId else activeStyleMeta.descEn,
                                color = c.soft,
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Icon(
                            imageVector = Icons.Rounded.KeyboardArrowDown,
                            contentDescription = null,
                            tint = c.accent,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                    DropdownMenu(
                        expanded = styleMenuOpen,
                        onDismissRequest = { styleMenuOpen = false },
                        containerColor = c.high,
                    ) {
                        AvailableUiStyles.forEach { style ->
                            val isSelected = style.id.equals(activeStyleMeta.id, ignoreCase = true)
                            DropdownMenuItem(
                                text = {
                                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Text(
                                            text = if (str.isIndonesian) style.labelId else style.labelEn,
                                            color = if (isSelected) c.accent else c.ink,
                                            fontSize = 13.5.sp,
                                            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.SemiBold,
                                        )
                                        Text(
                                            text = if (str.isIndonesian) style.descId else style.descEn,
                                            color = c.soft,
                                            fontSize = 11.sp,
                                        )
                                    }
                                },
                                trailingIcon = if (isSelected) {
                                    {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                } else null,
                                onClick = {
                                    styleMenuOpen = false
                                    onUpdateSettings { it.copy(uiStyle = style.id) }
                                },
                            )
                        }
                    }
                }
                Text(
                    text = str.uiStyleHint,
                    color = c.soft,
                    fontSize = 11.5.sp,
                )
            }
            HorizontalDivider(color = c.border)
            Column(
                modifier = Modifier.alpha(if (isDefaultAppTheme) 1f else 0.45f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(str.colorSchemeLabel, color = c.soft, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val neu = BanksalTheme.isNeumorphism
                    AvailableColorSchemes.forEach { scheme ->
                        val active = s.colorScheme.equals(scheme.id, ignoreCase = true) ||
                            (s.colorScheme.isBlank() && scheme.id == "amber")
                        val swatch = if (c.isDark) scheme.swatchDark else scheme.swatchLight
                        val tileMod = if (neu) {
                            val surface = if (active) {
                                Modifier.neuRecessed(
                                    cornerRadius = 13.dp,
                                    depth = 5.5.dp,
                                    backgroundColor = c.lowest,
                                    shadowColor = c.neuRecessShadow,
                                    highlightColor = c.neuRecessHighlight,
                                    borderColor = c.accent,
                                    borderWidth = 1.5.dp,
                                )
                            } else {
                                Modifier.neuRaised(
                                    cornerRadius = 13.dp,
                                    elevation = 5.dp,
                                    topColor = c.highest,
                                    bottomColor = c.base,
                                    shadowColor = c.neuRaiseShadow,
                                    highlightColor = c.neuRaiseHighlight,
                                    rimColor = c.neuRim,
                                    borderColor = c.border,
                                )
                            }
                            Modifier
                                .weight(1f)
                                .then(surface)
                                .clip(RoundedCornerShape(13.dp))
                                .clickable { if (isDefaultAppTheme) onUpdateSettings { it.copy(colorScheme = scheme.id) } }
                                .padding(vertical = 9.dp, horizontal = 4.dp)
                        } else {
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (active) c.accentSoft else c.lowest)
                                .border(
                                    width = if (active) 1.5.dp else 1.dp,
                                    color = if (active) c.accent else c.border,
                                    shape = RoundedCornerShape(12.dp),
                                )
                                .clickable { if (isDefaultAppTheme) onUpdateSettings { it.copy(colorScheme = scheme.id) } }
                                .padding(vertical = 8.dp, horizontal = 4.dp)
                        }
                        Column(
                            modifier = tileMod,
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(20.dp)
                                    .clip(CircleShape)
                                    .background(swatch)
                                    .border(1.dp, c.borderSolid, CircleShape),
                            )
                            Text(
                                text = if (str.isIndonesian) scheme.labelId else scheme.labelEn,
                                color = if (active) c.accent else c.soft,
                                fontSize = 10.5.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
            HorizontalDivider(color = c.border)
            ChipSettingGroup(
                label = str.appLanguageLabel,
                options = listOf("system" to str.langSystem, "id" to str.langIndonesian, "en" to str.langEnglish),
                selected = s.language,
                onSelect = { v -> onUpdateSettings { it.copy(language = v) } },
            )
            Text(
                text = str.langHint,
                color = c.soft,
                fontSize = 11.5.sp,
            )
            HorizontalDivider(color = c.border)
            SettingSwitchRow(
                title = str.autoLyricsTitle,
                subtitle = str.autoLyricsSub,
                checked = s.autoLyricsEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(autoLyricsEnabled = v) } },
                accentVault = true,
            )
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (str.isIndonesian) "Intensitas cahaya lirik" else "Lyric glow intensity",
                        color = c.soft,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "${s.lyricGlowPct.coerceIn(0, 150)}%",
                        color = c.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Slider(
                    value = s.lyricGlowPct.coerceIn(0, 150).toFloat(),
                    onValueChange = { v ->
                        val snapped = ((v / 5f).roundToInt() * 5).coerceIn(0, 150)
                        onUpdateSettings { it.copy(lyricGlowPct = snapped) }
                    },
                    valueRange = 0f..150f,
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.accent,
                        inactiveTrackColor = c.lowest,
                    ),
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (str.isIndonesian) "Blur lirik tidak aktif" else "Inactive lyric blur",
                        color = c.soft,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "${s.lyricBlurPct.coerceIn(0, 100)}%",
                        color = c.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Slider(
                    value = s.lyricBlurPct.coerceIn(0, 100).toFloat(),
                    onValueChange = { v ->
                        val snapped = ((v / 5f).roundToInt() * 5).coerceIn(0, 100)
                        onUpdateSettings { it.copy(lyricBlurPct = snapped) }
                    },
                    valueRange = 0f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.accent,
                        inactiveTrackColor = c.lowest,
                    ),
                )
            }
            ChipSettingGroup(
                label = if (str.isIndonesian) "Gaya cahaya lirik" else "Lyric glow style",
                options = listOf(
                    "word" to if (str.isIndonesian) "Per kata" else "Word",
                    "char" to if (str.isIndonesian) "Per huruf" else "Letter",
                ),
                selected = if (s.lyricGlowMode == "char") "char" else "word",
                onSelect = { v -> onUpdateSettings { it.copy(lyricGlowMode = v) } },
            )
            ChipSettingGroup(
                label = if (str.isIndonesian) "Animasi angkat lirik" else "Lyric popup lift",
                options = listOf(
                    "off" to if (str.isIndonesian) "Mati" else "Off",
                    "word" to if (str.isIndonesian) "Per kata" else "Word",
                    "char" to if (str.isIndonesian) "Per huruf" else "Letter",
                    "wave" to if (str.isIndonesian) "Ombak" else "Wave",
                ),
                selected = when (s.lyricLiftMode) {
                    "off", "char", "wave" -> s.lyricLiftMode
                    else -> "word"
                },
                onSelect = { v -> onUpdateSettings { it.copy(lyricLiftMode = v) } },
            )
            HorizontalDivider(color = c.border)
            SettingSwitchRow(
                title = str.depthAuraTitle,
                subtitle = str.depthAuraSub,
                checked = s.depthAura,
                onCheckedChange = { v -> onUpdateSettings { it.copy(depthAura = v) } },
            )
            SettingSwitchRow(
                title = str.coverGlowTitle,
                subtitle = str.coverGlowSub,
                checked = s.coverGlowEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(coverGlowEnabled = v) } },
                accentVault = true,
            )
            SettingSwitchRow(
                title = str.reduceMotionTitle,
                subtitle = str.reduceMotionSub,
                checked = s.reduceMotion,
                onCheckedChange = { v -> onUpdateSettings { it.copy(reduceMotion = v) } },
            )
        }
    }
}

@Composable
private fun SettingsPlaybackPage(
    state: MainUiState,
    onTogglePlay: () -> Unit,
    onStopPlayback: () -> Unit,
    onClearCache: () -> Unit,
    onClearStreamCache: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onStartSleepMinutes: (Int) -> Unit,
    onStartSleepEndOfTrack: () -> Unit,
    onCancelSleepTimer: () -> Unit,
    isBatteryOptimizationIgnored: Boolean,
    onRequestBatteryOptimization: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val snap = state.player.snapshot

    // Sleep Timer Card (Fase 7)
    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 20.dp,
        borderColor = if (state.sleepTimerMode != SleepTimerMode.OFF) c.accentBorder else c.border,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Timer,
                        contentDescription = null,
                        tint = if (state.sleepTimerMode != SleepTimerMode.OFF) c.accent else c.soft,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = "Sleep Timer",
                        color = c.ink,
                        fontSize = 14.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                val timerBadge = when (state.sleepTimerMode) {
                    SleepTimerMode.OFF -> str.offBadge
                    SleepTimerMode.END_OF_TRACK -> if (str.isIndonesian) "Akhir Lagu" else "End of Track"
                    SleepTimerMode.COUNTDOWN -> {
                        val m = state.sleepTimerRemainingSecs / 60
                        val sec = state.sleepTimerRemainingSecs % 60
                        String.format(java.util.Locale.US, "%02d:%02d", m, sec)
                    }
                }
                Text(
                    text = timerBadge,
                    color = if (state.sleepTimerMode != SleepTimerMode.OFF) c.accent else c.soft,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            Text(
                text = if (str.isIndonesian) {
                    "Fade-out lembut 5 detik lalu jeda otomatis & lepas USB DAC agar baterai tetap awet."
                } else {
                    "Gentle 5-second fade-out then auto-pause & release USB DAC to save battery."
                },
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf(15, 30, 45, 60).forEach { mins ->
                    val active = state.sleepTimerMode == SleepTimerMode.COUNTDOWN &&
                        state.sleepTimerRemainingSecs in ((mins - 1) * 60 + 1)..(mins * 60)
                    PillChip(
                        label = "${mins}m",
                        active = active,
                        onClick = { onStartSleepMinutes(mins) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PillChip(
                    label = if (str.isIndonesian) "Akhir Lagu Ini" else "End of Track",
                    active = state.sleepTimerMode == SleepTimerMode.END_OF_TRACK,
                    onClick = onStartSleepEndOfTrack,
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    label = if (str.isIndonesian) "Matikan" else "Turn Off",
                    active = state.sleepTimerMode == SleepTimerMode.OFF,
                    onClick = onCancelSleepTimer,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }

    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 20.dp,
        borderColor = if (isBatteryOptimizationIgnored) c.vaultBorder else c.accentBorder,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.BatteryChargingFull,
                        contentDescription = null,
                        tint = if (isBatteryOptimizationIgnored) c.vault else c.accent,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = str.backgroundPermHeading,
                        color = c.ink,
                        fontSize = 14.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                Text(
                    text = if (isBatteryOptimizationIgnored) str.backgroundPermGranted else str.backgroundPermRestricted,
                    color = if (isBatteryOptimizationIgnored) c.vault else c.accent,
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            Text(
                text = str.backgroundPermSub,
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
            if (!isBatteryOptimizationIgnored) {
                Button(
                    onClick = onRequestBatteryOptimization,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(42.dp),
                    shape = RoundedCornerShape(13.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                ) {
                    Text(str.backgroundPermRequestBtn, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = str.streamCacheTitle,
                    color = c.ink,
                    fontSize = 14.5.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                Text(
                    text = "${state.settings.streamPrefetchSecs}s",
                    color = c.accent,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            Text(
                text = str.streamCacheSub,
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
            Text(
                text = str.streamBufferValueLabel(state.settings.streamPrefetchSecs),
                color = c.ink,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Slider(
                value = state.settings.streamPrefetchSecs.toFloat(),
                onValueChange = { v ->
                    onUpdateSettings { it.copy(streamPrefetchSecs = v.toInt().coerceIn(2, 30)) }
                },
                valueRange = 2f..30f,
                steps = 27,
            )
            Text(
                text = "${str.streamCacheLimitLabel}: ${state.settings.streamCacheMaxMb} MB",
                color = c.ink,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf(128, 256, 512, 1024).forEach { mb ->
                    PillChip(
                        label = "$mb MB",
                        active = state.settings.streamCacheMaxMb == mb,
                        onClick = { onUpdateSettings { it.copy(streamCacheMaxMb = mb) } },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            SettingSwitchRow(
                title = str.streamCacheEnabledTitle,
                subtitle = str.streamCacheEnabledSub,
                checked = state.settings.streamCacheEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(streamCacheEnabled = v) } },
            )
            Text(
                text = str.streamCacheUsedLabel(
                    state.streamCacheStats.entries,
                    formatBytes(state.streamCacheStats.bytesUsed),
                ),
                color = c.soft,
                fontSize = 12.sp,
            )
            BanksalActionButton(
                text = str.streamClearCacheBtn,
                onClick = onClearStreamCache,
                enabled = state.streamCacheStats.bytesUsed > 0L || state.streamCacheStats.entries > 0,
                danger = true,
                modifier = Modifier.fillMaxWidth(),
                height = 42.dp,
            )
        }
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            SettingSwitchRow(
                title = str.rememberPositionTitle,
                subtitle = str.rememberPositionSub,
                checked = state.settings.rememberTrackPosition,
                onCheckedChange = { v -> onUpdateSettings { it.copy(rememberTrackPosition = v) } },
            )
        }
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(str.playbackControlHeading, color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)
            Text(
                text = str.playbackControlSub,
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BanksalActionButton(
                    text = if (snap.isPlaying) str.pauseBtn else str.playBtn,
                    icon = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    onClick = onTogglePlay,
                    primary = true,
                    modifier = Modifier.weight(1f),
                    height = 44.dp,
                    cornerRadius = 13.dp,
                )
                BanksalActionButton(
                    text = str.stopAndReleaseBtn,
                    icon = Icons.Rounded.Stop,
                    onClick = onStopPlayback,
                    danger = true,
                    modifier = Modifier.weight(1f),
                    height = 44.dp,
                    cornerRadius = 13.dp,
                )
            }
        }
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            val softCap = 2L * 1024L * 1024L * 1024L
            BanksalMeterBar(
                label = str.offlineCacheLabel(state.offlineEntries.size),
                valueText = formatBytes(state.offlineTotalBytes),
                ratio = (state.offlineTotalBytes.toFloat() / softCap.toFloat()).coerceIn(0f, 1f),
                fillColor = c.vault,
            )
            BanksalActionButton(
                text = str.clearEntireCacheBtn,
                onClick = onClearCache,
                enabled = state.offlineEntries.isNotEmpty(),
                danger = true,
                modifier = Modifier.fillMaxWidth(),
                height = 42.dp,
            )
        }
    }
}

@Composable
private fun SettingsCrashReportsPage() {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val context = LocalContext.current
    var crashEnabled by remember { mutableStateOf(CrashLogStore.isEnabled(context)) }
    var crashLog by remember { mutableStateOf(CrashLogStore.readLastCrash(context)) }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(str.crashTitle, color = c.ink, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold)
            Text(str.crashSub, color = c.soft, fontSize = 12.sp, lineHeight = 17.sp)
            SettingSwitchRow(
                title = str.crashToggleTitle,
                subtitle = str.crashToggleSub,
                checked = crashEnabled,
                onCheckedChange = { v ->
                    crashEnabled = v
                    CrashLogStore.setEnabled(context, v)
                },
            )
            if (crashLog.isNullOrBlank()) {
                Text(str.crashNoLog, color = c.soft, fontSize = 12.sp)
            } else {
                BanksalActionButton(
                    text = str.crashShareBtn,
                    onClick = {
                        val send = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_SUBJECT, str.shareCrashSubject)
                            putExtra(Intent.EXTRA_TEXT, crashLog)
                        }
                        context.startActivity(Intent.createChooser(send, str.crashShareBtn))
                    },
                    modifier = Modifier.fillMaxWidth(),
                    height = 42.dp,
                )
                BanksalActionButton(
                    text = str.crashClearBtn,
                    onClick = {
                        CrashLogStore.clear(context)
                        crashLog = null
                    },
                    danger = true,
                    modifier = Modifier.fillMaxWidth(),
                    height = 42.dp,
                )
            }
        }
    }
}

@Composable
private fun SettingsAboutPage(
    state: MainUiState,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit = {},
    onStopPlayback: () -> Unit = {},
    onBillingSettled: () -> Unit = {},
    onOpenAnnouncements: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isId = str.isIndonesian
    val uriHandler = LocalUriHandler.current
    var showQrisDialog by remember { mutableStateOf(false) }

    BanksalUpdatesAndGuideCard(
        settings = state.settings,
        onUpdateSettings = onUpdateSettings,
        onOpenAnnouncements = onOpenAnnouncements,
        onReplayGuide = {
            onUpdateSettings {
                it.copy(onboardingCompleted = false, seenPageGuides = emptyList())
            }
        },
        onStopBeforeInstall = onStopPlayback,
    )

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            PipelineSpecRow(if (isId) "Nama Aplikasi" else "App Name", "BANKSAL Player")
            HorizontalDivider(color = c.border)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { uriHandler.openUri("https://github.com/efzynx") },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(if (isId) "Pengelola" else "Maintainer", color = c.soft, fontSize = 12.5.sp)
                Text("efzynx", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
            HorizontalDivider(color = c.border)
            PipelineSpecRow(if (isId) "Versi" else "Version", "v${state.appVersion}")
            HorizontalDivider(color = c.border)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { uriHandler.openUri("https://github.com/efzynx/banksal-player") },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(if (isId) "Repositori" else "Repository", color = c.soft, fontSize = 12.5.sp)
                Text("github.com/efzynx/banksal-player", color = c.accent, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
            HorizontalDivider(color = c.border)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { uriHandler.openUri("https://banksal.my.id") },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(if (isId) "Web Resmi" else "Official Web", color = c.soft, fontSize = 12.5.sp)
                Text("banksal.my.id", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
        }
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = if (isId) "Dukung & Donasi" else "Support & Donate",
                color = c.ink,
                fontSize = 14.5.sp,
                fontWeight = FontWeight.ExtraBold,
            )
            if (state.account != null) {
                Button(
                    onClick = { showQrisDialog = true },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(44.dp),
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                ) {
                    Text(
                        text = "QRIS Direct",
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = { uriHandler.openUri("https://saweria.co/efzynx") },
                    modifier = Modifier.weight(1f).height(42.dp),
                    shape = RoundedCornerShape(12.dp),
                ) {
                    Text("Saweria", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
                OutlinedButton(
                    onClick = { uriHandler.openUri("https://ko-fi.com/efzynx") },
                    modifier = Modifier.weight(1f).height(42.dp),
                    shape = RoundedCornerShape(12.dp),
                ) {
                    Text("Ko-fi", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
                OutlinedButton(
                    onClick = { uriHandler.openUri("https://trakteer.id/efzyn") },
                    modifier = Modifier.weight(1f).height(42.dp),
                    shape = RoundedCornerShape(12.dp),
                ) {
                    Text("Trakteer", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
            }
        }
    }

    if (showQrisDialog && state.account != null) {
        BillingDialog(
            accountId = state.account.id.ifBlank { state.profileUser?.id?.toString().orEmpty() },
            initialEmail = state.profileUser?.email.orEmpty(),
            onDismiss = { showQrisDialog = false },
            onSettled = onBillingSettled,
        )
    }
}

@Composable
private fun ChipSettingGroup(
    label: String,
    options: List<Pair<String, String>>,
    selected: String,
    onSelect: (String) -> Unit,
) {
    val c = BanksalTheme.colors
    val gap = if (BanksalTheme.isNeumorphism) 8.dp else 6.dp
    Column(verticalArrangement = Arrangement.spacedBy(gap)) {
        Text(label, color = c.soft, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(gap),
        ) {
            options.forEach { (value, title) ->
                PillChip(
                    label = title,
                    active = selected == value,
                    onClick = { onSelect(value) },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}
