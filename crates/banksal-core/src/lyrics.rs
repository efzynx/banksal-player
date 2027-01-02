//! Pencarian lirik otomatis multi-provider untuk `banksal-core`.
//!
//! Urutan prioritas (fallback otomatis bila provider sebelumnya tidak menemukan hasil):
//! 1. **LRCLIB** (`/api/get` lalu `/api/search`) — lirik LRC tersinkron + teks polos
//! 2. **LyricsPlus / BetterLyrics** (`lyricsplus.prjktla.workers.dev` & `lyrics-api.boidu.dev`) — lirik tersinkron
//! 3. **KuGou** (`krcs.kugou.com/search` + `download`, base64 LRC) — katalog luas global & Asia
//! 4. **Lyrics.ovh** — fallback lirik teks polos bila lirik tersinkron tidak ditemukan

use std::time::Duration;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::models::{LyricLine, LyricWord};

const LYRICSPLUS_MIRRORS: &[&str] = &[
    "https://lyricsplus.prjktla.my.id",
    "https://lyricsplus.atomix.one",
    "https://lyricsplus.binimum.org",
    "https://lyricsplus.prjktla.workers.dev",
];

pub fn has_word_timing(lines: &[LyricLine]) -> bool {
    lines.iter().any(|l| !l.words.is_empty())
}

/// Memverifikasi apakah rentang waktu lirik tersinkron masuk akal terhadap durasi lagu
/// untuk mencegah lirik lagu lain / remix yang salah tampil.
pub fn lyrics_duration_plausible(lines: &[LyricLine], track_duration_ms: i64) -> bool {
    if lines.is_empty() || track_duration_ms < 20_000 {
        return true;
    }
    let last_ts = lines
        .iter()
        .map(|l| l.end_ms.unwrap_or(l.time_ms).max(l.time_ms))
        .max()
        .unwrap_or(0);
    // Tolak jika lirik melampaui durasi lagu > 18 detik (jelas versi/lagu berbeda)
    if last_ts > track_duration_ms + 18_000 {
        return false;
    }
    // Tolak jika ada banyak baris tapi seluruh lirik selesai sangat dini (< 18% durasi lagu > 90s)
    if lines.len() >= 4 && track_duration_ms > 90_000 && last_ts < (track_duration_ms / 6) {
        return false;
    }
    true
}

fn normalize_match_tokens(raw: &str) -> Vec<String> {
    clean_query_text(raw)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

fn token_overlap_ratio(expected: &[String], actual: &[String]) -> f32 {
    if expected.is_empty() || actual.is_empty() {
        return 0.0;
    }
    let exp_set: std::collections::HashSet<&str> = expected.iter().map(String::as_str).collect();
    let act_set: std::collections::HashSet<&str> = actual.iter().map(String::as_str).collect();
    let matched = exp_set.iter().filter(|e| act_set.contains(*e)).count();
    if matched == 0 {
        return 0.0;
    }
    // Symmetric Dice/F1 token overlap using exact normalized tokens:
    // mencegah "Home" cocok dengan "Homeland" atau "Home Alone".
    (2.0 * matched as f32) / (exp_set.len() + act_set.len()) as f32
}

/// Memeriksa kecocokan judul & artis secara ketat terhadap kandidat hasil pencarian provider.
fn metadata_matches_strict(
    expected_title: &str,
    expected_artist: &str,
    got_title: Option<&str>,
    got_artist: Option<&str>,
) -> bool {
    let exp_t = normalize_match_tokens(expected_title);
    let exp_a = normalize_match_tokens(expected_artist);
    if let Some(gt) = got_title.map(str::trim).filter(|s| !s.is_empty()) {
        let act_t = normalize_match_tokens(gt);
        if !exp_t.is_empty() {
            let min_title_ratio = if exp_t.len() == 1 { 0.75 } else { 0.55 };
            if token_overlap_ratio(&exp_t, &act_t) < min_title_ratio {
                return false;
            }
        }
    }
    if let Some(ga) = got_artist.map(str::trim).filter(|s| !s.is_empty()) {
        let act_a = normalize_match_tokens(ga);
        if !exp_a.is_empty() {
            let min_artist_ratio = if exp_a.len() == 1 { 0.65 } else { 0.45 };
            if token_overlap_ratio(&exp_a, &act_a) < min_artist_ratio {
                return false;
            }
        }
    }
    true
}

/// Memverifikasi apakah kandidat lirik word-synced online cocok secara tekstual dengan lirik
/// yang sudah terverifikasi (cache/server/lokal), agar upgrade word-timing tidak pernah menimpa
/// lirik yang benar dengan lagu lain yang tidak berhubungan.
pub fn lyrics_text_compatible(existing: &[LyricLine], candidate: &[LyricLine]) -> bool {
    if existing.is_empty() || candidate.is_empty() {
        return false;
    }
    let collect_tokens = |lines: &[LyricLine]| -> std::collections::HashSet<String> {
        lines
            .iter()
            .flat_map(|l| {
                l.text
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|s| s.chars().count() >= 2)
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let a = collect_tokens(existing);
    let b = collect_tokens(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let shared = a.iter().filter(|t| b.contains(*t)).count();
    let f1 = (2.0 * shared as f32) / (a.len() + b.len()) as f32;
    let containment = shared as f32 / a.len().min(b.len()) as f32;
    f1 >= 0.45 || containment >= 0.60
}

/// Merapikan urutan & rentang timestamp kata agar monoton, tidak tumpang tindih, dan bebas glitch.
fn sanitize_words(mut words: Vec<LyricWord>) -> Vec<LyricWord> {
    if words.is_empty() {
        return words;
    }
    words.sort_by_key(|w| w.start_ms);
    let mut prev_start = 0i64;
    for i in 0..words.len() {
        if words[i].start_ms < prev_start {
            words[i].start_ms = prev_start;
        }
        let next_start = words.get(i + 1).map(|n| n.start_ms);
        let min_end = words[i].start_ms + 80;
        if words[i].end_ms < min_end {
            words[i].end_ms = min_end;
        }
        if let Some(ns) = next_start {
            if ns > words[i].start_ms + 80 && words[i].end_ms > ns + 120 {
                words[i].end_ms = ns;
            }
        }
        prev_start = words[i].start_ms;
    }
    words
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct FetchedLyrics {
    pub lines: Vec<LyricLine>,
    pub text: String,
    pub source: String,
}

impl FetchedLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.text.trim().is_empty()
    }
}

/// Membersihkan judul lagu / nama artis dari akhiran metadata seperti `(Remastered 2021)`,
/// `(Deluxe Edition)`, `[Official Video]`, `(feat. ...)`, dsb. agar akurasi pencarian lirik meningkat.
pub fn clean_query_text(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // Buang bracket/kurung yang berisi penanda remaster/deluxe/feat/official/version
    for (open, close) in [('(', ')'), ('[', ']')] {
        loop {
            let Some(start) = s.find(open) else { break };
            let Some(rel_end) = s[start + 1..].find(close) else { break };
            let end = start + 1 + rel_end;
            let inner = s[start + 1..end].to_ascii_lowercase();
            let is_noise = [
                "remaster",
                "deluxe",
                "bonus",
                "explicit",
                "clean",
                "official",
                "video",
                "audio",
                "lyric",
                "feat.",
                "feat ",
                "ft.",
                "ft ",
                "version",
                "edit",
                "mono",
                "stereo",
                "live",
            ]
            .iter()
            .any(|k| inner.contains(k));
            if is_noise {
                let before = s[..start].trim_end();
                let after = s[end + 1..].trim_start();
                s = if before.is_empty() {
                    after.to_string()
                } else if after.is_empty() {
                    before.to_string()
                } else {
                    format!("{before} {after}")
                };
            } else {
                break;
            }
        }
    }
    // Potong akhiran "- Remastered ..." / "- 2019 Remaster"
    if let Some(pos) = s.find(" - ") {
        let tail = s[pos + 3..].to_ascii_lowercase();
        if tail.contains("remaster") || tail.contains("deluxe") || tail.contains("edit") || tail.contains("version") {
            s = s[..pos].trim().to_string();
        }
    }
    // Ambil artis utama saja jika dipisah koma/semicolon panjang
    s.trim().to_string()
}

pub fn primary_artist(raw: &str) -> String {
    let cleaned = clean_query_text(raw);
    for sep in [" feat. ", " ft. ", " Feat. ", " Ft. ", ";", " / "] {
        if let Some(pos) = cleaned.find(sep) {
            let head = cleaned[..pos].trim();
            if !head.is_empty() {
                return head.to_string();
            }
        }
    }
    cleaned
}

/// Membersihkan satu baris lirik dari tag word-by-word Enhanced LRC / Apple Music
/// (`<00:16.864>`, `<01:02.50>`) serta awalan vokalis (`v1:`, `v2:`, `bg:`).
pub fn clean_lyric_line_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after_lt = &rest[start + 1..];
        if let Some(rel_end) = after_lt.find('>') {
            let inside = &after_lt[..rel_end];
            if parse_lrc_timestamp(inside).is_some() {
                rest = &after_lt[rel_end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = after_lt;
    }
    out.push_str(rest);

    // Buang penanda vokalis di awal baris: "v1:", "v2:", "bg:" (case-insensitive)
    let mut trimmed = out.trim();
    if let Some(colon) = trimmed.find(':') {
        let prefix = trimmed[..colon].trim();
        let is_speaker = prefix.eq_ignore_ascii_case("bg")
            || (prefix.len() >= 2
                && (prefix.starts_with('v') || prefix.starts_with('V'))
                && prefix[1..].chars().all(|c| c.is_ascii_digit()));
        if is_speaker {
            trimmed = trimmed[colon + 1..].trim_start();
        }
    }

    // Rapikan spasi ganda tanpa merusak jarak antar kata/aksara
    let mut normalized = String::with_capacity(trimmed.len());
    let mut prev_space = false;
    for ch in trimmed.chars() {
        if ch == ' ' || ch == '\t' {
            if !prev_space {
                normalized.push(' ');
                prev_space = true;
            }
        } else {
            normalized.push(ch);
            prev_space = false;
        }
    }
    normalized.trim().to_string()
}

/// Mengekstrak daftar kata beserta timestamp dari Enhanced LRC (`<00:16.864>word<00:17.038>`).
/// Mengembalikan `(clean_text, words, optional_end_ms)`.
fn parse_enhanced_lrc_line(raw: &str, line_start_ms: i64) -> (String, Vec<LyricWord>, Option<i64>) {
    // Buang awalan vokalis di awal baris ("v1:", "v2:", "bg:") sebelum membaca tag kata
    let mut trimmed = raw.trim();
    if let Some(colon) = trimmed.find(':') {
        let prefix = trimmed[..colon].trim();
        let is_speaker = prefix.eq_ignore_ascii_case("bg")
            || (prefix.len() >= 2
                && (prefix.starts_with('v') || prefix.starts_with('V'))
                && prefix[1..].chars().all(|c| c.is_ascii_digit()));
        if is_speaker {
            trimmed = trimmed[colon + 1..].trim_start();
        }
    }

    // Kumpulkan segmen `(start_ms, text_chunk)`
    let mut runs: Vec<(i64, String)> = Vec::new();
    let mut current_start = line_start_ms;
    let mut found_tag = false;
    let mut trailing_end: Option<i64> = None;
    let mut rest = trimmed;

    while let Some(lt) = rest.find('<') {
        let before = &rest[..lt];
        if !before.is_empty() {
            runs.push((current_start, before.to_string()));
        }
        let after_lt = &rest[lt + 1..];
        if let Some(gt) = after_lt.find('>') {
            let inside = &after_lt[..gt];
            if let Some(ts) = parse_lrc_timestamp(inside) {
                found_tag = true;
                current_start = ts;
                rest = &after_lt[gt + 1..];
                if rest.trim().is_empty() {
                    trailing_end = Some(ts);
                }
                continue;
            }
        }
        // Bukan timestamp valid — pertahankan '<'
        runs.push((current_start, "<".to_string()));
        rest = after_lt;
    }
    if !rest.is_empty() {
        runs.push((current_start, rest.to_string()));
    }

    let clean = clean_lyric_line_text(raw);
    if !found_tag || runs.is_empty() {
        return (clean, Vec::new(), None);
    }

    // Konversi runs ke timed runs lalu gabungkan suku kata menjadi kata utuh berdasarkan spasi
    let mut timed: Vec<(i64, i64, String)> = Vec::with_capacity(runs.len());
    for i in 0..runs.len() {
        let (st, ref txt) = runs[i];
        let en = if i + 1 < runs.len() {
            runs[i + 1].0.max(st + 40)
        } else {
            trailing_end.unwrap_or(st + 350).max(st + 80)
        };
        timed.push((st, en, txt.clone()));
    }

    let words = merge_timed_runs(&timed);
    let end_ms = trailing_end.or_else(|| words.last().map(|w| w.end_ms));
    (clean, words, end_ms)
}

/// Merges timestamped syllable/token runs into whole words on whitespace boundaries
/// so word-level sweep animations stay smooth.
fn merge_timed_runs(runs: &[(i64, i64, String)]) -> Vec<LyricWord> {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut cur_text = String::new();
    let mut cur_start: Option<i64> = None;
    let mut cur_end: i64 = 0;

    let flush = |words: &mut Vec<LyricWord>,
                 cur_text: &mut String,
                 cur_start: &mut Option<i64>,
                 cur_end: &mut i64| {
        let trimmed = cur_text.trim();
        if !trimmed.is_empty() {
            if let Some(st) = *cur_start {
                words.push(LyricWord {
                    start_ms: st.max(0),
                    end_ms: (*cur_end).max(st + 60),
                    text: trimmed.to_string(),
                });
            }
        }
        cur_text.clear();
        *cur_start = None;
        *cur_end = 0;
    };

    for (start, end, raw_chunk) in runs {
        let starts_ws = raw_chunk.starts_with(char::is_whitespace);
        let ends_ws = raw_chunk.ends_with(char::is_whitespace);
        let piece = raw_chunk.trim();
        if starts_ws && !cur_text.is_empty() {
            flush(&mut words, &mut cur_text, &mut cur_start, &mut cur_end);
        }
        if piece.is_empty() {
            if !cur_text.is_empty() {
                flush(&mut words, &mut cur_text, &mut cur_start, &mut cur_end);
            }
            continue;
        }
        // Jika satu token memuat spasi internal (beberapa kata dalam satu tag), pecah proporsional
        if piece.contains(char::is_whitespace) {
            if !cur_text.is_empty() {
                flush(&mut words, &mut cur_text, &mut cur_start, &mut cur_end);
            }
            let parts: Vec<&str> = piece.split_whitespace().collect();
            let total_chars: usize = parts.iter().map(|p| p.chars().count()).sum::<usize>().max(1);
            let span = (*end - *start).max(80);
            let mut acc_chars = 0usize;
            for part in parts {
                let p_chars = part.chars().count().max(1);
                let w_start = *start + (span * acc_chars as i64) / total_chars as i64;
                acc_chars += p_chars;
                let w_end = (*start + (span * acc_chars as i64) / total_chars as i64).max(w_start + 50);
                words.push(LyricWord {
                    start_ms: w_start.max(0),
                    end_ms: w_end,
                    text: part.to_string(),
                });
            }
            continue;
        }
        if cur_start.is_none() {
            cur_start = Some(*start);
        }
        cur_text.push_str(piece);
        cur_end = cur_end.max(*end);
        if ends_ws {
            flush(&mut words, &mut cur_text, &mut cur_start, &mut cur_end);
        }
    }
    flush(&mut words, &mut cur_text, &mut cur_start, &mut cur_end);
    sanitize_words(words)
}

/// Membersihkan daftar baris lirik (mis. dari server atau cache) dari tag Enhanced LRC,
/// sekaligus mengekstrak timestamp kata jika tag Enhanced LRC masih ada.
pub fn clean_lyric_lines(lines: Vec<LyricLine>) -> Vec<LyricLine> {
    lines
        .into_iter()
        .filter_map(|mut l| {
            if l.words.is_empty() && l.text.contains('<') {
                let (cleaned, words, end_ms) = parse_enhanced_lrc_line(&l.text, l.time_ms);
                if cleaned.is_empty() {
                    return None;
                }
                l.text = cleaned;
                if !words.is_empty() {
                    l.words = words;
                }
                if l.end_ms.is_none() {
                    l.end_ms = end_ms;
                }
                Some(l)
            } else {
                let cleaned = clean_lyric_line_text(&l.text);
                if cleaned.is_empty() {
                    None
                } else {
                    l.text = cleaned;
                    Some(l)
                }
            }
        })
        .collect()
}

/// Membersihkan teks lirik polos per baris dari tag Enhanced LRC & awalan vokalis.
pub fn clean_plain_lyrics(raw: &str) -> String {
    raw.lines()
        .map(clean_lyric_line_text)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Parser LRC universal yang mendukung `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss]`,
/// Enhanced LRC `<mm:ss.xx>`, serta multi-timestamp dalam satu baris (`[00:12.00][01:02.50]Refrain`).
pub fn parse_lrc_text(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        if rest.is_empty() {
            continue;
        }
        let mut times: Vec<i64> = Vec::new();
        while rest.starts_with('[') {
            let Some(close) = rest.find(']') else { break };
            let tag = &rest[1..close];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                times.push(ms);
                rest = &rest[close + 1..];
            } else {
                // Tag metadata seperti [ti:...], [ar:...], [al:...]
                times.clear();
                break;
            }
        }
        if times.is_empty() {
            continue;
        }
        let first_t = times[0];
        let (lyric, words, end_ms) = parse_enhanced_lrc_line(rest, first_t);
        if lyric.is_empty() {
            continue;
        }
        for t in times {
            let shifted_words = if t == first_t {
                words.clone()
            } else {
                let delta = t - first_t;
                words
                    .iter()
                    .map(|w| LyricWord {
                        start_ms: (w.start_ms + delta).max(0),
                        end_ms: (w.end_ms + delta).max(0),
                        text: w.text.clone(),
                    })
                    .collect()
            };
            let shifted_end = end_ms.map(|e| (e + (t - first_t)).max(t));
            out.push(LyricLine {
                time_ms: t,
                text: lyric.clone(),
                words: shifted_words,
                end_ms: shifted_end,
            });
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

fn parse_lrc_timestamp(tag: &str) -> Option<i64> {
    let mut parts = tag.trim().split(':');
    let mins: i64 = parts.next()?.trim().parse().ok()?;
    let sec_part = parts.next()?.trim();
    if parts.next().is_some() {
        return None;
    }
    let (secs, frac_ms) = if let Some((s, f)) = sec_part.split_once('.') {
        let s_val: i64 = s.parse().ok()?;
        let digits: String = f.chars().take_while(|c| c.is_ascii_digit()).collect();
        let ms = match digits.len() {
            0 => 0,
            1 => digits.parse::<i64>().ok()? * 100,
            2 => digits.parse::<i64>().ok()? * 10,
            _ => digits[..3].parse::<i64>().ok()?,
        };
        (s_val, ms)
    } else {
        (sec_part.parse::<i64>().ok()?, 0)
    };
    Some(mins * 60_000 + secs * 1_000 + frac_ms)
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut i = 0;
    while i < clean.len() {
        let a = val(clean[i])?;
        let b = if i + 1 < clean.len() { val(clean[i + 1])? } else { break };
        out.push((a << 2) | (b >> 4));
        if i + 2 < clean.len() {
            let c = val(clean[i + 2])?;
            out.push((b << 4) | (c >> 2));
            if i + 3 < clean.len() {
                let d = val(clean[i + 3])?;
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Some(out)
}

/// Mencari khusus lirik dengan timing per-kata / per-suku kata (BetterLyrics TTML & LyricsPlus).
pub async fn fetch_word_synced_lyrics(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
) -> Option<FetchedLyrics> {
    let clean_title = clean_query_text(title);
    let clean_artist = primary_artist(artist);
    let clean_album = clean_query_text(album);
    if clean_title.is_empty() || clean_artist.is_empty() {
        return None;
    }

    let http = Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(6))
        .user_agent(concat!("BANKSAL-Player/", env!("CARGO_PKG_VERSION"), " (https://github.com/efzynx/banksal-player)"))
        .build()
        .ok()?;
    let dur_secs = (duration_ms.max(0) / 1000) as i64;

    if let Some(res) =
        fetch_better_lyrics(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await
    {
        if has_word_timing(&res.lines) && lyrics_duration_plausible(&res.lines, duration_ms) {
            return Some(res);
        }
    }
    if let Some(res) =
        fetch_lyrics_plus_mirrors(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await
    {
        if has_word_timing(&res.lines) && lyrics_duration_plausible(&res.lines, duration_ms) {
            return Some(res);
        }
    }
    None
}

/// Mencari lirik otomatis dengan prioritas word-synced (BetterLyrics -> LyricsPlus -> LRCLIB -> KuGou -> Lyrics.ovh).
pub async fn fetch_online_lyrics(
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
) -> Option<FetchedLyrics> {
    let clean_title = clean_query_text(title);
    let clean_artist = primary_artist(artist);
    let clean_album = clean_query_text(album);
    if clean_title.is_empty() || clean_artist.is_empty() {
        return None;
    }

    let http = Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(6))
        .user_agent(concat!("BANKSAL-Player/", env!("CARGO_PKG_VERSION"), " (https://github.com/efzynx/banksal-player)"))
        .build()
        .ok()?;

    let dur_secs = (duration_ms.max(0) / 1000) as i64;
    let mut line_fallback: Option<FetchedLyrics> = None;
    let mut plain_fallback: Option<FetchedLyrics> = None;

    // 1. BetterLyrics (Apple Music TTML word/syllable-synced)
    if let Some(res) =
        fetch_better_lyrics(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await
    {
        if lyrics_duration_plausible(&res.lines, duration_ms) {
            if has_word_timing(&res.lines) {
                return Some(res);
            }
            if line_fallback.is_none() && !res.lines.is_empty() {
                line_fallback = Some(res);
            } else if plain_fallback.is_none() && !res.text.trim().is_empty() {
                plain_fallback = Some(res);
            }
        }
    }

    // 2. LyricsPlus multi-mirror (Apple Music / Musixmatch syllable-synced)
    if let Some(res) =
        fetch_lyrics_plus_mirrors(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await
    {
        if lyrics_duration_plausible(&res.lines, duration_ms) {
            if has_word_timing(&res.lines) {
                return Some(res);
            }
            if line_fallback.is_none() && !res.lines.is_empty() {
                line_fallback = Some(res);
            } else if plain_fallback.is_none() && !res.text.trim().is_empty() {
                plain_fallback = Some(res);
            }
        }
    }

    if let Some(line_res) = line_fallback {
        return Some(line_res);
    }

    // 3. LRCLIB (line-synced exact + strictly validated fuzzy search)
    if let Some(res) = fetch_lrclib(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await {
        if !res.lines.is_empty() && lyrics_duration_plausible(&res.lines, duration_ms) {
            return Some(res);
        }
        if plain_fallback.is_none() && !res.text.trim().is_empty() {
            plain_fallback = Some(res);
        }
    }

    // 4. KuGou (strictly validated synced LRC)
    if let Some(res) = fetch_kugou(&http, &clean_title, &clean_artist, duration_ms).await {
        if !res.lines.is_empty() && lyrics_duration_plausible(&res.lines, duration_ms) {
            return Some(res);
        }
        if plain_fallback.is_none() && !res.text.trim().is_empty() {
            plain_fallback = Some(res);
        }
    }

    if plain_fallback.is_some() {
        return plain_fallback;
    }

    // 5. Lyrics.ovh (plain text fallback terakhir)
    fetch_lyrics_ovh(&http, &clean_title, &clean_artist).await
}

/// Mencari lirik dari satu provider daring tertentu yang dipilih pengguna secara manual
/// (`"lrclib"`, `"lyricsplus"`, `"betterlyrics"`, `"kugou"`, `"lyricsovh"`, atau `"auto"`).
pub async fn fetch_lyrics_from_provider(
    provider: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
) -> Option<FetchedLyrics> {
    let norm = provider.trim().to_ascii_lowercase();
    if norm.is_empty() || norm == "auto" {
        return fetch_online_lyrics(title, artist, album, duration_ms).await;
    }

    let clean_title = clean_query_text(title);
    let clean_artist = primary_artist(artist);
    let clean_album = clean_query_text(album);
    if clean_title.is_empty() || clean_artist.is_empty() {
        return None;
    }

    let http = Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(7))
        .user_agent(concat!("BANKSAL-Player/", env!("CARGO_PKG_VERSION"), " (https://github.com/efzynx/banksal-player)"))
        .build()
        .ok()?;

    let dur_secs = (duration_ms.max(0) / 1000) as i64;
    let res = match norm.as_str() {
        "lrclib" => fetch_lrclib(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await,
        "lyricsplus" => {
            fetch_lyrics_plus_mirrors(&http, &clean_title, &clean_artist, &clean_album, dur_secs)
                .await
        }
        "betterlyrics" => {
            fetch_better_lyrics(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await
        }
        "kugou" => fetch_kugou(&http, &clean_title, &clean_artist, duration_ms).await,
        "lyricsovh" | "lyrics.ovh" => fetch_lyrics_ovh(&http, &clean_title, &clean_artist).await,
        _ => fetch_online_lyrics(title, artist, album, duration_ms).await,
    };

    res.map(|mut f| {
        f.lines = clean_lyric_lines(f.lines);
        f.text = clean_plain_lyrics(&f.text);
        f
    })
    .filter(|f| !f.is_empty())
}

// ── Provider 1: LRCLIB ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct LrclibItem {
    #[serde(rename = "trackName", default)]
    track_name: Option<String>,
    #[serde(rename = "artistName", default)]
    artist_name: Option<String>,
    #[serde(rename = "syncedLyrics", default)]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics", default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
}

fn convert_lrclib_item(item: LrclibItem) -> Option<FetchedLyrics> {
    let lines = item
        .synced_lyrics
        .as_deref()
        .map(parse_lrc_text)
        .unwrap_or_default();
    let text = item.plain_lyrics.unwrap_or_default().trim().to_string();
    if lines.is_empty() && text.is_empty() {
        return None;
    }
    Some(FetchedLyrics {
        lines,
        text,
        source: "LRCLIB".to_string(),
    })
}

async fn fetch_lrclib(
    http: &Client,
    title: &str,
    artist: &str,
    album: &str,
    dur_secs: i64,
) -> Option<FetchedLyrics> {
    // 1a. Exact endpoint `/api/get`
    if let Ok(mut url) = Url::parse("https://lrclib.net/api/get") {
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("track_name", title);
            q.append_pair("artist_name", artist);
            if !album.is_empty() {
                q.append_pair("album_name", album);
            }
            if dur_secs > 0 {
                q.append_pair("duration", &dur_secs.to_string());
            }
        }
        if let Ok(resp) = http.get(url).send().await {
            if resp.status().is_success() {
                if let Ok(item) = resp.json::<LrclibItem>().await {
                    if let Some(parsed) = convert_lrclib_item(item) {
                        if !parsed.lines.is_empty() {
                            return Some(parsed);
                        }
                    }
                }
            }
        }
    }

    // 1b. Fuzzy search endpoint `/api/search`
    let mut url = Url::parse("https://lrclib.net/api/search").ok()?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("track_name", title);
        q.append_pair("artist_name", artist);
    }
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut items = resp.json::<Vec<LrclibItem>>().await.ok()?;
    if items.is_empty() {
        return None;
    }
    // Saring ketat: hanya terima kandidat yang cocok judul+artis dan selisih durasi <= 12 detik
    items.retain(|it| {
        if !metadata_matches_strict(
            title,
            artist,
            it.track_name.as_deref(),
            it.artist_name.as_deref(),
        ) {
            return false;
        }
        if dur_secs > 0 {
            if let Some(d) = it.duration {
                if (d.round() as i64 - dur_secs).abs() > 12 {
                    return false;
                }
            }
        }
        true
    });
    if items.is_empty() {
        return None;
    }
    // Prioritaskan kandidat yang memiliki syncedLyrics + selisih durasi paling dekat
    items.sort_by_key(|it| {
        let has_synced = it
            .synced_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let diff = if dur_secs > 0 {
            it.duration
                .map(|d| (d.round() as i64 - dur_secs).abs())
                .unwrap_or(999)
        } else {
            0
        };
        (if has_synced { 0 } else { 1 }, diff)
    });
    for item in items {
        if let Some(parsed) = convert_lrclib_item(item) {
            return Some(parsed);
        }
    }
    None
}

// ── Provider 2 & 3: LyricsPlus JSON & BetterLyrics TTML ─────────────────────

fn json_i64(v: Option<&serde_json::Value>) -> Option<i64> {
    let val = v?;
    val.as_i64()
        .or_else(|| val.as_f64().map(|f| f.round() as i64))
        .or_else(|| val.as_str().and_then(|s| s.parse::<i64>().ok()))
}

pub fn parse_lyrics_plus_json(raw: &str, source_name: &str) -> Option<FetchedLyrics> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let arr = val
        .get("lyrics")
        .and_then(|v| v.as_array())
        .or_else(|| val.get("lines").and_then(|v| v.as_array()))
        .or_else(|| val.as_array())?;

    let mut lines = Vec::new();
    let mut plain_parts = Vec::new();

    for entry in arr {
        let time_ms = json_i64(
            entry
                .get("time")
                .or_else(|| entry.get("startTimeMs"))
                .or_else(|| entry.get("startTime")),
        );
        let duration_ms = json_i64(entry.get("duration")).filter(|&d| d > 0);

        let mut words = Vec::new();
        if let Some(syls) = entry
            .get("syllabus")
            .or_else(|| entry.get("syllables"))
            .and_then(|v| v.as_array())
        {
            let mut runs: Vec<(i64, i64, String)> = Vec::new();
            for w in syls {
                let Some(txt) = w.get("text").and_then(|t| t.as_str()) else {
                    continue;
                };
                if let Some(st) = json_i64(w.get("time").or_else(|| w.get("startTimeMs"))) {
                    let dur = json_i64(w.get("duration")).unwrap_or(200).max(40);
                    runs.push((st, st + dur, txt.to_string()));
                }
            }
            if !runs.is_empty() {
                words = merge_timed_runs(&runs);
            }
        }

        let text = if !words.is_empty() {
            words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        } else if let Some(t) = entry
            .get("text")
            .or_else(|| entry.get("words"))
            .and_then(|v| v.as_str())
        {
            t.trim().to_string()
        } else if let Some(syls) = entry
            .get("syllabus")
            .or_else(|| entry.get("syllables"))
            .and_then(|v| v.as_array())
        {
            syls.iter()
                .filter_map(|w| w.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
                .trim()
                .to_string()
        } else {
            String::new()
        };

        if text.is_empty() {
            continue;
        }
        plain_parts.push(text.clone());
        let resolved_start = match (time_ms, words.first().map(|w| w.start_ms)) {
            (Some(s), Some(ws)) => Some(s.min(ws)),
            (Some(s), None) => Some(s),
            (None, Some(ws)) => Some(ws),
            (None, None) => None,
        };
        if let Some(ms) = resolved_start {
            let end_ms = words
                .last()
                .map(|w| w.end_ms)
                .or_else(|| duration_ms.map(|d| ms + d));
            lines.push(LyricLine {
                time_ms: ms.max(0),
                text,
                words,
                end_ms,
            });
        }
    }

    if lines.is_empty() && plain_parts.is_empty() {
        return None;
    }
    lines.sort_by_key(|l| l.time_ms);
    Some(FetchedLyrics {
        lines,
        text: plain_parts.join("\n"),
        source: source_name.to_string(),
    })
}

fn parse_ttml_clock(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(secs_str) = s.strip_suffix('s') {
        let secs: f64 = secs_str.parse().ok()?;
        return Some((secs * 1000.0).round() as i64);
    }
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        1 => {
            let secs: f64 = parts[0].parse().ok()?;
            Some((secs * 1000.0).round() as i64)
        }
        2 => {
            let m: i64 = parts[0].parse().ok()?;
            let secs: f64 = parts[1].parse().ok()?;
            Some(m * 60_000 + (secs * 1000.0).round() as i64)
        }
        3 => {
            let h: i64 = parts[0].parse().ok()?;
            let m: i64 = parts[1].parse().ok()?;
            let secs: f64 = parts[2].parse().ok()?;
            Some(h * 3_600_000 + m * 60_000 + (secs * 1000.0).round() as i64)
        }
        _ => None,
    }
}

fn extract_xml_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=");
    let pos = attrs.find(&needle)?;
    let rest = &attrs[pos + needle.len()..];
    let quote = rest.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote as char)?;
    Some(&inner[..end])
}

/// Menemukan index `</span>` yang cocok secara berimbang terhadap `<span ...>` pembuka.
fn find_matching_span_close(s: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rest = &s[i..];
            if rest.starts_with("</span") {
                if let Some(gt) = rest.find('>') {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(i);
                    }
                    i += gt + 1;
                    continue;
                }
            } else if rest.starts_with("<span")
                && rest
                    .as_bytes()
                    .get(5)
                    .map(|b| matches!(b, b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r'))
                    .unwrap_or(false)
            {
                if let Some(gt) = rest.find('>') {
                    let is_self_closing = gt > 0 && rest.as_bytes()[gt - 1] == b'/';
                    if !is_self_closing {
                        depth += 1;
                    }
                    i += gt + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    None
}

/// Mengekstrak timed runs `(start_ms, end_ms, text)` secara rekursif agar wrapper styling
/// `<span>` tanpa atribut `begin` tidak menelan child `<span>` bertimestamp di dalamnya.
fn extract_ttml_spans_recursive(fragment: &str, runs: &mut Vec<(i64, i64, String)>) {
    let mut s_cur = fragment;
    while let Some(sp_idx) = s_cur.find("<span") {
        let before_sp = &s_cur[..sp_idx];
        // Spasi antar <span> di TTML menandakan batas kata.
        if !before_sp.is_empty() && before_sp.chars().all(char::is_whitespace) {
            if let Some(last) = runs.last_mut() {
                if !last.2.ends_with(' ') {
                    last.2.push(' ');
                }
            }
        }
        let after_sp = &s_cur[sp_idx + 5..];
        let Some(sp_open_end) = after_sp.find('>') else {
            break;
        };
        let sp_attrs = &after_sp[..sp_open_end];
        let is_self_closing = sp_attrs.trim_end().ends_with('/');
        let sp_inner_start = &after_sp[sp_open_end + 1..];
        if is_self_closing {
            s_cur = sp_inner_start;
            continue;
        }
        let Some(sp_close) = find_matching_span_close(sp_inner_start) else {
            break;
        };
        let sp_inner = &sp_inner_start[..sp_close];
        let after_close = &sp_inner_start[sp_close..];
        let close_len = after_close.find('>').map(|p| p + 1).unwrap_or(7);
        s_cur = &sp_inner_start[sp_close + close_len..];

        if sp_attrs.contains("x-bg") {
            continue;
        }

        if let Some(b_ms) = extract_xml_attr(sp_attrs, "begin").and_then(parse_ttml_clock) {
            let before_len = runs.len();
            if sp_inner.contains("<span") {
                extract_ttml_spans_recursive(sp_inner, runs);
            }
            if runs.len() == before_len {
                let e_ms = extract_xml_attr(sp_attrs, "end")
                    .and_then(parse_ttml_clock)
                    .unwrap_or(b_ms + 250)
                    .max(b_ms + 40);
                let clean_inner = strip_xml_tags(sp_inner);
                let decoded = decode_xml_entities(&clean_inner);
                if !decoded.is_empty() {
                    runs.push((b_ms, e_ms, decoded));
                }
            }
        } else if sp_inner.contains("<span") {
            // Wrapper styling tanpa `begin`: telusuri child timed `<span>` di dalamnya
            extract_ttml_spans_recursive(sp_inner, runs);
        }
    }
}

fn decode_xml_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

/// Mem-parse Apple Music / BetterLyrics TTML (`<p begin="..." end="..."><span>...</span></p>`)
/// menjadi daftar `LyricLine` dengan timestamp kata akurat.
pub fn parse_ttml_lyrics(raw: &str, source_name: &str) -> Option<FetchedLyrics> {
    let mut ttml = raw.trim().to_string();
    // Unwrap bila terbungkus JSON envelope seperti `{"ttml": "..."}`
    if ttml.starts_with('{') {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&ttml) {
            for key in ["ttml", "ttmlContent", "lyrics", "content", "data"] {
                if let Some(s) = val.get(key).and_then(|v| v.as_str()) {
                    ttml = s.to_string();
                    break;
                }
            }
        }
    }
    if ttml.contains("&lt;tt") || ttml.contains("&lt;p ") {
        ttml = decode_xml_entities(&ttml);
    }
    if !ttml.contains("<p ") && !ttml.contains("<p>") {
        return None;
    }

    let mut lines = Vec::new();
    let mut plain_parts = Vec::new();
    let mut cursor = ttml.as_str();

    while let Some(p_idx) = cursor.find("<p") {
        let after_p = &cursor[p_idx + 2..];
        let Some(first_ch) = after_p.as_bytes().first().copied() else {
            break;
        };
        if first_ch != b' ' && first_ch != b'>' && first_ch != b'\n' && first_ch != b'\t' {
            cursor = after_p;
            continue;
        }
        let Some(open_end) = after_p.find('>') else {
            break;
        };
        let p_attrs = &after_p[..open_end];
        let body_start = &after_p[open_end + 1..];
        let Some(close_idx) = body_start.find("</p>") else {
            break;
        };
        let p_body = &body_start[..close_idx];
        cursor = &body_start[close_idx + 4..];

        let p_begin = extract_xml_attr(p_attrs, "begin").and_then(parse_ttml_clock);
        let p_end = extract_xml_attr(p_attrs, "end").and_then(parse_ttml_clock);

        // Ekstrak semua `<span begin="..." end="...">text</span>` termasuk yang dibungkus
        // span styling tanpa timestamp (abaikan background vocal `x-bg`).
        let mut runs: Vec<(i64, i64, String)> = Vec::new();
        extract_ttml_spans_recursive(p_body, &mut runs);

        let words = merge_timed_runs(&runs);
        let text = if !words.is_empty() {
            words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            let stripped = decode_xml_entities(&strip_xml_tags(p_body));
            clean_lyric_line_text(&stripped)
        };

        if text.is_empty() {
            continue;
        }
        plain_parts.push(text.clone());
        let line_start = match (p_begin, words.first().map(|w| w.start_ms)) {
            (Some(s), Some(ws)) => Some(s.min(ws)),
            (Some(s), None) => Some(s),
            (None, Some(ws)) => Some(ws),
            (None, None) => None,
        };
        if let Some(ms) = line_start {
            let end_ms = p_end.or_else(|| words.last().map(|w| w.end_ms));
            lines.push(LyricLine {
                time_ms: ms.max(0),
                text,
                words,
                end_ms,
            });
        }
    }

    if lines.is_empty() {
        return None;
    }
    lines.sort_by_key(|l| l.time_ms);
    Some(FetchedLyrics {
        lines,
        text: plain_parts.join("\n"),
        source: source_name.to_string(),
    })
}

fn strip_xml_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

async fn fetch_better_lyrics(
    http: &Client,
    title: &str,
    artist: &str,
    album: &str,
    dur_secs: i64,
) -> Option<FetchedLyrics> {
    let mut url = Url::parse("https://lyrics-api.boidu.dev/getLyrics").ok()?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("s", title);
        q.append_pair("a", artist);
        if dur_secs > 0 {
            q.append_pair("d", &dur_secs.to_string());
        }
        if !album.is_empty() {
            q.append_pair("al", album);
        }
    }
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    parse_ttml_lyrics(&body, "BetterLyrics")
        .or_else(|| parse_lyrics_plus_json(&body, "BetterLyrics"))
        .or_else(|| {
            let lines = parse_lrc_text(&body);
            if lines.is_empty() {
                None
            } else {
                let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                Some(FetchedLyrics {
                    lines,
                    text,
                    source: "BetterLyrics".to_string(),
                })
            }
        })
}

async fn fetch_lyrics_plus_mirrors(
    http: &Client,
    title: &str,
    artist: &str,
    album: &str,
    dur_secs: i64,
) -> Option<FetchedLyrics> {
    let mut line_fallback: Option<FetchedLyrics> = None;
    for host in LYRICSPLUS_MIRRORS {
        let endpoint = format!("{host}/v2/lyrics/get");
        if let Some(res) =
            fetch_lyrics_plus(http, &endpoint, "LyricsPlus", title, artist, album, dur_secs).await
        {
            if has_word_timing(&res.lines) {
                return Some(res);
            }
            if line_fallback.is_none() && !res.lines.is_empty() {
                line_fallback = Some(res);
            }
        }
    }
    line_fallback
}

async fn fetch_lyrics_plus(
    http: &Client,
    endpoint: &str,
    source_name: &str,
    title: &str,
    artist: &str,
    album: &str,
    dur_secs: i64,
) -> Option<FetchedLyrics> {
    let mut url = Url::parse(endpoint).ok()?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("title", title);
        q.append_pair("artist", artist);
        if !album.is_empty() {
            q.append_pair("album", album);
        }
        if dur_secs > 0 {
            q.append_pair("duration", &dur_secs.to_string());
        }
    }
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    // Validasi metadata title/artist jika disediakan oleh LyricsPlus JSON
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let meta_title = val
            .get("metadata")
            .and_then(|m| m.get("title").or_else(|| m.get("song")))
            .or_else(|| val.get("title"))
            .and_then(|v| v.as_str());
        let meta_artist = val
            .get("metadata")
            .and_then(|m| m.get("artist"))
            .or_else(|| val.get("artist"))
            .and_then(|v| v.as_str());
        if !metadata_matches_strict(title, artist, meta_title, meta_artist) {
            return None;
        }
    }
    parse_lyrics_plus_json(&body, source_name)
}

// ── Provider 4: KuGou (Synced LRC) ──────────────────────────────────────────

#[derive(Deserialize)]
struct KugouSearchResp {
    #[serde(default)]
    candidates: Vec<KugouCandidate>,
}

#[derive(Deserialize)]
struct KugouCandidate {
    #[serde(default)]
    id: String,
    #[serde(default)]
    accesskey: String,
    #[serde(default)]
    score: i32,
    #[serde(default)]
    song: String,
    #[serde(default)]
    singer: String,
    #[serde(default)]
    duration: i64,
}

#[derive(Deserialize)]
struct KugouDownloadResp {
    #[serde(default)]
    content: String,
}

pub fn decode_kugou_base64_lrc(b64: &str) -> Option<FetchedLyrics> {
    let bytes = decode_base64(b64)?;
    let raw = String::from_utf8(bytes).ok()?;
    let lines = parse_lrc_text(&raw);
    if lines.is_empty() {
        return None;
    }
    let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
    Some(FetchedLyrics {
        lines,
        text,
        source: "KuGou".to_string(),
    })
}

async fn fetch_kugou(
    http: &Client,
    title: &str,
    artist: &str,
    duration_ms: i64,
) -> Option<FetchedLyrics> {
    let mut search_url = Url::parse("https://krcs.kugou.com/search").ok()?;
    {
        let mut q = search_url.query_pairs_mut();
        q.append_pair("ver", "1");
        q.append_pair("man", "yes");
        q.append_pair("client", "mobi");
        q.append_pair("keyword", &format!("{artist} - {title}"));
        if duration_ms > 0 {
            q.append_pair("duration", &duration_ms.to_string());
        }
    }
    let resp = http.get(search_url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mut parsed = resp.json::<KugouSearchResp>().await.ok()?;
    parsed.candidates.retain(|c| {
        if c.id.is_empty() || c.accesskey.is_empty() {
            return false;
        }
        if !metadata_matches_strict(
            title,
            artist,
            if c.song.is_empty() { None } else { Some(c.song.as_str()) },
            if c.singer.is_empty() { None } else { Some(c.singer.as_str()) },
        ) {
            return false;
        }
        if duration_ms > 0 && c.duration > 0 && (c.duration - duration_ms).abs() > 12_000 {
            return false;
        }
        true
    });
    parsed.candidates.sort_by(|a, b| b.score.cmp(&a.score));
    let best = parsed.candidates.into_iter().next()?;

    let mut dl_url = Url::parse("https://krcs.kugou.com/download").ok()?;
    {
        let mut q = dl_url.query_pairs_mut();
        q.append_pair("ver", "1");
        q.append_pair("man", "yes");
        q.append_pair("client", "pc");
        q.append_pair("id", &best.id);
        q.append_pair("accesskey", &best.accesskey);
        q.append_pair("fmt", "lrc");
        q.append_pair("charset", "utf8");
    }
    let dl_resp = http.get(dl_url).send().await.ok()?;
    if !dl_resp.status().is_success() {
        return None;
    }
    let dl = dl_resp.json::<KugouDownloadResp>().await.ok()?;
    decode_kugou_base64_lrc(&dl.content)
}

// ── Provider 5: Lyrics.ovh (Plain Fallback) ─────────────────────────────────

#[derive(Deserialize)]
struct LyricsOvhResp {
    #[serde(default)]
    lyrics: String,
}

async fn fetch_lyrics_ovh(http: &Client, title: &str, artist: &str) -> Option<FetchedLyrics> {
    let mut url = Url::parse("https://api.lyrics.ovh/v1").ok()?;
    {
        let mut segs = url.path_segments_mut().ok()?;
        segs.push(artist);
        segs.push(title);
    }
    let resp = http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.json::<LyricsOvhResp>().await.ok()?;
    let text = body.lyrics.trim().to_string();
    if text.is_empty() {
        return None;
    }
    Some(FetchedLyrics {
        lines: Vec::new(),
        text,
        source: "Lyrics.ovh".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_remastered_and_feat_suffixes() {
        assert_eq!(clean_query_text("Bohemian Rhapsody (Remastered 2011)"), "Bohemian Rhapsody");
        assert_eq!(clean_query_text("Numb [Official Video]"), "Numb");
        assert_eq!(clean_query_text("Critical Acclaim - Deluxe Edition"), "Critical Acclaim");
        assert_eq!(primary_artist("Yellow Claw feat. Weird Genius"), "Yellow Claw");
    }

    #[test]
    fn parses_multi_timestamp_lrc() {
        let raw = "[ti:Test]\n[00:10.50][01:05.25]Chorus line\n[00:05.00]First line\n";
        let lines = parse_lrc_text(raw);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time_ms, 5000);
        assert_eq!(lines[0].text, "First line");
        assert_eq!(lines[1].time_ms, 10500);
        assert_eq!(lines[2].time_ms, 65250);
    }

    #[test]
    fn parses_lyrics_plus_json_format() {
        let sample = r#"{
            "lyrics": [
                {"time": 12000, "text": "Hello world"},
                {"time": 16500, "syllabus": [{"text": "Second "}, {"text": "line"}]}
            ]
        }"#;
        let parsed = parse_lyrics_plus_json(sample, "LyricsPlus").unwrap();
        assert_eq!(parsed.source, "LyricsPlus");
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].time_ms, 12000);
        assert_eq!(parsed.lines[1].text, "Second line");
    }

    #[test]
    fn decodes_kugou_base64_lrc() {
        // "[00:01.50]Halo dunia\n" in base64
        let b64 = "WzAwOjAxLjUwXUhhbG8gZHVuaWEK";
        let parsed = decode_kugou_base64_lrc(b64).unwrap();
        assert_eq!(parsed.source, "KuGou");
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].time_ms, 1500);
        assert_eq!(parsed.lines[0].text, "Halo dunia");
    }

    #[test]
    fn strips_enhanced_lrc_word_tags_and_speaker_prefixes() {
        let raw = "[00:16.864]v1: <00:16.864>꾸<00:17.038>미<00:17.355>지 <00:17.600>않아 <00:17.995>Easy <00:18.469>peasy<00:19.185>\n[00:44.938]bg: <00:44.938>Hey!<00:45.343>\n";
        let lines = parse_lrc_text(raw);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "꾸미지 않아 Easy peasy");
        assert_eq!(lines[1].text, "Hey!");
        // Pastikan timestamp per-kata juga terekstrak akurat
        assert_eq!(lines[0].words.len(), 4);
        assert_eq!(lines[0].words[0].text, "꾸미지");
        assert_eq!(lines[0].words[0].start_ms, 16864);
        assert_eq!(lines[0].words[2].text, "Easy");
        assert_eq!(lines[0].words[2].start_ms, 17995);
        assert_eq!(lines[0].words[3].text, "peasy");
        assert_eq!(lines[0].words[3].end_ms, 19185);
    }

    #[test]
    fn parses_ttml_word_synced_lyrics() {
        let sample = r#"{"ttml":"<tt><body><div><p begin=\"00:10.000\" end=\"00:13.200\"><span begin=\"00:10.000\" end=\"00:10.500\">Hel</span><span begin=\"00:10.500\" end=\"00:11.200\">lo</span> <span begin=\"00:11.500\" end=\"00:13.000\">world</span></p></div></body></tt>"}"#;
        let parsed = parse_ttml_lyrics(sample, "BetterLyrics").unwrap();
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].text, "Hello world");
        assert_eq!(parsed.lines[0].words.len(), 2);
        assert_eq!(parsed.lines[0].words[0].text, "Hello");
        assert_eq!(parsed.lines[0].words[0].start_ms, 10000);
        assert_eq!(parsed.lines[0].words[0].end_ms, 11200);
        assert_eq!(parsed.lines[0].words[1].text, "world");
        assert_eq!(parsed.lines[0].words[1].start_ms, 11500);
    }

    #[test]
    fn parses_ttml_timed_words_inside_untimed_styling_span() {
        let sample = r#"{"ttml":"<tt><body><div><p begin=\"00:05.000\" end=\"00:08.000\"><span tts:fontWeight=\"bold\"><span begin=\"00:05.000\" end=\"00:06.000\">First</span> <span begin=\"00:06.200\" end=\"00:07.800\">second</span></span></p></div></body></tt>"}"#;
        let parsed = parse_ttml_lyrics(sample, "BetterLyrics").unwrap();
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].text, "First second");
        assert_eq!(parsed.lines[0].words.len(), 2);
        assert_eq!(parsed.lines[0].words[0].text, "First");
        assert_eq!(parsed.lines[0].words[1].text, "second");
    }

    #[test]
    fn strict_metadata_matching_rejects_substring_collisions() {
        assert!(!metadata_matches_strict("Home", "Artist", Some("Homeland"), Some("Artist")));
        assert!(!metadata_matches_strict("Home", "Artist", Some("Home Alone"), Some("Artist")));
        assert!(!metadata_matches_strict("Song", "Sam", Some("Song"), Some("Samurai")));
        assert!(metadata_matches_strict("Home", "Artist", Some("Home"), Some("Artist")));
        assert!(metadata_matches_strict(
            "eternal sunshine",
            "Ariana Grande",
            Some("eternal sunshine"),
            Some("Ariana Grande")
        ));
    }

    #[test]
    fn lyrics_text_compatible_guards_unrelated_upgrades() {
        let existing = vec![
            LyricLine { time_ms: 1000, end_ms: None, text: "you're like the only thing that i see".into(), words: vec![] },
            LyricLine { time_ms: 4000, end_ms: None, text: "it's crystal clear and i want you".into(), words: vec![] },
        ];
        let same_song = vec![
            LyricLine { time_ms: 1000, end_ms: None, text: "you're like the only thing that i see".into(), words: vec![] },
            LyricLine { time_ms: 4000, end_ms: None, text: "it's crystal clear, and i want you".into(), words: vec![] },
        ];
        let different_song = vec![
            LyricLine { time_ms: 1000, end_ms: None, text: "crawling in my skin these wounds will not heal".into(), words: vec![] },
            LyricLine { time_ms: 4000, end_ms: None, text: "fear is how i fall confusing what is real".into(), words: vec![] },
        ];
        assert!(lyrics_text_compatible(&existing, &same_song));
        assert!(!lyrics_text_compatible(&existing, &different_song));
    }
}
