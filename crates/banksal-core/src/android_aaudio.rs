//! Output audio Android langsung via `oboe` (AAudio / OpenSL ES) dengan dukungan
//! pemilihan perangkat DAC eksplisit (`set_device_id`), probing multi-format
//! (`I16` / `I32` / `F32`) untuk `SharingMode::Exclusive`, dan telemetri HAL nyata.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use anyhow::anyhow;
use oboe::{
    AudioApi, AudioDeviceDirection, AudioDeviceInfo, AudioDeviceType, AudioFormat,
    AudioOutputCallback, AudioOutputStreamSafe, AudioStream, AudioStreamAsync, AudioStreamBuilder,
    AudioStreamSafe, ContentType, DataCallbackResult, Mono, Output, PerformanceMode,
    SampleRateConversionQuality, SharingMode, Stereo, Usage,
};

use crate::audio::{PcmQueue, SharedState};
use crate::models::DacDeviceInfo;

pub struct AndroidAudioInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub bit_depth: u32,
    pub format_label: String,
    pub api_label: String,
    pub device_label: String,
    pub buffer_frames: u32,
    pub exclusive_granted: bool,
    pub probed_exclusive_formats: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetSampleFmt {
    F32,
    I32,
    I16,
}

enum OboeHandle {
    F32Stereo(AudioStreamAsync<Output, F32StereoCb>),
    F32Mono(AudioStreamAsync<Output, F32MonoCb>),
    I32Stereo(AudioStreamAsync<Output, I32StereoCb>),
    I32Mono(AudioStreamAsync<Output, I32MonoCb>),
    I16Stereo(AudioStreamAsync<Output, I16StereoCb>),
    I16Mono(AudioStreamAsync<Output, I16MonoCb>),
}

pub struct AndroidOboeStream {
    handle: OboeHandle,
}

impl Drop for AndroidOboeStream {
    fn drop(&mut self) {
        match &mut self.handle {
            OboeHandle::F32Stereo(s) => { let _ = s.stop(); }
            OboeHandle::F32Mono(s) => { let _ = s.stop(); }
            OboeHandle::I32Stereo(s) => { let _ = s.stop(); }
            OboeHandle::I32Mono(s) => { let _ = s.stop(); }
            OboeHandle::I16Stereo(s) => { let _ = s.stop(); }
            OboeHandle::I16Mono(s) => { let _ = s.stop(); }
        }
    }
}

struct F32StereoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for F32StereoCb {
    type FrameType = (f32, Stereo);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [(f32, f32)],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill((0.0, 0.0));
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill((0.0, 0.0));
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for frame in audio_data.iter_mut() {
            match (guard.samples.pop_front(), guard.samples.pop_front()) {
                (Some(ls), Some(rs)) => {
                    *frame = ((ls * gain).clamp(-1.0, 1.0), (rs * gain).clamp(-1.0, 1.0));
                    played += 1;
                }
                _ => *frame = (0.0, 0.0),
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

struct F32MonoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for F32MonoCb {
    type FrameType = (f32, Mono);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [f32],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill(0.0);
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill(0.0);
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for sample in audio_data.iter_mut() {
            if let Some(s) = guard.samples.pop_front() {
                *sample = (s * gain).clamp(-1.0, 1.0);
                played += 1;
            } else {
                *sample = 0.0;
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

#[inline]
fn f32_to_i32(v: f32) -> i32 {
    (v.clamp(-1.0, 1.0) as f64 * (i32::MAX as f64)).round() as i32
}

#[inline]
fn f32_to_i16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * (i16::MAX as f32)).round() as i16
}

struct I32StereoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for I32StereoCb {
    type FrameType = (i32, Stereo);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [(i32, i32)],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill((0, 0));
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill((0, 0));
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for frame in audio_data.iter_mut() {
            match (guard.samples.pop_front(), guard.samples.pop_front()) {
                (Some(ls), Some(rs)) => {
                    *frame = (f32_to_i32(ls * gain), f32_to_i32(rs * gain));
                    played += 1;
                }
                _ => *frame = (0, 0),
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

struct I32MonoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for I32MonoCb {
    type FrameType = (i32, Mono);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [i32],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill(0);
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill(0);
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for sample in audio_data.iter_mut() {
            if let Some(s) = guard.samples.pop_front() {
                *sample = f32_to_i32(s * gain);
                played += 1;
            } else {
                *sample = 0;
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

struct I16StereoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for I16StereoCb {
    type FrameType = (i16, Stereo);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [(i16, i16)],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill((0, 0));
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill((0, 0));
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for frame in audio_data.iter_mut() {
            match (guard.samples.pop_front(), guard.samples.pop_front()) {
                (Some(ls), Some(rs)) => {
                    *frame = (f32_to_i16(ls * gain), f32_to_i16(rs * gain));
                    played += 1;
                }
                _ => *frame = (0, 0),
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

struct I16MonoCb {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for I16MonoCb {
    type FrameType = (i16, Mono);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [i16],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            audio_data.fill(0);
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let Ok(mut guard) = self.pcm.0.lock() else {
            audio_data.fill(0);
            return DataCallbackResult::Continue;
        };
        let mut played = 0u64;
        for sample in audio_data.iter_mut() {
            if let Some(s) = guard.samples.pop_front() {
                *sample = f32_to_i16(s * gain);
                played += 1;
            } else {
                *sample = 0;
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

fn compute_gain(shared: &SharedState, exclusive_bypass_vol: bool) -> f32 {
    if shared.muted.load(Ordering::Relaxed) {
        return 0.0;
    }
    if exclusive_bypass_vol && !shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
        return 1.0;
    }
    f32::from_bits(shared.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}

fn device_kind_and_usb(dt: AudioDeviceType) -> (&'static str, bool, u8) {
    match dt {
        AudioDeviceType::UsbDevice | AudioDeviceType::UsbHeadset | AudioDeviceType::UsbAccessory => {
            ("USB DAC", true, 0)
        }
        AudioDeviceType::WiredHeadphones | AudioDeviceType::WiredHeadset => ("Wired Audio", false, 1),
        AudioDeviceType::BluetoothA2DP | AudioDeviceType::BleHeadset | AudioDeviceType::BleSpeaker => {
            ("Bluetooth", false, 2)
        }
        AudioDeviceType::Hdmi | AudioDeviceType::HdmiArc | AudioDeviceType::HdmiEarc => ("HDMI", false, 3),
        AudioDeviceType::LineAnalog | AudioDeviceType::LineDigital | AudioDeviceType::AuxLine => {
            ("Line Out", false, 4)
        }
        AudioDeviceType::BuiltinSpeaker | AudioDeviceType::BuiltinSpeakerSafe => ("Speaker", false, 5),
        _ => ("Android Output", false, 6),
    }
}

fn format_device_label(dev: &AudioDeviceInfo) -> String {
    let (kind, _, _) = device_kind_and_usb(dev.device_type);
    let product = dev.product_name.trim();
    if product.is_empty() || product.eq_ignore_ascii_case(kind) {
        kind.to_string()
    } else {
        format!("{kind} · {product}")
    }
}

fn describe_device(device_id: i32) -> String {
    let devices = AudioDeviceInfo::request(AudioDeviceDirection::Output).unwrap_or_default();
    if let Some(dev) = devices.iter().find(|d| d.id == device_id) {
        return format_device_label(dev);
    }
    "Android Default Output".to_string()
}

pub fn has_usb_audio_output_device() -> bool {
    AudioDeviceInfo::request(AudioDeviceDirection::Output)
        .unwrap_or_default()
        .into_iter()
        .any(|d| device_kind_and_usb(d.device_type).1)
}

pub fn list_android_output_devices() -> Vec<DacDeviceInfo> {
    let mut devices = AudioDeviceInfo::request(AudioDeviceDirection::Output).unwrap_or_default();
    devices.retain(|d| {
        !matches!(
            d.device_type,
            AudioDeviceType::BuiltinEarpiece
                | AudioDeviceType::Telephony
                | AudioDeviceType::RemoteSubmix
                | AudioDeviceType::Fm
                | AudioDeviceType::FmTuner
                | AudioDeviceType::BuiltinMic
        )
    });
    devices.sort_by_key(|d| (device_kind_and_usb(d.device_type).2, d.id));

    devices
        .into_iter()
        .map(|d| {
            let (kind, is_usb, _) = device_kind_and_usb(d.device_type);
            let rates_label = if d.sample_rates.is_empty() {
                "Auto Rate".to_string()
            } else {
                let max_r = d.sample_rates.iter().copied().max().unwrap_or(48_000);
                let min_r = d.sample_rates.iter().copied().min().unwrap_or(44_100);
                if min_r == max_r {
                    format!("{:.1} kHz", max_r as f64 / 1000.0)
                } else {
                    format!(
                        "{:.1}–{:.1} kHz",
                        min_r as f64 / 1000.0,
                        max_r as f64 / 1000.0
                    )
                }
            };
            DacDeviceInfo {
                hw_id: format!("android:{}", d.id),
                name: format_device_label(&d),
                subtitle: format!("{kind} · ID #{}", d.id),
                rates_label,
                is_usb,
                profile_key: if is_usb {
                    format!("aaudio_usb:{}", d.product_name.trim())
                } else {
                    format!("aaudio:{}:{}", kind.to_lowercase(), d.product_name.trim())
                },
            }
        })
        .collect()
}

fn resolve_target_device_id(direct_pref: &str, exclusive_requested: bool) -> Option<i32> {
    let pref = direct_pref.trim();
    if let Some(rest) = pref.strip_prefix("android:") {
        if let Ok(id) = rest.parse::<i32>() {
            return Some(id);
        }
    }
    if exclusive_requested && (pref.is_empty() || pref.eq_ignore_ascii_case("auto")) {
        let devices = AudioDeviceInfo::request(AudioDeviceDirection::Output).unwrap_or_default();
        if let Some(usb) = devices.iter().find(|d| device_kind_and_usb(d.device_type).1) {
            return Some(usb.id);
        }
    }
    None
}

fn parse_perf_mode(pref: &str, exclusive_requested: bool) -> PerformanceMode {
    match pref.trim().to_ascii_lowercase().as_str() {
        "balanced" | "none" => PerformanceMode::None,
        "power_saving" | "powersaving" => PerformanceMode::PowerSaving,
        "low_latency" | "lowlatency" => PerformanceMode::LowLatency,
        _ => {
            if exclusive_requested {
                PerformanceMode::LowLatency
            } else {
                PerformanceMode::None
            }
        }
    }
}

fn build_format_candidates(pref: &str, src_bit_depth: u32, exclusive_requested: bool) -> Vec<TargetSampleFmt> {
    match pref.trim().to_ascii_lowercase().as_str() {
        "f32" | "float32" => vec![TargetSampleFmt::F32],
        "i32" | "int32" | "24bit" => vec![TargetSampleFmt::I32, TargetSampleFmt::F32],
        "i16" | "int16" | "16bit" => vec![TargetSampleFmt::I16, TargetSampleFmt::F32],
        _ => {
            if exclusive_requested {
                if src_bit_depth <= 16 {
                    // Banyak HAL USB Audio Android hanya memberi MMAP Exclusive pada I16/I32.
                    vec![TargetSampleFmt::I16, TargetSampleFmt::I32, TargetSampleFmt::F32]
                } else {
                    vec![TargetSampleFmt::I32, TargetSampleFmt::F32, TargetSampleFmt::I16]
                }
            } else if src_bit_depth <= 16 {
                vec![TargetSampleFmt::F32, TargetSampleFmt::I16]
            } else {
                vec![TargetSampleFmt::F32, TargetSampleFmt::I32]
            }
        }
    }
}

fn try_open_once(
    fmt: TargetSampleFmt,
    src_rate: u32,
    desired_channels: u16,
    device_id: Option<i32>,
    sharing: SharingMode,
    perf: PerformanceMode,
    exclusive_bypass_vol: bool,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<(AndroidOboeStream, AndroidAudioInfo)> {
    let mut base = AudioStreamBuilder::default()
        .set_direction::<Output>()
        .set_performance_mode(perf)
        .set_sharing_mode(sharing)
        .set_sample_rate(src_rate as i32)
        .set_sample_rate_conversion_quality(SampleRateConversionQuality::None)
        .set_usage(Usage::Media)
        .set_content_type(ContentType::Music);
    if let Some(id) = device_id {
        base = base.set_device_id(id);
    }

    let is_mono = desired_channels == 1;
    let ch = if is_mono { 1 } else { 2 };

    match (fmt, is_mono) {
        (TargetSampleFmt::F32, false) => {
            let mut s = base
                .set_format::<f32>()
                .set_channel_count::<Stereo>()
                .set_callback(F32StereoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe F32 stereo: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::F32Stereo(s) }, info))
        }
        (TargetSampleFmt::F32, true) => {
            let mut s = base
                .set_format::<f32>()
                .set_channel_count::<Mono>()
                .set_callback(F32MonoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe F32 mono: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::F32Mono(s) }, info))
        }
        (TargetSampleFmt::I32, false) => {
            let mut s = base
                .set_format::<i32>()
                .set_channel_count::<Stereo>()
                .set_callback(I32StereoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe I32 stereo: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::I32Stereo(s) }, info))
        }
        (TargetSampleFmt::I32, true) => {
            let mut s = base
                .set_format::<i32>()
                .set_channel_count::<Mono>()
                .set_callback(I32MonoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe I32 mono: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::I32Mono(s) }, info))
        }
        (TargetSampleFmt::I16, false) => {
            let mut s = base
                .set_format::<i16>()
                .set_channel_count::<Stereo>()
                .set_callback(I16StereoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe I16 stereo: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::I16Stereo(s) }, info))
        }
        (TargetSampleFmt::I16, true) => {
            let mut s = base
                .set_format::<i16>()
                .set_channel_count::<Mono>()
                .set_callback(I16MonoCb { pcm: pcm.clone(), paused, shared, exclusive_bypass_vol })
                .open_stream()
                .map_err(|e| anyhow!("Oboe I16 mono: {e:?}"))?;
            let info = inspect_stream(&s, ch);
            if let Ok(mut q) = pcm.0.lock() { q.channels = ch; }
            s.start().map_err(|e| anyhow!("Oboe start: {e:?}"))?;
            Ok((AndroidOboeStream { handle: OboeHandle::I16Mono(s) }, info))
        }
    }
}

pub fn open_android_stream(
    src_rate: u32,
    src_bit_depth: u32,
    desired_channels: u16,
    exclusive_requested: bool,
    direct_pref: &str,
    pcm_format_pref: &str,
    perf_mode_pref: &str,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<(AndroidOboeStream, AndroidAudioInfo)> {
    let target_dev_id = resolve_target_device_id(direct_pref, exclusive_requested);
    let sharing = if exclusive_requested {
        SharingMode::Exclusive
    } else {
        SharingMode::Shared
    };
    let perf = parse_perf_mode(perf_mode_pref, exclusive_requested);
    let candidates = build_format_candidates(pcm_format_pref, src_bit_depth, exclusive_requested);

    let mut tried_names: Vec<&'static str> = Vec::new();
    let mut best_fallback: Option<(AndroidOboeStream, AndroidAudioInfo)> = None;
    let mut last_err: Option<anyhow::Error> = None;

    for fmt in candidates {
        tried_names.push(match fmt {
            TargetSampleFmt::F32 => "F32",
            TargetSampleFmt::I32 => "I32",
            TargetSampleFmt::I16 => "I16",
        });

        match try_open_once(
            fmt,
            src_rate,
            desired_channels,
            target_dev_id,
            sharing,
            perf,
            exclusive_requested,
            pcm.clone(),
            paused.clone(),
            shared.clone(),
        ) {
            Ok((stream, mut info)) => {
                if !exclusive_requested || info.exclusive_granted {
                    info.probed_exclusive_formats = tried_names.join("/");
                    return Ok((stream, info));
                }
                // Simpan kandidat pertama yang berhasil dibuka (drop fallback sebelumnya)
                if best_fallback.is_none() {
                    best_fallback = Some((stream, info));
                }
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    if let Some((stream, mut info)) = best_fallback {
        info.probed_exclusive_formats = tried_names.join("/");
        return Ok((stream, info));
    }

    Err(last_err.unwrap_or_else(|| anyhow!("gagal membuka stream AAudio/Oboe")))
}

fn inspect_stream<T: AudioStreamSafe>(stream: &T, channels: usize) -> AndroidAudioInfo {
    let api = stream.get_audio_api();
    let sharing = stream.get_sharing_mode();
    let out_rate = stream.get_sample_rate().max(0) as u32;
    let buf_frames = stream.get_buffer_size_in_frames().max(0) as u32;
    let exclusive_granted =
        matches!(api, AudioApi::AAudio) && matches!(sharing, SharingMode::Exclusive);

    let api_label = match (api, sharing) {
        (AudioApi::AAudio, SharingMode::Exclusive) => "AAudio Exclusive".to_string(),
        (AudioApi::AAudio, SharingMode::Shared) => "AAudio Shared".to_string(),
        (AudioApi::OpenSLES, _) => "OpenSL ES".to_string(),
        _ => "Android Audio".to_string(),
    };

    let (format_label, bit_depth) = match stream.get_format() {
        AudioFormat::F32 => ("F32 (Float32)".to_string(), 32),
        AudioFormat::I16 => ("I16 (16-bit)".to_string(), 16),
        AudioFormat::I24 => ("I24 (24-bit)".to_string(), 24),
        AudioFormat::I32 => ("I32 (32-bit)".to_string(), 32),
        _ => ("PCM".to_string(), 32),
    };

    let device_label = describe_device(stream.get_device_id());

    AndroidAudioInfo {
        sample_rate: out_rate,
        channels,
        bit_depth,
        format_label,
        api_label,
        device_label,
        buffer_frames: buf_frames,
        exclusive_granted,
        probed_exclusive_formats: String::new(),
    }
}
