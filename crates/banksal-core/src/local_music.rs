//! Pemindai musik lokal murni Rust berbasis `symphonia` (FLAC, WAV, MP3, M4A/ALAC, AAC, OGG/Opus).
//!
//! Mendukung:
//! - Mode **Otomatis** (memindai direktori musik standar perangkat / SD Card) atau **Folder Pilihan**.
//! - Filter durasi minimum (default `< 45 detik` diabaikan agar rekaman singkat/nada dering tidak masuk).
//! - Ekstraksi cover album tertanam ke cache `LocalStore` & pembacaan lirik `.lrc` / tag `LYRICS`.

use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};

use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTagKey};
use symphonia::core::probe::Hint;

use crate::cache::LocalStore;
use crate::models::{LyricLine, PlayerTrack};

const SUPPORTED_EXTS: &[&str] = &["flac", "wav", "mp3", "m4a", "aac", "ogg", "opus", "alac"];

const IGNORED_DIR_NAMES: &[&str] = &[
    "android",
    "ringtones",
    "notifications",
    "alarms",
    "podcasts",
    "whatsapp voice notes",
    "whatsapp audio",
    "call",
    "sound_recorder",
    "dcim",
    "pictures",
    "movies",
    "lost+found",
];

/// Mengembalikan daftar folder musik standar sesuai platform untuk mode pindai **Otomatis**.
pub fn default_auto_music_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(target_os = "android")]
    {
        for p in [
            "/storage/emulated/0/Music",
            "/storage/emulated/0/Download",
            "/storage/emulated/0/Downloads",
            "/storage/emulated/0/FLAC",
            "/storage/emulated/0/Audio",
            "/storage/emulated/0/Documents",
        ] {
            let pb = PathBuf::from(p);
            if pb.is_dir() {
                dirs.push(pb);
            }
        }
        // Tambahkan SD Card eksternal bila terpasang (`/storage/<UUID>/Music` atau root SD)
        if let Ok(entries) = std::fs::read_dir("/storage") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.eq_ignore_ascii_case("emulated") || name.eq_ignore_ascii_case("self") || name.starts_with('.') {
                    continue;
                }
                let root = entry.path();
                if root.is_dir() {
                    let sub_music = root.join("Music");
                    if sub_music.is_dir() {
                        dirs.push(sub_music);
                    } else {
                        dirs.push(root);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(ud) = directories::UserDirs::new() {
            if let Some(audio) = ud.audio_dir() {
                if audio.is_dir() {
                    dirs.push(audio.to_path_buf());
                }
            }
        }
    }
    dirs
}

/// Mem-parse string daftar folder kustom (dipisahkan baris baru, koma, atau titik koma).
pub fn parse_custom_folders(raw: &str) -> Vec<PathBuf> {
    raw.split(['\n', ';', ','])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Memindai file musik lokal dari folder yang diberikan.
/// Jika `min_duration_secs > 0`, file dengan durasi terdeteksi di bawah batas tersebut dilewati.
/// Secara default melewati subfolder `Music/banksal/` agar tidak ganda dengan daftar Offline.
pub fn scan_local_music(
    roots: &[PathBuf],
    min_duration_secs: u32,
    store: Option<&LocalStore>,
) -> Vec<PlayerTrack> {
    scan_local_music_with_options(roots, min_duration_secs, true, store)
}

/// Memindai file musik lokal dengan opsi eksplisit pengecualian subfolder `Music/banksal/`.
pub fn scan_local_music_with_options(
    roots: &[PathBuf],
    min_duration_secs: u32,
    skip_banksal_offline: bool,
    store: Option<&LocalStore>,
) -> Vec<PlayerTrack> {
    let mut files = Vec::new();
    let mut seen_paths = HashSet::new();
    for root in roots {
        if root.is_dir() {
            collect_audio_files(root, 0, skip_banksal_offline, &mut seen_paths, &mut files);
        }
    }

    let min_ms = (min_duration_secs as i64) * 1000;
    let mut tracks = Vec::with_capacity(files.len());
    for path in files {
        if let Some(track) = probe_local_track(&path, store) {
            if min_ms > 0 && track.duration_ms > 0 && track.duration_ms < min_ms {
                continue;
            }
            tracks.push(track);
        }
    }

    tracks.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
            .then_with(|| a.track_no.cmp(&b.track_no))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    tracks
}

fn collect_audio_files(
    dir: &Path,
    depth: usize,
    skip_banksal_offline: bool,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > 8 || out.len() >= 2500 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let parent_is_music = dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.eq_ignore_ascii_case("music"))
        .unwrap_or(false);
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            let lower = name.to_ascii_lowercase();
            if IGNORED_DIR_NAMES.iter().any(|&ig| ig == lower) {
                continue;
            }
            if skip_banksal_offline && lower == "banksal" && parent_is_music {
                continue;
            }
            collect_audio_files(&path, depth + 1, skip_banksal_offline, seen, out);
        } else if ft.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if SUPPORTED_EXTS.contains(&ext.as_str()) && seen.insert(path.clone()) {
                out.push(path);
            }
        }
    }
}

fn probe_local_track(path: &Path, store: Option<&LocalStore>) -> Option<PlayerTrack> {
    let meta_fs = std::fs::metadata(path).ok()?;
    let size_bytes = meta_fs.len() as i64;
    if size_bytes < 4096 {
        return None;
    }

    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "flac".to_string());
    hint.with_extension(&ext);

    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;

    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();
    let mut album_artist = String::new();
    let mut track_no = 0i32;
    let mut year = 0i32;
    let mut has_lyrics = false;
    let mut cover_bytes: Option<Vec<u8>> = None;
    let mut rg_info = crate::models::ReplayGainInfo::default();

    let mut consume_meta = |rev: &symphonia::core::meta::MetadataRevision| {
        crate::audio::extract_replay_gain_from_rev(rev, &mut rg_info);
        for tag in rev.tags() {
            let val = tag.value.to_string();
            let v = val.trim();
            if v.is_empty() {
                continue;
            }
            match tag.std_key {
                Some(StandardTagKey::TrackTitle) if title.is_empty() => title = v.to_string(),
                Some(StandardTagKey::Artist) if artist.is_empty() => artist = v.to_string(),
                Some(StandardTagKey::Album) if album.is_empty() => album = v.to_string(),
                Some(StandardTagKey::AlbumArtist) if album_artist.is_empty() => {
                    album_artist = v.to_string()
                }
                Some(StandardTagKey::TrackNumber) if track_no == 0 => {
                    track_no = v
                        .split('/')
                        .next()
                        .and_then(|n| n.trim().parse::<i32>().ok())
                        .unwrap_or(0);
                }
                Some(StandardTagKey::Date) if year == 0 => {
                    year = v.chars().take(4).collect::<String>().parse::<i32>().unwrap_or(0);
                }
                Some(StandardTagKey::Lyrics) => has_lyrics = true,
                _ => {
                    let k = tag.key.to_ascii_uppercase();
                    if k.contains("LYRIC") || k == "USLT" {
                        has_lyrics = true;
                    }
                }
            }
        }
        if cover_bytes.is_none() {
            if let Some(vis) = rev.visuals().first() {
                if !vis.data.is_empty() {
                    cover_bytes = Some(vis.data.to_vec());
                }
            }
        }
    };

    if let Some(meta) = probed.metadata.get() {
        if let Some(rev) = meta.current() {
            consume_meta(rev);
        }
    }
    if let Some(rev) = probed.format.metadata().current() {
        consume_meta(rev);
    }

    let track_info = probed.format.default_track()?;
    let cp = &track_info.codec_params;
    let sample_rate = cp.sample_rate.unwrap_or(44_100) as i32;
    let bit_depth = cp.bits_per_sample.unwrap_or(16) as i32;
    let channels = cp.channels.map(|c| c.count() as i32).unwrap_or(2);
    let duration_ms = match (cp.n_frames, cp.sample_rate) {
        (Some(frames), Some(sr)) if sr > 0 => ((frames as u128 * 1000) / sr as u128) as i64,
        _ => 0,
    };

    if title.is_empty() {
        title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Track")
            .to_string();
    }
    if artist.is_empty() {
        artist = if !album_artist.is_empty() {
            album_artist.clone()
        } else {
            "Artis Lokal".to_string()
        };
    }
    if album.is_empty() {
        album = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "Musik Lokal".to_string());
    }

    if !has_lyrics && path.with_extension("lrc").is_file() {
        has_lyrics = true;
    }

    let mut cover_hash = String::new();
    if let (Some(bytes), Some(st)) = (cover_bytes.as_deref(), store) {
        let h = format!("local_{:016x}", fnv1a64(bytes));
        let _ = st.read_or_write_cover(&h, Some(bytes));
        cover_hash = h;
    }

    let bitrate = if duration_ms > 0 {
        ((size_bytes as i128 * 8 * 1000) / duration_ms as i128) as i64
    } else {
        0
    };

    let detected_codec = {
        use symphonia::core::codecs::{
            CODEC_TYPE_AAC, CODEC_TYPE_ALAC, CODEC_TYPE_FLAC, CODEC_TYPE_MP3,
            CODEC_TYPE_PCM_ALAW, CODEC_TYPE_PCM_F32BE, CODEC_TYPE_PCM_F32LE,
            CODEC_TYPE_PCM_F64BE, CODEC_TYPE_PCM_F64LE, CODEC_TYPE_PCM_MULAW,
            CODEC_TYPE_PCM_S16BE, CODEC_TYPE_PCM_S16LE, CODEC_TYPE_PCM_S24BE,
            CODEC_TYPE_PCM_S24LE, CODEC_TYPE_PCM_S32BE, CODEC_TYPE_PCM_S32LE,
            CODEC_TYPE_PCM_U8, CODEC_TYPE_VORBIS,
        };
        match cp.codec {
            CODEC_TYPE_FLAC => "flac".to_string(),
            CODEC_TYPE_ALAC => "alac".to_string(),
            CODEC_TYPE_AAC => "aac".to_string(),
            CODEC_TYPE_MP3 => "mp3".to_string(),
            CODEC_TYPE_VORBIS => "ogg".to_string(),
            CODEC_TYPE_PCM_S16LE
            | CODEC_TYPE_PCM_S16BE
            | CODEC_TYPE_PCM_S24LE
            | CODEC_TYPE_PCM_S24BE
            | CODEC_TYPE_PCM_S32LE
            | CODEC_TYPE_PCM_S32BE
            | CODEC_TYPE_PCM_U8
            | CODEC_TYPE_PCM_F32LE
            | CODEC_TYPE_PCM_F32BE
            | CODEC_TYPE_PCM_F64LE
            | CODEC_TYPE_PCM_F64BE
            | CODEC_TYPE_PCM_ALAW
            | CODEC_TYPE_PCM_MULAW => {
                if matches!(ext.as_str(), "aiff" | "aif") {
                    ext.clone()
                } else {
                    "wav".to_string()
                }
            }
            _ => ext.clone(),
        }
    };
    let is_lossless_file = matches!(
        detected_codec.as_str(),
        "flac" | "alac" | "wav" | "aiff" | "aif" | "dsd" | "dsf" | "dff" | "pcm"
    );

    Some(PlayerTrack {
        id: format!("local::{}", path.to_string_lossy()),
        title,
        artist,
        album,
        album_artist,
        track_no,
        disc_no: 1,
        year,
        duration_ms,
        duration: duration_ms / 1000,
        codec: detected_codec,
        container: ext,
        quality: if is_lossless_file && (bit_depth > 16 || sample_rate > 48_000) {
            "hi-res".to_string()
        } else if is_lossless_file {
            "lossless".to_string()
        } else {
            "standard".to_string()
        },
        sample_rate,
        bit_depth,
        channels,
        bitrate,
        size_bytes,
        cover_hash,
        scope: "local".to_string(),
        has_lyrics,
        replay_gain_track_db: rg_info.track_gain_db,
        replay_gain_album_db: rg_info.album_gain_db,
        ..Default::default()
    })
}

/// Membaca lirik untuk file lokal: prioritas sidecar `.lrc`, fallback ke tag `LYRICS` tertanam.
pub fn read_local_track_lyrics(path: &Path) -> Option<(Vec<LyricLine>, String)> {
    let lrc_path = path.with_extension("lrc");
    if let Ok(raw) = std::fs::read_to_string(&lrc_path) {
        let parsed = parse_lrc_text(&raw);
        if !parsed.is_empty() {
            return Some((parsed, String::new()));
        }
        if !raw.trim().is_empty() {
            return Some((Vec::new(), raw.trim().to_string()));
        }
    }

    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(&ext.to_ascii_lowercase());
    }
    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;

    let mut raw_lyrics = String::new();
    let mut check_rev = |rev: &symphonia::core::meta::MetadataRevision| {
        for tag in rev.tags() {
            let is_lyr = matches!(tag.std_key, Some(StandardTagKey::Lyrics))
                || tag.key.to_ascii_uppercase().contains("LYRIC")
                || tag.key.eq_ignore_ascii_case("USLT");
            if is_lyr && raw_lyrics.is_empty() {
                raw_lyrics = tag.value.to_string();
            }
        }
    };
    if let Some(meta) = probed.metadata.get() {
        if let Some(rev) = meta.current() {
            check_rev(rev);
        }
    }
    if let Some(rev) = probed.format.metadata().current() {
        check_rev(rev);
    }

    if raw_lyrics.trim().is_empty() {
        return None;
    }
    let synced = parse_lrc_text(&raw_lyrics);
    if !synced.is_empty() {
        Some((synced, String::new()))
    } else {
        Some((Vec::new(), raw_lyrics.trim().to_string()))
    }
}

/// Mem-parse format LRC `[mm:ss.xx] teks lirik` (termasuk Enhanced LRC `<mm:ss.xx>`) menjadi daftar `LyricLine` terurut.
pub fn parse_lrc_text(raw: &str) -> Vec<LyricLine> {
    crate::lyrics::parse_lrc_text(raw)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_test_wav(path: &Path, duration_secs: u32) {
        let sr = 8000u32;
        let channels = 1u16;
        let bits = 16u16;
        let total_samples = sr * duration_secs;
        let data_bytes = total_samples * 2;
        let mut f = File::create(path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&channels.to_le_bytes()).unwrap();
        f.write_all(&sr.to_le_bytes()).unwrap();
        f.write_all(&(sr * 2).to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&bits.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();
        f.write_all(&vec![0u8; data_bytes as usize]).unwrap();
    }

    #[test]
    fn scans_local_music_and_filters_under_45_seconds() {
        let dir = std::env::temp_dir().join("banksal_local_scan_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        write_test_wav(&dir.join("short_clip.wav"), 12);
        write_test_wav(&dir.join("full_song.wav"), 50);

        let filtered = scan_local_music(&[dir.clone()], 45, None);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "full_song");
        assert_eq!(filtered[0].scope, "local");

        let all = scan_local_music(&[dir.clone()], 0, None);
        assert_eq!(all.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_custom_folders_and_lrc_timestamps() {
        let folders = parse_custom_folders("/storage/emulated/0/Music, /storage/emulated/0/FLAC\n/sdcard/Audio");
        assert_eq!(folders.len(), 3);

        let lrc = parse_lrc_text("[00:12.50] Baris pertama\n[01:05.25] Baris kedua");
        assert_eq!(lrc.len(), 2);
        assert_eq!(lrc[0].time_ms, 12_500);
        assert_eq!(lrc[1].time_ms, 65_250);
    }

    #[test]
    fn skips_music_banksal_subfolder_by_default() {
        let root = std::env::temp_dir().join("banksal_anti_dup_test").join("Music");
        let banksal_sub = root.join("banksal");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        std::fs::create_dir_all(&banksal_sub).unwrap();

        write_test_wav(&root.join("my_local.wav"), 50);
        write_test_wav(&banksal_sub.join("offline_copy.wav"), 50);

        let skipped = scan_local_music_with_options(&[root.clone()], 0, true, None);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].title, "my_local");

        let included = scan_local_music_with_options(&[root.clone()], 0, false, None);
        assert_eq!(included.len(), 2);

        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
