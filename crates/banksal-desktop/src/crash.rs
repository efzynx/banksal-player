use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static CRASH_ENABLED: AtomicBool = AtomicBool::new(false);

fn crash_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("banksal-player").join("data"));
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .map(|p| p.join("banksal-player"));
    base.unwrap_or_else(|| PathBuf::from(".banksal-player"))
        .join("crash")
}

fn flag_path() -> PathBuf {
    crash_dir().join("enabled.flag")
}

fn report_path() -> PathBuf {
    crash_dir().join("last_crash.txt")
}

pub fn is_enabled() -> bool {
    let on = fs::read_to_string(flag_path())
        .map(|s| s.trim() == "1" || s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    CRASH_ENABLED.store(on, Ordering::Relaxed);
    on
}

pub fn set_enabled(enabled: bool) -> std::io::Result<()> {
    let dir = crash_dir();
    fs::create_dir_all(&dir)?;
    fs::write(flag_path(), if enabled { "1" } else { "0" })?;
    CRASH_ENABLED.store(enabled, Ordering::Relaxed);
    Ok(())
}

pub fn read_last_crash() -> Option<String> {
    let raw = fs::read_to_string(report_path()).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn clear() -> std::io::Result<()> {
    match fs::remove_file(report_path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn install_panic_hook() {
    let _ = is_enabled();
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if CRASH_ENABLED.load(Ordering::Relaxed) {
            let dir = crash_dir();
            if fs::create_dir_all(&dir).is_ok() {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let thread = std::thread::current()
                    .name()
                    .unwrap_or("unnamed")
                    .to_string();
                let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = info.payload().downcast_ref::<String>() {
                    s.clone()
                } else {
                    "panic".to_string()
                };
                let loc = info
                    .location()
                    .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                    .unwrap_or_else(|| "unknown".to_string());
                let bt = std::backtrace::Backtrace::force_capture();
                let mut body = format!(
                    "Timestamp (epoch): {ts}\nVersion: {}\nThread: {thread}\nLocation: {loc}\nMessage: {payload}\n\n{bt}",
                    env!("CARGO_PKG_VERSION")
                );
                const MAX_LEN: usize = 64 * 1024;
                if body.len() > MAX_LEN {
                    let mut end = MAX_LEN;
                    while end > 0 && !body.is_char_boundary(end) {
                        end -= 1;
                    }
                    body.truncate(end);
                    body.push_str("\n...[truncated]");
                }
                let _ = fs::write(report_path(), body);
            }
        }
        prev(info);
    }));
}
