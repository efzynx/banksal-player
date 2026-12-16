//! Parser deskriptor USB Audio Class (UAC 1.0 & UAC 2.0), pemilih alternate setting,
//! decoder feedback asynchronous, dan PCM packer bit-exact (16/24/32-bit).
//!
//! Modul ini platform-independent agar dapat diuji penuh lewat `cargo test` di host Linux
//! maupun dijalankan langsung di Android via `android_usb_uac.rs`.

#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UacVersion {
    Uac1,
    Uac2,
}

impl UacVersion {
    pub fn label(self) -> &'static str {
        match self {
            Self::Uac1 => "UAC1",
            Self::Uac2 => "UAC2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncType {
    None,
    Async,
    Adaptive,
    Sync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UacFeedbackEp {
    pub ep_addr: u8,
    pub max_packet: u16,
    pub interval: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UacStreamAlt {
    pub uac_version: UacVersion,
    pub interface_num: u8,
    pub alt_setting: u8,
    pub terminal_link: u8,
    pub channels: u8,
    pub subslot_bytes: u8,
    pub bit_resolution: u8,
    pub out_ep: u8,
    pub out_max_packet: u16,
    pub out_interval: u8,
    pub sync_type: SyncType,
    pub feedback_ep: Option<UacFeedbackEp>,
    pub uac1_rates: Vec<u32>,
    pub uac1_rate_range: Option<(u32, u32)>,
}

impl UacStreamAlt {
    pub fn format_label(&self) -> String {
        match (self.subslot_bytes, self.bit_resolution) {
            (2, _) => "S16_LE (16-bit)".to_string(),
            (3, b) => format!("S24_3LE ({b}-bit packed)"),
            (4, b) if b <= 24 => format!("S24_LE ({b}-in-32-bit)"),
            (4, b) => format!("S32_LE ({b}-bit)"),
            (s, b) => format!("PCM ({b}-bit / {s}B)"),
        }
    }

    pub fn supports_uac1_rate(&self, rate: u32) -> bool {
        if let Some((min_r, max_r)) = self.uac1_rate_range {
            if rate >= min_r && rate <= max_r {
                return true;
            }
        }
        self.uac1_rates.contains(&rate)
    }

    pub fn best_uac1_rate(&self, desired: u32) -> Option<u32> {
        if self.supports_uac1_rate(desired) {
            return Some(desired);
        }
        if let Some((min_r, max_r)) = self.uac1_rate_range {
            return Some(desired.clamp(min_r, max_r));
        }
        self.uac1_rates
            .iter()
            .copied()
            .min_by_key(|&r| r.abs_diff(desired))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UacVolumeFeature {
    pub unit_id: u8,
    pub ac_interface: u8,
    pub uac_version: UacVersion,
    pub channels: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct UacDeviceConfig {
    pub uac_version: UacVersion,
    pub ac_interface: u8,
    pub clock_source_id: Option<u8>,
    pub feature_unit_id: Option<u8>,
    pub volume_feature: Option<UacVolumeFeature>,
    pub playback_alts: Vec<UacStreamAlt>,
}

impl UacDeviceConfig {
    /// Daftar seluruh nomor interface audio yang perlu di-claim saat mengambil alih DAC.
    pub fn audio_interfaces(&self) -> Vec<u8> {
        let mut ifaces = vec![self.ac_interface];
        for alt in &self.playback_alts {
            if !ifaces.contains(&alt.interface_num) {
                ifaces.push(alt.interface_num);
            }
        }
        ifaces
    }
}

#[derive(Default)]
struct PendingAlt {
    uac_version: Option<UacVersion>,
    interface_num: u8,
    alt_setting: u8,
    terminal_link: u8,
    is_pcm: bool,
    channels: u8,
    subslot_bytes: u8,
    bit_resolution: u8,
    out_ep: Option<(u8, u16, u8, SyncType)>,
    feedback_ep: Option<UacFeedbackEp>,
    uac1_rates: Vec<u32>,
    uac1_rate_range: Option<(u32, u32)>,
}

impl PendingAlt {
    fn finish(self) -> Option<UacStreamAlt> {
        if self.alt_setting == 0 || !self.is_pcm || self.channels == 0 {
            return None;
        }
        if !matches!(self.subslot_bytes, 2 | 3 | 4) {
            return None;
        }
        let (out_ep, out_max_packet, out_interval, sync_type) = self.out_ep?;
        Some(UacStreamAlt {
            uac_version: self.uac_version?,
            interface_num: self.interface_num,
            alt_setting: self.alt_setting,
            terminal_link: self.terminal_link,
            channels: self.channels,
            subslot_bytes: self.subslot_bytes,
            bit_resolution: if self.bit_resolution == 0 {
                self.subslot_bytes * 8
            } else {
                self.bit_resolution
            },
            out_ep,
            out_max_packet,
            out_interval: out_interval.max(1),
            sync_type,
            feedback_ep: self.feedback_ep,
            uac1_rates: self.uac1_rates,
            uac1_rate_range: self.uac1_rate_range,
        })
    }
}

/// Mem-parse blob raw USB descriptors (`UsbDeviceConnection.getRawDescriptors()`)
/// untuk menemukan konfigurasi AudioControl dan seluruh AudioStreaming OUT PCM.
pub fn parse_uac_descriptors(raw: &[u8]) -> Option<UacDeviceConfig> {
    const DESC_INTERFACE: u8 = 0x04;
    const DESC_ENDPOINT: u8 = 0x05;
    const DESC_CS_INTERFACE: u8 = 0x24;

    const USB_CLASS_AUDIO: u8 = 0x01;
    const SUBCLASS_AC: u8 = 0x01;
    const SUBCLASS_AS: u8 = 0x02;

    let mut ac_interface: Option<u8> = None;
    let mut ac_version: Option<UacVersion> = None;

    // UAC2/UAC1 clock & topology tracking
    let mut clock_sources: Vec<(u8, u8)> = Vec::new(); // (bClockID, bmControls)
    let mut clock_selectors: Vec<(u8, Vec<u8>)> = Vec::new(); // (bClockID, input_ids)
    let mut usb_in_terminals: Vec<(u8, u8)> = Vec::new(); // (bTerminalID, bCSourceID)
    let mut playback_out_terminals: Vec<(u8, u8)> = Vec::new(); // (bTerminalID, bSourceID) untuk Headphone/Speaker
    let mut all_out_terminals: Vec<(u8, u8)> = Vec::new(); // (bTerminalID, bSourceID)
    let mut entity_sources: Vec<(u8, u8)> = Vec::new(); // (bUnit/TermID, bSourceID) untuk melacak rantai topologi
    let mut feature_units: Vec<(u8, u8)> = Vec::new(); // (bUnitID, bSourceID)
    let mut volume_features: Vec<(u8, u8, UacVersion, Vec<u8>)> = Vec::new(); // (unit_id, ac_iface, ver, writable_channels)

    let mut playback_alts: Vec<UacStreamAlt> = Vec::new();
    let mut cur_class = 0u8;
    let mut cur_subclass = 0u8;
    let mut cur_protocol = 0u8;
    let mut pending_alt: Option<PendingAlt> = None;

    let mut idx = 0usize;
    while idx + 2 <= raw.len() {
        let len = raw[idx] as usize;
        if len < 2 || idx + len > raw.len() {
            break;
        }
        let desc = &raw[idx..idx + len];
        let dtype = desc[1];
        idx += len;

        match dtype {
            DESC_INTERFACE if len >= 9 => {
                if let Some(p) = pending_alt.take() {
                    if let Some(alt) = p.finish() {
                        playback_alts.push(alt);
                    }
                }
                let iface_num = desc[2];
                let alt_setting = desc[3];
                cur_class = desc[5];
                cur_subclass = desc[6];
                cur_protocol = desc[7];

                if cur_class == USB_CLASS_AUDIO && cur_subclass == SUBCLASS_AC {
                    let ver = if cur_protocol == 0x20 {
                        UacVersion::Uac2
                    } else {
                        UacVersion::Uac1
                    };
                    if ac_interface.is_none() || ver == UacVersion::Uac2 {
                        ac_interface = Some(iface_num);
                        ac_version = Some(ver);
                    }
                } else if cur_class == USB_CLASS_AUDIO && cur_subclass == SUBCLASS_AS && alt_setting > 0 {
                    let ver = if cur_protocol == 0x20 {
                        UacVersion::Uac2
                    } else if cur_protocol == 0x00 {
                        UacVersion::Uac1
                    } else {
                        ac_version.unwrap_or(UacVersion::Uac1)
                    };
                    pending_alt = Some(PendingAlt {
                        uac_version: Some(ver),
                        interface_num: iface_num,
                        alt_setting,
                        ..Default::default()
                    });
                }
            }
            DESC_CS_INTERFACE if len >= 3 && cur_class == USB_CLASS_AUDIO => {
                let subtype = desc[2];
                if cur_subclass == SUBCLASS_AC {
                    let is_uac2 = cur_protocol == 0x20 || ac_version == Some(UacVersion::Uac2);
                    if is_uac2 {
                        match subtype {
                            // UAC2 INPUT_TERMINAL (len >= 17)
                            0x02 if len >= 8 => {
                                let term_id = desc[3];
                                let term_type = u16::from_le_bytes([desc[4], desc[5]]);
                                let csource_id = desc[7];
                                if term_type == 0x0101 {
                                    usb_in_terminals.push((term_id, csource_id));
                                }
                            }
                            // UAC2 OUTPUT_TERMINAL (len >= 12)
                            0x03 if len >= 8 => {
                                let term_id = desc[3];
                                let term_type = u16::from_le_bytes([desc[4], desc[5]]);
                                let source_id = desc[7];
                                entity_sources.push((term_id, source_id));
                                all_out_terminals.push((term_id, source_id));
                                // 0x0300..=0x03FF adalah output audio (Speaker / Headphones / Headset)
                                if (0x0300..=0x03FF).contains(&term_type) {
                                    playback_out_terminals.push((term_id, source_id));
                                }
                            }
                            // UAC2 FEATURE_UNIT (len >= 10: header 5B + bmaControls 4B/ch + iFeature 1B)
                            0x06 if len >= 5 => {
                                let uid = desc[3];
                                let src = desc[4];
                                entity_sources.push((uid, src));
                                feature_units.push((uid, src));
                                if len >= 10 {
                                    let writable = |ch: usize| -> bool {
                                        let pos = 5 + ch * 4;
                                        if pos + 4 >= len {
                                            return false;
                                        }
                                        // UAC2 bmaControls: bits 2..3 = Volume Control (0b11 = R/W)
                                        ((desc[pos] >> 2) & 0x03) == 0x03
                                    };
                                    let controlled = if writable(0) {
                                        vec![0u8]
                                    } else if writable(1) && writable(2) {
                                        vec![1u8, 2u8]
                                    } else if writable(1) {
                                        vec![1u8]
                                    } else {
                                        Vec::new()
                                    };
                                    if !controlled.is_empty() {
                                        volume_features.push((
                                            uid,
                                            ac_interface.unwrap_or(0),
                                            UacVersion::Uac2,
                                            controlled,
                                        ));
                                    }
                                }
                            }
                            // UAC2 CLOCK_SOURCE (len >= 8)
                            0x0A if len >= 6 => {
                                let clock_id = desc[3];
                                let bm_controls = desc[5];
                                clock_sources.push((clock_id, bm_controls));
                            }
                            // UAC2 CLOCK_SELECTOR
                            0x0B if len >= 6 => {
                                let sel_id = desc[3];
                                let nr_pins = desc[4] as usize;
                                if 5 + nr_pins <= len {
                                    clock_selectors.push((sel_id, desc[5..5 + nr_pins].to_vec()));
                                }
                            }
                            _ => {}
                        }
                    } else if subtype == 0x03 && len >= 8 {
                        // UAC1 OUTPUT_TERMINAL
                        let term_id = desc[3];
                        let term_type = u16::from_le_bytes([desc[4], desc[5]]);
                        let source_id = desc[7];
                        entity_sources.push((term_id, source_id));
                        all_out_terminals.push((term_id, source_id));
                        if (0x0300..=0x03FF).contains(&term_type) {
                            playback_out_terminals.push((term_id, source_id));
                        }
                    } else if subtype == 0x06 && len >= 5 {
                        // UAC1 FEATURE_UNIT (desc[5] = bControlSize, bmaControls mulai offset 6)
                        let uid = desc[3];
                        let src = desc[4];
                        entity_sources.push((uid, src));
                        feature_units.push((uid, src));
                        if len >= 7 {
                            let csize = desc[5] as usize;
                            if (1..=4).contains(&csize) && len >= 6 + csize + 1 {
                                let writable = |ch: usize| -> bool {
                                    let pos = 6 + ch * csize;
                                    if pos + csize >= len {
                                        return false;
                                    }
                                    // UAC1 bmaControls: bit 1 = Volume Control
                                    (desc[pos] & 0x02) != 0
                                };
                                let controlled = if writable(0) {
                                    vec![0u8]
                                } else if writable(1) && writable(2) {
                                    vec![1u8, 2u8]
                                } else if writable(1) {
                                    vec![1u8]
                                } else {
                                    Vec::new()
                                };
                                if !controlled.is_empty() {
                                    volume_features.push((
                                        uid,
                                        ac_interface.unwrap_or(0),
                                        UacVersion::Uac1,
                                        controlled,
                                    ));
                                }
                            }
                        }
                    }
                } else if cur_subclass == SUBCLASS_AS {
                    if let Some(ref mut p) = pending_alt {
                        let is_uac2 = p.uac_version == Some(UacVersion::Uac2);
                        match subtype {
                            // AS_GENERAL
                            0x01 => {
                                if is_uac2 && len >= 11 {
                                    p.terminal_link = desc[3];
                                    let fmt_type = desc[5];
                                    let bm_formats =
                                        u32::from_le_bytes([desc[6], desc[7], desc[8], desc[9]]);
                                    let ch = desc[10];
                                    if fmt_type == 1 && (bm_formats & 0x01) != 0 {
                                        p.is_pcm = true;
                                        p.channels = ch;
                                    }
                                } else if !is_uac2 && len >= 7 {
                                    p.terminal_link = desc[3];
                                    let fmt_tag = u16::from_le_bytes([desc[5], desc[6]]);
                                    if fmt_tag == 0x0001 {
                                        p.is_pcm = true;
                                    }
                                }
                            }
                            // FORMAT_TYPE
                            0x02 => {
                                if is_uac2 && len >= 6 {
                                    if desc[3] == 1 {
                                        p.subslot_bytes = desc[4];
                                        p.bit_resolution = desc[5];
                                    }
                                } else if !is_uac2 && len >= 8 {
                                    if desc[3] == 1 {
                                        p.channels = desc[4];
                                        p.subslot_bytes = desc[5];
                                        p.bit_resolution = desc[6];
                                        let sam_type = desc[7];
                                        if sam_type == 0 && len >= 14 {
                                            let lo = u24_le(&desc[8..11]);
                                            let hi = u24_le(&desc[11..14]);
                                            p.uac1_rate_range = Some((lo, hi));
                                        } else {
                                            let count = sam_type as usize;
                                            for i in 0..count {
                                                let off = 8 + i * 3;
                                                if off + 3 <= len {
                                                    p.uac1_rates.push(u24_le(&desc[off..off + 3]));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            DESC_ENDPOINT if len >= 7 && cur_class == USB_CLASS_AUDIO && cur_subclass == SUBCLASS_AS => {
                if let Some(ref mut p) = pending_alt {
                    let ep_addr = desc[2];
                    let attrs = desc[3];
                    let xfer_type = attrs & 0x03;
                    if xfer_type == 0x01 {
                        // Isochronous endpoint
                        let raw_mps = u16::from_le_bytes([desc[4], desc[5]]);
                        let base_mps = raw_mps & 0x07FF;
                        let mult = 1 + ((raw_mps >> 11) & 0x03);
                        let eff_mps = base_mps.saturating_mul(mult);
                        let interval = desc[6];
                        let is_in = (ep_addr & 0x80) != 0;
                        let usage_type = (attrs >> 4) & 0x03;

                        if !is_in && usage_type == 0x00 {
                            let sync = match (attrs >> 2) & 0x03 {
                                1 => SyncType::Async,
                                2 => SyncType::Adaptive,
                                3 => SyncType::Sync,
                                _ => SyncType::None,
                            };
                            p.out_ep = Some((ep_addr, eff_mps, interval, sync));
                        } else if is_in && usage_type == 0x01 {
                            p.feedback_ep = Some(UacFeedbackEp {
                                ep_addr,
                                max_packet: base_mps,
                                interval,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    if let Some(p) = pending_alt.take() {
        if let Some(alt) = p.finish() {
            playback_alts.push(alt);
        }
    }

    if playback_alts.is_empty() {
        return None;
    }

    let final_version = if playback_alts.iter().any(|a| a.uac_version == UacVersion::Uac2) {
        UacVersion::Uac2
    } else {
        ac_version.unwrap_or(UacVersion::Uac1)
    };

    // Resolusi Clock Source ID untuk playback UAC2:
    // Ikuti terminal_link dari playback alt -> USB Input Terminal -> bCSourceID.
    let playback_term_id = playback_alts.first().map(|a| a.terminal_link).unwrap_or(0);
    let mut clock_source_id = usb_in_terminals
        .iter()
        .find(|&&(tid, _)| tid == playback_term_id)
        .or_else(|| usb_in_terminals.first())
        .map(|&(_, cid)| cid);

    // Bila csource menunjuk ke Clock Selector, ambil input clock pertamanya yang valid.
    if let Some(cid) = clock_source_id {
        if let Some((_, pins)) = clock_selectors.iter().find(|(sid, _)| *sid == cid) {
            if let Some(&first_pin) = pins.first() {
                clock_source_id = Some(first_pin);
            }
        }
    }
    if clock_source_id.is_none() {
        // Fallback: pilih Clock Source pertama yang punya kontrol frekuensi R/W (bits 0..2 == 3)
        clock_source_id = clock_sources
            .iter()
            .find(|&&(_, ctrl)| (ctrl & 0x03) == 0x03)
            .or_else(|| clock_sources.first())
            .map(|&(cid, _)| cid);
    }

    // Feature Unit khusus jalur PLAYBACK (Headphone/Speaker), JANGAN pernah salah pilih Feature Unit Mikrofon!
    // Lacak rantai topologi dari setiap Output Terminal menuju USB Streaming Input Terminal (`playback_term_id`).
    let mut chain_fu_id: Option<u8> = None;
    for &(out_tid, _) in playback_out_terminals.iter().chain(all_out_terminals.iter()) {
        let mut cur = out_tid;
        let mut visited = Vec::new();
        let mut candidate_fu: Option<u8> = None;
        while cur != playback_term_id && !visited.contains(&cur) {
            visited.push(cur);
            if candidate_fu.is_none() && feature_units.iter().any(|&(uid, _)| uid == cur) {
                candidate_fu = Some(cur);
            }
            if let Some(&(_, src)) = entity_sources.iter().find(|&&(eid, _)| eid == cur) {
                cur = src;
            } else {
                break;
            }
        }
        if cur == playback_term_id {
            if let Some(uid) = candidate_fu {
                chain_fu_id = Some(uid);
                break;
            }
        }
    }

    let feature_unit_id = chain_fu_id
        .or_else(|| {
            feature_units
                .iter()
                .find(|&&(_, src)| src == playback_term_id)
                .map(|&(uid, _)| uid)
        })
        .or_else(|| {
            playback_out_terminals.iter().find_map(|&(_, out_src)| {
                feature_units.iter().find(|&&(uid, _)| uid == out_src).map(|&(uid, _)| uid)
            })
        });

    let volume_feature = feature_unit_id.and_then(|uid| {
        volume_features
            .iter()
            .find(|(vid, _, _, _)| *vid == uid)
            .map(|(vid, ac_if, ver, chs)| UacVolumeFeature {
                unit_id: *vid,
                ac_interface: *ac_if,
                uac_version: *ver,
                channels: chs.clone(),
            })
    });

    Some(UacDeviceConfig {
        uac_version: final_version,
        ac_interface: ac_interface.unwrap_or(0),
        clock_source_id,
        feature_unit_id,
        volume_feature,
        playback_alts,
    })
}

fn u24_le(bytes: &[u8]) -> u32 {
    (bytes[0] as u32) | ((bytes[1] as u32) << 8) | ((bytes[2] as u32) << 16)
}

/// Mem-parse respons UAC 2.0 `CS_SAM_FREQ_CONTROL` `RANGE` (wNumSubRanges + triplet dMIN/dMAX/dRES).
pub fn parse_uac2_sample_rate_ranges(buf: &[u8]) -> Vec<(u32, u32, u32)> {
    if buf.len() < 2 {
        return Vec::new();
    }
    let count = u16::from_le_bytes([buf[0], buf[1]]) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let off = 2 + i * 12;
        if off + 12 > buf.len() {
            break;
        }
        let min_r = u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
        let max_r = u32::from_le_bytes([buf[off + 4], buf[off + 5], buf[off + 6], buf[off + 7]]);
        let res = u32::from_le_bytes([buf[off + 8], buf[off + 9], buf[off + 10], buf[off + 11]]);
        if min_r > 0 && max_r >= min_r {
            out.push((min_r, max_r, res));
        }
    }
    out
}

/// Memilih sample rate 1:1 native jika didukung DAC, atau fallback terdekat yang didukung.
pub fn pick_uac2_rate(ranges: &[(u32, u32, u32)], desired: u32) -> Option<u32> {
    if ranges.is_empty() {
        return None;
    }
    for &(min_r, max_r, res) in ranges {
        if desired >= min_r && desired <= max_r {
            if res == 0 || (desired - min_r) % res == 0 {
                return Some(desired);
            }
        }
    }
    // Tidak cocok persis -> pilih kandidat terdekat (prioritaskan >= desired agar tidak turun kelas)
    let mut candidates = Vec::new();
    for &(min_r, max_r, res) in ranges {
        candidates.push(min_r);
        candidates.push(max_r);
        if res > 0 && max_r > min_r && (max_r - min_r) / res <= 32 {
            let mut r = min_r;
            while r <= max_r {
                candidates.push(r);
                r = r.saturating_add(res);
            }
        }
    }
    candidates
        .into_iter()
        .min_by_key(|&r| (if r >= desired { 0u8 } else { 1u8 }, r.abs_diff(desired)))
}

/// Memilih alternate setting AudioStreaming PCM terbaik untuk sumber audio & preferensi user.
pub fn select_best_alt<'a>(
    alts: &'a [UacStreamAlt],
    desired_channels: usize,
    src_bit_depth: u32,
    pcm_fmt_pref: &str,
    desired_rate: u32,
) -> Option<&'a UacStreamAlt> {
    let want_ch = desired_channels.clamp(1, 2) as u8;
    let pref = pcm_fmt_pref.trim().to_ascii_lowercase();

    alts.iter().min_by_key(|alt| {
        let ch_penalty = if alt.channels == want_ch {
            0u8
        } else if alt.channels == 2 {
            1
        } else {
            2
        };

        let uac1_rate_penalty = if alt.uac_version == UacVersion::Uac1 {
            if alt.supports_uac1_rate(desired_rate) {
                0u8
            } else {
                2
            }
        } else {
            0
        };

        let fmt_pref_penalty = match pref.as_str() {
            "i16" => if alt.subslot_bytes == 2 { 0u8 } else { 3 },
            "i32" => if alt.subslot_bytes == 4 { 0u8 } else if alt.subslot_bytes == 3 { 1 } else { 3 },
            _ => 0u8,
        };

        // Pastikan bit resolution tidak menurunkan kualitas sumber (mis. 24-bit FLAC -> pilih >= 24-bit)
        let depth_loss_penalty = if (alt.bit_resolution as u32) >= src_bit_depth {
            0u8
        } else {
            2
        };

        // Prefer UAC2 over UAC1, prefer 24/32-bit over 16-bit untuk headroom, namun tetap efisien untuk 16-bit
        let ver_penalty = if alt.uac_version == UacVersion::Uac2 { 0u8 } else { 1 };
        let exact_depth_diff = (alt.bit_resolution as u32).abs_diff(src_bit_depth.max(16));

        (
            ch_penalty,
            uac1_rate_penalty,
            fmt_pref_penalty,
            depth_loss_penalty,
            ver_penalty,
            exact_depth_diff,
            alt.subslot_bytes,
        )
    })
}

/// Mengonversi sampel `f32` (-1.0..=1.0) ke format PCM integer little-endian (16 / 24-packed / 32-bit).
/// Saat `gain == 1.0`, konversi 16-bit dan 24-bit FLAC bersifat bit-exact.
pub fn pack_pcm_samples(samples: &[f32], gain: f32, subslot_bytes: u8, out: &mut Vec<u8>) {
    let apply_gain = (gain - 1.0).abs() > f32::EPSILON;
    match subslot_bytes {
        2 => {
            out.reserve(samples.len() * 2);
            for &raw in samples {
                let s = if apply_gain { raw * gain } else { raw }.clamp(-1.0, 1.0);
                let v = (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        3 => {
            out.reserve(samples.len() * 3);
            for &raw in samples {
                let s = if apply_gain { raw * gain } else { raw }.clamp(-1.0, 1.0);
                let v = (s as f64 * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32;
                let b = v.to_le_bytes();
                out.extend_from_slice(&b[0..3]);
            }
        }
        _ => {
            out.reserve(samples.len() * 4);
            for &raw in samples {
                let s = if apply_gain { raw * gain } else { raw }.clamp(-1.0, 1.0);
                let v = (s as f64 * 2_147_483_648.0)
                    .round()
                    .clamp(i32::MIN as f64, i32::MAX as f64) as i32;
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
}

/// Mendekode paket USB Audio Explicit Feedback (frames per frame/microframe).
/// - High-Speed (UAC 2.0): 4 byte format Q16.16.
/// - Full-Speed (UAC 1.0/2.0): 3 byte format Q10.14.
pub fn decode_uac_feedback(buf: &[u8], is_high_speed: bool) -> Option<f64> {
    if is_high_speed && buf.len() >= 4 {
        let raw = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        if raw == 0 {
            return None;
        }
        Some(raw as f64 / 65536.0)
    } else if buf.len() >= 3 {
        let raw = u24_le(&buf[0..3]);
        if raw == 0 {
            return None;
        }
        Some(raw as f64 / 16384.0)
    } else {
        None
    }
}

/// Rentang kontrol volume hardware pada USB Audio Class Feature Unit (format signed Q8.8: 1/256 dB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UacVolumeRange {
    pub min_q88: i16,
    pub max_q88: i16,
    pub res_q88: u16,
}

/// Mem-parse seluruh sub-rentang respons `RANGE` (UAC2 `bRequest = 0x02`, `FU_VOLUME_CONTROL = 0x02`).
pub fn parse_uac2_volume_ranges(buf: &[u8]) -> Vec<UacVolumeRange> {
    if buf.len() < 2 {
        return Vec::new();
    }
    let count = u16::from_le_bytes([buf[0], buf[1]]) as usize;
    let mut out = Vec::with_capacity(count.min(16));
    for i in 0..count.min(16) {
        let off = 2 + i * 6;
        if off + 6 > buf.len() {
            break;
        }
        let min_q88 = i16::from_le_bytes([buf[off], buf[off + 1]]);
        let max_q88 = i16::from_le_bytes([buf[off + 2], buf[off + 3]]);
        let res_q88 = u16::from_le_bytes([buf[off + 4], buf[off + 5]]).max(1);
        if min_q88 != i16::MIN && max_q88 >= min_q88 {
            out.push(UacVolumeRange {
                min_q88,
                max_q88,
                res_q88,
            });
        }
    }
    out
}

/// Mem-parse sub-rentang pertama respons `RANGE` UAC2.
pub fn parse_uac2_volume_range(buf: &[u8]) -> Option<UacVolumeRange> {
    parse_uac2_volume_ranges(buf).into_iter().next()
}

/// Membulatkan nilai Q8.8 ke bawah sesuai langkah resolusi (`res_q88`) pada daftar sub-rentang DAC.
pub fn snap_uac_q88_to_ranges(target_q88: i16, ranges: &[UacVolumeRange]) -> Option<i16> {
    ranges
        .iter()
        .filter(|r| r.min_q88 <= target_q88)
        .map(|r| {
            let clamped = (target_q88 as i32).clamp(r.min_q88 as i32, r.max_q88 as i32);
            let step = (r.res_q88 as i32).max(1);
            (r.min_q88 as i32 + ((clamped - r.min_q88 as i32) / step) * step) as i16
        })
        .max()
        .or_else(|| ranges.iter().map(|r| r.min_q88).min())
}

/// Memetakan slider volume linier (`0.0..=1.0`) secara linier dalam dB (seperti BitChord/Mornye:
/// lantai `-80 dB` s/d `min(max_db, 0 dB)`) lalu membulatkan presisi ke langkah resolusi chip DAC.
pub fn volume_linear_to_uac_q88_multi(vol: f32, ranges: &[UacVolumeRange]) -> i16 {
    let Some(min_q88) = ranges.iter().map(|r| r.min_q88).min() else {
        return 0;
    };
    let max_q88 = ranges
        .iter()
        .map(|r| r.max_q88)
        .max()
        .unwrap_or(0)
        .min(0);
    let v = vol.clamp(0.0, 1.0) as f64;
    if v <= 0.001 {
        return min_q88;
    }
    if v >= 0.999 {
        return snap_uac_q88_to_ranges(max_q88, ranges).unwrap_or(max_q88);
    }
    let min_db = min_q88 as f64 / 256.0;
    let max_db = max_q88 as f64 / 256.0;
    let floor_db = min_db.max(-80.0);
    let target_db = if max_db <= floor_db {
        min_db
    } else {
        floor_db + v * (max_db - floor_db)
    };
    let target_q88 = (target_db * 256.0).floor().clamp(min_q88 as f64, max_q88 as f64) as i16;
    snap_uac_q88_to_ranges(target_q88, ranges).unwrap_or(target_q88)
}

/// Memetakan slider volume linier aplikasi (`0.0..=1.0`) ke nilai UAC Q8.8 (`1/256 dB`) sesuai
/// rentang & langkah resolusi chip DAC tanpa memodifikasi sampel PCM sedikit pun.
pub fn volume_linear_to_uac_q88(vol: f32, range: UacVolumeRange) -> i16 {
    volume_linear_to_uac_q88_multi(vol, &[range])
}

/// Konversi slider volume linier (`0.0..=1.0`) menjadi gain PCM software perseptual (taper logaritmik ~48 dB)
/// agar volume `20%–50%` terasa nyaman untuk IEM sensitif dan `100%` tetap tepat `1.0` (0 dB).
pub fn perceptual_software_gain(vol: f32) -> f32 {
    let v = vol.clamp(0.0, 1.0);
    if v <= 0.001 {
        return 0.0;
    }
    if v >= 0.999 {
        return 1.0;
    }
    // 48 dB dynamic taper + ramp halus di bawah 5% menuju 0.0
    let db = (v - 1.0) * 48.0;
    let raw = 10.0_f32.powf(db / 20.0);
    if v < 0.05 {
        raw * (v / 0.05)
    } else {
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uac2_dongle_descriptors_and_selects_best_alt() {
        // Simulasi deskriptor dongle USB-C UAC 2.0 (seperti JadeAudio JA11 / KT02H20 / CX31993)
        let mut raw = Vec::new();
        // AC Interface 0 (UAC2 protocol 0x20)
        raw.extend_from_slice(&[9, 0x04, 0, 0, 0, 0x01, 0x01, 0x20, 0]);
        // Clock Source ID=41, writable freq (bmControls=0x03)
        raw.extend_from_slice(&[8, 0x24, 0x0A, 41, 0x01, 0x03, 0, 0]);
        // Input Terminal ID=1, USB Streaming (0x0101), CSource=41
        raw.extend_from_slice(&[17, 0x24, 0x02, 1, 0x01, 0x01, 0, 41, 2, 3, 0, 0, 0, 0, 0, 0, 0]);
        // Feature Unit ID=2, Source=1
        raw.extend_from_slice(&[18, 0x24, 0x06, 2, 1, 0x0F, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

        // AS Interface 1 Alt 0 (zero-bandwidth idle)
        raw.extend_from_slice(&[9, 0x04, 1, 0, 0, 0x01, 0x02, 0x20, 0]);

        // AS Interface 1 Alt 1: 16-bit 2ch PCM
        raw.extend_from_slice(&[9, 0x04, 1, 1, 2, 0x01, 0x02, 0x20, 0]);
        raw.extend_from_slice(&[16, 0x24, 0x01, 1, 0, 1, 0x01, 0, 0, 0, 2, 3, 0, 0, 0, 0]);
        raw.extend_from_slice(&[6, 0x24, 0x02, 1, 2, 16]);
        // Iso OUT EP 0x01 (Async = 0x05), max packet 196, interval 1
        raw.extend_from_slice(&[7, 0x05, 0x01, 0x05, 196, 0, 1]);
        // Iso Feedback IN EP 0x81 (usage=0x10 -> 0x11), max packet 4, interval 4
        raw.extend_from_slice(&[7, 0x05, 0x81, 0x11, 4, 0, 4]);

        // AS Interface 1 Alt 2: 24-bit packed (3-byte) 2ch PCM
        raw.extend_from_slice(&[9, 0x04, 1, 2, 2, 0x01, 0x02, 0x20, 0]);
        raw.extend_from_slice(&[16, 0x24, 0x01, 1, 0, 1, 0x01, 0, 0, 0, 2, 3, 0, 0, 0, 0]);
        raw.extend_from_slice(&[6, 0x24, 0x02, 1, 3, 24]);
        raw.extend_from_slice(&[7, 0x05, 0x01, 0x05, (294u16 & 0xFF) as u8, (294u16 >> 8) as u8, 1]);
        raw.extend_from_slice(&[7, 0x05, 0x81, 0x11, 4, 0, 4]);

        // AS Interface 1 Alt 3: 32-bit (4-byte) 2ch PCM
        raw.extend_from_slice(&[9, 0x04, 1, 3, 2, 0x01, 0x02, 0x20, 0]);
        raw.extend_from_slice(&[16, 0x24, 0x01, 1, 0, 1, 0x01, 0, 0, 0, 2, 3, 0, 0, 0, 0]);
        raw.extend_from_slice(&[6, 0x24, 0x02, 1, 4, 32]);
        raw.extend_from_slice(&[7, 0x05, 0x01, 0x05, (392u16 & 0xFF) as u8, (392u16 >> 8) as u8, 1]);
        raw.extend_from_slice(&[7, 0x05, 0x81, 0x11, 4, 0, 4]);

        let cfg = parse_uac_descriptors(&raw).expect("harus ter-parse sebagai UAC2");
        assert_eq!(cfg.uac_version, UacVersion::Uac2);
        assert_eq!(cfg.ac_interface, 0);
        assert_eq!(cfg.clock_source_id, Some(41));
        assert_eq!(cfg.feature_unit_id, Some(2));
        assert_eq!(cfg.playback_alts.len(), 3);
        assert_eq!(cfg.playback_alts[1].feedback_ep.unwrap().ep_addr, 0x81);

        // 16-bit FLAC -> pilih Alt 1 (16-bit)
        let alt16 = select_best_alt(&cfg.playback_alts, 2, 16, "auto", 44100).unwrap();
        assert_eq!(alt16.alt_setting, 1);
        assert_eq!(alt16.subslot_bytes, 2);

        // 24-bit Hi-Res FLAC -> pilih Alt 2 (24-bit packed)
        let alt24 = select_best_alt(&cfg.playback_alts, 2, 24, "auto", 96000).unwrap();
        assert_eq!(alt24.alt_setting, 2);
        assert_eq!(alt24.subslot_bytes, 3);

        // Override user I32 -> pilih Alt 3 (32-bit)
        let alt32 = select_best_alt(&cfg.playback_alts, 2, 16, "i32", 44100).unwrap();
        assert_eq!(alt32.alt_setting, 3);
        assert_eq!(alt32.subslot_bytes, 4);
    }

    #[test]
    fn parses_uac2_rate_ranges_and_picks_native_1_to_1() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&3u16.to_le_bytes());
        for rate in [44100u32, 48000, 96000] {
            buf.extend_from_slice(&rate.to_le_bytes());
            buf.extend_from_slice(&rate.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes());
        }
        let ranges = parse_uac2_sample_rate_ranges(&buf);
        assert_eq!(ranges.len(), 3);
        assert_eq!(pick_uac2_rate(&ranges, 44100), Some(44100));
        assert_eq!(pick_uac2_rate(&ranges, 96000), Some(96000));
        assert_eq!(pick_uac2_rate(&ranges, 88200), Some(96000));
    }

    #[test]
    fn packs_pcm_bit_exact_and_decodes_feedback() {
        let mut out16 = Vec::new();
        let orig_i16 = 12345i16;
        pack_pcm_samples(&[orig_i16 as f32 / 32768.0], 1.0, 2, &mut out16);
        assert_eq!(i16::from_le_bytes([out16[0], out16[1]]), orig_i16);

        let mut out24 = Vec::new();
        let orig_i24 = 0x123456i32;
        pack_pcm_samples(&[orig_i24 as f32 / 8_388_608.0], 1.0, 3, &mut out24);
        assert_eq!(out24, vec![0x56, 0x34, 0x12]);

        // HS Q16.16 feedback: 5.5125 frames/microframe = 44.1 kHz
        let raw_hs = (5.5125_f64 * 65536.0).round() as u32;
        let decoded = decode_uac_feedback(&raw_hs.to_le_bytes(), true).unwrap();
        assert!((decoded - 5.5125).abs() < 0.001);
    }

    #[test]
    fn parses_uac2_feature_unit_volume_range_and_maps_perceptual_q88() {
        // 1 subrange: min = -64 dB (-16384), max = 0 dB (0), res = 0.5 dB (128)
        let mut buf = Vec::new();
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&(-16384i16).to_le_bytes());
        buf.extend_from_slice(&(0i16).to_le_bytes());
        buf.extend_from_slice(&128u16.to_le_bytes());
        let range = parse_uac2_volume_range(&buf).unwrap();
        assert_eq!(range.min_q88, -16384);
        assert_eq!(range.max_q88, 0);
        assert_eq!(range.res_q88, 128);

        assert_eq!(volume_linear_to_uac_q88(0.0, range), -16384);
        assert_eq!(volume_linear_to_uac_q88(1.0, range), 0);
        let mid = volume_linear_to_uac_q88(0.5, range);
        assert!(mid > -16384 && mid < 0);
        assert_eq!((mid - range.min_q88).rem_euclid(128), 0);

        // Pastikan kurva software perseptual lembut di midrange (50% ~= -24 dB) dan tepat 0..1 di ujung
        assert_eq!(perceptual_software_gain(0.0), 0.0);
        assert_eq!(perceptual_software_gain(1.0), 1.0);
        let sw_mid = perceptual_software_gain(0.5);
        assert!(sw_mid > 0.05 && sw_mid < 0.08, "50% gain harus ~-24dB (~0.063), dapat {sw_mid}");
        assert!(perceptual_software_gain(0.25) < sw_mid);
        assert!(sw_mid < perceptual_software_gain(0.75));
    }

    #[test]
    fn skips_microphone_feature_unit_and_picks_headphone_feature_unit() {
        let mut raw = Vec::new();
        // AC Interface 0 (UAC2)
        raw.extend_from_slice(&[9, 0x04, 0, 0, 0, 0x01, 0x01, 0x20, 0]);
        // Clock Source ID=41
        raw.extend_from_slice(&[8, 0x24, 0x0A, 41, 0x01, 0x03, 0, 0]);
        // Mic Input Terminal ID=4 (0x0201) + Mic Feature Unit ID=5 (source=4) -- muncul LEBIH DULU!
        raw.extend_from_slice(&[17, 0x24, 0x02, 4, 0x01, 0x02, 0, 41, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
        raw.extend_from_slice(&[10, 0x24, 0x06, 5, 4, 0x0F, 0, 0, 0, 0]);
        // Playback USB Input Terminal ID=1 (0x0101) -> Mixer ID=8 -> Headphone FU ID=9 -> Headphone Out ID=3 (0x0302)
        raw.extend_from_slice(&[17, 0x24, 0x02, 1, 0x01, 0x01, 0, 41, 2, 3, 0, 0, 0, 0, 0, 0, 0]);
        raw.extend_from_slice(&[18, 0x24, 0x06, 9, 8, 0x0F, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        raw.extend_from_slice(&[12, 0x24, 0x03, 3, 0x02, 0x03, 0, 9, 41, 0, 0, 0]);
        // AS Interface 1 Alt 1: 24-bit 2ch PCM
        raw.extend_from_slice(&[9, 0x04, 1, 1, 1, 0x01, 0x02, 0x20, 0]);
        raw.extend_from_slice(&[16, 0x24, 0x01, 1, 0, 1, 0x01, 0, 0, 0, 2, 3, 0, 0, 0, 0]);
        raw.extend_from_slice(&[6, 0x24, 0x02, 1, 3, 24]);
        raw.extend_from_slice(&[7, 0x05, 0x01, 0x05, 200, 0, 1]);

        let cfg = parse_uac_descriptors(&raw).unwrap();
        assert_eq!(cfg.feature_unit_id, Some(9), "harus pilih Feature Unit Headphone (9), bukan Mic (5)!");
        let vf = cfg.volume_feature.expect("harus mendeteksi volume_feature pada FU 9");
        assert_eq!(vf.unit_id, 9);
        assert_eq!(vf.channels, vec![0]);

        // Tes dongle dengan per-channel volume L/R ([1, 2]) saja (bmaControls[0]=0x03 mute-only, [1]=[2]=0x0C volume R/W)
        let mut raw_lr = Vec::new();
        raw_lr.extend_from_slice(&[9, 0x04, 0, 0, 0, 0x01, 0x01, 0x20, 0]);
        raw_lr.extend_from_slice(&[8, 0x24, 0x0A, 41, 0x01, 0x03, 0, 0]);
        raw_lr.extend_from_slice(&[17, 0x24, 0x02, 1, 0x01, 0x01, 0, 41, 2, 3, 0, 0, 0, 0, 0, 0, 0]);
        raw_lr.extend_from_slice(&[
            18, 0x24, 0x06, 2, 1,
            0x03, 0, 0, 0, // ch 0: mute only, NO volume
            0x0C, 0, 0, 0, // ch 1 (L): volume R/W
            0x0C, 0, 0, 0, // ch 2 (R): volume R/W
            0,
        ]);
        raw_lr.extend_from_slice(&[12, 0x24, 0x03, 3, 0x02, 0x03, 0, 2, 41, 0, 0, 0]);
        raw_lr.extend_from_slice(&[9, 0x04, 1, 1, 1, 0x01, 0x02, 0x20, 0]);
        raw_lr.extend_from_slice(&[16, 0x24, 0x01, 1, 0, 1, 0x01, 0, 0, 0, 2, 3, 0, 0, 0, 0]);
        raw_lr.extend_from_slice(&[6, 0x24, 0x02, 1, 3, 24]);
        raw_lr.extend_from_slice(&[7, 0x05, 0x01, 0x05, 200, 0, 1]);
        let cfg_lr = parse_uac_descriptors(&raw_lr).unwrap();
        let vf_lr = cfg_lr.volume_feature.expect("harus mendeteksi per-channel L/R volume");
        assert_eq!(vf_lr.unit_id, 2);
        assert_eq!(vf_lr.channels, vec![1, 2]);
    }
}
