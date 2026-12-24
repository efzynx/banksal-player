//! Penjaga single-instance lintas platform agar membuka ulang aplikasi dari
//! launcher / app manager memfokuskan jendela yang sudah ada, bukan membuka
//! instance kedua.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const ACTIVATE_MSG: &str = "activate";

static ACTIVATE_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_activate() {
    ACTIVATE_REQUESTED.store(true, Ordering::SeqCst);
}

pub fn take_activate_request() -> bool {
    ACTIVATE_REQUESTED.swap(false, Ordering::SeqCst)
}

pub struct SingleInstanceGuard {
    _lock_file: File,
    cleanup_path: Option<PathBuf>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Some(ref p) = self.cleanup_path {
            let _ = fs::remove_file(p);
        }
    }
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn runtime_dir() -> PathBuf {
    #[cfg(unix)]
    {
        if let Some(xdg) = std::env::var_os("XDG_RUNTIME_DIR") {
            let p = PathBuf::from(xdg);
            if p.is_dir() {
                return p.join("banksal-player");
            }
        }
        let uid = unsafe { libc::geteuid() };
        std::env::temp_dir().join(format!("banksal-player-{uid}"))
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("BANKSAL");
        }
        std::env::temp_dir().join("banksal-player")
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::env::temp_dir().join("banksal-player")
    }
}

pub enum AcquireResult {
    Primary(SingleInstanceGuard),
    Secondary,
    Unavailable,
}

/// Mengambil lock instance tunggal. Hanya `AcquireResult::Secondary` yang
/// berarti instance lain sudah berjalan dan pemanggil harus keluar.
pub fn acquire() -> AcquireResult {
    let dir = runtime_dir();
    if ensure_private_dir(&dir).is_err() {
        return AcquireResult::Unavailable;
    }
    acquire_in(&dir, request_activate)
}

fn acquire_in<F>(dir: &Path, on_activate: F) -> AcquireResult
where
    F: Fn() + Send + 'static,
{
    let lock_path = dir.join("instance.lock");
    let lock_file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
    {
        Ok(f) => f,
        Err(_) => return AcquireResult::Unavailable,
    };

    match lock_file.try_lock() {
        Ok(()) => AcquireResult::Primary(start_listener(lock_file, dir, on_activate)),
        Err(TryLockError::WouldBlock) => {
            notify_existing(dir);
            AcquireResult::Secondary
        }
        Err(TryLockError::Error(_)) => AcquireResult::Unavailable,
    }
}

#[cfg(unix)]
fn start_listener<F>(lock_file: File, dir: &Path, on_activate: F) -> SingleInstanceGuard
where
    F: Fn() + Send + 'static,
{
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    let sock_path = dir.join("instance.sock");
    let _ = fs::remove_file(&sock_path);
    let listener = match UnixListener::bind(&sock_path) {
        Ok(l) => l,
        Err(_) => {
            return SingleInstanceGuard {
                _lock_file: lock_file,
                cleanup_path: None,
            };
        }
    };
    let _ = fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600));
    let _ = thread::Builder::new()
        .name("banksal-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let mut buf = [0u8; 64];
                if let Ok(n) = stream.read(&mut buf) {
                    if let Ok(msg) = std::str::from_utf8(&buf[..n]) {
                        if msg.trim() == ACTIVATE_MSG {
                            on_activate();
                        }
                    }
                }
            }
        });
    SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: Some(sock_path),
    }
}

#[cfg(unix)]
fn notify_existing(dir: &Path) {
    use std::os::unix::net::UnixStream;

    let sock_path = dir.join("instance.sock");
    for _ in 0..10 {
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
            let _ = stream.write_all(format!("{ACTIVATE_MSG}\n").as_bytes());
            let _ = stream.flush();
            return;
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(windows)]
fn start_listener<F>(lock_file: File, dir: &Path, on_activate: F) -> SingleInstanceGuard
where
    F: Fn() + Send + 'static,
{
    use std::net::TcpListener;
    use std::time::{SystemTime, UNIX_EPOCH};

    let info_path = dir.join("instance.ipc");
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => {
            return SingleInstanceGuard {
                _lock_file: lock_file,
                cleanup_path: None,
            };
        }
    };
    let port = match listener.local_addr() {
        Ok(a) => a.port(),
        Err(_) => {
            return SingleInstanceGuard {
                _lock_file: lock_file,
                cleanup_path: None,
            };
        }
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let token = format!("{:x}{:x}", std::process::id(), nanos);
    let _ = fs::write(&info_path, format!("{port}\n{token}\n"));
    let expected = format!("{token}:{ACTIVATE_MSG}");
    let _ = thread::Builder::new()
        .name("banksal-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let mut buf = [0u8; 128];
                if let Ok(n) = stream.read(&mut buf) {
                    if let Ok(msg) = std::str::from_utf8(&buf[..n]) {
                        if msg.trim() == expected {
                            on_activate();
                        }
                    }
                }
            }
        });
    SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: Some(info_path),
    }
}

#[cfg(windows)]
fn notify_existing(dir: &Path) {
    use std::net::TcpStream;

    let info_path = dir.join("instance.ipc");
    for _ in 0..10 {
        if let Ok(raw) = fs::read_to_string(&info_path) {
            let mut lines = raw.lines();
            if let (Some(port_s), Some(token)) = (lines.next(), lines.next()) {
                if let Ok(port) = port_s.trim().parse::<u16>() {
                    if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                        let msg = format!("{}:{ACTIVATE_MSG}\n", token.trim());
                        let _ = stream.write_all(msg.as_bytes());
                        let _ = stream.flush();
                        return;
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(not(any(unix, windows)))]
fn start_listener<F>(lock_file: File, _dir: &Path, _on_activate: F) -> SingleInstanceGuard
where
    F: Fn() + Send + 'static,
{
    SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: None,
    }
}

#[cfg(not(any(unix, windows)))]
fn notify_existing(_dir: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn second_instance_is_blocked_and_signals_first() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("banksal-single-inst-test-{nanos}"));
        ensure_private_dir(&dir).unwrap();

        let activated = Arc::new(AtomicBool::new(false));
        let flag = activated.clone();
        let first = acquire_in(&dir, move || {
            flag.store(true, Ordering::SeqCst);
        });
        assert!(
            matches!(first, AcquireResult::Primary(_)),
            "instance pertama harus memperoleh lock"
        );

        let second = acquire_in(&dir, || {});
        assert!(
            matches!(second, AcquireResult::Secondary),
            "instance kedua harus ditolak"
        );

        let mut woke = false;
        for _ in 0..20 {
            if activated.load(Ordering::SeqCst) {
                woke = true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert!(woke, "instance kedua harus memicu sinyal aktivasi ke instance pertama");

        drop(first);
        let third = acquire_in(&dir, || {});
        assert!(
            matches!(third, AcquireResult::Primary(_)),
            "setelah instance pertama keluar, lock harus tersedia lagi"
        );
        drop(third);
        let _ = fs::remove_dir_all(&dir);
    }
}
