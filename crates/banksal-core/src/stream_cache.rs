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
/// Jumlah koneksi TCP paralel per stream Range aktif (HTTP/1.1 terpisah agar tahan packet loss).
const PARALLEL_RANGE_WORKERS: usize = 3;
/// Maksimum chunk per request Range untuk URL Worker yang mengiklankan batas `max` (4 MiB).
const MAX_BATCH_CHUNKS: u64 = 16;
/// Ukuran batch per worker untuk rute Cloudflare Worker (2 MiB) agar 2-3 koneksi TCP paralel
/// membagi beban dan 1 soket lambat tidak menyandera 16 chunk sekaligus.
const WORKER_PARALLEL_BATCH_CHUNKS: u64 = 8;
/// Batas default per request Range untuk stream non-Worker pada seek/batch (1 MiB).
const DEFAULT_BATCH_CHUNKS: u64 = 4;
/// Tunda minimum sebelum worker cadangan melakukan hedged rescue untuk chunk prioritas yang macet.
const STRAGGLER_HEDGE_DELAY: Duration = Duration::from_millis(1500);
/// Ambang deteksi soket lambat yang merangkak di tengah batch Range agar diputus dan dibuka ulang.
const SLOW_SOCKET_CHECK_AFTER: Duration = Duration::from_secs(4);
const SLOW_CHUNK_MAX_DURATION: Duration = Duration::from_secs(3);
const SLOW_ABORT_COOLDOWN: Duration = Duration::from_secs(6);
/// Batas waktu koneksi dan timeout dinamis per ukuran batch Range agar soket macet cepat di-retry
/// tanpa memutus stream lambat yang masih mengirim progres.
const STREAM_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const STREAM_PROBE_TIMEOUT_SECS: u64 = 30;
const STREAM_MIN_RANGE_TIMEOUT_SECS: u64 = 20;
const STREAM_MAX_RANGE_TIMEOUT_SECS: u64 = 45;
/// Jumlah error berturut-turut lintas worker sebelum stream dihentikan.
const MAX_CONSECUTIVE_WORKER_ERRORS: usize = 4;
/// Interval minimum persist metadata ke disk saat streaming aktif.
const META_PERSIST_INTERVAL: Duration = Duration::from_secs(2);
const META_PERSIST_CHUNK_BATCH: usize = 8;
/// Entri cache yang tidak disentuh selama 7 hari akan dibersihkan.
const MAX_CACHE_AGE_SECS: u64 = 7 * 24 * 3600;
/// Estimasi bitrate fallback bila metadata tidak tersedia (~150 KB/s).
pub const DEFAULT_BYTES_PER_SEC: u64 = 150_000;

/// Handle ringan untuk membatalkan pembacaan `CachedStreamSource` secara instan
/// (mis. saat pengguna berpindah lagu) tanpa menunggu timeout jaringan.
#[derive(Clone)]
pub struct StreamCancelHandle {
    cancel: Arc<AtomicBool>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl StreamCancelHandle {
    pub(crate) fn new(cancel: Arc<AtomicBool>, notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { cancel, notify }
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(cancel: Arc<AtomicBool>, notify: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self::new(cancel, notify)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        (self.notify)();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    pub(crate) fn same_token(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cancel, &other.cancel)
    }
}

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
    #[serde(skip)]
    in_flight: HashMap<u64, (u64, std::time::Instant)>,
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
            in_flight: HashMap::new(),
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
    // Pastikan audio lossless dengan jendela >= 8 dtk punya minimal 3 MiB (12 chunk)
    // agar 3 worker TCP paralel langsung mengisi buffer jauh di depan posisi putar.
    let min_chunks = if secs >= 8 && bytes_per_sec >= 80_000 {
        12
    } else if secs >= 6 && bytes_per_sec >= 80_000 {
        4
    } else {
        2
    };
    chunks.clamp(min_chunks, 96)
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
    // Gunakan HTTP/1.1 terpisah (bukan multiplexing HTTP/2 di 1 soket TCP) agar worker
    // Range paralel membuka koneksi TCP independen dan tahan packet loss / HoL blocking.
    let cli = Client::builder()
        .http1_only()
        .connect_timeout(STREAM_CONNECT_TIMEOUT)
        .pool_max_idle_per_host(8)
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(20))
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

#[derive(Clone, Copy, Debug)]
struct ActiveReservation {
    /// Byte range `[start, end_excl)` covered by an active range write (`None` for sequential).
    byte_range: Option<(u64, u64)>,
}

struct Shared {
    url: String,
    log_host: String,
    log_route: &'static str,
    auth_header: Option<String>,
    acc_root: PathBuf,
    entry_dir: PathBuf,
    meta_path: PathBuf,
    meta: Mutex<CacheMeta>,
    cv: Condvar,
    writer: Mutex<File>,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
    range_mode_aborted: AtomicBool,
    active_range_writers: AtomicUsize,
    worker_running: AtomicBool,
    active_workers: AtomicUsize,
    consecutive_errors: AtomicUsize,
    active_sources: AtomicUsize,
    read_pos: AtomicU64,
    read_chunk: AtomicU64,
    priority_chunk: AtomicI64,
    preempt_ticket: AtomicI64,
    claim_seq: AtomicU64,
    reservation_seq: AtomicU64,
    last_slow_abort_at: Mutex<Option<std::time::Instant>>,
    prefetch_chunks: AtomicU64,
    bytes_per_sec: AtomicU64,
    max_cache_bytes: AtomicU64,
    live_bytes: AtomicU64,
    reserved_bytes: AtomicU64,
    uncommitted_bytes: AtomicU64,
    partial_chunks: Mutex<HashMap<u64, u64>>,
    active_reservations: Mutex<HashMap<u64, ActiveReservation>>,
    status: Arc<StreamCacheStatus>,
}

struct InFlightGuard<'a> {
    shared: &'a Shared,
    start_chunk: u64,
    end_chunk_excl: u64,
    claim_id: u64,
}

impl InFlightGuard<'_> {
    fn shrink_to(&mut self, new_end_excl: u64) {
        if new_end_excl < self.end_chunk_excl {
            if let Ok(mut m) = self.shared.meta.lock() {
                for c in new_end_excl..self.end_chunk_excl {
                    if m.in_flight.get(&c).map(|(id, _)| *id) == Some(self.claim_id) {
                        m.in_flight.remove(&c);
                    }
                }
            }
            self.end_chunk_excl = new_end_excl;
            self.shared.cv.notify_all();
        }
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        if self.end_chunk_excl > self.start_chunk {
            if let Ok(mut m) = self.shared.meta.lock() {
                for c in self.start_chunk..self.end_chunk_excl {
                    if m.in_flight.get(&c).map(|(id, _)| *id) == Some(self.claim_id) {
                        m.in_flight.remove(&c);
                    }
                }
            }
            self.shared.cv.notify_all();
        }
    }
}

struct RangeWriteGuard<'a> {
    shared: &'a Shared,
}

impl<'a> RangeWriteGuard<'a> {
    fn enter(shared: &'a Shared) -> Self {
        shared.active_range_writers.fetch_add(1, Ordering::SeqCst);
        Self { shared }
    }
}

impl Drop for RangeWriteGuard<'_> {
    fn drop(&mut self) {
        self.shared.active_range_writers.fetch_sub(1, Ordering::SeqCst);
        self.shared.cv.notify_all();
    }
}

struct ReserveGuard<'a> {
    shared: &'a Shared,
    id: u64,
    bytes: u64,
    allowed: usize,
    #[cfg(test)]
    fits: bool,
    released: bool,
}

impl ReserveGuard<'_> {
    /// Releases this reservation while the caller already holds `evict_mutex()`, making
    /// committed/partial updates and reservation release visible as one coherent transition.
    fn release_locked(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        if self.bytes == 0 {
            return;
        }
        if let Ok(mut active) = self.shared.active_reservations.lock() {
            active.remove(&self.id);
        }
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

impl Drop for ReserveGuard<'_> {
    fn drop(&mut self) {
        if !self.released && self.bytes > 0 {
            let _evict = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            self.release_locked();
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
    cancel: Arc<AtomicBool>,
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
        let mut wait_started: Option<std::time::Instant> = None;
        loop {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "cache stream dibatalkan",
                ));
            }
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
                    if let Some(started) = wait_started.take() {
                        let wait_ms = started.elapsed().as_millis();
                        if wait_ms >= 100 {
                            crate::diag_log::record(
                                "stream",
                                "cache_wait",
                                &format!(
                                    "route={} host={} chunk={current_chunk} wait_ms={wait_ms} ahead_ms={}",
                                    self.shared.log_route,
                                    self.shared.log_host,
                                    self.status.buffered_ahead_ms.load(Ordering::Relaxed)
                                ),
                            );
                        }
                    }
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
            wait_started.get_or_insert_with(std::time::Instant::now);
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
            // Persist progres chunk di memori sebelum membuka ulang entri yang sama dari disk.
            self.shared.persist_meta();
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
    NotRangeSupported { content_length: Option<u64> },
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

enum RangeOpenError {
    Fatal(anyhow::Error),
    Transient(anyhow::Error),
}

fn open_range_response(
    client: &Client,
    shared: &Shared,
    worker_id: usize,
    start: u64,
    end_inclusive: u64,
    is_probe: bool,
) -> std::result::Result<(FetchOutcome, u128), RangeOpenError> {
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 0..3u64 {
        if shared.stop.load(Ordering::SeqCst) || shared.range_mode_aborted.load(Ordering::SeqCst) {
            return Err(RangeOpenError::Fatal(anyhow!("cache stream dihentikan")));
        }
        let req_started = std::time::Instant::now();
        let batch_bytes = end_inclusive.saturating_sub(start).saturating_add(1);
        let range_timeout = if is_probe {
            Duration::from_secs(STREAM_PROBE_TIMEOUT_SECS)
        } else {
            Duration::from_secs(
                (15 + batch_bytes / (96 * 1024))
                    .clamp(STREAM_MIN_RANGE_TIMEOUT_SECS, STREAM_MAX_RANGE_TIMEOUT_SECS),
            )
        };
        let resp_res = apply_bearer(
            client
                .get(&shared.url)
                .header(RANGE, format!("bytes={start}-{end_inclusive}"))
                .header(ACCEPT_ENCODING, "identity")
                .timeout(range_timeout),
            shared.auth_header.as_deref(),
        )
        .send();
        let ttfb_ms = req_started.elapsed().as_millis();
        match resp_res {
            Ok(resp) => {
                let status = resp.status();
                if status.as_u16() == 206 {
                    let total = parse_total_from_content_range(&resp);
                    return Ok((FetchOutcome::Range { resp, total }, ttfb_ms));
                } else if status.as_u16() == 200 {
                    // Lepas respons 200 yang terikat timeout Range pendek agar fallback sekuensial
                    // dibuka ulang tanpa batas waktu total 12-30 detik.
                    let content_length = resp.content_length();
                    drop(resp);
                    return Ok((FetchOutcome::NotRangeSupported { content_length }, ttfb_ms));
                } else if status.as_u16() == 416 {
                    let total = parse_total_from_content_range(&resp);
                    return Ok((FetchOutcome::Empty { total }, ttfb_ms));
                } else if status.is_server_error() || status.as_u16() == 429 {
                    let msg = format!("HTTP {} saat mengambil range stream", status);
                    crate::diag_log::record(
                        "stream",
                        "range_retry",
                        &format!(
                            "worker={worker_id} route={} host={} range={start}-{end_inclusive} ttfb_ms={ttfb_ms} status={} attempt={}",
                            shared.log_route,
                            shared.log_host,
                            status.as_u16(),
                            attempt + 1
                        ),
                    );
                    last_err = Some(anyhow!(msg));
                } else {
                    crate::diag_log::record(
                        "stream",
                        "range_err",
                        &format!(
                            "worker={worker_id} route={} host={} range={start}-{end_inclusive} ttfb_ms={ttfb_ms} status={} fatal=true",
                            shared.log_route,
                            shared.log_host,
                            status.as_u16()
                        ),
                    );
                    return Err(RangeOpenError::Fatal(anyhow!(
                        "HTTP {} saat mengambil range stream",
                        status
                    )));
                }
            }
            Err(e) => {
                let safe_err = e.without_url();
                crate::diag_log::record(
                    "stream",
                    "range_retry",
                    &format!(
                        "worker={worker_id} route={} host={} range={start}-{end_inclusive} ttfb_ms={ttfb_ms} attempt={} err={safe_err}",
                        shared.log_route,
                        shared.log_host,
                        attempt + 1
                    ),
                );
                last_err = Some(anyhow!(safe_err));
            }
        }
        if shared.stop.load(Ordering::SeqCst) || shared.range_mode_aborted.load(Ordering::SeqCst) {
            return Err(RangeOpenError::Fatal(anyhow!("cache stream dihentikan")));
        }
        thread::sleep(Duration::from_millis(300 * (attempt + 1)));
    }
    Err(RangeOpenError::Transient(
        last_err.unwrap_or_else(|| anyhow!("gagal mengambil range stream")),
    ))
}

fn open_unbounded_sequential_response(client: &Client, shared: &Shared) -> Result<Response> {
    let resp = apply_bearer(
        client
            .get(&shared.url)
            .header(ACCEPT_ENCODING, "identity"),
        shared.auth_header.as_deref(),
    )
    .send()
    .map_err(|e| anyhow!(e.without_url()))
    .and_then(|r| r.error_for_status().map_err(|e| anyhow!(e.without_url())))
    .context("fallback unduhan sekuensial gagal")?;
    Ok(resp)
}

struct RangeStreamStats {
    written: u64,
    chunks_added: usize,
    completed_now: bool,
    preempted: bool,
}

fn slow_socket_min_bps(track_bps: u64, active_writers: usize) -> u64 {
    let effective_bps = if track_bps > 0 {
        track_bps
    } else {
        DEFAULT_BYTES_PER_SEC
    };
    let active_w = (active_writers as u64).max(1);
    (effective_bps.saturating_mul(7) / (10 * active_w)).max(1)
}

fn range_fully_cached(shared: &Shared, start_chunk: u64, batch_end_chunk: u64) -> bool {
    if batch_end_chunk < start_chunk {
        return true;
    }
    shared
        .meta
        .lock()
        .map(|m| (start_chunk..=batch_end_chunk).all(|c| m.chunks.contains(&c)))
        .unwrap_or(false)
}

/// Mengalirkan body respons HTTP 206 ke disk secara progresif per 64 KiB dan langsung
/// menandai chunk 256 KiB begitu lengkap, sehingga decoder terbangun tanpa menunggu
/// seluruh batch 1–4 MiB selesai diunduh.
#[allow(clippy::too_many_arguments)]
fn stream_range_into_cache(
    shared: &Arc<Shared>,
    worker_id: usize,
    claim_id: u64,
    resp: &mut Response,
    start_byte: u64,
    end_inclusive: u64,
    total_hint: u64,
    is_demand: bool,
    mark_range_supported: bool,
    ttfb_ms: u128,
) -> Result<RangeStreamStats> {
    let mut written: u64 = 0;
    let mut chunks_added: usize = 0;
    let mut completed_now = false;
    let mut preempted = false;
    let mut buf = [0u8; 64 * 1024];
    let body_started = std::time::Instant::now();
    let mut last_chunk_at = body_started;
    let mut last_status_at = body_started;
    let start_chunk = start_byte / CHUNK_SIZE;
    let batch_end_chunk = end_inclusive / CHUNK_SIZE;
    let expected_batch_bytes = end_inclusive.saturating_sub(start_byte).saturating_add(1);

    let _range_write_guard = RangeWriteGuard::enter(shared);
    if shared.range_mode_aborted.load(Ordering::SeqCst) {
        return Ok(RangeStreamStats {
            written: 0,
            chunks_added: 0,
            completed_now: false,
            preempted: true,
        });
    }

    if mark_range_supported {
        if let Ok(mut m) = shared.meta.lock() {
            m.supports_range = Some(true);
            if total_hint > 0 && m.total_bytes == 0 {
                m.total_bytes = total_hint;
            }
            shared.status.range_supported.store(true, Ordering::Relaxed);
        }
        // Bangunkan worker paralel lainnya begitu header 206 + total_bytes tersedia.
        shared.cv.notify_all();
    }

    loop {
        if shared.stop.load(Ordering::SeqCst) || shared.range_mode_aborted.load(Ordering::SeqCst) {
            break;
        }
        // Preempt hanya bila priority chunk berada DI LUAR batch ini [start_chunk, batch_end_chunk],
        // belum di-cache, belum sedang diunduh worker lain, dan hanya 1 worker yang mengambil tiket preempt.
        if !mark_range_supported {
            let p = shared.priority_chunk.load(Ordering::Relaxed);
            if p >= 0 {
                let pu = p as u64;
                if pu < start_chunk || pu > batch_end_chunk {
                    let (already_cached, fresh_in_flight) = shared
                        .meta
                        .lock()
                        .map(|m| {
                            let fresh = m
                                .in_flight
                                .get(&pu)
                                .map(|(_, since)| since.elapsed() < STRAGGLER_HEDGE_DELAY)
                                .unwrap_or(false);
                            (m.chunks.contains(&pu), fresh)
                        })
                        .unwrap_or((false, false));
                    if already_cached {
                        let _ = shared.priority_chunk.compare_exchange(
                            p,
                            -1,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    } else if !fresh_in_flight {
                        let ticket = shared.preempt_ticket.load(Ordering::Relaxed);
                        if ticket != p
                            && shared
                                .preempt_ticket
                                .compare_exchange(ticket, p, Ordering::SeqCst, Ordering::Relaxed)
                                .is_ok()
                        {
                            preempted = true;
                            break;
                        }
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
        let read_started = std::time::Instant::now();
        let n = match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                crate::diag_log::record(
                    "stream",
                    "range_read_err",
                    &format!(
                        "worker={worker_id} route={} host={} range={start_byte}-{end_inclusive} written={written} chunks_added={chunks_added} elapsed_ms={} err={e}",
                        shared.log_route,
                        shared.log_host,
                        body_started.elapsed().as_millis()
                    ),
                );
                if chunks_added > 0 || range_fully_cached(shared, start_chunk, batch_end_chunk) {
                    // Chunk penuh yang sudah masuk (atau sudah diselamatkan hedge) tetap dipakai.
                    preempted = range_fully_cached(shared, start_chunk, batch_end_chunk);
                    break;
                }
                return Err(anyhow!(e));
            }
        };
        let read_elapsed = read_started.elapsed();

        let offset = start_byte.saturating_add(written);
        let mut write_guard = acquire_range_write_budget(
            shared,
            offset,
            n as u64,
            is_demand && written < CHUNK_SIZE,
        );
        let allowed = write_guard.allowed;

        if allowed == 0 {
            drop(write_guard);
            break;
        }

        if shared.range_mode_aborted.load(Ordering::SeqCst) {
            drop(write_guard);
            preempted = true;
            break;
        }
        if let Err(e) = write_at(shared, offset, &buf[..allowed]) {
            drop(write_guard);
            return Err(e);
        }
        written = written.saturating_add(allowed as u64);

        let (added_now, remaining_already_cached) = {
            // Publish committed chunks, partial bytes, and reservation release as one atomic
            // accounting transition under `evict_mutex()` (no I/O held under this lock).
            let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let mut m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => {
                    write_guard.release_locked();
                    return Err(anyhow!("lock meta cache poisoned"));
                }
            };
            if shared.range_mode_aborted.load(Ordering::SeqCst) || m.supports_range == Some(false) {
                write_guard.release_locked();
                drop(m);
                drop(_evict_guard);
                preempted = true;
                break;
            }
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
            let rest_cached = !reached_eof
                && cur_chunk <= batch_end_chunk
                && (cur_chunk..=batch_end_chunk).all(|c| m.chunks.contains(&c));
            // Segarkan timestamp progres pada sisa chunk milik klaim ini begitu chunk penuh
            // tersimpan agar batch sehat (7-14 Mbps) tidak memicu hedge duplikat, sementara
            // soket straggler (> 1.5 dtk/chunk) tetap terdeteksi macet.
            if added > 0 && cur_chunk <= batch_end_chunk {
                let now = std::time::Instant::now();
                for c in cur_chunk..=batch_end_chunk {
                    if let Some((id, ts)) = m.in_flight.get_mut(&c) {
                        if *id == claim_id {
                            *ts = now;
                        }
                    }
                }
            }
            write_guard.release_locked();
            (added, rest_cached)
        };
        drop(write_guard);

        let chunk_elapsed = last_chunk_at.elapsed();
        if added_now > 0 || completed_now {
            chunks_added += added_now;
            if added_now > 0 {
                last_chunk_at = std::time::Instant::now();
            }
            shared.cv.notify_all();
            if last_status_at.elapsed() >= Duration::from_millis(250) {
                last_status_at = std::time::Instant::now();
                shared.update_buffered_status();
            }
        }
        if remaining_already_cached {
            preempted = true;
            break;
        }
        // Deteksi soket TCP yang melambat jauh di bawah jatah per-soket setelah minimal 1 chunk
        // penuh tersimpan: putus soket ini agar koneksi baru yang cepat melanjutkan.
        if !mark_range_supported
            && chunks_added > 0
            && written.saturating_add(CHUNK_SIZE) < expected_batch_bytes
            && body_started.elapsed() >= SLOW_SOCKET_CHECK_AFTER
        {
            let elapsed_secs = body_started.elapsed().as_secs_f64().max(0.001);
            let avg_bps = (written as f64 / elapsed_secs) as u64;
            let track_bps = shared.bytes_per_sec.load(Ordering::Relaxed);
            let active_w = shared.active_range_writers.load(Ordering::Relaxed);
            let min_bps = slow_socket_min_bps(track_bps, active_w);
            let stalled_chunk =
                chunk_elapsed >= SLOW_CHUNK_MAX_DURATION || read_elapsed >= SLOW_CHUNK_MAX_DURATION;
            if avg_bps < min_bps || stalled_chunk {
                let allow_abort = shared
                    .last_slow_abort_at
                    .lock()
                    .map(|mut g| {
                        let ok = g
                            .map(|prev| prev.elapsed() >= SLOW_ABORT_COOLDOWN)
                            .unwrap_or(true);
                        if ok {
                            *g = Some(std::time::Instant::now());
                        }
                        ok
                    })
                    .unwrap_or(false);
                if allow_abort {
                    crate::diag_log::record(
                        "stream",
                        "range_slow_abort",
                        &format!(
                            "worker={worker_id} route={} host={} range={start_byte}-{end_inclusive} written={written} chunks_added={chunks_added} avg_kbps={} min_kbps={}",
                            shared.log_route,
                            shared.log_host,
                            (avg_bps * 8) / 1000,
                            (min_bps * 8) / 1000
                        ),
                    );
                    preempted = true;
                    break;
                }
            }
        }
        if allowed < n {
            break;
        }
    }

    let body_ms = body_started.elapsed().as_millis();
    let total_ms = ttfb_ms.saturating_add(body_ms);
    let kbps = if total_ms > 0 {
        ((written as u128).saturating_mul(8) / total_ms) as u64
    } else {
        0
    };
    if !preempted
        && !shared.stop.load(Ordering::SeqCst)
        && (ttfb_ms >= 500 || total_ms >= 2500 || (written >= CHUNK_SIZE && kbps < 2500))
    {
        crate::diag_log::record(
            "stream",
            "range_slow",
            &format!(
                "worker={worker_id} route={} host={} range={start_byte}-{end_inclusive} bytes={written} ttfb_ms={ttfb_ms} total_ms={total_ms} kbps={kbps}",
                shared.log_route, shared.log_host
            ),
        );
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
#[allow(clippy::too_many_arguments)]
fn fetch_and_stream_range(
    client: &Client,
    shared: &Arc<Shared>,
    worker_id: usize,
    claim_id: u64,
    start_byte: u64,
    end_inclusive: u64,
    is_demand: bool,
    mark_range_supported: bool,
) -> std::result::Result<RangeFetchResult, RangeOpenError> {
    let start_chunk = start_byte / CHUNK_SIZE;
    let batch_end_chunk = end_inclusive / CHUNK_SIZE;
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 0..3u64 {
        if shared.stop.load(Ordering::SeqCst)
            || shared.range_mode_aborted.load(Ordering::SeqCst)
            || (!mark_range_supported && range_fully_cached(shared, start_chunk, batch_end_chunk))
        {
            return Ok(RangeFetchResult::Streamed(RangeStreamStats {
                written: 0,
                chunks_added: 0,
                completed_now: false,
                preempted: true,
            }));
        }
        match open_range_response(
            client,
            shared,
            worker_id,
            start_byte,
            end_inclusive,
            mark_range_supported,
        )? {
            (FetchOutcome::Range { mut resp, total }, ttfb_ms) => {
                match stream_range_into_cache(
                    shared,
                    worker_id,
                    claim_id,
                    &mut resp,
                    start_byte,
                    end_inclusive,
                    total,
                    is_demand,
                    mark_range_supported,
                    ttfb_ms,
                ) {
                    Ok(stats) => return Ok(RangeFetchResult::Streamed(stats)),
                    Err(e) => {
                        if !mark_range_supported
                            && range_fully_cached(shared, start_chunk, batch_end_chunk)
                        {
                            return Ok(RangeFetchResult::Streamed(RangeStreamStats {
                                written: 0,
                                chunks_added: 0,
                                completed_now: false,
                                preempted: true,
                            }));
                        }
                        last_err = Some(e);
                        if attempt < 2
                            && !shared.stop.load(Ordering::SeqCst)
                            && !shared.range_mode_aborted.load(Ordering::SeqCst)
                        {
                            thread::sleep(Duration::from_millis(300 * (attempt + 1)));
                        }
                    }
                }
            }
            (FetchOutcome::Empty { total }, _) => return Ok(RangeFetchResult::Empty { total }),
            (FetchOutcome::NotRangeSupported { content_length }, _) => {
                return Ok(RangeFetchResult::NotRangeSupported { content_length })
            }
        }
    }
    Err(RangeOpenError::Transient(
        last_err.unwrap_or_else(|| anyhow!("gagal mengalirkan range stream")),
    ))
}

enum RangeFetchResult {
    Streamed(RangeStreamStats),
    Empty { total: u64 },
    NotRangeSupported { content_length: Option<u64> },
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
        let mut write_guard = acquire_sequential_write_budget(shared, n as u64);
        if let Err(e) = write_at(shared, written, &buf[..n]) {
            drop(write_guard);
            shared.uncommitted_bytes.store(0, Ordering::Relaxed);
            return Err(e);
        }
        written = next_written;
        {
            let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let mut m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => {
                    write_guard.release_locked();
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
            write_guard.release_locked();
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

fn spawn_workers(shared: Arc<Shared>, initial_seq: Option<Response>) {
    let worker_count = if initial_seq.is_some() {
        1
    } else {
        PARALLEL_RANGE_WORKERS
    };
    shared.worker_running.store(true, Ordering::SeqCst);
    shared.active_workers.fetch_add(worker_count, Ordering::SeqCst);
    let mut seq = initial_seq;
    for worker_id in 0..worker_count {
        let sh = shared.clone();
        let w_seq = if worker_id == 0 { seq.take() } else { None };
        let spawn_res = thread::Builder::new()
            .name(format!("banksal-stream-cache-{worker_id}"))
            .spawn(move || {
                let res = run_worker(&sh, worker_id, w_seq);
                if let Err(err) = res {
                    crate::diag_log::record(
                        "stream",
                        "worker_err",
                        &format!(
                            "worker={worker_id} route={} host={} err={err}",
                            sh.log_route, sh.log_host
                        ),
                    );
                    if let Ok(mut guard) = sh.error.lock() {
                        if guard.is_none() {
                            *guard = Some(err.to_string());
                        }
                    }
                    sh.stop.store(true, Ordering::SeqCst);
                }
                sh.cv.notify_all();
                let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
                let remaining = sh
                    .active_workers
                    .fetch_sub(1, Ordering::SeqCst)
                    .saturating_sub(1);
                if remaining == 0 {
                    sh.uncommitted_bytes.store(0, Ordering::Relaxed);
                    sh.clear_partial_chunks();
                    sh.stop.store(true, Ordering::SeqCst);
                    sh.persist_meta();
                    sh.worker_running.store(false, Ordering::SeqCst);
                    sh.cv.notify_all();
                    if sh.active_sources.load(Ordering::SeqCst) == 0 {
                        remove_active_if_same(&sh.entry_dir, &sh);
                        enforce_limit_locked(&sh.acc_root, current_max_bytes(&sh), None, 0, true);
                    }
                }
            });
        if spawn_res.is_err() {
            let _evict_guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let remaining = shared
                .active_workers
                .fetch_sub(1, Ordering::SeqCst)
                .saturating_sub(1);
            if remaining == 0 {
                shared.worker_running.store(false, Ordering::SeqCst);
            }
        }
    }
}

fn run_worker(shared: &Arc<Shared>, worker_id: usize, initial_seq: Option<Response>) -> Result<()> {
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
        let (supports_range, completed) = {
            let m = match shared.meta.lock() {
                Ok(g) => g,
                Err(_) => return Ok(()),
            };
            (m.supports_range, m.completed)
        };
        if completed {
            return Ok(());
        }

        match supports_range {
            None => {
                if worker_id != 0 {
                    let guard = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    if guard.supports_range.is_none()
                        && !guard.completed
                        && !shared.stop.load(Ordering::SeqCst)
                    {
                        let _ = shared
                            .cv
                            .wait_timeout(guard, Duration::from_millis(200))
                            .map_err(|_| anyhow!("lock meta cache poisoned"))?;
                    }
                    continue;
                }
                // Probe awal oleh worker 0: minta 1 MiB pertama (dibatasi max_cache_bytes) secara streaming per chunk.
                let probe_bytes = INITIAL_FETCH_BYTES
                    .min(current_max_bytes(shared))
                    .max(CHUNK_SIZE);
                let probe_chunks = chunk_count(probe_bytes, CHUNK_SIZE);
                let probe_claim_id = shared.claim_seq.fetch_add(1, Ordering::Relaxed) + 1;
                let probe_now = std::time::Instant::now();
                {
                    let mut m = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    for c in 0..probe_chunks {
                        m.in_flight.insert(c, (probe_claim_id, probe_now));
                    }
                }
                let _probe_guard = InFlightGuard {
                    shared,
                    start_chunk: 0,
                    end_chunk_excl: probe_chunks,
                    claim_id: probe_claim_id,
                };
                match fetch_and_stream_range(
                    client,
                    shared,
                    worker_id,
                    probe_claim_id,
                    0,
                    probe_bytes - 1,
                    true,
                    true,
                ) {
                    Ok(RangeFetchResult::Streamed(_stats)) => {
                        shared.consecutive_errors.store(0, Ordering::Relaxed);
                        shared.persist_meta();
                        last_persist_at = std::time::Instant::now();
                        chunks_since_persist = 0;
                    }
                    Ok(RangeFetchResult::Empty { total }) => {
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
                    Ok(RangeFetchResult::NotRangeSupported { content_length }) => {
                        drop(_probe_guard);
                        shared.range_mode_aborted.store(true, Ordering::SeqCst);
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
                        shared.cv.notify_all();
                        if let Ok(mut w) = shared.writer.lock() {
                            let _ = w.set_len(0);
                            let _ = w.seek(SeekFrom::Start(0));
                        }
                        shared.persist_meta();
                        let resp = open_unbounded_sequential_response(client, shared)?;
                        return sequential_fill(shared, resp);
                    }
                    Err(RangeOpenError::Fatal(e)) | Err(RangeOpenError::Transient(e)) => {
                        return Err(e);
                    }
                }
            }
            Some(false) => {
                if worker_id != 0 {
                    return Ok(());
                }
                // Server tidak mendukung Range: fallback unduhan sekuensial penuh tanpa timeout Range pendek.
                shared.range_mode_aborted.store(true, Ordering::SeqCst);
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
                let resp = open_unbounded_sequential_response(client, shared)?;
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
                    if m.completed {
                        return Ok(());
                    }
                    let total = m.total_bytes;
                    let total_chunks = if total > 0 {
                        chunk_count(total, m.chunk_size)
                    } else {
                        u64::MAX
                    };
                    let mut start: Option<u64> = None;
                    let mut from_priority = false;
                    let mut is_hedge = false;
                    let p = shared.priority_chunk.load(Ordering::Relaxed);
                    if p >= 0 {
                        let pu = p as u64;
                        if m.chunks.contains(&pu) || pu >= total_chunks {
                            let _ = shared.priority_chunk.compare_exchange(
                                p,
                                -1,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            );
                            let _ = shared.preempt_ticket.compare_exchange(
                                p,
                                -1,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            );
                        } else {
                            let stale_in_flight = m
                                .in_flight
                                .get(&pu)
                                .map(|(_, since)| since.elapsed() >= STRAGGLER_HEDGE_DELAY);
                            let can_claim = match stale_in_flight {
                                None => true,
                                Some(true) => true,
                                Some(false) => false,
                            };
                            if can_claim
                                && shared
                                    .priority_chunk
                                    .compare_exchange(p, -1, Ordering::SeqCst, Ordering::Relaxed)
                                    .is_ok()
                            {
                                let _ = shared.preempt_ticket.compare_exchange(
                                    p,
                                    -1,
                                    Ordering::Relaxed,
                                    Ordering::Relaxed,
                                );
                                start = Some(pu);
                                from_priority = true;
                                is_hedge = stale_in_flight == Some(true);
                            }
                        }
                    }
                    if start.is_none() {
                        let mut c = read_chunk;
                        while c < window_end
                            && (m.chunks.contains(&c) || m.in_flight.contains_key(&c))
                        {
                            c += 1;
                        }
                        if c < window_end && c < total_chunks {
                            // Hysteresis prefetch latar: tunggu celah minimal agar batch paralel efisien.
                            let covered_ahead = c.saturating_sub(read_chunk);
                            let missing_in_window = window_end.saturating_sub(c);
                            let min_refill = (prefetch / 4).clamp(1, 8);
                            let hits_eof = window_end >= total_chunks;
                            if covered_ahead >= 2 && missing_in_window < min_refill && !hits_eof {
                                start = None;
                            } else {
                                start = Some(c);
                            }
                        }
                    }
                    match start {
                        None => None,
                        Some(start) => {
                            // Worker URLs dibatasi 2 MiB per worker agar 2-3 koneksi TCP paralel membagi
                            // jendela tanpa 1 soket lambat menyandera 16 chunk sekaligus.
                            // Hedged rescue memfokuskan batch 1 MiB agar chunk prioritas pulih cepat.
                            let per_worker_batch = (prefetch / PARALLEL_RANGE_WORKERS as u64)
                                .clamp(DEFAULT_BATCH_CHUNKS, 8);
                            let limit_end = if is_hedge {
                                start.saturating_add(DEFAULT_BATCH_CHUNKS)
                            } else if let Some(wc) = worker_batch_chunks {
                                start.saturating_add(wc.min(WORKER_PARALLEL_BATCH_CHUNKS))
                            } else if start >= window_end {
                                start.saturating_add(DEFAULT_BATCH_CHUNKS)
                            } else {
                                start
                                    .saturating_add(per_worker_batch)
                                    .max(start + 1)
                            };
                            let mut end = start;
                            while end < start + MAX_BATCH_CHUNKS {
                                if end != start {
                                    if m.chunks.contains(&end) {
                                        break;
                                    }
                                    if let Some((_, since)) = m.in_flight.get(&end) {
                                        if !is_hedge || since.elapsed() < STRAGGLER_HEDGE_DELAY {
                                            break;
                                        }
                                    }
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
                                let claim_id = shared.claim_seq.fetch_add(1, Ordering::Relaxed) + 1;
                                let now = std::time::Instant::now();
                                for c in start..end {
                                    m.in_flight.insert(c, (claim_id, now));
                                }
                                Some((start, end, start_byte, end_byte - 1, from_priority, is_hedge, claim_id))
                            }
                        }
                    }
                };

                let Some((
                    start_chunk,
                    end_chunk_excl,
                    start_byte,
                    mut end_inclusive,
                    from_priority,
                    is_hedge,
                    claim_id,
                )) = chosen
                else {
                    shared.update_buffered_status();
                    let guard = match shared.meta.lock() {
                        Ok(g) => g,
                        Err(_) => return Ok(()),
                    };
                    if guard.completed || shared.stop.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    let _ = shared
                        .cv
                        .wait_timeout(guard, Duration::from_millis(250))
                        .map_err(|_| anyhow!("lock meta cache poisoned"))?;
                    continue;
                };

                if is_hedge {
                    crate::diag_log::record(
                        "stream",
                        "range_hedge",
                        &format!(
                            "worker={worker_id} route={} host={} chunk={start_chunk} end_chunk={}",
                            shared.log_route,
                            shared.log_host,
                            end_chunk_excl.saturating_sub(1)
                        ),
                    );
                }

                let mut in_flight_guard = InFlightGuard {
                    shared,
                    start_chunk,
                    end_chunk_excl,
                    claim_id,
                };

                let is_start_demand = from_priority || start_chunk <= read_chunk.saturating_add(1);
                match admit_range_batch(shared, start_byte, end_inclusive, is_start_demand) {
                    Some(admitted_end) => {
                        if admitted_end < end_inclusive {
                            end_inclusive = admitted_end;
                            let new_end_excl = (end_inclusive / CHUNK_SIZE) + 1;
                            in_flight_guard.shrink_to(new_end_excl);
                        }
                    }
                    None => {
                        drop(in_flight_guard);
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

                let req_end_chunk = end_inclusive / CHUNK_SIZE;
                match fetch_and_stream_range(
                    client,
                    shared,
                    worker_id,
                    claim_id,
                    start_byte,
                    end_inclusive,
                    is_start_demand,
                    false,
                ) {
                    Ok(RangeFetchResult::Streamed(stats)) => {
                        drop(in_flight_guard);
                        if stats.chunks_added > 0 {
                            shared.consecutive_errors.store(0, Ordering::Relaxed);
                        }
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
                    Ok(RangeFetchResult::Empty { total }) => {
                        drop(in_flight_guard);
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
                    Ok(RangeFetchResult::NotRangeSupported { content_length }) => {
                        drop(in_flight_guard);
                        // Hentikan seluruh writer Range paralel terlebih dahulu dan tunggu hingga
                        // benar-benar selesai sebelum memotong data.bin untuk mode sekuensial.
                        let became_seq_owner = {
                            let mut m = match shared.meta.lock() {
                                Ok(g) => g,
                                Err(_) => return Ok(()),
                            };
                            if m.supports_range == Some(false) {
                                false
                            } else {
                                shared.range_mode_aborted.store(true, Ordering::SeqCst);
                                m.supports_range = Some(false);
                                if let Some(len) = content_length {
                                    m.total_bytes = len;
                                }
                                m.chunks.clear();
                                shared.live_bytes.store(0, Ordering::Relaxed);
                                shared.clear_partial_chunks();
                                shared.status.range_supported.store(false, Ordering::Relaxed);
                                true
                            }
                        };
                        shared.cv.notify_all();
                        if !became_seq_owner {
                            return Ok(());
                        }
                        {
                            let mut guard = match shared.meta.lock() {
                                Ok(g) => g,
                                Err(_) => return Ok(()),
                            };
                            while shared.active_range_writers.load(Ordering::SeqCst) > 0
                                && !shared.stop.load(Ordering::SeqCst)
                            {
                                guard = shared
                                    .cv
                                    .wait_timeout(guard, Duration::from_millis(50))
                                    .map_err(|_| anyhow!("lock meta cache poisoned"))?
                                    .0;
                            }
                            if shared.stop.load(Ordering::SeqCst) {
                                return Ok(());
                            }
                            guard.chunks.clear();
                            shared.live_bytes.store(0, Ordering::Relaxed);
                            shared.clear_partial_chunks();
                        }
                        if let Ok(mut w) = shared.writer.lock() {
                            let _ = w.set_len(0);
                            let _ = w.seek(SeekFrom::Start(0));
                        }
                        shared.persist_meta();
                        let resp = open_unbounded_sequential_response(client, shared)?;
                        return sequential_fill(shared, resp);
                    }
                    Err(RangeOpenError::Fatal(e)) => {
                        drop(in_flight_guard);
                        if shared.range_mode_aborted.load(Ordering::SeqCst)
                            || range_fully_cached(shared, start_chunk, req_end_chunk)
                        {
                            continue;
                        }
                        return Err(e);
                    }
                    Err(RangeOpenError::Transient(e)) => {
                        drop(in_flight_guard);
                        if shared.range_mode_aborted.load(Ordering::SeqCst)
                            || range_fully_cached(shared, start_chunk, req_end_chunk)
                        {
                            continue;
                        }
                        let errs = shared.consecutive_errors.fetch_add(1, Ordering::SeqCst) + 1;
                        crate::diag_log::record(
                            "stream",
                            "range_err",
                            &format!(
                                "worker={worker_id} route={} host={} range={start_byte}-{end_inclusive} consecutive={errs} err={e}",
                                shared.log_route, shared.log_host
                            ),
                        );
                        if errs >= MAX_CONSECUTIVE_WORKER_ERRORS
                            || shared.stop.load(Ordering::SeqCst)
                        {
                            return Err(e);
                        }
                        thread::sleep(Duration::from_millis(250));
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
    let cached_chunks = meta.chunks.len();
    let total_bytes = meta.total_bytes;
    let (log_host, log_route) = crate::diag_log::sanitize_url_for_log(url);
    let shared = Arc::new(Shared {
        url: url.to_string(),
        log_host: log_host.clone(),
        log_route,
        auth_header,
        acc_root: acc_root.to_path_buf(),
        entry_dir: entry_dir.to_path_buf(),
        meta_path: meta_path.to_path_buf(),
        meta: Mutex::new(meta),
        cv: Condvar::new(),
        writer: Mutex::new(writer),
        error: Mutex::new(None),
        stop: AtomicBool::new(false),
        range_mode_aborted: AtomicBool::new(false),
        active_range_writers: AtomicUsize::new(0),
        worker_running: AtomicBool::new(false),
        active_workers: AtomicUsize::new(0),
        consecutive_errors: AtomicUsize::new(0),
        active_sources: AtomicUsize::new(1),
        read_pos: AtomicU64::new(0),
        read_chunk: AtomicU64::new(0),
        priority_chunk: AtomicI64::new(-1),
        preempt_ticket: AtomicI64::new(-1),
        claim_seq: AtomicU64::new(0),
        reservation_seq: AtomicU64::new(0),
        last_slow_abort_at: Mutex::new(None),
        prefetch_chunks: AtomicU64::new(prefetch_chunks),
        bytes_per_sec: AtomicU64::new(bps),
        max_cache_bytes: AtomicU64::new(max_bytes),
        live_bytes: AtomicU64::new(init_live_bytes),
        reserved_bytes: AtomicU64::new(0),
        uncommitted_bytes: AtomicU64::new(0),
        partial_chunks: Mutex::new(HashMap::new()),
        active_reservations: Mutex::new(HashMap::new()),
        status,
    });

    let should_spawn = {
        let m = shared.meta.lock().map_err(|_| anyhow!("lock meta cache poisoned"))?;
        !m.completed
    };
    crate::diag_log::record(
        "stream",
        "open",
        &format!(
            "route={log_route} host={log_host} prefetch_secs={} prefetch_chunks={prefetch_chunks} bps={bps} workers={} cached_chunks={cached_chunks} total_bytes={total_bytes}",
            config.prefetch_secs,
            if should_spawn { PARALLEL_RANGE_WORKERS } else { 0 }
        ),
    );
    shared.persist_meta();
    if should_spawn {
        spawn_workers(shared.clone(), None);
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
    let (src, _cancel) =
        open_cached_source_with_auth_and_cancel(url, config, expected_bytes_per_sec, status, auth_header)?;
    Ok(src)
}

/// Varian lengkap yang juga mengembalikan `StreamCancelHandle` untuk memutus `read()` secara instan
/// ketika pengguna mengganti track sebelum request jaringan selesai.
pub fn open_cached_source_with_auth_and_cancel(
    url: &str,
    config: &StreamCacheConfig,
    expected_bytes_per_sec: Option<u64>,
    status: Arc<StreamCacheStatus>,
    auth_header: Option<String>,
) -> Result<(Box<dyn MediaSource>, StreamCancelHandle)> {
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
    let cancel = Arc::new(AtomicBool::new(false));
    let weak_shared = Arc::downgrade(&shared);
    let cancel_handle = StreamCancelHandle {
        cancel: cancel.clone(),
        notify: Arc::new(move || {
            if let Some(sh) = weak_shared.upgrade() {
                sh.cv.notify_all();
            }
        }),
    };
    Ok((
        Box::new(CachedStreamSource {
            reader,
            pos: 0,
            shared,
            status: source_status,
            cancel,
        }),
        cancel_handle,
    ))
}

/// Returns how many bytes in `[start, end_excl)` are not covered by any interval in `intervals`.
fn uncovered_bytes_in_range(start: u64, end_excl: u64, intervals: &[(u64, u64)]) -> u64 {
    if end_excl <= start {
        return 0;
    }
    let mut clipped: Vec<(u64, u64)> = intervals
        .iter()
        .filter_map(|&(a, b)| {
            let s = a.max(start);
            let e = b.min(end_excl);
            (e > s).then_some((s, e))
        })
        .collect();
    if clipped.is_empty() {
        return end_excl - start;
    }
    clipped.sort_unstable_by_key(|&(s, _)| s);
    let mut covered = 0u64;
    let mut cur_s = clipped[0].0;
    let mut cur_e = clipped[0].1;
    for (s, e) in clipped.into_iter().skip(1) {
        if s <= cur_e {
            cur_e = cur_e.max(e);
        } else {
            covered = covered.saturating_add(cur_e - cur_s);
            cur_s = s;
            cur_e = e;
        }
    }
    covered = covered.saturating_add(cur_e - cur_s);
    (end_excl - start).saturating_sub(covered)
}

/// Uncached, unreserved bytes still needed for the immediate demand window
/// (`read_chunk..=read_chunk+1` plus any active `priority_chunk`) outside `candidate_range`.
/// Must be called while holding `evict_mutex()` so committed, partial, and active reservation
/// state is observed as a coherent snapshot.
fn pending_demand_bytes_locked(
    shared: &Shared,
    read_chunk: u64,
    prio: i64,
    candidate_range: Option<(u64, u64)>,
) -> u64 {
    let m = match shared.meta.lock() {
        Ok(g) => g,
        Err(_) => return 0,
    };
    let total = m.total_bytes;
    let chunk_size = m.chunk_size.max(1);
    let max_chunk = if total > 0 {
        total.div_ceil(chunk_size).saturating_sub(1)
    } else {
        read_chunk.saturating_add(1)
    };
    let end_chunk = read_chunk.saturating_add(1).min(max_chunk);
    let partials = shared.partial_chunks.lock().ok();
    let active_ranges: Vec<(u64, u64)> = shared
        .active_reservations
        .lock()
        .map(|res| res.values().filter_map(|r| r.byte_range).collect())
        .unwrap_or_default();

    let chunk_need = |c: u64| -> u64 {
        if m.chunks.contains(&c) {
            return 0;
        }
        let chunk_start = c.saturating_mul(chunk_size);
        if total > 0 && chunk_start >= total {
            return 0;
        }
        let chunk_end = if total > 0 {
            ((c + 1).saturating_mul(chunk_size)).min(total)
        } else {
            (c + 1).saturating_mul(chunk_size)
        };
        if chunk_end <= chunk_start {
            return 0;
        }
        let mut covered: Vec<(u64, u64)> = Vec::with_capacity(active_ranges.len() + 2);
        if let Some(partial) = partials.as_ref().and_then(|p| p.get(&c).copied()) {
            if partial > 0 {
                covered.push((chunk_start, chunk_start.saturating_add(partial).min(chunk_end)));
            }
        }
        for &(s, e) in &active_ranges {
            if e > chunk_start && s < chunk_end {
                covered.push((s, e));
            }
        }
        if let Some((cs, ce)) = candidate_range {
            if ce > chunk_start && cs < chunk_end {
                covered.push((cs, ce));
            }
        }
        uncovered_bytes_in_range(chunk_start, chunk_end, &covered)
    };

    let mut need = 0u64;
    for c in read_chunk..=end_chunk {
        need = need.saturating_add(chunk_need(c));
    }
    if prio >= 0 {
        let p = prio as u64;
        if p < read_chunk || p > end_chunk {
            need = need.saturating_add(chunk_need(p));
        }
    }
    need
}

/// Admits or trims a candidate Range batch `[start_byte, end_inclusive]` under `evict_mutex()`,
/// charging the exact union of candidate bytes and remaining unreserved demand bytes so valid
/// inactive entries are not evicted due to double-counting.
fn admit_range_batch(
    shared: &Shared,
    start_byte: u64,
    end_inclusive: u64,
    is_start_demand: bool,
) -> Option<u64> {
    let _guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let max_bytes = current_max_bytes(shared);
    let read_chunk = shared.read_chunk.load(Ordering::Relaxed);
    let prio = shared.priority_chunk.load(Ordering::Relaxed);
    let end_excl = end_inclusive.saturating_add(1);
    let batch_bytes = end_excl.saturating_sub(start_byte);
    let demand_outside =
        pending_demand_bytes_locked(shared, read_chunk, prio, Some((start_byte, end_excl)));
    let (fits, raw_free) = enforce_limit_locked(
        &shared.acc_root,
        max_bytes,
        Some(&shared.entry_dir),
        batch_bytes.saturating_add(demand_outside),
        false,
    );
    if fits {
        return Some(end_inclusive);
    }

    let total_chunks = batch_bytes.div_ceil(CHUNK_SIZE).max(1);
    for k in (1..=total_chunks).rev() {
        let cand_end_excl = start_byte
            .saturating_add(k.saturating_mul(CHUNK_SIZE))
            .min(end_excl);
        let cand_bytes = cand_end_excl.saturating_sub(start_byte);
        let cand_demand_outside =
            pending_demand_bytes_locked(shared, read_chunk, prio, Some((start_byte, cand_end_excl)));
        if cand_bytes.saturating_add(cand_demand_outside) <= raw_free {
            return Some(cand_end_excl.saturating_sub(1));
        }
    }

    if is_start_demand {
        let first_chunk_end = start_byte
            .saturating_add(CHUNK_SIZE)
            .min(end_excl)
            .saturating_sub(1);
        Some(first_chunk_end)
    } else {
        None
    }
}

fn acquire_range_write_budget<'a>(
    shared: &'a Shared,
    offset: u64,
    reserve_bytes: u64,
    is_first_chunk_demand: bool,
) -> ReserveGuard<'a> {
    let _guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let read_chunk = shared.read_chunk.load(Ordering::Relaxed);
    let prio = shared.priority_chunk.load(Ordering::Relaxed);
    let write_chunk = offset / CHUNK_SIZE;
    let chunk_is_demand = is_first_chunk_demand
        || (write_chunk >= read_chunk && write_chunk <= read_chunk.saturating_add(1))
        || (prio >= 0 && write_chunk == prio as u64);

    let end_excl = offset.saturating_add(reserve_bytes);
    let demand_outside =
        pending_demand_bytes_locked(shared, read_chunk, prio, Some((offset, end_excl)));
    let (raw_fits, raw_free_before) = enforce_limit_locked(
        &shared.acc_root,
        current_max_bytes(shared),
        Some(&shared.entry_dir),
        reserve_bytes.saturating_add(demand_outside),
        false,
    );
    let free_after_demand = raw_free_before.saturating_sub(demand_outside);
    let fits = raw_fits && free_after_demand >= reserve_bytes;
    let allowed = if fits {
        reserve_bytes
    } else if chunk_is_demand {
        let demand_rem = CHUNK_SIZE.saturating_sub(offset % CHUNK_SIZE);
        reserve_bytes.min(demand_rem.max(free_after_demand))
    } else {
        free_after_demand.min(reserve_bytes)
    };

    let id = shared.reservation_seq.fetch_add(1, Ordering::Relaxed) + 1;
    if allowed > 0 {
        if let Ok(mut active) = shared.active_reservations.lock() {
            active.insert(
                id,
                ActiveReservation {
                    byte_range: Some((offset, offset.saturating_add(allowed))),
                },
            );
        }
        shared.reserved_bytes.fetch_add(allowed, Ordering::SeqCst);
    }
    ReserveGuard {
        shared,
        id,
        bytes: allowed,
        allowed: allowed as usize,
        #[cfg(test)]
        fits,
        released: false,
    }
}

fn acquire_sequential_write_budget<'a>(shared: &'a Shared, reserve_bytes: u64) -> ReserveGuard<'a> {
    let _guard = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let (fits, _) = enforce_limit_locked(
        &shared.acc_root,
        current_max_bytes(shared),
        Some(&shared.entry_dir),
        reserve_bytes,
        false,
    );
    let _ = fits;
    let id = shared.reservation_seq.fetch_add(1, Ordering::Relaxed) + 1;
    if reserve_bytes > 0 {
        if let Ok(mut active) = shared.active_reservations.lock() {
            active.insert(id, ActiveReservation { byte_range: None });
        }
        shared.reserved_bytes.fetch_add(reserve_bytes, Ordering::SeqCst);
    }
    ReserveGuard {
        shared,
        id,
        bytes: reserve_bytes,
        allowed: reserve_bytes as usize,
        #[cfg(test)]
        fits,
        released: false,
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
                in_flight: HashMap::new(),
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
                in_flight: HashMap::new(),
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
                in_flight: HashMap::new(),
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
    fn prefetch_reserves_budget_for_delayed_demand_chunk() {
        let payload = Arc::new(test_payload(3 * 1024 * 1024)); // 3 MiB = 12 chunks
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();
        let payload_srv = payload.clone();
        let base = temp_dir("prefetch-delayed-demand");
        let account = "akun-delayed-demand";
        let base_srv = base.clone();
        let prefetch_gate = Arc::new((Mutex::new(false), Condvar::new()));
        let gate_srv = prefetch_gate.clone();
        let observed_prefetch_before_probe = Arc::new(AtomicBool::new(false));
        let observed_srv = observed_prefetch_before_probe.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut conns = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let p = payload_srv.clone();
                        let gate = gate_srv.clone();
                        let observed = observed_srv.clone();
                        let base_chk = base_srv.clone();
                        conns.push(thread::spawn(move || {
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
                            let total = p.len();
                            if let Some(r) = range_hdr {
                                let spec = r.trim_start_matches("bytes=");
                                let mut parts = spec.split('-');
                                let start: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                let end: usize = parts
                                    .next()
                                    .and_then(|v| v.parse().ok())
                                    .unwrap_or(total - 1)
                                    .min(total - 1);
                                let body = &p[start..=end];
                                let head = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.flush();
                                if start == 0 {
                                    // Hold probe body until a background prefetch worker has served
                                    // chunks and committed its budget-capped writes (or timeout).
                                    let (lock, cv) = &*gate;
                                    let deadline = std::time::Instant::now() + Duration::from_secs(3);
                                    let mut guard = lock.lock().unwrap();
                                    while !*guard {
                                        let rem = deadline.saturating_duration_since(std::time::Instant::now());
                                        if rem.is_zero() {
                                            break;
                                        }
                                        let (g, _) = cv.wait_timeout(guard, rem).unwrap();
                                        guard = g;
                                    }
                                    if *guard {
                                        let acc_root = account_dir(&base_chk, account);
                                        let wait_commit = std::time::Instant::now() + Duration::from_secs(2);
                                        while std::time::Instant::now() < wait_commit {
                                            let used: u64 = active_sources_snapshot()
                                                .into_iter()
                                                .filter(|(_, sh)| sh.acc_root == acc_root)
                                                .map(|(_, sh)| {
                                                    sh.live_bytes
                                                        .load(Ordering::Relaxed)
                                                        .saturating_add(
                                                            sh.uncommitted_bytes
                                                                .load(Ordering::Relaxed),
                                                        )
                                                })
                                                .sum();
                                            if used >= 2 * CHUNK_SIZE {
                                                observed.store(true, Ordering::SeqCst);
                                                break;
                                            }
                                            thread::sleep(Duration::from_millis(10));
                                        }
                                    }
                                    let _ = stream.write_all(body);
                                    let _ = stream.flush();
                                } else {
                                    let _ = stream.write_all(body);
                                    let _ = stream.flush();
                                    let (lock, cv) = &*gate;
                                    *lock.lock().unwrap() = true;
                                    cv.notify_all();
                                }
                            }
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            for h in conns {
                let _ = h.join();
            }
        });

        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: account.into(),
            prefetch_secs: 30,
            max_cache_mb: 1,
        };
        let url = format!("http://{addr}/delayed-demand.flac");
        let mut src =
            open_cached_source(&url, &cfg, Some(200_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let head = read_n(&mut src, 1024);
        assert_eq!(&head[..], &payload[..1024]);
        assert!(
            observed_prefetch_before_probe.load(Ordering::SeqCst),
            "background prefetch worker must reach budget contention while probe body is blocked"
        );
        // Wait for both demand chunks (0 and 1) to commit while read_chunk remains 0.
        let acc_root = account_dir(&base, account);
        let settle = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < settle {
            let demand_done = active_sources_snapshot()
                .into_iter()
                .filter(|(_, sh)| sh.acc_root == acc_root)
                .any(|(_, sh)| {
                    sh.meta
                        .lock()
                        .map(|m| m.chunks.contains(&0) && m.chunks.contains(&1))
                        .unwrap_or(false)
                });
            if demand_done {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let stats = cache_stats(&base, account, 1);
        assert!(
            stats.bytes_used <= 1024 * 1024,
            "prefetch tidak boleh menguras kuota chunk demand hingga melewati 1 MiB: {}",
            stats.bytes_used
        );
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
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
            in_flight: HashMap::new(),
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
            log_host: "127.0.0.1".into(),
            log_route: "http",
            auth_header: None,
            acc_root: root.clone(),
            entry_dir: active_dir.clone(),
            meta_path: act_meta_path,
            meta: Mutex::new(act_meta),
            cv: Condvar::new(),
            writer: Mutex::new(writer),
            error: Mutex::new(None),
            stop: AtomicBool::new(false),
            range_mode_aborted: AtomicBool::new(false),
            active_range_writers: AtomicUsize::new(0),
            worker_running: AtomicBool::new(false),
            active_workers: AtomicUsize::new(0),
            consecutive_errors: AtomicUsize::new(0),
            active_sources: AtomicUsize::new(1),
            read_pos: AtomicU64::new(0),
            read_chunk: AtomicU64::new(0),
            priority_chunk: AtomicI64::new(-1),
            preempt_ticket: AtomicI64::new(-1),
            claim_seq: AtomicU64::new(0),
            reservation_seq: AtomicU64::new(0),
            last_slow_abort_at: Mutex::new(None),
            prefetch_chunks: AtomicU64::new(4),
            bytes_per_sec: AtomicU64::new(150_000),
            max_cache_bytes: AtomicU64::new(1024 * 1024),
            live_bytes: AtomicU64::new(256 * 1024),
            reserved_bytes: AtomicU64::new(0),
            uncommitted_bytes: AtomicU64::new(192 * 1024),
            partial_chunks: Mutex::new(HashMap::new()),
            active_reservations: Mutex::new(HashMap::new()),
            status: Arc::new(StreamCacheStatus::default()),
        });
        {
            let reg = ACTIVE_SOURCES.get_or_init(|| Mutex::new(HashMap::new()));
            reg.lock().unwrap().insert(active_dir.clone(), Arc::downgrade(&sh));
        }

        // Tambah 64 KiB baru: total = 512 + 256 + 192 + 64 = 1024 KiB (pas 1 MiB, tidak boleh evict).
        let guard = acquire_sequential_write_budget(&sh, 64 * 1024);
        assert!(guard.fits);
        assert!(old.exists(), "entri valid tidak boleh dieviksi prematur karena double-counting");
        drop(guard);

        remove_active_if_same(&active_dir, &sh);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn demand_batch_and_in_flight_reservation_do_not_double_charge_or_evict() {
        let base = temp_dir("exact-fit-demand-union");
        let account = "akun-exact-fit";
        let root = account_dir(&base, account);
        fs::create_dir_all(&root).unwrap();

        // Inactive entry: 1 chunk = 256 KiB.
        let inactive = root.join("inactive-entry");
        fs::create_dir_all(&inactive).unwrap();
        let mut inactive_chunks = BTreeSet::new();
        inactive_chunks.insert(0);
        let inactive_meta = CacheMeta {
            version: 1,
            total_bytes: 256 * 1024,
            supports_range: Some(true),
            completed: true,
            chunk_size: CHUNK_SIZE,
            chunks: inactive_chunks,
            last_access: now_secs().saturating_sub(60),
            bytes_per_sec: 150_000,
            url_key: "inactive-entry".into(),
            in_flight: HashMap::new(),
        };
        fs::write(inactive.join("meta.json"), serde_json::to_vec(&inactive_meta).unwrap()).unwrap();
        fs::write(inactive.join("data.bin"), vec![0u8; 16]).unwrap();

        // Active entry: chunk 2 cached (256 KiB); read cursor at chunk 0 (demand window 0..=1 = 512 KiB).
        let active_dir = root.join("active-entry");
        fs::create_dir_all(&active_dir).unwrap();
        let data_path = active_dir.join("data.bin");
        let meta_path = active_dir.join("meta.json");
        let writer = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&data_path)
            .unwrap();
        let mut active_chunks = BTreeSet::new();
        active_chunks.insert(2);
        let active_meta = CacheMeta {
            version: 1,
            total_bytes: 2 * 1024 * 1024,
            supports_range: Some(true),
            completed: false,
            chunk_size: CHUNK_SIZE,
            chunks: active_chunks,
            last_access: now_secs(),
            bytes_per_sec: 150_000,
            url_key: "active-entry".into(),
            in_flight: HashMap::new(),
        };
        fs::write(&meta_path, serde_json::to_vec(&active_meta).unwrap()).unwrap();

        let sh = Arc::new(Shared {
            url: "http://127.0.0.1/exact".into(),
            log_host: "127.0.0.1".into(),
            log_route: "proxy",
            auth_header: None,
            acc_root: root.clone(),
            entry_dir: active_dir.clone(),
            meta_path,
            meta: Mutex::new(active_meta),
            cv: Condvar::new(),
            writer: Mutex::new(writer),
            error: Mutex::new(None),
            stop: AtomicBool::new(false),
            range_mode_aborted: AtomicBool::new(false),
            active_range_writers: AtomicUsize::new(0),
            worker_running: AtomicBool::new(true),
            active_workers: AtomicUsize::new(1),
            consecutive_errors: AtomicUsize::new(0),
            active_sources: AtomicUsize::new(1),
            read_pos: AtomicU64::new(0),
            read_chunk: AtomicU64::new(0),
            priority_chunk: AtomicI64::new(-1),
            preempt_ticket: AtomicI64::new(-1),
            claim_seq: AtomicU64::new(0),
            reservation_seq: AtomicU64::new(0),
            last_slow_abort_at: Mutex::new(None),
            prefetch_chunks: AtomicU64::new(4),
            bytes_per_sec: AtomicU64::new(150_000),
            max_cache_bytes: AtomicU64::new(1024 * 1024),
            live_bytes: AtomicU64::new(256 * 1024),
            reserved_bytes: AtomicU64::new(0),
            uncommitted_bytes: AtomicU64::new(0),
            partial_chunks: Mutex::new(HashMap::new()),
            active_reservations: Mutex::new(HashMap::new()),
            status: Arc::new(StreamCacheStatus::default()),
        });
        {
            let reg = ACTIVE_SOURCES.get_or_init(|| Mutex::new(HashMap::new()));
            reg.lock().unwrap().insert(active_dir.clone(), Arc::downgrade(&sh));
        }

        // 1) Overlapping two-chunk demand batch (chunks 0..=1 = 512 KiB): 256 + 256 + 512 = 1 MiB exact fit.
        let admitted = admit_range_batch(&sh, 0, 2 * CHUNK_SIZE - 1, true);
        assert_eq!(admitted, Some(2 * CHUNK_SIZE - 1));
        assert!(inactive.exists(), "overlapping demand batch must not evict valid inactive entry");

        // 2) Exact-fit prefetch write while a demand reservation is held:
        // Move chunk 2 -> chunk 1 so chunk 1 is cached (256 KiB), chunk 0 is the only uncached demand
        // chunk (256 KiB), inactive is 256 KiB, leaving exactly 256 KiB for chunk 3 prefetch.
        {
            let _evict = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let mut m = sh.meta.lock().unwrap();
            m.chunks.clear();
            m.chunks.insert(1);
            sh.live_bytes.store(256 * 1024, Ordering::Relaxed);
        }
        let mut demand_guard = acquire_range_write_budget(&sh, 0, 64 * 1024, true);
        assert!(demand_guard.fits);
        assert_eq!(demand_guard.allowed, 64 * 1024);

        let prefetch_guard = acquire_range_write_budget(&sh, 3 * CHUNK_SIZE, 256 * 1024, false);
        assert!(prefetch_guard.fits);
        assert_eq!(prefetch_guard.allowed, 256 * 1024);
        assert!(inactive.exists(), "in-flight demand reservation must not be double-charged and evict inactive entry");

        // 3) Atomic transition from reserved + partial -> completed chunk 0 under evict_mutex()
        // while a competing prefetch thread probes budget concurrently with a full 1 MiB active cap
        // (no evictable inactive entry): no torn snapshot may grant extra bytes.
        let _ = fs::remove_dir_all(&inactive);
        if let Ok(mut map) = inactive_bytes_map().lock() {
            map.insert(root.clone(), 0);
        }
        {
            let _evict = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let mut m = sh.meta.lock().unwrap();
            m.chunks.insert(2);
            sh.live_bytes.store(dir_chunks_bytes(&m), Ordering::Relaxed);
        }
        // Active budget now: chunk 1 (256K) + chunk 2 (256K) + chunk 3 prefetch_guard (256K)
        // + chunk 0 demand (64K reserved + 192K remaining) = 1024 KiB protected active cap.
        let sh_peer = sh.clone();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let barrier_peer = barrier.clone();
        let peer = thread::spawn(move || {
            barrier_peer.wait();
            let mut max_extra = 0usize;
            for _ in 0..64 {
                let g = acquire_range_write_budget(&sh_peer, 4 * CHUNK_SIZE, 64 * 1024, false);
                max_extra = max_extra.max(g.allowed);
                drop(g);
            }
            max_extra
        });
        barrier.wait();
        {
            let _evict = evict_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let mut m = sh.meta.lock().unwrap();
            let total = m.total_bytes;
            sh.mark_chunks(&mut m, 0, CHUNK_SIZE, total);
            sh.live_bytes.store(dir_chunks_bytes(&m), Ordering::Relaxed);
            sh.record_partial_chunk(1, 0, &m.chunks);
            demand_guard.release_locked();
        }
        drop(demand_guard);
        let extra_granted = peer.join().unwrap();
        assert_eq!(extra_granted, 0, "competing prefetch must never observe a torn commit snapshot");
        drop(prefetch_guard);

        // 4) Seek moves read_chunk to 5: stale chunk 3 write must not receive a demand override
        // when budget is already full (active chunks 0..=2 = 768K + demand 5..=6 = 512K > 1 MiB).
        sh.read_chunk.store(5, Ordering::Relaxed);
        let stale_guard = acquire_range_write_budget(&sh, 3 * CHUNK_SIZE, 64 * 1024, false);
        assert_eq!(stale_guard.allowed, 0);
        drop(stale_guard);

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
        // 1 MiB initial probe + ceil(9 MiB / 2 MiB) = 6 requests total (paralel 2 MiB/worker).
        assert!(reqs <= 7, "expected <= 7 ranged requests for 10 MiB Worker stream, got {reqs}");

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

    #[test]
    fn parallel_range_workers_use_multiple_concurrent_tcp_connections() {
        let payload = Arc::new(test_payload(4 * 1024 * 1024)); // 4 MiB = 16 chunks
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let in_flight_conns = Arc::new(AtomicUsize::new(0));
        let peak_conns = Arc::new(AtomicUsize::new(0));

        let stop_srv = stop.clone();
        let payload_srv = payload.clone();
        let inflight_srv = in_flight_conns.clone();
        let peak_srv = peak_conns.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut conns = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let p = payload_srv.clone();
                        let inf = inflight_srv.clone();
                        let pk = peak_srv.clone();
                        conns.push(thread::spawn(move || {
                            let cur = inf.fetch_add(1, Ordering::SeqCst) + 1;
                            pk.fetch_max(cur, Ordering::SeqCst);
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
                            let total = p.len();
                            if let Some(r) = range_hdr {
                                let spec = r.trim_start_matches("bytes=");
                                let mut parts = spec.split('-');
                                let start: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                let end: usize = parts
                                    .next()
                                    .and_then(|v| v.parse().ok())
                                    .unwrap_or(total - 1)
                                    .min(total - 1);
                                let body = &p[start..=end];
                                let head = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.flush();
                                // Tahan sebentar setelah header 206 agar worker paralel lain pasti overlap.
                                thread::sleep(Duration::from_millis(120));
                                let _ = stream.write_all(body);
                                let _ = stream.flush();
                            }
                            inf.fetch_sub(1, Ordering::SeqCst);
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            for h in conns {
                let _ = h.join();
            }
        });

        let base = temp_dir("parallel-tcp");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-parallel".into(),
            prefetch_secs: 10,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/parallel-track.flac");
        let mut src =
            open_cached_source(&url, &cfg, Some(200_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let all = read_n(&mut src, payload.len());
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(all, *payload);
        assert!(
            peak_conns.load(Ordering::SeqCst) >= 2,
            "harus membuka minimal 2 koneksi TCP paralel, peak={}",
            peak_conns.load(Ordering::SeqCst)
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cancel_handle_immediately_unblocks_stalled_reader() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_srv = stop.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut held = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => held.push(stream),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
            drop(held);
        });

        let base = temp_dir("cancel-read");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-cancel".into(),
            prefetch_secs: 10,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/stalled.flac");
        let (mut src, cancel) = open_cached_source_with_auth_and_cancel(
            &url,
            &cfg,
            Some(150_000),
            Arc::new(StreamCacheStatus::default()),
            None,
        )
        .unwrap();

        let cancel_bg = cancel.clone();
        let trigger = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            cancel_bg.cancel();
        });

        let started = std::time::Instant::now();
        let mut buf = [0u8; 4096];
        let err = src.read(&mut buf).unwrap_err();
        let elapsed = started.elapsed();
        let _ = trigger.join();
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert!(
            elapsed < Duration::from_millis(500),
            "pembatalan stream harus langsung membangunkan read(), elapsed={elapsed:?}"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prefetch_window_scales_floor_for_lossless_parallel_workers() {
        assert_eq!(prefetch_chunks_for(10, 115_000), 12);
        assert_eq!(prefetch_chunks_for(10, 200_000), 12);
        assert!(prefetch_chunks_for(10, 900_000) >= 35);
        assert_eq!(prefetch_chunks_for(6, 115_000), 4);
    }

    #[test]
    fn concurrent_206_to_200_transition_drains_range_writers_without_corruption() {
        let payload = Arc::new(test_payload(3 * 1024 * 1024)); // 3 MiB
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let hit_counter = Arc::new(AtomicUsize::new(0));

        let stop_srv = stop.clone();
        let payload_srv = payload.clone();
        let hits_srv = hit_counter.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut conns = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let p = payload_srv.clone();
                        let hits = hits_srv.clone();
                        conns.push(thread::spawn(move || {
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
                            let total = p.len();
                            let n = hits.fetch_add(1, Ordering::SeqCst) + 1;
                            if let Some(r) = range_hdr {
                                if n <= 2 {
                                    // Request 1 (probe) dan 2 (range paralel) balas 206, tetapi
                                    // request 2 sengaja melambat agar overlap dengan transisi 200 di request 3.
                                    let spec = r.trim_start_matches("bytes=");
                                    let mut parts = spec.split('-');
                                    let start: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                    let end: usize = parts
                                        .next()
                                        .and_then(|v| v.parse().ok())
                                        .unwrap_or(total - 1)
                                        .min(total - 1);
                                    let body = &p[start..=end];
                                    let head = format!(
                                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                        body.len()
                                    );
                                    let _ = stream.write_all(head.as_bytes());
                                    if n == 2 {
                                        thread::sleep(Duration::from_millis(80));
                                    }
                                    let _ = stream.write_all(body);
                                    let _ = stream.flush();
                                } else {
                                    // Mulai request 3: server mendadak mengabaikan Range dan mengirim 200.
                                    let head = format!(
                                        "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                                    );
                                    let _ = stream.write_all(head.as_bytes());
                                    let _ = stream.write_all(&p);
                                    let _ = stream.flush();
                                }
                            } else {
                                // Plain GET sekuensial tanpa Range header.
                                let head = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.write_all(&p);
                                let _ = stream.flush();
                            }
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            for h in conns {
                let _ = h.join();
            }
        });

        let base = temp_dir("206-to-200");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-206-200".into(),
            prefetch_secs: 10,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/switch-206-200.flac");
        let mut src =
            open_cached_source(&url, &cfg, Some(200_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        let got = read_n(&mut src, payload.len());
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(got.len(), payload.len());
        assert_eq!(got, *payload, "data tidak boleh korup saat transisi 206 -> 200 konkuren");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn hedged_rescue_bypasses_straggler_worker_on_priority_chunk() {
        let payload = Arc::new(test_payload(3 * 1024 * 1024)); // 3 MiB = 12 chunks
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let chunk4_hits = Arc::new(AtomicUsize::new(0));

        let stop_srv = stop.clone();
        let payload_srv = payload.clone();
        let chunk4_srv = chunk4_hits.clone();

        let handle = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut conns = Vec::new();
            while !stop_srv.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let p = payload_srv.clone();
                        let c4 = chunk4_srv.clone();
                        let st = stop_srv.clone();
                        conns.push(thread::spawn(move || {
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
                            let total = p.len();
                            if let Some(r) = range_hdr {
                                let spec = r.trim_start_matches("bytes=");
                                let mut parts = spec.split('-');
                                let start: usize = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                                let end: usize = parts
                                    .next()
                                    .and_then(|v| v.parse().ok())
                                    .unwrap_or(total - 1)
                                    .min(total - 1);
                                let body = &p[start..=end];
                                let head = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.flush();
                                // Request pertama ke chunk 4 (offset 1 MiB) sengaja macet 6 detik (straggler),
                                // sedangkan request kedua (hedged rescue) langsung membalas cepat!
                                if start == 4 * CHUNK_SIZE as usize {
                                    let hit = c4.fetch_add(1, Ordering::SeqCst) + 1;
                                    if hit == 1 {
                                        for _ in 0..60 {
                                            if st.load(Ordering::Relaxed) {
                                                return;
                                            }
                                            thread::sleep(Duration::from_millis(100));
                                        }
                                    }
                                }
                                let _ = stream.write_all(body);
                                let _ = stream.flush();
                            }
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
            for h in conns {
                let _ = h.join();
            }
        });

        let base = temp_dir("hedge-rescue");
        let cfg = StreamCacheConfig {
            base_dir: base.clone(),
            account: "akun-hedge".into(),
            prefetch_secs: 10,
            max_cache_mb: 64,
        };
        let url = format!("http://{addr}/straggler.flac");
        let mut src =
            open_cached_source(&url, &cfg, Some(200_000), Arc::new(StreamCacheStatus::default()))
                .unwrap();
        // Baca 1 KiB awal (chunk 0..3 selesai, worker lain segera klaim chunk 4 dan macet 6 detik).
        let _ = read_n(&mut src, 1024);
        let started = std::time::Instant::now();
        src.seek(SeekFrom::Start(4 * CHUNK_SIZE)).unwrap();
        let got = read_n(&mut src, 4096);
        let elapsed = started.elapsed();
        drop(src);
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();

        assert_eq!(got, payload[4 * CHUNK_SIZE as usize..4 * CHUNK_SIZE as usize + 4096]);
        assert!(
            chunk4_hits.load(Ordering::SeqCst) >= 2,
            "worker cadangan harus melakukan hedged rescue untuk chunk 4 yang macet"
        );
        assert!(
            elapsed < Duration::from_secs(4),
            "hedged rescue harus selesai jauh sebelum straggler 6 detik (elapsed={elapsed:?})"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn slow_socket_threshold_scales_with_track_bitrate_and_active_writers() {
        // Track bitrate rendah 100 KB/s dengan 1 soket: ambang 70 KB/s (tidak memutus 110 KB/s).
        assert_eq!(slow_socket_min_bps(100_000, 1), 70_000);
        assert!(110_000 >= slow_socket_min_bps(100_000, 1));
        // Hi-Res 24/96 (400 KB/s) dibagi 3 worker paralel: ambang per-soket ~93 KB/s.
        assert_eq!(slow_socket_min_bps(400_000, 3), 93_333);
        // Hi-Res 24/96 (400 KB/s) dengan 1 worker tunggal: ambang 280 KB/s menangkap straggler 130 KB/s.
        assert_eq!(slow_socket_min_bps(400_000, 1), 280_000);
        assert!(130_000 < slow_socket_min_bps(400_000, 1));
        // Fallback saat metadata bitrate 0 memakai DEFAULT_BYTES_PER_SEC.
        assert_eq!(slow_socket_min_bps(0, 1), 105_000);
    }
}
