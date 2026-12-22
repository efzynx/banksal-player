use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use alsa::ctl::{Ctl, DeviceIter};
use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};
use dbus::blocking::Connection;
use dbus::channel::MatchingReceiver;
use dbus_crossroads::Crossroads;

use crate::audio::{PcmQueue, SharedState};

/// Representasi endpoint hardware ALSA langsung (`hw:card,dev`) di Linux.
#[derive(Debug, Clone)]
pub struct AlsaHwDevice {
    pub hw_id: String,
    pub card: i32,
    pub device: u32,
    pub card_name: String,
    pub dev_name: String,
    pub display_name: String,
    pub rates_label: String,
    pub is_usb: bool,
    pub is_hdmi: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlsaSampleFmt {
    S32Le,
    S243Le,
    S24Le,
    F32Le,
    S16Le,
}

impl AlsaSampleFmt {
    pub fn label(&self) -> &'static str {
        match self {
            Self::S32Le => "S32_LE",
            Self::S243Le => "S24_3LE",
            Self::S24Le => "S24_LE",
            Self::F32Le => "FLOAT_LE",
            Self::S16Le => "S16_LE",
        }
    }

    pub fn valid_bits(&self, src_bit_depth: u32) -> u32 {
        match self {
            Self::S32Le => if src_bit_depth >= 24 { src_bit_depth.min(32) } else { 32 },
            Self::S243Le | Self::S24Le => 24,
            Self::F32Le => 32,
            Self::S16Le => 16,
        }
    }

    fn as_alsa(&self) -> Format {
        match self {
            Self::S32Le => Format::S32LE,
            Self::S243Le => Format::S243LE,
            Self::S24Le => Format::S24LE,
            Self::F32Le => Format::FloatLE,
            Self::S16Le => Format::S16LE,
        }
    }

    fn frame_bytes(&self, channels: usize) -> usize {
        let bps = match self {
            Self::S32Le | Self::S24Le | Self::F32Le => 4,
            Self::S243Le => 3,
            Self::S16Le => 2,
        };
        bps * channels
    }
}

/// Memindai seluruh endpoint playback fisik ALSA `hw:card,dev`.
pub fn list_hw_devices() -> Vec<AlsaHwDevice> {
    let mut out = Vec::new();
    let Ok(cards) = alsa::card::Iter::new().collect::<Result<Vec<_>, _>>() else {
        return out;
    };

    for card in cards {
        let card_idx = card.get_index();
        let Ok(ctl) = Ctl::from_card(&card, false) else {
            continue;
        };
        let card_name = ctl
            .card_info()
            .ok()
            .and_then(|info| info.get_name().ok().map(|s| s.to_string()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Card {card_idx}"));

        let card_long = card.get_longname().unwrap_or_default().to_ascii_lowercase();
        let is_usb = card_long.contains("usb");

        for dev_idx in DeviceIter::new(&ctl) {
            if dev_idx < 0 {
                continue;
            }
            let dev_u32 = dev_idx as u32;
            let Ok(info) = ctl.pcm_info(dev_u32, 0, Direction::Playback) else {
                continue;
            };
            let dev_name = info
                .get_name()
                .ok()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let hw_id = format!("hw:{card_idx},{dev_u32}");
            let is_hdmi = dev_name.to_ascii_lowercase().contains("hdmi");
            let label_core = if dev_name.is_empty() || dev_name.eq_ignore_ascii_case("usb audio") {
                card_name.clone()
            } else {
                format!("{card_name} — {dev_name}")
            };
            let display_name = format!("ALSA Direct · {label_core} [{hw_id}]");
            let rates_label = read_proc_rates_label(card_idx, is_usb);
            out.push(AlsaHwDevice {
                hw_id,
                card: card_idx,
                device: dev_u32,
                card_name: card_name.clone(),
                dev_name,
                display_name,
                rates_label,
                is_usb,
                is_hdmi,
            });
        }
    }

    // Prioritaskan USB Audio DAC eksternal, lalu analog onboard, terakhir HDMI.
    out.sort_by_key(|d| (!d.is_usb, d.is_hdmi, d.card, d.device));
    out
}

/// Memilih endpoint `hw:X,Y` yang cocok dari preferensi perangkat UI.
pub fn resolve_hw_target(preferred: Option<&str>) -> Option<AlsaHwDevice> {
    let devices = list_hw_devices();
    if devices.is_empty() {
        return None;
    }

    if let Some(pref) = preferred.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(hw) = extract_hw_id(pref) {
            return devices.into_iter().find(|d| d.hw_id == hw);
        }
        let lower = pref.to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "auto" | "default" | "default output" | "pipewire" | "pulse" | "sysdefault"
        ) {
            if let Some(found) = devices.iter().find(|d| {
                d.display_name.eq_ignore_ascii_case(pref)
                    || lower.contains(&d.card_name.to_ascii_lowercase())
                    || d.card_name.to_ascii_lowercase().contains(&lower)
            }) {
                return Some(found.clone());
            }
        }
    }

    // Default saat Bit-Perfect aktif: prioritaskan USB Audio DAC, lalu non-HDMI pertama.
    devices
        .iter()
        .find(|d| d.is_usb && !d.is_hdmi)
        .or_else(|| devices.iter().find(|d| !d.is_hdmi))
        .or_else(|| devices.first())
        .cloned()
}

/// Menunggu WirePlumber/PipeWire mengembalikan sink audio fisik (mis. USB DAC)
/// setelah reservasi ALSA Direct dilepas agar mode Shared tidak jatuh ke Dummy Output / speaker laptop.
pub(crate) fn wait_for_pipewire_restore(prefer_usb: bool) {
    for _ in 0..16 {
        if let Ok(out) = std::process::Command::new("pactl")
            .args(["list", "sinks", "short"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut usb_sink: Option<String> = None;
                let mut has_real_sink = false;
                for line in text.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if let Some(&sink_name) = parts.get(1) {
                        if sink_name != "auto_null" && !sink_name.contains("dummy") {
                            has_real_sink = true;
                            if sink_name.contains("usb-") {
                                usb_sink = Some(sink_name.to_string());
                            }
                        }
                    }
                }
                if let Some(ref usb) = usb_sink {
                    let cur_def = std::process::Command::new("pactl")
                        .args(["get-default-sink"])
                        .output()
                        .ok()
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .unwrap_or_default();
                    if cur_def != *usb {
                        let _ = std::process::Command::new("pactl")
                            .args(["set-default-sink", usb])
                            .output();
                    }
                    return;
                }
                if has_real_sink && !prefer_usb {
                    return;
                }
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Mengambil nama deskriptif perangkat output default PipeWire/Pulse saat mode Shared aktif
/// agar UI tidak hanya menampilkan "default".
pub fn active_pipewire_sink_label() -> Option<String> {
    let def_out = std::process::Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()?;
    if !def_out.status.success() {
        return None;
    }
    let default_name = String::from_utf8_lossy(&def_out.stdout).trim().to_string();
    if default_name.is_empty() || default_name == "auto_null" {
        return None;
    }

    if let Ok(list_out) = std::process::Command::new("pactl")
        .args(["list", "sinks"])
        .output()
    {
        if list_out.status.success() {
            let text = String::from_utf8_lossy(&list_out.stdout);
            let mut in_target = false;
            for line in text.lines() {
                let t = line.trim();
                if let Some(name) = t.strip_prefix("Name:") {
                    in_target = name.trim() == default_name;
                } else if in_target {
                    if let Some(desc) = t.strip_prefix("Description:") {
                        let clean = desc
                            .trim()
                            .trim_end_matches(" Analog Stereo")
                            .trim_end_matches(" Digital Stereo")
                            .trim()
                            .to_string();
                        if !clean.is_empty() {
                            return Some(clean);
                        }
                    }
                }
            }
        }
    }
    Some(default_name)
}

fn extract_hw_id(raw: &str) -> Option<String> {
    if let Some(start) = raw.find("hw:") {
        let rest = &raw[start + 3..];
        let mut parts = rest.split(|c: char| !c.is_ascii_digit() && c != ',');
        let nums = parts.next()?;
        let mut segs = nums.split(',');
        let card = segs.next()?.parse::<i32>().ok()?;
        let dev = segs.next()?.parse::<u32>().ok()?;
        return Some(format!("hw:{card},{dev}"));
    }
    None
}

fn read_proc_rates_label(card: i32, is_usb: bool) -> String {
    if let Ok(content) = std::fs::read_to_string(format!("/proc/asound/card{card}/stream0")) {
        let mut rates: Vec<u32> = Vec::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("Rates:") {
                for tok in rest.split(|c: char| !c.is_ascii_digit()) {
                    if let Ok(r) = tok.parse::<u32>() {
                        if r >= 8_000 {
                            rates.push(r);
                        }
                    }
                }
            }
        }
        rates.sort_unstable();
        rates.dedup();
        if let (Some(&lo), Some(&hi)) = (rates.first(), rates.last()) {
            let fmt_r = |r: u32| {
                if r % 1000 == 0 {
                    format!("{}", r / 1000)
                } else {
                    format!("{:.1}", r as f64 / 1000.0)
                }
            };
            return if lo == hi {
                format!("{} kHz", fmt_r(lo))
            } else {
                format!("{} – {} kHz", fmt_r(lo), fmt_r(hi))
            };
        }
    }
    if is_usb {
        "USB Audio Direct".to_string()
    } else {
        "Hardware PCM".to_string()
    }
}

/// Reservasi persisten kepemilikan kartu suara Linux via D-Bus `org.freedesktop.ReserveDevice1`
/// sehingga PipeWire/WirePlumber tidak membongkar-pasang DAC antar-lagu maupun memicu OSD volume.
struct CardReservation {
    card: i32,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl Drop for CardReservation {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

static ACTIVE_CARD_RES: Mutex<Option<CardReservation>> = Mutex::new(None);

pub(crate) fn release_card_reservation() -> bool {
    if let Ok(mut guard) = ACTIVE_CARD_RES.lock() {
        return guard.take().is_some();
    }
    false
}

fn ensure_card_reserved(card: i32, app_dev: &str) -> Result<(), String> {
    let Ok(mut guard) = ACTIVE_CARD_RES.lock() else {
        return Err("Gagal mengunci state reservasi D-Bus".into());
    };
    if let Some(ref held) = *guard {
        if held.card == card {
            return Ok(());
        }
        *guard = None;
    }

    let bus_name = format!("org.freedesktop.ReserveDevice1.Audio{card}");
    let obj_path = format!("/org/freedesktop/ReserveDevice1/Audio{card}");
    let conn = Connection::new_session().map_err(|e| format!("D-Bus session gagal: {e}"))?;

    {
        let proxy = conn.with_proxy(&bus_name, &obj_path, Duration::from_millis(800));
        let release_res: Result<(bool,), _> = proxy.method_call(
            "org.freedesktop.ReserveDevice1",
            "RequestRelease",
            (10_000_i32,),
        );
        if let Ok((false,)) = release_res {
            return Err(format!(
                "PipeWire/PulseAudio menolak melepas kartu Audio{card}"
            ));
        }
    }

    let mut cr = Crossroads::new();
    let app_dev_owned = app_dev.to_string();
    let iface = cr.register("org.freedesktop.ReserveDevice1", |b| {
        b.property("Priority").get(|_, _| Ok(10_000_i32));
        b.property("ApplicationName")
            .get(|_, _| Ok("BANKSAL Player".to_string()));
        b.property("ApplicationDeviceName")
            .get(move |_, _: &mut ()| Ok(app_dev_owned.clone()));
        b.method(
            "RequestRelease",
            ("priority",),
            ("granted",),
            |_, _, (priority,): (i32,)| Ok((priority > 10_000,)),
        );
    });
    cr.insert(obj_path.clone(), &[iface], ());
    let shared_cr = Arc::new(Mutex::new(cr));
    let cr_rx = shared_cr.clone();
    conn.start_receive(
        dbus::message::MatchRule::new_method_call(),
        Box::new(move |msg, c| {
            if let Ok(mut guard) = cr_rx.lock() {
                let _ = guard.handle_message(msg, c);
            }
            true
        }),
    );

    // allow_replacement = false agar WirePlumber menghormati reservasi selama Bit-Perfect aktif.
    let _ = conn.request_name(&bus_name, false, true, false);
    thread::sleep(Duration::from_millis(160));
    ensure_hardware_mixer_unity(card);

    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let bus_name_owned = bus_name.clone();
    let join = thread::Builder::new()
        .name(format!("banksal-dbus-audio{card}"))
        .spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                let _ = conn.process(Duration::from_millis(80));
            }
            let _ = conn.release_name(&bus_name_owned);
        })
        .ok();

    *guard = Some(CardReservation { card, stop, join });
    Ok(())
}

/// Pastikan mixer hardware kartu ALSA unmuted dan diset ke 0 dB sekali saja bila nilainya berubah,
/// sehingga tidak memicu event OSD kernel berulang kali.
fn ensure_hardware_mixer_unity(card: i32) {
    let ctl_name = format!("hw:{card}");
    let Ok(mixer) = alsa::mixer::Mixer::new(&ctl_name, false) else {
        return;
    };
    for elem in mixer.iter() {
        let Some(selem) = alsa::mixer::Selem::new(elem) else {
            continue;
        };
        if !selem.has_playback_volume() {
            continue;
        }
        let name = selem
            .get_id()
            .get_name()
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.contains("mic") || name.contains("capture") || name.contains("beep") {
            continue;
        }
        if selem.has_playback_switch() {
            let sw_on = selem
                .get_playback_switch(alsa::mixer::SelemChannelId::FrontLeft)
                .unwrap_or(1);
            if sw_on == 0 {
                let _ = selem.set_playback_switch_all(1);
            }
        }
        let (min_db, max_db) = selem.get_playback_db_range();
        if max_db > min_db {
            let target_db = alsa::mixer::MilliBel(0).clamp(min_db, max_db);
            let cur_db = selem
                .get_playback_vol_db(alsa::mixer::SelemChannelId::FrontLeft)
                .unwrap_or(target_db);
            if (cur_db.0 - target_db.0).abs() > 50 {
                let _ = selem.set_playback_db_all(target_db, alsa::Round::Floor);
            }
        }
    }
}

pub struct AlsaDirectInfo {
    pub hw_device: AlsaHwDevice,
    pub sample_rate: u32,
    pub channels: usize,
    pub format: AlsaSampleFmt,
    pub buffer_frames: u32,
}

pub struct AlsaDirectStream {
    stop_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl Drop for AlsaDirectStream {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

pub(crate) fn open_direct_stream(
    hw: AlsaHwDevice,
    src_rate: u32,
    src_bit_depth: u32,
    desired_channels: u16,
    pcm_queue: Arc<(std::sync::Mutex<PcmQueue>, std::sync::Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<(AlsaDirectStream, AlsaDirectInfo)> {
    ensure_card_reserved(hw.card, &hw.hw_id)
        .map_err(|e| anyhow::anyhow!("Gagal reservasi kartu ALSA: {e}"))?;

    let mut pcm_opt = None;
    let mut last_open_err = None;
    for attempt in 0..10 {
        match PCM::new(&hw.hw_id, Direction::Playback, false) {
            Ok(p) => {
                pcm_opt = Some(p);
                break;
            }
            Err(err) => {
                last_open_err = Some(err);
                if attempt < 9 {
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
    let pcm = pcm_opt.ok_or_else(|| {
        anyhow::anyhow!(
            "Tidak dapat membuka {} secara eksklusif: {}",
            hw.hw_id,
            last_open_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "device busy".into())
        )
    })?;

    let (chosen_rate, chosen_ch, chosen_fmt, buffer_frames, can_pause) = {
        let hwp = HwParams::any(&pcm)?;
        // Kunci keras: matikan resampling software/plugin ALSA.
        hwp.set_rate_resample(false)?;
        hwp.set_access(Access::RWInterleaved)?;

        let ch = negotiate_channels(&hwp, desired_channels.max(1) as u32)?;
        let fmt = negotiate_format(&hwp, src_bit_depth)?;
        let rate = negotiate_rate(&hwp, src_rate)?;

        let buf_us = shared.buffer_ms.load(Ordering::Relaxed).clamp(16, 500) * 1000;
        let _ = hwp.set_buffer_time_near(buf_us.max(64_000), ValueOr::Nearest);
        let _ = hwp.set_period_time_near(20_000, ValueOr::Nearest);

        pcm.hw_params(&hwp)?;
        let cur = pcm.hw_params_current()?;
        let buf_frames = cur.get_buffer_size().unwrap_or(2048).max(256) as u32;
        let can_pause = cur.can_pause();
        (rate, ch, fmt, buf_frames, can_pause)
    };

    pcm.prepare()?;

    let info = AlsaDirectInfo {
        hw_device: hw.clone(),
        sample_rate: chosen_rate,
        channels: chosen_ch as usize,
        format: chosen_fmt,
        buffer_frames,
    };

    let stop_flag = Arc::new(AtomicBool::new(false));
    let thread_stop = stop_flag.clone();
    let thread_pcm_q = pcm_queue;
    let thread_paused = paused;
    let thread_shared = shared;

    let join_handle = thread::Builder::new()
        .name("banksal-alsa-direct".into())
        .spawn(move || {
            run_alsa_write_loop(
                pcm,
                chosen_fmt,
                chosen_ch as usize,
                can_pause,
                thread_stop,
                thread_pcm_q,
                thread_paused,
                thread_shared,
            );
        })?;

    Ok((
        AlsaDirectStream {
            stop_flag,
            join_handle: Some(join_handle),
        },
        info,
    ))
}

fn negotiate_channels(hwp: &HwParams, desired: u32) -> anyhow::Result<u32> {
    for &c in &[desired, 2, 1] {
        if c > 0 && hwp.set_channels(c).is_ok() {
            return Ok(c);
        }
    }
    let ch = hwp.set_channels_near(desired.max(1))?;
    Ok(ch)
}

fn negotiate_format(hwp: &HwParams, src_bit_depth: u32) -> anyhow::Result<AlsaSampleFmt> {
    let candidates: &[AlsaSampleFmt] = if src_bit_depth >= 24 {
        &[
            AlsaSampleFmt::S32Le,
            AlsaSampleFmt::S243Le,
            AlsaSampleFmt::S24Le,
            AlsaSampleFmt::F32Le,
            AlsaSampleFmt::S16Le,
        ]
    } else {
        &[
            AlsaSampleFmt::S16Le,
            AlsaSampleFmt::S32Le,
            AlsaSampleFmt::S24Le,
            AlsaSampleFmt::S243Le,
            AlsaSampleFmt::F32Le,
        ]
    };

    for &fmt in candidates {
        if hwp.test_format(fmt.as_alsa()).is_ok() && hwp.set_format(fmt.as_alsa()).is_ok() {
            return Ok(fmt);
        }
    }
    anyhow::bail!("DAC ALSA tidak mendukung format PCM standar (S16/S24/S32/F32)")
}

fn negotiate_rate(hwp: &HwParams, src_rate: u32) -> anyhow::Result<u32> {
    if src_rate > 0 && hwp.test_rate(src_rate).is_ok() && hwp.set_rate(src_rate, ValueOr::Nearest).is_ok() {
        return Ok(src_rate);
    }

    const STANDARD_RATES: &[u32] = &[
        44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
    ];
    let src_is_44 = src_rate % 11_025 == 0;
    let mut ranked: Vec<u32> = STANDARD_RATES
        .iter()
        .copied()
        .filter(|&r| hwp.test_rate(r).is_ok())
        .collect();
    ranked.sort_by_key(|&r| {
        let same_fam = (r % 11_025 == 0) == src_is_44;
        let bucket = match (same_fam, r >= src_rate) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        let dist = if r >= src_rate {
            r - src_rate
        } else {
            src_rate - r
        };
        (bucket, dist)
    });

    if let Some(&best) = ranked.first() {
        hwp.set_rate(best, ValueOr::Nearest)?;
        return Ok(best);
    }

    let rate = hwp.set_rate_near(src_rate.max(44_100), ValueOr::Nearest)?;
    Ok(rate)
}

#[allow(clippy::too_many_arguments)]
fn run_alsa_write_loop(
    pcm: PCM,
    fmt: AlsaSampleFmt,
    channels: usize,
    can_pause: bool,
    stop_flag: Arc<AtomicBool>,
    pcm_queue: Arc<(std::sync::Mutex<PcmQueue>, std::sync::Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) {
    let chunk_frames = 512usize;
    let chunk_samples = chunk_frames * channels;
    let frame_bytes = fmt.frame_bytes(channels);
    let mut float_buf = Vec::with_capacity(chunk_samples);
    let mut byte_buf = Vec::with_capacity(chunk_frames * frame_bytes);
    let mut hw_paused = false;

    while !stop_flag.load(Ordering::Relaxed) {
        let want_pause = paused.load(Ordering::Relaxed);
        if want_pause {
            if !hw_paused {
                if can_pause {
                    let _ = pcm.pause(true);
                }
                hw_paused = true;
            }
            thread::sleep(Duration::from_millis(20));
            continue;
        } else if hw_paused {
            if can_pause {
                let _ = pcm.pause(false);
            }
            hw_paused = false;
        }

        let gain = if shared.muted.load(Ordering::Relaxed) {
            0.0
        } else if shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
            crate::uac_descriptors::perceptual_software_gain(f32::from_bits(
                shared.volume_bits.load(Ordering::Relaxed),
            ))
        } else {
            // Bit-Perfect 1:1 bypass murni: tanpa atenuasi volume maupun ReplayGain.
            1.0
        };

        float_buf.clear();
        let got_frames = {
            let (lock, _) = &*pcm_queue;
            let Ok(mut q) = lock.lock() else {
                thread::sleep(Duration::from_millis(10));
                continue;
            };
            let take_samples = (q.samples.len() / channels)
                .min(chunk_frames)
                * channels;
            for _ in 0..take_samples {
                if let Some(s) = q.samples.pop_front() {
                    float_buf.push(s * gain);
                }
            }
            take_samples / channels
        };

        if got_frames == 0 {
            crate::audio::update_live_meters(&shared, 0.0, 0.0, 0.0, 0, 0.0, 0);
            thread::sleep(Duration::from_millis(8));
            continue;
        }

        // Update live stereo peak, RMS, and low-pass bass dBFS meters from exact samples sent to DAC
        {
            let mut peak_l = 0.0_f32;
            let mut peak_r = 0.0_f32;
            let mut sum_sq = 0.0_f64;
            let mut bass_lp = f32::from_bits(shared.bass_lp_bits.load(Ordering::Relaxed));
            let mut bass_sum_sq = 0.0_f64;
            let mut bass_frames = 0usize;
            let mut frame_l = 0.0_f32;
            for (idx, &s) in float_buf.iter().enumerate() {
                let a = s.abs();
                if channels == 1 {
                    if a > peak_l {
                        peak_l = a;
                        peak_r = a;
                    }
                    bass_lp += 0.022 * (s - bass_lp);
                    bass_sum_sq += (bass_lp as f64) * (bass_lp as f64);
                    bass_frames += 1;
                } else if idx % channels == 0 {
                    if a > peak_l {
                        peak_l = a;
                    }
                    frame_l = s;
                } else if idx % channels == 1 {
                    if a > peak_r {
                        peak_r = a;
                    }
                    let mono = 0.5 * (frame_l + s);
                    bass_lp += 0.022 * (mono - bass_lp);
                    bass_sum_sq += (bass_lp as f64) * (bass_lp as f64);
                    bass_frames += 1;
                }
                sum_sq += (s as f64) * (s as f64);
            }
            shared.bass_lp_bits.store(bass_lp.to_bits(), Ordering::Relaxed);
            crate::audio::update_live_meters(
                &shared,
                peak_l,
                peak_r,
                sum_sq,
                float_buf.len(),
                bass_sum_sq,
                bass_frames,
            );
        }

        pack_samples_le(&float_buf, fmt, &mut byte_buf);

        let mut offset_bytes = 0usize;
        let total_bytes = got_frames * frame_bytes;
        while offset_bytes < total_bytes && !stop_flag.load(Ordering::Relaxed) {
            let io = pcm.io_bytes();
            match io.writei(&byte_buf[offset_bytes..total_bytes]) {
                Ok(written_frames) => {
                    offset_bytes += written_frames * frame_bytes;
                    let (lock, _) = &*pcm_queue;
                    if let Ok(mut q) = lock.lock() {
                        q.played_frames += written_frames as u64;
                    }
                }
                Err(err) => {
                    let errno = err.errno();
                    if pcm.recover(errno, true).is_err() {
                        thread::sleep(Duration::from_millis(10));
                        break;
                    }
                }
            }
        }
    }

    let _ = pcm.drop();
}

fn pack_samples_le(samples: &[f32], fmt: AlsaSampleFmt, out: &mut Vec<u8>) {
    out.clear();
    match fmt {
        AlsaSampleFmt::S32Le => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) as f64 * i32::MAX as f64).round() as i32;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        AlsaSampleFmt::S24Le => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) as f64 * 8_388_607.0).round() as i32;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        AlsaSampleFmt::S243Le => {
            out.reserve(samples.len() * 3);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) as f64 * 8_388_607.0).round() as i32;
                let b = v.to_le_bytes();
                out.extend_from_slice(&b[..3]);
            }
        }
        AlsaSampleFmt::S16Le => {
            out.reserve(samples.len() * 2);
            for &s in samples {
                let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        AlsaSampleFmt::F32Le => {
            out.reserve(samples.len() * 4);
            for &s in samples {
                out.extend_from_slice(&s.to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_hw_id_parses_alsa_direct_labels() {
        assert_eq!(
            extract_hw_id("ALSA Direct · JadeAudio JA11 [hw:0,0]"),
            Some("hw:0,0".to_string())
        );
        assert_eq!(extract_hw_id("hw:1,3"), Some("hw:1,3".to_string()));
        assert_eq!(extract_hw_id("Default Output"), None);
    }
}
