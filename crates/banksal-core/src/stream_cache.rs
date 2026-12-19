//! Cache streaming sementara berbasis chunk + prefetch HTTP Range (Fase 14).
//!
//! Mendukung:
//! - Prefetch beberapa detik ke depan (default 6 detik) dengan prioritas chunk baca.
//! - Seek maju via HTTP Range tanpa mengunduh seluruh awalan bila server mendukung 206.
//! - Seek mundur ke chunk yang sudah ter-cache tanpa request jaringan baru.
//! - Cache disk LRU dengan batas ukuran dan pembersihan per akun.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};

static PERSIST_COUNTER: AtomicU64 = AtomicU64::new(0);
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};
use reqwest::blocking::{Client, Response};
use reqwest::header::{ACCEPT_ENCODING, CONTENT_RANGE, RANGE};
use serde::{Deserialize, Serialize};
use symphonia::core::io::MediaSource;

/// Ukuran chunk dasar cache streaming (256 KiB).
pub const CHUNK_SIZE: u64 = 256 * 1024;
/// Unduhan awal untuk kebutuhan probe codec (512 KiB).
const INITIAL_FETCH_BYTES: u64 = 512 * 1024;
/// Maksimum chunk per request Range (1 MiB).
const MAX_BATCH_CHUNKS: u64 = 4;
/// Entri cache yang tidak disentuh selama 7 hari akan dibersihkan.
const MAX_CACHE_AGE_SECS: u64 = 7 * 24 * 3600;
/// Estimasi bitrate fallback bila metadata tidak tersedia (~150 KB/s).
pub const DEFAULT_BYTES_PER_SEC: u64 = 150_000;

#[derive(Debug, Default)]
pub struct StreamCacheStatus {
    pub buffered_ahead_ms: AtomicU64,
    pub from_cache: AtomicBool,
    pub range_supported: AtomicBool,
}

impl StreamCacheStatus {
    pub fn reset(&self) {
        self.buffered_ahead_ms.store(0, Ordering::Relaxed);
        self.from_cache.store(false, Ordering::Relaxed);
        self.range_supported.store(false, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone)]
pub struct StreamCacheConfig {
    pub base_dir: PathBuf,
    pub account: String,
    pub prefetch_secs: u32,
    pub max_cache_mb: u32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StreamCacheStats {
    pub entries: usize,
    pub bytes_used: u64,
    pub max_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheMeta {
    version: u32,
    total_bytes: u64,
    supports_range: Option<bool>,
    completed: bool,
    chunk_size: u64,
    chunks: BTreeSet<u64>,
    last_access: u64,
    bytes_per_sec: u64,
    url_key: String,
}

impl CacheMeta {
    fn new(url_key: String, bytes_per_sec: u64) -> Self {
        Self {
            version: 1,
            total_bytes: 0,
            supports_range: None,
            completed: false,
            chunk_size: CHUNK_SIZE,
            chunks: BTreeSet::new(),
            last_access: now_secs(),
            bytes_per_sec,
            url_key,
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Hash FNV-1a 64-bit deterministik (hex 16 karakter) untuk key cache.
fn fnv1a_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn url_cache_key(url: &str) -> String {
    let no_fragment = url.split('#').next().unwrap_or(url);
    let base = no_fragment.split('?').next().unwrap_or(no_fragment);
    fnv1a_hex(base)
}

fn account_dir(base_dir: &Path, account: &str) -> PathBuf {
    let tag = if account.trim().is_empty() { "local" } else { account.trim() };
    let safe: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let safe = if safe.trim_matches('_').is_empty() {
        "local".to_string()
    } else {
        safe
    };
    base_dir
        .join("stream-cache")
        .join(format!("{safe}-{}", &fnv1a_hex(tag)[..8]))
}

fn chunk_count(total_bytes: u64, chunk_size: u64) -> u64 {
    if total_bytes == 0 {
        0
    } else {
        (total_bytes + chunk_size - 1) / chunk_size
    }
}

fn prefetch_chunks_for(prefetch_secs: u32, bytes_per_sec: u64) -> u64 {
    let secs = prefetch_secs.clamp(2, 30) as u64;
    let bytes = bytes_per_sec.max(1).saturating_mul(secs);
    let chunks = (bytes + CHUNK_SIZE - 1) / CHUNK_SIZE;
    chunks.clamp(2, 64)
}

fn dir_chunks_bytes(meta: &CacheMeta) -> u64 {
    let total = meta.total_bytes;
    meta.chunks
        .iter()
        .map(|&c| {
            let start = c.saturating_mul(meta.chunk_size);
            let end = (c + 1).saturating_mul(meta.chunk_size);
            if total > 0 {
                end.min(total).saturating_sub(start)
            } else {
                meta.chunk_size
            }
        })
        .sum()
}

static ACTIVE_SOURCES: OnceLock<Mutex<HashMap<PathBuf, Weak<Shared>>>> = OnceLock::new();

fn active_entry_paths() -> HashSet<PathBuf> {
    let mut out = HashSet::new();
    if let Some(reg) = ACTIVE_SOURCES.get() {
        if let Ok(mut map) = reg.lock() {
            map.retain(|_, w| w.strong_count() > 0);
            for (path, weak) in map.iter() {
                if weak.strong_count() > 0 {
                    out.insert(path.clone());
                }
            }
        }
    }
    out
}

struct Shared {
    url: String,
    auth_header: Option<String>,
    entry_dir: PathBuf,
    data_path: PathBuf,
    meta_path: PathBuf,
    meta: Mutex<CacheMeta>,
    cv: Condvar,
    writer: Mutex<File>,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
    active_sources: AtomicUsize,
    read_chunk: AtomicU64,
    priority_chunk: AtomicI64,
    prefetch_chunks: AtomicU64,
    bytes_per_sec: AtomicU64,
    status: Arc<StreamCacheStatus>,
}

impl Shared {
    fn persist_meta(&self) {
        let mut meta = match self.meta.lock() {
            Ok(g) => g.clone(),
            Err(_) => return,
        };
        // Gabungkan dengan meta di disk agar penulis lama (worker yang baru berhenti)
        // tidak menghapus progres chunk yang lebih baru dan tidak merusak file.
        if let Ok(raw) = fs::read_to_string(&self.meta_path) {
            if let Ok(disk) = serde_json::from_str::<CacheMeta>(&raw) {
                if disk.url_key == meta.url_key {
                    meta.chunks.extend(disk.chunks);
                    meta.completed |= disk.completed;
                    if meta.total_bytes == 0 {
                        meta.total_bytes = disk.total_bytes;
                    }
                    if meta.supports_range.is_none() {
                        meta.supports_range = disk.supports_range;
                    }
                    meta.last_access = meta.last_access.max(disk.last_access);
                    meta.bytes_per_sec = meta.bytes_per_sec.max(disk.bytes_per_sec);
                }
            }
        }
        if let Ok(json) = serde_json::to_vec(&meta) {
            // Nama file temp unik per penulis agar dua thread/worker tidak saling
            // menimpa saat rename atomik (mencegah meta.json terpotong/rusak).
            let unique = PERSIST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let tmp = self
                .entry_dir
                .join(format!("meta.{}.{}.json.tmp", std::process::id(), unique));
            if fs::write(&tmp, json).is_ok() {
                if fs::rename(&tmp, &self.meta_path).is_err() {
                    let _ = fs::remove_file(&tmp);
                }
            }
        }
    }

    fn mark_chunks(&self, meta: &mut CacheMeta, start_byte: u64, len: u64, total: u64) {
        if len == 0 {
            return;
        }
        let chunk_size = meta.chunk_size.max(1);
        let end_written = start_byte.saturating_add(len);
        let first_chunk = start_byte / chunk_size;
        let last_chunk = (end_written.saturating_sub(1)) / chunk_size;
        for c in first_chunk..=last_chunk {
            let chunk_start = c.saturating_mul(chunk_size);
            let chunk_end = if total > 0 {
                ((c + 1).saturating_mul(chunk_size)).min(total)
            } else {
                (c + 1).saturating_mul(chunk_size)
            };
            if chunk_end > chunk_start && end_written >= chunk_end {
                meta.chunks.insert(c);
            }
        }
    }

    fn update_completed(&self, meta: &mut CacheMeta) {
        if meta.total_bytes > 0 && meta.supports_range == Some(true) {
            let need = chunk_count(meta.total_bytes, meta.chunk_size);
            if meta.chunks.len() as u64 >= need {
                meta.completed = true;
            }
        }
    }

    fn update_buffered_status(&self) {
        let bps = self.bytes_per_sec.load(Ordering::Relaxed).max(1);
        let read_chunk = self.read_chunk.load(Ordering::Relaxed);
        let meta = match self.meta.lock() {
            Ok(g) => g.clone(),
            Err(_) => return,
        };
        let total = meta.total_bytes;
        let mut chunks_ahead: u64 = 0;
        if meta.chunks.contains(&read_chunk) {
            let mut c = read_chunk;
            loop {
                if !meta.chunks.contains(&c) {
                    break;
                }
                chunks_ahead += 1;
                if total > 0 && (c + 1).saturating_mul(CHUNK_SIZE) >= total {
                    break;
                }
                if chunks_ahead > 4096 {
                    break;
                }
                c += 1;
            }
        }
        let mut bytes = chunks_ahead.saturating_mul(CHUNK_SIZE);
        if total > 0 {
            let already = read_chunk.saturating_mul(CHUNK_SIZE);
            bytes = bytes.min(total.saturating_sub(already));
        }
        let ms = bytes.saturating_mul(1000) / bps;
        self.status.buffered_ahead_ms.store(ms, Ordering::Relaxed);
    }
}

/// Sumber `MediaSource` yang membaca dari cache disk + prefetch HTTP Range.
pub struct CachedStreamSource {
    reader: File,
    pos: u64,
    shared: Arc<Shared>,
    status: Arc<StreamCacheStatus>,
}

impl CachedStreamSource {
    fn chunk_available_end(&self, meta: &CacheMeta, start_pos: u64) -> u64 {
        let chunk_size = meta.chunk_size.max(1);
        let chunk = start_pos / chunk_size;
        if !meta.chunks.contains(&chunk) {
            return start_pos;
        }
        let total = meta.total_bytes;
        let mut c = chunk;
        let mut end = 0u64;
        let mut hops = 0u64;
        loop {
            if !meta.chunks.contains(&c) {
                break;
            }
            end = if total > 0 {
                ((c + 1).saturating_mul(chunk_size)).min(total)
            } else {
                (c + 1).saturating_mul(chunk_size)
            };
            if total > 0 && end >= total {
                break;
            }
            hops += 1;
            if hops > 4096 {
                break;
            }
            c += 1;
        }
        end
    }
}

impl Read for CachedStreamSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            let chunk_size = CHUNK_SIZE;
            let current_chunk = self.pos / chunk_size;
            self.shared.read_chunk.store(current_chunk, Ordering::Relaxed);

            let mut meta = self
                .shared
                .meta
                .lock()
                .map_err(|_| io::Error::other("lock cache stream poisoned"))?;
            let total = meta.total_bytes;
            let chunk_ready = meta.chunks.contains(&current_chunk);
            if chunk_ready {
                let avail_end = self.chunk_available_end(&meta, self.pos);
                if avail_end > self.pos {
                    let n = ((avail_end - self.pos).min(buf.len() as u64)) as usize;
                    drop(meta);
                    self.status.from_cache.store(true, Ordering::Relaxed);
                    self.reader.seek(SeekFrom::Start(self.pos))?;
                    let read = self.reader.read(&mut buf[..n])?;
                    if read == 0 {
                        // Berkas terpotong/terhapus di tengah jalan.
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "cache stream terpotong",
                        ));
                    }
                    self.pos += read as u64;
                    self.shared.cv.notify_all();
                    return Ok(read);
                }
            }
            if meta.completed && (total == 0 || self.pos >= total) {
                return Ok(0);
            }
            if total > 0 && self.pos >= total {
                return Ok(0);
            }
            if let Ok(err) = self.shared.error.lock() {
                if let Some(ref msg) = *err {
                    if !chunk_ready {
                        return Err(io::Error::other(msg.clone()));
                    }
                }
            }
            if self.shared.stop.load(Ordering::SeqCst) && !chunk_ready {
                return Err(io::Error::other("cache stream dihentikan"));
            }
            self.status.from_cache.store(false, Ordering::Relaxed);
            self.shared
                .priority_chunk
                .store(current_chunk as i64, Ordering::Relaxed);
            self.shared.cv.notify_all();
            let _ = self
                .shared
                .cv
                .wait_timeout(meta, Duration::from_millis(200))
                .map_err(|_| io::Error::other("lock cache stream poisoned"))?;
        }
    }
}

impl Seek for CachedStreamSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let target = match style {
            SeekFrom::Start(p) => p,
            SeekFrom::Current(d) => (self.pos as i64 + d).max(0) as u64,
            SeekFrom::End(d) => {
                let meta = self
                    .shared
                    .meta
                    .lock()
                    .map_err(|_| io::Error::other("lock cache stream poisoned"))?;
                if meta.total_bytes == 0 {
                    return Err(io::Error::other("ukuran stream belum diketahui"));
                }
                (meta.total_bytes as i64 + d).max(0) as u64
            }
        };
        let meta = self
            .shared
            .meta
            .lock()
            .map_err(|_| io::Error::other("lock cache stream poisoned"))?;
        let total = meta.total_bytes;
        let clamped = if total > 0 { target.min(total) } else { target };
        let chunk = clamped / CHUNK_SIZE;
        drop(meta);
        self.pos = clamped;
        self.shared.read_chunk.store(chunk, Ordering::Relaxed);
        self.shared.priority_chunk.store(chunk as i64, Ordering::Relaxed);
        self.shared.cv.notify_all();
        Ok(clamped)
    }
}

impl MediaSource for CachedStreamSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.shared
            .meta
            .lock()
            .ok()
            .and_then(|m| if m.total_bytes > 0 { Some(m.total_bytes) } else { None })
    }
}

impl Drop for CachedStreamSource {
    fn drop(&mut self) {
        let remaining = self
            .shared
            .active_sources
            .fetch_sub(1, Ordering::SeqCst)
            .saturating_sub(1);
        if remaining == 0 {
            self.shared.stop.store(true, Ordering::SeqCst);
            self.shared.cv.notify_all();
            if let Some(reg) = ACTIVE_SOURCES.get() {
                if let Ok(mut map) = reg.lock() {
                    map.remove(&self.shared.entry_dir);
                }
            }
        }
    }
}

fn write_at(shared: &Shared, offset: u64, data: &[u8]) -> Result<()> {
    let mut writer = shared.writer.lock().map_err(|_| anyhow!("lock writer cache poisoned"))?;
    writer.seek(SeekFrom::Start(offset))?;
    writer.write_all(data)?;
    writer.flush()?;
    Ok(())
}

enum FetchOutcome {
    Range { bytes: Vec<u8>, total: u64 },
    Full { resp: Response, content_length: Option<u64> },
}

fn parse_total_from_content_range(resp: &Response) -> u64 {
    resp.headers()
        .get(CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit('/').next())
        .and_then(|n| n.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn apply_bearer(req: reqwest::blocking::RequestBuilder, auth: Option<&str>) -> reqwest::blocking::RequestBuilder {
    match auth.filter(|t| !t.trim().is_empty()) {
        Some(token) => req.bearer_auth(token),
        None => req,
    }
}

fn fetch_range(
    client: &Client,
    url: &str,
    auth: Option<&str>,
    start: u64,
    end_inclusive: u64,
) -> Result<FetchOutcome> {
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 0..3u64 {
        let resp_res = apply_bearer(
            client
                .get(url)
                .header(RANGE, format!("bytes={start}-{end_inclusive}"))
                .header(ACCEPT_ENCODING, "identity"),
            auth,
        )
        .send();
        match resp_res {
            Ok(mut resp) => {
                let status = resp.status();
                if status.as_u16() == 206 {
                    let total = parse_total_from_content_range(&resp);
                    let mut bytes = Vec::new();
                    match resp.read_to_end(&mut bytes) {
                        Ok(_) => return Ok(FetchOutcome::Range { bytes, total }),
                        Err(e) => last_err = Some(anyhow!(e)),
                    }
                } else if status.as_u16() == 200 {
                    let content_length = resp.content_length();
                    return Ok(FetchOutcome::Full {
                        resp,
                        content_length,
                    });
                } else if status.as_u16() == 416 {
                    let total = parse_total_from_content_range(&resp);
                    return Ok(FetchOutcome::Range {
                        bytes: Vec::new(),
                        total,
                    });
                } else if status.is_server_error() || status.as_u16() == 429 {
                    last_err = Some(anyhow!("HTTP {} saat mengambil range stream", status));
                } else {
                    return Err(anyhow!("HTTP {} saat mengambil range stream", status));
                }
            }
            Err(e) => last_err = Some(anyhow!(e)),
        }
        thread::sleep(Duration::from_millis(300 * (attempt + 1)));
    }
    Err(last_err.unwrap_or_else(|| anyhow!("gagal mengambil range stream")))
}

fn sequential_fill(shared: &Arc<Shared>, mut resp: Response) -> Result<()> {
    if let Some(len) = resp.content_length() {
        if let Ok(mut m) = shared.meta.lock() {
            if m.total_bytes == 0 {
                m.total_bytes = len;
            }
        }
    }
    let mut written: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    let mut last_persist_at = 0u64;
    let mut last_status_at = std::time::Instant::now();
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let n = match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return Err(anyhow!(e)),
        };
        write_at(shared, written, &buf[..n])?;
        written += n as u64;
        {
            let mut m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => return Err(anyhow!("lock meta cache poisoned")),
            };
            let total = m.total_bytes;
            shared.mark_chunks(&mut m, 0, written, total);
        }
        shared.cv.notify_all();
        if written.saturating_sub(last_persist_at) >= 1024 * 1024 {
            last_persist_at = written;
            shared.persist_meta();
        }
        if last_status_at.elapsed() >= Duration::from_millis(300) {
            last_status_at = std::time::Instant::now();
            shared.update_buffered_status();
        }
    }
    {
        let mut m = match shared.meta.lock() {
            Ok(g) => g,
            Err(_) => return Err(anyhow!("lock meta cache poisoned")),
        };
        if m.total_bytes == 0 {
            m.total_bytes = written;
        }
        let total = m.total_bytes;
        shared.mark_chunks(&mut m, 0, written, total);
        if written >= total {
            m.completed = true;
        }
        m.last_access = now_secs();
    }
    shared.persist_meta();
    shared.update_buffered_status();
    shared.cv.notify_all();
    Ok(())
}

fn spawn_worker(shared: Arc<Shared>, initial_seq: Option<Response>) {
    let _ = thread::Builder::new()
        .name("banksal-stream-cache".into())
        .spawn(move || {
            let res = run_worker(&shared, initial_seq);
            if let Err(err) = res {
                if let Ok(mut guard) = shared.error.lock() {
                    *guard = Some(err.to_string());
                }
            }
            shared.persist_meta();
            shared.cv.notify_all();
            shared.stop.store(true, Ordering::SeqCst);
        });
}

fn run_worker(shared: &Arc<Shared>, initial_seq: Option<Response>) -> Result<()> {
    let client = Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .context("http client cache stream")?;

    if let Some(resp) = initial_seq {
        return sequential_fill(shared, resp);
    }

    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let (supports_range, completed, priority) = {
            let m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => return Ok(()),
            };
            (
                m.supports_range,
                m.completed,
                shared.priority_chunk.swap(-1, Ordering::Relaxed),
            )
        };
        if completed {
            return Ok(());
        }

        match supports_range {
            None => {
                // Probe awal: minta 512 KiB pertama dengan Range.
                match fetch_range(&client, &shared.url, shared.auth_header.as_deref(), 0, INITIAL_FETCH_BYTES - 1)? {
                    FetchOutcome::Range { bytes, total } => {
                        if !bytes.is_empty() {
                            write_at(shared, 0, &bytes)?;
                        }
                        let mut m = match shared.meta.lock() {
                            Ok(g) => g,
                            Err(_) => return Ok(()),
                        };
                        m.supports_range = Some(true);
                        if total > 0 {
                            m.total_bytes = total;
                        }
                        let effective_total = m.total_bytes;
                        shared.mark_chunks(&mut m, 0, bytes.len() as u64, effective_total);
                        shared.update_completed(&mut m);
                        shared.status.range_supported.store(true, Ordering::Relaxed);
                        drop(m);
                        shared.persist_meta();
                        shared.update_buffered_status();
                        shared.cv.notify_all();
                    }
                    FetchOutcome::Full { resp, content_length } => {
                        {
                            let mut m = match shared.meta.lock() {
                                Ok(g) => g,
                                Err(_) => return Ok(()),
                            };
                            m.supports_range = Some(false);
                            if let Some(len) = content_length {
                                m.total_bytes = len;
                            }
                            m.chunks.clear();
                            shared.status.range_supported.store(false, Ordering::Relaxed);
                        }
                        if let Ok(mut w) = shared.writer.lock() {
                            let _ = w.set_len(0);
                            let _ = w.seek(SeekFrom::Start(0));
                        }
                        shared.persist_meta();
                        return sequential_fill(shared, resp);
                    }
                }
            }
            Some(false) => {
                // Server tidak mendukung Range: fallback unduhan sekuensial penuh.
                {
                    let mut m = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    m.chunks.clear();
                    m.completed = false;
                    shared.status.range_supported.store(false, Ordering::Relaxed);
                }
                if let Ok(mut w) = shared.writer.lock() {
                    let _ = w.set_len(0);
                    let _ = w.seek(SeekFrom::Start(0));
                }
                shared.persist_meta();
                let resp = apply_bearer(
                    client
                        .get(&shared.url)
                        .header(ACCEPT_ENCODING, "identity"),
                    shared.auth_header.as_deref(),
                )
                .send()
                .and_then(|r| r.error_for_status())
                .context("fallback unduhan sekuensial gagal")?;
                if let Some(len) = resp.content_length() {
                    if let Ok(mut m) = shared.meta.lock() {
                        m.total_bytes = len;
                    }
                }
                shared.persist_meta();
                return sequential_fill(shared, resp);
            }
            Some(true) => {
                let read_chunk = shared.read_chunk.load(Ordering::Relaxed);
                let prefetch = shared.prefetch_chunks.load(Ordering::Relaxed).max(2);
                let window_end = read_chunk.saturating_add(prefetch);
                let chosen = {
                    let mut m = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    let total = m.total_bytes;
                    let total_chunks = if total > 0 {
                        chunk_count(total, m.chunk_size)
                    } else {
                        u64::MAX
                    };
                    let mut start: Option<u64> = None;
                    if priority >= 0 {
                        let p = priority as u64;
                        if p < total_chunks && !m.chunks.contains(&p) {
                            start = Some(p);
                        }
                    }
                    if start.is_none() {
                        let mut c = read_chunk;
                        while c < window_end && m.chunks.contains(&c) {
                            c += 1;
                        }
                        if c < window_end && c < total_chunks {
                            start = Some(c);
                        }
                    }
                    match start {
                        None => None,
                        Some(start) => {
                            let limit_end = if start >= window_end {
                                start.saturating_add(MAX_BATCH_CHUNKS)
                            } else {
                                window_end.max(start + 1)
                            };
                            let mut end = start;
                            while end < start + MAX_BATCH_CHUNKS {
                                if end != start && m.chunks.contains(&end) {
                                    break;
                                }
                                if end >= limit_end || end >= total_chunks {
                                    break;
                                }
                                end += 1;
                            }
                            let start_byte = start.saturating_mul(m.chunk_size);
                            let mut end_byte = end.saturating_mul(m.chunk_size);
                            if total > 0 {
                                end_byte = end_byte.min(total);
                            }
                            if end_byte <= start_byte {
                                // Range tidak valid (mis. total sudah tercakup); tandai selesai.
                                shared.update_completed(&mut m);
                                None
                            } else {
                                Some((start_byte, end_byte - 1))
                            }
                        }
                    }
                };

                let Some((start_byte, end_inclusive)) = chosen else {
                    shared.update_buffered_status();
                    let guard = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    let _ = shared
                        .cv
                        .wait_timeout(guard, Duration::from_millis(250))
                        .map_err(|_| anyhow!("lock meta cache poisoned"))?;
                    continue;
                };

                match fetch_range(&client, &shared.url, shared.auth_header.as_deref(), start_byte, end_inclusive)? {
                    FetchOutcome::Range { bytes, total } => {
                        if !bytes.is_empty() {
                            write_at(shared, start_byte, &bytes)?;
                        }
                        let mut m = match shared.meta.lock() {
                            Ok(g) => g,
                            Err(_) => return Ok(()),
                        };
                        if total > 0 && m.total_bytes == 0 {
                            m.total_bytes = total;
                        }
                        let effective_total = if total > 0 { total } else { m.total_bytes };
                        let before = m.chunks.len();
                        shared.mark_chunks(&mut m, start_byte, bytes.len() as u64, effective_total);
                        let progressed = m.chunks.len() > before;
                        shared.update_completed(&mut m);
                        let completed_now = m.completed;
                        drop(m);
                        shared.persist_meta();
                        shared.update_buffered_status();
                        shared.cv.notify_all();
                        if bytes.is_empty() || (!progressed && !completed_now) {
                            // Hindari loop rapat bila server tidak memajukan data.
                            thread::sleep(Duration::from_millis(200));
                        }
                    }
                    FetchOutcome::Full { resp, content_length } => {
                        {
                            let mut m = match shared.meta.lock() {
                                Ok(g) => g,
                                Err(_) => return Ok(()),
                            };
                            m.supports_range = Some(false);
                            if let Some(len) = content_length {
                                m.total_bytes = len;
                            }
                            m.chunks.clear();
                            shared.status.range_supported.store(false, Ordering::Relaxed);
                        }
                        if let Ok(mut w) = shared.writer.lock() {
                            let _ = w.set_len(0);
                            let _ = w.seek(SeekFrom::Start(0));
                        }
                        shared.persist_meta();
                        return sequential_fill(shared, resp);
                    }
                }
            }
        }
    }
}

fn create_shared(
    url: &str,
    entry_dir: &Path,
    data_path: &Path,
    meta_path: &Path,
    url_key: &str,
    expected_bytes_per_sec: Option<u64>,
    config: &StreamCacheConfig,
    status: Arc<StreamCacheStatus>,
    auth_header: Option<String>,
) -> Result<Arc<Shared>> {
    let loaded = fs::read_to_string(meta_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<CacheMeta>(&raw).ok())
        .filter(|m| m.chunk_size == CHUNK_SIZE && m.url_key == url_key);
    let data_exists = data_path.is_file();
    let mut meta = match (data_exists, loaded) {
        (true, Some(m)) => m,
        _ => CacheMeta::new(url_key.to_string(), expected_bytes_per_sec.unwrap_or(DEFAULT_BYTES_PER_SEC)),
    };
    if !data_exists {
        meta.chunks.clear();
        meta.completed = false;
    }
    let bps = expected_bytes_per_sec
        .filter(|v| *v > 0)
        .or_else(|| if meta.bytes_per_sec > 0 { Some(meta.bytes_per_sec) } else { None })
        .unwrap_or(DEFAULT_BYTES_PER_SEC);
    meta.bytes_per_sec = bps;
    meta.last_access = now_secs();

    let writer = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(data_path)
        .with_context(|| format!("buka data cache {}", data_path.display()))?;

    if meta.total_bytes > 0 && meta.supports_range == Some(true) {
        let need = chunk_count(meta.total_bytes, meta.chunk_size);
        if meta.chunks.len() as u64 >= need {
            meta.completed = true;
        }
    }

    let prefetch_chunks = prefetch_chunks_for(config.prefetch_secs, bps);
    if let Some(v) = meta.supports_range {
        status.range_supported.store(v, Ordering::Relaxed);
    }

    let shared = Arc::new(Shared {
        url: url.to_string(),
        auth_header,
        entry_dir: entry_dir.to_path_buf(),
        data_path: data_path.to_path_buf(),
        meta_path: meta_path.to_path_buf(),
        meta: Mutex::new(meta),
        cv: Condvar::new(),
        writer: Mutex::new(writer),
        error: Mutex::new(None),
        stop: AtomicBool::new(false),
        active_sources: AtomicUsize::new(1),
        read_chunk: AtomicU64::new(0),
        priority_chunk: AtomicI64::new(-1),
        prefetch_chunks: AtomicU64::new(prefetch_chunks),
        bytes_per_sec: AtomicU64::new(bps),
        status,
    });

    let should_spawn = {
        let m = shared.meta.lock().map_err(|_| anyhow!("lock meta cache poisoned"))?;
        !m.completed
    };
    shared.persist_meta();
    if should_spawn {
        spawn_worker(shared.clone(), None);
    }
    Ok(shared)
}

/// Membuka sumber streaming HTTP dengan dukungan cache disk + prefetch Range.
pub fn open_cached_source(
    url: &str,
    config: &StreamCacheConfig,
    expected_bytes_per_sec: Option<u64>,
    status: Arc<StreamCacheStatus>,
) -> Result<Box<dyn MediaSource>> {
    open_cached_source_with_auth(url, config, expected_bytes_per_sec, status, None)
}

/// Varian dengan bearer token untuk URL proxy /media yang butuh autentikasi.
pub fn open_cached_source_with_auth(
    url: &str,
    config: &StreamCacheConfig,
    expected_bytes_per_sec: Option<u64>,
    status: Arc<StreamCacheStatus>,
    auth_header: Option<String>,
) -> Result<Box<dyn MediaSource>> {
    let url_key = url_cache_key(url);
    let acc_root = account_dir(&config.base_dir, &config.account);
    let entry_dir = acc_root.join(&url_key);
    fs::create_dir_all(&entry_dir)
        .with_context(|| format!("buat folder cache stream {}", entry_dir.display()))?;
    let data_path = entry_dir.join("data.bin");
    let meta_path = entry_dir.join("meta.json");

    let reg = ACTIVE_SOURCES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut shared_opt: Option<Arc<Shared>> = None;
    let mut reused = false;
    {
        let mut map = match reg.lock() {
            Ok(g) => g,
            Err(_) => return Err(anyhow!("lock registry cache poisoned")),
        };
        map.retain(|_, w| w.strong_count() > 0);
        if let Some(existing) = map.get(&entry_dir).and_then(|w| w.upgrade()) {
            let completed = existing.meta.lock().map(|m| m.completed).unwrap_or(false);
            if completed || !existing.stop.load(Ordering::SeqCst) {
                existing.active_sources.fetch_add(1, Ordering::SeqCst);
                shared_opt = Some(existing);
                reused = true;
            }
        }
        if shared_opt.is_none() {
            let created = create_shared(
                url,
                &entry_dir,
                &data_path,
                &meta_path,
                &url_key,
                expected_bytes_per_sec,
                config,
                status.clone(),
                auth_header.clone(),
            )?;
            map.insert(entry_dir.clone(), Arc::downgrade(&created));
            shared_opt = Some(created);
        }
    }
    let shared = shared_opt.expect("shared cache dibuat atau dipakai ulang");

    // Segarkan parameter prefetch (bisa berubah dari setelan) untuk sumber ini.
    let bps = shared.bytes_per_sec.load(Ordering::Relaxed);
    shared
        .prefetch_chunks
        .store(prefetch_chunks_for(config.prefetch_secs, bps), Ordering::Relaxed);

    let reader = File::open(&data_path)
        .with_context(|| format!("buka pembaca cache {}", data_path.display()))?;

    let max_bytes = (config.max_cache_mb.max(1) as u64) * 1024 * 1024;
    evict_lru(&acc_root, max_bytes, Some(&entry_dir));

    if !reused {
        // pastikan status range terisi walau cache lama sudah lengkap
        if let Ok(m) = shared.meta.lock() {
            if let Some(v) = m.supports_range {
                shared.status.range_supported.store(v, Ordering::Relaxed);
            }
        }
    }

    let source_status = shared.status.clone();
    Ok(Box::new(CachedStreamSource {
        reader,
        pos: 0,
        shared,
        status: source_status,
    }))
}

fn evict_lru(account_root: &Path, max_bytes: u64, protect: Option<&Path>) {
    let now = now_secs();
    let active = active_entry_paths();
    let mut items: Vec<(u64, u64, PathBuf)> = Vec::new();
    let mut total = 0u64;
    let rd = match fs::read_dir(account_root) {
        Ok(r) => r,
        Err(_) => return,
    };
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_dir() {
            continue;
        }
        let raw = match fs::read_to_string(path.join("meta.json")) {
            Ok(r) => r,
            Err(_) => {
                let _ = fs::remove_dir_all(&path);
                continue;
            }
        };
        let meta: CacheMeta = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(_) => {
                let _ = fs::remove_dir_all(&path);
                continue;
            }
        };
        let is_protected = protect.map(|p| p == path.as_path()).unwrap_or(false)
            || active.contains(&path);
        if !is_protected && now.saturating_sub(meta.last_access) > MAX_CACHE_AGE_SECS {
            let _ = remove_entry_path(&path);
            continue;
        }
        let bytes = dir_chunks_bytes(&meta);
        total += bytes;
        items.push((meta.last_access, bytes, path));
    }
    if total <= max_bytes {
        return;
    }
    items.sort_by_key(|(t, _, _)| *t);
    for (_, bytes, path) in items {
        if total <= max_bytes {
            break;
        }
        let is_protected = protect.map(|p| p == path.as_path()).unwrap_or(false)
            || active.contains(&path);
        if is_protected {
            continue;
        }
        if remove_entry_path(&path) {
            total = total.saturating_sub(bytes);
        }
    }
}

/// Statistik pemakaian cache streaming untuk satu akun.
pub fn cache_stats(base_dir: &Path, account: &str, max_mb: u32) -> StreamCacheStats {
    let root = account_dir(base_dir, account);
    let mut entries = 0usize;
    let mut bytes_used = 0u64;
    if let Ok(rd) = fs::read_dir(&root) {
        for ent in rd.flatten() {
            let path = ent.path();
            if !path.is_dir() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(path.join("meta.json")) {
                if let Ok(meta) = serde_json::from_str::<CacheMeta>(&raw) {
                    entries += 1;
                    bytes_used += dir_chunks_bytes(&meta);
                }
            }
        }
    }
    StreamCacheStats {
        entries,
        bytes_used,
        max_bytes: (max_mb as u64) * 1024 * 1024,
    }
}

/// Menghapus direktori entri cache dengan retry singkat; worker latar yang baru
/// berhenti bisa sempat menulis meta.json di sela penghapusan.
fn remove_entry_path(path: &Path) -> bool {
    for attempt in 0..5 {
        if !path.exists() {
            return true;
        }
        let res = if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        if res.is_ok() && !path.exists() {
            return true;
        }
        if attempt < 4 {
            thread::sleep(Duration::from_millis(25));
        }
    }
    !path.exists()
}

fn clear_entries_in(account_root: &Path, active: &HashSet<PathBuf>) {
    if let Ok(rd) = fs::read_dir(account_root) {
        for ent in rd.flatten() {
            let path = ent.path();
            if active.contains(&path) {
                continue;
            }
            let _ = remove_entry_path(&path);
        }
    }
}

/// Menghapus cache streaming (semua akun bila `account` None, atau akun tertentu).
pub fn clear_cache(base_dir: &Path, account: Option<&str>) -> Result<()> {
    let active = active_entry_paths();
    match account {
        Some(acc) => {
            let root = account_dir(base_dir, acc);
            clear_entries_in(&root, &active);
        }
        None => {
            let root = base_dir.join("stream-cache");
            if let Ok(rd) = fs::read_dir(&root) {
                for ent in rd.flatten() {
                    let account_root = ent.path();
                    if account_root.is_dir() {
                        clear_entries_in(&account_root, &active);
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("banksal-stream-cache-{name}-{nanos}"))
    }

    fn test_payload(len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        let mut state: u64 = 0x1234_5678_9ABC_DEF0;
        for _ in 0..len {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            out.push((state >> 33) as u8);
        }
        out
    }

    struct TestServer {
        url: String,
        ranges: Arc<Mutex<Vec<String>>>,
        requests: Arc<AtomicUsize>,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(self.url.trim_start_matches("http://").split('/').next().unwrap());
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn start_test_server(payload: Vec<u8>, support_range: bool) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let ranges_c = ranges.clone();
        let requests_c = requests.clone();
        let stop_c = stop.clone();
        let handle = thread::spawn(move || {
            for stream in listener.incoming() {
                if stop_c.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(mut stream) = stream else { continue };
                let mut req = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    let n = match stream.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    req.extend_from_slice(&buf[..n]);
                    if req.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&req);
                let range_hdr = text
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                    .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string());
                requests_c.fetch_add(1, Ordering::SeqCst);
                if let Some(ref r) = range_hdr {
                    ranges_c.lock().unwrap().push(r.clone());
                }
                let total = payload.len();
                if support_range {
                    if let Some(ref r) = range_hdr {
                        let spec = r.trim_start_matches("bytes=");
                        let mut parts = spec.split('-');
                        let start: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                        let end: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(total.saturating_sub(1));
                        if start >= total {
                            let head = format!(
                                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            );
                            let _ = stream.write_all(head.as_bytes());
                            continue;
                        }
                        let end = end.min(total - 1);
                        let body = &payload[start..=end];
                        let head = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n"
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&payload);
                    }
                } else {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&payload);
                }
                let _ = stream.flush();
            }
        });
        TestServer {
            url: format!("http://{addr}/stream/track-1.flac?sig=abc"),
            ranges,
            requests,
            stop,
            handle: Some(handle),
        }
    }

    fn read_n(src: &mut dyn Read, n: usize) -> Vec<u8> {
        let mut out = vec![0u8; n];
        let mut filled = 0;
        while filled < n {
            let got = src.read(&mut out[filled..]).unwrap();
            if got == 0 {
                break;
            }
            filled += got;
        }
        out.truncate(filled);
        out
    }

    #[test]
    fn range_cache_prefetch_seek_and_reuse() {
        let payload = test_payload(3 * 1024 * 1024 + 12_345);
        let server = start_test_server(payload.clone(), true);
        let base = temp_dir("range");
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-a".into(),
            prefetch_secs: 6,
            max_cache_mb: 256,
        };

        let mut src = open_cached_source(&server.url, &cfg, Some(150_000), status.clone()).unwrap();
        // Baca 1 KiB awal (menunggu probe + chunk pertama)
        let head = read_n(&mut src, 1024);
        assert_eq!(&head[..], &payload[..1024]);

        // Seek maju ekstensif: tidak boleh mengunduh seluruh awalan sampai target.
        let target = (payload.len() as u64) - 200_000;
        src.seek(SeekFrom::Start(target)).unwrap();
        let tail = read_n(&mut src, 4096);
        assert_eq!(&tail[..], &payload[target as usize..target as usize + 4096]);
        {
            let reqs = server.ranges.lock().unwrap().clone();
            // Request setelah probe awal harus mulai dekat target (bukan dari 0 lagi).
            let later: Vec<&String> = reqs.iter().skip(1).collect();
            assert!(!later.is_empty(), "harus ada request range untuk seek maju");
            let mut saw_target = false;
            for r in &later {
                let start: u64 = r
                    .trim_start_matches("bytes=")
                    .split('-')
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                if start >= target - CHUNK_SIZE * 2 {
                    saw_target = true;
                } else {
                    // Hanya prefetch awal (jendela 6 detik pertama) yang boleh berasal dari awal file.
                    assert!(start < CHUNK_SIZE * 4, "seek maju mengunduh awalan: {r}");
                }
            }
            assert!(saw_target, "seek maju harus meminta range dekat target: {later:?}");
        }

        // Seek mundur ke area yang sudah ter-cache: tidak ada request baru untuk chunk 0.
        // (Prefetch latar untuk area lain boleh saja masih berjalan, jadi yang dihitung
        // adalah request yang menyentuh awal file / chunk cached.)
        let count_chunk0_reqs = || -> usize {
            server
                .ranges
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.starts_with("bytes=0-"))
                .count()
        };
        let before_zero_reqs = count_chunk0_reqs();
        src.seek(SeekFrom::Start(0)).unwrap();
        let again = read_n(&mut src, 1024);
        assert_eq!(&again[..], &payload[..1024]);
        let after_zero_reqs = count_chunk0_reqs();
        assert_eq!(
            before_zero_reqs, after_zero_reqs,
            "seek mundur ke chunk cached memicu request baru"
        );

        // Jeda agar worker sempat menyelesaikan chunk lain lalu drop.
        drop(src);

        // Buka ulang track yang sama: chunk cached dipakai tanpa request untuk 1 KiB awal.
        let before_reopen = server.requests.load(Ordering::SeqCst);
        let mut src2 = open_cached_source(&server.url, &cfg, Some(150_000), status.clone()).unwrap();
        let head2 = read_n(&mut src2, 1024);
        assert_eq!(&head2[..], &payload[..1024]);
        // Worker boleh melanjutkan prefetch, tetapi chunk 0 tidak boleh diminta ulang.
        let reqs_after = server.ranges.lock().unwrap().clone();
        let first_chunk_reqs = reqs_after.iter().filter(|r| r.starts_with("bytes=0-")).count();
        assert_eq!(first_chunk_reqs, 1, "chunk 0 tidak boleh diunduh ulang setelah cache");
        drop(src2);
        let _ = before_reopen;

        // Statistik & pembersihan cache akun
        let stats = cache_stats(&base, "akun-a", 256);
        assert!(stats.entries >= 1);
        assert!(stats.bytes_used > 0);
        clear_cache(&base, Some("akun-a")).unwrap();
        let stats_after = cache_stats(&base, "akun-a", 256);
        assert_eq!(stats_after.entries, 0);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn non_range_server_falls_back_to_sequential_without_error() {
        let payload = test_payload(2 * 1024 * 1024 + 500);
        let server = start_test_server(payload.clone(), false);
        let base = temp_dir("norange");
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-b".into(),
            prefetch_secs: 6,
            max_cache_mb: 256,
        };
        let mut src = open_cached_source(&server.url, &cfg, Some(150_000), status.clone()).unwrap();
        let mut all = Vec::new();
        let mut buf = [0u8; 32 * 1024];
        loop {
            let n = src.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            all.extend_from_slice(&buf[..n]);
        }
        assert_eq!(all.len(), payload.len());
        assert_eq!(all, payload);
        assert!(!status.range_supported.load(Ordering::Relaxed));
        // Meta menandai supports_range=false
        let key = url_cache_key(&server.url);
        let meta_path = account_dir(&base, "akun-b").join(&key).join("meta.json");
        let raw = fs::read_to_string(meta_path).unwrap();
        let meta: CacheMeta = serde_json::from_str(&raw).unwrap();
        assert_eq!(meta.supports_range, Some(false));
        drop(src);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn eviction_respects_size_limit_and_keeps_active_entry() {
        let base = temp_dir("evict");
        let account = "akun-c";
        let root = account_dir(&base, account);
        fs::create_dir_all(&root).unwrap();

        let make_entry = |name: &str, last_access: u64, chunk_count_n: u64| {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            let mut chunks = BTreeSet::new();
            for i in 0..chunk_count_n {
                chunks.insert(i);
            }
            let meta = CacheMeta {
                version: 1,
                total_bytes: CHUNK_SIZE * chunk_count_n,
                supports_range: Some(true),
                completed: true,
                chunk_size: CHUNK_SIZE,
                chunks,
                last_access,
                bytes_per_sec: 150_000,
                url_key: name.to_string(),
            };
            fs::write(dir.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
            fs::write(dir.join("data.bin"), vec![0u8; 16]).unwrap();
            dir
        };

        let now = now_secs();
        let protect = make_entry("active", now - 300, 4); // 1 MiB, paling lama tapi dilindungi
        let old = make_entry("old", now - 200, 4); // 1 MiB
        let new = make_entry("new", now - 100, 4); // 1 MiB

        // Batas 2 MiB → harus mengevakuasi entri tertua yang tidak dilindungi (old)
        evict_lru(&root, 2 * 1024 * 1024, Some(&protect));
        assert!(!old.exists(), "entri tertua harus dieviksi");
        assert!(new.exists());
        assert!(protect.exists(), "entri aktif tidak boleh dieviksi");

        // Batas 1 MiB → evict sisanya kecuali yang dilindungi
        evict_lru(&root, CHUNK_SIZE * 4, Some(&protect));
        assert!(!new.exists());
        assert!(protect.exists());

        let stats = cache_stats(&base, account, 256);
        assert_eq!(stats.entries, 1);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prefetch_window_computation_respects_bounds() {
        assert_eq!(prefetch_chunks_for(6, 150_000), 4); // 900 KB → 4 chunk
        assert_eq!(prefetch_chunks_for(2, 10_000), 2); // minimum 2 chunk
        assert_eq!(prefetch_chunks_for(30, 3_000_000), 64); // dibatasi 64 chunk
        assert_eq!(prefetch_chunks_for(1, 150_000), 2); // clamp durasi minimum 2 detik
    }
}
