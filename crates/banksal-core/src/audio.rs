use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::eq::{EqConfig, TenBandEqualizer};
use crate::models::{DacDeviceInfo, OutputDeviceInfo, ReplayGainInfo};

/// Status pemutaran mesin audio murni Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    Stopped,
    Loading,
    Playing,
    Paused,
    Ended,
    Error,
}

/// Mode perutean kanal output audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ChannelMode {
    Auto = 0,
    Stereo = 1,
    Mono = 2,
}

impl ChannelMode {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "stereo" => Self::Stereo,
            "mono" => Self::Mono,
            _ => Self::Auto,
        }
    }

    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Stereo,
            2 => Self::Mono,
            _ => Self::Auto,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Stereo => "Stereo",
            Self::Mono => "Mono",
        }
    }
}

/// Snapshot kondisi pemutaran & telemetri Audio Pipeline untuk UI Desktop & Mobile.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AudioSnapshot {
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub codec_name: String,
    pub sample_rate: u32,
    pub source_bit_depth: u32,
    pub channels: u32,
    pub pcm_data_rate_kbps: u32,
    pub output_sample_rate: u32,
    pub output_bit_depth: u32,
    pub output_channels: u32,
    pub output_format: String,
    pub output_api: String,
    pub buffer_ms: u32,
    pub buffer_frames: u32,
    pub channel_mode: String,
    pub volume_status: String,
    pub os_mixer_status: String,
    pub bit_perfect_active: bool,
    pub direct_exclusive_active: bool,
    pub app_volume_enabled: bool,
    pub resampling: bool,
    pub bit_perfect_reason: String,
    pub eq_status: String,
    pub uac_hw_volume: bool,
    pub gapless_ready: bool,
    pub buffer_fill_pct: u32,
    pub played_frames: u64,
    pub uac_hw_vol_min_db: f32,
    pub uac_hw_vol_max_db: f32,
    pub uac_hw_vol_step_db: f32,
    pub uac_hw_vol_cur_db: f32,
    pub uac_hw_vol_channels: String,
    pub usb_sync_mode: String,
    pub usb_bus_speed: String,
    pub output_device: String,
    pub replay_gain_status: String,
    pub dsp_fx_status: String,
    pub stream_buffered_ahead_ms: u64,
    pub stream_from_cache: bool,
    pub stream_range_supported: bool,
    pub live_peak_l_db: f32,
    pub live_peak_r_db: f32,
    pub live_rms_db: f32,
    pub live_peak_db: f32,
    pub live_bass_db: f32,
    pub last_error: Option<String>,
}

pub fn format_hz_khz(hz: u32) -> String {
    if hz == 0 {
        return "—".to_string();
    }
    let khz = hz as f64 / 1000.0;
    if (khz - khz.round()).abs() < 0.05 {
        format!("{} kHz ({hz} Hz)", khz.round() as i32)
    } else {
        format!("{:.1} kHz ({hz} Hz)", khz)
    }
}

impl AudioSnapshot {
    /// Ringkasan jalur sinyal aktif (ala Audio Pipeline di BitChord Desktop).
    pub fn pipeline_summary(&self) -> String {
        if self.status == PlaybackStatus::Stopped {
            return format!("Siap · {}", self.output_device);
        }
        let src_khz = self.sample_rate as f64 / 1000.0;
        let out_khz = self.output_sample_rate as f64 / 1000.0;
        let src_sr = if (src_khz - src_khz.round()).abs() < 0.05 {
            format!("{} kHz", src_khz.round() as i32)
        } else {
            format!("{:.1} kHz", src_khz)
        };
        let out_sr = if (out_khz - out_khz.round()).abs() < 0.05 {
            format!("{} kHz", out_khz.round() as i32)
        } else {
            format!("{:.1} kHz", out_khz)
        };
        let bits = if self.source_bit_depth > 0 {
            format!("{}-bit / ", self.source_bit_depth)
        } else {
            String::new()
        };
        let mode_tag = if self.bit_perfect_active {
            "Bit-Perfect"
        } else if self.resampling {
            "Resampled"
        } else {
            "Shared"
        };
        format!(
            "{bits}{src_sr} ({} ch) -> {out_sr} · {} ch · {} [{mode_tag}]",
            self.channels, self.output_channels, self.output_format
        )
    }

    /// Label singkat output aktif untuk badge bar atas (`DAC · <nama>` atau `Shared · <nama>`).
    pub fn short_output_label(&self) -> String {
        let dev = self.output_device.trim();
        if self.direct_exclusive_active {
            let clean = dev.strip_prefix("ALSA Direct · ").unwrap_or(dev);
            format!("DAC · {clean}")
        } else if dev.starts_with("Shared · ") {
            dev.to_string()
        } else {
            format!("Shared · {dev}")
        }
    }
}

/// Sumber audio yang dapat dibuka oleh decoder `symphonia`.
#[derive(Debug, Clone)]
pub enum AudioInput {
    LocalFile { path: PathBuf, codec_hint: String },
    HttpUrl {
        url: String,
        codec_hint: String,
        /// Estimasi byte/detik track untuk menghitung jendela prefetch (default ~150 KB/s).
        expected_bytes_per_sec: Option<u64>,
        /// Bearer token opsional untuk URL proxy /media yang butuh autentikasi.
        auth_header: Option<String>,
    },
}

enum EngineCmd {
    Play {
        input: AudioInput,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
        start_pos_ms: u64,
        play_gen: u64,
    },
    SwitchOutputSink {
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
    },
    Pause,
    Resume,
    Stop,
    StopForLoading,
    StopAndRelease(mpsc::Sender<()>),
    SeekMs(u64),
    SetDevice(Option<String>),
}

pub(crate) struct SharedState {
    status: Mutex<PlaybackStatus>,
    last_error: Mutex<Option<String>>,
    output_device: Mutex<String>,
    direct_dac_device: Mutex<String>,
    android_pcm_format: Mutex<String>,
    android_perf_mode: Mutex<String>,
    output_format: Mutex<String>,
    output_api: Mutex<String>,
    codec_name: Mutex<String>,
    bit_perfect_reason: Mutex<String>,
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    sample_rate: AtomicU32,
    source_bit_depth: AtomicU32,
    channels: AtomicU32,
    output_sample_rate: AtomicU32,
    output_bit_depth: AtomicU32,
    output_channels: AtomicU32,
    buffer_frames: AtomicU32,
    channel_mode: AtomicU32,
    exclusive_active: AtomicBool,
    direct_exclusive_active: AtomicBool,
    pub(crate) bit_perfect_app_volume: AtomicBool,
    pub(crate) bit_perfect_volume_mode: Mutex<String>,
    pub(crate) uac_hw_volume_active: AtomicBool,
    pub(crate) uac_hw_volume_db_q88: AtomicI32,
    pub(crate) uac_hw_vol_min_q88: AtomicI32,
    pub(crate) uac_hw_vol_max_q88: AtomicI32,
    pub(crate) uac_hw_vol_step_q88: AtomicU32,
    pub(crate) uac_hw_vol_channels: Mutex<String>,
    pub(crate) usb_sync_mode: Mutex<String>,
    pub(crate) usb_bus_speed: Mutex<String>,
    pub(crate) buffer_fill_pct: AtomicU32,
    pub(crate) played_frames: AtomicU64,
    pub(crate) live_peak_l_bits: AtomicU32,
    pub(crate) live_peak_r_bits: AtomicU32,
    pub(crate) live_rms_db_bits: AtomicU32,
    pub(crate) live_peak_db_bits: AtomicU32,
    pub(crate) live_bass_db_bits: AtomicU32,
    pub(crate) bass_lp_bits: AtomicU32,
    pub(crate) volume_bits: AtomicU32,
    replay_gain_bits: AtomicU32,
    pub(crate) replay_gain_mode: Mutex<String>,
    pub(crate) replay_gain_info: Mutex<ReplayGainInfo>,
    pub(crate) replay_gain_bypass_bp: AtomicBool,
    pub(crate) crossfade_secs: AtomicU32,
    pub(crate) stream_active: AtomicBool,
    pub(crate) released_by_idle: AtomicBool,
    pub(crate) buffer_ms: AtomicU32,
    pub(crate) muted: AtomicBool,
    eq_config: Mutex<EqConfig>,
    preloaded_next: Mutex<Option<PreloadedDecoder>>,
    preload_gen: AtomicU64,
    gapless_transitions: AtomicU64,
    temp_dir: Mutex<PathBuf>,
    stream_cache_prefetch_secs: AtomicU32,
    stream_cache_max_mb: AtomicU32,
    stream_cache_enabled: AtomicBool,
    stream_cache_account: Mutex<String>,
    pub(crate) stream_status: Arc<crate::stream_cache::StreamCacheStatus>,
    active_paused: Mutex<Option<Arc<AtomicBool>>>,
    active_stream_cancel: Mutex<Option<crate::stream_cache::StreamCancelHandle>>,
    cmd_gen: AtomicU64,
    underrun_frames: AtomicU64,
    underrun_events: AtomicU64,
}

struct PreloadedDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    src_rate: u32,
    src_bit_depth: u32,
    src_channels: usize,
    duration_ms: u64,
    codec_label: String,
    rg_info: ReplayGainInfo,
    is_remote_stream: bool,
    cancel_handle: Option<crate::stream_cache::StreamCancelHandle>,
    log_route: &'static str,
    log_host: String,
}

impl SharedState {
    fn new(volume: f32, muted: bool) -> Self {
        Self {
            status: Mutex::new(PlaybackStatus::Stopped),
            last_error: Mutex::new(None),
            output_device: Mutex::new("Default Output".to_string()),
            direct_dac_device: Mutex::new("auto".to_string()),
            android_pcm_format: Mutex::new("auto".to_string()),
            android_perf_mode: Mutex::new("low_latency".to_string()),
            output_format: Mutex::new("F32".to_string()),
            output_api: Mutex::new(if cfg!(target_os = "android") {
                "AAudio (CPAL)".to_string()
            } else {
                "CPAL Shared".to_string()
            }),
            codec_name: Mutex::new("FLAC".to_string()),
            bit_perfect_reason: Mutex::new("Nonaktif — menggunakan mixer OS".to_string()),
            position_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            sample_rate: AtomicU32::new(44_100),
            source_bit_depth: AtomicU32::new(16),
            channels: AtomicU32::new(2),
            output_sample_rate: AtomicU32::new(44_100),
            output_bit_depth: AtomicU32::new(32),
            output_channels: AtomicU32::new(2),
            buffer_frames: AtomicU32::new(0),
            channel_mode: AtomicU32::new(ChannelMode::Auto as u32),
            exclusive_active: AtomicBool::new(false),
            direct_exclusive_active: AtomicBool::new(false),
            bit_perfect_app_volume: AtomicBool::new(cfg!(target_os = "android")),
            bit_perfect_volume_mode: Mutex::new("auto".to_string()),
            uac_hw_volume_active: AtomicBool::new(false),
            uac_hw_volume_db_q88: AtomicI32::new(0),
            uac_hw_vol_min_q88: AtomicI32::new(0),
            uac_hw_vol_max_q88: AtomicI32::new(0),
            uac_hw_vol_step_q88: AtomicU32::new(0),
            uac_hw_vol_channels: Mutex::new(String::new()),
            usb_sync_mode: Mutex::new(String::new()),
            usb_bus_speed: Mutex::new(String::new()),
            buffer_fill_pct: AtomicU32::new(0),
            played_frames: AtomicU64::new(0),
            live_peak_l_bits: AtomicU32::new((-96.0_f32).to_bits()),
            live_peak_r_bits: AtomicU32::new((-96.0_f32).to_bits()),
            live_rms_db_bits: AtomicU32::new((-96.0_f32).to_bits()),
            live_peak_db_bits: AtomicU32::new((-96.0_f32).to_bits()),
            live_bass_db_bits: AtomicU32::new((-96.0_f32).to_bits()),
            bass_lp_bits: AtomicU32::new(0.0_f32.to_bits()),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            replay_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
            replay_gain_mode: Mutex::new("album".to_string()),
            replay_gain_info: Mutex::new(ReplayGainInfo::default()),
            replay_gain_bypass_bp: AtomicBool::new(true),
            crossfade_secs: AtomicU32::new(0),
            stream_active: AtomicBool::new(false),
            released_by_idle: AtomicBool::new(false),
            buffer_ms: AtomicU32::new(64),
            muted: AtomicBool::new(muted),
            eq_config: Mutex::new(EqConfig::default()),
            preloaded_next: Mutex::new(None),
            preload_gen: AtomicU64::new(0),
            gapless_transitions: AtomicU64::new(0),
            temp_dir: Mutex::new(std::env::temp_dir()),
            stream_cache_prefetch_secs: AtomicU32::new(10),
            stream_cache_max_mb: AtomicU32::new(512),
            stream_cache_enabled: AtomicBool::new(true),
            stream_cache_account: Mutex::new("local".to_string()),
            stream_status: Arc::new(crate::stream_cache::StreamCacheStatus::default()),
            active_paused: Mutex::new(None),
            active_stream_cancel: Mutex::new(None),
            cmd_gen: AtomicU64::new(0),
            underrun_frames: AtomicU64::new(0),
            underrun_events: AtomicU64::new(0),
        }
    }

    fn current_status(&self) -> PlaybackStatus {
        self.status
            .lock()
            .map(|g| *g)
            .unwrap_or(PlaybackStatus::Stopped)
    }

    /// Membungkam output audio dan membatalkan pembacaan stream yang sedang aktif secara instan
    /// dari thread pemanggil (UI/FFI) sebelum command stop selesai diproses worker.
    fn silence_and_cancel_active(&self) {
        if let Ok(guard) = self.active_paused.lock() {
            if let Some(ref p) = *guard {
                p.store(true, Ordering::SeqCst);
            }
        }
        if let Ok(guard) = self.active_stream_cancel.lock() {
            if let Some(ref c) = *guard {
                c.cancel();
            }
        }
    }

    fn clear_active_controls(&self) {
        if let Ok(mut guard) = self.active_paused.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.active_stream_cancel.lock() {
            *guard = None;
        }
    }

    fn is_active_stream_cancelled(&self) -> bool {
        self.active_stream_cancel
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|c| c.is_cancelled()))
            .unwrap_or(false)
    }

    fn refresh_replay_gain(&self) -> (f32, String) {
        let mode = self
            .replay_gain_mode
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "album".to_string());
        let info = self
            .replay_gain_info
            .lock()
            .map(|g| *g)
            .unwrap_or_default();
        let (lin, label) = compute_replay_gain_linear(info, &mode);
        self.replay_gain_bits.store(lin.to_bits(), Ordering::Relaxed);
        (lin, label)
    }

    fn set_status(&self, st: PlaybackStatus) {
        if let Ok(mut guard) = self.status.lock() {
            *guard = st;
        }
    }

    fn set_error(&self, err: Option<String>) {
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = err;
        }
    }
}

/// Meredam pesan error probe ALSA ke stderr di Linux (mis. `jack`, `oss`, `dsnoop`)
/// agar tidak mengotori terminal saat `cpal` memindai plugin PCM virtual.
#[cfg(target_os = "linux")]
fn silence_alsa_stderr_once() {
    use std::ffi::{c_char, c_int};
    use std::sync::Once;

    #[link(name = "asound")]
    extern "C" {
        fn snd_lib_error_set_handler(
            handler: Option<unsafe extern "C" fn(*const c_char, c_int, *const c_char, c_int, *const c_char)>,
        ) -> c_int;
    }

    unsafe extern "C" fn noop_handler(
        _file: *const c_char,
        _line: c_int,
        _func: *const c_char,
        _err: c_int,
        _fmt: *const c_char,
    ) {
    }

    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let _ = snd_lib_error_set_handler(Some(noop_handler));
    });
}

#[cfg(not(target_os = "linux"))]
fn silence_alsa_stderr_once() {}

/// Menyaring plugin virtual ALSA yang gagal atau tidak relevan sebagai perangkat output pemutaran.
pub fn is_clean_output_device_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    const NOISE_PREFIXES: &[&str] = &[
        "null",
        "oss",
        "jack",
        "dsnoop",
        "upmix",
        "vdownmix",
        "speex",
        "samplerate",
        "lavrate",
        "usbstream",
        "iec958",
        "spdif",
        "front",
        "sysdefault",
        "hw",
        "plughw",
        "dmix",
    ];
    if lower.starts_with("surround") || lower.starts_with("alsa direct") {
        return false;
    }
    !NOISE_PREFIXES
        .iter()
        .any(|p| lower == *p || lower.starts_with(&format!("{p}:")))
}

/// Mesin audio `symphonia` + `cpal` yang berjalan di thread khusus agar UI tetap responsif 60+ fps.
pub struct AudioEngine {
    tx: mpsc::Sender<EngineCmd>,
    shared: Arc<SharedState>,
}

impl AudioEngine {
    pub fn start(initial_volume: f32, initial_muted: bool) -> Self {
        silence_alsa_stderr_once();
        let (tx, rx) = mpsc::channel::<EngineCmd>();
        let shared = Arc::new(SharedState::new(initial_volume, initial_muted));
        let worker_shared = shared.clone();

        thread::Builder::new()
            .name("banksal-audio-worker".into())
            .spawn(move || audio_worker_loop(rx, worker_shared))
            .expect("gagal menjalankan thread audio worker");

        Self { tx, shared }
    }

    /// Mendapatkan daftar perangkat keluaran OS Shared yang bersih (PipeWire/Pulse/Default, tanpa plugin mentah ALSA).
    pub fn list_output_devices() -> Vec<OutputDeviceInfo> {
        silence_alsa_stderr_once();
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if let Ok(devs) = host.output_devices() {
            for dev in devs {
                if let Ok(name) = dev.name() {
                    let is_def = !default_name.is_empty() && name == default_name;
                    if !is_def && !is_clean_output_device_name(&name) {
                        continue;
                    }
                    if seen.insert(name.clone()) {
                        out.push(OutputDeviceInfo {
                            is_default: is_def,
                            name,
                        });
                    }
                }
            }
        }
        out.sort_by_key(|d| (!d.is_default, d.name.clone()));
        out.truncate(12);
        out
    }

    /// Mendeteksi seluruh perangkat hardware DAC fisik untuk mode Direct / Bit-Perfect.
    pub fn list_dac_devices() -> Vec<DacDeviceInfo> {
        #[cfg(target_os = "linux")]
        {
            return crate::linux_alsa::list_hw_devices()
                .into_iter()
                .map(|hw| DacDeviceInfo {
                    name: if hw.dev_name.is_empty() || hw.dev_name.eq_ignore_ascii_case("usb audio") {
                        hw.card_name.clone()
                    } else {
                        format!("{} — {}", hw.card_name, hw.dev_name)
                    },
                    subtitle: format!(
                        "{} · {}",
                        if hw.is_usb { "USB Audio" } else { "Hardware" },
                        hw.hw_id
                    ),
                    hw_id: hw.hw_id.clone(),
                    rates_label: hw.rates_label,
                    is_usb: hw.is_usb,
                    profile_key: format!("alsa:{}", hw.hw_id),
                })
                .collect();
        }
        #[cfg(target_os = "android")]
        {
            let mut devs = crate::android_usb_uac::list_usb_audio_devices();
            devs.extend(crate::android_aaudio::list_android_output_devices());
            return devs;
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            Self::list_output_devices()
                .into_iter()
                .map(|d| {
                    let profile_key = format!("desktop:{}", d.name);
                    DacDeviceInfo {
                        hw_id: d.name.clone(),
                        name: d.name,
                        subtitle: if d.is_default {
                            "Default OS Endpoint".into()
                        } else {
                            "Hardware Output".into()
                        },
                        rates_label: "Direct".into(),
                        is_usb: false,
                        profile_key,
                    }
                })
                .collect()
        }
    }

    pub fn set_direct_dac_device(&self, hw_id: &str) {
        if let Ok(mut guard) = self.shared.direct_dac_device.lock() {
            *guard = hw_id.trim().to_string();
        }
    }

    /// Meminta izin akses USB-OTG DAC di Android melalui dialog `UsbManager.requestPermission`.
    pub fn request_android_usb_permission(hw_id: &str) -> anyhow::Result<bool> {
        #[cfg(target_os = "android")]
        {
            return crate::android_usb_uac::request_usb_dac_permission(hw_id);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = hw_id;
            Ok(false)
        }
    }

    pub fn set_android_pcm_format(&self, fmt: &str) {
        if let Ok(mut guard) = self.shared.android_pcm_format.lock() {
            *guard = fmt.trim().to_string();
        }
    }

    pub fn set_android_perf_mode(&self, mode: &str) {
        if let Ok(mut guard) = self.shared.android_perf_mode.lock() {
            *guard = mode.trim().to_string();
        }
    }

    pub fn set_buffer_ms(&self, ms: u32) {
        self.shared
            .buffer_ms
            .store(ms.clamp(16, 500), Ordering::Relaxed);
    }

    pub fn set_replay_gain_mode(&self, mode: &str) {
        if let Ok(mut guard) = self.shared.replay_gain_mode.lock() {
            *guard = mode.trim().to_ascii_lowercase();
        }
        self.shared.refresh_replay_gain();
    }

    pub fn set_replay_gain_bypass_bit_perfect(&self, bypass: bool) {
        self.shared
            .replay_gain_bypass_bp
            .store(bypass, Ordering::Relaxed);
    }

    pub fn set_crossfade_secs(&self, secs: u32) {
        self.shared
            .crossfade_secs
            .store(secs.min(10), Ordering::Relaxed);
    }

    pub fn set_channel_mode(&self, mode: &str) {
        let cm = ChannelMode::from_str_lossy(mode);
        self.shared.channel_mode.store(cm as u32, Ordering::Relaxed);
    }

    pub fn set_bit_perfect_app_volume(&self, enabled: bool) {
        self.shared
            .bit_perfect_app_volume
            .store(enabled, Ordering::Relaxed);
    }

    pub fn set_bit_perfect_volume_mode(&self, mode: &str) {
        if let Ok(mut guard) = self.shared.bit_perfect_volume_mode.lock() {
            *guard = mode.trim().to_ascii_lowercase();
        }
    }

    pub fn play(
        &self,
        input: AudioInput,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
    ) {
        self.play_at(input, preferred_device, exclusive_bit_perfect, 0);
    }

    pub fn play_at(
        &self,
        input: AudioInput,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
        start_pos_ms: u64,
    ) {
        let play_gen = self.shared.cmd_gen.fetch_add(1, Ordering::SeqCst) + 1;
        // Segera batalkan stream/pre-fill lama yang mungkin sedang memblokir worker
        // agar penggantian track via play_at() langsung diproses tanpa menunggu timeout.
        self.shared.silence_and_cancel_active();
        self.shared.set_error(None);
        self.shared.set_status(PlaybackStatus::Loading);
        let _ = self.tx.send(EngineCmd::Play {
            input,
            preferred_device,
            exclusive_bit_perfect,
            start_pos_ms,
            play_gen,
        });
    }

    /// Menandai mesin audio sedang memuat track baru secara sinkron (sebelum request HTTP selesai):
    /// segera membungkam dan menghentikan track sebelumnya agar tidak ada suara lagu lama yang bocor
    /// selama track baru buffering, sekaligus menjaga status tetap `Loading`.
    pub fn mark_loading(&self) {
        self.shared.cmd_gen.fetch_add(1, Ordering::SeqCst);
        self.shared.silence_and_cancel_active();
        self.shared.set_status(PlaybackStatus::Loading);
        self.shared.position_ms.store(0, Ordering::Relaxed);
        self.shared.duration_ms.store(0, Ordering::Relaxed);
        self.shared.buffer_fill_pct.store(0, Ordering::Relaxed);
        self.shared.stream_status.reset();
        self.shared.set_error(None);
        let _ = self.tx.send(EngineCmd::StopForLoading);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(EngineCmd::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(EngineCmd::Resume);
    }

    pub fn stop(&self) {
        self.shared.cmd_gen.fetch_add(1, Ordering::SeqCst);
        self.shared.silence_and_cancel_active();
        let _ = self.tx.send(EngineCmd::Stop);
    }

    /// Menghentikan pemutaran secara sinkron dan memastikan hardware USB DAC / ALSA
    /// sudah dilepas kembali ke sistem operasi (dipakai saat swipe-from-recents atau kehilangan AudioFocus).
    pub fn stop_and_release_sync(&self) {
        self.shared.cmd_gen.fetch_add(1, Ordering::SeqCst);
        self.shared.silence_and_cancel_active();
        let (ack_tx, ack_rx) = mpsc::channel();
        if self.tx.send(EngineCmd::StopAndRelease(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_millis(2000));
        }
    }

    pub fn seek_ms(&self, ms: u64) {
        let _ = self.tx.send(EngineCmd::SeekMs(ms));
    }

    pub fn set_preferred_device(&self, dev: Option<String>) {
        let _ = self.tx.send(EngineCmd::SetDevice(dev));
    }

    pub fn is_stream_active(&self) -> bool {
        self.shared.stream_active.load(Ordering::SeqCst)
    }

    pub fn take_released_by_idle(&self) -> bool {
        self.shared.released_by_idle.swap(false, Ordering::SeqCst)
    }

    /// Menukar jalur output aktif (`ALSA Direct` <-> `CPAL Shared`) atau DAC/Channel secara live
    /// tanpa memutus unduhan stream HTTP maupun mengulang lagu.
    pub fn reconfigure_output(
        &self,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
    ) {
        let _ = self.tx.send(EngineCmd::SwitchOutputSink {
            preferred_device,
            exclusive_bit_perfect,
        });
    }

    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        self.shared
            .volume_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_temp_dir(&self, dir: impl Into<PathBuf>) {
        if let Ok(mut guard) = self.shared.temp_dir.lock() {
            *guard = dir.into();
        }
    }

    pub fn set_stream_cache_prefetch_secs(&self, secs: u32) {
        self.shared
            .stream_cache_prefetch_secs
            .store(secs.clamp(2, 30), Ordering::Relaxed);
    }

    pub fn set_stream_cache_max_mb(&self, mb: u32) {
        let clamped = mb.clamp(32, 4096);
        let prev = self
            .shared
            .stream_cache_max_mb
            .swap(clamped, Ordering::Relaxed);
        let base = self.stream_cache_base_dir();
        let account = self
            .shared
            .stream_cache_account
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "local".to_string());
        crate::stream_cache::set_active_account_limit(&base, &account, clamped);
        if clamped < prev {
            let _ = thread::Builder::new()
                .name("banksal-cache-trim".into())
                .spawn(move || {
                    crate::stream_cache::update_account_limit(&base, &account, clamped);
                });
        }
    }

    /// Menerapkan batas cache baru dan memangkas disk secara sinkron (untuk worker/FFI I/O thread).
    pub fn apply_stream_cache_max_mb_sync(
        &self,
        mb: u32,
    ) -> crate::stream_cache::StreamCacheStats {
        let clamped = mb.clamp(32, 4096);
        let prev = self
            .shared
            .stream_cache_max_mb
            .swap(clamped, Ordering::Relaxed);
        let base = self.stream_cache_base_dir();
        let account = self
            .shared
            .stream_cache_account
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "local".to_string());
        if clamped < prev {
            crate::stream_cache::update_account_limit(&base, &account, clamped);
        } else {
            crate::stream_cache::set_active_account_limit(&base, &account, clamped);
        }
        crate::stream_cache::cache_stats(&base, &account, clamped)
    }

    pub fn set_stream_cache_enabled(&self, enabled: bool) {
        self.shared
            .stream_cache_enabled
            .store(enabled, Ordering::Relaxed);
    }

    pub fn set_stream_cache_account(&self, account: &str) {
        let acc = account.trim().to_string();
        let changed = if let Ok(mut guard) = self.shared.stream_cache_account.lock() {
            let diff = *guard != acc;
            *guard = acc.clone();
            diff
        } else {
            false
        };
        if changed {
            let base = self.stream_cache_base_dir();
            let max_mb = self.shared.stream_cache_max_mb.load(Ordering::Relaxed);
            let _ = thread::Builder::new()
                .name("banksal-cache-trim".into())
                .spawn(move || {
                    crate::stream_cache::update_account_limit(&base, &acc, max_mb);
                });
        }
    }

    fn stream_cache_base_dir(&self) -> PathBuf {
        self.shared
            .temp_dir
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| std::env::temp_dir())
    }

    pub fn stream_cache_stats(&self) -> crate::stream_cache::StreamCacheStats {
        let base = self.stream_cache_base_dir();
        let account = self
            .shared
            .stream_cache_account
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "local".to_string());
        let max_mb = self.shared.stream_cache_max_mb.load(Ordering::Relaxed);
        crate::stream_cache::cache_stats(&base, &account, max_mb)
    }

    pub fn clear_stream_cache(&self) -> anyhow::Result<()> {
        let base = self.stream_cache_base_dir();
        let account = self
            .shared
            .stream_cache_account
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "local".to_string());
        crate::stream_cache::clear_cache(&base, Some(&account))
    }

    pub fn clear_stream_cache_for_account(&self, account: &str) -> anyhow::Result<()> {
        let base = self.stream_cache_base_dir();
        crate::stream_cache::clear_cache(&base, Some(account))
    }

    pub fn set_eq_config(&self, cfg: EqConfig) {
        if let Ok(mut guard) = self.shared.eq_config.lock() {
            *guard = cfg;
        }
    }

    /// Menyiapkan dekoder lagu berikutnya di latar belakang agar transisi Gapless 0 ms
    /// dapat menyambung langsung ke stream output aktif tanpa membuka ulang DAC / AAudio.
    pub fn preload_next(&self, input: AudioInput) {
        let gen = self.shared.preload_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let shared = self.shared.clone();
        let _ = thread::Builder::new()
            .name("banksal-gapless-preload".into())
            .spawn(move || {
                if let Ok(pre) = open_preloaded_decoder(input, &shared, false) {
                    if let Ok(mut guard) = shared.preloaded_next.lock() {
                        // Discard stale preloads invalidated by clear_next() or a newer preload_next().
                        if shared.preload_gen.load(Ordering::Acquire) == gen {
                            *guard = Some(pre);
                        }
                    }
                }
            });
    }

    pub fn clear_next(&self) {
        if let Ok(mut guard) = self.shared.preloaded_next.lock() {
            self.shared.preload_gen.fetch_add(1, Ordering::AcqRel);
            *guard = None;
        }
    }

    pub fn gapless_transitions(&self) -> u64 {
        self.shared.gapless_transitions.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let src_rate = self.shared.sample_rate.load(Ordering::Relaxed);
        let src_bits = self.shared.source_bit_depth.load(Ordering::Relaxed);
        let out_rate = self.shared.output_sample_rate.load(Ordering::Relaxed);
        let out_bits = self.shared.output_bit_depth.load(Ordering::Relaxed);
        let src_ch = self.shared.channels.load(Ordering::Relaxed);
        let out_ch = self.shared.output_channels.load(Ordering::Relaxed);
        let exclusive = self.shared.exclusive_active.load(Ordering::Relaxed);
        let direct_exclusive = self.shared.direct_exclusive_active.load(Ordering::Relaxed);
        let app_vol = self.shared.bit_perfect_app_volume.load(Ordering::Relaxed);
        let muted = self.shared.muted.load(Ordering::Relaxed);
        let vol_pct = (f32::from_bits(self.shared.volume_bits.load(Ordering::Relaxed)) * 100.0).round() as i32;
        let resampling = src_rate != out_rate;
        let ch_mode = ChannelMode::from_u32(self.shared.channel_mode.load(Ordering::Relaxed));
        let bypass_rg_bp = self.shared.replay_gain_bypass_bp.load(Ordering::Relaxed);
        let (rg_lin, rg_raw_status) = self.shared.refresh_replay_gain();
        let rg_active_in_bp = direct_exclusive && !bypass_rg_bp && app_vol && (rg_lin - 1.0).abs() > 1e-4;
        let bit_perfect_active = direct_exclusive
            && !resampling
            && src_ch == out_ch
            && ch_mode != ChannelMode::Mono
            && !rg_active_in_bp;

        let uac_hw_vol = self.shared.uac_hw_volume_active.load(Ordering::Relaxed) && direct_exclusive;
        let hw_db = self.shared.uac_hw_volume_db_q88.load(Ordering::Relaxed) as f32 / 256.0;
        let volume_status = if muted {
            "Dibisukan (Muted)".to_string()
        } else if direct_exclusive {
            if app_vol && uac_hw_vol {
                format!("USB DAC Hardware ({vol_pct}% · {hw_db:.1} dB · Bit-Exact)")
            } else if app_vol {
                format!("Aplikasi & Tombol HP ({vol_pct}% · Software 32-bit)")
            } else {
                "Terkunci 100% (0 dB · DAC Knob Eksternal)".to_string()
            }
        } else {
            format!("Software Mixer ({vol_pct}%)")
        };

        let eq_cfg = self
            .shared
            .eq_config
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let is_excl = direct_exclusive || exclusive;
        let eq_status = if is_excl {
            "Bypassed (Bit-Perfect 1:1)".to_string()
        } else if eq_cfg.enabled && eq_cfg.is_peq_mode() && !eq_cfg.is_eq_effectively_flat() {
            format!("Aktif (PEQ · {} filter)", eq_cfg.active_peq_count())
        } else if eq_cfg.enabled && !eq_cfg.is_eq_effectively_flat() {
            format!("Aktif (10-Band GEQ · {})", eq_cfg.preset)
        } else {
            "Nonaktif".to_string()
        };
        let replay_gain_status = if is_excl && bypass_rg_bp {
            "Bypassed (Bit-Perfect 1:1)".to_string()
        } else {
            rg_raw_status
        };
        let dsp_fx_status = if is_excl {
            "Bypassed (Bit-Perfect 1:1)".to_string()
        } else {
            let mut parts = Vec::new();
            if eq_cfg.crossfeed_enabled && eq_cfg.crossfeed_level > 0.01 {
                parts.push(format!("Crossfeed {}%", (eq_cfg.crossfeed_level * 100.0).round() as i32));
            }
            if eq_cfg.balance_lr_db.abs() >= 0.05 {
                let side = if eq_cfg.balance_lr_db > 0.0 { "R" } else { "L" };
                parts.push(format!("Bal {side} {:.1} dB", eq_cfg.balance_lr_db.abs()));
            }
            let cf_secs = self.shared.crossfade_secs.load(Ordering::Relaxed);
            if cf_secs > 0 {
                parts.push(format!("Crossfade {cf_secs}s"));
            }
            if parts.is_empty() {
                "Bypassed (Netral)".to_string()
            } else {
                parts.join(" · ")
            }
        };
        let gapless_ready = self
            .shared
            .preloaded_next
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false);

        let output_api = self
            .shared
            .output_api
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "CPAL Shared".to_string());

        let os_mixer_status = if direct_exclusive {
            if cfg!(target_os = "android") {
                if output_api.starts_with("USB Direct") {
                    format!("Bypassed ({output_api} · AudioFlinger dilewati)")
                } else {
                    "Bypassed (AAudio Exclusive MMAP)".to_string()
                }
            } else {
                "Bypassed (Tombol volume OS nonaktif)".to_string()
            }
        } else if cfg!(target_os = "android") {
            "Aktif (Android AudioFlinger Shared)".to_string()
        } else {
            "Aktif (PipeWire / Mixer OS)".to_string()
        };

        let pcm_data_rate_kbps = ((src_rate as u64 * src_bits as u64 * src_ch as u64) / 1000) as u32;
        let status = self
            .shared
            .status
            .lock()
            .map(|g| *g)
            .unwrap_or(PlaybackStatus::Stopped);

        AudioSnapshot {
            status,
            position_ms: self.shared.position_ms.load(Ordering::Relaxed),
            duration_ms: self.shared.duration_ms.load(Ordering::Relaxed),
            codec_name: self
                .shared
                .codec_name
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "FLAC".to_string()),
            sample_rate: src_rate,
            source_bit_depth: src_bits,
            channels: src_ch,
            pcm_data_rate_kbps,
            output_sample_rate: out_rate,
            output_bit_depth: out_bits,
            output_channels: out_ch,
            output_format: self
                .shared
                .output_format
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "F32".to_string()),
            output_api,
            buffer_ms: self.shared.buffer_ms.load(Ordering::Relaxed),
            buffer_frames: self.shared.buffer_frames.load(Ordering::Relaxed),
            channel_mode: ch_mode.label().to_string(),
            volume_status,
            os_mixer_status,
            bit_perfect_active,
            direct_exclusive_active: direct_exclusive,
            app_volume_enabled: app_vol && (direct_exclusive || exclusive),
            resampling,
            bit_perfect_reason: self
                .shared
                .bit_perfect_reason
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            eq_status,
            uac_hw_volume: uac_hw_vol,
            gapless_ready,
            buffer_fill_pct: self.shared.buffer_fill_pct.load(Ordering::Relaxed),
            played_frames: self.shared.played_frames.load(Ordering::Relaxed),
            uac_hw_vol_min_db: self.shared.uac_hw_vol_min_q88.load(Ordering::Relaxed) as f32 / 256.0,
            uac_hw_vol_max_db: self.shared.uac_hw_vol_max_q88.load(Ordering::Relaxed) as f32 / 256.0,
            uac_hw_vol_step_db: self.shared.uac_hw_vol_step_q88.load(Ordering::Relaxed) as f32 / 256.0,
            uac_hw_vol_cur_db: hw_db,
            uac_hw_vol_channels: self
                .shared
                .uac_hw_vol_channels
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            usb_sync_mode: self
                .shared
                .usb_sync_mode
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            usb_bus_speed: self
                .shared
                .usb_bus_speed
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            output_device: self
                .shared
                .output_device
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            replay_gain_status,
            dsp_fx_status,
            stream_buffered_ahead_ms: self
                .shared
                .stream_status
                .buffered_ahead_ms
                .load(Ordering::Relaxed),
            stream_from_cache: self.shared.stream_status.from_cache.load(Ordering::Relaxed),
            stream_range_supported: self
                .shared
                .stream_status
                .range_supported
                .load(Ordering::Relaxed),
            live_peak_l_db: if status == PlaybackStatus::Playing {
                f32::from_bits(self.shared.live_peak_l_bits.load(Ordering::Relaxed))
            } else {
                -96.0
            },
            live_peak_r_db: if status == PlaybackStatus::Playing {
                f32::from_bits(self.shared.live_peak_r_bits.load(Ordering::Relaxed))
            } else {
                -96.0
            },
            live_rms_db: if status == PlaybackStatus::Playing {
                f32::from_bits(self.shared.live_rms_db_bits.load(Ordering::Relaxed))
            } else {
                -96.0
            },
            live_peak_db: if status == PlaybackStatus::Playing {
                f32::from_bits(self.shared.live_peak_db_bits.load(Ordering::Relaxed))
            } else {
                -96.0
            },
            live_bass_db: if status == PlaybackStatus::Playing {
                f32::from_bits(self.shared.live_bass_db_bits.load(Ordering::Relaxed))
            } else {
                -96.0
            },
            last_error: self.shared.last_error.lock().ok().and_then(|g| g.clone()),
        }
    }
}

pub(crate) struct PcmQueue {
    pub(crate) samples: VecDeque<f32>,
    pub(crate) eof: bool,
    pub(crate) played_frames: u64,
    pub(crate) track_start_offset_frames: u64,
    pub(crate) channels: usize,
}

impl PcmQueue {
    #[inline]
    pub(crate) fn effective_played_frames(&self) -> u64 {
        self.played_frames.saturating_sub(self.track_start_offset_frames)
    }
}

#[allow(dead_code)]
enum ActiveOutputSink {
    Cpal(Stream),
    #[cfg(target_os = "linux")]
    AlsaDirect(crate::linux_alsa::AlsaDirectStream),
    #[cfg(target_os = "android")]
    AndroidOboe(crate::android_aaudio::AndroidOboeStream),
    #[cfg(target_os = "android")]
    AndroidUsbUac(crate::android_usb_uac::AndroidUsbUacStream),
}

impl ActiveOutputSink {
    fn is_alsa_direct(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(self, Self::AlsaDirect(_))
        }
        #[cfg(target_os = "android")]
        {
            matches!(self, Self::AndroidUsbUac(_))
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            false
        }
    }

    fn set_android_usb_reset_on_drop(&self, reset: bool) {
        #[cfg(target_os = "android")]
        if let Self::AndroidUsbUac(stream) = self {
            stream.set_reset_on_drop(reset);
        }
        #[cfg(not(target_os = "android"))]
        let _ = reset;
    }
}

struct ActiveDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    src_rate: u32,
    src_bit_depth: u32,
    src_channels: usize,
    dst_rate: u32,
    dst_channels: usize,
    duration_ms: u64,
    decoded_src_frames: u64,
    pending_cross_rate_next: Option<Box<PreloadedDecoder>>,
    crossfade_next: Option<Box<PreloadedDecoder>>,
    crossfade_leftover: VecDeque<f32>,
    crossfade_total_frames: u64,
    crossfade_done_frames: u64,
    crossfade_next_src_frames: u64,
    equalizer: TenBandEqualizer,
    is_remote_stream: bool,
    cancel_handle: Option<crate::stream_cache::StreamCancelHandle>,
    shared: Arc<SharedState>,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    _sink: Option<ActiveOutputSink>,
}

fn flush_underrun_log(shared: &SharedState, dst_rate: u32, fill_pct: u32, is_remote: bool) {
    let frames = shared.underrun_frames.swap(0, Ordering::Relaxed);
    let events = shared.underrun_events.swap(0, Ordering::Relaxed);
    if frames > 0 {
        let silent_ms = (frames * 1000) / dst_rate.max(1) as u64;
        crate::diag_log::record(
            "audio",
            "pcm_underrun",
            &format!(
                "silent_ms={silent_ms} frames={frames} events={events} fill_pct={fill_pct} ahead_ms={} remote={is_remote}",
                shared.stream_status.buffered_ahead_ms.load(Ordering::Relaxed)
            ),
        );
    }
}

fn audio_worker_loop(rx: mpsc::Receiver<EngineCmd>, shared: Arc<SharedState>) {
    let mut active: Option<ActiveDecoder> = None;
    let mut preferred_dev: Option<String> = None;
    let mut paused_since: Option<Instant> = None;
    let mut last_underrun_flush = Instant::now();

    loop {
        shared
            .stream_active
            .store(active.is_some(), Ordering::SeqCst);
        if let Some(ref mut dec) = active {
            // Drain pending commands without blocking playback decoding.
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    EngineCmd::Play {
                        input,
                        preferred_device,
                        exclusive_bit_perfect,
                        start_pos_ms,
                        play_gen,
                    } => {
                        if shared.cmd_gen.load(Ordering::SeqCst) != play_gen {
                            continue;
                        }
                        preferred_dev = preferred_device.clone();
                        let was_direct = active
                            .as_ref()
                            .and_then(|d| d._sink.as_ref())
                            .map(ActiveOutputSink::is_alsa_direct)
                            .unwrap_or(false);
                        let staying_usb_direct = {
                            let pref = shared
                                .direct_dac_device
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            exclusive_bit_perfect
                                && (pref.is_empty()
                                    || pref.eq_ignore_ascii_case("auto")
                                    || pref.starts_with("usb_direct:"))
                        };
                        if let Some(sink) = active.as_ref().and_then(|d| d._sink.as_ref()) {
                            sink.set_android_usb_reset_on_drop(!staying_usb_direct);
                        }
                        active = None;
                        if was_direct && !staying_usb_direct {
                            #[cfg(target_os = "linux")]
                            {
                                crate::linux_alsa::release_card_reservation();
                                crate::linux_alsa::wait_for_pipewire_restore(true);
                            }
                            #[cfg(target_os = "android")]
                            thread::sleep(Duration::from_millis(450));
                            #[cfg(not(any(target_os = "linux", target_os = "android")))]
                            thread::sleep(Duration::from_millis(120));
                        }
                        match start_playback(
                            input,
                            preferred_device,
                            exclusive_bit_perfect,
                            start_pos_ms,
                            play_gen,
                            &shared,
                        ) {
                            Ok(new_dec) => {
                                if shared.cmd_gen.load(Ordering::SeqCst) == play_gen {
                                    active = Some(new_dec);
                                } else {
                                    drop(new_dec);
                                    shared.clear_active_controls();
                                }
                            }
                            Err(err) => {
                                if shared.cmd_gen.load(Ordering::SeqCst) == play_gen
                                    && !shared.is_active_stream_cancelled()
                                {
                                    shared.clear_active_controls();
                                    crate::diag_log::record(
                                        "audio",
                                        "start_err",
                                        &format!("err={err}"),
                                    );
                                    shared.set_error(Some(err.to_string()));
                                    shared.set_status(PlaybackStatus::Error);
                                }
                            }
                        }
                        break;
                    }
                    EngineCmd::SwitchOutputSink {
                        preferred_device,
                        exclusive_bit_perfect,
                    } => {
                        preferred_dev = preferred_device.clone();
                        let old_rate = dec.dst_rate;
                        let old_ch = dec.dst_channels;
                        let was_direct = dec
                            ._sink
                            .as_ref()
                            .map(ActiveOutputSink::is_alsa_direct)
                            .unwrap_or(false);
                        let staying_usb_direct = {
                            let pref = shared
                                .direct_dac_device
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            exclusive_bit_perfect
                                && (pref.is_empty()
                                    || pref.eq_ignore_ascii_case("auto")
                                    || pref.starts_with("usb_direct:"))
                        };
                        if let Some(sink) = dec._sink.as_ref() {
                            sink.set_android_usb_reset_on_drop(!staying_usb_direct);
                        }
                        dec._sink = None;
                        if was_direct && !staying_usb_direct {
                            #[cfg(target_os = "linux")]
                            {
                                crate::linux_alsa::release_card_reservation();
                                crate::linux_alsa::wait_for_pipewire_restore(true);
                            }
                            #[cfg(target_os = "android")]
                            thread::sleep(Duration::from_millis(450));
                            #[cfg(not(any(target_os = "linux", target_os = "android")))]
                            thread::sleep(Duration::from_millis(120));
                        }
                        match open_output_sink(
                            preferred_device,
                            exclusive_bit_perfect,
                            dec.src_rate,
                            dec.src_bit_depth,
                            dec.src_channels,
                            dec.pcm.clone(),
                            dec.paused.clone(),
                            &shared,
                        ) {
                            Ok((new_sink, new_rate, new_ch)) => {
                                if new_rate != old_rate || new_ch != old_ch {
                                    let pos_ms = shared.position_ms.load(Ordering::Relaxed);
                                    if let Ok(mut q) = dec.pcm.0.lock() {
                                        q.samples.clear();
                                        q.channels = new_ch;
                                        q.track_start_offset_frames = 0;
                                        q.played_frames = (pos_ms * new_rate as u64) / 1000;
                                    }
                                }
                                dec.dst_rate = new_rate;
                                dec.dst_channels = new_ch;
                                dec._sink = Some(new_sink);
                                shared.set_error(None);
                            }
                            Err(err) => {
                                shared.set_error(Some(err.to_string()));
                            }
                        }
                    }
                    EngineCmd::Pause => {
                        dec.paused.store(true, Ordering::Relaxed);
                        paused_since.get_or_insert_with(Instant::now);
                        shared.set_status(PlaybackStatus::Paused);
                    }
                    EngineCmd::Resume => {
                        dec.paused.store(false, Ordering::Relaxed);
                        paused_since = None;
                        shared.released_by_idle.store(false, Ordering::SeqCst);
                        shared.set_status(PlaybackStatus::Playing);
                    }
                    EngineCmd::Stop => {
                        if let Some(sink) = active.as_ref().and_then(|d| d._sink.as_ref()) {
                            sink.set_android_usb_reset_on_drop(true);
                        }
                        active = None;
                        paused_since = None;
                        if let Ok(mut guard) = shared.preloaded_next.lock() {
                            *guard = None;
                        }
                        shared.clear_active_controls();
                        shared.stream_active.store(false, Ordering::SeqCst);
                        shared.released_by_idle.store(false, Ordering::SeqCst);
                        shared.exclusive_active.store(false, Ordering::Relaxed);
                        shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                        shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                        #[cfg(target_os = "linux")]
                        crate::linux_alsa::release_card_reservation();
                        shared.position_ms.store(0, Ordering::Relaxed);
                        shared.set_status(PlaybackStatus::Stopped);
                        break;
                    }
                    EngineCmd::StopForLoading => {
                        let staying_usb_direct = {
                            let pref = shared
                                .direct_dac_device
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            shared.exclusive_active.load(Ordering::Relaxed)
                                && (pref.is_empty()
                                    || pref.eq_ignore_ascii_case("auto")
                                    || pref.starts_with("usb_direct:"))
                        };
                        if let Some(sink) = active.as_ref().and_then(|d| d._sink.as_ref()) {
                            sink.set_android_usb_reset_on_drop(!staying_usb_direct);
                        }
                        active = None;
                        paused_since = None;
                        if let Ok(mut guard) = shared.preloaded_next.lock() {
                            shared.preload_gen.fetch_add(1, Ordering::AcqRel);
                            *guard = None;
                        }
                        shared.clear_active_controls();
                        shared.stream_active.store(false, Ordering::SeqCst);
                        shared.exclusive_active.store(false, Ordering::Relaxed);
                        shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                        shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                        shared.position_ms.store(0, Ordering::Relaxed);
                        shared.duration_ms.store(0, Ordering::Relaxed);
                        shared.buffer_fill_pct.store(0, Ordering::Relaxed);
                        shared.stream_status.reset();
                        shared.set_status(PlaybackStatus::Loading);
                        break;
                    }
                    EngineCmd::StopAndRelease(ack) => {
                        if let Some(sink) = active.as_ref().and_then(|d| d._sink.as_ref()) {
                            sink.set_android_usb_reset_on_drop(true);
                        }
                        active = None;
                        paused_since = None;
                        if let Ok(mut guard) = shared.preloaded_next.lock() {
                            *guard = None;
                        }
                        shared.clear_active_controls();
                        shared.stream_active.store(false, Ordering::SeqCst);
                        shared.exclusive_active.store(false, Ordering::Relaxed);
                        shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                        shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                        #[cfg(target_os = "linux")]
                        crate::linux_alsa::release_card_reservation();
                        shared.set_status(PlaybackStatus::Paused);
                        let _ = ack.send(());
                        break;
                    }
                    EngineCmd::SeekMs(ms) => {
                        if seek_decoder(dec, ms, &shared).is_err() {
                            // Biarkan pemutaran lanjut bila track tidak mendukung seek presisi.
                        }
                    }
                    EngineCmd::SetDevice(dev) => {
                        preferred_dev = dev;
                    }
                }
            }

            let Some(dec) = active.as_mut() else {
                continue;
            };

            if dec.paused.load(Ordering::Relaxed) {
                let since = paused_since.get_or_insert_with(Instant::now);
                // Ala BitChord IDLE_RELEASE: bila USB DAC Direct dijeda >= 8 detik,
                // kembalikan DAC secara otomatis ke OS Android agar app lain langsung berbunyi
                // tanpa menutup BANKSAL atau mencabut kabel.
                let is_android_usb_direct = cfg!(target_os = "android")
                    && dec
                        ._sink
                        .as_ref()
                        .map(ActiveOutputSink::is_alsa_direct)
                        .unwrap_or(false);
                if is_android_usb_direct && since.elapsed() >= Duration::from_secs(8) {
                    if let Some(sink) = dec._sink.as_ref() {
                        sink.set_android_usb_reset_on_drop(true);
                    }
                    active = None;
                    paused_since = None;
                    shared.stream_active.store(false, Ordering::SeqCst);
                    shared.released_by_idle.store(true, Ordering::SeqCst);
                    shared.exclusive_active.store(false, Ordering::Relaxed);
                    shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                    shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                    shared.set_status(PlaybackStatus::Paused);
                    continue;
                }
                thread::sleep(Duration::from_millis(25));
                continue;
            }
            paused_since = None;

            // Untuk stream HTTP gunakan buffer PCM software minimal 750 ms agar tahan jitter
            // Hi-Res, sementara file lokal tetap 120 ms agar perubahan EQ/channel tetap responsif.
            let min_pcm_ms = if dec.is_remote_stream { 750 } else { 120 };
            let buf_ms = shared.buffer_ms.load(Ordering::Relaxed).max(min_pcm_ms) as usize;
            let target_samples = (dec.dst_rate as usize * dec.dst_channels * buf_ms) / 1000;
            let (need_more, fill_pct, frames_now) = {
                let (lock, _) = &*dec.pcm;
                let q = lock.lock().unwrap();
                let pct = if target_samples > 0 {
                    ((q.samples.len() * 100) / target_samples).min(100) as u32
                } else {
                    0
                };
                (!q.eof && q.samples.len() < target_samples, pct, q.effective_played_frames())
            };
            shared.buffer_fill_pct.store(fill_pct, Ordering::Relaxed);
            shared.played_frames.store(frames_now, Ordering::Relaxed);
            if last_underrun_flush.elapsed() >= Duration::from_millis(500) {
                last_underrun_flush = Instant::now();
                flush_underrun_log(&shared, dec.dst_rate, fill_pct, dec.is_remote_stream);
            }

            if !need_more {
                // Periksa apakah semua sisa sampel sudah diputar saat EOF.
                let finished = {
                    let (lock, _) = &*dec.pcm;
                    let q = lock.lock().unwrap();
                    q.eof && q.samples.is_empty()
                };
                if finished {
                    if let Some(next_pre) = dec.pending_cross_rate_next.take() {
                        let excl_bp = shared.exclusive_active.load(Ordering::Relaxed);
                        let staying_usb_direct = {
                            let pref = shared
                                .direct_dac_device
                                .lock()
                                .ok()
                                .map(|g| g.clone())
                                .unwrap_or_default();
                            excl_bp
                                && (pref.is_empty()
                                    || pref.eq_ignore_ascii_case("auto")
                                    || pref.starts_with("usb_direct:"))
                        };
                        if let Some(sink) = dec._sink.as_ref() {
                            sink.set_android_usb_reset_on_drop(!staying_usb_direct);
                        }
                        active = None;
                        let gapless_gen = shared.cmd_gen.load(Ordering::SeqCst);
                        match start_playback_from_preloaded(
                            *next_pre,
                            preferred_dev.clone(),
                            excl_bp,
                            0,
                            Some(gapless_gen),
                            true,
                            &shared,
                        ) {
                            Ok(new_dec) => {
                                if shared.cmd_gen.load(Ordering::SeqCst) == gapless_gen {
                                    active = Some(new_dec);
                                    shared.gapless_transitions.fetch_add(1, Ordering::SeqCst);
                                } else {
                                    drop(new_dec);
                                }
                            }
                            Err(err) => {
                                if shared.cmd_gen.load(Ordering::SeqCst) == gapless_gen
                                    && !shared.is_active_stream_cancelled()
                                {
                                    shared.set_error(Some(err.to_string()));
                                    shared.set_status(PlaybackStatus::Error);
                                }
                            }
                        }
                    } else {
                        flush_underrun_log(&shared, dec.dst_rate, fill_pct, dec.is_remote_stream);
                        active = None;
                        shared.clear_active_controls();
                        shared.set_status(PlaybackStatus::Ended);
                    }
                } else {
                    let frames = {
                        let (lock, _) = &*dec.pcm;
                        lock.lock().unwrap().effective_played_frames()
                    };
                    let ms = (frames * 1000) / dec.dst_rate.max(1) as u64;
                    shared.position_ms.store(ms, Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(12));
                }
                continue;
            }

            let decode_started = Instant::now();
            match decode_next_packet(dec) {
                Ok(true) => {
                    let dec_ms = decode_started.elapsed().as_millis();
                    if dec_ms >= 200 {
                        crate::diag_log::record(
                            "audio",
                            "decode_stall",
                            &format!(
                                "elapsed_ms={dec_ms} remote={} ahead_ms={} fill_pct={fill_pct}",
                                dec.is_remote_stream,
                                shared.stream_status.buffered_ahead_ms.load(Ordering::Relaxed)
                            ),
                        );
                    }
                    let frames = {
                        let (lock, _) = &*dec.pcm;
                        lock.lock().unwrap().effective_played_frames()
                    };
                    let ms = (frames * 1000) / dec.dst_rate.max(1) as u64;
                    shared.position_ms.store(ms, Ordering::Relaxed);
                }
                Ok(false) => {
                    // Prioritas 1: Jika sedang dalam crossfade Shared Mode dengan track berikutnya
                    if let Some(cf_next) = dec.crossfade_next.take() {
                        if cf_next.src_rate == dec.src_rate && cf_next.src_channels == dec.src_channels {
                            promote_preloaded_same_rate(dec, *cf_next, &shared, dec.crossfade_next_src_frames);
                            dec.crossfade_leftover.clear();
                            dec.crossfade_done_frames = 0;
                            dec.crossfade_total_frames = 0;
                            dec.crossfade_next_src_frames = 0;
                            continue;
                        } else {
                            dec.pending_cross_rate_next = Some(cf_next);
                        }
                    } else {
                        // True Gapless: same-rate 0 ms swap in-place, atau cross-rate pre-buffered
                        // promotion tepat saat ekor PCM selesai diputar tanpa re-download HTTP.
                        let next_opt = shared.preloaded_next.lock().ok().and_then(|mut g| g.take());
                        if let Some(pre) = next_opt {
                            if pre.src_rate == dec.src_rate && pre.src_channels == dec.src_channels {
                                promote_preloaded_same_rate(dec, pre, &shared, 0);
                                continue;
                            } else {
                                dec.pending_cross_rate_next = Some(Box::new(pre));
                            }
                        }
                    }
                    let (lock, cvar) = &*dec.pcm;
                    lock.lock().unwrap().eof = true;
                    cvar.notify_all();
                }
                Err(err) => {
                    let cancelled = dec
                        .cancel_handle
                        .as_ref()
                        .map(|c| c.is_cancelled())
                        .unwrap_or(false);
                    if cancelled {
                        active = None;
                        shared.clear_active_controls();
                    } else {
                        crate::diag_log::record(
                            "audio",
                            "decode_err",
                            &format!("remote={} err={err}", dec.is_remote_stream),
                        );
                        shared.set_error(Some(err.to_string()));
                        shared.set_status(PlaybackStatus::Error);
                        active = None;
                        shared.clear_active_controls();
                    }
                }
            }
        } else {
            let cmd = match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(c) => c,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Jika tidak ada track berikutnya dalam 500 ms setelah selesai/error
                    // (dan tidak sedang Loading track baru), lepaskan reservasi ALSA.
                    #[cfg(target_os = "linux")]
                    if shared.current_status() != PlaybackStatus::Loading {
                        crate::linux_alsa::release_card_reservation();
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            match cmd {
                EngineCmd::Play {
                    input,
                    preferred_device,
                    exclusive_bit_perfect,
                    start_pos_ms,
                    play_gen,
                } => {
                    if shared.cmd_gen.load(Ordering::SeqCst) != play_gen {
                        continue;
                    }
                    preferred_dev = preferred_device.clone().or(preferred_dev);
                    if !exclusive_bit_perfect {
                        #[cfg(target_os = "linux")]
                        if crate::linux_alsa::release_card_reservation() {
                            crate::linux_alsa::wait_for_pipewire_restore(true);
                        }
                    }
                    match start_playback(
                        input,
                        preferred_dev.clone(),
                        exclusive_bit_perfect,
                        start_pos_ms,
                        play_gen,
                        &shared,
                    ) {
                        Ok(new_dec) => {
                            if shared.cmd_gen.load(Ordering::SeqCst) == play_gen {
                                active = Some(new_dec);
                            } else {
                                drop(new_dec);
                                shared.clear_active_controls();
                            }
                        }
                        Err(err) => {
                            if shared.cmd_gen.load(Ordering::SeqCst) == play_gen
                                && !shared.is_active_stream_cancelled()
                            {
                                crate::diag_log::record(
                                    "audio",
                                    "start_err",
                                    &format!("err={err}"),
                                );
                                shared.set_error(Some(err.to_string()));
                                shared.set_status(PlaybackStatus::Error);
                            }
                        }
                    }
                }
                EngineCmd::Stop => {
                    #[cfg(target_os = "linux")]
                    crate::linux_alsa::release_card_reservation();
                    shared.clear_active_controls();
                    shared.exclusive_active.store(false, Ordering::Relaxed);
                    shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                    shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                    shared.position_ms.store(0, Ordering::Relaxed);
                    shared.set_status(PlaybackStatus::Stopped);
                }
                EngineCmd::StopForLoading => {
                    shared.clear_active_controls();
                    shared.exclusive_active.store(false, Ordering::Relaxed);
                    shared.direct_exclusive_active.store(false, Ordering::Relaxed);
                    shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                    shared.position_ms.store(0, Ordering::Relaxed);
                    shared.duration_ms.store(0, Ordering::Relaxed);
                    shared.buffer_fill_pct.store(0, Ordering::Relaxed);
                    shared.stream_status.reset();
                    shared.set_status(PlaybackStatus::Loading);
                }
                EngineCmd::StopAndRelease(ack) => {
                    #[cfg(target_os = "linux")]
                    crate::linux_alsa::release_card_reservation();
                    shared.clear_active_controls();
                    let _ = ack.send(());
                }
                EngineCmd::SetDevice(dev) => {
                    preferred_dev = dev;
                }
                _ => {}
            }
        }
    }
}

/// Memetakan nama codec / ekstensi ke ekstensi kontainer yang tepat bagi `symphonia`
/// (mis. `alac` / `aac` dalam berkas `.m4a` harus memakai hint `m4a` agar `isomp4`
/// dipilih, bukan raw ADTS AAC demuxer yang gagal membaca kontainer MP4).
fn normalize_container_hint(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "alac" | "aac" | "m4a" | "mp4" | "mp4a" | "m4b" => "m4a",
        "flac" => "flac",
        "mp3" | "mpeg" => "mp3",
        "wav" | "wave" | "pcm" => "wav",
        "ogg" | "vorbis" | "opus" | "oga" => "ogg",
        _ => "",
    }
}

fn open_preloaded_decoder(
    input: AudioInput,
    shared: &Arc<SharedState>,
    register_as_active: bool,
) -> anyhow::Result<PreloadedDecoder> {
    let is_remote_stream = matches!(input, AudioInput::HttpUrl { .. });
    let mut cancel_handle: Option<crate::stream_cache::StreamCancelHandle> = None;
    let mut log_route: &'static str = "local";
    let mut log_host = String::new();
    let (source, ext_hint): (Box<dyn MediaSource>, String) = match input {
        AudioInput::LocalFile { path, codec_hint } => {
            if register_as_active {
                if let Ok(mut guard) = shared.active_stream_cancel.lock() {
                    *guard = None;
                }
            }
            let file = File::open(&path)?;
            let fallback_ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_string();
            let chosen = if codec_hint.trim().is_empty() {
                fallback_ext
            } else {
                codec_hint
            };
            (Box::new(file), chosen)
        }
        AudioInput::HttpUrl {
            url,
            codec_hint,
            expected_bytes_per_sec,
            auth_header,
        } => {
            let (h, r) = crate::diag_log::sanitize_url_for_log(&url);
            log_host = h;
            log_route = r;
            let tmp_dir = shared
                .temp_dir
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| std::env::temp_dir());
            let enabled = shared.stream_cache_enabled.load(Ordering::Relaxed);
            let src: Box<dyn MediaSource> = if enabled {
                let config = crate::stream_cache::StreamCacheConfig {
                    base_dir: tmp_dir.clone(),
                    prefetch_secs: shared.stream_cache_prefetch_secs.load(Ordering::Relaxed),
                    max_cache_mb: shared.stream_cache_max_mb.load(Ordering::Relaxed),
                    account: shared
                        .stream_cache_account
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_else(|_| "local".to_string()),
                };
                match crate::stream_cache::open_cached_source_with_auth_and_cancel(
                    &url,
                    &config,
                    expected_bytes_per_sec,
                    shared.stream_status.clone(),
                    auth_header.clone(),
                ) {
                    Ok((cached, handle)) => {
                        if register_as_active {
                            if let Ok(mut guard) = shared.active_stream_cancel.lock() {
                                *guard = Some(handle.clone());
                            }
                        }
                        cancel_handle = Some(handle);
                        cached
                    }
                    Err(err) => {
                        tracing::warn!("gagal membuka cache stream, fallback progresif: {err}");
                        let (prog, handle) =
                            ProgressiveHttpSource::open_with_cancel(url, tmp_dir, auth_header)?;
                        if register_as_active {
                            if let Ok(mut guard) = shared.active_stream_cancel.lock() {
                                *guard = Some(handle.clone());
                            }
                        }
                        cancel_handle = Some(handle);
                        Box::new(prog)
                    }
                }
            } else {
                let (prog, handle) =
                    ProgressiveHttpSource::open_with_cancel(url, tmp_dir, auth_header)?;
                if register_as_active {
                    if let Ok(mut guard) = shared.active_stream_cancel.lock() {
                        *guard = Some(handle.clone());
                    }
                }
                cancel_handle = Some(handle);
                Box::new(prog)
            };
            (src, codec_hint)
        }
    };

    let mss = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    let container_ext = normalize_container_hint(&ext_hint);
    if !container_ext.is_empty() {
        hint.with_extension(container_ext);
    }

    let mut probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions {
            enable_gapless: true,
            ..Default::default()
        },
        &MetadataOptions::default(),
    )?;

    let mut rg_info = ReplayGainInfo::default();
    if let Some(meta) = probed.metadata.get() {
        if let Some(rev) = meta.current() {
            extract_replay_gain_from_rev(rev, &mut rg_info);
        }
    }
    if let Some(rev) = probed.format.metadata().current() {
        extract_replay_gain_from_rev(rev, &mut rg_info);
    }

    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("tidak ada track audio valid dalam berkas"))?
        .clone();

    let track_id = track.id;
    let src_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let src_bit_depth = track.codec_params.bits_per_sample.unwrap_or(16);
    let src_channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(2)
        .max(1);
    let duration_ms = track
        .codec_params
        .n_frames
        .map(|n| (n * 1000) / src_rate.max(1) as u64)
        .unwrap_or(0);

    let decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())?;
    let codec_label = if ext_hint.trim().is_empty() {
        "PCM".to_string()
    } else {
        ext_hint.trim().to_ascii_uppercase()
    };

    Ok(PreloadedDecoder {
        format,
        decoder,
        track_id,
        src_rate,
        src_bit_depth,
        src_channels,
        duration_ms,
        codec_label,
        rg_info,
        is_remote_stream,
        cancel_handle,
        log_route,
        log_host,
    })
}

/// Menghitung `(track_start_offset_frames, initial_played_frames)` saat promosi track gapless/crossfade.
/// - Non-crossfade (`dst_frames == 0`): seluruh `queued_frames` adalah ekor track lama -> offset = `queued_frames`, played = 0.
/// - Crossfade (`dst_frames > 0`): `dst_frames` sampel track baru sudah masuk antrean; hanya bagian yang
///   benar-benar masih milik track lama (`queued_frames - dst_frames`) menjadi offset, sedangkan bagian track baru
///   yang sudah keluar ke DAC (`dst_frames - queued_frames`) menjadi `played_frames` awal.
fn compute_gapless_promotion_frames(queued_frames: u64, dst_frames: u64) -> (u64, u64) {
    let old_tail_frames = queued_frames.saturating_sub(dst_frames);
    let already_played_next = dst_frames.saturating_sub(queued_frames);
    (old_tail_frames, already_played_next)
}

fn promote_preloaded_same_rate(
    dec: &mut ActiveDecoder,
    pre: PreloadedDecoder,
    shared: &Arc<SharedState>,
    next_src_frames_consumed: u64,
) {
    dec.format = pre.format;
    dec.decoder = pre.decoder;
    dec.track_id = pre.track_id;
    dec.src_bit_depth = pre.src_bit_depth;
    dec.duration_ms = pre.duration_ms;
    dec.is_remote_stream = pre.is_remote_stream;
    dec.cancel_handle = pre.cancel_handle.clone();
    if let Ok(mut guard) = shared.active_stream_cancel.lock() {
        *guard = pre.cancel_handle;
    }
    dec.decoded_src_frames = next_src_frames_consumed;
    dec.equalizer.reset_states();
    let dst_frames = (next_src_frames_consumed * dec.dst_rate as u64) / pre.src_rate.max(1) as u64;
    let mut start_pos_ms = (next_src_frames_consumed * 1000) / pre.src_rate.max(1) as u64;
    if let Ok(mut q) = dec.pcm.0.lock() {
        let queued_frames = (q.samples.len() / q.channels.max(1)) as u64;
        let (old_tail_frames, already_played_next) =
            compute_gapless_promotion_frames(queued_frames, dst_frames);
        q.track_start_offset_frames = old_tail_frames;
        q.played_frames = already_played_next;
        q.eof = false;
        start_pos_ms = (already_played_next * 1000) / dec.dst_rate.max(1) as u64;
    }
    if let Ok(mut guard) = shared.replay_gain_info.lock() {
        *guard = pre.rg_info;
    }
    shared.refresh_replay_gain();
    shared.position_ms.store(start_pos_ms, Ordering::Relaxed);
    shared.duration_ms.store(pre.duration_ms, Ordering::Relaxed);
    shared.source_bit_depth.store(pre.src_bit_depth, Ordering::Relaxed);
    if let Ok(mut guard) = shared.codec_name.lock() {
        *guard = pre.codec_label;
    }
    shared.gapless_transitions.fetch_add(1, Ordering::SeqCst);
}

fn start_playback(
    input: AudioInput,
    preferred_device: Option<String>,
    exclusive_bit_perfect: bool,
    start_pos_ms: u64,
    play_gen: u64,
    shared: &Arc<SharedState>,
) -> anyhow::Result<ActiveDecoder> {
    if let Ok(mut guard) = shared.preloaded_next.lock() {
        shared.preload_gen.fetch_add(1, Ordering::AcqRel);
        *guard = None;
    }
    shared.stream_status.reset();
    let pre = open_preloaded_decoder(input, shared, true)?;
    start_playback_from_preloaded(
        pre,
        preferred_device,
        exclusive_bit_perfect,
        start_pos_ms,
        Some(play_gen),
        false,
        shared,
    )
}

struct StartupControlsGuard<'a> {
    shared: &'a SharedState,
    paused: Option<Arc<AtomicBool>>,
    cancel: Option<crate::stream_cache::StreamCancelHandle>,
    armed: bool,
}

impl Drop for StartupControlsGuard<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Some(ref own_paused) = self.paused {
            if let Ok(mut guard) = self.shared.active_paused.lock() {
                if guard.as_ref().map(|p| Arc::ptr_eq(p, own_paused)).unwrap_or(false) {
                    *guard = None;
                }
            }
        }
        if let Some(ref own_cancel) = self.cancel {
            if let Ok(mut guard) = self.shared.active_stream_cancel.lock() {
                if guard
                    .as_ref()
                    .map(|c| c.same_token(own_cancel))
                    .unwrap_or(false)
                {
                    *guard = None;
                }
            }
        }
    }
}

fn start_playback_from_preloaded(
    pre: PreloadedDecoder,
    preferred_device: Option<String>,
    exclusive_bit_perfect: bool,
    start_pos_ms: u64,
    expected_play_gen: Option<u64>,
    from_gapless: bool,
    shared: &Arc<SharedState>,
) -> anyhow::Result<ActiveDecoder> {
    shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
    let PreloadedDecoder {
        format,
        decoder,
        track_id,
        src_rate,
        src_bit_depth,
        src_channels,
        duration_ms,
        codec_label,
        rg_info,
        is_remote_stream,
        cancel_handle,
        log_route,
        log_host,
    } = pre;

    if let Ok(mut guard) = shared.replay_gain_info.lock() {
        *guard = rg_info;
    }
    shared.refresh_replay_gain();

    let ch_mode = ChannelMode::from_u32(shared.channel_mode.load(Ordering::Relaxed));
    let desired_channels: u16 = match ch_mode {
        ChannelMode::Stereo => 2,
        ChannelMode::Mono => 1,
        ChannelMode::Auto => src_channels as u16,
    };

    // Tahan output sink dalam keadaan jeda selama seek awal atau cold-start pre-fill PCM
    // (promosi cross-rate gapless langsung jalan tanpa jeda pre-fill blokir).
    let do_remote_prefill = is_remote_stream && !from_gapless;
    let start_paused_for_prefill = do_remote_prefill || start_pos_ms > 0;
    let paused = Arc::new(AtomicBool::new(start_paused_for_prefill));

    // Daftarkan kontrol pause & cancel sebelum operasi blocking (open_output_sink / pre-fill)
    // dan bersihkan otomatis bila startup gagal atau dibatalkan sebelum diserahkan ke worker.
    if let Ok(mut guard) = shared.active_paused.lock() {
        *guard = Some(paused.clone());
    }
    if let Ok(mut guard) = shared.active_stream_cancel.lock() {
        *guard = cancel_handle.clone();
    }
    let mut controls_guard = StartupControlsGuard {
        shared,
        paused: Some(paused.clone()),
        cancel: cancel_handle.clone(),
        armed: true,
    };
    if let Some(g) = expected_play_gen {
        if shared.cmd_gen.load(Ordering::SeqCst) != g {
            return Err(anyhow::anyhow!("stream tergantikan sebelum mulai"));
        }
    }
    let pcm = Arc::new((
        Mutex::new(PcmQueue {
            samples: VecDeque::with_capacity(
                src_rate.max(44_100) as usize * desired_channels.max(2) as usize,
            ),
            eof: false,
            played_frames: 0,
            track_start_offset_frames: 0,
            channels: desired_channels.max(1) as usize,
        }),
        Condvar::new(),
    ));

    shared.position_ms.store(start_pos_ms, Ordering::Relaxed);
    shared.duration_ms.store(duration_ms, Ordering::Relaxed);
    shared.sample_rate.store(src_rate, Ordering::Relaxed);
    shared.source_bit_depth.store(src_bit_depth, Ordering::Relaxed);
    shared.channels.store(src_channels as u32, Ordering::Relaxed);
    let codec_for_log = codec_label.clone();
    if let Ok(mut guard) = shared.codec_name.lock() {
        *guard = codec_label;
    }

    let (sink, dst_rate, dst_channels) = open_output_sink(
        preferred_device,
        exclusive_bit_perfect,
        src_rate,
        src_bit_depth,
        src_channels,
        pcm.clone(),
        paused.clone(),
        shared,
    )?;

    shared.underrun_frames.store(0, Ordering::Relaxed);
    shared.underrun_events.store(0, Ordering::Relaxed);

    let out_dev = shared
        .output_device
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let out_api = shared
        .output_api
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    crate::diag_log::record(
        "audio",
        "track_open",
        &format!(
            "source={} route={log_route} host={log_host} codec={codec_for_log} rate={src_rate} bits={src_bit_depth} ch={src_channels} out_rate={dst_rate} out_api=\"{out_api}\" dev=\"{out_dev}\" exclusive={exclusive_bit_perfect} buf_ms={} prefetch_secs={}",
            if is_remote_stream { "http" } else { "local" },
            shared.buffer_ms.load(Ordering::Relaxed),
            shared.stream_cache_prefetch_secs.load(Ordering::Relaxed)
        ),
    );

    let mut active_dec = ActiveDecoder {
        format,
        decoder,
        track_id,
        src_rate,
        src_bit_depth,
        src_channels,
        dst_rate,
        dst_channels,
        duration_ms,
        decoded_src_frames: 0,
        pending_cross_rate_next: None,
        crossfade_next: None,
        crossfade_leftover: VecDeque::new(),
        crossfade_total_frames: 0,
        crossfade_done_frames: 0,
        crossfade_next_src_frames: 0,
        equalizer: TenBandEqualizer::new(),
        is_remote_stream,
        cancel_handle,
        shared: shared.clone(),
        pcm,
        paused,
        _sink: Some(sink),
    };
    if start_pos_ms > 0 {
        let _ = seek_decoder(&mut active_dec, start_pos_ms, shared);
    }
    if do_remote_prefill {
        // Pre-fill software PCM ~500 ms sebelum membuka output audio untuk stream HTTP
        // agar batas cover-art/chunk awal (chunk 0-2) tidak memicu underrun di detik pertama.
        let prefill_target = (dst_rate as usize * dst_channels * 500) / 1000;
        while {
            let (lock, _) = &*active_dec.pcm;
            let q = lock.lock().unwrap();
            !q.eof && q.samples.len() < prefill_target
        } {
            let superseded = expected_play_gen
                .map(|g| shared.cmd_gen.load(Ordering::SeqCst) != g)
                .unwrap_or(false);
            let cancelled = active_dec
                .cancel_handle
                .as_ref()
                .map(|c| c.is_cancelled())
                .unwrap_or(false);
            if superseded || cancelled {
                return Err(anyhow::anyhow!("stream dibatalkan saat pre-fill"));
            }
            match decode_next_packet(&mut active_dec) {
                Ok(true) => {}
                Ok(false) => {
                    // Jangan tandai q.eof langsung di sini; biarkan worker utama memproses
                    // EOF melalui jalur normal agar promosi gapless tetap berjalan pada ekor pendek.
                    break;
                }
                Err(err) => return Err(err),
            }
        }
    }
    if let Some(g) = expected_play_gen {
        if shared.cmd_gen.load(Ordering::SeqCst) != g {
            return Err(anyhow::anyhow!("stream tergantikan sebelum mulai"));
        }
    }
    shared.underrun_frames.store(0, Ordering::Relaxed);
    shared.underrun_events.store(0, Ordering::Relaxed);
    if start_paused_for_prefill {
        active_dec.paused.store(false, Ordering::SeqCst);
    }
    shared.released_by_idle.store(false, Ordering::SeqCst);
    shared.stream_active.store(true, Ordering::SeqCst);
    shared.set_status(PlaybackStatus::Playing);
    controls_guard.armed = false;

    Ok(active_dec)
}

#[allow(clippy::too_many_arguments)]
fn open_output_sink(
    preferred_device: Option<String>,
    exclusive_bit_perfect: bool,
    src_rate: u32,
    src_bit_depth: u32,
    src_channels: usize,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: &Arc<SharedState>,
) -> anyhow::Result<(ActiveOutputSink, u32, usize)> {
    let ch_mode = ChannelMode::from_u32(shared.channel_mode.load(Ordering::Relaxed));
    let desired_channels: u16 = match ch_mode {
        ChannelMode::Stereo => 2,
        ChannelMode::Mono => 1,
        ChannelMode::Auto => src_channels as u16,
    };

    #[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(unused_mut))]
    let mut fallback_reason: Option<String> = None;
    #[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(unused_mut))]
    let mut direct_opened: Option<(
        ActiveOutputSink,
        u32,
        usize,
        u32,
        String,
        String,
        String,
        u32,
        bool,
        Option<String>,
    )> = None;

    #[cfg(target_os = "android")]
    {
        let dac_pref = shared
            .direct_dac_device
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_else(|| "auto".to_string());
        let pcm_fmt_pref = shared
            .android_pcm_format
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_else(|| "auto".to_string());
        let perf_pref = shared
            .android_perf_mode
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_else(|| "low_latency".to_string());

        let want_usb_direct = exclusive_bit_perfect
            && (dac_pref.is_empty()
                || dac_pref.eq_ignore_ascii_case("auto")
                || dac_pref.starts_with("usb_direct:"));

        let mut usb_direct_note: Option<String> = None;
        if want_usb_direct {
            let has_usb_dac = !crate::android_usb_uac::list_usb_audio_devices().is_empty();
            if has_usb_dac || dac_pref.starts_with("usb_direct:") {
                match crate::android_usb_uac::open_android_usb_uac_stream(
                    src_rate,
                    src_bit_depth,
                    desired_channels as usize,
                    &dac_pref,
                    &pcm_fmt_pref,
                    pcm.clone(),
                    paused.clone(),
                    shared.clone(),
                ) {
                    Ok((stream, info)) => {
                        let app_vol = shared.bit_perfect_app_volume.load(Ordering::Relaxed);
                        let reason = if info.sample_rate != src_rate {
                            format!(
                                "{} aktif ({} -> {}, batas clock hardware DAC)",
                                info.api_label,
                                format_hz_khz(src_rate),
                                format_hz_khz(info.sample_rate)
                            )
                        } else if app_vol {
                            format!(
                                "Aktif — Bit-Perfect {} 1:1 ke {} ({} · AudioFlinger dilewati · volume via aplikasi)",
                                info.uac_version.label(),
                                info.device_label,
                                info.format_label
                            )
                        } else {
                            format!(
                                "Aktif — Bit-Perfect {} 1:1 ke {} ({} · AudioFlinger & volume OS dilewati)",
                                info.uac_version.label(),
                                info.device_label,
                                info.format_label
                            )
                        };
                        direct_opened = Some((
                            ActiveOutputSink::AndroidUsbUac(stream),
                            info.sample_rate,
                            info.channels,
                            info.bit_depth,
                            info.format_label,
                            info.api_label,
                            info.device_label,
                            info.buffer_frames,
                            true,
                            Some(reason),
                        ));
                    }
                    Err(err) => {
                        tracing::warn!("USB Direct (UAC) gagal, fallback ke AAudio: {err}");
                        usb_direct_note = Some(err.to_string());
                    }
                }
            }
        }

        if direct_opened.is_none() {
            // Seperti DIRECT_HANDBACK_MS di BitChord: jika USB Direct baru saja melepas DAC,
            // tunggu hingga Android AudioService mengikat ulang USB_HEADSET sebelum membuka AAudio.
            if !want_usb_direct
                && crate::android_usb_uac::ms_since_last_release() < 3000
                && !crate::android_usb_uac::list_usb_audio_devices().is_empty()
            {
                let deadline = Instant::now() + Duration::from_millis(2400);
                while !crate::android_aaudio::has_usb_audio_output_device()
                    && Instant::now() < deadline
                {
                    thread::sleep(Duration::from_millis(60));
                }
            }
            match crate::android_aaudio::open_android_stream(
                src_rate,
                src_bit_depth,
                desired_channels,
                exclusive_bit_perfect,
                &dac_pref,
                &pcm_fmt_pref,
                &perf_pref,
                pcm.clone(),
                paused.clone(),
                shared.clone(),
            ) {
                Ok((stream, info)) => {
                    let reason = if info.exclusive_granted {
                        if info.sample_rate != src_rate {
                            format!(
                                "AAudio Exclusive aktif ({} -> {}, batas HAL/DAC Android)",
                                format_hz_khz(src_rate),
                                format_hz_khz(info.sample_rate)
                            )
                        } else if ch_mode == ChannelMode::Mono {
                            "AAudio Exclusive aktif (Downmix Mono)".to_string()
                        } else {
                            format!(
                                "Aktif — AAudio Exclusive 1:1 ke {} ({} · bypass AudioFlinger)",
                                info.device_label, info.format_label
                            )
                        }
                    } else if exclusive_bit_perfect {
                        if let Some(note) = usb_direct_note {
                            format!(
                                "USB Direct gagal ({note}); fallback ke {} ({})",
                                info.api_label,
                                format_hz_khz(info.sample_rate)
                            )
                        } else {
                            format!(
                                "{} — ROM/HAL Android menolak MMAP Exclusive (diuji: {}); jalur 1:1 {} tetap aktif lewat AudioFlinger",
                                info.api_label,
                                info.probed_exclusive_formats,
                                format_hz_khz(info.sample_rate)
                            )
                        }
                    } else {
                        format!(
                            "Nonaktif — {} melalui AudioFlinger ({})",
                            info.api_label,
                            format_hz_khz(info.sample_rate)
                        )
                    };
                    direct_opened = Some((
                        ActiveOutputSink::AndroidOboe(stream),
                        info.sample_rate,
                        info.channels,
                        info.bit_depth,
                        info.format_label,
                        info.api_label,
                        info.device_label,
                        info.buffer_frames,
                        info.exclusive_granted,
                        Some(reason),
                    ));
                }
                Err(err) => {
                    tracing::warn!("Oboe/AAudio langsung gagal, fallback ke CPAL: {err}");
                    fallback_reason = Some(err.to_string());
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if exclusive_bit_perfect {
            let dac_pref = shared
                .direct_dac_device
                .lock()
                .ok()
                .map(|g| g.clone())
                .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("auto"))
                .or_else(|| {
                    preferred_device
                        .as_deref()
                        .filter(|s| s.contains("hw:") || s.starts_with("ALSA Direct"))
                        .map(|s| s.to_string())
                });
            if let Some(hw) = crate::linux_alsa::resolve_hw_target(dac_pref.as_deref()) {
                match crate::linux_alsa::open_direct_stream(
                    hw,
                    src_rate,
                    src_bit_depth,
                    desired_channels,
                    pcm.clone(),
                    paused.clone(),
                    shared.clone(),
                ) {
                    Ok((stream, info)) => {
                        let out_rate = info.sample_rate;
                        let out_ch = info.channels;
                        if let Ok(mut q) = pcm.0.lock() {
                            q.channels = out_ch;
                        }
                        let out_bits = info.format.valid_bits(src_bit_depth);
                        let fmt_label = format!("{} ({}-bit)", info.format.label(), out_bits);
                        let api_label = format!("ALSA Direct ({})", info.hw_device.hw_id);
                        direct_opened = Some((
                            ActiveOutputSink::AlsaDirect(stream),
                            out_rate,
                            out_ch,
                            out_bits,
                            fmt_label,
                            api_label,
                            info.hw_device.display_name,
                            info.buffer_frames,
                            true,
                            None,
                        ));
                    }
                    Err(err) => {
                        tracing::warn!("ALSA Direct Bit-Perfect fallback ke CPAL Shared: {err}");
                        fallback_reason = Some(err.to_string());
                        crate::linux_alsa::wait_for_pipewire_restore(true);
                    }
                }
            } else {
                fallback_reason = Some("Endpoint ALSA DAC yang dipilih tidak ditemukan".into());
            }
        }
    }

    let (
        sink,
        dst_rate,
        dst_channels,
        out_bits,
        fmt_name,
        api_name,
        dev_name,
        buf_frames,
        direct_exclusive,
        reason,
    ) = if let Some((
        sink,
        out_rate,
        out_ch,
        out_bits,
        fmt_label,
        api_label,
        dev_name,
        buf_frames,
        is_direct_exclusive,
        custom_reason,
    )) = direct_opened
    {
        let app_vol = shared.bit_perfect_app_volume.load(Ordering::Relaxed);
        let rsn = custom_reason.unwrap_or_else(|| {
            if out_rate != src_rate {
                format!(
                    "Direct ALSA aktif ({} -> {}, batas hardware DAC)",
                    format_hz_khz(src_rate),
                    format_hz_khz(out_rate)
                )
            } else if ch_mode == ChannelMode::Mono {
                "Direct ALSA aktif (Downmix Mono)".to_string()
            } else if app_vol {
                format!("Aktif (Direct DAC {dev_name}) · Mixer OS dilewati · Volume via aplikasi")
            } else {
                format!("Aktif — Bit-Perfect 1:1 langsung ke {dev_name} (mixer & volume OS dilewati)")
            }
        });
        (
            sink,
            out_rate,
            out_ch,
            out_bits,
            fmt_label,
            api_label,
            dev_name,
            buf_frames,
            is_direct_exclusive,
            rsn,
        )
    } else {
        let (device, raw_dev_name) = pick_output_device(preferred_device.as_deref())?;
        #[cfg(target_os = "linux")]
        let dev_name = {
            let lower = raw_dev_name.trim().to_ascii_lowercase();
            if matches!(lower.as_str(), "default" | "default output" | "pipewire" | "pulse") {
                if let Some(pw_name) = crate::linux_alsa::active_pipewire_sink_label() {
                    format!("Shared · {pw_name}")
                } else {
                    format!("Shared · {raw_dev_name}")
                }
            } else {
                format!("Shared · {raw_dev_name}")
            }
        };
        #[cfg(not(target_os = "linux"))]
        let dev_name = format!("Shared · {raw_dev_name}");
        let (config, sample_format) = select_stream_config(
            &device,
            src_rate,
            src_bit_depth,
            desired_channels,
            exclusive_bit_perfect,
        )?;
        let out_rate = config.sample_rate.0;
        let out_ch = config.channels as usize;
        if let Ok(mut q) = pcm.0.lock() {
            q.channels = out_ch;
        }
        let (fmt_name, out_bits) = match sample_format {
            SampleFormat::I16 => ("I16 (16-bit)".to_string(), 16),
            SampleFormat::I32 => ("I32 (32-bit)".to_string(), 32),
            SampleFormat::F32 => ("F32 (Float32)".to_string(), 32),
            SampleFormat::F64 => ("F64 (Float64)".to_string(), 64),
            SampleFormat::U16 => ("U16 (16-bit)".to_string(), 16),
            _ => ("PCM".to_string(), 16),
        };
        let stream = build_cpal_stream(
            &device,
            &config,
            sample_format,
            pcm,
            paused,
            shared.clone(),
        )?;
        stream.play()?;
        let rsn = if let Some(fb) = fallback_reason {
            format!("Fallback Shared ({fb})")
        } else if exclusive_bit_perfect {
            "Jalur Shared OS (perangkat direct tidak dipilih)".to_string()
        } else {
            "Nonaktif — melalui mixer audio OS (PipeWire/CPAL)".to_string()
        };
        (
            ActiveOutputSink::Cpal(stream),
            out_rate,
            out_ch,
            out_bits,
            fmt_name,
            if cfg!(target_os = "android") {
                "AAudio (CPAL)".to_string()
            } else {
                "CPAL Shared (PipeWire/OS)".to_string()
            },
            dev_name,
            0,
            false,
            rsn,
        )
    };

    shared.output_sample_rate.store(dst_rate, Ordering::Relaxed);
    shared.output_bit_depth.store(out_bits, Ordering::Relaxed);
    shared.output_channels.store(dst_channels as u32, Ordering::Relaxed);
    shared.buffer_frames.store(buf_frames, Ordering::Relaxed);
    shared.exclusive_active.store(exclusive_bit_perfect, Ordering::Relaxed);
    shared.direct_exclusive_active.store(direct_exclusive, Ordering::Relaxed);
    if let Ok(mut guard) = shared.output_device.lock() {
        *guard = dev_name;
    }
    if let Ok(mut guard) = shared.output_format.lock() {
        *guard = fmt_name;
    }
    if let Ok(mut guard) = shared.output_api.lock() {
        *guard = api_name;
    }
    if let Ok(mut guard) = shared.bit_perfect_reason.lock() {
        *guard = reason;
    }

    Ok((sink, dst_rate, dst_channels))
}

fn decode_next_packet(dec: &mut ActiveDecoder) -> anyhow::Result<bool> {
    loop {
        let packet = match dec.format.next_packet() {
            Ok(pkt) => pkt,
            Err(SymphoniaError::IoError(err)) if err.kind() == io::ErrorKind::UnexpectedEof => {
                return Ok(false);
            }
            Err(SymphoniaError::ResetRequired) => {
                dec.decoder.reset();
                continue;
            }
            Err(err) => return Err(err.into()),
        };

        if packet.track_id() != dec.track_id {
            continue;
        }

        match dec.decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let frames = decoded.frames();
                dec.decoded_src_frames += frames as u64;
                let mut sbuf = SampleBuffer::<f32>::new(frames as u64, spec);
                sbuf.copy_interleaved_ref(decoded);
                let ch_mode = ChannelMode::from_u32(dec.shared.channel_mode.load(Ordering::Relaxed));
                let mut out_samples = route_and_resample_interleaved(
                    sbuf.samples(),
                    spec.rate.max(1),
                    spec.channels.count().max(1),
                    dec.dst_rate,
                    dec.dst_channels,
                    ch_mode,
                );
                // Aturan Emas Bit-Perfect: semua DSP (EQ/PEQ/Crossfeed/Balance/Crossfade)
                // otomatis di-bypass penuh saat Exclusive Bit-Perfect aktif.
                let is_exclusive = dec.shared.direct_exclusive_active.load(Ordering::Relaxed)
                    || dec.shared.exclusive_active.load(Ordering::Relaxed);
                if !is_exclusive {
                    let cf_secs = dec.shared.crossfade_secs.load(Ordering::Relaxed);
                    if cf_secs > 0 {
                        let cf_ms = (cf_secs as u64) * 1000;
                        let dec_pos_ms = (dec.decoded_src_frames * 1000) / dec.src_rate.max(1) as u64;
                        if dec.duration_ms > cf_ms + 3000
                            && dec.duration_ms.saturating_sub(dec_pos_ms) <= cf_ms
                        {
                            if dec.crossfade_next.is_none() {
                                if let Some(pre) = dec
                                    .shared
                                    .preloaded_next
                                    .lock()
                                    .ok()
                                    .and_then(|mut g| g.take())
                                {
                                    dec.crossfade_total_frames =
                                        (cf_secs as u64 * dec.dst_rate as u64).max(1);
                                    dec.crossfade_done_frames = 0;
                                    dec.crossfade_next_src_frames = 0;
                                    dec.crossfade_leftover.clear();
                                    dec.crossfade_next = Some(Box::new(pre));
                                }
                            }
                            if let Some(ref mut cf_next) = dec.crossfade_next {
                                apply_shared_crossfade(
                                    &mut out_samples,
                                    dec.dst_rate,
                                    dec.dst_channels,
                                    ch_mode,
                                    cf_next,
                                    &mut dec.crossfade_leftover,
                                    dec.crossfade_total_frames,
                                    &mut dec.crossfade_done_frames,
                                    &mut dec.crossfade_next_src_frames,
                                );
                            }
                        }
                    }

                    if let Ok(eq_cfg) = dec.shared.eq_config.lock() {
                        if !eq_cfg.is_effectively_flat() {
                            let cfg_clone = eq_cfg.clone();
                            drop(eq_cfg);
                            dec.equalizer.process_interleaved(
                                &mut out_samples,
                                &cfg_clone,
                                dec.dst_rate,
                                dec.dst_channels,
                            );
                        }
                    }
                }
                let (lock, _) = &*dec.pcm;
                let mut q = lock.lock().unwrap();
                q.samples.extend(out_samples);
                return Ok(true);
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(err.into()),
        }
    }
}

fn seek_decoder(
    dec: &mut ActiveDecoder,
    ms: u64,
    shared: &Arc<SharedState>,
) -> anyhow::Result<()> {
    let secs = ms / 1000;
    let frac = ((ms % 1000) as f64) / 1000.0;
    dec.format.seek(
        SeekMode::Accurate,
        SeekTo::Time {
            time: Time::new(secs, frac),
            track_id: Some(dec.track_id),
        },
    )?;
    dec.decoder.reset();
    dec.decoded_src_frames = (ms * dec.src_rate.max(1) as u64) / 1000;
    dec.pending_cross_rate_next = None;
    dec.crossfade_next = None;
    dec.crossfade_leftover.clear();
    dec.crossfade_done_frames = 0;
    let target_frames = (ms * dec.dst_rate as u64) / 1000;
    let (lock, _) = &*dec.pcm;
    let mut q = lock.lock().unwrap();
    q.samples.clear();
    q.eof = false;
    q.track_start_offset_frames = 0;
    q.played_frames = target_frames;
    shared.position_ms.store(ms, Ordering::Relaxed);
    Ok(())
}

fn pick_output_device(preferred: Option<&str>) -> anyhow::Result<(cpal::Device, String)> {
    let host = cpal::default_host();
    if let Some(pref) = preferred
        .map(str::trim)
        .filter(|s| !s.is_empty() && is_clean_output_device_name(s))
    {
        if let Ok(devs) = host.output_devices() {
            for dev in devs {
                if dev.name().ok().as_deref() == Some(pref) {
                    return Ok((dev, pref.to_string()));
                }
            }
        }
    }
    let dev = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("tidak ditemukan perangkat output audio"))?;
    let name = dev.name().unwrap_or_else(|_| "Default Output".to_string());
    Ok((dev, name))
}

fn select_stream_config(
    device: &cpal::Device,
    src_rate: u32,
    src_bit_depth: u32,
    desired_channels: u16,
    exclusive_bit_perfect: bool,
) -> anyhow::Result<(StreamConfig, SampleFormat)> {
    if exclusive_bit_perfect || desired_channels == 1 {
        if let Ok(ranges) = device.supported_output_configs() {
            let mut best: Option<(i32, StreamConfig, SampleFormat)> = None;
            for range in ranges {
                let fmt = range.sample_format();
                if !matches!(
                    fmt,
                    SampleFormat::F32
                        | SampleFormat::F64
                        | SampleFormat::I32
                        | SampleFormat::I16
                        | SampleFormat::U16
                ) {
                    continue;
                }
                let min_r = range.min_sample_rate().0;
                let max_r = range.max_sample_rate().0;
                let rate_matches = src_rate >= min_r && src_rate <= max_r;
                if exclusive_bit_perfect && !rate_matches {
                    continue;
                }

                let ch = range.channels();
                let mut score: i32 = 0;
                if rate_matches {
                    score += 1000;
                }
                if ch == desired_channels {
                    score += 500;
                } else if ch >= desired_channels {
                    score += 200;
                }
                // Prioritaskan format integer presisi tinggi saat Bit-Perfect aktif.
                score += match (src_bit_depth >= 24, fmt) {
                    (true, SampleFormat::I32) => 240,
                    (true, SampleFormat::F32) => 220,
                    (true, SampleFormat::F64) => 210,
                    (true, SampleFormat::I16) => 50,
                    (false, SampleFormat::I16) => 240,
                    (false, SampleFormat::I32) => 220,
                    (false, SampleFormat::F32) => 200,
                    _ => 100,
                };

                let chosen_rate = if rate_matches {
                    cpal::SampleRate(src_rate)
                } else {
                    range.max_sample_rate()
                };
                let cfg = range.with_sample_rate(chosen_rate).config();
                if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, cfg, fmt));
                }
            }
            if let Some((_, cfg, fmt)) = best {
                return Ok((cfg, fmt));
            }
        }
    }
    let def = device.default_output_config()?;
    Ok((def.clone().into(), def.sample_format()))
}

fn build_cpal_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    sample_format: SampleFormat,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<Stream> {
    let err_fn = |err| {
        tracing::warn!("cpal stream error: {err}");
        crate::diag_log::record("audio", "cpal_error", &format!("err={err}"));
    };
    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                fill_audio_buffer(data, &pcm, &paused, &shared, |s| s);
            },
            err_fn,
            None,
        )?,
        SampleFormat::F64 => device.build_output_stream(
            config,
            move |data: &mut [f64], _| {
                fill_audio_buffer(data, &pcm, &paused, &shared, |s| s as f64);
            },
            err_fn,
            None,
        )?,
        SampleFormat::I32 => device.build_output_stream(
            config,
            move |data: &mut [i32], _| {
                fill_audio_buffer(data, &pcm, &paused, &shared, |s| {
                    (s.clamp(-1.0, 1.0) as f64 * i32::MAX as f64) as i32
                });
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_output_stream(
            config,
            move |data: &mut [i16], _| {
                fill_audio_buffer(data, &pcm, &paused, &shared, |s| {
                    (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                });
            },
            err_fn,
            None,
        )?,
        SampleFormat::U16 => device.build_output_stream(
            config,
            move |data: &mut [u16], _| {
                fill_audio_buffer(data, &pcm, &paused, &shared, |s| {
                    ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
                });
            },
            err_fn,
            None,
        )?,
        other => return Err(anyhow::anyhow!("format sampel CPAL belum didukung: {other:?}")),
    };
    Ok(stream)
}

fn fill_audio_buffer<T: Copy>(
    out: &mut [T],
    pcm: &Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: &Arc<AtomicBool>,
    shared: &Arc<SharedState>,
    convert: fn(f32) -> T,
) {
    let zero = convert(0.0);
    if paused.load(Ordering::Relaxed) {
        out.fill(zero);
        return;
    }
    let gain = if shared.muted.load(Ordering::Relaxed) {
        0.0
    } else if shared.exclusive_active.load(Ordering::Relaxed) {
        if shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
            let rg = if shared.replay_gain_bypass_bp.load(Ordering::Relaxed) {
                1.0
            } else {
                f32::from_bits(shared.replay_gain_bits.load(Ordering::Relaxed))
            };
            crate::uac_descriptors::perceptual_software_gain(f32::from_bits(
                shared.volume_bits.load(Ordering::Relaxed),
            )) * rg
        } else {
            1.0
        }
    } else {
        crate::uac_descriptors::perceptual_software_gain(f32::from_bits(
            shared.volume_bits.load(Ordering::Relaxed),
        )) * f32::from_bits(shared.replay_gain_bits.load(Ordering::Relaxed))
    };

    let (lock, _) = &**pcm;
    let Ok(mut q) = lock.lock() else {
        out.fill(zero);
        return;
    };
    let ch = q.channels.max(1);
    let mut consumed_samples = 0usize;
    let mut missing_samples = 0usize;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;
    let mut sum_sq = 0.0_f64;
    let mut bass_lp = f32::from_bits(shared.bass_lp_bits.load(Ordering::Relaxed));
    let mut bass_sum_sq = 0.0_f64;
    let mut bass_frames = 0usize;
    let mut frame_l = 0.0_f32;
    for slot in out.iter_mut() {
        if let Some(sample) = q.samples.pop_front() {
            let scaled = sample * gain;
            let abs_v = scaled.abs();
            if ch == 1 {
                if abs_v > peak_l {
                    peak_l = abs_v;
                    peak_r = abs_v;
                }
                bass_lp += 0.022 * (scaled - bass_lp);
                bass_sum_sq += (bass_lp as f64) * (bass_lp as f64);
                bass_frames += 1;
            } else if consumed_samples % ch == 0 {
                if abs_v > peak_l {
                    peak_l = abs_v;
                }
                frame_l = scaled;
            } else if consumed_samples % ch == 1 {
                if abs_v > peak_r {
                    peak_r = abs_v;
                }
                let mono = 0.5 * (frame_l + scaled);
                bass_lp += 0.022 * (mono - bass_lp);
                bass_sum_sq += (bass_lp as f64) * (bass_lp as f64);
                bass_frames += 1;
            }
            sum_sq += (scaled as f64) * (scaled as f64);
            *slot = convert(scaled);
            consumed_samples += 1;
        } else {
            *slot = zero;
            if !q.eof && q.played_frames > 0 {
                missing_samples += 1;
            }
        }
    }
    if missing_samples > 0 {
        shared
            .underrun_frames
            .fetch_add((missing_samples / ch).max(1) as u64, Ordering::Relaxed);
        shared.underrun_events.fetch_add(1, Ordering::Relaxed);
    }
    shared.bass_lp_bits.store(bass_lp.to_bits(), Ordering::Relaxed);
    q.played_frames += (consumed_samples / ch) as u64;
    update_live_meters(shared, peak_l, peak_r, sum_sq, consumed_samples, bass_sum_sq, bass_frames);
}

pub(crate) fn update_live_meters(
    shared: &SharedState,
    peak_l: f32,
    peak_r: f32,
    sum_sq: f64,
    consumed_samples: usize,
    bass_sum_sq: f64,
    bass_frames: usize,
) {
    let to_db = |lin: f32| -> f32 {
        if lin <= 1e-5 {
            -96.0
        } else {
            (20.0 * lin.log10()).clamp(-96.0, 0.0)
        }
    };
    let smooth = |prev_db: f32, next_db: f32| -> f32 {
        if next_db >= prev_db {
            // Fast attack for responsive peak & bass kick readout
            prev_db * 0.18 + next_db * 0.82
        } else {
            // Smooth ballistic decay like an analog VU/power needle
            (prev_db - 2.6).max(next_db).max(-96.0)
        }
    };
    let rms_lin = if consumed_samples > 0 {
        (sum_sq / consumed_samples as f64).sqrt() as f32
    } else {
        0.0
    };
    let bass_lin = if bass_frames > 0 {
        (bass_sum_sq / bass_frames as f64).sqrt() as f32
    } else {
        0.0
    };
    let next_l = to_db(peak_l);
    let next_r = to_db(peak_r);
    let next_pk = next_l.max(next_r);
    let next_rms = to_db(rms_lin);
    let next_bass = to_db(bass_lin);

    let cur_l = f32::from_bits(shared.live_peak_l_bits.load(Ordering::Relaxed));
    let cur_r = f32::from_bits(shared.live_peak_r_bits.load(Ordering::Relaxed));
    let cur_pk = f32::from_bits(shared.live_peak_db_bits.load(Ordering::Relaxed));
    let cur_rms = f32::from_bits(shared.live_rms_db_bits.load(Ordering::Relaxed));
    let cur_bass = f32::from_bits(shared.live_bass_db_bits.load(Ordering::Relaxed));

    shared
        .live_peak_l_bits
        .store(smooth(cur_l, next_l).to_bits(), Ordering::Relaxed);
    shared
        .live_peak_r_bits
        .store(smooth(cur_r, next_r).to_bits(), Ordering::Relaxed);
    shared
        .live_peak_db_bits
        .store(smooth(cur_pk, next_pk).to_bits(), Ordering::Relaxed);
    shared
        .live_rms_db_bits
        .store(smooth(cur_rms, next_rms).to_bits(), Ordering::Relaxed);
    shared
        .live_bass_db_bits
        .store(smooth(cur_bass, next_bass).to_bits(), Ordering::Relaxed);
}

/// Adaptasi channel (`Auto` / `Stereo` / `Mono` downmix) + resampling bila laju sampel != perangkat.
pub fn route_and_resample_interleaved(
    src: &[f32],
    src_rate: u32,
    src_ch: usize,
    dst_rate: u32,
    dst_ch: usize,
    mode: ChannelMode,
) -> Vec<f32> {
    if src.is_empty() || src_ch == 0 || dst_ch == 0 {
        return Vec::new();
    }
    if mode != ChannelMode::Mono && src_rate == dst_rate && src_ch == dst_ch {
        return src.to_vec();
    }
    let src_frames = src.len() / src_ch;
    if src_frames == 0 {
        return Vec::new();
    }
    let dst_frames = ((src_frames as u64 * dst_rate as u64) / src_rate.max(1) as u64).max(1) as usize;
    let ratio = src_rate as f64 / dst_rate.max(1) as f64;
    let mut out = Vec::with_capacity(dst_frames * dst_ch);

    for df in 0..dst_frames {
        let pos = df as f64 * ratio;
        let idx0 = (pos.floor() as usize).min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = (pos - idx0 as f64) as f32;

        if mode == ChannelMode::Mono {
            let mut m0 = 0.0f32;
            let mut m1 = 0.0f32;
            for sc in 0..src_ch {
                m0 += src[idx0 * src_ch + sc];
                m1 += src[idx1 * src_ch + sc];
            }
            let inv = 1.0 / (src_ch as f32);
            let val = (m0 * inv) + ((m1 - m0) * inv) * frac;
            for _ in 0..dst_ch {
                out.push(val);
            }
        } else {
            for dc in 0..dst_ch {
                let sc = if src_ch == 1 { 0 } else { dc.min(src_ch - 1) };
                let s0 = src[idx0 * src_ch + sc];
                let s1 = src[idx1 * src_ch + sc];
                out.push(s0 + (s1 - s0) * frac);
            }
        }
    }
    out
}

/// Adaptasi channel + resampling linier ringan bila laju sampel berkas != perangkat audio OS.
pub fn resample_interleaved(
    src: &[f32],
    src_rate: u32,
    src_ch: usize,
    dst_rate: u32,
    dst_ch: usize,
) -> Vec<f32> {
    route_and_resample_interleaved(src, src_rate, src_ch, dst_rate, dst_ch, ChannelMode::Auto)
}

struct StreamBufState {
    written: u64,
    total: Option<u64>,
    finished: bool,
    error: Option<String>,
}

/// Pembaca progresif bertumpu temp-file untuk presigned URL FLAC/ALAC agar mulai berbunyi cepat.
struct ProgressiveHttpSource {
    reader: File,
    temp_path: PathBuf,
    pos: u64,
    state: Arc<(Mutex<StreamBufState>, Condvar)>,
    cancel: Arc<AtomicBool>,
}

impl ProgressiveHttpSource {
    fn open_with_cancel(
        url: String,
        base_temp_dir: PathBuf,
        auth_header: Option<String>,
    ) -> anyhow::Result<(Self, crate::stream_cache::StreamCancelHandle)> {
        let _ = std::fs::create_dir_all(&base_temp_dir);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let temp_path = base_temp_dir.join(format!("banksal-stream-{nanos}.tmp"));
        let mut writer = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp_path)?;
        let reader = File::open(&temp_path)?;

        let state = Arc::new((
            Mutex::new(StreamBufState {
                written: 0,
                total: None,
                finished: false,
                error: None,
            }),
            Condvar::new(),
        ));
        let cancel = Arc::new(AtomicBool::new(false));
        let bg_state = state.clone();
        let bg_cancel = cancel.clone();

        thread::Builder::new()
            .name("banksal-http-stream".into())
            .spawn(move || {
                let res = (|| -> anyhow::Result<()> {
                    let cli = reqwest::blocking::Client::builder()
                        .connect_timeout(Duration::from_secs(10))
                        .timeout(Duration::from_secs(300))
                        .user_agent(crate::client::default_user_agent())
                        .build()?;
                    let mut offset: u64 = 0;
                    let mut total: Option<u64> = None;
                    let mut buf = [0u8; 64 * 1024];
                    loop {
                        if bg_cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        let mut req = cli
                            .get(&url)
                            .header(reqwest::header::RANGE, format!("bytes={offset}-"))
                            .header(reqwest::header::ACCEPT_ENCODING, "identity");
                        if let Some(tok) = auth_header.as_deref().filter(|t| !t.trim().is_empty()) {
                            req = req
                                .header("X-Banksal-Client", crate::client::default_client_source())
                                .bearer_auth(tok);
                        }
                        let mut resp = req.send().map_err(|e| anyhow::anyhow!(e.without_url()))?;
                        if resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE && offset > 0 {
                            break;
                        }
                        resp = resp
                            .error_for_status()
                            .map_err(|e| anyhow::anyhow!(e.without_url()))?;
                        let status = resp.status();
                        if status == reqwest::StatusCode::PARTIAL_CONTENT {
                            if total.is_none() {
                                if let Some(t) = resp
                                    .headers()
                                    .get(reqwest::header::CONTENT_RANGE)
                                    .and_then(|v| v.to_str().ok())
                                    .and_then(|s| s.rsplit('/').next())
                                    .and_then(|n| n.trim().parse::<u64>().ok())
                                {
                                    total = Some(t);
                                    let (lock, cvar) = &*bg_state;
                                    lock.lock().unwrap().total = Some(t);
                                    cvar.notify_all();
                                }
                            }
                        } else if status == reqwest::StatusCode::OK {
                            if offset > 0 {
                                writer.set_len(0)?;
                                writer.seek(SeekFrom::Start(0))?;
                                offset = 0;
                                let (lock, cvar) = &*bg_state;
                                lock.lock().unwrap().written = 0;
                                cvar.notify_all();
                            }
                            if let Some(len) = resp.content_length() {
                                total = Some(len);
                                let (lock, cvar) = &*bg_state;
                                lock.lock().unwrap().total = Some(len);
                                cvar.notify_all();
                            }
                        }
                        let prev_offset = offset;
                        loop {
                            if bg_cancel.load(Ordering::SeqCst) {
                                break;
                            }
                            let n = resp.read(&mut buf)?;
                            if n == 0 {
                                break;
                            }
                            writer.write_all(&buf[..n])?;
                            writer.flush()?;
                            offset += n as u64;
                            let (lock, cvar) = &*bg_state;
                            lock.lock().unwrap().written = offset;
                            cvar.notify_all();
                        }
                        if bg_cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        if status != reqwest::StatusCode::PARTIAL_CONTENT {
                            break;
                        }
                        if offset == prev_offset {
                            break;
                        }
                        if let Some(t) = total {
                            if offset >= t {
                                break;
                            }
                        }
                    }
                    Ok(())
                })();

                let (lock, cvar) = &*bg_state;
                let mut st = lock.lock().unwrap();
                if let Err(err) = res {
                    st.error = Some(err.to_string());
                }
                st.finished = true;
                cvar.notify_all();
            })?;

        let weak_state = Arc::downgrade(&state);
        let cancel_handle = crate::stream_cache::StreamCancelHandle::new(
            cancel.clone(),
            Arc::new(move || {
                if let Some(st) = weak_state.upgrade() {
                    st.1.notify_all();
                }
            }),
        );
        Ok((
            Self {
                reader,
                temp_path,
                pos: 0,
                state,
                cancel,
            },
            cancel_handle,
        ))
    }
}

impl Drop for ProgressiveHttpSource {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.state.1.notify_all();
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

impl Read for ProgressiveHttpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        while st.written <= self.pos && !st.finished {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "stream dibatalkan",
                ));
            }
            st = cvar.wait(st).unwrap();
        }
        if self.cancel.load(Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "stream dibatalkan",
            ));
        }
        if let Some(ref err) = st.error {
            if st.written <= self.pos {
                return Err(io::Error::other(err.clone()));
            }
        }
        drop(st);
        self.reader.seek(SeekFrom::Start(self.pos))?;
        let n = self.reader.read(buf)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for ProgressiveHttpSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let target = match style {
            SeekFrom::Start(p) => p,
            SeekFrom::Current(d) => (self.pos as i64 + d).max(0) as u64,
            SeekFrom::End(d) => {
                let (lock, cvar) = &*self.state;
                let mut st = lock.lock().unwrap();
                while st.total.is_none() && !st.finished {
                    if self.cancel.load(Ordering::SeqCst) {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "stream dibatalkan",
                        ));
                    }
                    st = cvar.wait(st).unwrap();
                }
                if self.cancel.load(Ordering::SeqCst) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "stream dibatalkan",
                    ));
                }
                let len = st.total.unwrap_or(st.written) as i64;
                (len + d).max(0) as u64
            }
        };
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        while st.written < target && !st.finished {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "stream dibatalkan",
                ));
            }
            st = cvar.wait(st).unwrap();
        }
        if self.cancel.load(Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "stream dibatalkan",
            ));
        }
        self.pos = target.min(st.written);
        Ok(self.pos)
    }
}

impl MediaSource for ProgressiveHttpSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.state.0.lock().ok().and_then(|st| st.total)
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_shared_crossfade(
    out_samples: &mut [f32],
    dst_rate: u32,
    dst_ch: usize,
    ch_mode: ChannelMode,
    next: &mut PreloadedDecoder,
    leftover: &mut VecDeque<f32>,
    total_cf_frames: u64,
    done_cf_frames: &mut u64,
    next_src_frames: &mut u64,
) {
    let ch = dst_ch.max(1);
    let frames = out_samples.len() / ch;
    while leftover.len() < frames * ch {
        match next.format.next_packet() {
            Ok(pkt) => {
                if pkt.track_id() != next.track_id {
                    continue;
                }
                if let Ok(decoded) = next.decoder.decode(&pkt) {
                    let spec = *decoded.spec();
                    let nframes = decoded.frames();
                    *next_src_frames += nframes as u64;
                    let mut sbuf = SampleBuffer::<f32>::new(nframes as u64, spec);
                    sbuf.copy_interleaved_ref(decoded);
                    let resampled = route_and_resample_interleaved(
                        sbuf.samples(),
                        spec.rate.max(1),
                        spec.channels.count().max(1),
                        dst_rate,
                        ch,
                        ch_mode,
                    );
                    leftover.extend(resampled);
                }
            }
            Err(SymphoniaError::ResetRequired) => next.decoder.reset(),
            Err(_) => break,
        }
    }

    let denom = total_cf_frames.max(1) as f32;
    for f in 0..frames {
        let t = (*done_cf_frames as f32 / denom).clamp(0.0, 1.0);
        let phase = t * std::f32::consts::FRAC_PI_2;
        let g_out = phase.cos();
        let g_in = phase.sin();
        *done_cf_frames += 1;
        let base = f * ch;
        for c in 0..ch {
            let s_in = leftover.pop_front().unwrap_or(0.0);
            out_samples[base + c] = (out_samples[base + c] * g_out + s_in * g_in).clamp(-1.0, 1.0);
        }
    }
}

pub fn parse_replay_gain_db(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim_end_matches("DB")
        .replace(',', ".")
        .trim()
        .to_string();
    cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
}

pub fn parse_r128_gain_db(raw: &str) -> Option<f32> {
    let q78 = raw.trim().parse::<i32>().ok()?;
    // RFC 7845 / EBU R128 referensi -23 LUFS vs ReplayGain -18 LUFS (+5 dB)
    Some((q78 as f32 / 256.0) + 5.0)
}

pub fn extract_replay_gain_from_rev(rev: &MetadataRevision, info: &mut ReplayGainInfo) {
    for tag in rev.tags() {
        let key_up = tag.key.trim().to_ascii_uppercase();
        let val = tag.value.to_string();
        match tag.std_key {
            Some(StandardTagKey::ReplayGainTrackGain) => {
                if info.track_gain_db.is_none() {
                    info.track_gain_db = parse_replay_gain_db(&val);
                }
            }
            Some(StandardTagKey::ReplayGainAlbumGain) => {
                if info.album_gain_db.is_none() {
                    info.album_gain_db = parse_replay_gain_db(&val);
                }
            }
            Some(StandardTagKey::ReplayGainTrackPeak) => {
                if info.track_peak.is_none() {
                    info.track_peak = val.trim().replace(',', ".").parse::<f32>().ok().filter(|p| *p > 0.0);
                }
            }
            Some(StandardTagKey::ReplayGainAlbumPeak) => {
                if info.album_peak.is_none() {
                    info.album_peak = val.trim().replace(',', ".").parse::<f32>().ok().filter(|p| *p > 0.0);
                }
            }
            _ => {
                if key_up.contains("REPLAYGAIN_TRACK_GAIN") && info.track_gain_db.is_none() {
                    info.track_gain_db = parse_replay_gain_db(&val);
                } else if key_up.contains("REPLAYGAIN_ALBUM_GAIN") && info.album_gain_db.is_none() {
                    info.album_gain_db = parse_replay_gain_db(&val);
                } else if key_up.contains("REPLAYGAIN_TRACK_PEAK") && info.track_peak.is_none() {
                    info.track_peak = val.trim().replace(',', ".").parse::<f32>().ok().filter(|p| *p > 0.0);
                } else if key_up.contains("REPLAYGAIN_ALBUM_PEAK") && info.album_peak.is_none() {
                    info.album_peak = val.trim().replace(',', ".").parse::<f32>().ok().filter(|p| *p > 0.0);
                } else if key_up.contains("R128_TRACK_GAIN") && info.track_gain_db.is_none() {
                    info.track_gain_db = parse_r128_gain_db(&val);
                } else if key_up.contains("R128_ALBUM_GAIN") && info.album_gain_db.is_none() {
                    info.album_gain_db = parse_r128_gain_db(&val);
                }
            }
        }
    }
}

pub fn compute_replay_gain_linear(info: ReplayGainInfo, mode: &str) -> (f32, String) {
    let m = mode.trim().to_ascii_lowercase();
    if m == "off" || m == "mati" {
        return (1.0, "Nonaktif".to_string());
    }
    let is_track = m == "track";
    let (gain_opt, peak_opt, kind_lbl) = if is_track {
        (
            info.track_gain_db.or(info.album_gain_db),
            info.track_peak.or(info.album_peak),
            "Track",
        )
    } else {
        (
            info.album_gain_db.or(info.track_gain_db),
            info.album_peak.or(info.track_peak),
            "Album",
        )
    };
    let Some(gain_db) = gain_opt else {
        return (1.0, "Standby (Tanpa tag RG)".to_string());
    };
    let clamped_db = gain_db.clamp(-24.0, 18.0);
    let raw_lin = 10.0_f32.powf(clamped_db / 20.0);
    if let Some(pk) = peak_opt.filter(|&p| p > 0.0 && raw_lin * p > 0.99) {
        let safe_lin = (0.99 / pk).clamp(0.01, 4.0);
        let eff_db = 20.0 * safe_lin.log10();
        (
            safe_lin,
            format!("{eff_db:+.1} dB ({kind_lbl} · Anti-Clip {pk:.2})"),
        )
    } else {
        (raw_lin, format!("{clamped_db:+.1} dB ({kind_lbl})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_preserves_length_and_adapts_mono_to_stereo() {
        let src = vec![0.0_f32, 0.5, 1.0, 0.5];
        let out = resample_interleaved(&src, 44_100, 1, 88_200, 2);
        // 4 mono frames @ 44.1 kHz -> 8 stereo frames @ 88.2 kHz = 16 samples
        assert_eq!(out.len(), 16);
        assert_eq!(out[0], out[1]);
    }

    #[test]
    fn filter_output_device_names_skips_virtual_noise() {
        assert!(is_clean_output_device_name("default"));
        assert!(is_clean_output_device_name("pipewire"));
        assert!(!is_clean_output_device_name("hw:CARD=DAC,DEV=0"));
        assert!(!is_clean_output_device_name("front:CARD=JA11,DEV=0"));
        assert!(!is_clean_output_device_name("jack"));
        assert!(!is_clean_output_device_name("oss"));
        assert!(!is_clean_output_device_name("dsnoop:CARD=PCH,DEV=0"));
        assert!(!is_clean_output_device_name("surround71:CARD=PCH,DEV=0"));
    }

    #[test]
    fn channel_mode_mono_downmixes_stereo() {
        let src = vec![0.8_f32, 0.2, 0.4, 0.0];
        let out = route_and_resample_interleaved(&src, 44_100, 2, 44_100, 2, ChannelMode::Mono);
        assert_eq!(out.len(), 4);
        assert!((out[0] - 0.5).abs() < 1e-5);
        assert!((out[1] - 0.5).abs() < 1e-5);
        assert!((out[2] - 0.2).abs() < 1e-5);
        assert!((out[3] - 0.2).abs() < 1e-5);
    }

    #[test]
    fn normalizes_m4a_and_alac_codec_hints() {
        assert_eq!(normalize_container_hint("alac"), "m4a");
        assert_eq!(normalize_container_hint("aac"), "m4a");
        assert_eq!(normalize_container_hint("mp4"), "m4a");
        assert_eq!(normalize_container_hint("FLAC"), "flac");
        assert_eq!(normalize_container_hint("opus"), "ogg");
        assert_eq!(normalize_container_hint("unknown"), "");
    }

    #[test]
    fn replay_gain_parser_and_anticlip_work() {
        assert!((parse_replay_gain_db("-6.42 dB").unwrap() - (-6.42)).abs() < 0.01);
        assert!((parse_r128_gain_db("-512").unwrap() - 3.0).abs() < 0.01);
        let info = ReplayGainInfo {
            track_gain_db: Some(6.0),
            track_peak: Some(0.95),
            album_gain_db: Some(-4.0),
            album_peak: Some(0.98),
        };
        // Track mode dengan +6 dB & peak 0.95 bakal > 1.0 -> anti-clipping batasi lin <= 0.99 / 0.95
        let (lin_trk, lbl_trk) = compute_replay_gain_linear(info, "track");
        assert!((lin_trk * 0.95) <= 0.991);
        assert!(lbl_trk.contains("Anti-Clip"));
        // Album mode -4 dB
        let (lin_alb, lbl_alb) = compute_replay_gain_linear(info, "album");
        assert!((lin_alb - 10.0_f32.powf(-4.0 / 20.0)).abs() < 0.005);
        assert!(lbl_alb.contains("Album"));
        // Off
        let (lin_off, _) = compute_replay_gain_linear(info, "off");
        assert!((lin_off - 1.0).abs() < 1e-6);
    }

    #[test]
    fn gapless_and_crossfade_promotion_frames_avoid_drift() {
        // Non-crossfade gapless: seluruh 10_000 frame antrean milik track lama
        let (off0, play0) = compute_gapless_promotion_frames(10_000, 0);
        assert_eq!((off0, play0), (10_000, 0));
        // Crossfade 4 detik (192_000 frame), 10_000 masih di buffer -> 182_000 sudah keluar DAC, offset 0
        let (off1, play1) = compute_gapless_promotion_frames(10_000, 192_000);
        assert_eq!((off1, play1), (0, 182_000));
        // Crossfade pendek (3_000 frame) lebih kecil dari antrean (10_000) -> hanya 7_000 ekor track lama
        let (off2, play2) = compute_gapless_promotion_frames(10_000, 3_000);
        assert_eq!((off2, play2), (7_000, 0));
    }

    #[test]
    fn mark_loading_immediately_silences_and_resets_active_playback() {
        let engine = AudioEngine::start(0.8, false);
        let paused = Arc::new(AtomicBool::new(false));
        let notified = Arc::new(AtomicBool::new(false));
        let notified_c = notified.clone();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = crate::stream_cache::StreamCancelHandle::new_for_test(
            cancel_flag.clone(),
            Arc::new(move || {
                notified_c.store(true, Ordering::SeqCst);
            }),
        );

        *engine.shared.active_paused.lock().unwrap() = Some(paused.clone());
        *engine.shared.active_stream_cancel.lock().unwrap() = Some(cancel);
        engine.shared.position_ms.store(143_000, Ordering::Relaxed);
        engine.shared.duration_ms.store(298_000, Ordering::Relaxed);
        engine.shared.buffer_fill_pct.store(100, Ordering::Relaxed);
        engine.shared.exclusive_active.store(true, Ordering::Relaxed);
        engine.shared.direct_exclusive_active.store(true, Ordering::Relaxed);
        engine.shared.uac_hw_volume_active.store(true, Ordering::Relaxed);
        engine.shared.set_status(PlaybackStatus::Playing);

        engine.mark_loading();

        assert!(paused.load(Ordering::SeqCst), "output audio lama harus langsung dibungkam");
        assert!(cancel_flag.load(Ordering::SeqCst), "stream lama harus langsung dibatalkan");
        assert!(notified.load(Ordering::SeqCst), "reader stream lama harus langsung dibangunkan");
        // Tunggu sebentar agar worker memproses EngineCmd::StopForLoading.
        thread::sleep(Duration::from_millis(60));
        let snap = engine.snapshot();
        assert_eq!(snap.status, PlaybackStatus::Loading);
        assert_eq!(snap.position_ms, 0);
        assert_eq!(snap.duration_ms, 0);
        assert_eq!(snap.buffer_fill_pct, 0);
        assert!(!snap.bit_perfect_active, "flag exclusive harus dibersihkan saat Loading");
        assert!(!snap.direct_exclusive_active, "flag direct_exclusive harus dibersihkan saat Loading");
        assert!(!snap.uac_hw_volume, "flag uac_hw_volume harus dibersihkan saat Loading");
    }

    #[test]
    fn superseded_play_command_is_skipped_without_error() {
        let engine = AudioEngine::start(0.8, false);
        // Enqueue Play untuk berkas yang tidak ada, lalu segera batalkan dengan mark_loading().
        // Bila Play lama dieksekusi, status akan menjadi Error; karena cmd_gen sudah bertambah,
        // worker harus melewatinya dan tetap di status Loading tanpa error.
        engine.play_at(
            AudioInput::LocalFile {
                path: PathBuf::from("/nonexistent/banksal-superseded-track.flac"),
                codec_hint: "flac".into(),
            },
            None,
            false,
            0,
        );
        engine.mark_loading();
        thread::sleep(Duration::from_millis(120));
        let snap = engine.snapshot();
        assert_eq!(snap.status, PlaybackStatus::Loading);
        assert!(snap.last_error.is_none(), "Play yang sudah tergantikan tidak boleh memicu Error");
    }

    #[test]
    fn progressive_http_source_cancel_immediately_unblocks_read() {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();
        let srv = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut held = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((s, _)) => held.push(s),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
            drop(held);
        });

        let tmp = std::env::temp_dir().join(format!("banksal-prog-cancel-{}", std::process::id()));
        let (mut src, cancel) = ProgressiveHttpSource::open_with_cancel(
            format!("http://{addr}/stalled.flac"),
            tmp.clone(),
            None,
        )
        .unwrap();

        let cancel_bg = cancel.clone();
        let trigger = thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            cancel_bg.cancel();
        });

        let started = Instant::now();
        let mut buf = [0u8; 256];
        let err = src.read(&mut buf).unwrap_err();
        let elapsed = started.elapsed();
        let _ = trigger.join();
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = srv.join();
        let _ = std::fs::remove_dir_all(&tmp);

        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert!(
            elapsed < Duration::from_millis(400),
            "ProgressiveHttpSource harus langsung batal saat cancel(), elapsed={elapsed:?}"
        );
    }
}
