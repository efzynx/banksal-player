//! Equalizer DSP 10-Band (RBJ Peaking Biquad IIR dalam presisi `f64`) + Preamp.
//!
//! Dirancang ringan untuk real-time audio di Android & Desktop, dan **otomatis di-bypass 100%**
//! oleh `AudioEngine` saat mode Exclusive Bit-Perfect aktif agar sinyal tetap bit-exact 1:1.

use std::f64::consts::PI;

pub const EQ_BAND_COUNT: usize = 10;

pub const EQ_FREQS_HZ: [f64; EQ_BAND_COUNT] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Debug, Clone, PartialEq)]
pub struct EqConfig {
    pub enabled: bool,
    pub preset: String,
    pub preamp_db: f32,
    pub bands: [f32; EQ_BAND_COUNT],
}

impl Default for EqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "flat".to_string(),
            preamp_db: 0.0,
            bands: [0.0; EQ_BAND_COUNT],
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

    pub fn is_effectively_flat(&self) -> bool {
        if !self.enabled {
            return true;
        }
        self.preamp_db.abs() < 0.05 && self.bands.iter().all(|g| g.abs() < 0.05)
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
    fn peaking(freq_hz: f64, sample_rate: f64, gain_db: f64, q: f64) -> Self {
        if gain_db.abs() < 0.05 || sample_rate <= 0.0 || freq_hz >= sample_rate * 0.48 {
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

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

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

/// Prosesor DSP 10-band multi-kanal dengan filter Biquad Direct Form II Transposed (`f64`).
pub struct TenBandEqualizer {
    sample_rate: u32,
    channels: usize,
    last_cfg: EqConfig,
    preamp_linear: f64,
    coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    states: Vec<[BiquadState; EQ_BAND_COUNT]>,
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
            coeffs: [BiquadCoeffs::default(); EQ_BAND_COUNT],
            states: Vec::new(),
        }
    }

    pub fn reset_states(&mut self) {
        for ch in &mut self.states {
            for st in ch.iter_mut() {
                *st = BiquadState::default();
            }
        }
    }

    fn sync_params(&mut self, cfg: &EqConfig, sample_rate: u32, channels: usize) {
        let rate_or_ch_changed = self.sample_rate != sample_rate || self.channels != channels;
        if !rate_or_ch_changed && self.last_cfg == *cfg {
            return;
        }
        self.sample_rate = sample_rate;
        if self.channels != channels {
            self.channels = channels;
            self.states = vec![[BiquadState::default(); EQ_BAND_COUNT]; channels.max(1)];
        } else if rate_or_ch_changed {
            self.reset_states();
        }
        self.last_cfg = cfg.clone();
        let clamped_pre = cfg.preamp_db.clamp(-12.0, 6.0) as f64;
        self.preamp_linear = 10.0_f64.powf(clamped_pre / 20.0);

        const Q_OCTAVE: f64 = 1.41;
        for (i, &freq) in EQ_FREQS_HZ.iter().enumerate() {
            let g = cfg.bands[i].clamp(-12.0, 12.0) as f64;
            self.coeffs[i] = BiquadCoeffs::peaking(freq, sample_rate as f64, g, Q_OCTAVE);
        }
    }

    /// Memproses buffer interleaved `f32` in-place. Mengembalikan `true` bila EQ memodifikasi sinyal.
    pub fn process_interleaved(
        &mut self,
        samples: &mut [f32],
        cfg: &EqConfig,
        sample_rate: u32,
        channels: usize,
    ) -> bool {
        if !cfg.enabled || cfg.is_effectively_flat() || sample_rate == 0 || channels == 0 {
            return false;
        }
        self.sync_params(cfg, sample_rate, channels);

        let preamp = self.preamp_linear;
        let frames = samples.len() / channels;
        for f in 0..frames {
            let base = f * channels;
            for ch in 0..channels {
                let mut x = (samples[base + ch] as f64) * preamp;
                let ch_states = &mut self.states[ch];
                for band in 0..EQ_BAND_COUNT {
                    let c = &self.coeffs[band];
                    if c.active {
                        x = ch_states[band].process(x, c);
                    }
                }
                // Soft-clip pelindung headroom di atas 0 dBFS
                samples[base + ch] = x.clamp(-1.0, 1.0) as f32;
            }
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
}
