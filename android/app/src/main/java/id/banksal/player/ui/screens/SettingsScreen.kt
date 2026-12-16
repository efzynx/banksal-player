package id.banksal.player.ui.screens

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
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlayCircleOutline
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SdStorage
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.Usb
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.AppSettings
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatHzKhz
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.SettingsSubpage
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.BanksalMeterBar
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.PipelineSpecRow
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.components.SettingSwitchRow
import id.banksal.player.ui.components.SettingsCategoryRow
import id.banksal.player.ui.theme.BanksalTheme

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
    onLogout: () -> Unit,
) {
    val scroll = rememberScrollState()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(scroll)
            .padding(horizontal = 16.dp)
            .padding(bottom = 172.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        when (state.settingsSubpage) {
            SettingsSubpage.ROOT -> SettingsRoot(
                state = state,
                onNavigateSubpage = onNavigateSubpage,
                onLogout = onLogout,
            )

            SettingsSubpage.AUDIO -> SettingsAudioPage(
                state = state,
                onUpdateSettings = onUpdateSettings,
                onSelectDac = onSelectDac,
                onRefreshDac = onRefreshDac,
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
            )

            SettingsSubpage.ABOUT -> SettingsAboutPage(state = state)
        }
    }
}

@Composable
private fun SettingsRoot(
    state: MainUiState,
    onNavigateSubpage: (SettingsSubpage) -> Unit,
    onLogout: () -> Unit,
) {
    val c = BanksalTheme.colors
    val acct = state.account
    val q = state.vaultQuota
    val snap = state.player.snapshot
    val s = state.settings

    // Account + Vault Quota Card
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .background(c.accentSoft),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Person,
                        contentDescription = null,
                        tint = c.accent,
                        modifier = Modifier.size(24.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = acct?.username?.ifBlank { "Akun BANKSAL" } ?: "Belum masuk",
                        color = c.ink,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "${acct?.serverUrl.orEmpty()} · ${acct?.tier.orEmpty()}",
                        color = c.soft,
                        fontSize = 11.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                RoundIconButton(
                    icon = Icons.AutoMirrored.Rounded.Logout,
                    contentDescription = "Keluar akun",
                    onClick = onLogout,
                    size = 38.dp,
                )
            }

            val quotaRatio = if (q.quotaBytes > 0) {
                (q.usedBytes.toFloat() / q.quotaBytes.toFloat()).coerceIn(0f, 1f)
            } else 0f
            BanksalMeterBar(
                label = "Kuota Vault",
                valueText = if (q.quotaBytes > 0) {
                    "${formatBytes(q.usedBytes)} / ${formatBytes(q.quotaBytes)}"
                } else {
                    formatBytes(q.usedBytes)
                },
                ratio = quotaRatio,
                fillColor = c.vault,
            )
        }
    }

    val themeLabel = when (s.theme) {
        "dark" -> "Hi-Fi Dark"
        "light" -> "Retro Sage"
        else -> "Otomatis"
    }

    SettingsCategoryRow(
        icon = Icons.Rounded.Headphones,
        title = "Audio & USB DAC",
        subtitle = "Bit-Perfect USB Direct, PCM, buffer, ReplayGain",
        badge = if (snap.bitPerfectActive) "Bit-Perfect" else if (s.exclusiveBitPerfect) "USB Siap" else "Shared",
        badgeActive = snap.bitPerfectActive,
        onClick = { onNavigateSubpage(SettingsSubpage.AUDIO) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.GraphicEq,
        title = "Audio Pipeline",
        subtitle = "${snap.outputApi} · ${formatHzKhz(snap.outputSampleRate)} · ${snap.outputFormat}",
        badge = if (snap.bitPerfectActive) "1:1" else "Live",
        badgeActive = snap.bitPerfectActive,
        onClick = { onNavigateSubpage(SettingsSubpage.PIPELINE) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.SdStorage,
        title = "Musik Lokal",
        subtitle = if (s.localMusicEnabled) state.localScanStatus else "Dinonaktifkan",
        badge = if (s.localMusicEnabled) "${state.localTracks.size} lagu" else "Mati",
        badgeActive = s.localMusicEnabled && state.localTracks.isNotEmpty(),
        onClick = { onNavigateSubpage(SettingsSubpage.LOCAL) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.Palette,
        title = "Tampilan & Tema",
        subtitle = "Adaptif sistem, Hi-Fi Dark, Retro Sage, gerak",
        badge = themeLabel,
        onClick = { onNavigateSubpage(SettingsSubpage.APPEARANCE) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.PlayCircleOutline,
        title = "Pemutaran & Cache",
        subtitle = "Kontrol darurat, lepas USB DAC, cache FLAC",
        badge = formatBytes(state.offlineTotalBytes),
        onClick = { onNavigateSubpage(SettingsSubpage.PLAYBACK) },
    )
    SettingsCategoryRow(
        icon = Icons.Rounded.Info,
        title = "Tentang BANKSAL",
        subtitle = "Native Kotlin Compose + Rust Core Audio Engine",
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
) {
    val c = BanksalTheme.colors
    val s = state.settings
    val snap = state.player.snapshot

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text("Mode Bit-Perfect & Output", color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)

            SettingSwitchRow(
                title = "Exclusive Bit-Perfect",
                subtitle = "Bypass AudioFlinger Android langsung ke USB-OTG DAC (UAC1/UAC2) atau AAudio MMAP Exclusive. Mematikan otomatis melepas DAC kembali ke OS.",
                checked = s.exclusiveBitPerfect,
                onCheckedChange = { v -> onUpdateSettings { it.copy(exclusiveBitPerfect = v) } },
                accentVault = true,
            )
            SettingSwitchRow(
                title = "Kontrol Volume Aplikasi",
                subtitle = "Aktifkan bila USB DAC tidak memiliki tombol/knob volume fisik saat Bit-Perfect aktif.",
                checked = s.bitPerfectAppVolume,
                onCheckedChange = { v -> onUpdateSettings { it.copy(bitPerfectAppVolume = v) } },
            )
            SettingSwitchRow(
                title = "Gapless playback",
                subtitle = "Transisi antar lagu tanpa jeda sunyi.",
                checked = s.gaplessPlayback,
                onCheckedChange = { v -> onUpdateSettings { it.copy(gaplessPlayback = v) } },
            )
            Text(
                text = "Output aktif: ${snap.outputApi} · ${snap.outputDevice.ifBlank { "Otomatis" }}",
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
                Text("Perangkat Output & USB DAC", color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)
                OutlinedButton(
                    onClick = onRefreshDac,
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, c.borderSolid),
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Pindai", fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                }
            }

            if (state.dacDevices.isEmpty()) {
                Text(
                    text = "Belum ada perangkat DAC terdeteksi. Hubungkan USB DAC lalu tekan Pindai.",
                    color = c.soft,
                    fontSize = 12.sp,
                )
            } else {
                state.dacDevices.forEach { dev ->
                    val selected = s.directDacDevice == dev.hwId
                    BanksalCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { onSelectDac(dev.hwId) },
                        radius = 14.dp,
                        borderColor = if (selected) c.vault else c.border,
                        borderWidth = if (selected) 1.6.dp else 1.dp,
                        elevation = 0.dp,
                        backgroundColor = if (selected) c.surface else c.lowest,
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 11.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(36.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (selected) c.vaultSoft else c.base),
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
                                    contentDescription = "Terpilih",
                                    tint = c.vault,
                                    modifier = Modifier.size(20.dp),
                                )
                            } else {
                                Box(
                                    modifier = Modifier
                                        .size(18.dp)
                                        .border(1.5.dp, c.borderSolid, CircleShape),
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
            Text("Teknikalitas Audio Lanjutan", color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)

            ChipSettingGroup(
                label = "Format PCM Android",
                options = listOf("auto" to "Auto", "i16" to "16-bit", "i32" to "32-bit", "f32" to "Float32"),
                selected = s.androidPcmFormat,
                onSelect = { v -> onUpdateSettings { it.copy(androidPcmFormat = v) } },
            )
            ChipSettingGroup(
                label = "Mode Performa AAudio",
                options = listOf("low_latency" to "Low Latency", "none" to "Balanced", "power_saving" to "Hemat"),
                selected = s.androidPerfMode,
                onSelect = { v -> onUpdateSettings { it.copy(androidPerfMode = v) } },
            )
            ChipSettingGroup(
                label = "Mode Channel",
                options = listOf("auto" to "Auto", "stereo" to "Stereo", "mono" to "Mono"),
                selected = s.channelMode,
                onSelect = { v -> onUpdateSettings { it.copy(channelMode = v) } },
            )
            ChipSettingGroup(
                label = "Ukuran Buffer",
                options = listOf("32" to "32 ms", "64" to "64 ms", "128" to "128 ms", "256" to "256 ms"),
                selected = s.bufferMs.toString(),
                onSelect = { v -> onUpdateSettings { it.copy(bufferMs = v.toIntOrNull() ?: 64) } },
            )
            ChipSettingGroup(
                label = "ReplayGain",
                options = listOf("off" to "Mati", "track" to "Track", "album" to "Album"),
                selected = s.replayGainMode,
                onSelect = { v -> onUpdateSettings { it.copy(replayGainMode = v) } },
            )
        }
    }
}

@Composable
private fun SettingsPipelinePage(
    state: MainUiState,
    onOpenAudio: () -> Unit,
) {
    val c = BanksalTheme.colors
    val snap = state.player.snapshot

    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 20.dp,
        borderColor = if (snap.bitPerfectActive) c.vaultBorder else c.border,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Diagnostik Audio Live", color = c.ink, fontSize = 15.sp, fontWeight = FontWeight.ExtraBold)
                Text(
                    text = if (snap.bitPerfectActive) "Bit-Perfect" else "Shared",
                    color = if (snap.bitPerfectActive) c.vault else c.soft,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            if (snap.bitPerfectReason.isNotBlank()) {
                Text(snap.bitPerfectReason, color = c.soft, fontSize = 12.sp, lineHeight = 17.sp)
            }
            HorizontalDivider(color = c.border)
            PipelineSpecRow(
                label = "Sumber",
                value = "${snap.codecName} · ${snap.sourceBitDepth}-bit / ${formatHzKhz(snap.sampleRate)} · ${snap.channels}ch",
            )
            PipelineSpecRow(
                label = "Bitrate PCM",
                value = if (snap.pcmDataRateKbps > 0) "${snap.pcmDataRateKbps} kbps (PCM Uncompressed)" else "—",
            )
            PipelineSpecRow(
                label = "Output HAL",
                value = "${snap.outputApi} · ${snap.outputDevice.ifBlank { "Auto" }} · ${formatHzKhz(snap.outputSampleRate)} · ${snap.outputFormat}",
                highlight = snap.bitPerfectActive,
            )
            PipelineSpecRow(
                label = "Resampling",
                value = if (snap.resampling) "Aktif" else "Tidak (1:1 Native ${formatHzKhz(snap.outputSampleRate)})",
                highlight = !snap.resampling && snap.outputSampleRate > 0,
            )
            PipelineSpecRow("Mixer OS", snap.osMixerStatus, highlight = snap.bitPerfectActive)
            PipelineSpecRow("Volume", snap.volumeStatus)
            PipelineSpecRow("Buffer", "${snap.bufferMs} ms (${snap.bufferFrames} frames)")
            Spacer(Modifier.height(4.dp))
            Button(
                onClick = onOpenAudio,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                shape = RoundedCornerShape(14.dp),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Text("Buka Pengaturan Audio & USB DAC", fontWeight = FontWeight.Bold)
            }
        }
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
                title = "Baca Musik Lokal",
                subtitle = "Pindai FLAC, WAV, ALAC, M4A, MP3, Opus, OGG dari penyimpanan perangkat lengkap dengan cover & lirik .lrc.",
                checked = s.localMusicEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(localMusicEnabled = v) } },
                accentVault = true,
            )

            ChipSettingGroup(
                label = "Sumber Folder",
                options = listOf("auto" to "Otomatis (Music/Download)", "custom" to "Folder Pilihan"),
                selected = s.localMusicMode,
                onSelect = { v -> onUpdateSettings { it.copy(localMusicMode = v) } },
            )

            if (s.localMusicMode == "custom") {
                Button(
                    onClick = onPickLocalFolder,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(44.dp),
                    shape = RoundedCornerShape(13.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = c.base, contentColor = c.ink),
                    border = BorderStroke(1.dp, c.accentBorder),
                ) {
                    Icon(Icons.Rounded.FolderOpen, contentDescription = null, tint = c.accent, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Pilih Folder (Android)", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                }

                OutlinedTextField(
                    value = folderDraft,
                    onValueChange = {
                        folderDraft = it
                        onUpdateSettings { st -> st.copy(localMusicFolder = it) }
                    },
                    label = { Text("Path folder musik") },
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
                title = "Abaikan audio berdurasi pendek",
                subtitle = "Jangan tampilkan rekaman suara, notifikasi, atau klip di bawah batas detik.",
                checked = s.localSkipShortEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(localSkipShortEnabled = v) } },
            )

            if (s.localSkipShortEnabled) {
                ChipSettingGroup(
                    label = "Batas Durasi Minimum",
                    options = listOf("30" to "30 dtk", "45" to "45 dtk", "60" to "60 dtk"),
                    selected = s.localMinDurationSecs.toString(),
                    onSelect = { v -> onUpdateSettings { it.copy(localMinDurationSecs = v.toIntOrNull() ?: 45) } },
                )
            }

            Text(
                text = state.localScanStatus,
                color = c.soft,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )

            Button(
                onClick = onScanLocalMusic,
                enabled = s.localMusicEnabled,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(46.dp),
                shape = RoundedCornerShape(14.dp),
                colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
            ) {
                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("Pindai Musik Lokal Sekarang", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun SettingsAppearancePage(
    state: MainUiState,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
) {
    val c = BanksalTheme.colors
    val s = state.settings

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            ChipSettingGroup(
                label = "Tema Aplikasi",
                options = listOf("system" to "Otomatis", "dark" to "Hi-Fi Dark", "light" to "Retro Sage"),
                selected = s.theme,
                onSelect = { v -> onUpdateSettings { it.copy(theme = v) } },
            )
            Text(
                text = "Mode Otomatis mengikuti tema gelap/terang perangkat Android secara langsung.",
                color = c.soft,
                fontSize = 11.5.sp,
            )
            HorizontalDivider(color = c.border)
            SettingSwitchRow(
                title = "Latar aura adaptif",
                subtitle = "Kilau warna lembut di bagian atas pemutar layar penuh.",
                checked = s.depthAura,
                onCheckedChange = { v -> onUpdateSettings { it.copy(depthAura = v) } },
            )
            SettingSwitchRow(
                title = "Kurangi animasi",
                subtitle = "Matikan transisi scroll halus pada lirik dan panel.",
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
) {
    val c = BanksalTheme.colors
    val snap = state.player.snapshot

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Kontrol Pemutaran & USB DAC", color = c.ink, fontSize = 14.5.sp, fontWeight = FontWeight.ExtraBold)
            Text(
                text = "Menekan Hentikan akan segera menghentikan pemutaran dan melepas USB DAC kembali ke kernel Android agar aplikasi lain bisa langsung mengeluarkan suara.",
                color = c.soft,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Button(
                    onClick = onTogglePlay,
                    modifier = Modifier
                        .weight(1f)
                        .height(44.dp),
                    shape = RoundedCornerShape(13.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                ) {
                    Icon(
                        imageVector = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(if (snap.isPlaying) "Jeda" else "Putar", fontWeight = FontWeight.Bold)
                }
                OutlinedButton(
                    onClick = onStopPlayback,
                    modifier = Modifier
                        .weight(1f)
                        .height(44.dp),
                    shape = RoundedCornerShape(13.dp),
                    border = BorderStroke(1.dp, c.error.copy(alpha = 0.6f)),
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = c.error),
                ) {
                    Icon(Icons.Rounded.Stop, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Hentikan & Lepas", fontWeight = FontWeight.Bold, maxLines = 1)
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
            val softCap = 2L * 1024L * 1024L * 1024L
            BanksalMeterBar(
                label = "Cache FLAC Offline (${state.offlineEntries.size} lagu)",
                valueText = formatBytes(state.offlineTotalBytes),
                ratio = (state.offlineTotalBytes.toFloat() / softCap.toFloat()).coerceIn(0f, 1f),
                fillColor = c.vault,
            )
            OutlinedButton(
                onClick = onClearCache,
                enabled = state.offlineEntries.isNotEmpty(),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(42.dp),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.dp, c.borderSolid),
                colors = ButtonDefaults.outlinedButtonColors(contentColor = c.error),
            ) {
                Text("Bersihkan Seluruh Cache", fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun SettingsAboutPage(state: MainUiState) {
    val c = BanksalTheme.colors
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("BANKSAL Player", color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold)
            Text("Versi ${state.appVersion} · Android Native (arm64-v8a)", color = c.accent, fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            HorizontalDivider(color = c.border)
            PipelineSpecRow("UI Layer", "Kotlin Jetpack Compose + Material 3")
            PipelineSpecRow("Audio Engine", "Rust banksal-core (Symphonia FLAC/ALAC/WAV)")
            PipelineSpecRow("Bit-Perfect", "Pure Rust USB-OTG UAC1/UAC2 + Oboe/AAudio")
            PipelineSpecRow("Background", "Android Foreground MediaSessionCompat")
            PipelineSpecRow("Storage", "SQLite Offline Cache + SAF Local Scanner")
        }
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
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, color = c.soft, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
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
