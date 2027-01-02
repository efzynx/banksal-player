package id.banksal.player.ui.components

import android.widget.Toast
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.BuildConfig
import id.banksal.player.core.AppSettings
import id.banksal.player.core.AppUpdater
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.UpdateCheckResultDto
import id.banksal.player.core.UpdateProgressDto
import id.banksal.player.core.formatBytes
import id.banksal.player.ui.theme.BanksalTheme
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Airwave waveform seekbar: renders real amplitude bars when extracted from a local/cached
 * track, and falls back to a clean linear slider for uncached streams (no fabricated waveforms).
 */
@Composable
fun AirwaveWaveformSeekbar(
    progress: Float,
    amplitudes: FloatArray?,
    onSeekFraction: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    if (amplitudes == null || amplitudes.isEmpty()) {
        Slider(
            value = progress.coerceIn(0f, 1f),
            onValueChange = onSeekFraction,
            modifier = modifier.fillMaxWidth(),
            colors = SliderDefaults.colors(
                thumbColor = c.accent,
                activeTrackColor = c.accent,
                inactiveTrackColor = c.borderSolid,
            ),
        )
        return
    }
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(36.dp)
            .clickable { onSeekFraction(progress.coerceIn(0f, 1f)) },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.fillMaxWidth().height(28.dp)) {
            val count = amplitudes.size.coerceAtMost(48)
            val gap = 3.dp.toPx()
            val barW = ((size.width - gap * (count - 1)) / count).coerceAtLeast(2f)
            val activeBars = (progress.coerceIn(0f, 1f) * count).toInt()
            for (i in 0 until count) {
                val amp = amplitudes[i].coerceIn(0.18f, 1f)
                val barH = size.height * amp
                val x = i * (barW + gap)
                val y = (size.height - barH) / 2f
                drawRoundRect(
                    color = if (i <= activeBars) c.accent else c.borderSolid,
                    topLeft = Offset(x, y),
                    size = Size(barW, barH),
                    cornerRadius = CornerRadius(barW / 2f, barW / 2f),
                )
            }
        }
    }
}

@Composable
fun BanksalUpdatesAndGuideCard(
    settings: AppSettings,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onOpenAnnouncements: () -> Unit,
    onReplayGuide: () -> Unit,
    onStopBeforeInstall: () -> Unit,
) {
    val c = BanksalTheme.colors
    val en = !BanksalTheme.strings.isIndonesian
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var checking by remember { mutableStateOf(false) }
    var downloading by remember { mutableStateOf(false) }
    var checkResult by remember { mutableStateOf<UpdateCheckResultDto?>(null) }
    var dlProgress by remember { mutableStateOf(UpdateProgressDto()) }
    var pendingSwitch by remember { mutableStateOf<String?>(null) }
    var checkGen by remember { mutableStateOf(0) }
    var cancelRequested by remember { mutableStateOf(false) }

    LaunchedEffect(downloading) {
        while (downloading) {
            val prog = withContext(Dispatchers.IO) {
                BanksalNativeBridge.getUpdateProgress().getOrNull()
            }
            if (prog != null) dlProgress = prog
            delay(180)
        }
    }

    if (pendingSwitch != null) {
        val target = pendingSwitch!!
        val toBeta = target == "beta"
        AlertDialog(
            onDismissRequest = { pendingSwitch = null },
            containerColor = c.surface,
            title = {
                Text(
                    if (toBeta) {
                        if (en) "Switch to Beta Channel?" else "Pindah ke Channel Beta?"
                    } else if (en) {
                        "Switch to Stable Channel?"
                    } else {
                        "Pindah ke Channel Stable?"
                    },
                    color = c.ink,
                )
            },
            text = {
                Text(
                    if (toBeta) {
                        if (en) {
                            "Beta is strictly separated from Stable and only shows pre-releases. It may contain bugs. Return to Stable manually anytime."
                        } else {
                            "Beta dipisahkan ketat dari Stable dan hanya menampilkan pre-release. Versi Beta berisiko memiliki bug. Kembali ke Stable harus manual."
                        }
                    } else if (en) {
                        "Stable only shows vX.Y.Z releases. Android blocks in-place downgrades: if you are on a newer Beta, wait for a higher Stable release or uninstall first."
                    } else {
                        "Stable hanya menampilkan rilis vX.Y.Z. Android melarang downgrade langsung: jika sedang memakai Beta lebih baru, tunggu rilis Stable lebih tinggi atau uninstall dulu."
                    },
                    color = c.soft,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    if (downloading) {
                        pendingSwitch = null
                        return@TextButton
                    }
                    pendingSwitch = null
                    checkResult = null
                    onUpdateSettings { it.copy(updateChannel = target, skippedUpdateTag = "") }
                    val myGen = ++checkGen
                    scope.launch {
                        checking = true
                        val res = withContext(Dispatchers.IO) {
                            BanksalNativeBridge.checkAppUpdate(target, true, BuildConfig.VERSION_NAME).getOrNull()
                        }
                        if (myGen == checkGen) {
                            checkResult = res
                            checking = false
                        }
                    }
                }) {
                    Text(if (en) "Confirm" else "Lanjutkan", color = c.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingSwitch = null }) {
                    Text(if (en) "Cancel" else "Batal", color = c.soft)
                }
            },
        )
    }

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
        Text(
            if (en) "Updates & Guide" else "Pembaruan & Panduan",
            color = c.ink,
            fontSize = 14.sp,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "v${BuildConfig.VERSION_NAME} · ${settings.updateChannel.uppercase()}",
            color = c.soft,
            fontSize = 11.5.sp,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PillChip(
                label = "Stable",
                active = settings.updateChannel != "beta",
                onClick = { if (!downloading && settings.updateChannel == "beta") pendingSwitch = "stable" },
            )
            PillChip(
                label = "Beta",
                active = settings.updateChannel == "beta",
                onClick = { if (!downloading && settings.updateChannel != "beta") pendingSwitch = "beta" },
            )
            OutlinedButton(
                enabled = !downloading,
                onClick = {
                    val myGen = ++checkGen
                    val targetCh = settings.updateChannel
                    scope.launch {
                        checking = true
                        val res = withContext(Dispatchers.IO) {
                            BanksalNativeBridge.checkAppUpdate(targetCh, true, BuildConfig.VERSION_NAME).getOrNull()
                        }
                        if (myGen == checkGen) {
                            checkResult = res
                            checking = false
                        }
                    }
                },
            ) {
                Text(
                    if (checking) {
                        if (en) "Checking…" else "Mengecek…"
                    } else if (en) {
                        "Check now"
                    } else {
                        "Cek sekarang"
                    },
                    fontSize = 12.sp,
                )
            }
        }
        checkResult?.let { res ->
            val msg = when (res.status) {
                "update_available" -> if (en) "Update available: ${res.release?.tagName}" else "Pembaruan tersedia: ${res.release?.tagName}"
                "installed_newer_than_channel" -> if (en) {
                    "Installed version is newer than this channel (Android blocks in-place downgrade)."
                } else {
                    "Versi terpasang lebih baru dari channel ini (Android melarang downgrade langsung)."
                }
                "asset_unavailable" -> if (en) {
                    "Release found, but APK or minisign signature is missing."
                } else {
                    "Rilis ditemukan, namun APK atau tanda tangan minisign belum lengkap."
                }
                "rate_limited" -> if (en) "GitHub API rate limit reached." else "Batas API GitHub tercapai."
                "error" -> res.message
                else -> if (en) "You are up to date." else "Anda sudah memakai versi terbaru."
            }
            Text(msg, color = c.soft, fontSize = 12.sp)
            if (!res.signatureReady) {
                Text(
                    if (en) "minisign public key is not yet embedded; in-app install is fail-closed."
                    else "Public key minisign belum ditanam; install otomatis ditahan (fail-closed).",
                    color = c.error,
                    fontSize = 11.sp,
                )
            }
            val rel = res.release
            if (res.status == "update_available" && rel != null && rel.tagName != settings.skippedUpdateTag) {
                if (downloading) {
                    val frac = if (dlProgress.totalBytes > 0L) {
                        (dlProgress.downloadedBytes.toFloat() / dlProgress.totalBytes.toFloat()).coerceIn(0f, 1f)
                    } else 0f
                    LinearProgressIndicator(
                        progress = { frac },
                        modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)),
                        color = c.accent,
                        trackColor = c.lowest,
                    )
                    Text(
                        "${dlProgress.stage} · ${formatBytes(dlProgress.downloadedBytes)} / ${formatBytes(dlProgress.totalBytes)}",
                        color = c.soft,
                        fontSize = 11.sp,
                    )
                    OutlinedButton(onClick = {
                        cancelRequested = true
                        scope.launch(Dispatchers.IO) { BanksalNativeBridge.cancelAppUpdate() }
                    }) {
                        Text(if (en) "Cancel" else "Batal")
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = {
                                if (!AppUpdater.canInstallPackages(ctx)) {
                                    Toast.makeText(
                                        ctx,
                                        if (en) "Allow installing unknown apps first."
                                        else "Izinkan pemasangan aplikasi dari sumber ini terlebih dahulu.",
                                        Toast.LENGTH_LONG,
                                    ).show()
                                    runCatching { ctx.startActivity(AppUpdater.unknownSourcesSettingsIntent(ctx)) }
                                    return@Button
                                }
                                cancelRequested = false
                                val activeCh = settings.updateChannel
                                downloading = true
                                scope.launch {
                                    val dest = AppUpdater.updatesDir(ctx).absolutePath
                                    val dl = withContext(Dispatchers.IO) {
                                        BanksalNativeBridge.downloadAppUpdate(rel, dest)
                                    }
                                    downloading = false
                                    if (cancelRequested || activeCh != settings.updateChannel) {
                                        return@launch
                                    }
                                    dl.onSuccess { path ->
                                        val apk = File(path)
                                        val verify = AppUpdater.verifyApkMatchesInstalledApp(ctx, apk)
                                        if (verify.isFailure) {
                                            runCatching { apk.delete() }
                                            Toast.makeText(ctx, verify.exceptionOrNull()?.message ?: "APK invalid", Toast.LENGTH_LONG).show()
                                            return@onSuccess
                                        }
                                        onStopBeforeInstall()
                                        AppUpdater.launchApkInstaller(ctx, apk).onFailure { err ->
                                            Toast.makeText(ctx, err.message ?: "Install failed", Toast.LENGTH_LONG).show()
                                        }
                                    }.onFailure { err ->
                                        Toast.makeText(ctx, err.message ?: "Download failed", Toast.LENGTH_LONG).show()
                                    }
                                }
                            },
                            colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                        ) {
                            Text(if (en) "Download & Install" else "Unduh & Pasang", fontSize = 12.sp)
                        }
                        OutlinedButton(onClick = {
                            onUpdateSettings { it.copy(skippedUpdateTag = rel.tagName) }
                        }) {
                            Text(if (en) "Skip" else "Lewati", fontSize = 12.sp)
                        }
                    }
                }
            }
        }
        HorizontalDivider(color = c.border)
        SettingSwitchRow(
            title = if (en) "Auto-check updates" else "Cek pembaruan otomatis",
            subtitle = if (en) "Check only your selected release channel." else "Hanya memeriksa channel rilis pilihan Anda.",
            checked = settings.autoCheckUpdates,
            onCheckedChange = { onUpdateSettings { s -> s.copy(autoCheckUpdates = it) } },
        )
        SettingSwitchRow(
            title = if (en) "Announcement notifications" else "Notifikasi pengumuman server",
            subtitle = if (en) "Periodic background checks without Firebase." else "Pengecekan periodik hemat baterai tanpa Firebase.",
            checked = settings.announcementNotificationsEnabled,
            onCheckedChange = { onUpdateSettings { s -> s.copy(announcementNotificationsEnabled = it) } },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpenAnnouncements) {
                Text(if (en) "Announcements" else "Pengumuman", fontSize = 12.sp)
            }
            OutlinedButton(onClick = onReplayGuide) {
                Text(if (en) "Replay Guide" else "Ulangi Panduan", fontSize = 12.sp)
            }
        }
        }
    }
}
