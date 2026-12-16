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
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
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
) {
    val c = BanksalTheme.colors
    val isId = BanksalTheme.strings.isIndonesian
    val s = state.settings
    val snap = state.player.snapshot
    val bitPerfectBypass = snap.bitPerfectActive || s.exclusiveBitPerfect

    val bands = remember(s.eqBands) {
        List(10) { idx -> s.eqBands.getOrElse(idx) { 0f }.coerceIn(-12f, 12f) }
    }

    // ── Bit-Perfect Auto-Bypass Status Banner ────────────────────────────────
    BanksalCard(
        modifier = Modifier.fillMaxWidth(),
        radius = 20.dp,
        borderColor = if (bitPerfectBypass) c.vaultBorder else if (s.eqEnabled) c.accentBorder else c.border,
        backgroundColor = if (bitPerfectBypass) c.vaultSoft else c.surface,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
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
                        bitPerfectBypass -> if (isId) "EQ Bypassed — Bit-Perfect 1:1 Aktif" else "EQ Bypassed — Bit-Perfect 1:1 Active"
                        s.eqEnabled -> if (isId) "10-Band Biquad EQ Aktif" else "10-Band Biquad EQ Active"
                        else -> if (isId) "10-Band Biquad EQ Nonaktif" else "10-Band Biquad EQ Off"
                    },
                    color = if (bitPerfectBypass) c.vault else c.ink,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                Text(
                    text = when {
                        bitPerfectBypass -> if (isId) {
                            "DSP EQ otomatis dilewati agar PCM 100% bit-exact ke DAC. Matikan Exclusive Bit-Perfect untuk memakai EQ."
                        } else {
                            "DSP EQ is automatically bypassed to keep PCM 100% bit-exact to DAC. Turn off Exclusive Bit-Perfect to engage EQ."
                        }
                        else -> snap.eqStatus.ifBlank {
                            if (s.eqEnabled) "IIR f64 Biquad · ${s.eqPreset}" else "Bypassed"
                        }
                    },
                    color = c.soft,
                    fontSize = 11.5.sp,
                    lineHeight = 16.sp,
                )
            }
        }
    }

    // ── Master Switch & Preset Grid ──────────────────────────────────────────
    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            SettingSwitchRow(
                title = if (isId) "Aktifkan Equalizer 10-Band" else "Enable 10-Band Equalizer",
                subtitle = if (isId) {
                    "Filter RBJ Peaking Biquad (f64) presisi tinggi untuk mode Shared Audio"
                } else {
                    "High-precision f64 RBJ Peaking Biquad DSP for Shared Audio mode"
                },
                checked = s.eqEnabled,
                onCheckedChange = onSetEqEnabled,
                accentVault = false,
            )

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
                    Text(if (isId) "Reset Flat" else "Reset Flat", fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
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

            HorizontalDivider(color = c.border)

            // Preamp Gain Slider (-12 dB .. +6 dB)
            var preampDraft by remember(s.eqPreampDb) { mutableFloatStateOf(s.eqPreampDb.coerceIn(-12f, 6f)) }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = if (isId) "Preamp Gain (Headroom)" else "Preamp Gain (Headroom)",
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
                    valueRange = -12f..6f,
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

    // ── 10-Band Frequency Sliders ────────────────────────────────────────────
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
                    text = if (isId) "10-Band ISO (31 Hz – 16 kHz)" else "10-Band ISO (31 Hz – 16 kHz)",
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

private fun formatDb(db: Float): String {
    val clean = if (kotlin.math.abs(db) < 0.05f) 0f else db
    return String.format(Locale.US, "%+.1f dB", clean)
}
