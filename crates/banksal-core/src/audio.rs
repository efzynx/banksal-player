use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::models::OutputDeviceInfo;

/// Status pemutaran mesin audio murni Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Stereo,
            2 => Self::Mono,
            _ => Self::Auto,
        }
    }
}

/// Snapshot kondisi pemutaran untuk UI Slint.
#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub source_bit_depth: u32,
    pub channels: u32,
    pub output_sample_rate: u32,
    pub output_channels: u32,
    pub output_format: String,
    pub bit_perfect_active: bool,
    pub resampling: bool,
    pub output_device: String,
    pub last_error: Option<String>,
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
}

/// Sumber audio yang dapat dibuka oleh decoder `symphonia`.
#[derive(Debug, Clone)]
pub enum AudioInput {
    LocalFile { path: PathBuf, codec_hint: String },
    HttpUrl { url: String, codec_hint: String },
}

enum EngineCmd {
    Play {
        input: AudioInput,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
    },
    Pause,
    Resume,
    Stop,
    SeekMs(u64),
    SetDevice(Option<String>),
}

struct SharedState {
    status: Mutex<PlaybackStatus>,
    last_error: Mutex<Option<String>>,
    output_device: Mutex<String>,
    output_format: Mutex<String>,
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    sample_rate: AtomicU32,
    source_bit_depth: AtomicU32,
    channels: AtomicU32,
    output_sample_rate: AtomicU32,
    output_channels: AtomicU32,
    channel_mode: AtomicU32,
    exclusive_active: AtomicBool,
    bit_perfect_fixed_volume: AtomicBool,
    volume_bits: AtomicU32,
    replay_gain_bits: AtomicU32,
    buffer_ms: AtomicU32,
    muted: AtomicBool,
}

impl SharedState {
    fn new(volume: f32, muted: bool) -> Self {
        Self {
            status: Mutex::new(PlaybackStatus::Stopped),
            last_error: Mutex::new(None),
            output_device: Mutex::new("Default".to_string()),
            output_format: Mutex::new("F32".to_string()),
            position_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            sample_rate: AtomicU32::new(44_100),
            source_bit_depth: AtomicU32::new(16),
            channels: AtomicU32::new(2),
            output_sample_rate: AtomicU32::new(44_100),
            output_channels: AtomicU32::new(2),
            channel_mode: AtomicU32::new(ChannelMode::Auto as u32),
            exclusive_active: AtomicBool::new(false),
            bit_perfect_fixed_volume: AtomicBool::new(false),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            replay_gain_bits: AtomicU32::new(1.0_f32.to_bits()),
            buffer_ms: AtomicU32::new(64),
            muted: AtomicBool::new(muted),
        }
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
    ];
    if lower.starts_with("surround") {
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

    /// Mendapatkan daftar perangkat keluaran audio OS yang bersih (`PipeWire`/`Pulse`/`ALSA`/`WASAPI`/`CoreAudio`/`AAudio`).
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

    pub fn set_buffer_ms(&self, ms: u32) {
        self.shared
            .buffer_ms
            .store(ms.clamp(16, 500), Ordering::Relaxed);
    }

    pub fn set_replay_gain_mode(&self, mode: &str) {
        let gain: f32 = match mode.to_ascii_lowercase().as_str() {
            "off" | "mati" => 1.0,
            _ => 0.7079, // -3 dB headroom untuk mencegah clipping antar-track
        };
        self.shared
            .replay_gain_bits
            .store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn set_channel_mode(&self, mode: &str) {
        let cm = ChannelMode::from_str_lossy(mode);
        self.shared.channel_mode.store(cm as u32, Ordering::Relaxed);
    }

    pub fn set_bit_perfect_fixed_volume(&self, fixed: bool) {
        self.shared
            .bit_perfect_fixed_volume
            .store(fixed, Ordering::Relaxed);
    }

    pub fn play(
        &self,
        input: AudioInput,
        preferred_device: Option<String>,
        exclusive_bit_perfect: bool,
    ) {
        self.shared.set_error(None);
        self.shared.set_status(PlaybackStatus::Loading);
        let _ = self.tx.send(EngineCmd::Play {
            input,
            preferred_device,
            exclusive_bit_perfect,
        });
    }

    pub fn pause(&self) {
        let _ = self.tx.send(EngineCmd::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(EngineCmd::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(EngineCmd::Stop);
    }

    pub fn seek_ms(&self, ms: u64) {
        let _ = self.tx.send(EngineCmd::SeekMs(ms));
    }

    pub fn set_preferred_device(&self, dev: Option<String>) {
        let _ = self.tx.send(EngineCmd::SetDevice(dev));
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

    pub fn snapshot(&self) -> AudioSnapshot {
        let src_rate = self.shared.sample_rate.load(Ordering::Relaxed);
        let out_rate = self.shared.output_sample_rate.load(Ordering::Relaxed);
        let src_ch = self.shared.channels.load(Ordering::Relaxed);
        let out_ch = self.shared.output_channels.load(Ordering::Relaxed);
        let exclusive = self.shared.exclusive_active.load(Ordering::Relaxed);
        let resampling = src_rate != out_rate;
        AudioSnapshot {
            status: self
                .shared
                .status
                .lock()
                .map(|g| *g)
                .unwrap_or(PlaybackStatus::Stopped),
            position_ms: self.shared.position_ms.load(Ordering::Relaxed),
            duration_ms: self.shared.duration_ms.load(Ordering::Relaxed),
            sample_rate: src_rate,
            source_bit_depth: self.shared.source_bit_depth.load(Ordering::Relaxed),
            channels: src_ch,
            output_sample_rate: out_rate,
            output_channels: out_ch,
            output_format: self
                .shared
                .output_format
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "F32".to_string()),
            bit_perfect_active: exclusive && !resampling && src_ch == out_ch,
            resampling,
            output_device: self
                .shared
                .output_device
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default(),
            last_error: self.shared.last_error.lock().ok().and_then(|g| g.clone()),
        }
    }
}

struct PcmQueue {
    samples: VecDeque<f32>,
    eof: bool,
    played_frames: u64,
    channels: usize,
}

struct ActiveDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    dst_rate: u32,
    dst_channels: usize,
    shared: Arc<SharedState>,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    _stream: Stream,
}

fn audio_worker_loop(rx: mpsc::Receiver<EngineCmd>, shared: Arc<SharedState>) {
    let mut active: Option<ActiveDecoder> = None;
    let mut preferred_dev: Option<String> = None;

    loop {
        if let Some(ref mut dec) = active {
            // Drain pending commands without blocking playback decoding.
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    EngineCmd::Play {
                        input,
                        preferred_device,
                        exclusive_bit_perfect,
                    } => {
                        preferred_dev = preferred_device.clone();
                        active = None;
                        match start_playback(
                            input,
                            preferred_device,
                            exclusive_bit_perfect,
                            &shared,
                        ) {
                            Ok(new_dec) => active = Some(new_dec),
                            Err(err) => {
                                shared.set_error(Some(err.to_string()));
                                shared.set_status(PlaybackStatus::Error);
                            }
                        }
                        break;
                    }
                    EngineCmd::Pause => {
                        dec.paused.store(true, Ordering::Relaxed);
                        shared.set_status(PlaybackStatus::Paused);
                    }
                    EngineCmd::Resume => {
                        dec.paused.store(false, Ordering::Relaxed);
                        shared.set_status(PlaybackStatus::Playing);
                    }
                    EngineCmd::Stop => {
                        active = None;
                        shared.position_ms.store(0, Ordering::Relaxed);
                        shared.set_status(PlaybackStatus::Stopped);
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
                thread::sleep(Duration::from_millis(25));
                continue;
            }

            // Jaga buffer PCM sesuai setelan buffer_ms (minimum 120 ms agar tidak underrun).
            let buf_ms = shared.buffer_ms.load(Ordering::Relaxed).max(120) as usize;
            let target_samples = (dec.dst_rate as usize * dec.dst_channels * buf_ms) / 1000;
            let need_more = {
                let (lock, _) = &*dec.pcm;
                let q = lock.lock().unwrap();
                !q.eof && q.samples.len() < target_samples
            };

            if !need_more {
                // Periksa apakah semua sisa sampel sudah diputar saat EOF.
                let finished = {
                    let (lock, _) = &*dec.pcm;
                    let q = lock.lock().unwrap();
                    q.eof && q.samples.is_empty()
                };
                if finished {
                    active = None;
                    shared.set_status(PlaybackStatus::Ended);
                } else {
                    let frames = {
                        let (lock, _) = &*dec.pcm;
                        lock.lock().unwrap().played_frames
                    };
                    let ms = (frames * 1000) / dec.dst_rate.max(1) as u64;
                    shared.position_ms.store(ms, Ordering::Relaxed);
                    thread::sleep(Duration::from_millis(12));
                }
                continue;
            }

            match decode_next_packet(dec) {
                Ok(true) => {
                    let frames = {
                        let (lock, _) = &*dec.pcm;
                        lock.lock().unwrap().played_frames
                    };
                    let ms = (frames * 1000) / dec.dst_rate.max(1) as u64;
                    shared.position_ms.store(ms, Ordering::Relaxed);
                }
                Ok(false) => {
                    let (lock, cvar) = &*dec.pcm;
                    lock.lock().unwrap().eof = true;
                    cvar.notify_all();
                }
                Err(err) => {
                    shared.set_error(Some(err.to_string()));
                    shared.set_status(PlaybackStatus::Error);
                    active = None;
                }
            }
        } else {
            let Ok(cmd) = rx.recv() else {
                break;
            };
            match cmd {
                EngineCmd::Play {
                    input,
                    preferred_device,
                    exclusive_bit_perfect,
                } => {
                    preferred_dev = preferred_device.clone().or(preferred_dev);
                    match start_playback(
                        input,
                        preferred_dev.clone(),
                        exclusive_bit_perfect,
                        &shared,
                    ) {
                        Ok(new_dec) => active = Some(new_dec),
                        Err(err) => {
                            shared.set_error(Some(err.to_string()));
                            shared.set_status(PlaybackStatus::Error);
                        }
                    }
                }
                EngineCmd::Stop => {
                    shared.position_ms.store(0, Ordering::Relaxed);
                    shared.set_status(PlaybackStatus::Stopped);
                }
                EngineCmd::SetDevice(dev) => {
                    preferred_dev = dev;
                }
                _ => {}
            }
        }
    }
}

fn start_playback(
    input: AudioInput,
    preferred_device: Option<String>,
    exclusive_bit_perfect: bool,
    shared: &Arc<SharedState>,
) -> anyhow::Result<ActiveDecoder> {
    let (source, ext_hint): (Box<dyn MediaSource>, String) = match input {
        AudioInput::LocalFile { path, codec_hint } => {
            let file = File::open(&path)?;
            (Box::new(file), codec_hint)
        }
        AudioInput::HttpUrl { url, codec_hint } => {
            let src = ProgressiveHttpSource::open(url)?;
            (Box::new(src), codec_hint)
        }
    };

    let mss = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if !ext_hint.is_empty() {
        hint.with_extension(&ext_hint);
    }

    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions {
            enable_gapless: true,
            ..Default::default()
        },
        &MetadataOptions::default(),
    )?;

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

    let ch_mode = ChannelMode::from_u32(shared.channel_mode.load(Ordering::Relaxed));
    let desired_channels: u16 = match ch_mode {
        ChannelMode::Stereo => 2,
        ChannelMode::Mono => 1,
        ChannelMode::Auto => src_channels as u16,
    };

    let (device, dev_name) = pick_output_device(preferred_device.as_deref())?;
    let (config, sample_format) = select_stream_config(
        &device,
        src_rate,
        src_bit_depth,
        desired_channels,
        exclusive_bit_perfect,
    )?;

    let dst_rate = config.sample_rate.0;
    let dst_channels = config.channels as usize;
    let fmt_name = match sample_format {
        SampleFormat::I16 => "I16",
        SampleFormat::I32 => "I32",
        SampleFormat::F32 => "F32",
        SampleFormat::F64 => "F64",
        SampleFormat::U16 => "U16",
        _ => "PCM",
    };

    shared.position_ms.store(0, Ordering::Relaxed);
    shared.duration_ms.store(duration_ms, Ordering::Relaxed);
    shared.sample_rate.store(src_rate, Ordering::Relaxed);
    shared.source_bit_depth.store(src_bit_depth, Ordering::Relaxed);
    shared.channels.store(src_channels as u32, Ordering::Relaxed);
    shared.output_sample_rate.store(dst_rate, Ordering::Relaxed);
    shared.output_channels.store(dst_channels as u32, Ordering::Relaxed);
    shared.exclusive_active.store(exclusive_bit_perfect, Ordering::Relaxed);
    if let Ok(mut guard) = shared.output_device.lock() {
        *guard = dev_name;
    }
    if let Ok(mut guard) = shared.output_format.lock() {
        *guard = fmt_name.to_string();
    }

    let pcm = Arc::new((
        Mutex::new(PcmQueue {
            samples: VecDeque::with_capacity(dst_rate as usize * dst_channels),
            eof: false,
            played_frames: 0,
            channels: dst_channels,
        }),
        Condvar::new(),
    ));
    let paused = Arc::new(AtomicBool::new(false));
    let stream = build_cpal_stream(
        &device,
        &config,
        sample_format,
        pcm.clone(),
        paused.clone(),
        shared.clone(),
    )?;
    stream.play()?;
    shared.set_status(PlaybackStatus::Playing);

    Ok(ActiveDecoder {
        format,
        decoder,
        track_id,
        dst_rate,
        dst_channels,
        shared: shared.clone(),
        pcm,
        paused,
        _stream: stream,
    })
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
                let mut sbuf = SampleBuffer::<f32>::new(frames as u64, spec);
                sbuf.copy_interleaved_ref(decoded);
                let ch_mode = ChannelMode::from_u32(dec.shared.channel_mode.load(Ordering::Relaxed));
                let out_samples = route_and_resample_interleaved(
                    sbuf.samples(),
                    spec.rate.max(1),
                    spec.channels.count().max(1),
                    dec.dst_rate,
                    dec.dst_channels,
                    ch_mode,
                );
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
    let target_frames = (ms * dec.dst_rate as u64) / 1000;
    let (lock, _) = &*dec.pcm;
    let mut q = lock.lock().unwrap();
    q.samples.clear();
    q.eof = false;
    q.played_frames = target_frames;
    shared.position_ms.store(ms, Ordering::Relaxed);
    Ok(())
}

fn pick_output_device(preferred: Option<&str>) -> anyhow::Result<(cpal::Device, String)> {
    let host = cpal::default_host();
    if let Some(pref) = preferred.map(str::trim).filter(|s| !s.is_empty()) {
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
    } else if shared.exclusive_active.load(Ordering::Relaxed)
        && shared.bit_perfect_fixed_volume.load(Ordering::Relaxed)
    {
        1.0
    } else {
        f32::from_bits(shared.volume_bits.load(Ordering::Relaxed))
            * f32::from_bits(shared.replay_gain_bits.load(Ordering::Relaxed))
    };

    let (lock, _) = &**pcm;
    let Ok(mut q) = lock.lock() else {
        out.fill(zero);
        return;
    };
    let ch = q.channels.max(1);
    let mut consumed_samples = 0usize;
    for slot in out.iter_mut() {
        if let Some(sample) = q.samples.pop_front() {
            *slot = convert(sample * gain);
            consumed_samples += 1;
        } else {
            *slot = zero;
        }
    }
    q.played_frames += (consumed_samples / ch) as u64;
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
}

impl ProgressiveHttpSource {
    fn open(url: String) -> anyhow::Result<Self> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let temp_path = std::env::temp_dir().join(format!("banksal-stream-{nanos}.tmp"));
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
        let bg_state = state.clone();

        thread::Builder::new()
            .name("banksal-http-stream".into())
            .spawn(move || {
                let res = (|| -> anyhow::Result<()> {
                    let cli = reqwest::blocking::Client::builder()
                        .timeout(Duration::from_secs(300))
                        .build()?;
                    let mut resp = cli.get(&url).send()?.error_for_status()?;
                    if let Some(len) = resp.content_length() {
                        let (lock, cvar) = &*bg_state;
                        lock.lock().unwrap().total = Some(len);
                        cvar.notify_all();
                    }
                    let mut buf = [0u8; 64 * 1024];
                    loop {
                        let n = resp.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        writer.write_all(&buf[..n])?;
                        writer.flush()?;
                        let (lock, cvar) = &*bg_state;
                        lock.lock().unwrap().written += n as u64;
                        cvar.notify_all();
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

        Ok(Self {
            reader,
            temp_path,
            pos: 0,
            state,
        })
    }
}

impl Drop for ProgressiveHttpSource {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

impl Read for ProgressiveHttpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        while st.written <= self.pos && !st.finished {
            st = cvar.wait(st).unwrap();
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
                    st = cvar.wait(st).unwrap();
                }
                let len = st.total.unwrap_or(st.written) as i64;
                (len + d).max(0) as u64
            }
        };
        let (lock, cvar) = &*self.state;
        let mut st = lock.lock().unwrap();
        while st.written < target && !st.finished {
            st = cvar.wait(st).unwrap();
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
        assert!(is_clean_output_device_name("hw:CARD=DAC,DEV=0"));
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
}
