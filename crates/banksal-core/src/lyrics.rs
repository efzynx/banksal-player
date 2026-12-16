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

use crate::models::LyricLine;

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

/// Membersihkan daftar baris lirik (mis. dari server atau cache) dari tag Enhanced LRC.
pub fn clean_lyric_lines(lines: Vec<LyricLine>) -> Vec<LyricLine> {
    lines
        .into_iter()
        .filter_map(|mut l| {
            let cleaned = clean_lyric_line_text(&l.text);
            if cleaned.is_empty() {
                None
            } else {
                l.text = cleaned;
                Some(l)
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
/// serta multi-timestamp dalam satu baris (`[00:12.00][01:02.50]Refrain`).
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
        let lyric = clean_lyric_line_text(rest);
        if times.is_empty() || lyric.is_empty() {
            continue;
        }
        for t in times {
            out.push(LyricLine {
                time_ms: t,
                text: lyric.clone(),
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

/// Mencari lirik otomatis dari beberapa provider daring secara berurutan (LRCLIB -> LyricsPlus -> BetterLyrics -> KuGou -> Lyrics.ovh).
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
        .user_agent("BANKSAL-Player/0.2.0 (https://github.com/efzynx/banksal-player)")
        .build()
        .ok()?;

    let dur_secs = (duration_ms.max(0) / 1000) as i64;
    let mut plain_fallback: Option<FetchedLyrics> = None;

    // 1. LRCLIB (exact + search)
    if let Some(res) = fetch_lrclib(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await {
        if !res.lines.is_empty() {
            return Some(res);
        }
        if plain_fallback.is_none() && !res.text.trim().is_empty() {
            plain_fallback = Some(res);
        }
    }

    // 2. LyricsPlus (synced Apple Music / Musixmatch JSON)
    if let Some(res) = fetch_lyrics_plus(
        &http,
        "https://lyricsplus.prjktla.workers.dev/v2/lyrics/get",
        "LyricsPlus",
        &clean_title,
        &clean_artist,
        &clean_album,
        dur_secs,
    )
    .await
    {
        if !res.lines.is_empty() {
            return Some(res);
        }
        if plain_fallback.is_none() && !res.text.trim().is_empty() {
            plain_fallback = Some(res);
        }
    }

    // 3. BetterLyrics / Boidu API mirror
    if let Some(res) = fetch_lyrics_plus(
        &http,
        "https://lyrics-api.boidu.dev/getLyrics",
        "BetterLyrics",
        &clean_title,
        &clean_artist,
        &clean_album,
        dur_secs,
    )
    .await
    {
        if !res.lines.is_empty() {
            return Some(res);
        }
        if plain_fallback.is_none() && !res.text.trim().is_empty() {
            plain_fallback = Some(res);
        }
    }

    // 4. KuGou (synced LRC)
    if let Some(res) = fetch_kugou(&http, &clean_title, &clean_artist, duration_ms).await {
        if !res.lines.is_empty() {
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
        .user_agent("BANKSAL-Player/0.2.0 (https://github.com/efzynx/banksal-player)")
        .build()
        .ok()?;

    let dur_secs = (duration_ms.max(0) / 1000) as i64;
    let res = match norm.as_str() {
        "lrclib" => fetch_lrclib(&http, &clean_title, &clean_artist, &clean_album, dur_secs).await,
        "lyricsplus" => {
            fetch_lyrics_plus(
                &http,
                "https://lyricsplus.prjktla.workers.dev/v2/lyrics/get",
                "LyricsPlus",
                &clean_title,
                &clean_artist,
                &clean_album,
                dur_secs,
            )
            .await
        }
        "betterlyrics" => {
            fetch_lyrics_plus(
                &http,
                "https://lyrics-api.boidu.dev/getLyrics",
                "BetterLyrics",
                &clean_title,
                &clean_artist,
                &clean_album,
                dur_secs,
            )
            .await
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

// ── Provider 2 & 3: LyricsPlus / BetterLyrics JSON ──────────────────────────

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
        let time_ms = entry
            .get("time")
            .or_else(|| entry.get("startTimeMs"))
            .or_else(|| entry.get("startTime"))
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_f64().map(|f| f.round() as i64))
                    .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            });

        let text = if let Some(t) = entry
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
        if let Some(ms) = time_ms {
            lines.push(LyricLine {
                time_ms: ms.max(0),
                text,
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
    parsed.candidates.sort_by(|a, b| b.score.cmp(&a.score));
    let best = parsed
        .candidates
        .into_iter()
        .find(|c| !c.id.is_empty() && !c.accesskey.is_empty())?;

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
    }
}
