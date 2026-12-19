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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.FileOpen
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.SettingSwitchRow
import id.banksal.player.ui.theme.BanksalTheme
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

private val EqBandLabels = listOf(
    "31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz",
    "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz",
)

private val EqPresets = listOf(
    "flat" to "Flat",
    "harman" to "Harman",
    "warm_vocal" to "Warm Vocal",
    "bass_boost" to "Bass Boost",
    "acoustic" to "Acoustic",
    "custom" to "Custom",
)

@Composable
fun EqualizerScreen(
    state: MainUiState,
    onSetEqEnabled: (Boolean) -> Unit,
    onSetEqPreset: (String) -> Unit,
    onSetEqPreamp: (Float) -> Unit,
    onSetEqBand: (Int, Float) -> Unit,
    onSetEqMode: (String) -> Unit = {},
    onPickAutoEqFile: () -> Unit = {},
    onImportAutoEqText: (String, String) -> Unit = { _, _ -> },
    onTogglePeqFilter: (Int, Boolean) -> Unit = { _, _ -> },
    onSetPeqFilterGain: (Int, Float) -> Unit = { _, _ -> },
    onSetBalanceLrDb: (Float) -> Unit = {},
    onSetCrossfeedEnabled: (Boolean) -> Unit = {},
    onSetCrossfeedLevel: (Float) -> Unit = {},
) {
    val c = BanksalTheme.colors
    val isId = BanksalTheme.strings.isIndonesian
    val s = state.settings
    val snap = state.player.snapshot
    val bitPerfectBypass = snap.bitPerfectActive || s.exclusiveBitPerfect
    val isPeqMode = s.eqMode.equals("peq", ignoreCase = true)
    var pasteDialogOpen by remember { mutableStateOf(false) }

    val bands = remember(s.eqBands) {
        List(10) { idx -> s.eqBands.getOrElse(idx) { 0f }.coerceIn(-12f, 12f) }
    }

    // ── Bit-Perfect Auto-Bypass Status Banner ────────────────────────────────
    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 18.dp,
        elevation = 0.dp,
        borderColor = if (bitPerfectBypass) c.vaultBorder else if (s.eqEnabled || s.crossfeedEnabled || abs(s.balanceLrDb) >= 0.05f) c.accentBorder else c.border,
        // Warna opak hasil komposisi agar Surface tidak menampilkan bidang dalam bersudut tajam.
        backgroundColor = if (bitPerfectBypass) c.vault.copy(alpha = 0.10f).compositeOver(c.surface) else c.surface,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(if (bitPerfectBypass) c.vault.copy(alpha = 0.16f) else c.accentSoft),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (bitPerfectBypass) Icons.Rounded.Verified else Icons.Rounded.GraphicEq,
                    contentDescription = null,
                    tint = if (bitPerfectBypass) c.vault else c.accent,
                    modifier = Modifier.size(21.dp),
                )
            }
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = when {
                        bitPerfectBypass -> if (isId) "DSP Bypassed — Bit-Perfect 1:1 Aktif" else "DSP Bypassed — Bit-Perfect 1:1 Active"
                        s.eqEnabled && isPeqMode -> if (isId) "Parametric EQ (PEQ / AutoEQ) Aktif" else "Parametric EQ (PEQ / AutoEQ) Active"
                        s.eqEnabled -> if (isId) "10-Band Biquad EQ Aktif" else "10-Band Biquad EQ Active"
                        else -> if (isId) "Equalizer Nonaktif" else "Equalizer Off"
                    },
                    color = if (bitPerfectBypass) c.vault else c.ink,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                Text(
                    text = when {
                        bitPerfectBypass -> if (isId) {
                            "EQ, AutoEQ, Crossfeed & Balance L/R otomatis dilewati agar PCM 100% bit-exact ke DAC."
                        } else {
                            "EQ, AutoEQ, Crossfeed & Balance L/R are bypassed to keep PCM 100% bit-exact to DAC."
                        }
                        else -> snap.eqStatus.ifBlank {
                            if (s.eqEnabled) "IIR f64 Biquad · ${s.eqPreset}" else "Bypassed"
                        }
                    },
                    color = c.soft,
                    fontSize = 11.5.sp,
                    lineHeight = 16.5.sp,
                )
            }
        }
    }

    // ── Master Switch, Mode (GEQ / PEQ AutoEQ) & Preamp Gain ─────────────────
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            SettingSwitchRow(
                title = if (isId) "Aktifkan Equalizer DSP" else "Enable DSP Equalizer",
                subtitle = if (isId) {
                    "Filter RBJ Biquad (f64) untuk mode Shared Audio"
                } else {
                    "High-precision f64 RBJ Biquad DSP for Shared Audio mode"
                },
                checked = s.eqEnabled,
                onCheckedChange = onSetEqEnabled,
                accentVault = false,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PillChip(
                    label = "10-Band GEQ",
                    active = !isPeqMode,
                    onClick = { onSetEqMode("geq") },
                    modifier = Modifier.weight(1f),
                )
                PillChip(
                    label = "Parametric EQ (AutoEQ)",
                    active = isPeqMode,
                    onClick = { onSetEqMode("peq") },
                    modifier = Modifier.weight(1f),
                )
            }

            if (!isPeqMode) {
                HorizontalDivider(color = c.border)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isId) "Preset Audiophile" else "Audiophile Presets",
                        color = c.soft,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    OutlinedButton(
                        onClick = { onSetEqPreset("flat") },
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Icon(Icons.Rounded.RestartAlt, contentDescription = null, modifier = Modifier.size(15.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Reset Flat", fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    EqPresets.chunked(3).forEach { rowPresets ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            rowPresets.forEach { (id, label) ->
                                val active = s.eqPreset.equals(id, ignoreCase = true)
                                PillChip(
                                    label = label,
                                    active = active,
                                    onClick = {
                                        if (id != "custom") {
                                            onSetEqPreset(id)
                                        }
                                    },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }
                }
            }

            HorizontalDivider(color = c.border)

            // Preamp Gain Slider (-18 dB .. +12 dB)
            var preampDraft by remember(s.eqPreampDb) { mutableFloatStateOf(s.eqPreampDb.coerceIn(-18f, 12f)) }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Preamp Gain (Headroom)",
                        color = c.ink,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = formatDb(preampDraft),
                        color = if (preampDraft < 0f) c.vault else if (preampDraft > 0f) c.accent else c.soft,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
                Slider(
                    value = preampDraft,
                    onValueChange = { v ->
                        preampDraft = (v * 2f).roundToInt() / 2f
                    },
                    onValueChangeFinished = {
                        onSetEqPreamp(preampDraft)
                    },
                    valueRange = -18f..6f,
                    enabled = s.eqEnabled,
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.accent,
                        inactiveTrackColor = c.lowest,
                    ),
                )
            }
        }
    }

    // ── Mode GEQ (10-Band) vs Mode Parametric EQ / AutoEQ ─────────────────────
    if (isPeqMode) {
        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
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
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (s.peqProfileName.isNotBlank()) s.peqProfileName else "Parametric EQ (AutoEQ)",
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = if (isId) {
                                "${s.peqFilters.size} filter · kompatibel ekspor Squiglink / AutoEQ (.txt)"
                            } else {
                                "${s.peqFilters.size} filters · Squiglink / AutoEQ (.txt) compatible"
                            },
                            color = c.soft,
                            fontSize = 11.5.sp,
                        )
                    }
                    Icon(Icons.Rounded.Tune, contentDescription = null, tint = c.accent, modifier = Modifier.size(20.dp))
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = onPickAutoEqFile,
                        modifier = Modifier
                            .weight(1f)
                            .height(42.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                    ) {
                        Icon(Icons.Rounded.FileOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = if (isId) "Pilih .txt" else "Load .txt",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    OutlinedButton(
                        onClick = { pasteDialogOpen = true },
                        modifier = Modifier
                            .weight(1f)
                            .height(42.dp),
                        shape = RoundedCornerShape(12.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Icon(Icons.Rounded.ContentPaste, contentDescription = null, tint = c.accent, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = if (isId) "Tempel Teks" else "Paste Text",
                            color = c.ink,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }

                if (s.peqFilters.isEmpty()) {
                    Text(
                        text = if (isId) {
                            "Belum ada filter PEQ. Impor berkas `.txt` AutoEQ dari Squiglink atau tempel teks filter untuk mengoreksi respons frekuensi IEM/headphone Anda."
                        } else {
                            "No PEQ filters loaded yet. Import an AutoEQ `.txt` file from Squiglink or paste filter text to calibrate your IEM/headphone."
                        },
                        color = c.soft,
                        fontSize = 12.sp,
                        lineHeight = 17.sp,
                    )
                } else {
                    HorizontalDivider(color = c.border)
                    s.peqFilters.forEachIndexed { idx, flt ->
                        val typeShort = when (flt.filterType.lowercase()) {
                            "low_shelf" -> "LSC"
                            "high_shelf" -> "HSC"
                            else -> "PK"
                        }
                        var gainDraft by remember(idx, flt.gainDb) {
                            mutableFloatStateOf(flt.gainDb.coerceIn(-18f, 18f))
                        }
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(c.lowest)
                                .border(1.dp, if (flt.enabled) c.borderSolid else c.border, RoundedCornerShape(12.dp))
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "#${idx + 1} $typeShort · ${flt.freqHz.roundToInt()} Hz · Q ${String.format(Locale.US, "%.2f", flt.q)}",
                                    color = if (flt.enabled) c.ink else c.placeholder,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Text(
                                        text = formatDb(gainDraft),
                                        color = if (!flt.enabled) c.placeholder else if (gainDraft >= 0f) c.accent else c.vault,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                    )
                                    Switch(
                                        checked = flt.enabled,
                                        onCheckedChange = { on -> onTogglePeqFilter(idx, on) },
                                    )
                                }
                            }
                            Slider(
                                value = gainDraft,
                                onValueChange = { v -> gainDraft = (v * 2f).roundToInt() / 2f },
                                onValueChangeFinished = { onSetPeqFilterGain(idx, gainDraft) },
                                valueRange = -15f..15f,
                                enabled = s.eqEnabled && flt.enabled,
                                colors = SliderDefaults.colors(
                                    thumbColor = c.accent,
                                    activeTrackColor = c.accent,
                                    inactiveTrackColor = c.base,
                                ),
                            )
                        }
                    }
                }
            }
        }
    } else {
        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "10-Band ISO (31 Hz – 16 kHz)",
                        color = c.ink,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    Text(
                        text = "±12 dB",
                        color = c.soft,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                Spacer(Modifier.height(4.dp))

                EqBandLabels.forEachIndexed { idx, freqLabel ->
                    val bandGain = bands[idx]
                    var draft by remember(bandGain) { mutableFloatStateOf(bandGain) }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Surface(
                            modifier = Modifier.width(56.dp),
                            shape = RoundedCornerShape(8.dp),
                            color = c.lowest,
                            border = BorderStroke(1.dp, c.border),
                        ) {
                            Text(
                                text = freqLabel,
                                color = c.ink,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                textAlign = TextAlign.Center,
                                maxLines = 1,
                                overflow = TextOverflow.Clip,
                                modifier = Modifier.padding(vertical = 5.dp, horizontal = 4.dp),
                            )
                        }
                        Slider(
                            value = draft,
                            onValueChange = { v ->
                                draft = (v * 2f).roundToInt() / 2f
                            },
                            onValueChangeFinished = {
                                onSetEqBand(idx, draft)
                            },
                            valueRange = -12f..12f,
                            enabled = s.eqEnabled,
                            modifier = Modifier.weight(1f),
                            colors = SliderDefaults.colors(
                                thumbColor = if (draft != 0f) c.accent else c.soft,
                                activeTrackColor = c.accent,
                                inactiveTrackColor = c.lowest,
                            ),
                        )
                        Text(
                            text = formatDb(draft),
                            color = when {
                                !s.eqEnabled -> c.placeholder
                                draft > 0.05f -> c.accent
                                draft < -0.05f -> c.vault
                                else -> c.soft
                            },
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Bold,
                            textAlign = TextAlign.End,
                            modifier = Modifier
                                .width(52.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .clickable(enabled = s.eqEnabled) {
                                    draft = 0f
                                    onSetEqBand(idx, 0f)
                                }
                                .padding(vertical = 4.dp),
                        )
                    }
                }
            }
        }
    }

    // ── Headphone Crossfeed & Balance L/R (±6 dB) ───────────────────────────
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = if (isId) "Crossfeed Headphone & Balance L/R" else "Headphone Crossfeed & Balance L/R",
                color = c.ink,
                fontSize = 14.sp,
                fontWeight = FontWeight.ExtraBold,
            )

            SettingSwitchRow(
                title = "Headphone Crossfeed (700 Hz LPF)",
                subtitle = if (isId) {
                    "Mengurangi lelah telinga pada pemisahan stereo ekstrem (di-bypass saat Bit-Perfect)."
                } else {
                    "Relieves in-head stereo fatigue on IEM/headphones (auto-bypassed in Bit-Perfect)."
                },
                checked = s.crossfeedEnabled,
                onCheckedChange = onSetCrossfeedEnabled,
            )

            if (s.crossfeedEnabled) {
                var cfDraft by remember(s.crossfeedLevel) { mutableFloatStateOf(s.crossfeedLevel.coerceIn(0f, 1f)) }
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = if (isId) "Intensitas Crossfeed" else "Crossfeed Intensity",
                            color = c.soft,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "${(cfDraft * 100f).roundToInt()}%",
                            color = c.accent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                    }
                    Slider(
                        value = cfDraft,
                        onValueChange = { v -> cfDraft = (v * 20f).roundToInt() / 20f },
                        onValueChangeFinished = { onSetCrossfeedLevel(cfDraft) },
                        valueRange = 0.05f..1f,
                        colors = SliderDefaults.colors(
                            thumbColor = c.accent,
                            activeTrackColor = c.accent,
                            inactiveTrackColor = c.lowest,
                        ),
                    )
                }
            }

            HorizontalDivider(color = c.border)

            var balDraft by remember(s.balanceLrDb) { mutableFloatStateOf(s.balanceLrDb.coerceIn(-6f, 6f)) }
            val balLabel = when {
                balDraft <= -0.05f -> "L ${String.format(Locale.US, "+%.1f", abs(balDraft))} dB"
                balDraft >= 0.05f -> "R ${String.format(Locale.US, "+%.1f", balDraft)} dB"
                else -> if (isId) "Tengah (0.0 dB)" else "Center (0.0 dB)"
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isId) "Keseimbangan L / R" else "Balance L / R",
                        color = c.ink,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = balLabel,
                        color = if (abs(balDraft) >= 0.05f) c.accent else c.soft,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable {
                                balDraft = 0f
                                onSetBalanceLrDb(0f)
                            }
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
                Slider(
                    value = balDraft,
                    onValueChange = { v -> balDraft = (v * 2f).roundToInt() / 2f },
                    onValueChangeFinished = { onSetBalanceLrDb(balDraft) },
                    valueRange = -6f..6f,
                    colors = SliderDefaults.colors(
                        thumbColor = c.accent,
                        activeTrackColor = c.accent,
                        inactiveTrackColor = c.lowest,
                    ),
                )
            }
        }
    }

    if (pasteDialogOpen) {
        var nameInput by remember { mutableStateOf(s.peqProfileName) }
        var textInput by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { pasteDialogOpen = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isId) "Impor Teks AutoEQ / PEQ" else "Import AutoEQ / PEQ Text",
                    color = c.ink,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = nameInput,
                        onValueChange = { nameInput = it },
                        label = { Text(if (isId) "Nama Profil IEM/Headphone" else "IEM/Headphone Name") },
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
                    OutlinedTextField(
                        value = textInput,
                        onValueChange = { textInput = it },
                        label = { Text("Preamp: -4.5 dB\nFilter 1: ON PK Fc 105 Hz ...") },
                        minLines = 5,
                        maxLines = 8,
                        shape = RoundedCornerShape(12.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedBorderColor = c.accent,
                            unfocusedBorderColor = c.borderSolid,
                            focusedTextColor = c.ink,
                            unfocusedTextColor = c.ink,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        onImportAutoEqText(textInput, nameInput)
                        pasteDialogOpen = false
                    },
                    enabled = textInput.isNotBlank(),
                    colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                ) {
                    Text(if (isId) "Terapkan PEQ" else "Apply PEQ", fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { pasteDialogOpen = false }) {
                    Text(if (isId) "Batal" else "Cancel", color = c.soft)
                }
            },
        )
    }
}

private fun formatDb(db: Float): String {
    val clean = if (abs(db) < 0.05f) 0f else db
    return String.format(Locale.US, "%+.1f dB", clean)
}
