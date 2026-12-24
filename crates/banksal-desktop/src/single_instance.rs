//! Penjaga single-instance lintas platform agar membuka ulang aplikasi dari
//! launcher / app manager memfokuskan jendela yang sudah ada, bukan membuka
//! instance kedua.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const ACTIVATE_MSG: &str = "activate";
const MAX_LOCK_ATTEMPTS: usize = 5;
const UNIX_MAX_MSG_LEN: usize = 64;
#[cfg(any(windows, test))]
const WIN_MAX_MSG_LEN: usize = 128;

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

#[cfg(unix)]
fn verify_private_dir_metadata(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;

    let meta = fs::symlink_metadata(dir)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "runtime dir is not a real directory",
        ));
    }
    let euid = unsafe { libc::geteuid() };
    if meta.uid() != euid {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "runtime dir owned by another user",
        ));
    }
    if meta.mode() & 0o777 != 0o700 {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        let recheck = fs::symlink_metadata(dir)?;
        if recheck.file_type().is_symlink()
            || !recheck.is_dir()
            || recheck.uid() != euid
            || recheck.mode() & 0o777 != 0o700
        {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "runtime dir permissions could not be secured",
            ));
        }
    }
    Ok(())
}

fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        match fs::symlink_metadata(dir) {
            Ok(_) => verify_private_dir_metadata(dir),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                match fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(dir)
                {
                    Ok(()) => verify_private_dir_metadata(dir),
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                        verify_private_dir_metadata(dir)
                    }
                    Err(e) => Err(e),
                }
            }
            Err(err) => Err(err),
        }
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(dir)
    }
}

fn open_lock_file(lock_path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(lock_path)?;
        let meta = file.metadata()?;
        let euid = unsafe { libc::geteuid() };
        if !meta.is_file() || meta.uid() != euid {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "lock file is not a regular file owned by current user",
            ));
        }
        Ok(file)
    }
    #[cfg(not(unix))]
    {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)
    }
}

fn read_activation_line<R: Read>(reader: R, max_len: usize) -> Option<String> {
    let mut buf = Vec::new();
    let n = BufReader::new(reader.take((max_len + 1) as u64))
        .read_until(b'\n', &mut buf)
        .ok()?;
    if n == 0 || buf.len() > max_len || !buf.ends_with(b"\n") {
        return None;
    }
    let text = std::str::from_utf8(&buf).ok()?;
    let trimmed = text.strip_suffix('\n')?;
    Some(trimmed.strip_suffix('\r').unwrap_or(trimmed).to_string())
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
    let lock_file = match open_lock_file(&lock_path) {
        Ok(f) => f,
        Err(_) => return AcquireResult::Unavailable,
    };

    for attempt in 0..MAX_LOCK_ATTEMPTS {
        match lock_file.try_lock() {
            Ok(()) => {
                return match start_listener(lock_file, dir, on_activate) {
                    Ok(guard) => AcquireResult::Primary(guard),
                    Err(_) => AcquireResult::Unavailable,
                };
            }
            Err(TryLockError::WouldBlock) => {
                if notify_existing(dir) {
                    return AcquireResult::Secondary;
                }
                if attempt + 1 < MAX_LOCK_ATTEMPTS {
                    thread::sleep(Duration::from_millis(20));
                }
            }
            Err(TryLockError::Error(_)) => return AcquireResult::Unavailable,
        }
    }
    AcquireResult::Unavailable
}

#[cfg(unix)]
fn start_listener<F>(lock_file: File, dir: &Path, on_activate: F) -> io::Result<SingleInstanceGuard>
where
    F: Fn() + Send + 'static,
{
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    let sock_path = dir.join("instance.sock");
    let _ = fs::remove_file(&sock_path);
    let listener = UnixListener::bind(&sock_path)?;
    if let Err(err) = fs::set_permissions(&sock_path, fs::Permissions::from_mode(0o600)) {
        drop(listener);
        let _ = fs::remove_file(&sock_path);
        return Err(err);
    }
    if let Err(err) = thread::Builder::new()
        .name("banksal-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                if let Some(msg) = read_activation_line(stream, UNIX_MAX_MSG_LEN) {
                    if msg == ACTIVATE_MSG {
                        on_activate();
                    }
                }
            }
        })
    {
        let _ = fs::remove_file(&sock_path);
        return Err(err);
    }
    Ok(SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: Some(sock_path),
    })
}

#[cfg(unix)]
fn notify_existing(dir: &Path) -> bool {
    use std::os::unix::net::UnixStream;

    let sock_path = dir.join("instance.sock");
    for _ in 0..10 {
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
            let msg = format!("{ACTIVATE_MSG}\n");
            if stream.write_all(msg.as_bytes()).is_ok() && stream.flush().is_ok() {
                return true;
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
    false
}

#[cfg(windows)]
fn start_listener<F>(lock_file: File, dir: &Path, on_activate: F) -> io::Result<SingleInstanceGuard>
where
    F: Fn() + Send + 'static,
{
    use std::net::TcpListener;
    use std::time::{SystemTime, UNIX_EPOCH};

    let info_path = dir.join("instance.ipc");
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let token = format!("{:x}{:x}", std::process::id(), nanos);
    fs::write(&info_path, format!("{port}\n{token}\n"))?;
    let expected = format!("{token}:{ACTIVATE_MSG}");
    if let Err(err) = thread::Builder::new()
        .name("banksal-single-instance".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                if let Some(msg) = read_activation_line(stream, WIN_MAX_MSG_LEN) {
                    if msg == expected {
                        on_activate();
                    }
                }
            }
        })
    {
        let _ = fs::remove_file(&info_path);
        return Err(err);
    }
    Ok(SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: Some(info_path),
    })
}

#[cfg(windows)]
fn notify_existing(dir: &Path) -> bool {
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
                        if stream.write_all(msg.as_bytes()).is_ok() && stream.flush().is_ok() {
                            return true;
                        }
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
    false
}

#[cfg(not(any(unix, windows)))]
fn start_listener<F>(
    lock_file: File,
    _dir: &Path,
    _on_activate: F,
) -> io::Result<SingleInstanceGuard>
where
    F: Fn() + Send + 'static,
{
    Ok(SingleInstanceGuard {
        _lock_file: lock_file,
        cleanup_path: None,
    })
}

#[cfg(not(any(unix, windows)))]
fn notify_existing(_dir: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("banksal-single-inst-{label}-{nanos}"))
    }

    struct ByteByByteReader<'a> {
        data: &'a [u8],
        pos: usize,
    }

    impl<'a> Read for ByteByByteReader<'a> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.data[self.pos];
            self.pos += 1;
            Ok(1)
        }
    }

    #[test]
    fn second_instance_is_blocked_and_signals_first() {
        let dir = unique_test_dir("signal");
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

    #[test]
    fn read_activation_line_handles_fragmented_and_oversized_input() {
        let fragmented = ByteByByteReader {
            data: b"activate\n",
            pos: 0,
        };
        assert_eq!(
            read_activation_line(fragmented, UNIX_MAX_MSG_LEN).as_deref(),
            Some("activate")
        );

        let crlf = ByteByByteReader {
            data: b"tok:activate\r\n",
            pos: 0,
        };
        assert_eq!(
            read_activation_line(crlf, WIN_MAX_MSG_LEN).as_deref(),
            Some("tok:activate")
        );

        // Tanpa newline harus ditolak.
        let truncated = ByteByByteReader {
            data: b"activate",
            pos: 0,
        };
        assert_eq!(read_activation_line(truncated, UNIX_MAX_MSG_LEN), None);

        // Melebihi batas maksimum tanpa newline harus ditolak.
        let oversized = vec![b'a'; UNIX_MAX_MSG_LEN + 5];
        assert_eq!(read_activation_line(&oversized[..], UNIX_MAX_MSG_LEN), None);
    }

    #[test]
    fn exiting_primary_without_endpoint_allows_retry_to_acquire_lock() {
        let dir = unique_test_dir("retry");
        ensure_private_dir(&dir).unwrap();
        let lock_path = dir.join("instance.lock");
        let holder = open_lock_file(&lock_path).unwrap();
        holder.try_lock().unwrap();

        let releaser = thread::spawn(move || {
            thread::sleep(Duration::from_millis(120));
            drop(holder);
        });

        let result = acquire_in(&dir, || {});
        releaser.join().unwrap();
        assert!(
            matches!(result, AcquireResult::Primary(_)),
            "ketika primary lama keluar tanpa endpoint IPC, retry harus mengambil lock"
        );
        drop(result);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn unix_rejects_symlink_runtime_dir() {
        let base = unique_test_dir("symlink");
        let target = base.join("real");
        let link = base.join("link");
        fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let err = ensure_private_dir(&link).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        let _ = fs::remove_dir_all(&base);
    }
}
