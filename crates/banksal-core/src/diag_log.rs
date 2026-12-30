//! Rolling diagnostic playback log for troubleshooting streaming stalls,
//! Range latency, cache waits, and PCM audio underruns without recording secrets.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;

/// Maximum size of the active log file before rotating to `.1` (2 MiB).
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const LOG_FILE_NAME: &str = "playback.log";
const ROTATED_LOG_FILE_NAME: &str = "playback.log.1";

struct LogSink {
    dir: PathBuf,
    path: PathBuf,
    file: Option<File>,
    written: u64,
}

static LOG_SINK: OnceLock<Mutex<LogSink>> = OnceLock::new();

/// Initializes the rolling log in the OS standard application data directory
/// (`~/.local/share/banksal-player/logs/playback.log` on Linux).
pub fn init_default() -> Option<PathBuf> {
    let base = ProjectDirs::from("id", "banksal", "banksal-player")
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".banksal-player"));
    init_in_dir(&base.join("logs"))
}

/// Initializes the rolling log inside `<dir>/playback.log`.
/// Calling this again after initialization is a no-op and returns the existing path.
pub fn init_in_dir(dir: &Path) -> Option<PathBuf> {
    if let Some(existing) = LOG_SINK.get() {
        return existing.lock().ok().map(|s| s.path.clone());
    }
    if fs::create_dir_all(dir).is_err() {
        return None;
    }
    let path = dir.join(LOG_FILE_NAME);
    let initial_len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let file = OpenOptions::new().create(true).append(true).open(&path).ok()?;
    let sink = LogSink {
        dir: dir.to_path_buf(),
        path: path.clone(),
        file: Some(file),
        written: initial_len,
    };
    let _ = LOG_SINK.set(Mutex::new(sink));
    let actual = LOG_SINK
        .get()
        .and_then(|m| m.lock().ok().map(|s| s.path.clone()))
        .unwrap_or(path);
    record(
        "session",
        "start",
        &format!(
            "client={} os={} arch={}",
            crate::client::default_client_source(),
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    );
    Some(actual)
}

/// Returns the active diagnostic log path if initialized.
pub fn log_file_path() -> Option<PathBuf> {
    LOG_SINK
        .get()
        .and_then(|m| m.lock().ok().map(|s| s.path.clone()))
}

/// Extracts only the safe host and route classification from a stream URL.
/// Strips userinfo, query parameters (tokens, signatures, X-Amz-*), and fragments.
pub fn sanitize_url_for_log(raw: &str) -> (String, &'static str) {
    let trimmed = raw.trim();
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return ("unknown".to_string(), "http");
    };
    let host = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .unwrap_or_else(|| "unknown".to_string());
    let path = parsed.path();

    let (mut has_tid, mut has_key, mut has_sig, mut has_amz_sig) = (false, false, false, false);
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "tid" if !v.is_empty() => has_tid = true,
            "key" if !v.is_empty() => has_key = true,
            "sig" if !v.is_empty() => has_sig = true,
            "X-Amz-Signature" if !v.is_empty() => has_amz_sig = true,
            _ => {}
        }
    }

    let route = if has_tid && has_key && has_sig {
        "worker"
    } else if host.contains("r2.cloudflarestorage.com") || has_amz_sig {
        "r2_presigned"
    } else if path.contains("/api/v1/library/tracks/") && path.ends_with("/media") {
        "server_media"
    } else if path.contains("/rest/stream") {
        "subsonic"
    } else {
        "http"
    };
    (host, route)
}

/// Appends one sanitized diagnostic event line to the rolling log file.
/// Never panics and is a fast no-op when logging has not been initialized.
pub fn record(category: &str, event: &str, detail: &str) {
    let Some(lock) = LOG_SINK.get() else {
        return;
    };
    let Ok(mut sink) = lock.lock() else {
        return;
    };
    let line = format_log_line(category, event, detail);
    let _ = write_line_with_rotation(&mut sink, line.as_bytes(), MAX_LOG_BYTES);
}

fn write_line_with_rotation(sink: &mut LogSink, bytes: &[u8], max_bytes: u64) -> std::io::Result<()> {
    if sink.written.saturating_add(bytes.len() as u64) > max_bytes {
        sink.file = None;
        let rotated = sink.dir.join(ROTATED_LOG_FILE_NAME);
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(&sink.path, &rotated);
        sink.file = Some(
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&sink.path)?,
        );
        sink.written = 0;
    }
    if sink.file.is_none() {
        sink.file = Some(OpenOptions::new().create(true).append(true).open(&sink.path)?);
    }
    if let Some(ref mut f) = sink.file {
        f.write_all(bytes)?;
        f.flush()?;
        sink.written = sink.written.saturating_add(bytes.len() as u64);
    }
    Ok(())
}

fn format_log_line(category: &str, event: &str, detail: &str) -> String {
    let ts = format_utc_now();
    let scrubbed = scrub_urls_in_text(detail);
    let clean_detail: String = scrubbed
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    if clean_detail.is_empty() {
        format!("{ts} [{category}] {event}\n")
    } else {
        format!("{ts} [{category}] {event} {clean_detail}\n")
    }
}

/// Removes userinfo, query strings, and fragments from any `http://` or `https://`
/// URLs embedded in free-form diagnostic text (such as wrapped error messages).
pub fn scrub_urls_in_text(input: &str) -> String {
    if !input.contains("http://") && !input.contains("https://") {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_next_url(rest) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let end = after
            .find(|c: char| {
                c.is_whitespace() || matches!(c, ')' | ']' | '}' | '"' | '\'' | '<' | '>' | ',')
            })
            .unwrap_or(after.len());
        let raw_url = &after[..end];
        if let Ok(parsed) = reqwest::Url::parse(raw_url) {
            out.push_str(parsed.scheme());
            out.push_str("://");
            if let Some(host) = parsed.host_str() {
                out.push_str(host);
            }
            if let Some(port) = parsed.port() {
                out.push(':');
                out.push_str(&port.to_string());
            }
            out.push_str(parsed.path());
        } else {
            let cut = raw_url.find(['?', '#']).unwrap_or(raw_url.len());
            out.push_str(&raw_url[..cut]);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn find_next_url(s: &str) -> Option<usize> {
    match (s.find("https://"), s.find("http://")) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn format_utc_now() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

/// Howard Hinnant's civil-from-days algorithm (UTC Gregorian date from Unix days).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_log_dir(tag: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "banksal-diag-log-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sanitize_url_strips_tokens_and_classifies_routes() {
        let (host, route) = sanitize_url_for_log(
            "https://stream.banksal.my.id/stream?tid=abc&key=Music/a.flac&sig=SECRET123&max=4194304",
        );
        assert_eq!(host, "stream.banksal.my.id");
        assert_eq!(route, "worker");

        let (host, route) = sanitize_url_for_log(
            "https://acct123.r2.cloudflarestorage.com/bucket/track.flac?X-Amz-Signature=TOPSECRET&X-Amz-Credential=KEY",
        );
        assert_eq!(host, "acct123.r2.cloudflarestorage.com");
        assert_eq!(route, "r2_presigned");

        let (host, route) = sanitize_url_for_log(
            "https://user:pass@api.banksal.my.id/api/v1/library/tracks/tr-1/media?proxy=1&token=SECRET",
        );
        assert_eq!(host, "api.banksal.my.id");
        assert_eq!(route, "server_media");
        assert!(!host.contains("pass"));
        assert!(!host.contains("SECRET"));
    }

    #[test]
    fn rotation_caps_file_size_and_preserves_previous_generation() {
        let dir = temp_log_dir("rotate");
        let path = dir.join(LOG_FILE_NAME);
        let mut sink = LogSink {
            dir: dir.clone(),
            path: path.clone(),
            file: Some(OpenOptions::new().create(true).append(true).open(&path).unwrap()),
            written: 0,
        };

        let line1 = b"2026-12-30T16:00:00.000Z [stream] first-entry-aaaa\n";
        let line2 = b"2026-12-30T16:00:01.000Z [stream] second-entry-bbb\n";
        write_line_with_rotation(&mut sink, line1, 64).unwrap();
        write_line_with_rotation(&mut sink, line2, 64).unwrap();

        let current = fs::read_to_string(&path).unwrap();
        let rotated = fs::read_to_string(dir.join(ROTATED_LOG_FILE_NAME)).unwrap();
        assert!(current.contains("second-entry-bbb"));
        assert!(rotated.contains("first-entry-aaaa"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn civil_date_matches_known_epochs() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
    }

    #[test]
    fn format_log_line_scrubs_secrets_from_reqwest_errors() {
        let cli = reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_millis(200))
            .build()
            .unwrap();
        let err = cli
            .get("http://user:pass@127.0.0.1:1/stream?tid=1&sig=TOPSECRET&X-Amz-Signature=AMZSECRET")
            .send()
            .unwrap_err();
        let line = format_log_line("stream", "range_retry", &format!("err={err}"));
        assert!(!line.contains("TOPSECRET"), "log leaked sig query: {line}");
        assert!(!line.contains("AMZSECRET"), "log leaked X-Amz-Signature: {line}");
        assert!(!line.contains("pass@"), "log leaked userinfo: {line}");
        assert!(line.contains("http://127.0.0.1:1/stream"), "safe host/path should remain: {line}");
    }
}
