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
/// Unduhan awal untuk kebutuhan probe codec + cover art FLAC/ALAC (1 MiB, dialirkan per chunk).
const INITIAL_FETCH_BYTES: u64 = 1024 * 1024;
/// Maksimum chunk per request Range untuk URL Worker yang mengiklankan batas `max` (4 MiB).
const MAX_BATCH_CHUNKS: u64 = 16;
/// Batas default per request Range untuk stream non-Worker pada seek (1 MiB).
const DEFAULT_BATCH_CHUNKS: u64 = 4;
/// Interval minimum persist metadata ke disk saat streaming aktif.
const META_PERSIST_INTERVAL: Duration = Duration::from_secs(2);
const META_PERSIST_CHUNK_BATCH: usize = 8;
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
    let mut identity_parts: Vec<String> = Vec::new();
    if let Ok(parsed) = reqwest::Url::parse(no_fragment) {
        for (k, v) in parsed.query_pairs() {
            // Keep stable track/object identity params while ignoring rotating signatures (exp, sig, X-Amz-*).
            if matches!(k.as_ref(), "tid" | "key" | "id") && !v.is_empty() {
                let escaped = v.replace('\\', "\\\\").replace('\n', "\\n");
                identity_parts.push(format!("{k}={escaped}"));
            }
        }
    }
    if identity_parts.is_empty() {
        return fnv1a_hex(base);
    }
    identity_parts.sort();
    let mut canonical = String::from(base);
    for part in identity_parts {
        canonical.push('\n');
        canonical.push_str(&part);
    }
    fnv1a_hex(&canonical)
}

fn url_worker_max_chunks(url: &str) -> Option<u64> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let (mut has_tid, mut has_key, mut has_sig) = (false, false, false);
    let mut max_bytes: Option<u64> = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "tid" if !v.is_empty() => has_tid = true,
            "key" if !v.is_empty() => has_key = true,
            "sig" if !v.is_empty() => has_sig = true,
            "max" => max_bytes = v.parse::<u64>().ok(),
            _ => {}
        }
    }
    if !(has_tid && has_key && has_sig) {
        return None;
    }
    let bytes = max_bytes?;
    if bytes < CHUNK_SIZE {
        return None;
    }
    Some((bytes / CHUNK_SIZE).clamp(1, MAX_BATCH_CHUNKS))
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
    chunks.clamp(2, 96)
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

static EVICT_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static ACTIVE_SOURCES: OnceLock<Mutex<HashMap<PathBuf, Weak<Shared>>>> = OnceLock::new();
static INACTIVE_BYTES: OnceLock<Mutex<HashMap<PathBuf, u64>>> = OnceLock::new();
static STREAM_HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

fn stream_http_client() -> Result<&'static Client> {
    if let Some(cli) = STREAM_HTTP_CLIENT.get() {
        return Ok(cli);
    }
    let cli = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(8)
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_keepalive(Duration::from_secs(30))
        .user_agent(crate::client::default_user_agent())
        .build()
        .context("http client cache stream")?;
    let _ = STREAM_HTTP_CLIENT.set(cli);
    Ok(STREAM_HTTP_CLIENT.get().expect("stream http client initialized"))
}

fn evict_mutex() -> &'static Mutex<()> {
    EVICT_LOCK.get_or_init(|| Mutex::new(()))
}

fn inactive_bytes_map() -> &'static Mutex<HashMap<PathBuf, u64>> {
    INACTIVE_BYTES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn active_sources_snapshot() -> Vec<(PathBuf, Arc<Shared>)> {
    let Some(reg) = ACTIVE_SOURCES.get() else {
        return Vec::new();
    };
    let Ok(mut map) = reg.lock() else {
        return Vec::new();
    };
    map.retain(|_, w| w.strong_count() > 0);
    map.iter()
        .filter_map(|(path, weak)| weak.upgrade().map(|sh| (path.clone(), sh)))
        .collect()
}

fn active_entry_paths() -> HashSet<PathBuf> {
    active_sources_snapshot()
        .into_iter()
        .filter(|(_, sh)| {
            sh.active_sources.load(Ordering::SeqCst) > 0
                || sh.worker_running.load(Ordering::SeqCst)
        })
        .map(|(path, _)| path)
        .collect()
}

fn remove_active_if_same(entry_dir: &Path, shared: &Arc<Shared>) {
    if let Some(reg) = ACTIVE_SOURCES.get() {
        if let Ok(mut map) = reg.lock() {
            let same = map
                .get(entry_dir)
                .and_then(|w| w.upgrade())
                .map(|cur| Arc::ptr_eq(&cur, shared))
                .unwrap_or(false);
            if same {
                map.remove(entry_dir);
            }
        }
    }
}

struct Shared {
    url: String,
    auth_header: Option<String>,
    acc_root: PathBuf,
    entry_dir: PathBuf,
    meta_path: PathBuf,
    meta: Mutex<CacheMeta>,
    cv: Condvar,
    writer: Mutex<File>,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
    worker_running: AtomicBool,
    active_sources: AtomicUsize,
    read_pos: AtomicU64,
    read_chunk: AtomicU64,
    priority_chunk: AtomicI64,
    prefetch_chunks: AtomicU64,
    bytes_per_sec: AtomicU64,
    max_cache_bytes: AtomicU64,
    live_bytes: AtomicU64,
    reserved_bytes: AtomicU64,
    uncommitted_bytes: AtomicU64,
    partial_chunks: Mutex<HashMap<u64, u64>>,
    status: Arc<StreamCacheStatus>,
}

struct ReserveGuard<'a> {
    shared: &'a Shared,
    bytes: u64,
    fits: bool,
    free_bytes_before: u64,
}

impl Drop for ReserveGuard<'_> {
    fn drop(&mut self) {
        if self.bytes > 0 {
            let mut cur = self.shared.reserved_bytes.load(Ordering::Relaxed);
            loop {
                let next = cur.saturating_sub(self.bytes);
                match self.shared.reserved_bytes.compare_exchange_weak(
                    cur,
                    next,
                    Ordering::SeqCst,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(v) => cur = v,
                }
            }
        }
    }
}

fn current_max_bytes(shared: &Shared) -> u64 {
    shared.max_cache_bytes.load(Ordering::Relaxed).max(1024 * 1024)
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
        if let Ok(mut partials) = self.partial_chunks.lock() {
            partials.retain(|c, _| !meta.chunks.contains(c));
        }
    }

    fn record_partial_chunk(&self, chunk: u64, bytes_in_chunk: u64, completed_chunks: &BTreeSet<u64>) {
        if let Ok(mut partials) = self.partial_chunks.lock() {
            if bytes_in_chunk == 0 || completed_chunks.contains(&chunk) {
                partials.remove(&chunk);
            } else {
                let entry = partials.entry(chunk).or_insert(0);
                if bytes_in_chunk > *entry {
                    *entry = bytes_in_chunk;
                }
            }
            let sum: u64 = partials.values().copied().sum();
            self.uncommitted_bytes.store(sum, Ordering::Relaxed);
        }
    }

    fn clear_partial_chunks(&self) {
        if let Ok(mut partials) = self.partial_chunks.lock() {
            partials.clear();
        }
        self.uncommitted_bytes.store(0, Ordering::Relaxed);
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

            let meta = self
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
                    self.shared.read_pos.store(self.pos, Ordering::Relaxed);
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
        self.shared.read_pos.store(clamped, Ordering::Relaxed);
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
            let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let worker_alive = self.shared.worker_running.load(Ordering::SeqCst);
            let still_empty = self.shared.active_sources.load(Ordering::SeqCst) == 0;
            if !worker_alive && still_empty {
                remove_active_if_same(&self.shared.entry_dir, &self.shared);
                let max_bytes = current_max_bytes(&self.shared);
                enforce_limit_locked(&self.shared.acc_root, max_bytes, None, 0, true);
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
    Range { resp: Response, total: u64 },
    Empty { total: u64 },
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
        Some(token) => req
            .header("X-Banksal-Client", crate::client::default_client_source())
            .bearer_auth(token),
        None => req,
    }
}

fn open_range_response(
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
            Ok(resp) => {
                let status = resp.status();
                if status.as_u16() == 206 {
                    let total = parse_total_from_content_range(&resp);
                    return Ok(FetchOutcome::Range { resp, total });
                } else if status.as_u16() == 200 {
                    let content_length = resp.content_length();
                    return Ok(FetchOutcome::Full {
                        resp,
                        content_length,
                    });
                } else if status.as_u16() == 416 {
                    let total = parse_total_from_content_range(&resp);
                    return Ok(FetchOutcome::Empty { total });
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

struct RangeStreamStats {
    written: u64,
    chunks_added: usize,
    completed_now: bool,
    preempted: bool,
}

/// Mengalirkan body respons HTTP 206 ke disk secara progresif per 64 KiB dan langsung
/// menandai chunk 256 KiB begitu lengkap, sehingga decoder terbangun tanpa menunggu
/// seluruh batch 1–4 MiB selesai diunduh.
fn stream_range_into_cache(
    shared: &Arc<Shared>,
    resp: &mut Response,
    start_byte: u64,
    end_inclusive: u64,
    total_hint: u64,
    is_demand: bool,
    mark_range_supported: bool,
) -> Result<RangeStreamStats> {
    let mut written: u64 = 0;
    let mut chunks_added: usize = 0;
    let mut completed_now = false;
    let mut preempted = false;
    let mut buf = [0u8; 64 * 1024];
    let mut last_status_at = std::time::Instant::now();
    let start_chunk = start_byte / CHUNK_SIZE;
    let batch_end_chunk = end_inclusive / CHUNK_SIZE;

    if mark_range_supported {
        if let Ok(mut m) = shared.meta.lock() {
            m.supports_range = Some(true);
            if total_hint > 0 && m.total_bytes == 0 {
                m.total_bytes = total_hint;
            }
            shared.status.range_supported.store(true, Ordering::Relaxed);
        }
    }

    loop {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        // Preempt only when a priority chunk is OUTSIDE this batch [start_chunk, batch_end_chunk]
        // and not already cached. If the reader caught up to a chunk inside this batch (or just
        // finished it), keep streaming on the existing connection without discarding progress.
        if !mark_range_supported {
            let p = shared.priority_chunk.load(Ordering::Relaxed);
            if p >= 0 {
                let pu = p as u64;
                if pu < start_chunk || pu > batch_end_chunk {
                    let already_cached = shared
                        .meta
                        .lock()
                        .map(|m| m.chunks.contains(&pu))
                        .unwrap_or(false);
                    if already_cached {
                        let _ = shared.priority_chunk.compare_exchange(
                            p,
                            -1,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    } else {
                        preempted = true;
                        break;
                    }
                } else {
                    let current_write_chunk = start_byte.saturating_add(written) / CHUNK_SIZE;
                    if pu < current_write_chunk {
                        let _ = shared.priority_chunk.compare_exchange(
                            p,
                            -1,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    }
                }
            }
        }
        let n = match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                if chunks_added > 0 {
                    // Chunk penuh yang sudah masuk tetap dipakai; loop utama akan
                    // melanjutkan dari chunk berikutnya tanpa memutus pemutaran.
                    break;
                }
                return Err(anyhow!(e));
            }
        };

        let write_guard = acquire_write_budget(shared, n as u64);
        let allowed = if write_guard.fits {
            n
        } else if is_demand && written < CHUNK_SIZE {
            let demand_rem = CHUNK_SIZE.saturating_sub(written) as usize;
            let free_avail = write_guard.free_bytes_before as usize;
            n.min(demand_rem.max(free_avail))
        } else {
            (write_guard.free_bytes_before as usize).min(n)
        };

        if allowed == 0 {
            drop(write_guard);
            break;
        }

        let offset = start_byte.saturating_add(written);
        if let Err(e) = write_at(shared, offset, &buf[..allowed]) {
            drop(write_guard);
            return Err(e);
        }
        written = written.saturating_add(allowed as u64);

        let added_now = {
            let mut m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => {
                    drop(write_guard);
                    return Err(anyhow!("lock meta cache poisoned"));
                }
            };
            if total_hint > 0 && m.total_bytes == 0 {
                m.total_bytes = total_hint;
            }
            let effective_total = if total_hint > 0 { total_hint } else { m.total_bytes };
            let before = m.chunks.len();
            shared.mark_chunks(&mut m, start_byte, written, effective_total);
            let added = m.chunks.len().saturating_sub(before);
            let marked = dir_chunks_bytes(&m);
            shared.live_bytes.store(marked, Ordering::Relaxed);
            let reached_eof =
                effective_total > 0 && start_byte.saturating_add(written) >= effective_total;
            let partial_in_cur = if reached_eof { 0 } else { written % CHUNK_SIZE };
            let cur_chunk = start_byte.saturating_add(written) / CHUNK_SIZE;
            shared.record_partial_chunk(cur_chunk, partial_in_cur, &m.chunks);
            shared.update_completed(&mut m);
            completed_now = m.completed;
            added
        };
        drop(write_guard);

        if added_now > 0 || completed_now {
            chunks_added += added_now;
            shared.cv.notify_all();
            if last_status_at.elapsed() >= Duration::from_millis(250) {
                last_status_at = std::time::Instant::now();
                shared.update_buffered_status();
            }
        }
        if allowed < n {
            break;
        }
    }

    shared.update_buffered_status();
    shared.cv.notify_all();

    Ok(RangeStreamStats {
        written,
        chunks_added,
        completed_now,
        preempted,
    })
}

/// Membuka Range dan mengalirkannya ke cache dengan retry terbatas (hingga 3 kali)
/// bila terjadi error baca body sebelum satu pun chunk penuh selesai.
fn fetch_and_stream_range(
    client: &Client,
    shared: &Arc<Shared>,
    start_byte: u64,
    end_inclusive: u64,
    is_demand: bool,
    mark_range_supported: bool,
) -> Result<RangeFetchResult> {
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 0..3u64 {
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(RangeFetchResult::Streamed(RangeStreamStats {
                written: 0,
                chunks_added: 0,
                completed_now: false,
                preempted: true,
            }));
        }
        match open_range_response(
            client,
            &shared.url,
            shared.auth_header.as_deref(),
            start_byte,
            end_inclusive,
        )? {
            FetchOutcome::Range { mut resp, total } => {
                match stream_range_into_cache(
                    shared,
                    &mut resp,
                    start_byte,
                    end_inclusive,
                    total,
                    is_demand,
                    mark_range_supported,
                ) {
                    Ok(stats) => return Ok(RangeFetchResult::Streamed(stats)),
                    Err(e) => {
                        last_err = Some(e);
                        if attempt < 2 {
                            thread::sleep(Duration::from_millis(300 * (attempt + 1)));
                        }
                    }
                }
            }
            FetchOutcome::Empty { total } => return Ok(RangeFetchResult::Empty { total }),
            FetchOutcome::Full {
                resp,
                content_length,
            } => {
                return Ok(RangeFetchResult::Full {
                    resp,
                    content_length,
                })
            }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow!("gagal mengalirkan range stream")))
}

enum RangeFetchResult {
    Streamed(RangeStreamStats),
    Empty { total: u64 },
    Full { resp: Response, content_length: Option<u64> },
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
            break;
        }
        // Saat kuota penuh dan entri non-aktif habis, jeda unduhan sekuensial
        // selama buffer sudah cukup jauh di depan reader agar tidak melampaui batas.
        loop {
            if shared.stop.load(Ordering::SeqCst) {
                break;
            }
            let reader_pos = shared.read_pos.load(Ordering::Relaxed);
            let need_for_reader = written < reader_pos.saturating_add(CHUNK_SIZE);
            let (fits, _) = enforce_limit_with_reserve(
                &shared.acc_root,
                current_max_bytes(shared),
                Some(&shared.entry_dir),
                buf.len() as u64,
                false,
            );
            if need_for_reader || fits {
                break;
            }
            let guard = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => return Ok(()),
            };
            let _ = shared
                .cv
                .wait_timeout(guard, Duration::from_millis(200))
                .map_err(|_| anyhow!("lock meta cache poisoned"))?;
        }
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        let n = match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                shared.uncommitted_bytes.store(0, Ordering::Relaxed);
                return Err(anyhow!(e));
            }
        };
        let next_written = written + n as u64;
        // Reserve hanya delta byte baru `n` agar tidak tumpang tindih dengan uncommitted_bytes.
        let write_guard = acquire_write_budget(shared, n as u64);
        if let Err(e) = write_at(shared, written, &buf[..n]) {
            drop(write_guard);
            shared.uncommitted_bytes.store(0, Ordering::Relaxed);
            return Err(e);
        }
        written = next_written;
        {
            let mut m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => {
                    drop(write_guard);
                    shared.uncommitted_bytes.store(0, Ordering::Relaxed);
                    return Err(anyhow!("lock meta cache poisoned"));
                }
            };
            let total = m.total_bytes;
            shared.mark_chunks(&mut m, 0, written, total);
            let marked = dir_chunks_bytes(&m);
            shared.live_bytes.store(marked, Ordering::Relaxed);
            shared
                .uncommitted_bytes
                .store(written.saturating_sub(marked), Ordering::Relaxed);
        }
        drop(write_guard);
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
    shared.uncommitted_bytes.store(0, Ordering::Relaxed);
    {
        let mut m = match shared.meta.lock() {
            Ok(g) => g,
            Err(_) => return Err(anyhow!("lock meta cache poisoned")),
        };
        if !shared.stop.load(Ordering::SeqCst) && m.total_bytes == 0 {
            m.total_bytes = written;
        }
        let total = m.total_bytes;
        shared.mark_chunks(&mut m, 0, written, total);
        shared.live_bytes.store(dir_chunks_bytes(&m), Ordering::Relaxed);
        if total > 0 && written >= total {
            m.completed = true;
        }
        m.last_access = now_secs();
    }
    shared.persist_meta();
    shared.update_buffered_status();
    enforce_limit_with_reserve(
        &shared.acc_root,
        current_max_bytes(shared),
        Some(&shared.entry_dir),
        0,
        true,
    );
    shared.cv.notify_all();
    Ok(())
}

fn spawn_worker(shared: Arc<Shared>, initial_seq: Option<Response>) {
    shared.worker_running.store(true, Ordering::SeqCst);
    let shared_for_err = shared.clone();
    if thread::Builder::new()
        .name("banksal-stream-cache".into())
        .spawn(move || {
            let res = run_worker(&shared, initial_seq);
            if let Err(err) = res {
                if let Ok(mut guard) = shared.error.lock() {
                    *guard = Some(err.to_string());
                }
            }
            shared.uncommitted_bytes.store(0, Ordering::Relaxed);
            shared.stop.store(true, Ordering::SeqCst);
            shared.persist_meta();
            shared.cv.notify_all();
            let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            shared.worker_running.store(false, Ordering::SeqCst);
            if shared.active_sources.load(Ordering::SeqCst) == 0 {
                remove_active_if_same(&shared.entry_dir, &shared);
                enforce_limit_locked(&shared.acc_root, current_max_bytes(&shared), None, 0, true);
            }
        })
        .is_err()
    {
        shared_for_err.worker_running.store(false, Ordering::SeqCst);
    }
}

fn run_worker(shared: &Arc<Shared>, initial_seq: Option<Response>) -> Result<()> {
    let client = stream_http_client()?;

    if let Some(resp) = initial_seq {
        return sequential_fill(shared, resp);
    }

    let worker_batch_chunks = url_worker_max_chunks(&shared.url);
    let mut last_persist_at = std::time::Instant::now();
    let mut chunks_since_persist: usize = 0;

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
                // Probe awal: minta 1 MiB pertama (dibatasi max_cache_bytes) secara streaming per chunk.
                let probe_bytes = INITIAL_FETCH_BYTES
                    .min(current_max_bytes(shared))
                    .max(CHUNK_SIZE);
                match fetch_and_stream_range(client, shared, 0, probe_bytes - 1, true, true)? {
                    RangeFetchResult::Streamed(_stats) => {
                        shared.persist_meta();
                        last_persist_at = std::time::Instant::now();
                        chunks_since_persist = 0;
                    }
                    RangeFetchResult::Empty { total } => {
                        if let Ok(mut m) = shared.meta.lock() {
                            m.supports_range = Some(true);
                            if total > 0 {
                                m.total_bytes = total;
                            }
                            shared.update_completed(&mut m);
                            shared.status.range_supported.store(true, Ordering::Relaxed);
                        }
                        shared.persist_meta();
                        shared.update_buffered_status();
                        shared.cv.notify_all();
                    }
                    RangeFetchResult::Full { resp, content_length } => {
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
                            shared.live_bytes.store(0, Ordering::Relaxed);
                            shared.clear_partial_chunks();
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
                    shared.live_bytes.store(0, Ordering::Relaxed);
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
                    let mut from_priority = false;
                    if priority >= 0 {
                        let p = priority as u64;
                        if p < total_chunks && !m.chunks.contains(&p) {
                            start = Some(p);
                            from_priority = true;
                        }
                    }
                    if start.is_none() {
                        let mut c = read_chunk;
                        while c < window_end && m.chunks.contains(&c) {
                            c += 1;
                        }
                        if c < window_end && c < total_chunks {
                            // Hysteresis untuk prefetch latar Hi-Res: hindari menembak request
                            // 256 KiB satu per satu saat buffer di depan masih lega; tunggu
                            // sampai celah mencapai minimal batch agar request lebih besar & efisien.
                            let buffered_ahead = c.saturating_sub(read_chunk);
                            let missing_in_window = window_end.saturating_sub(c);
                            let min_refill = (prefetch / 4).clamp(1, 8);
                            let hits_eof = window_end >= total_chunks;
                            if buffered_ahead >= 2 && missing_in_window < min_refill && !hits_eof {
                                start = None;
                            } else {
                                start = Some(c);
                            }
                        }
                    }
                    match start {
                        None => None,
                        Some(start) => {
                            // Ordinary streams respect window_end and 1 MiB seek batches; Worker URLs
                            // advertise `max` so batching up to that cap cuts Worker request volume.
                            let limit_end = if let Some(wc) = worker_batch_chunks {
                                start.saturating_add(wc)
                            } else if start >= window_end {
                                start.saturating_add(DEFAULT_BATCH_CHUNKS)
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
                                Some((start_byte, end_byte - 1, from_priority))
                            }
                        }
                    }
                };

                let Some((start_byte, end_inclusive, from_priority)) = chosen else {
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

                let start_chunk = start_byte / CHUNK_SIZE;
                let is_start_demand = from_priority || start_chunk <= read_chunk.saturating_add(1);
                let mut end_inclusive = end_inclusive;
                let batch_bytes = end_inclusive.saturating_sub(start_byte).saturating_add(1);
                let (fits, free_bytes) = enforce_limit_with_reserve(
                    &shared.acc_root,
                    current_max_bytes(shared),
                    Some(&shared.entry_dir),
                    batch_bytes,
                    false,
                );
                if !fits {
                    if is_start_demand {
                        // Batasi ke chunk yang benar-benar muat (minimal 1 chunk demand)
                        // agar batch demand tidak ikut menarik 1–3 chunk prefetch melewati batas.
                        let allowed_chunks = (free_bytes / CHUNK_SIZE).max(1);
                        let capped_end = start_byte
                            .saturating_add(allowed_chunks.saturating_mul(CHUNK_SIZE))
                            .saturating_sub(1);
                        end_inclusive = end_inclusive.min(capped_end);
                    } else if free_bytes >= CHUNK_SIZE {
                        let allowed_chunks = free_bytes / CHUNK_SIZE;
                        let capped_end = start_byte
                            .saturating_add(allowed_chunks.saturating_mul(CHUNK_SIZE))
                            .saturating_sub(1);
                        end_inclusive = end_inclusive.min(capped_end);
                    } else {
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
                    }
                }

                match fetch_and_stream_range(
                    client,
                    shared,
                    start_byte,
                    end_inclusive,
                    is_start_demand,
                    false,
                )? {
                    RangeFetchResult::Streamed(stats) => {
                        chunks_since_persist += stats.chunks_added;
                        if stats.completed_now
                            || chunks_since_persist >= META_PERSIST_CHUNK_BATCH
                            || last_persist_at.elapsed() >= META_PERSIST_INTERVAL
                        {
                            shared.persist_meta();
                            last_persist_at = std::time::Instant::now();
                            chunks_since_persist = 0;
                        }
                        if !stats.preempted
                            && (stats.written == 0
                                || (stats.chunks_added == 0 && !stats.completed_now))
                        {
                            // Hindari loop rapat bila server tidak memajukan data.
                            thread::sleep(Duration::from_millis(200));
                        }
                    }
                    RangeFetchResult::Empty { total } => {
                        if let Ok(mut m) = shared.meta.lock() {
                            if total > 0 && m.total_bytes == 0 {
                                m.total_bytes = total;
                            }
                            shared.update_completed(&mut m);
                        }
                        shared.persist_meta();
                        shared.update_buffered_status();
                        shared.cv.notify_all();
                        thread::sleep(Duration::from_millis(200));
                    }
                    RangeFetchResult::Full { resp, content_length } => {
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
                            shared.live_bytes.store(0, Ordering::Relaxed);
                            shared.clear_partial_chunks();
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
    acc_root: &Path,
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

    let max_bytes = (config.max_cache_mb.max(1) as u64) * 1024 * 1024;
    let init_live_bytes = dir_chunks_bytes(&meta);
    let shared = Arc::new(Shared {
        url: url.to_string(),
        auth_header,
        acc_root: acc_root.to_path_buf(),
        entry_dir: entry_dir.to_path_buf(),
        meta_path: meta_path.to_path_buf(),
        meta: Mutex::new(meta),
        cv: Condvar::new(),
        writer: Mutex::new(writer),
        error: Mutex::new(None),
        stop: AtomicBool::new(false),
        worker_running: AtomicBool::new(false),
        active_sources: AtomicUsize::new(1),
        read_pos: AtomicU64::new(0),
        read_chunk: AtomicU64::new(0),
        priority_chunk: AtomicI64::new(-1),
        prefetch_chunks: AtomicU64::new(prefetch_chunks),
        bytes_per_sec: AtomicU64::new(bps),
        max_cache_bytes: AtomicU64::new(max_bytes),
        live_bytes: AtomicU64::new(init_live_bytes),
        reserved_bytes: AtomicU64::new(0),
        uncommitted_bytes: AtomicU64::new(0),
        partial_chunks: Mutex::new(HashMap::new()),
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
    let data_path = entry_dir.join("data.bin");
    let meta_path = entry_dir.join("meta.json");

    // Pegang EVICT_LOCK lintas create_dir_all, create_shared, dan registrasi ACTIVE_SOURCES
    // agar worker eviksi paralel tidak bisa menghapus folder entri yang baru dibuat.
    let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(&entry_dir)
        .with_context(|| format!("buat folder cache stream {}", entry_dir.display()))?;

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
            let alive = existing.active_sources.load(Ordering::SeqCst) > 0;
            if alive && (completed || !existing.stop.load(Ordering::SeqCst)) {
                existing.active_sources.fetch_add(1, Ordering::SeqCst);
                shared_opt = Some(existing);
                reused = true;
            }
        }
        if shared_opt.is_none() {
            let created = create_shared(
                url,
                &acc_root,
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

    // Segarkan parameter prefetch dan batas cache (bisa berubah dari setelan) untuk sumber ini.
    let bps = shared.bytes_per_sec.load(Ordering::Relaxed);
    let max_bytes = (config.max_cache_mb.max(1) as u64) * 1024 * 1024;
    shared
        .prefetch_chunks
        .store(prefetch_chunks_for(config.prefetch_secs, bps), Ordering::Relaxed);
    shared.max_cache_bytes.store(max_bytes, Ordering::Relaxed);

    let reader = File::open(&data_path)
        .with_context(|| format!("buka pembaca cache {}", data_path.display()))?;

    enforce_limit_locked(&acc_root, max_bytes, Some(&entry_dir), 0, true);
    drop(_evict_guard);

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

fn acquire_write_budget<'a>(shared: &'a Shared, reserve_bytes: u64) -> ReserveGuard<'a> {
    let _guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let (fits, free_bytes_before) = enforce_limit_locked(
        &shared.acc_root,
        current_max_bytes(shared),
        Some(&shared.entry_dir),
        reserve_bytes,
        false,
    );
    shared.reserved_bytes.fetch_add(reserve_bytes, Ordering::SeqCst);
    ReserveGuard {
        shared,
        bytes: reserve_bytes,
        fits,
        free_bytes_before,
    }
}

fn enforce_limit_with_reserve(
    account_root: &Path,
    max_bytes: u64,
    protect: Option<&Path>,
    reserve_bytes: u64,
    force_scan: bool,
) -> (bool, u64) {
    let _guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    enforce_limit_locked(account_root, max_bytes, protect, reserve_bytes, force_scan)
}

#[cfg(test)]
fn evict_lru(account_root: &Path, max_bytes: u64, protect: Option<&Path>) {
    enforce_limit_with_reserve(account_root, max_bytes, protect, 0, true);
}

fn enforce_limit_locked(
    account_root: &Path,
    max_bytes: u64,
    protect: Option<&Path>,
    reserve_bytes: u64,
    force_scan: bool,
) -> (bool, u64) {
    let active_snapshot = active_sources_snapshot();
    let mut active_info: HashMap<PathBuf, (bool, u64, u64)> = HashMap::new();
    let mut active_total = 0u64;
    for (path, sh) in active_snapshot {
        if sh.acc_root != account_root {
            continue;
        }
        let is_active = sh.active_sources.load(Ordering::SeqCst) > 0
            || sh.worker_running.load(Ordering::SeqCst);
        let live_bytes = sh.live_bytes.load(Ordering::Relaxed);
        let inflight = sh
            .reserved_bytes
            .load(Ordering::Relaxed)
            .saturating_add(sh.uncommitted_bytes.load(Ordering::Relaxed));
        active_total = active_total.saturating_add(live_bytes.saturating_add(inflight));
        active_info.insert(path, (is_active, live_bytes, inflight));
    }

    // Fast path: bila total byte entri non-aktif sudah di-cache dan estimasi masih muat,
    // hindari read_dir + parse seluruh meta.json pada tiap tulis chunk.
    if !force_scan {
        let cached_inactive = inactive_bytes_map()
            .lock()
            .ok()
            .and_then(|m| m.get(account_root).copied());
        if let Some(inactive_bytes) = cached_inactive {
            let est_total = inactive_bytes.saturating_add(active_total);
            if est_total.saturating_add(reserve_bytes) <= max_bytes {
                return (true, max_bytes.saturating_sub(est_total));
            }
        }
    }

    let now = now_secs();
    let mut items: Vec<(u64, u64, PathBuf, bool)> = Vec::new();
    let mut total = 0u64;
    let mut inactive_total = 0u64;
    let rd = match fs::read_dir(account_root) {
        Ok(r) => r,
        Err(_) => {
            if let Ok(mut m) = inactive_bytes_map().lock() {
                m.insert(account_root.to_path_buf(), 0);
            }
            return (reserve_bytes <= max_bytes, max_bytes);
        }
    };
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_dir() {
            continue;
        }
        let info = active_info.get(&path).copied();
        let is_active = info.map(|(a, _, _)| a).unwrap_or(false);
        let is_protected = protect.map(|p| p == path.as_path()).unwrap_or(false) || is_active;
        let data_exists = path.join("data.bin").is_file();
        let meta_opt = fs::read_to_string(path.join("meta.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<CacheMeta>(&raw).ok());
        let Some(meta) = meta_opt else {
            if is_protected {
                if let Some((_, live, inflight)) = info {
                    total = total.saturating_add(live.saturating_add(inflight));
                }
            } else {
                let _ = remove_entry_path(&path);
            }
            continue;
        };
        if !data_exists {
            if is_protected {
                if let Some((_, live, inflight)) = info {
                    total = total.saturating_add(live.saturating_add(inflight));
                }
            } else {
                let _ = remove_entry_path(&path);
            }
            continue;
        }
        if !is_protected && now.saturating_sub(meta.last_access) > MAX_CACHE_AGE_SECS {
            let _ = remove_entry_path(&path);
            continue;
        }
        let disk_bytes = dir_chunks_bytes(&meta);
        let bytes = match info {
            Some((_, live, inflight)) => disk_bytes.max(live).saturating_add(inflight),
            None => {
                inactive_total = inactive_total.saturating_add(disk_bytes);
                disk_bytes
            }
        };
        total = total.saturating_add(bytes);
        items.push((meta.last_access, bytes, path, is_protected));
    }

    let target_total = max_bytes.saturating_sub(reserve_bytes);
    if total > target_total {
        items.sort_by_key(|(t, _, _, _)| *t);
        for (_, bytes, path, is_protected) in items {
            if total <= target_total {
                break;
            }
            if is_protected {
                continue;
            }
            if remove_entry_path(&path) {
                total = total.saturating_sub(bytes);
                if !active_info.contains_key(&path) {
                    inactive_total = inactive_total.saturating_sub(bytes);
                }
            }
        }
    }
    if let Ok(mut m) = inactive_bytes_map().lock() {
        m.insert(account_root.to_path_buf(), inactive_total);
    }
    (
        total.saturating_add(reserve_bytes) <= max_bytes,
        max_bytes.saturating_sub(total),
    )
}

/// Memperbarui batas ukuran cache pada semua sumber aktif akun tanpa memindai disk.
pub fn set_active_account_limit(base_dir: &Path, account: &str, max_mb: u32) {
    let root = account_dir(base_dir, account);
    let max_bytes = (max_mb.max(1) as u64) * 1024 * 1024;
    for (_, sh) in active_sources_snapshot() {
        if sh.acc_root == root {
            sh.max_cache_bytes.store(max_bytes, Ordering::Relaxed);
            sh.cv.notify_all();
        }
    }
}

/// Memperbarui batas ukuran cache aktif untuk satu akun dan langsung memangkas entri LRU.
pub fn update_account_limit(base_dir: &Path, account: &str, max_mb: u32) {
    let root = account_dir(base_dir, account);
    let max_bytes = (max_mb.max(1) as u64) * 1024 * 1024;
    for (_, sh) in active_sources_snapshot() {
        if sh.acc_root == root {
            sh.max_cache_bytes.store(max_bytes, Ordering::Relaxed);
            sh.cv.notify_all();
        }
    }
    enforce_limit_with_reserve(&root, max_bytes, None, 0, true);
}

/// Statistik pemakaian cache streaming untuk satu akun.
pub fn cache_stats(base_dir: &Path, account: &str, max_mb: u32) -> StreamCacheStats {
    let root = account_dir(base_dir, account);
    let mut active_live: HashMap<PathBuf, u64> = HashMap::new();
    for (path, sh) in active_sources_snapshot() {
        if sh.acc_root == root {
            active_live.insert(path, sh.live_bytes.load(Ordering::Relaxed));
        }
    }
    let mut entries = 0usize;
    let mut bytes_used = 0u64;
    if let Ok(rd) = fs::read_dir(&root) {
        for ent in rd.flatten() {
            let path = ent.path();
            if !path.is_dir() || !path.join("data.bin").is_file() {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(path.join("meta.json")) {
                if let Ok(meta) = serde_json::from_str::<CacheMeta>(&raw) {
                    let disk_bytes = dir_chunks_bytes(&meta);
                    let effective = active_live
                        .get(&path)
                        .copied()
                        .map(|live| disk_bytes.max(live))
                        .unwrap_or(disk_bytes);
                    entries += 1;
                    bytes_used = bytes_used.saturating_add(effective);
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
    let scope_root = account.map(|acc| account_dir(base_dir, acc));
    // Tunggu singkat worker latar tanpa reader aktif agar selesai berhenti
    // sebelum direktori entri dibersihkan.
    for _ in 0..25 {
        let stopping = active_sources_snapshot().into_iter().any(|(_, sh)| {
            let in_scope = scope_root
                .as_ref()
                .map(|r| sh.acc_root == *r)
                .unwrap_or(true);
            in_scope
                && sh.active_sources.load(Ordering::SeqCst) == 0
                && sh.worker_running.load(Ordering::SeqCst)
        });
        if !stopping {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let active = active_entry_paths();
    match scope_root {
        Some(root) => {
            clear_entries_in(&root, &active);
            if let Ok(mut m) = inactive_bytes_map().lock() {
                m.remove(&root);
            }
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
            if let Ok(mut m) = inactive_bytes_map().lock() {
                m.clear();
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
        assert_eq!(prefetch_chunks_for(30, 3_000_000), 96); // dibatasi 96 chunk (24 MiB)
        assert_eq!(prefetch_chunks_for(1, 150_000), 2); // clamp durasi minimum 2 detik
    }

    #[test]
    fn worker_evicts_lru_during_download_to_stay_within_limit() {
        let base = temp_dir("worker-limit");
        let account = "akun-limit";
        let root = account_dir(&base, account);
        fs::create_dir_all(&root).unwrap();

        let now = now_secs();
        let make_entry = |name: &str, last_access: u64, chunks_n: u64| {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            let chunks: BTreeSet<u64> = (0..chunks_n).collect();
            let meta = CacheMeta {
                version: 1,
                total_bytes: CHUNK_SIZE * chunks_n,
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

        // Pre-fill 1 MiB (batas maksimum = 1 MiB).
        let old1 = make_entry("old1", now - 200, 2); // 512 KiB
        let old2 = make_entry("old2", now - 100, 2); // 512 KiB

        let payload = test_payload(1024 * 1024); // 1 MiB tepat
        let server = start_test_server(payload.clone(), true);
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: account.into(),
            prefetch_secs: 10,
            max_cache_mb: 1,
        };
        let mut src = open_cached_source(&server.url, &cfg, Some(150_000), status).unwrap();
        let all = read_n(&mut src, payload.len());
        assert_eq!(all, payload);
        drop(src);

        let stats = cache_stats(&base, account, 1);
        assert!(
            stats.bytes_used <= 1024 * 1024,
            "cache melampaui 1 MiB: {}",
            stats.bytes_used
        );
        assert!(!old1.exists() && !old2.exists(), "entri LRU lama harus dieviksi");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn update_account_limit_immediately_trims_cache() {
        let base = temp_dir("trim-limit");
        let account = "akun-trim";
        let root = account_dir(&base, account);
        fs::create_dir_all(&root).unwrap();

        let now = now_secs();
        let make_entry = |name: &str, last_access: u64, chunks_n: u64| {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            let chunks: BTreeSet<u64> = (0..chunks_n).collect();
            let meta = CacheMeta {
                version: 1,
                total_bytes: CHUNK_SIZE * chunks_n,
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

        let e1 = make_entry("e1", now - 300, 4); // 1 MiB
        let e2 = make_entry("e2", now - 200, 4); // 1 MiB
        let e3 = make_entry("e3", now - 100, 4); // 1 MiB

        update_account_limit(&base, account, 2);
        assert!(!e1.exists());
        assert!(e2.exists() && e3.exists());
        assert!(cache_stats(&base, account, 2).bytes_used <= 2 * 1024 * 1024);

        update_account_limit(&base, account, 1);
        assert!(!e2.exists());
        assert!(e3.exists());
        assert!(cache_stats(&base, account, 1).bytes_used <= 1024 * 1024);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prefetch_pauses_when_active_entry_reaches_limit() {
        let payload = test_payload(3 * 1024 * 1024); // 3 MiB
        let server = start_test_server(payload.clone(), true);
        let base = temp_dir("prefetch-cap");
        let account = "akun-cap";
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: account.into(),
            prefetch_secs: 30, // agresif, harus tetap tertahan batas 1 MiB
            max_cache_mb: 1,
        };
        let mut src = open_cached_source(&server.url, &cfg, Some(200_000), status).unwrap();
        let head = read_n(&mut src, 1024);
        assert_eq!(&head[..], &payload[..1024]);
        thread::sleep(Duration::from_millis(600));
        let stats = cache_stats(&base, account, 1);
        assert!(
            stats.bytes_used <= 1024 * 1024,
            "prefetch tidak boleh melewati batas 1 MiB: {}",
            stats.bytes_used
        );
        drop(src);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn non_range_pauses_at_limit_and_evicts_oversized_on_drop() {
        let payload = test_payload(2 * 1024 * 1024); // 2 MiB
        let server = start_test_server(payload.clone(), false);
        let base = temp_dir("nonrange-cap");
        let account = "akun-nonrange-cap";
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: account.into(),
            prefetch_secs: 30,
            max_cache_mb: 1,
        };
        let mut src = open_cached_source(&server.url, &cfg, Some(200_000), status).unwrap();
        let head = read_n(&mut src, 1024);
        assert_eq!(&head[..], &payload[..1024]);
        thread::sleep(Duration::from_millis(500));
        let mid_stats = cache_stats(&base, account, 1);
        assert!(
            mid_stats.bytes_used <= 1024 * 1024,
            "non-range tidak boleh mengisi melewati 1 MiB saat reader di awal: {}",
            mid_stats.bytes_used
        );

        // Reader tetap bisa membaca penuh sampai 2 MiB tanpa stall.
        let rest = read_n(&mut src, payload.len() - 1024);
        let mut combined = head;
        combined.extend_from_slice(&rest);
        assert_eq!(combined, payload);

        // Tunggu worker benar-benar selesai lebih dulu sebelum reader terakhir ditutup (worker-first order).
        let root = account_dir(&base, account);
        let mut worker_done = false;
        for _ in 0..40 {
            let running = active_sources_snapshot()
                .into_iter()
                .any(|(_, sh)| sh.acc_root == root && sh.worker_running.load(Ordering::SeqCst));
            if !running {
                worker_done = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(worker_done, "worker harus selesai sebelum drop reader pada uji worker-first");
        drop(src);
        let after = cache_stats(&base, account, 1);
        assert!(
            after.bytes_used <= 1024 * 1024,
            "entri oversized harus dieviksi saat reader terakhir ditutup: {}",
            after.bytes_used
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn sequential_reserve_does_not_double_count_uncommitted_bytes() {
        let base = temp_dir("no-double-count");
        let account = "akun-ndc";
        let root = account_dir(&base, account);
        fs::create_dir_all(&root).unwrap();

        let now = now_secs();
        // Entri non-aktif 512 KiB.
        let old = root.join("old");
        fs::create_dir_all(&old).unwrap();
        let old_meta = CacheMeta {
            version: 1,
            total_bytes: 512 * 1024,
            supports_range: Some(true),
            completed: true,
            chunk_size: CHUNK_SIZE,
            chunks: [0, 1].into_iter().collect(),
            last_access: now - 100,
            bytes_per_sec: 150_000,
            url_key: "old".into(),
        };
        fs::write(old.join("meta.json"), serde_json::to_vec(&old_meta).unwrap()).unwrap();
        fs::write(old.join("data.bin"), vec![0u8; 16]).unwrap();

        // Entri aktif dengan 1 chunk penuh (256 KiB) + 192 KiB uncommitted = 448 KiB.
        let active_dir = root.join("active");
        fs::create_dir_all(&active_dir).unwrap();
        let act_data = active_dir.join("data.bin");
        let act_meta_path = active_dir.join("meta.json");
        let mut act_meta = CacheMeta::new("active".into(), 150_000);
        act_meta.chunks.insert(0);
        act_meta.total_bytes = 1024 * 1024;
        fs::write(&act_meta_path, serde_json::to_vec(&act_meta).unwrap()).unwrap();
        let writer = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&act_data)
            .unwrap();
        let sh = Arc::new(Shared {
            url: "http://127.0.0.1/a".into(),
            auth_header: None,
            acc_root: root.clone(),
            entry_dir: active_dir.clone(),
            meta_path: act_meta_path,
            meta: Mutex::new(act_meta),
            cv: Condvar::new(),
            writer: Mutex::new(writer),
            error: Mutex::new(None),
            stop: AtomicBool::new(false),
            worker_running: AtomicBool::new(false),
            active_sources: AtomicUsize::new(1),
            read_pos: AtomicU64::new(0),
            read_chunk: AtomicU64::new(0),
            priority_chunk: AtomicI64::new(-1),
            prefetch_chunks: AtomicU64::new(4),
            bytes_per_sec: AtomicU64::new(150_000),
            max_cache_bytes: AtomicU64::new(1024 * 1024),
            live_bytes: AtomicU64::new(256 * 1024),
            reserved_bytes: AtomicU64::new(0),
            uncommitted_bytes: AtomicU64::new(192 * 1024),
            partial_chunks: Mutex::new(HashMap::new()),
            status: Arc::new(StreamCacheStatus::default()),
        });
        {
            let reg = ACTIVE_SOURCES.get_or_init(|| Mutex::new(HashMap::new()));
            reg.lock().unwrap().insert(active_dir.clone(), Arc::downgrade(&sh));
        }

        // Tambah 64 KiB baru: total = 512 + 256 + 192 + 64 = 1024 KiB (pas 1 MiB, tidak boleh evict).
        let guard = acquire_write_budget(&sh, 64 * 1024);
        assert!(guard.fits);
        assert!(old.exists(), "entri valid tidak boleh dieviksi prematur karena double-counting");
        drop(guard);

        remove_active_if_same(&active_dir, &sh);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn oversized_entry_evicted_when_reader_drops_before_worker_exits() {
        let payload = test_payload(2 * 1024 * 1024);
        let server = start_test_server(payload.clone(), false);
        let base = temp_dir("reader-first");
        let account = "akun-reader-first";
        let status = Arc::new(StreamCacheStatus::default());
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: account.into(),
            prefetch_secs: 30,
            max_cache_mb: 1,
        };
        let mut src = open_cached_source(&server.url, &cfg, Some(200_000), status).unwrap();
        let _ = read_n(&mut src, 1024);
        drop(src);
        // Tunggu worker berhenti dan melakukan eviksi akhir.
        for _ in 0..40 {
            if active_entry_paths().is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let after = cache_stats(&base, account, 1);
        assert!(
            after.bytes_used <= 1024 * 1024,
            "cache tetap melebihi batas setelah worker keluar: {}",
            after.bytes_used
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn url_cache_key_distinguishes_worker_tracks_and_ignores_signatures() {
        let a1 = "https://stream.banksal.my.id/stream?exp=100&key=Music%2Fvault%2F1%2Fa.flac&max=4194304&sig=aaa&tid=trk-a&uid=1";
        let a2 = "https://stream.banksal.my.id/stream?tid=trk-a&sig=bbb&exp=999&key=Music/vault/1/a.flac&uid=1&max=4194304";
        let b1 = "https://stream.banksal.my.id/stream?exp=100&key=Music%2Fvault%2F1%2Fb.flac&max=4194304&sig=ccc&tid=trk-b&uid=1";

        assert_eq!(url_cache_key(a1), url_cache_key(a2));
        assert_ne!(url_cache_key(a1), url_cache_key(b1));

        let r2_1 = "https://acct.r2.cloudflarestorage.com/bucket/a.flac?X-Amz-Date=20261226T000000Z&X-Amz-Signature=111";
        let r2_2 = "https://acct.r2.cloudflarestorage.com/bucket/a.flac?X-Amz-Date=20261226T010000Z&X-Amz-Signature=222";
        assert_eq!(url_cache_key(r2_1), url_cache_key(r2_2));

        let sub_a = "https://api.banksal.my.id/rest/stream?id=trk-1&u=alice&t=111&s=aaa";
        let sub_b = "https://api.banksal.my.id/rest/stream?id=trk-2&u=alice&t=111&s=aaa";
        assert_ne!(url_cache_key(sub_a), url_cache_key(sub_b));
    }

    #[test]
    fn shared_stream_path_does_not_collide_in_disk_cache() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;

        let payload_a = vec![b'A'; 4096];
        let payload_b = vec![b'B'; 4096];
        let pa = payload_a.clone();
        let pb = payload_b.clone();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut req_line = String::new();
                        if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
                            continue;
                        }
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" || h == "\n" {
                                break;
                            }
                        }
                        let body = if req_line.contains("tid=trk-b") { &pb } else { &pa };
                        let resp = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len() - 1,
                            body.len(),
                            body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.write_all(body);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let base = temp_dir("worker-key");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-free".into(),
            prefetch_secs: 6,
            max_cache_mb: 64,
        };
        let url_a = format!("http://{addr}/stream?exp=9999999999&key=Music/vault/1/a.flac&tid=trk-a&sig=111");
        let url_b = format!("http://{addr}/stream?exp=9999999999&key=Music/vault/1/b.flac&tid=trk-b&sig=222");

        let mut src_a = open_cached_source(&url_a, &cfg, Some(150_000), Arc::new(StreamCacheStatus::default())).unwrap();
        let got_a = read_n(&mut src_a, payload_a.len());
        drop(src_a);

        let mut src_b = open_cached_source(&url_b, &cfg, Some(150_000), Arc::new(StreamCacheStatus::default())).unwrap();
        let got_b = read_n(&mut src_b, payload_b.len());
        drop(src_b);

        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        assert_eq!(got_a, payload_a);
        assert_eq!(got_b, payload_b);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn range_prefetch_batches_up_to_4mib_for_worker_and_respects_window_otherwise() {
        let payload = test_payload(10 * 1024 * 1024);
        let server = start_test_server(payload.clone(), true);
        let base = temp_dir("batch-4mib");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-batch".into(),
            prefetch_secs: 6,
            max_cache_mb: 64,
        };
        let worker_url = format!(
            "{}?exp=9999999999&key=Music/a.flac&tid=trk-1&sig=aaa&max=4194304",
            server.url
        );
        let mut src =
            open_cached_source(&worker_url, &cfg, Some(150_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let all = read_n(&mut src, payload.len());
        drop(src);
        let reqs = server.requests.load(Ordering::SeqCst);
        assert_eq!(all.len(), payload.len());
        // 512 KiB initial probe + ceil(9.5 MiB / 4 MiB) = 4 requests total.
        assert!(reqs <= 5, "expected <= 5 ranged requests for 10 MiB Worker stream, got {reqs}");

        let server_std = start_test_server(payload.clone(), true);
        let mut src_std =
            open_cached_source(&server_std.url, &cfg, Some(150_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let _ = read_n(&mut src_std, 1024);
        thread::sleep(Duration::from_millis(200));
        drop(src_std);
        for r in server_std.ranges.lock().unwrap().iter() {
            let mut parts = r.trim_start_matches("bytes=").split('-');
            let s: u64 = parts.next().unwrap().parse().unwrap();
            let e: u64 = parts.next().unwrap().parse().unwrap();
            assert!(
                e - s + 1 <= DEFAULT_BATCH_CHUNKS * CHUNK_SIZE,
                "non-Worker stream exceeded 1 MiB batch window: {r}"
            );
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn streaming_range_wakes_reader_before_full_batch_finishes() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;

        let payload = test_payload(1024 * 1024); // 1 MiB
        let payload_srv = payload.clone();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            continue;
                        }
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" || h == "\n" {
                                break;
                            }
                        }
                        let resp = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload_srv.len() - 1,
                            payload_srv.len(),
                            payload_srv.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        // Kirim chunk pertama 256 KiB segera, lalu tunda sisa 768 KiB 700 ms.
                        let _ = stream.write_all(&payload_srv[..CHUNK_SIZE as usize]);
                        let _ = stream.flush();
                        thread::sleep(Duration::from_millis(700));
                        let _ = stream.write_all(&payload_srv[CHUNK_SIZE as usize..]);
                        let _ = stream.flush();
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let base = temp_dir("progressive-wakeup");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-prog".into(),
            prefetch_secs: 6,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/hires-progressive.flac");
        let started = std::time::Instant::now();
        let mut src =
            open_cached_source(&url, &cfg, Some(900_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let first_chunk = read_n(&mut src, CHUNK_SIZE as usize);
        let elapsed = started.elapsed();
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(first_chunk, payload[..CHUNK_SIZE as usize]);
        assert!(
            elapsed < Duration::from_millis(550),
            "reader harus bangun saat chunk pertama tiba tanpa menunggu sisa 700ms (elapsed={elapsed:?})"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn hires_prefetch_coalesces_batches_instead_of_single_chunk_requests() {
        let payload = test_payload(6 * 1024 * 1024); // 6 MiB = 24 chunk
        let server = start_test_server(payload.clone(), true);
        let base = temp_dir("hires-coalesce");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-hires".into(),
            prefetch_secs: 10,
            max_cache_mb: 64,
        };
        let mut src = open_cached_source(
            &server.url,
            &cfg,
            Some(900_000),
            Arc::new(StreamCacheStatus::default()),
        )
        .unwrap();
        let all = read_n(&mut src, payload.len());
        drop(src);
        let reqs = server.requests.load(Ordering::SeqCst);
        assert_eq!(all, payload);
        assert!(
            reqs <= 6,
            "stream Hi-Res 6 MiB tidak boleh dipecah ke banyak request 256 KiB (got {reqs} requests)"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn range_body_error_before_first_chunk_retries_and_succeeds() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener;

        let payload = test_payload(512 * 1024); // 512 KiB
        let payload_srv = payload.clone();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_srv = hits.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            continue;
                        }
                        loop {
                            let mut h = String::new();
                            if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" || h == "\n" {
                                break;
                            }
                        }
                        let hit = hits_srv.fetch_add(1, Ordering::SeqCst) + 1;
                        let resp = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload_srv.len() - 1,
                            payload_srv.len(),
                            payload_srv.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        if hit == 1 {
                            // Putuskan koneksi sebelum 256 KiB pertama lengkap (memicu body read error/EOF).
                            let _ = stream.write_all(&payload_srv[..64 * 1024]);
                            let _ = stream.flush();
                            let _ = stream.shutdown(std::net::Shutdown::Both);
                        } else {
                            let _ = stream.write_all(&payload_srv);
                            let _ = stream.flush();
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let base = temp_dir("body-retry");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-retry".into(),
            prefetch_secs: 6,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/retry.flac");
        let mut src =
            open_cached_source(&url, &cfg, Some(150_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let got = read_n(&mut src, payload.len());
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(got, payload);
        assert!(hits.load(Ordering::SeqCst) >= 2, "harus retry setelah body terputus awal");
        let _ = fs::remove_dir_all(&base);
    }
}
