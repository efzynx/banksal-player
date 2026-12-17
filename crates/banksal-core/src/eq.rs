//! Audiophile DSP Processor: Equalizer 10-Band ISO (GEQ), Parametric EQ (PEQ / AutoEQ),
//! Balance L/R (±6 dB), dan Headphone Crossfeed (presisi `f64`).
//!
//! Dirancang ringan untuk real-time audio di Android & Desktop, dan **otomatis di-bypass 100%**
//! oleh `AudioEngine` saat mode Exclusive Bit-Perfect aktif agar sinyal tetap bit-exact 1:1.

use std::f64::consts::PI;

use crate::models::{AutoEqParseResult, PeqFilter, PeqFilterType};

pub const EQ_BAND_COUNT: usize = 10;
pub const MAX_PEQ_FILTERS: usize = 12;

pub const EQ_FREQS_HZ: [f64; EQ_BAND_COUNT] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, PartialEq)]
pub struct EqConfig {
    pub enabled: bool,
    pub mode: String,
    pub preset: String,
    pub preamp_db: f32,
    pub bands: [f32; EQ_BAND_COUNT],
    pub peq_filters: Vec<PeqFilter>,
    pub balance_lr_db: f32,
    pub crossfeed_enabled: bool,
    pub crossfeed_level: f32,
}

impl Default for EqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: "geq".to_string(),
            preset: "flat".to_string(),
            preamp_db: 0.0,
            bands: [0.0; EQ_BAND_COUNT],
            peq_filters: Vec::new(),
            balance_lr_db: 0.0,
            crossfeed_enabled: false,
            crossfeed_level: 0.35,
        }
    }
}

impl EqConfig {
    pub fn preset_gains(name: &str) -> Option<(f32, [f32; EQ_BAND_COUNT])> {
        match name.trim().to_ascii_lowercase().as_str() {
            "flat" => Some((0.0, [0.0; EQ_BAND_COUNT])),
            "harman" => Some((-1.5, [2.5, 3.0, 1.5, 0.0, -0.5, 0.0, 1.5, 2.5, 1.5, 0.5])),
            "warm_vocal" => Some((-1.0, [1.5, 1.0, 0.5, 0.5, 1.5, 2.5, 2.0, 0.5, -0.5, -1.0])),
            "bass_boost" => Some((-3.0, [5.0, 4.5, 3.0, 1.0, 0.0, 0.0, 0.5, 1.0, 1.0, 0.5])),
            "acoustic" => Some((-1.0, [1.0, 1.5, 1.0, 0.0, 1.0, 1.5, 2.0, 2.5, 2.0, 1.5])),
            _ => None,
        }
    }

    pub fn is_peq_mode(&self) -> bool {
        self.mode.trim().eq_ignore_ascii_case("peq")
    }

    pub fn is_eq_effectively_flat(&self) -> bool {
        if !self.enabled {
            return true;
        }
        if self.preamp_db.abs() >= 0.05 {
            return false;
        }
        if self.is_peq_mode() {
            !self
                .peq_filters
                .iter()
                .take(MAX_PEQ_FILTERS)
                .any(|f| f.enabled && f.gain_db.abs() >= 0.05)
        } else {
            self.bands.iter().all(|g| g.abs() < 0.05)
        }
    }

    pub fn is_effectively_flat(&self) -> bool {
        self.is_eq_effectively_flat()
            && self.balance_lr_db.abs() < 0.05
            && (!self.crossfeed_enabled || self.crossfeed_level <= 0.01)
    }

    pub fn active_peq_count(&self) -> usize {
        self.peq_filters
            .iter()
            .take(MAX_PEQ_FILTERS)
            .filter(|f| f.enabled && f.gain_db.abs() >= 0.05)
            .count()
    }
}

/// Mem-parse berkas teks profil AutoEQ / Squiglink ParametricEQ `.txt`.
/// Contoh:
/// `Preamp: -6.2 dB`
/// `Filter 1: ON PK Fc 105 Hz Gain 3.2 dB Q 0.70`
/// `Filter 2: ON LSC Fc 120 Hz Gain -2.5 dB Q 0.71`
pub fn parse_autoeq_txt(raw: &str, fallback_name: &str) -> AutoEqParseResult {
    let mut name = fallback_name.trim().to_string();
    let mut preamp_db: f32 = 0.0;
    let mut filters: Vec<PeqFilter> = Vec::new();

    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            let trimmed = rest.trim();
            if name.is_empty() && !trimmed.is_empty() {
                name = trimmed.trim_start_matches("Name:").trim().to_string();
            }
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("preamp:") {
            let after = line[7..].replace(',', ".");
            if let Some(num_tok) = after.split_whitespace().next() {
                if let Ok(v) = num_tok.parse::<f32>() {
                    preamp_db = v.clamp(-18.0, 12.0);
                }
            }
            continue;
        }

        if lower.starts_with("filter") && filters.len() < MAX_PEQ_FILTERS {
            let body = line.split_once(':').map(|(_, r)| r).unwrap_or(line);
            let normalized = body.replace(',', ".");
            let tokens: Vec<&str> = normalized.split_whitespace().collect();
            if tokens.is_empty() {
                continue;
            }
            let mut enabled = true;
            let mut filter_type = PeqFilterType::Peaking;
            let mut freq_hz = 1000.0_f32;
            let mut gain_db = 0.0_f32;
            let mut q = 1.41_f32;
            let mut i = 0usize;
            while i < tokens.len() {
                let up = tokens[i].to_ascii_uppercase();
                match up.as_str() {
                    "ON" => enabled = true,
                    "OFF" => enabled = false,
                    "PK" | "PEQ" => filter_type = PeqFilterType::Peaking,
                    "LS" | "LSC" => filter_type = PeqFilterType::LowShelf,
                    "HS" | "HSC" => filter_type = PeqFilterType::HighShelf,
                    "FC" => {
                        if i + 1 < tokens.len() {
                            if let Ok(v) = tokens[i + 1].trim_end_matches("Hz").trim_end_matches("hz").parse::<f32>() {
                                freq_hz = v.clamp(20.0, 22_000.0);
                            }
                            i += 1;
                        }
                    }
                    "GAIN" => {
                        if i + 1 < tokens.len() {
                            if let Ok(v) = tokens[i + 1].trim_end_matches("dB").trim_end_matches("db").parse::<f32>() {
                                gain_db = v.clamp(-18.0, 18.0);
                            }
                            i += 1;
                        }
                    }
                    "Q" => {
                        if i + 1 < tokens.len() {
                            if let Ok(v) = tokens[i + 1].parse::<f32>() {
                                q = v.clamp(0.1, 18.0);
                            }
                            i += 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            filters.push(PeqFilter {
                enabled,
                filter_type,
                freq_hz,
                gain_db,
                q,
            });
        }
    }

    if name.is_empty() {
        name = if filters.is_empty() {
            "AutoEQ".to_string()
        } else {
            format!("AutoEQ ({} filter)", filters.len())
        };
    }

    AutoEqParseResult {
        name,
        preamp_db,
        filters,
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    active: bool,
}

impl BiquadCoeffs {
    fn from_peq(filter_type: PeqFilterType, freq_hz: f64, sample_rate: f64, gain_db: f64, q: f64) -> Self {
        if gain_db.abs() < 0.05 || sample_rate <= 0.0 || freq_hz <= 1.0 || freq_hz >= sample_rate * 0.48 {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
                active: false,
            };
        }
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));

        let (b0, b1, b2, a0, a1, a2) = match filter_type {
            PeqFilterType::Peaking => (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            ),
            PeqFilterType::LowShelf => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            PeqFilterType::HighShelf => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
        };

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            active: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

/// Prosesor DSP multi-kanal (`GEQ 10-Band` / `PEQ 12-Filter` + `Crossfeed` + `Balance L/R`) dalam `f64`.
pub struct TenBandEqualizer {
    sample_rate: u32,
    channels: usize,
    last_cfg: EqConfig,
    preamp_linear: f64,
    eq_active: bool,
    filter_count: usize,
    coeffs: [BiquadCoeffs; MAX_PEQ_FILTERS],
    states: Vec<[BiquadState; MAX_PEQ_FILTERS]>,
    bal_gain_l: f64,
    bal_gain_r: f64,
    cf_lpf_coeff: f64,
    cf_state_l: f64,
    cf_state_r: f64,
    cf_mix: f64,
}

impl Default for TenBandEqualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl TenBandEqualizer {
    pub fn new() -> Self {
        Self {
            sample_rate: 0,
            channels: 0,
            last_cfg: EqConfig::default(),
            preamp_linear: 1.0,
            eq_active: false,
            filter_count: 0,
            coeffs: [BiquadCoeffs::default(); MAX_PEQ_FILTERS],
            states: Vec::new(),
            bal_gain_l: 1.0,
            bal_gain_r: 1.0,
            cf_lpf_coeff: 0.0,
            cf_state_l: 0.0,
            cf_state_r: 0.0,
            cf_mix: 0.0,
        }
    }

    pub fn reset_states(&mut self) {
        for ch in &mut self.states {
            for st in ch.iter_mut() {
                *st = BiquadState::default();
            }
        }
        self.cf_state_l = 0.0;
        self.cf_state_r = 0.0;
    }

    fn sync_params(&mut self, cfg: &EqConfig, sample_rate: u32, channels: usize) {
        let rate_or_ch_changed = self.sample_rate != sample_rate || self.channels != channels;
        if !rate_or_ch_changed && self.last_cfg == *cfg {
            return;
        }
        self.sample_rate = sample_rate;
        if self.channels != channels {
            self.channels = channels;
            self.states = vec![[BiquadState::default(); MAX_PEQ_FILTERS]; channels.max(1)];
        } else if rate_or_ch_changed {
            self.reset_states();
        }
        self.last_cfg = cfg.clone();

        self.eq_active = cfg.enabled && !cfg.is_eq_effectively_flat();
        let clamped_pre = cfg.preamp_db.clamp(-18.0, 12.0) as f64;
        self.preamp_linear = if cfg.enabled {
            10.0_f64.powf(clamped_pre / 20.0)
        } else {
            1.0
        };

        self.coeffs = [BiquadCoeffs::default(); MAX_PEQ_FILTERS];
        if cfg.enabled && cfg.is_peq_mode() {
            let count = cfg.peq_filters.len().min(MAX_PEQ_FILTERS);
            self.filter_count = count;
            for (i, flt) in cfg.peq_filters.iter().take(count).enumerate() {
                if flt.enabled {
                    self.coeffs[i] = BiquadCoeffs::from_peq(
                        flt.filter_type,
                        flt.freq_hz as f64,
                        sample_rate as f64,
                        flt.gain_db.clamp(-18.0, 18.0) as f64,
                        flt.q as f64,
                    );
                }
            }
        } else if cfg.enabled {
            self.filter_count = EQ_BAND_COUNT;
            const Q_OCTAVE: f64 = 1.41;
            for (i, &freq) in EQ_FREQS_HZ.iter().enumerate() {
                let g = cfg.bands[i].clamp(-12.0, 12.0) as f64;
                self.coeffs[i] = BiquadCoeffs::from_peq(
                    PeqFilterType::Peaking,
                    freq,
                    sample_rate as f64,
                    g,
                    Q_OCTAVE,
                );
            }
        } else {
            self.filter_count = 0;
        }

        // Balance L/R (±6 dB): turunkan sisi berlawanan agar tak pernah clipping
        let bal = cfg.balance_lr_db.clamp(-6.0, 6.0) as f64;
        self.bal_gain_l = if bal > 0.05 { 10.0_f64.powf(-bal / 20.0) } else { 1.0 };
        self.bal_gain_r = if bal < -0.05 { 10.0_f64.powf(bal / 20.0) } else { 1.0 };

        // Bauer-style Headphone Crossfeed (low-pass 700 Hz lintas kanal)
        if cfg.crossfeed_enabled && cfg.crossfeed_level > 0.01 && channels == 2 && sample_rate > 0 {
            let fc = 700.0_f64;
            self.cf_lpf_coeff = (-2.0 * PI * fc / sample_rate as f64).exp();
            self.cf_mix = (cfg.crossfeed_level.clamp(0.0, 1.0) as f64) * 0.35;
        } else {
            self.cf_mix = 0.0;
        }
    }

    /// Memproses buffer interleaved `f32` in-place (EQ + Crossfeed + Balance).
    /// Mengembalikan `true` bila DSP memodifikasi sinyal.
    pub fn process_interleaved(
        &mut self,
        samples: &mut [f32],
        cfg: &EqConfig,
        sample_rate: u32,
        channels: usize,
    ) -> bool {
        if cfg.is_effectively_flat() || sample_rate == 0 || channels == 0 {
            return false;
        }
        self.sync_params(cfg, sample_rate, channels);

        let frames = samples.len() / channels;
        if self.eq_active {
            let preamp = self.preamp_linear;
            let count = self.filter_count;
            for f in 0..frames {
                let base = f * channels;
                for ch in 0..channels {
                    let mut x = (samples[base + ch] as f64) * preamp;
                    let ch_states = &mut self.states[ch];
                    for band in 0..count {
                        let c = &self.coeffs[band];
                        if c.active {
                            x = ch_states[band].process(x, c);
                        }
                    }
                    samples[base + ch] = x as f32;
                }
            }
        }

        if self.cf_mix > 0.0 && channels == 2 {
            let a = self.cf_lpf_coeff;
            let mix = self.cf_mix;
            let dry = 1.0 - mix * 0.45;
            for f in 0..frames {
                let base = f * 2;
                let l = samples[base] as f64;
                let r = samples[base + 1] as f64;
                self.cf_state_l = (1.0 - a) * l + a * self.cf_state_l;
                self.cf_state_r = (1.0 - a) * r + a * self.cf_state_r;
                samples[base] = (l * dry + self.cf_state_r * mix) as f32;
                samples[base + 1] = (r * dry + self.cf_state_l * mix) as f32;
            }
        }

        if (self.bal_gain_l - 1.0).abs() > 1e-4 || (self.bal_gain_r - 1.0).abs() > 1e-4 {
            for f in 0..frames {
                let base = f * channels;
                if channels >= 1 {
                    samples[base] = (samples[base] as f64 * self.bal_gain_l) as f32;
                }
                if channels >= 2 {
                    samples[base + 1] = (samples[base + 1] as f64 * self.bal_gain_r) as f32;
                }
            }
        }

        // Soft-clip pelindung headroom di atas 0 dBFS
        for s in samples.iter_mut() {
            *s = s.clamp(-1.0, 1.0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gen_sine(freq_hz: f64, sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let s = ((2.0 * PI * freq_hz * i as f64 / sample_rate as f64).sin() as f32) * amp;
            out.push(s);
            out.push(s);
        }
        out
    }

    fn rms(samples: &[f32]) -> f64 {
        let sum: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
        (sum / samples.len().max(1) as f64).sqrt()
    }

    #[test]
    fn flat_eq_is_exact_passthrough() {
        let mut eq = TenBandEqualizer::new();
        let cfg = EqConfig {
            enabled: true,
            ..Default::default()
        };
        let orig = gen_sine(1000.0, 48_000, 1024, 0.25);
        let mut buf = orig.clone();
        let applied = eq.process_interleaved(&mut buf, &cfg, 48_000, 2);
        assert!(!applied);
        assert_eq!(buf, orig);
    }

    #[test]
    fn boost_1khz_increases_energy_and_stays_stable_at_hires_rates() {
        for &sr in &[44_100u32, 96_000, 192_000] {
            let mut eq = TenBandEqualizer::new();
            let mut bands = [0.0f32; EQ_BAND_COUNT];
            bands[5] = 6.0; // +6 dB pada 1 kHz
            let cfg = EqConfig {
                enabled: true,
                preset: "custom".into(),
                preamp_db: 0.0,
                bands,
                ..Default::default()
            };
            let orig = gen_sine(1000.0, sr, 4096, 0.2);
            let mut buf = orig.clone();
            let applied = eq.process_interleaved(&mut buf, &cfg, sr, 2);
            assert!(applied);
            assert!(buf.iter().all(|v| v.is_finite()));
            let r_in = rms(&orig[orig.len() / 2..]);
            let r_out = rms(&buf[buf.len() / 2..]);
            // +6 dB ~= 2.0x amplitudo
            assert!(r_out > r_in * 1.85 && r_out < r_in * 2.15, "sr={sr} r_in={r_in} r_out={r_out}");
        }
    }

    #[test]
    fn autoeq_txt_parses_squiglink_and_filters_accurately() {
        let txt = "\
# Moondrop Blessing 3 Harman
Preamp: -4,5 dB
Filter 1: ON LSC Fc 105 Hz Gain 3.2 dB Q 0.70
Filter 2: ON PK Fc 1000 Hz Gain -3.5 dB Q 1.41
Filter 3: OFF PK Fc 3000 Hz Gain 2.0 dB Q 2.00
Filter 4: ON HSC Fc 8000 Hz Gain 1.5 dB Q 0.71
";
        let res = parse_autoeq_txt(txt, "Blessing 3");
        assert_eq!(res.name, "Blessing 3");
        assert!((res.preamp_db - (-4.5)).abs() < 0.01);
        assert_eq!(res.filters.len(), 4);
        assert_eq!(res.filters[0].filter_type, PeqFilterType::LowShelf);
        assert!(res.filters[0].enabled);
        assert!(!res.filters[2].enabled);
        assert_eq!(res.filters[3].filter_type, PeqFilterType::HighShelf);

        let cfg = EqConfig {
            enabled: true,
            mode: "peq".into(),
            preamp_db: 0.0,
            peq_filters: vec![PeqFilter {
                enabled: true,
                filter_type: PeqFilterType::LowShelf,
                freq_hz: 120.0,
                gain_db: 6.0,
                q: 0.71,
            }],
            ..Default::default()
        };
        let mut eq = TenBandEqualizer::new();
        let orig = gen_sine(50.0, 48_000, 4096, 0.2);
        let mut buf = orig.clone();
        assert!(eq.process_interleaved(&mut buf, &cfg, 48_000, 2));
        assert!(rms(&buf[buf.len() / 2..]) > rms(&orig[orig.len() / 2..]) * 1.7);
    }

    #[test]
    fn balance_and_crossfeed_process_stereo_without_clipping() {
        let mut eq = TenBandEqualizer::new();
        let mut buf = vec![0.4f32, 0.0f32].repeat(2048);
        let cfg = EqConfig {
            enabled: false,
            balance_lr_db: 6.0, // geser ke kanan -> kanal L turun ~-6 dB
            crossfeed_enabled: true,
            crossfeed_level: 1.0,
            ..Default::default()
        };
        assert!(eq.process_interleaved(&mut buf, &cfg, 48_000, 2));
        let last_l = buf[buf.len() - 2].abs();
        let last_r = buf[buf.len() - 1].abs();
        // Kanal kanan mendapat bled crossfeed dari L, kanal L dilemahkan ~0.5x oleh balance +6 dB
        assert!(last_r > 0.05, "expected crossfeed in R, got {last_r}");
        assert!(last_l < 0.25, "expected attenuated L, got {last_l}");
    }
}
