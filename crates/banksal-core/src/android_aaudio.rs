//! Output audio Android langsung via `oboe` (AAudio / OpenSL ES) dengan dukungan
//! `SharingMode::Exclusive` (Bit-Perfect) dan pembacaan telemetri HAL nyata.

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

pub struct AndroidAudioInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub bit_depth: u32,
    pub format_label: String,
    pub api_label: String,
    pub device_label: String,
    pub buffer_frames: u32,
    pub exclusive_granted: bool,
}

enum OboeHandle {
    Stereo(AudioStreamAsync<Output, StereoPcmCallback>),
    Mono(AudioStreamAsync<Output, MonoPcmCallback>),
}

pub struct AndroidOboeStream {
    handle: OboeHandle,
}

impl Drop for AndroidOboeStream {
    fn drop(&mut self) {
        match &mut self.handle {
            OboeHandle::Stereo(s) => {
                let _ = s.stop();
            }
            OboeHandle::Mono(s) => {
                let _ = s.stop();
            }
        }
    }
}

struct StereoPcmCallback {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for StereoPcmCallback {
    type FrameType = (f32, Stereo);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [(f32, f32)],
    ) -> DataCallbackResult {
        if self.paused.load(Ordering::Relaxed) {
            for frame in audio_data.iter_mut() {
                *frame = (0.0, 0.0);
            }
            return DataCallbackResult::Continue;
        }
        let gain = compute_gain(&self.shared, self.exclusive_bypass_vol);
        let mut guard = match self.pcm.0.lock() {
            Ok(g) => g,
            Err(_) => {
                for frame in audio_data.iter_mut() {
                    *frame = (0.0, 0.0);
                }
                return DataCallbackResult::Continue;
            }
        };
        let mut played = 0u64;
        for frame in audio_data.iter_mut() {
            let l = guard.samples.pop_front();
            let r = guard.samples.pop_front();
            match (l, r) {
                (Some(ls), Some(rs)) => {
                    *frame = ((ls * gain).clamp(-1.0, 1.0), (rs * gain).clamp(-1.0, 1.0));
                    played += 1;
                }
                _ => {
                    *frame = (0.0, 0.0);
                }
            }
        }
        guard.played_frames += played;
        DataCallbackResult::Continue
    }
}

struct MonoPcmCallback {
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    exclusive_bypass_vol: bool,
}

impl AudioOutputCallback for MonoPcmCallback {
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
        let mut guard = match self.pcm.0.lock() {
            Ok(g) => g,
            Err(_) => {
                audio_data.fill(0.0);
                return DataCallbackResult::Continue;
            }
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

fn compute_gain(shared: &SharedState, exclusive_bypass_vol: bool) -> f32 {
    if shared.muted.load(Ordering::Relaxed) {
        return 0.0;
    }
    if exclusive_bypass_vol && !shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
        return 1.0;
    }
    f32::from_bits(shared.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}

fn describe_device(device_id: i32) -> String {
    let devices = AudioDeviceInfo::request(AudioDeviceDirection::Output).unwrap_or_default();
    if let Some(dev) = devices.iter().find(|d| d.id == device_id) {
        let kind = match dev.device_type {
            AudioDeviceType::UsbDevice | AudioDeviceType::UsbHeadset | AudioDeviceType::UsbAccessory => {
                "USB DAC"
            }
            AudioDeviceType::BluetoothA2DP | AudioDeviceType::BleHeadset | AudioDeviceType::BleSpeaker => {
                "Bluetooth"
            }
            AudioDeviceType::WiredHeadphones | AudioDeviceType::WiredHeadset => "Wired Audio",
            AudioDeviceType::BuiltinSpeaker | AudioDeviceType::BuiltinSpeakerSafe => "Speaker",
            AudioDeviceType::Hdmi | AudioDeviceType::HdmiArc | AudioDeviceType::HdmiEarc => "HDMI",
            AudioDeviceType::LineAnalog | AudioDeviceType::LineDigital | AudioDeviceType::AuxLine => {
                "Line Out"
            }
            _ => "Android Output",
        };
        let product = dev.product_name.trim();
        let label = if product.is_empty() || product.eq_ignore_ascii_case(kind) {
            kind.to_string()
        } else {
            format!("{kind} · {product}")
        };
        return label;
    }
    "Android Default Output".to_string()
}

pub fn open_android_stream(
    src_rate: u32,
    desired_channels: u16,
    exclusive_requested: bool,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<(AndroidOboeStream, AndroidAudioInfo)> {
    let sharing = if exclusive_requested {
        SharingMode::Exclusive
    } else {
        SharingMode::Shared
    };
    let perf = if exclusive_requested {
        PerformanceMode::LowLatency
    } else {
        PerformanceMode::None
    };

    if desired_channels == 1 {
        let mut stream = AudioStreamBuilder::default()
            .set_direction::<Output>()
            .set_performance_mode(perf)
            .set_sharing_mode(sharing)
            .set_sample_rate(src_rate as i32)
            .set_sample_rate_conversion_quality(SampleRateConversionQuality::None)
            .set_usage(Usage::Media)
            .set_content_type(ContentType::Music)
            .set_format::<f32>()
            .set_channel_count::<Mono>()
            .set_callback(MonoPcmCallback {
                pcm: pcm.clone(),
                paused,
                shared,
                exclusive_bypass_vol: exclusive_requested,
            })
            .open_stream()
            .map_err(|e| anyhow!("gagal membuka Oboe/AAudio mono: {e:?}"))?;

        let info = inspect_stream(&stream, 1);
        if let Ok(mut q) = pcm.0.lock() {
            q.channels = 1;
        }
        stream
            .start()
            .map_err(|e| anyhow!("gagal memulai Oboe/AAudio mono: {e:?}"))?;
        Ok((
            AndroidOboeStream {
                handle: OboeHandle::Mono(stream),
            },
            info,
        ))
    } else {
        let mut stream = AudioStreamBuilder::default()
            .set_direction::<Output>()
            .set_performance_mode(perf)
            .set_sharing_mode(sharing)
            .set_sample_rate(src_rate as i32)
            .set_sample_rate_conversion_quality(SampleRateConversionQuality::None)
            .set_usage(Usage::Media)
            .set_content_type(ContentType::Music)
            .set_format::<f32>()
            .set_channel_count::<Stereo>()
            .set_callback(StereoPcmCallback {
                pcm: pcm.clone(),
                paused,
                shared,
                exclusive_bypass_vol: exclusive_requested,
            })
            .open_stream()
            .map_err(|e| anyhow!("gagal membuka Oboe/AAudio stereo: {e:?}"))?;

        let info = inspect_stream(&stream, 2);
        if let Ok(mut q) = pcm.0.lock() {
            q.channels = 2;
        }
        stream
            .start()
            .map_err(|e| anyhow!("gagal memulai Oboe/AAudio stereo: {e:?}"))?;
        Ok((
            AndroidOboeStream {
                handle: OboeHandle::Stereo(stream),
            },
            info,
        ))
    }
}

fn inspect_stream<T: AudioStreamSafe>(stream: &T, channels: usize) -> AndroidAudioInfo {
    let api = stream.get_audio_api();
    let sharing = stream.get_sharing_mode();
    let out_rate = stream.get_sample_rate().max(0) as u32;
    let buf_frames = stream.get_buffer_size_in_frames().max(0) as u32;
    let exclusive_granted = matches!(api, AudioApi::AAudio) && matches!(sharing, SharingMode::Exclusive);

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
    }
}
