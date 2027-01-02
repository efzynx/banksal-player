//! Jembatan FFI JNI tipis (`libbanksal_mobile_ffi.so`) untuk aplikasi Android Kotlin Jetpack Compose.
//!
//! Seluruh mesin audio (`symphonia`, USB-OTG Direct UAC1/UAC2, Oboe/AAudio), API client,
//! SQLite offline cache, dan pemindai musik lokal berjalan 100% di `banksal-core`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context};
use banksal_core::{
    AlbumSummary, AppSettings, ArtistSummary, AudioEngine, AudioInput, AudioSnapshot,
    BanksalClient, CachedTrackEntry, DacDeviceInfo, LocalStore, LyricLine, OutputDeviceProfile,
    PlaybackSessionSnapshot, PlaybackStatus, PlayerTrack, PlaylistDetailResponse, PlaylistSummary,
    SavedAccount, TrackMetaOverride, VaultQuota,
};
use serde::Serialize;

// ── State Global Mobile Core ────────────────────────────────────────────────

#[derive(Serialize)]
struct ActivateOutputProfilePayload {
    profile: OutputDeviceProfile,
    settings: AppSettings,
    player: PlayerStatePayload,
}

#[derive(Debug, Clone, Copy, Serialize, Default)]
struct DownloadProgressItem {
    downloaded_bytes: u64,
    total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
struct UploadProgressItem {
    task_id: String,
    filename: String,
    uploaded_bytes: u64,
    total_bytes: u64,
    stage: String,
}

#[derive(Debug, Clone, Serialize, Default)]
struct UploadResumePayload {
    status: String,
    upload_id: String,
    offset: u64,
    total_size: u64,
    #[serde(default)]
    avg_bps: u64,
    #[serde(default)]
    had_slow_chunk: bool,
    #[serde(default)]
    had_retry: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
struct TopArtistStat {
    artist: String,
    plays: i64,
    ratio: f32,
}

#[derive(Debug, Clone, Serialize, Default)]
struct TopSongStat {
    track: PlayerTrack,
    plays: i64,
    ratio: f32,
}

#[derive(Debug, Clone, Serialize, Default)]
struct ProfileStatsPayload {
    total_plays: i64,
    unique_tracks: i64,
    total_listen_ms: i64,
    unique_artists: i64,
    hires_pct: i32,
    top_album: String,
    top_album_artist: String,
    top_album_plays: i64,
    top_artists: Vec<TopArtistStat>,
    top_songs: Vec<TopSongStat>,
    history_capped: bool,
}

struct MobileCore {
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    audio: Arc<AudioEngine>,
    client: Mutex<Option<BanksalClient>>,
    account: Mutex<Option<SavedAccount>>,
    settings: Mutex<AppSettings>,
    ui_is_english: Mutex<Option<bool>>,
    playback: Mutex<PlaybackState>,
    download_progress: Mutex<HashMap<String, DownloadProgressItem>>,
    upload_progress: Mutex<Option<UploadProgressItem>>,
    active_upload_task_id: Mutex<String>,
    upload_controls: Mutex<HashMap<String, UploadTaskControl>>,
    pending_upload_pauses: Mutex<HashSet<String>>,
    pending_upload_cancels: Mutex<HashSet<String>>,
    /// Cache key lagu yang sudah pernah dicoba upgrade word-synced di sesi ini (hindari retry/stall berulang).
    word_sync_attempted: Mutex<HashSet<String>>,
}

#[derive(Clone)]
struct UploadTaskControl {
    pause: Arc<std::sync::atomic::AtomicBool>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    stage_processing: Arc<std::sync::atomic::AtomicBool>,
    active_upload_id: Arc<std::sync::RwLock<Option<String>>>,
}

#[derive(Default)]
struct PlaybackState {
    queue: Vec<PlayerTrack>,
    queue_index: Option<usize>,
    shuffle_on: bool,
    shuffle_order: Vec<usize>,
    repeat_on: bool,
    repeat_mode: String,
    generation: u64,
    last_ended_gen: Option<u64>,
    released_resume_pos_ms: Option<u64>,
    preloaded_for_gen: Option<u64>,
    preloaded_next_idx: Option<usize>,
    last_gapless_count: u64,
    /// Posisi yang dipulihkan dari sesi tersimpan (ditampilkan saat player belum aktif).
    restored_position_ms: Option<u64>,
    /// Posisi hasil resume per-lagu yang diterapkan saat track dimulai (untuk indikator UI).
    resume_applied_ms: Option<u64>,
}

static CORE: OnceLock<Arc<MobileCore>> = OnceLock::new();
static PANIC_HOOK_INSTALLED: OnceLock<()> = OnceLock::new();
static AUTH_EXPIRED_ACCOUNT_ID: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn auth_expired_slot() -> &'static Mutex<Option<String>> {
    AUTH_EXPIRED_ACCOUNT_ID.get_or_init(|| Mutex::new(None))
}

fn record_auth_expired(account_id: &str) {
    if account_id.trim().is_empty() {
        return;
    }
    if let Ok(mut guard) = auth_expired_slot().lock() {
        *guard = Some(account_id.to_string());
    }
}

pub fn op_consume_auth_expired_account() -> String {
    let id = auth_expired_slot()
        .lock()
        .ok()
        .and_then(|mut g| g.take());
    ok_json(id)
}

#[derive(Serialize)]
struct ApiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unauthorized: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    account_id: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&ApiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
        unauthorized: false,
        account_id: None,
    })
    .unwrap_or_else(|e| err_json(e.to_string()))
}

fn err_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&ApiEnvelope::<()> {
        ok: false,
        data: None,
        error: Some(msg.into()),
        unauthorized: false,
        account_id: None,
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_string())
}

fn err_json_api(err: &banksal_core::ApiError, en: bool) -> String {
    let unauthorized = err.is_session_expired();
    let account_id = if unauthorized {
        CORE.get().and_then(|c| {
            let aid = current_account_id(c);
            if aid.is_empty() {
                None
            } else {
                Some(aid)
            }
        })
    } else {
        None
    };
    serde_json::to_string(&ApiEnvelope::<()> {
        ok: false,
        data: None,
        error: Some(err.user_message(en)),
        unauthorized,
        account_id,
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_string())
}

fn err_json_login(err: &anyhow::Error, en: bool, is_token: bool) -> String {
    // Never emit unauthorized/account_id here so a failed candidate login cannot expire the active session.
    if let Some(api) = err.downcast_ref::<banksal_core::ApiError>() {
        let msg = if api.is_session_expired() {
            if is_token {
                if en {
                    "Invalid or revoked API token.".to_string()
                } else {
                    "Token API tidak valid atau sudah dicabut.".to_string()
                }
            } else if en {
                "Incorrect username or password.".to_string()
            } else {
                "Username atau kata sandi salah.".to_string()
            }
        } else {
            api.user_message(en)
        };
        return err_json(msg);
    }
    let raw = err.to_string();
    let lower = raw.to_ascii_lowercase();
    let msg = if lower.contains("invalid credentials") || lower.contains("401 unauthorized") {
        if is_token {
            if en {
                "Invalid or revoked API token."
            } else {
                "Token API tidak valid atau sudah dicabut."
            }
        } else if en {
            "Incorrect username or password."
        } else {
            "Username atau kata sandi salah."
        }
    } else if lower.contains("server response error") || lower.contains("http://") || lower.contains("https://") {
        if en {
            "Could not reach the server. Please try again."
        } else {
            "Permintaan ke server gagal. Silakan coba lagi."
        }
    } else {
        return err_json(raw);
    };
    err_json(msg)
}

fn get_core() -> anyhow::Result<Arc<MobileCore>> {
    CORE.get()
        .cloned()
        .ok_or_else(|| anyhow!("BANKSAL Core belum diinisialisasi"))
}

// ── DTOs untuk Kotlin ───────────────────────────────────────────────────────

#[derive(Serialize)]
struct InitPayload {
    version: String,
    settings: AppSettings,
    account: Option<SavedAccount>,
}

#[derive(Serialize)]
struct LibraryPayload {
    tracks: Vec<PlayerTrack>,
    artists: Vec<ArtistSummary>,
    albums: Vec<AlbumSummary>,
}

#[derive(Serialize)]
struct LyricsPayload {
    lines: Vec<LyricLine>,
    text: String,
    source: String,
}

#[derive(Serialize)]
struct OfflinePayload {
    entries: Vec<CachedTrackEntry>,
    total_bytes: i64,
    cache_dir: String,
}

#[derive(Serialize)]
struct PlayerStatePayload {
    snapshot: AudioSnapshot,
    current_track: Option<PlayerTrack>,
    queue: Vec<PlayerTrack>,
    queue_index: i32,
    shuffle_on: bool,
    repeat_on: bool,
    repeat_mode: String,
    volume: f32,
    muted: bool,
    current_cached: bool,
    current_cover_path: Option<String>,
    quality_label: String,
    is_hires: bool,
    spec_detail: String,
    resume_applied_ms: Option<u64>,
}

#[derive(Serialize, Default)]
struct TrackProgressPayload {
    position_ms: u64,
    duration_ms: i64,
    updated_at: i64,
}

// ── Logika Core (Platform-Independent, dapat diuji via `cargo test`) ────────

pub fn init_core(data_dir: PathBuf) -> anyhow::Result<String> {
    let _ = PANIC_HOOK_INSTALLED.get_or_init(|| {
        let crash_dir = data_dir.join("crash");
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            let msg = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(|v| v.as_str()))
                .unwrap_or("panic");
            let loc = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_default();
            let _ = std::fs::create_dir_all(&crash_dir);
            let _ = std::fs::write(
                crash_dir.join("rust_panic.txt"),
                format!("Rust panic: {msg}\nLokasi: {loc}\n"),
            );
            prev(info);
        }));
    });
    let tmp_dir = data_dir.join("tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    unsafe {
        std::env::set_var("TMPDIR", &tmp_dir);
    }

    let core = if let Some(existing) = CORE.get() {
        existing.clone()
    } else {
        let rt = Arc::new(tokio::runtime::Runtime::new().context("tokio runtime")?);
        // Android 11+ Scoped Storage melarang POSIX write langsung ke /storage/emulated/0/Music/banksal (EPERM).
        // Rust menulis ke staging internal aplikasi terlebih dahulu, lalu Kotlin mengekspor ke Music/banksal/
        // via MediaStore.Audio.Media dan memperbarui path SQLite ke berkas publik.
        let staging_audio_dir = data_dir.join("offline_staging");
        let store = Arc::new(
            LocalStore::open_in_with_audio_dir(&data_dir, &staging_audio_dir)
                .context("buka SQLite lokal")?,
        );
        let settings = store.load_settings().unwrap_or_default();
        let audio = Arc::new(AudioEngine::start(settings.volume, settings.muted));
        audio.set_temp_dir(tmp_dir);
        apply_audio_settings(&audio, &settings);

        let created = Arc::new(MobileCore {
            rt,
            store,
            audio,
            client: Mutex::new(None),
            account: Mutex::new(None),
            settings: Mutex::new(settings),
            ui_is_english: Mutex::new(None),
            playback: Mutex::new(PlaybackState::default()),
            download_progress: Mutex::new(HashMap::new()),
            upload_progress: Mutex::new(None),
            active_upload_task_id: Mutex::new(String::new()),
            upload_controls: Mutex::new(HashMap::new()),
            pending_upload_pauses: Mutex::new(HashSet::new()),
            pending_upload_cancels: Mutex::new(HashSet::new()),
            word_sync_attempted: Mutex::new(HashSet::new()),
        });
        let _ = CORE.set(created.clone());
        spawn_background_supervisor(created.clone());
        created
    };

    let settings = core.settings.lock().unwrap().clone();
    banksal_core::client::set_default_client_source("android");
    let _ = banksal_core::diag_log::init_in_dir(&data_dir.join("logs"));
    banksal_core::client::set_default_accept_language(if core_is_english(&core) { "en" } else { "id" });
    let active_acct = core.store.active_account().ok().flatten();
    if let Some(ref acct) = active_acct {
        if !acct.token.trim().is_empty() {
            if let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
                let _ = core.store.claim_legacy_cached_tracks(&acct.id);
                *core.client.lock().unwrap() = Some(cli);
                *core.account.lock().unwrap() = Some(acct.clone());
            }
        }
    }

    {
        let acct_tag = core
            .account
            .lock()
            .ok()
            .and_then(|a| a.as_ref().map(|x| x.id.clone()))
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| "local".to_string());
        core.audio.set_stream_cache_account(&acct_tag);
    }

    Ok(ok_json(InitPayload {
        version: env!("CARGO_PKG_VERSION").to_string(),
        settings,
        account: active_acct,
    }))
}

fn apply_audio_settings(audio: &AudioEngine, s: &AppSettings) {
    audio.set_volume(s.volume);
    audio.set_muted(s.muted);
    audio.set_direct_dac_device(&s.direct_dac_device);
    audio.set_android_pcm_format(&s.android_pcm_format);
    audio.set_android_perf_mode(&s.android_perf_mode);
    audio.set_channel_mode(&s.channel_mode);
    audio.set_bit_perfect_app_volume(s.bit_perfect_app_volume);
    audio.set_bit_perfect_volume_mode(&s.bit_perfect_volume_mode);
    audio.set_buffer_ms(s.buffer_ms);
    audio.set_replay_gain_mode(&s.replay_gain_mode);
    audio.set_replay_gain_bypass_bit_perfect(s.replay_gain_bypass_bit_perfect);
    audio.set_crossfade_secs(s.crossfade_secs);
    audio.set_stream_cache_prefetch_secs(s.stream_prefetch_secs);
    audio.set_stream_cache_max_mb(s.stream_cache_max_mb);
    audio.set_stream_cache_enabled(s.stream_cache_enabled);
    audio.set_eq_config(banksal_core::eq::EqConfig {
        enabled: s.eq_enabled,
        mode: s.eq_mode.clone(),
        preset: s.eq_preset.clone(),
        preamp_db: s.eq_preamp_db,
        bands: s.eq_bands,
        peq_filters: s.peq_filters.clone(),
        balance_lr_db: s.balance_lr_db,
        crossfeed_enabled: s.crossfeed_enabled,
        crossfeed_level: s.crossfeed_level,
    });
}

fn reset_playback_for_account_change(core: &Arc<MobileCore>) {
    // Isolasi akun: hapus state pemutaran tersimpan milik akun lama (sesi + progres track).
    let mut stale_ids: Vec<String> = Vec::new();
    if let Some(acct) = core.account.lock().unwrap().as_ref() {
        if !acct.id.trim().is_empty() {
            stale_ids.push(acct.id.clone());
        }
    }
    if let Ok(Some(acct)) = core.store.active_account() {
        if !acct.id.trim().is_empty() && !stale_ids.contains(&acct.id) {
            stale_ids.push(acct.id);
        }
    }
    for id in stale_ids {
        let _ = core.store.clear_all_playback_state(&id);
        let _ = core.audio.clear_stream_cache_for_account(&id);
    }
    core.audio.clear_next();
    core.audio.stop_and_release_sync();
    let mut pb = core.playback.lock().unwrap();
    pb.queue.clear();
    pb.queue_index = None;
    pb.shuffle_order.clear();
    pb.generation = pb.generation.wrapping_add(1);
    pb.last_ended_gen = None;
    pb.released_resume_pos_ms = None;
    pb.preloaded_for_gen = None;
    pb.preloaded_next_idx = None;
    pb.restored_position_ms = None;
    pb.resume_applied_ms = None;
    pb.last_gapless_count = core.audio.gapless_transitions();
}

/// ID akun aktif untuk meng-key sesi pemutaran & progres track.
fn current_account_id(core: &MobileCore) -> String {
    core.account
        .lock()
        .ok()
        .and_then(|a| a.as_ref().map(|x| x.id.clone()))
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| "local".to_string())
}

/// Mengambil pasangan `(client, account_id)` secara konsisten dalam satu urutan kunci
/// (`client` → `account`) agar perpindahan akun tidak memisahkan klien dari ID cache.
fn session_snapshot(core: &MobileCore) -> Option<(BanksalClient, String)> {
    let cli = core.client.lock().unwrap();
    let acct = core.account.lock().unwrap();
    let client = cli.clone()?;
    let acct_id = acct
        .as_ref()
        .map(|x| x.id.clone())
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| "local".to_string());
    Some((client, acct_id))
}

/// Codec yang diklasifikasikan lossless oleh API tetapi belum dapat didecode build ini.
fn unsupported_codec_reason(track: &PlayerTrack) -> Option<&'static str> {
    let codec = track.codec.trim().to_ascii_lowercase();
    if matches!(codec.as_str(), "dsd" | "dsf" | "dff") {
        return Some("Format DSD/DSF belum didukung pemutar ini");
    }
    if codec == "opus" {
        return Some("Codec Opus belum didukung build ini");
    }
    None
}

/// Estimasi byte/detik track untuk jendela prefetch cache streaming.
fn estimate_track_bytes_per_sec(
    track: &PlayerTrack,
    stream: Option<&banksal_core::models::StreamResponse>,
) -> Option<u64> {
    Some(track.estimated_bytes_per_sec(stream))
}

/// Key stabil untuk progres per track (id track, atau judul|artis untuk track tanpa id).
fn track_progress_key(track: &PlayerTrack) -> String {
    if !track.id.trim().is_empty() {
        track.id.clone()
    } else {
        format!("{}|{}", track.title.trim(), track.artist.trim())
    }
}

fn effective_position_ms(core: &MobileCore) -> u64 {
    let snap = core.audio.snapshot();
    if snap.status == PlaybackStatus::Stopped {
        if let Ok(pb) = core.playback.lock() {
            if let Some(pos) = pb.restored_position_ms {
                return pos;
            }
        }
    }
    snap.position_ms
}

/// Menyimpan snapshot antrean, indeks, posisi, dan mode ke SQLite (di-key akun aktif).
fn save_session_now(core: &MobileCore, position_ms: Option<u64>) {
    let (queue, index, shuffle_on, repeat_on, repeat_mode) = {
        let pb = core.playback.lock().unwrap();
        let mode = if pb.repeat_mode.is_empty() {
            if pb.repeat_on {
                "all".to_string()
            } else {
                "off".to_string()
            }
        } else {
            pb.repeat_mode.clone()
        };
        (
            pb.queue.clone(),
            pb.queue_index,
            pb.shuffle_on,
            pb.repeat_on,
            mode,
        )
    };
    let Some(idx) = index else {
        return;
    };
    if queue.is_empty() {
        return;
    }
    let pos = position_ms.unwrap_or_else(|| effective_position_ms(core));
    let account_id = current_account_id(core);
    let snapshot = PlaybackSessionSnapshot {
        queue,
        current_index: idx,
        position_ms: pos,
        shuffle_on,
        repeat_on,
        repeat_mode,
        updated_at: 0,
    };
    let _ = core.store.save_playback_session(&account_id, &snapshot);
}

fn save_track_progress_now(core: &MobileCore, track: &PlayerTrack, pos_ms: u64, ended: bool) {
    let key = track_progress_key(track);
    if key.trim().is_empty() {
        return;
    }
    let account_id = current_account_id(core);
    let dur_ms = track.duration_ms.max(0);
    let finished = ended || (dur_ms > 0 && pos_ms.saturating_add(3_000) >= dur_ms as u64);
    if finished {
        let _ = core.store.clear_track_progress(&account_id, &key);
        return;
    }
    if pos_ms < 1_000 {
        return;
    }
    let _ = core.store.set_track_progress(&account_id, &key, pos_ms, dur_ms);
    let _ = core.store.prune_track_progress(&account_id, 500);
}

fn save_current_track_progress(core: &MobileCore, pos_override: Option<u64>, ended: bool) {
    let track = {
        let pb = core.playback.lock().unwrap();
        pb.queue_index.and_then(|i| pb.queue.get(i).cloned())
    };
    let Some(track) = track else {
        return;
    };
    let snap = core.audio.snapshot();
    let pos = pos_override.unwrap_or(snap.position_ms);
    let is_ended = ended || snap.status == PlaybackStatus::Ended;
    save_track_progress_now(core, &track, pos, is_ended);
}

/// Syarat resume per-lagu: posisi > 5 detik dan tidak berada di 10 detik terakhir.
fn auto_resume_eligible(pos_ms: u64, dur_ms: u64) -> bool {
    if pos_ms <= 5_000 {
        return false;
    }
    if dur_ms > 0 && pos_ms >= dur_ms.saturating_sub(10_000) {
        return false;
    }
    true
}

/// Mengembalikan posisi resume per-track bila memenuhi syarat (5..durasi-10 detik).
fn maybe_resume_pos(core: &MobileCore, track: &PlayerTrack) -> Option<u64> {
    let remember = core
        .settings
        .lock()
        .ok()
        .map(|s| s.remember_track_position)
        .unwrap_or(true);
    if !remember {
        return None;
    }
    let account_id = current_account_id(core);
    let key = track_progress_key(track);
    let prog = core.store.get_track_progress(&account_id, &key).ok().flatten()?;
    let pos = prog.position_ms;
    let dur = if track.duration_ms > 0 {
        track.duration_ms as u64
    } else {
        prog.duration_ms.max(0) as u64
    };
    if !auto_resume_eligible(pos, dur) {
        return None;
    }
    Some(pos)
}

fn build_shuffle_order(len: usize, anchor_idx: usize, seed: u64) -> Vec<usize> {
    if len == 0 {
        return Vec::new();
    }
    let anchor = anchor_idx.min(len - 1);
    let mut rest: Vec<usize> = (0..len).filter(|&i| i != anchor).collect();
    // Fisher-Yates dengan LCG deterministik agar setiap lagu dikunjungi tepat 1 kali
    let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    for i in (1..rest.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((state >> 32) as usize) % (i + 1);
        rest.swap(i, j);
    }
    let mut order = Vec::with_capacity(len);
    order.push(anchor);
    order.extend(rest);
    order
}

fn current_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5A17_BEEF)
}

fn resolve_next_queue_index(
    len: usize,
    cur_idx: usize,
    delta: isize,
    shuffle_on: bool,
    repeat_on: bool,
    shuffle_order: &[usize],
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let cur = cur_idx.min(len - 1);
    if delta == 0 {
        return Some(cur);
    }
    if shuffle_on && len > 1 && shuffle_order.len() == len {
        let pos = shuffle_order.iter().position(|&idx| idx == cur).unwrap_or(0);
        if delta > 0 {
            let nxt_pos = pos + delta as usize;
            if nxt_pos >= len {
                if repeat_on { Some(shuffle_order[0]) } else { None }
            } else {
                Some(shuffle_order[nxt_pos])
            }
        } else if pos == 0 {
            Some(if repeat_on { shuffle_order[len - 1] } else { shuffle_order[0] })
        } else {
            Some(shuffle_order[pos - 1])
        }
    } else if delta > 0 {
        let nxt = cur + delta as usize;
        if nxt >= len {
            if repeat_on { Some(0) } else { None }
        } else {
            Some(nxt)
        }
    } else if cur == 0 {
        Some(if repeat_on { len - 1 } else { 0 })
    } else {
        Some(cur - 1)
    }
}

fn spawn_background_supervisor(core: Arc<MobileCore>) {
    let _ = std::thread::Builder::new()
        .name("banksal-mobile-supervisor".into())
        .spawn(move || {
            let mut last_session_save = Instant::now();
            loop {
            std::thread::sleep(Duration::from_millis(350));

            // 1. Deteksi apakah True Gapless 0 ms baru saja memindahkan dekoder ke track berikutnya
            let gapless_now = core.audio.gapless_transitions();
            let gapless_switch: Option<(Option<PlayerTrack>, PlayerTrack)> = {
                let mut pb = core.playback.lock().unwrap();
                if gapless_now > pb.last_gapless_count {
                    pb.last_gapless_count = gapless_now;
                    if let Some(nxt) = pb.preloaded_next_idx.take() {
                        if nxt < pb.queue.len() {
                            let prev = pb.queue_index.and_then(|i| pb.queue.get(i).cloned());
                            pb.queue_index = Some(nxt);
                            pb.generation = pb.generation.wrapping_add(1);
                            pb.last_ended_gen = None;
                            pb.preloaded_for_gen = None;
                            pb.restored_position_ms = None;
                            pb.resume_applied_ms = None;
                            Some((prev, pb.queue[nxt].clone()))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some((prev_track, trk)) = gapless_switch {
                if let Some(prev) = prev_track {
                    save_track_progress_now(&core, &prev, 0, true);
                }
                save_session_now(&core, Some(0));
                if !trk.id.starts_with("local::") {
                    if let Some(cli) = core.client.lock().unwrap().clone() {
                        let tid = trk.id.clone();
                        let dur = trk.duration_ms;
                        core.rt.spawn(async move {
                            let _ = cli.record_history(&tid, dur).await;
                        });
                    }
                }
                last_session_save = Instant::now();
                continue;
            }

            // 2. Pre-buffer lagu berikutnya saat memasuki 15 detik terakhir untuk True Gapless 0 ms
            let gapless_enabled = core.settings.lock().unwrap().gapless_playback;
            let preload_candidate: Option<(PlayerTrack, u64)> = if gapless_enabled {
                let snap = core.audio.snapshot();
                if snap.status == PlaybackStatus::Playing
                    && snap.duration_ms > 20_000
                    && snap.duration_ms.saturating_sub(snap.position_ms) <= 15_000
                {
                    let mut pb = core.playback.lock().unwrap();
                    if !pb.queue.is_empty() && pb.preloaded_for_gen != Some(pb.generation) {
                        let cur = pb.queue_index.unwrap_or(0).min(pb.queue.len() - 1);
                        let nxt = if pb.repeat_mode == "one" {
                            Some(cur)
                        } else {
                            resolve_next_queue_index(
                                pb.queue.len(),
                                cur,
                                1,
                                pb.shuffle_on,
                                pb.repeat_on,
                                &pb.shuffle_order,
                            )
                        };
                        pb.preloaded_for_gen = Some(pb.generation);
                        if let Some(idx) = nxt {
                            pb.preloaded_next_idx = Some(idx);
                            Some((pb.queue[idx].clone(), pb.generation))
                        } else {
                            pb.preloaded_next_idx = None;
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((next_track, expected_gen)) = preload_candidate {
                preload_track_for_gapless(&core, &next_track, expected_gen);
            }

            // 4. Simpan sesi pemutaran & progres lagu secara periodik (setiap 5 detik saat aktif)
            if last_session_save.elapsed() >= Duration::from_secs(5) {
                last_session_save = Instant::now();
                let snap = core.audio.snapshot();
                if matches!(
                    snap.status,
                    PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
                ) {
                    save_current_track_progress(&core, Some(snap.position_ms), false);
                    save_session_now(&core, Some(snap.position_ms));
                }
            }

            // 3. Auto-advance standar bila lagu berakhir (mis. sample rate berubah atau gapless nonaktif)
            let end_delta: Option<isize> = {
                let mut pb = core.playback.lock().unwrap();
                if pb.queue.is_empty() || pb.queue_index.is_none() {
                    None
                } else {
                    let snap = core.audio.snapshot();
                    if snap.status == PlaybackStatus::Ended && pb.last_ended_gen != Some(pb.generation) {
                        pb.last_ended_gen = Some(pb.generation);
                        if pb.repeat_mode == "one" {
                            Some(0)
                        } else {
                            Some(1)
                        }
                    } else {
                        None
                    }
                }
            };
            if let Some(d) = end_delta {
                let _ = advance_queue(&core, d, 0);
            }
            }
        });
}

fn preload_track_for_gapless(core: &Arc<MobileCore>, track: &PlayerTrack, expected_gen: u64) {
    if unsupported_codec_reason(track).is_some() {
        return;
    }
    if let Some(raw_path) = track.id.strip_prefix("local::") {
        let path = PathBuf::from(raw_path);
        if path.is_file() {
            core.audio.preload_next(AudioInput::LocalFile {
                path,
                codec_hint: track.codec.clone(),
            });
        }
        return;
    }
    let acct_id = current_account_id(core);
    if let Ok(Some(local)) = core.store.get_cached_track_path_for(&acct_id, &track.id) {
        core.audio.preload_next(AudioInput::LocalFile {
            path: local,
            codec_hint: track.codec.clone(),
        });
        return;
    }
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return;
    };
    let tid = track.id.clone();
    let codec = track.codec.clone();
    let track_for_bps = track.clone();
    let core_c = core.clone();
    core.rt.spawn(async move {
        if let Ok(stream) = cli.track_stream(&tid).await {
            if core_c.playback.lock().unwrap().generation == expected_gen {
                let url = cli.resolve_asset_url(&stream.url);
                let auth_header = cli.stream_auth_header(&stream);
                let expected_bps = estimate_track_bytes_per_sec(&track_for_bps, Some(&stream));
                core_c.audio.preload_next(AudioInput::HttpUrl {
                    url,
                    codec_hint: codec,
                    expected_bytes_per_sec: expected_bps,
                    auth_header,
                });
            }
        }
    });
}

fn dedup_queue(tracks: Vec<PlayerTrack>, idx: usize) -> (Vec<PlayerTrack>, usize) {
    if tracks.is_empty() || idx >= tracks.len() {
        return (tracks, 0);
    }
    let target = tracks[idx].id.clone();
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(tracks.len());
    for t in tracks {
        if seen.insert(t.id.clone()) {
            unique.push(t);
        }
    }
    let new_idx = unique.iter().position(|t| t.id == target).unwrap_or(0);
    (unique, new_idx)
}

fn start_track_on_engine(
    core: &Arc<MobileCore>,
    track: &PlayerTrack,
    start_pos_ms: u64,
    gen: u64,
) -> anyhow::Result<()> {
    if let Some(reason) = unsupported_codec_reason(track) {
        return Err(anyhow!(reason));
    }
    let exclusive = core.settings.lock().unwrap().exclusive_bit_perfect;

    // Transisikan status mesin audio ke `Loading` secara SINKRON sebelum request HTTP dimulai,
    // sehingga supervisor tidak pernah membaca status `Ended` lama dari lagu sebelumnya!
    core.audio.clear_next();
    core.audio.mark_loading();

    // 1. File musik lokal (`local::<path>`)
    if let Some(raw_path) = track.id.strip_prefix("local::") {
        let path = PathBuf::from(raw_path);
        if !path.is_file() {
            return Err(anyhow!("File musik lokal tidak ditemukan: {raw_path}"));
        }
        core.audio.play_at(
            AudioInput::LocalFile {
                path,
                codec_hint: track.codec.clone(),
            },
            None,
            exclusive,
            start_pos_ms,
        );
        return Ok(());
    }

    // 2. Cache offline SQLite
    let acct_id = current_account_id(core);
    if let Ok(Some(local)) = core.store.get_cached_track_path_for(&acct_id, &track.id) {
        core.audio.play_at(
            AudioInput::LocalFile {
                path: local,
                codec_hint: track.codec.clone(),
            },
            None,
            exclusive,
            start_pos_ms,
        );
        return Ok(());
    }

    // 3. Streaming dari server BANKSAL (dengan guard generasi agar request lama tidak membajak pemutaran)
    let cli = core
        .client
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| anyhow!("Belum login ke server BANKSAL"))?;
    let tid = track.id.clone();
    let codec = track.codec.clone();
    let dur = track.duration_ms;
    let track_for_bps = track.clone();
    let core_clone = core.clone();

    let cli_stream = cli.clone();
    let acct_id_stream = acct_id.clone();
    core.rt.spawn(async move {
        match cli_stream.track_stream(&tid).await {
            Ok(stream) => {
                // Abaikan bila pengguna sudah berpindah ke lagu lain atau menghentikan pemutaran
                let still_current = core_clone.playback.lock().unwrap().generation == gen;
                if !still_current {
                    return;
                }
                let url = cli_stream.resolve_asset_url(&stream.url);
                let auth_header = cli_stream.stream_auth_header(&stream);
                let expected_bps = estimate_track_bytes_per_sec(&track_for_bps, Some(&stream));
                core_clone.audio.play_at(
                    AudioInput::HttpUrl {
                        url,
                        codec_hint: codec,
                        expected_bytes_per_sec: expected_bps,
                        auth_header,
                    },
                    None,
                    exclusive,
                    start_pos_ms,
                );
            }
            Err(err) => {
                let still_current = core_clone.playback.lock().unwrap().generation == gen;
                if still_current && err.is_session_expired() {
                    record_auth_expired(&acct_id_stream);
                }
                tracing::warn!("Gagal mengambil stream track {tid}: {err}");
            }
        }
    });

    let tid_hist = track.id.clone();
    core.rt.spawn(async move {
        let _ = cli.record_history(&tid_hist, dur).await;
    });

    Ok(())
}

fn advance_queue(core: &Arc<MobileCore>, delta: isize, start_pos_ms: u64) -> anyhow::Result<Option<PlayerTrack>> {
    // Simpan progres lagu yang sedang berjalan sebelum berpindah track.
    save_current_track_progress(core, if delta == 0 { Some(start_pos_ms) } else { None }, false);
    let (target_track, gen) = {
        let mut pb = core.playback.lock().unwrap();
        let len = pb.queue.len();
        if len == 0 {
            return Ok(None);
        }
        let cur = pb.queue_index.unwrap_or(0).min(len - 1);
        if pb.shuffle_on && pb.shuffle_order.len() != len {
            pb.shuffle_order = build_shuffle_order(len, cur, current_seed());
        }
        let next_idx = resolve_next_queue_index(
            len,
            cur,
            delta,
            pb.shuffle_on,
            pb.repeat_on,
            &pb.shuffle_order,
        );

        let Some(idx) = next_idx else {
            pb.generation = pb.generation.wrapping_add(1);
            drop(pb);
            core.audio.stop_and_release_sync();
            return Ok(None);
        };
        pb.queue_index = Some(idx);
        pb.generation = pb.generation.wrapping_add(1);
        pb.last_ended_gen = None;
        pb.released_resume_pos_ms = None;
        pb.restored_position_ms = None;
        pb.resume_applied_ms = None;
        pb.preloaded_for_gen = None;
        pb.preloaded_next_idx = None;
        (pb.queue[idx].clone(), pb.generation)
    };

    start_track_on_engine(core, &target_track, start_pos_ms, gen)?;
    save_session_now(core, Some(start_pos_ms));
    Ok(Some(target_track))
}

/// Menerjemahkan string status pipeline dari core (Indonesia) saat bahasa UI English.
fn translate_pipeline_status(input: &str) -> String {
    input
        .replace("Nonaktif — menggunakan mixer OS", "Inactive — using OS mixer")
        .replace(
            "Nonaktif — melalui mixer audio OS (PipeWire/CPAL)",
            "Inactive — via OS audio mixer (PipeWire/CPAL)",
        )
        .replace("Nonaktif — ", "Inactive — ")
        .replace(" melalui AudioFlinger", " via AudioFlinger")
        .replace(" lewat AudioFlinger", " via AudioFlinger")
        .replace("Aktif — Bit-Perfect 1:1 langsung ke ", "Active — Bit-Perfect 1:1 direct to ")
        .replace("Aktif — Bit-Perfect ", "Active — Bit-Perfect ")
        .replace("Aktif — AAudio Exclusive 1:1 ke ", "Active — AAudio Exclusive 1:1 to ")
        .replace("Aktif (Direct DAC ", "Active (Direct DAC ")
        .replace("Aktif (Android AudioFlinger Shared)", "Active (Android AudioFlinger Shared)")
        .replace("Aktif (PipeWire / Mixer OS)", "Active (PipeWire / OS Mixer)")
        .replace("Aktif (PEQ · ", "Active (PEQ · ")
        .replace("Aktif (10-Band GEQ · ", "Active (10-Band GEQ · ")
        .replace("Aktif (", "Active (")
        .replace("Nonaktif", "Inactive")
        .replace(" 1:1 ke ", " 1:1 to ")
        .replace("AudioFlinger & volume OS dilewati", "AudioFlinger & OS volume bypassed")
        .replace("AudioFlinger dilewati", "AudioFlinger bypassed")
        .replace("volume via aplikasi", "volume via app")
        .replace("Volume via aplikasi", "Volume via app")
        .replace("Mixer OS dilewati", "OS mixer bypassed")
        .replace("mixer & volume OS dilewati", "OS mixer & volume bypassed")
        .replace(
            "ROM/HAL Android menolak MMAP Exclusive (diuji: ",
            "Android ROM/HAL rejected MMAP Exclusive (tested: ",
        )
        .replace("); jalur 1:1 ", "); 1:1 path ")
        .replace(" tetap aktif lewat AudioFlinger", " remains active via AudioFlinger")
        .replace(
            "Jalur Shared OS (perangkat direct tidak dipilih)",
            "OS Shared path (no direct device selected)",
        )
        .replace("Dibisukan (Muted)", "Muted")
        .replace("Aplikasi & Tombol HP", "In-App & Phone Keys")
        .replace(
            "Terkunci 100% (0 dB · DAC Knob Eksternal)",
            "Locked 100% (0 dB · External DAC Knob)",
        )
        .replace("Bypassed (Netral)", "Bypassed (Neutral)")
        .replace(
            "Bypassed (Tombol volume OS nonaktif)",
            "Bypassed (OS volume keys disabled)",
        )
        .replace(
            "Endpoint ALSA DAC yang dipilih tidak ditemukan",
            "Selected ALSA DAC endpoint not found",
        )
}

fn localize_snapshot(snap: &mut AudioSnapshot, english: bool) {
    if !english {
        return;
    }
    snap.bit_perfect_reason = translate_pipeline_status(&snap.bit_perfect_reason);
    snap.eq_status = translate_pipeline_status(&snap.eq_status);
    snap.volume_status = translate_pipeline_status(&snap.volume_status);
    snap.os_mixer_status = translate_pipeline_status(&snap.os_mixer_status);
    snap.replay_gain_status = translate_pipeline_status(&snap.replay_gain_status);
    snap.dsp_fx_status = translate_pipeline_status(&snap.dsp_fx_status);
}

fn build_player_state(core: &Arc<MobileCore>) -> PlayerStatePayload {
    let mut snap = core.audio.snapshot();
    let settings = core.settings.lock().unwrap().clone();
    let english = {
        let lang = settings.language.trim().to_ascii_lowercase();
        lang == "en" || lang == "english"
    };
    localize_snapshot(&mut snap, english);
    let pb = core.playback.lock().unwrap();
    let cur = pb.queue_index.and_then(|i| pb.queue.get(i).cloned());
    if snap.status == PlaybackStatus::Stopped {
        if let Some(pos) = pb.restored_position_ms {
            if cur.is_some() {
                snap.position_ms = pos;
                if snap.duration_ms <= 0 {
                    if let Some(ref t) = cur {
                        snap.duration_ms = t.duration_ms.max(0) as u64;
                    }
                }
            }
        }
    }
    let current_cached = cur
        .as_ref()
        .map(|t| {
            let acct_id = current_account_id(core);
            t.id.starts_with("local::")
                || core
                    .store
                    .get_cached_track_path_for(&acct_id, &t.id)
                    .ok()
                    .flatten()
                    .is_some()
        })
        .unwrap_or(false);
    let current_cover_path = cur.as_ref().and_then(|t| {
        if t.cover_hash.is_empty() {
            return None;
        }
        core.store
            .read_or_write_cover(&t.cover_hash, None)
            .ok()
            .flatten()
            .map(|p| p.to_string_lossy().to_string())
    });
    let quality_label = cur
        .as_ref()
        .map(|t| t.quality_label().to_string())
        .unwrap_or_else(|| "Lossless".to_string());
    let is_hires = cur.as_ref().map(|t| t.is_hi_res()).unwrap_or(false);
    let spec_detail = cur
        .as_ref()
        .map(|t| format!("{} · {}", t.sample_format_text(), t.codec.to_uppercase()))
        .unwrap_or_default();

    PlayerStatePayload {
        snapshot: snap,
        current_track: cur,
        queue: pb.queue.clone(),
        queue_index: pb.queue_index.map(|i| i as i32).unwrap_or(-1),
        shuffle_on: pb.shuffle_on,
        repeat_on: pb.repeat_on,
        repeat_mode: if pb.repeat_mode.is_empty() {
            if pb.repeat_on { "all".to_string() } else { "off".to_string() }
        } else {
            pb.repeat_mode.clone()
        },
        volume: settings.volume,
        muted: settings.muted,
        current_cached,
        current_cover_path,
        quality_label,
        is_hires,
        spec_detail,
        resume_applied_ms: pb.resume_applied_ms,
    }
}

// ── Implementasi Operasi ────────────────────────────────────────────────────

pub fn op_login(server: &str, user: &str, pass: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let server = server.trim().to_string();
    let (user, pass) = (user.trim().to_string(), pass.to_string());
    let res = core.rt.block_on(async {
        let client = BanksalClient::new(&server, None)?;
        let (sess, token) = client
            .login_and_mint_token(&user, &pass, "BANKSAL Android")
            .await?;
        let token = token.unwrap_or_default();
        let u = sess.user.unwrap_or_default();
        let srv = server.trim_end_matches('/').to_string();
        let acct = SavedAccount {
            id: String::new(),
            server_url: srv,
            username: u.username,
            server_user_id: u.id,
            tier: banksal_core::models::normalize_tier(&u.tier),
            token_hint: token.chars().take(10).collect::<String>() + "…",
            token,
            active: true,
        };
        Ok::<_, anyhow::Error>((client, acct))
    });
    match res {
        Ok((cli, acct)) => {
            // Isolasi akun penuh: hentikan musik & kosongkan antrean akun sebelumnya
            reset_playback_for_account_change(&core);
            let reconciled = core
                .store
                .reconcile_login_account(acct.clone(), true)
                .unwrap_or(acct);
            let _ = core.store.claim_legacy_cached_tracks(&reconciled.id);
            *core.client.lock().unwrap() = Some(cli);
            *core.account.lock().unwrap() = Some(reconciled.clone());
            core.audio.set_stream_cache_account(&reconciled.id);
            ok_json(reconciled)
        }
        Err(e) => {
            let en = core_is_english(&core);
            err_json_login(&e, en, false)
        }
    }
}

pub fn op_login_token(server: &str, token: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let (server, token) = (server.trim().to_string(), token.trim().to_string());
    let res = core.rt.block_on(async {
        let client = BanksalClient::new(&server, Some(token.clone()))?;
        let _ = client.list_albums("all", "", "recent", 1, 0).await?;
        let profile = client.get_me_profile().await.ok();
        let quota = client.vault_quota().await.ok();
        let tier = profile
            .as_ref()
            .map(|u| u.tier.clone())
            .filter(|s| !s.is_empty())
            .or_else(|| quota.as_ref().map(|q| q.tier.clone()).filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "free".to_string());
        let srv = server.trim_end_matches('/').to_string();
        let acct = SavedAccount {
            id: if profile.is_some() {
                String::new()
            } else {
                format!("token@{srv}")
            },
            server_url: srv,
            username: profile
                .as_ref()
                .map(|u| u.username.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Token API".to_string()),
            server_user_id: profile.as_ref().map(|u| u.id).unwrap_or(0),
            tier: banksal_core::models::normalize_tier(&tier),
            token_hint: token.chars().take(10).collect::<String>() + "…",
            token,
            active: true,
        };
        Ok::<_, anyhow::Error>((client, acct))
    });
    match res {
        Ok((cli, acct)) => {
            // Isolasi akun penuh: hentikan musik & kosongkan antrean akun sebelumnya
            reset_playback_for_account_change(&core);
            let reconciled = core
                .store
                .reconcile_login_account(acct.clone(), true)
                .unwrap_or(acct);
            let _ = core.store.claim_legacy_cached_tracks(&reconciled.id);
            *core.client.lock().unwrap() = Some(cli);
            *core.account.lock().unwrap() = Some(reconciled.clone());
            core.audio.set_stream_cache_account(&reconciled.id);
            ok_json(reconciled)
        }
        Err(e) => {
            let en = core_is_english(&core);
            err_json_login(&e, en, true)
        }
    }
}

pub fn op_logout() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.audio.stop_and_release_sync();
    if let Some(cli) = core.client.lock().unwrap().take() {
        core.rt.spawn(async move {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), cli.logout()).await;
        });
    }
    if let Some(acct) = core.account.lock().unwrap().take() {
        let _ = core.store.clear_all_playback_state(&acct.id);
        let _ = core.audio.clear_stream_cache_for_account(&acct.id);
        let _ = core.store.remove_account(&acct.id);
    }
    core.audio.set_stream_cache_account("local");
    let mut pb = core.playback.lock().unwrap();
    pb.queue.clear();
    pb.queue_index = None;
    pb.shuffle_order.clear();
    pb.generation = pb.generation.wrapping_add(1);
    pb.last_ended_gen = None;
    pb.released_resume_pos_ms = None;
    pb.restored_position_ms = None;
    pb.resume_applied_ms = None;
    ok_json(true)
}

pub fn op_vault_quota() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(VaultQuota::default());
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.vault_quota()) {
        Ok(q) => ok_json(q),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_load_library(scope: &str, query: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(LibraryPayload {
            tracks: Vec::new(),
            artists: Vec::new(),
            albums: Vec::new(),
        });
    };
    let en = core_is_english(&core);
    let api_scope = if scope == "global" || scope == "personal" {
        scope.to_string()
    } else {
        "all".to_string()
    };
    let q = query.to_string();
    let res = core.rt.block_on(async {
        let (tracks_r, artists_r, albums_r) = tokio::join!(
            cli.list_all_tracks(&api_scope, &q, "", ""),
            cli.list_artists(&api_scope, &q, 200),
            cli.list_albums(&api_scope, &q, "recent", 200, 0)
        );
        Ok::<_, banksal_core::ApiError>(LibraryPayload {
            tracks: tracks_r?.tracks,
            artists: artists_r?.artists,
            albums: albums_r?.albums,
        })
    });
    match res {
        Ok(mut p) => {
            core.store.apply_track_meta_overrides(&mut p.tracks);
            ok_json(p)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_load_album_detail(artist: &str, album: &str, scope: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all"
    };
    match core.rt.block_on(cli.album_detail(artist, album, api_scope)) {
        Ok(mut d) => {
            d.tracks.sort_by(|a, b| {
                a.disc_no
                    .cmp(&b.disc_no)
                    .then_with(|| a.track_no.cmp(&b.track_no))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            core.store.apply_track_meta_overrides(&mut d.tracks);
            ok_json(d.tracks)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_load_artist_tracks(artist: &str, scope: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all"
    };
    match core
        .rt
        .block_on(cli.list_all_tracks(api_scope, "", artist, ""))
    {
        Ok(mut p) => {
            p.tracks.sort_by(|a, b| {
                a.album
                    .to_lowercase()
                    .cmp(&b.album.to_lowercase())
                    .then_with(|| a.disc_no.cmp(&b.disc_no))
                    .then_with(|| a.track_no.cmp(&b.track_no))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            ok_json(p.tracks)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_scan_local_music(mode: &str, custom_folders: &str, min_secs: u32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let skip_banksal = core.settings.lock().unwrap().local_skip_banksal_folder;
    let roots = if mode.eq_ignore_ascii_case("custom") {
        banksal_core::local_music::parse_custom_folders(custom_folders)
    } else {
        banksal_core::local_music::default_auto_music_dirs()
    };
    let tracks = banksal_core::local_music::scan_local_music_with_options(
        &roots,
        min_secs,
        skip_banksal,
        Some(&core.store),
    );
    ok_json(tracks)
}

pub fn op_fetch_cover_path(cover_hash: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if cover_hash.trim().is_empty() {
        return ok_json(Option::<String>::None);
    }
    if let Ok(Some(path)) = core.store.read_or_write_cover(cover_hash, None) {
        return ok_json(Some(path.to_string_lossy().to_string()));
    }
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(Option::<String>::None);
    };
    match core.rt.block_on(cli.fetch_cover_bytes(cover_hash)) {
        Ok(bytes) => {
            let p = core
                .store
                .read_or_write_cover(cover_hash, Some(&bytes))
                .ok()
                .flatten()
                .map(|p| p.to_string_lossy().to_string());
            ok_json(p)
        }
        Err(_) => ok_json(Option::<String>::None),
    }
}

pub fn op_fetch_lyrics(track_id: &str) -> String {
    op_fetch_lyrics_from_source(track_id, "auto")
}

pub fn op_fetch_lyrics_from_source(track_id: &str, provider: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let prov = provider.trim().to_ascii_lowercase();
    let is_auto = prov.is_empty() || prov == "auto";

    // Ambil metadata track aktif dari antrean agar pencarian daring (LRCLIB / LyricsPlus / KuGou / dll.) akurat
    let meta_track = {
        let pb = core.playback.lock().unwrap();
        pb.queue
            .iter()
            .find(|t| t.id == track_id)
            .cloned()
            .or_else(|| pb.queue_index.and_then(|i| pb.queue.get(i).cloned()))
    };

    let cache_key = if let Some(ref t) = meta_track {
        format!(
            "{}|{}",
            t.artist.trim().to_ascii_lowercase(),
            t.title.trim().to_ascii_lowercase()
        )
    } else {
        track_id.to_string()
    };

    let auto_enabled = core.settings.lock().unwrap().auto_lyrics_enabled;

    let expected_dur_ms = meta_track
        .as_ref()
        .map(|t| if t.duration_ms > 0 { t.duration_ms } else { t.duration * 1000 })
        .unwrap_or(0);

    // Jika mode Auto, cek cache SQLite terlebih dulu (menghormati sumber pilihan manual user sebelumnya).
    // Mengembalikan fallback secara langsung (non-blocking) agar UI Android tidak pernah macet menunggu jaringan,
    // lalu bila belum ada timing kata & bukan pilihan manual, coba upgrade word-synced sekali di latar belakang.
    let spawn_bg_word_upgrade =
        |core: &Arc<MobileCore>, ck: String, trk: PlayerTrack, existing: Vec<LyricLine>| {
            let should_try = {
                let mut set = core.word_sync_attempted.lock().unwrap();
                set.insert(ck.clone())
            };
            if !should_try {
                return;
            }
            let store_bg = core.store.clone();
            let dur = if trk.duration_ms > 0 {
                trk.duration_ms
            } else {
                trk.duration * 1000
            };
            core.rt.spawn(async move {
                if let Some(fetched) = banksal_core::lyrics::fetch_word_synced_lyrics(
                    &trk.title, &trk.artist, &trk.album, dur,
                )
                .await
                {
                    let lines = banksal_core::lyrics::clean_lyric_lines(fetched.lines);
                    let text = banksal_core::lyrics::clean_plain_lyrics(&fetched.text);
                    if banksal_core::lyrics::has_word_timing(&lines)
                        && (existing.is_empty()
                            || banksal_core::lyrics::lyrics_text_compatible(&existing, &lines))
                    {
                        let _ = store_bg.save_cached_lyrics(&ck, &fetched.source, &lines, &text);
                    }
                }
            });
        };

    if is_auto {
        if let Ok(Some((lines, text, source))) = core.store.get_cached_lyrics(&cache_key) {
            let lines = banksal_core::lyrics::clean_lyric_lines(lines);
            let text = banksal_core::lyrics::clean_plain_lyrics(&text);
            let plausible = banksal_core::lyrics::lyrics_duration_plausible(&lines, expected_dur_ms);
            if plausible && (!lines.is_empty() || !text.is_empty()) {
                let is_manual_choice = source.ends_with("(Manual)");
                if auto_enabled
                    && !is_manual_choice
                    && !banksal_core::lyrics::has_word_timing(&lines)
                {
                    if let Some(t) = meta_track.clone() {
                        spawn_bg_word_upgrade(&core, cache_key.clone(), t, lines.clone());
                    }
                }
                return ok_json(LyricsPayload {
                    lines,
                    text,
                    source,
                });
            }
        }
    }

    // Mode Server eksplisit atau fallback Auto ke lirik lokal / server BANKSAL
    if is_auto || prov == "server" {
        if let Some(raw_path) = track_id.strip_prefix("local::") {
            let p = PathBuf::from(raw_path);
            if let Some((lines, text)) = banksal_core::local_music::read_local_track_lyrics(&p) {
                let lines = banksal_core::lyrics::clean_lyric_lines(lines);
                let text = banksal_core::lyrics::clean_plain_lyrics(&text);
                if !lines.is_empty() || !text.is_empty() {
                    let src = if prov == "server" {
                        "Lokal (Manual)".to_string()
                    } else {
                        "Lokal".to_string()
                    };
                    if prov == "server" {
                        let _ = core.store.save_cached_lyrics(&cache_key, &src, &lines, &text);
                    } else if auto_enabled && !banksal_core::lyrics::has_word_timing(&lines) {
                        if let Some(t) = meta_track.clone() {
                            spawn_bg_word_upgrade(&core, cache_key.clone(), t, lines.clone());
                        }
                    }
                    return ok_json(LyricsPayload {
                        lines,
                        text,
                        source: src,
                    });
                }
            }
        } else if let Some(cli) = core.client.lock().unwrap().clone() {
            if let Ok(r) = core.rt.block_on(cli.track_lyrics(track_id)) {
                let lines = banksal_core::lyrics::clean_lyric_lines(r.lines);
                let text = banksal_core::lyrics::clean_plain_lyrics(&r.text);
                if banksal_core::lyrics::lyrics_duration_plausible(&lines, expected_dur_ms)
                    && (!lines.is_empty() || !text.is_empty())
                {
                    let src = if prov == "server" {
                        "Server (Manual)".to_string()
                    } else {
                        "Server".to_string()
                    };
                    let _ = core.store.save_cached_lyrics(&cache_key, &src, &lines, &text);
                    if is_auto && auto_enabled && !banksal_core::lyrics::has_word_timing(&lines) {
                        if let Some(t) = meta_track.clone() {
                            spawn_bg_word_upgrade(&core, cache_key.clone(), t, lines.clone());
                        }
                    }
                    return ok_json(LyricsPayload {
                        lines,
                        text,
                        source: src,
                    });
                }
            }
        }
        if prov == "server" {
            return ok_json(LyricsPayload {
                lines: Vec::new(),
                text: String::new(),
                source: "Server (0)".to_string(),
            });
        }
    }

    // Pencarian daring (Auto jika aktif di setelan, atau provider manual yang diminta pengguna)
    if !is_auto || auto_enabled {
        if let Some(t) = meta_track {
            let dur = if t.duration_ms > 0 { t.duration_ms } else { t.duration * 1000 };
            let online = core.rt.block_on(banksal_core::lyrics::fetch_lyrics_from_provider(
                &prov, &t.title, &t.artist, &t.album, dur,
            ));
            if let Some(fetched) = online {
                let lines = banksal_core::lyrics::clean_lyric_lines(fetched.lines);
                let text = banksal_core::lyrics::clean_plain_lyrics(&fetched.text);
                if !lines.is_empty() || !text.is_empty() {
                    let src = if !is_auto && !fetched.source.ends_with("(Manual)") {
                        format!("{} (Manual)", fetched.source)
                    } else {
                        fetched.source
                    };
                    let _ = core.store.save_cached_lyrics(&cache_key, &src, &lines, &text);
                    return ok_json(LyricsPayload {
                        lines,
                        text,
                        source: src,
                    });
                }
            }
        }
    }

    ok_json(LyricsPayload {
        lines: Vec::new(),
        text: String::new(),
        source: if is_auto { String::new() } else { format!("{prov} (0)") },
    })
}

pub fn op_play_queue(tracks_json: &str, index: i32, start_pos_ms: u64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let tracks: Vec<PlayerTrack> = match serde_json::from_str(tracks_json) {
        Ok(t) => t,
        Err(e) => return err_json(format!("JSON antrean tidak valid: {e}")),
    };
    if tracks.is_empty() {
        return err_json("Antrean kosong");
    }
    let idx = (index.max(0) as usize).min(tracks.len() - 1);
    let (tracks, idx) = dedup_queue(tracks, idx);
    let track = tracks[idx].clone();
    // Simpan progres lagu sebelumnya sebelum antrean diganti.
    save_current_track_progress(&core, None, false);
    let resumed = if start_pos_ms == 0 {
        maybe_resume_pos(&core, &track)
    } else {
        None
    };
    let effective_start = resumed.unwrap_or(start_pos_ms);
    let gen = {
        let mut pb = core.playback.lock().unwrap();
        let len = tracks.len();
        pb.queue = tracks;
        pb.queue_index = Some(idx);
        pb.shuffle_order = if pb.shuffle_on {
            build_shuffle_order(len, idx, current_seed())
        } else {
            Vec::new()
        };
        pb.generation = pb.generation.wrapping_add(1);
        pb.last_ended_gen = None;
        pb.released_resume_pos_ms = None;
        pb.preloaded_for_gen = None;
        pb.preloaded_next_idx = None;
        pb.restored_position_ms = None;
        pb.resume_applied_ms = resumed;
        pb.generation
    };
    if let Err(e) = start_track_on_engine(&core, &track, effective_start, gen) {
        return err_json(e.to_string());
    }
    save_session_now(&core, Some(effective_start));
    ok_json(build_player_state(&core))
}

pub fn op_play_queue_index(index: i32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    save_current_track_progress(&core, None, false);
    let (track, gen, resumed) = {
        let mut pb = core.playback.lock().unwrap();
        let idx = index.max(0) as usize;
        if idx >= pb.queue.len() {
            return err_json("Indeks antrean di luar batas");
        }
        let track = pb.queue[idx].clone();
        let resumed = {
            drop(pb);
            let r = maybe_resume_pos(&core, &track);
            pb = core.playback.lock().unwrap();
            r
        };
        pb.queue_index = Some(idx);
        if pb.shuffle_on {
            pb.shuffle_order = build_shuffle_order(pb.queue.len(), idx, current_seed());
        }
        pb.generation = pb.generation.wrapping_add(1);
        pb.last_ended_gen = None;
        pb.released_resume_pos_ms = None;
        pb.preloaded_for_gen = None;
        pb.preloaded_next_idx = None;
        pb.restored_position_ms = None;
        pb.resume_applied_ms = resumed;
        (track, pb.generation, resumed)
    };
    let effective_start = resumed.unwrap_or(0);
    if let Err(e) = start_track_on_engine(&core, &track, effective_start, gen) {
        return err_json(e.to_string());
    }
    save_session_now(&core, Some(effective_start));
    ok_json(build_player_state(&core))
}

pub fn op_toggle_play() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let resume_pos = core.playback.lock().unwrap().released_resume_pos_ms.take();
    let idle_released = core.audio.take_released_by_idle();
    let snap = core.audio.snapshot();
    if let Some(pos) = resume_pos {
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    if idle_released || !core.audio.is_stream_active() {
        let pos = if snap.status == PlaybackStatus::Paused {
            snap.position_ms
        } else {
            0
        };
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    match snap.status {
        PlaybackStatus::Playing => {
            let pos = snap.position_ms;
            core.audio.pause();
            save_current_track_progress(&core, Some(pos), false);
            save_session_now(&core, Some(pos));
        }
        PlaybackStatus::Paused | PlaybackStatus::Loading => {
            core.playback.lock().unwrap().restored_position_ms = None;
            core.audio.resume();
            save_session_now(&core, None);
        }
        _ => {
            let _ = advance_queue(&core, 0, 0);
        }
    }
    ok_json(build_player_state(&core))
}

pub fn op_pause() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let pos = core.audio.snapshot().position_ms;
    core.audio.pause();
    save_current_track_progress(&core, Some(pos), false);
    save_session_now(&core, Some(pos));
    ok_json(build_player_state(&core))
}

pub fn op_resume() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let resume_pos = core.playback.lock().unwrap().released_resume_pos_ms.take();
    let idle_released = core.audio.take_released_by_idle();
    let snap = core.audio.snapshot();
    if let Some(pos) = resume_pos {
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    if idle_released || !core.audio.is_stream_active() {
        let pos = if snap.status == PlaybackStatus::Paused {
            snap.position_ms
        } else {
            0
        };
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    core.playback.lock().unwrap().restored_position_ms = None;
    match snap.status {
        PlaybackStatus::Paused | PlaybackStatus::Loading => core.audio.resume(),
        PlaybackStatus::Playing => {}
        _ => {
            let _ = advance_queue(&core, 0, 0);
        }
    }
    save_session_now(&core, None);
    ok_json(build_player_state(&core))
}

pub fn op_stop_and_release() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let pos = core.audio.snapshot().position_ms;
    let has_queue = core.playback.lock().unwrap().queue_index.is_some();
    if has_queue {
        save_current_track_progress(&core, Some(pos), false);
        save_session_now(&core, Some(pos));
    }
    {
        let mut pb = core.playback.lock().unwrap();
        pb.generation = pb.generation.wrapping_add(1);
        pb.released_resume_pos_ms = None;
        pb.restored_position_ms = None;
        pb.resume_applied_ms = None;
    }
    core.audio.stop_and_release_sync();
    ok_json(build_player_state(&core))
}

pub fn op_focus_loss_release() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let pos = core.audio.snapshot().position_ms;
    save_current_track_progress(&core, Some(pos), false);
    save_session_now(&core, Some(pos));
    {
        let mut pb = core.playback.lock().unwrap();
        pb.generation = pb.generation.wrapping_add(1);
        pb.released_resume_pos_ms = Some(pos);
        pb.restored_position_ms = Some(pos);
        pb.resume_applied_ms = None;
    }
    core.audio.stop_and_release_sync();
    ok_json(build_player_state(&core))
}

pub fn op_next() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if let Err(e) = advance_queue(&core, 1, 0) {
        return err_json(e.to_string());
    }
    ok_json(build_player_state(&core))
}

pub fn op_prev() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if let Err(e) = advance_queue(&core, -1, 0) {
        return err_json(e.to_string());
    }
    ok_json(build_player_state(&core))
}

pub fn op_seek_ms(ms: u64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.audio.seek_ms(ms);
    core.playback.lock().unwrap().resume_applied_ms = None;
    save_current_track_progress(&core, Some(ms), false);
    save_session_now(&core, Some(ms));
    ok_json(build_player_state(&core))
}

pub fn op_set_volume(vol: f32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let v = vol.clamp(0.0, 1.0);
    {
        let mut s = core.settings.lock().unwrap();
        s.volume = v;
        if v > 0.0 && s.muted {
            s.muted = false;
            core.audio.set_muted(false);
        }
        core.audio.set_volume(v);
        let _ = core.store.save_settings(&s);
        sync_active_output_profile(&core, &s);
    }
    ok_json(v)
}

fn sync_active_output_profile(core: &MobileCore, s: &AppSettings) {
    if !s.output_profiles_enabled {
        return;
    }
    let key = s.active_output_profile_key.trim();
    if key.is_empty() {
        return;
    }
    if let Ok(Some(mut prof)) = core.store.get_output_profile(key) {
        prof.exclusive_bit_perfect = s.exclusive_bit_perfect;
        prof.bit_perfect_app_volume = s.bit_perfect_app_volume;
        prof.bit_perfect_volume_mode = s.bit_perfect_volume_mode.clone();
        prof.safe_volume = s.volume.clamp(0.0, 1.0);
        prof.eq_enabled = s.eq_enabled;
        prof.eq_preset = s.eq_preset.clone();
        let _ = core.store.upsert_output_profile(prof);
    }
}

pub fn op_set_muted(muted: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    {
        let mut s = core.settings.lock().unwrap();
        s.muted = muted;
        core.audio.set_muted(muted);
        let _ = core.store.save_settings(&s);
    }
    ok_json(muted)
}

pub fn op_set_shuffle(on: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    {
        let mut pb = core.playback.lock().unwrap();
        pb.shuffle_on = on;
        if on {
            let cur = pb.queue_index.unwrap_or(0);
            pb.shuffle_order = build_shuffle_order(pb.queue.len(), cur, current_seed());
        } else {
            pb.shuffle_order.clear();
        }
        pb.preloaded_for_gen = None;
        pb.preloaded_next_idx = None;
    }
    core.audio.clear_next();
    save_session_now(&core, None);
    ok_json(on)
}

pub fn op_set_repeat_mode(mode: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let norm = match mode.trim().to_ascii_lowercase().as_str() {
        "one" | "single" | "track" => "one",
        "all" | "queue" | "true" => "all",
        _ => "off",
    };
    {
        let mut pb = core.playback.lock().unwrap();
        pb.repeat_mode = norm.to_string();
        pb.repeat_on = norm != "off";
        pb.preloaded_for_gen = None;
        pb.preloaded_next_idx = None;
    }
    core.audio.clear_next();
    save_session_now(&core, None);
    ok_json(norm.to_string())
}

pub fn op_get_player_state() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    ok_json(build_player_state(&core))
}

pub fn op_get_settings() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let s = core.settings.lock().unwrap().clone();
    ok_json(s)
}

pub fn op_save_settings(settings_json: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let mut new_s: AppSettings = match serde_json::from_str(settings_json) {
        Ok(s) => s,
        Err(e) => return err_json(format!("JSON setelan tidak valid: {e}")),
    };
    let need_reconfigure = {
        let mut guard = core.settings.lock().unwrap();
        // Volume & mute dikelola lewat endpoint khusus (`set_volume`/`set_muted`),
        // sehingga perubahan tema, DAC, atau setelan lain TIDAK pernah menimpa volume aktif!
        new_s.volume = guard.volume;
        new_s.muted = guard.muted;
        let changed = guard.exclusive_bit_perfect != new_s.exclusive_bit_perfect
            || guard.direct_dac_device != new_s.direct_dac_device
            || guard.android_pcm_format != new_s.android_pcm_format
            || guard.android_perf_mode != new_s.android_perf_mode
            || guard.channel_mode != new_s.channel_mode
            || guard.bit_perfect_volume_mode != new_s.bit_perfect_volume_mode;
        *guard = new_s.clone();
        let _ = core.store.save_settings(&guard);
        sync_active_output_profile(&core, &guard);
        changed
    };
    apply_audio_settings(&core.audio, &new_s);
    banksal_core::client::set_default_accept_language(if core_is_english(&core) { "en" } else { "id" });
    if need_reconfigure {
        core.audio
            .reconfigure_output(None, new_s.exclusive_bit_perfect);
    }
    ok_json(new_s)
}

pub fn op_list_dac_devices() -> String {
    let english = get_core()
        .ok()
        .map(|c| {
            let lang = c.settings.lock().unwrap().language.trim().to_ascii_lowercase();
            lang == "en" || lang == "english"
        })
        .unwrap_or(false);
    let mut devs = vec![DacDeviceInfo {
        hw_id: "auto".to_string(),
        name: if english {
            "Automatic (USB DAC Priority)".to_string()
        } else {
            "Otomatis (Prioritas USB DAC)".to_string()
        },
        subtitle: if english {
            "Choose USB Direct (UAC) automatically when connected".to_string()
        } else {
            "Pilih USB Direct (UAC) otomatis bila terhubung".to_string()
        },
        rates_label: "Auto".to_string(),
        is_usb: false,
        profile_key: String::new(),
    }];
    devs.extend(AudioEngine::list_dac_devices());
    if english {
        for d in &mut devs {
            d.subtitle = d
                .subtitle
                .replace("Izin USB aktif", "USB permission granted")
                .replace("Minta izin USB saat play", "Grant USB permission on play")
                .replace("Tidak ada perangkat USB terhubung", "No USB device connected");
        }
    }
    ok_json(devs)
}

pub fn op_list_output_profiles() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core.store.list_output_profiles() {
        Ok(list) => ok_json(list),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_save_output_profile(profile_json: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let prof: OutputDeviceProfile = match serde_json::from_str(profile_json) {
        Ok(p) => p,
        Err(e) => return err_json(format!("JSON profil output tidak valid: {e}")),
    };
    if prof.profile_key.trim().is_empty() {
        return err_json("Kunci profil output tidak boleh kosong");
    }
    let saved = match core.store.upsert_output_profile(prof) {
        Ok(p) => p,
        Err(e) => return err_json(e.to_string()),
    };
    let maybe_reconf = {
        let mut s = core.settings.lock().unwrap();
        if s.output_profiles_enabled && s.active_output_profile_key == saved.profile_key {
            let need = s.exclusive_bit_perfect != saved.exclusive_bit_perfect
                || s.bit_perfect_volume_mode != saved.bit_perfect_volume_mode;
            apply_profile_to_settings(&saved, &mut s);
            let _ = core.store.save_settings(&s);
            apply_audio_settings(&core.audio, &s);
            if need {
                Some(s.exclusive_bit_perfect)
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some(ex) = maybe_reconf {
        if core.audio.is_stream_active() {
            core.audio.reconfigure_output(None, ex);
        } else {
            core.audio.stop_and_release_sync();
        }
    }
    ok_json(saved)
}

pub fn op_delete_output_profile(profile_key: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if let Err(e) = core.store.delete_output_profile(profile_key) {
        return err_json(e.to_string());
    }
    {
        let mut s = core.settings.lock().unwrap();
        if s.active_output_profile_key == profile_key {
            s.active_output_profile_key.clear();
            let _ = core.store.save_settings(&s);
        }
    }
    match core.store.list_output_profiles() {
        Ok(list) => ok_json(list),
        Err(e) => err_json(e.to_string()),
    }
}

fn apply_profile_to_settings(prof: &OutputDeviceProfile, s: &mut AppSettings) {
    s.exclusive_bit_perfect = prof.exclusive_bit_perfect;
    s.bit_perfect_app_volume = prof.bit_perfect_app_volume;
    if !prof.bit_perfect_volume_mode.trim().is_empty() {
        s.bit_perfect_volume_mode = prof.bit_perfect_volume_mode.clone();
    }
    s.volume = prof.safe_volume.clamp(0.0, 1.0);
    s.eq_enabled = prof.eq_enabled;
    if !prof.eq_preset.trim().is_empty() {
        s.eq_preset = prof.eq_preset.clone();
        if let Some((pre, bands)) = banksal_core::eq::EqConfig::preset_gains(&prof.eq_preset) {
            s.eq_preamp_db = pre;
            s.eq_bands = bands;
        }
    }
}

pub fn op_activate_output_profile(
    profile_key: &str,
    display_name: &str,
    output_kind: &str,
    direct_hw_id: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let clean_key = profile_key.trim();
    if clean_key.is_empty() {
        return err_json("Kunci profil kosong");
    }
    let prof = match core.store.get_output_profile(clean_key) {
        Ok(Some(mut existing)) => {
            if existing.display_name.trim().is_empty() && !display_name.trim().is_empty() {
                existing.display_name = display_name.trim().to_string();
                let _ = core.store.upsert_output_profile(existing.clone());
            }
            existing
        }
        _ => {
            let def = OutputDeviceProfile::default_for(clean_key, display_name, output_kind);
            core.store.upsert_output_profile(def.clone()).unwrap_or(def)
        }
    };

    let (new_s, need_reconf) = {
        let mut s = core.settings.lock().unwrap();
        let prev_ex = s.exclusive_bit_perfect;
        let prev_dac = s.direct_dac_device.clone();
        let prev_vmode = s.bit_perfect_volume_mode.clone();
        s.active_output_profile_key = prof.profile_key.clone();
        if !direct_hw_id.trim().is_empty() {
            s.direct_dac_device = direct_hw_id.trim().to_string();
        }
        if s.output_profiles_enabled {
            apply_profile_to_settings(&prof, &mut s);
        }
        let _ = core.store.save_settings(&s);
        let changed = prev_ex != s.exclusive_bit_perfect
            || prev_dac != s.direct_dac_device
            || prev_vmode != s.bit_perfect_volume_mode;
        (s.clone(), changed)
    };
    apply_audio_settings(&core.audio, &new_s);

    let snap = core.audio.snapshot();
    let is_active_audio = matches!(
        snap.status,
        PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
    );
    if need_reconf && is_active_audio {
        core.audio
            .reconfigure_output(None, new_s.exclusive_bit_perfect);
    }

    ok_json(ActivateOutputProfilePayload {
        profile: prof,
        settings: new_s,
        player: build_player_state(&core),
    })
}

pub fn op_usb_dac_detached() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let snap = core.audio.snapshot();
    let auto_pause = core.settings.lock().unwrap().usb_detach_auto_pause;
    let should_pause = auto_pause
        && (snap.direct_exclusive_active
            || matches!(snap.status, PlaybackStatus::Playing | PlaybackStatus::Loading));

    if should_pause {
        let pos = snap.position_ms;
        {
            let mut pb = core.playback.lock().unwrap();
            pb.generation = pb.generation.wrapping_add(1);
            pb.released_resume_pos_ms = Some(pos);
        }
        core.audio.stop_and_release_sync();
    } else if snap.direct_exclusive_active {
        core.audio.reconfigure_output(None, false);
    }

    {
        let mut s = core.settings.lock().unwrap();
        if s.direct_dac_device.starts_with("usb_direct:") {
            s.direct_dac_device = "auto".to_string();
        }
        let _ = core.store.save_settings(&s);
        apply_audio_settings(&core.audio, &s);
    }
    ok_json(build_player_state(&core))
}

pub fn op_request_usb_permission(hw_id: &str) -> String {
    match AudioEngine::request_android_usb_permission(hw_id) {
        Ok(granted) => {
            if let Ok(core) = get_core() {
                let ex = core.settings.lock().unwrap().exclusive_bit_perfect;
                core.audio.reconfigure_output(None, ex);
            }
            ok_json(granted)
        }
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_toggle_favorite(track_id: &str, favorite: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.set_favorite(track_id, favorite)) {
        Ok(_) => {
            let mut pb = core.playback.lock().unwrap();
            for t in pb.queue.iter_mut() {
                if t.id == track_id {
                    t.favorite = favorite;
                }
            }
            ok_json(favorite)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_toggle_cache(track_json: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let track: PlayerTrack = match serde_json::from_str(track_json) {
        Ok(t) => t,
        Err(e) => return err_json(format!("JSON track tidak valid: {e}")),
    };
    if track.id.starts_with("local::") {
        return ok_json(true);
    }
    let snapshot = session_snapshot(&core);
    let acct_id = snapshot
        .as_ref()
        .map(|(_, id)| id.clone())
        .unwrap_or_else(|| current_account_id(&core));
    if core
        .store
        .get_cached_track_path_for(&acct_id, &track.id)
        .ok()
        .flatten()
        .is_some()
    {
        let _ = core.store.remove_cached_track_for(&acct_id, &track.id);
        return ok_json(false);
    }
    let Some((cli, acct_id)) = snapshot else {
        return err_json("Belum login");
    };
    let tid = track.id.clone();
    let expected_hint = track.size_bytes.max(0) as u64;
    if let Ok(mut map) = core.download_progress.lock() {
        map.insert(
            tid.clone(),
            DownloadProgressItem {
                downloaded_bytes: 0,
                total_bytes: expected_hint,
            },
        );
    }
    let core_prog = core.clone();
    let tid_prog = tid.clone();
    let res = core.rt.block_on(async {
        let stream = cli.track_stream(&track.id).await?;
        let bytes = cli
            .download_stream_bytes_with_progress(&stream, |dl, tot| {
                let total = if tot > 0 { tot } else { expected_hint };
                if let Ok(mut map) = core_prog.download_progress.lock() {
                    map.insert(
                        tid_prog.clone(),
                        DownloadProgressItem {
                            downloaded_bytes: dl,
                            total_bytes: total,
                        },
                    );
                }
            })
            .await?;
        core.store.store_cached_audio_for(&acct_id, &track, &bytes)?;
        Ok::<_, anyhow::Error>(true)
    });
    if let Ok(mut map) = core.download_progress.lock() {
        map.remove(&tid);
    }
    match res {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_get_download_progress() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let snap = core
        .download_progress
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default();
    ok_json(snap)
}

pub fn op_list_favorites() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(Vec::<PlayerTrack>::new());
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.list_favorites()) {
        Ok(res) => ok_json(res.tracks),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_list_playlists() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(Vec::<PlaylistSummary>::new());
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.list_playlists()) {
        Ok(res) => ok_json(res.playlists),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_get_playlist(id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.get_playlist(id)) {
        Ok(detail) => ok_json(PlaylistDetailResponse {
            playlist: detail.playlist,
            tracks: detail.tracks,
        }),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_create_playlist(name: &str, description: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    if name.trim().is_empty() {
        return err_json("Nama playlist tidak boleh kosong");
    }
    match core.rt.block_on(cli.create_playlist(name, description)) {
        Ok(pl) => ok_json(pl),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_update_playlist(id: &str, name: &str, description: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    if name.trim().is_empty() {
        return err_json(if en {
            "Playlist name cannot be empty"
        } else {
            "Nama playlist tidak boleh kosong"
        });
    }
    match core
        .rt
        .block_on(cli.update_playlist(id, name, description))
    {
        Ok(pl) => ok_json(pl),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_delete_playlist(id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.delete_playlist(id)) {
        Ok(()) => ok_json(true),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_add_track_to_playlist(playlist_id: &str, track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.add_track_to_playlist(playlist_id, track_id)) {
        Ok(()) => ok_json(true),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_remove_track_from_playlist(playlist_id: &str, position: i32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    if position < 0 {
        return err_json("Posisi lagu tidak valid");
    }
    match core
        .rt
        .block_on(cli.remove_track_from_playlist(playlist_id, position as usize))
    {
        Ok(()) => ok_json(true),
        Err(e) => err_json_api(&e, en),
    }
}

// ── Fase 6: Multi-Akun, Statistik Profil Nyata & Upload Personal Vault ──────

pub fn op_list_accounts() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let list = core.store.list_accounts().unwrap_or_default();
    ok_json(list)
}

pub fn op_switch_account(account_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    reset_playback_for_account_change(&core);
    match core.store.switch_active_account(account_id) {
        Ok(Some(acct)) => {
            if let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
                *core.client.lock().unwrap() = Some(cli);
                *core.account.lock().unwrap() = Some(acct.clone());
                core.audio.set_stream_cache_account(&acct.id);
                ok_json(acct)
            } else {
                err_json(if core_is_english(&core) {
                    "Saved account has an invalid server URL."
                } else {
                    "URL server pada akun tersimpan tidak valid."
                })
            }
        }
        Ok(None) => err_json(if core_is_english(&core) {
            "Account not found."
        } else {
            "Akun tidak ditemukan."
        }),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_remove_account(account_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let target_creds = core
        .store
        .list_accounts()
        .ok()
        .and_then(|list| list.into_iter().find(|a| a.id == account_id))
        .map(|a| (a.server_url, a.token));
    let is_removing_active = core
        .account
        .lock()
        .unwrap()
        .as_ref()
        .map(|a| a.id == account_id)
        .unwrap_or(false);
    if is_removing_active {
        core.audio.stop();
        *core.client.lock().unwrap() = None;
        *core.account.lock().unwrap() = None;
    }
    let _ = core.store.clear_all_playback_state(account_id);
    let _ = core.audio.clear_stream_cache_for_account(account_id);
    if let Err(e) = core.store.remove_account(account_id) {
        return err_json(e.to_string());
    }
    if let Some((server_url, token)) = target_creds {
        if !server_url.trim().is_empty() && !token.trim().is_empty() {
            if let Ok(cli) = BanksalClient::new(&server_url, Some(token)) {
                core.rt.spawn(async move {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), cli.logout())
                        .await;
                });
            }
        }
    }
    let remaining = core.store.list_accounts().unwrap_or_default();
    ok_json(remaining)
}

pub fn op_get_profile() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.get_me_profile()) {
        Ok(user) => {
            if let Ok(Some(acct)) = core.store.active_account() {
                let _ = core.store.backfill_account_identity(
                    &acct.id,
                    user.id,
                    &user.username,
                    &user.tier,
                );
            }
            ok_json(user)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_update_profile(display_name: &str, bio: &str, email: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let display = display_name.trim();
    let bio = bio.trim();
    let email = email.trim();
    match core.rt.block_on(cli.update_me_profile(Some(display), Some(bio), Some(email))) {
        Ok(user) => ok_json(user),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_set_resolved_locale(is_english: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    *core.ui_is_english.lock().unwrap() = Some(is_english);
    banksal_core::client::set_default_accept_language(if is_english { "en" } else { "id" });
    ok_json(true)
}

fn core_is_english(core: &Arc<MobileCore>) -> bool {
    if let Some(resolved) = *core.ui_is_english.lock().unwrap() {
        return resolved;
    }
    let lang = core.settings.lock().unwrap().language.trim().to_ascii_lowercase();
    !matches!(lang.as_str(), "id" | "in" | "indonesian")
}

pub fn op_check_username(username: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    match core.rt.block_on(cli.check_username_availability(username.trim())) {
        Ok(res) => ok_json(res),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_change_username(username: &str, current_password: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    match core
        .rt
        .block_on(cli.change_username(username.trim(), current_password))
    {
        Ok(user) => {
            if let Ok(Some(acct)) = core.store.active_account() {
                let _ = core.store.update_account_username(&acct.id, &user.username);
            }
            ok_json(user)
        }
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_update_profile_v2(
    display_name: &str,
    bio: &str,
    email: &str,
    current_password: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    let display = display_name.trim();
    let bio = bio.trim();
    if bio.chars().count() > 300 {
        return err_json(if en {
            "Bio must be 300 characters or fewer."
        } else {
            "Bio maksimal 300 karakter."
        });
    }
    let email = email.trim();
    let cur_pw = if current_password.is_empty() {
        None
    } else {
        Some(current_password)
    };
    match core
        .rt
        .block_on(cli.update_me_profile_with_password(Some(display), Some(bio), Some(email), cur_pw))
    {
        Ok(res) => ok_json(res),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_request_email_bind(email: &str, current_password: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    let em = email.trim();
    let em_opt = if em.is_empty() { None } else { Some(em) };
    let pw_opt = if current_password.is_empty() {
        None
    } else {
        Some(current_password)
    };
    match core
        .rt
        .block_on(cli.request_email_bind_with_password(em_opt, pw_opt))
    {
        Ok(res) => ok_json(res),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_confirm_email_bind(code: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    match core.rt.block_on(cli.confirm_email_bind(code.trim())) {
        Ok(user) => ok_json(user),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_cancel_pending_email() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    match core.rt.block_on(cli.cancel_pending_email()) {
        Ok(user) => ok_json(user),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_request_password_change_code() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    match core.rt.block_on(cli.request_password_change_code()) {
        Ok(res) => ok_json(res),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_change_password(current_password: &str, new_password: &str) -> String {
    op_change_password_with_code(current_password, new_password, "")
}

pub fn op_change_password_with_code(
    current_password: &str,
    new_password: &str,
    code: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Silakan masuk terlebih dahulu." });
    };
    if new_password.chars().count() < 8 {
        return err_json(if en {
            "New password must be at least 8 characters."
        } else {
            "Kata sandi baru minimal 8 karakter."
        });
    }
    let code_opt = {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    };
    let target_account_id = current_account_id(&core);
    match core
        .rt
        .block_on(cli.change_password_with_code(current_password, new_password, code_opt))
    {
        Ok(Some(new_tok)) => {
            let save_err = if !target_account_id.is_empty() {
                core.store
                    .update_account_token(&target_account_id, &new_tok)
                    .err()
            } else {
                None
            };
            if let Some(ref mut acct) = *core.account.lock().unwrap() {
                if acct.id == target_account_id {
                    acct.token_hint = new_tok.chars().take(10).collect::<String>() + "…";
                    acct.token = new_tok;
                }
            }
            if save_err.is_some() {
                return err_json(if en {
                    "Password updated, but failed to save the new session locally. You may need to sign in again after restarting."
                } else {
                    "Kata sandi diperbarui, tetapi sesi baru gagal disimpan di perangkat. Kamu mungkin perlu masuk ulang setelah aplikasi dimulai ulang."
                });
            }
            ok_json(true)
        }
        Ok(None) => ok_json(false),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_request_password_reset(server_url: &str, email: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let cli = match BanksalClient::new(server_url.trim(), None) {
        Ok(c) => c,
        Err(e) => return err_json(e.user_message(en)),
    };
    match core.rt.block_on(cli.request_password_reset(email.trim())) {
        Ok(_) => ok_json(true),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_confirm_password_reset(
    server_url: &str,
    email: &str,
    code: &str,
    new_password: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    if new_password.chars().count() < 8 {
        return err_json(if en {
            "New password must be at least 8 characters."
        } else {
            "Kata sandi baru minimal 8 karakter."
        });
    }
    let cli = match BanksalClient::new(server_url.trim(), None) {
        Ok(c) => c,
        Err(e) => return err_json(e.user_message(en)),
    };
    match core
        .rt
        .block_on(cli.confirm_password_reset(email.trim(), code.trim(), new_password))
    {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.user_message(en)),
    }
}

pub fn op_upload_avatar(file_path: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let en = core_is_english(&core);
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json(if en { "Please sign in first." } else { "Belum login." });
    };
    let path = std::path::Path::new(file_path.trim());
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return err_json(if en {
                format!("Failed to read avatar file: {e}")
            } else {
                format!("Gagal membaca berkas avatar: {e}")
            });
        }
    };
    if bytes.is_empty() {
        return err_json(if en { "Avatar file is empty." } else { "Berkas avatar kosong." });
    }
    if bytes.len() > 1024 * 1024 {
        return err_json(if en {
            "Avatar size must be 1 MB or less."
        } else {
            "Ukuran avatar maksimal 1 MB."
        });
    }
    match core.rt.block_on(cli.upload_avatar_bytes(&bytes)) {
        Ok(user) => ok_json(user),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_delete_avatar() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    match core.rt.block_on(cli.delete_avatar()) {
        Ok(user) => ok_json(user),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_fetch_avatar_path(user_id: i64, version: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let version = version.trim();
    if user_id <= 0 || version.is_empty() {
        return ok_json(Option::<String>::None);
    }
    let cache_key = format!("avatar{}v{}", user_id, version);
    if let Ok(Some(path)) = core.store.read_or_write_cover(&cache_key, None) {
        return ok_json(Some(path.to_string_lossy().to_string()));
    }
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(Option::<String>::None);
    };
    match core
        .rt
        .block_on(cli.fetch_user_avatar_bytes(user_id, version))
    {
        Ok(bytes) => {
            let p = core
                .store
                .read_or_write_cover(&cache_key, Some(&bytes))
                .ok()
                .flatten()
                .map(|p| p.to_string_lossy().to_string());
            ok_json(p)
        }
        Err(_) => ok_json(Option::<String>::None),
    }
}

fn parse_track_ids(raw_json: &str) -> Result<Vec<String>, String> {
    let mut ids: Vec<String> = match serde_json::from_str::<Vec<String>>(raw_json) {
        Ok(v) => v
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Err(e) => return Err(format!("Daftar ID lagu tidak valid: {e}")),
    };
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    if ids.is_empty() {
        return Err("Pilih minimal satu lagu.".to_string());
    }
    if ids.len() > 100 {
        return Err("Maksimal 100 lagu per permintaan.".to_string());
    }
    Ok(ids)
}

pub fn op_delete_vault_tracks(track_ids_json: &str, delete_file: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, acct_id)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let ids = match parse_track_ids(track_ids_json) {
        Ok(v) => v,
        Err(e) => return err_json(e),
    };
    match core.rt.block_on(cli.delete_vault_tracks(&ids, delete_file)) {
        Ok(resp) => {
            for id in &ids {
                let _ = core.store.remove_cached_track_for(&acct_id, id);
                let _ = core.store.delete_track_meta_override(id);
            }
            ok_json(resp)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_update_vault_visibility(track_ids_json: &str, visibility: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let ids = match parse_track_ids(track_ids_json) {
        Ok(v) => v,
        Err(e) => return err_json(e),
    };
    let vis = visibility.trim().to_ascii_lowercase();
    if !matches!(vis.as_str(), "private" | "public_stream" | "public_download") {
        return err_json("Visibilitas harus private, public_stream, atau public_download.");
    }
    match core.rt.block_on(cli.update_vault_visibility(&ids, &vis)) {
        Ok(resp) => ok_json(resp),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_get_profile_stats_period(
    limit: i64,
    period: &str,
    tz_offset_minutes: i32,
    tz_iana: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(banksal_core::ProfileStatsResponse::default());
    };
    let en = core_is_english(&core);
    let norm_period = match period.trim().to_ascii_lowercase().as_str() {
        "day" | "week" | "month" | "year" => period.trim().to_ascii_lowercase(),
        _ => "week".to_string(),
    };
    let tz_opt = {
        let t = tz_iana.trim();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    };
    match core.rt.block_on(cli.get_me_stats_for_period(
        limit.clamp(1, 20) as u32,
        &norm_period,
        tz_offset_minutes,
        tz_opt,
    )) {
        Ok(Some(stats)) => ok_json(stats),
        Ok(None) => ok_json(banksal_core::ProfileStatsResponse {
            period: norm_period,
            ..Default::default()
        }),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_get_profile_stats() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(ProfileStatsPayload::default());
    };
    let en = core_is_english(&core);
    // Gunakan endpoint agregasi SQL penuh (/api/v1/me/stats) bila server sudah mendukungnya.
    // Hanya Ok(None) (HTTP 404/405 dari server lama) yang boleh jatuh ke fallback list_history.
    match core.rt.block_on(cli.get_me_stats(10)) {
        Ok(Some(stats)) => return ok_json(stats),
        Ok(None) => {}
        Err(e) => return err_json_api(&e, en),
    }
    let items = match core.rt.block_on(cli.list_history(500)) {
        Ok(resp) => resp.history,
        Err(e) => return err_json_api(&e, en),
    };

    let total_plays = items.len() as i64;
    let history_capped = total_plays >= 200;
    if total_plays == 0 {
        return ok_json(ProfileStatsPayload::default());
    }

    let mut total_listen_ms: i64 = 0;
    let mut hires_plays: i64 = 0;
    let mut artist_counts: HashMap<String, (String, i64)> = HashMap::new();
    let mut album_counts: HashMap<String, (String, String, i64)> = HashMap::new();
    let mut song_counts: HashMap<String, (PlayerTrack, i64)> = HashMap::new();

    for it in items {
        let trk = it.track;
        let dur = if it.duration_played_ms > 0 {
            it.duration_played_ms
        } else {
            trk.duration_ms.max(0)
        };
        total_listen_ms += dur;
        if trk.is_hi_res() {
            hires_plays += 1;
        }

        let artist_disp = if trk.artist.trim().is_empty() {
            "Unknown Artist".to_string()
        } else {
            trk.artist.trim().to_string()
        };
        let a_key = artist_disp.to_lowercase();
        artist_counts
            .entry(a_key)
            .and_modify(|e| e.1 += 1)
            .or_insert((artist_disp.clone(), 1));

        let album_disp = if trk.album.trim().is_empty() {
            "Single / Tanpa Album".to_string()
        } else {
            trk.album.trim().to_string()
        };
        let alb_key = format!("{}::{}", artist_disp.to_lowercase(), album_disp.to_lowercase());
        album_counts
            .entry(alb_key)
            .and_modify(|e| e.2 += 1)
            .or_insert((album_disp, artist_disp, 1));

        let sid = trk.id.clone();
        song_counts
            .entry(sid)
            .and_modify(|e| e.1 += 1)
            .or_insert((trk, 1));
    }

    let unique_artists = artist_counts.len() as i64;
    let unique_tracks = song_counts.len() as i64;
    let hires_pct = ((hires_plays * 100) / total_plays.max(1)) as i32;

    let mut artist_vec: Vec<(String, i64)> = artist_counts.into_values().collect();
    artist_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let max_art = artist_vec.first().map(|x| x.1).unwrap_or(1).max(1) as f32;
    let top_artists: Vec<TopArtistStat> = artist_vec
        .into_iter()
        .take(8)
        .map(|(artist, plays)| TopArtistStat {
            artist,
            plays,
            ratio: (plays as f32 / max_art).clamp(0.08, 1.0),
        })
        .collect();

    let mut song_vec: Vec<(PlayerTrack, i64)> = song_counts.into_values().collect();
    song_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title)));
    let max_song = song_vec.first().map(|x| x.1).unwrap_or(1).max(1) as f32;
    let top_songs: Vec<TopSongStat> = song_vec
        .into_iter()
        .take(10)
        .map(|(track, plays)| TopSongStat {
            track,
            plays,
            ratio: (plays as f32 / max_song).clamp(0.08, 1.0),
        })
        .collect();

    let mut alb_vec: Vec<(String, String, i64)> = album_counts.into_values().collect();
    alb_vec.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let (top_album, top_album_artist, top_album_plays) = alb_vec
        .into_iter()
        .next()
        .unwrap_or_else(|| ("—".into(), "".into(), 0));

    ok_json(ProfileStatsPayload {
        total_plays,
        unique_tracks,
        total_listen_ms,
        unique_artists,
        hires_pct,
        top_album,
        top_album_artist,
        top_album_plays,
        top_artists,
        top_songs,
        history_capped,
    })
}

pub fn op_upload_vault_file(local_path: &str, filename: &str) -> String {
    op_upload_vault_file_v2("", local_path, filename)
}

pub fn op_upload_vault_file_v2(task_id: &str, local_path: &str, filename: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let path = PathBuf::from(local_path);
    let fname = filename.trim().to_string();
    if fname.is_empty() {
        return err_json("Nama berkas tidak valid");
    }
    let tid = if task_id.trim().is_empty() {
        fname.clone()
    } else {
        task_id.trim().to_string()
    };
    let ctrl = UploadTaskControl {
        pause: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        stage_processing: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        active_upload_id: Arc::new(std::sync::RwLock::new(None)),
    };
    let pre_cancelled = {
        let mut map = core.upload_controls.lock().unwrap();
        let mut pauses = core.pending_upload_pauses.lock().unwrap();
        let mut cancels = core.pending_upload_cancels.lock().unwrap();
        if pauses.remove(&tid) {
            ctrl.pause.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let cancelled = cancels.remove(&tid);
        if cancelled {
            ctrl.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        } else {
            map.insert(tid.clone(), ctrl.clone());
        }
        cancelled
    };
    if pre_cancelled {
        return err_json("CANCELLED");
    }
    let total_hint = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if let Ok(mut active_tid) = core.active_upload_task_id.lock() {
        *active_tid = tid.clone();
    }
    if let Ok(mut up) = core.upload_progress.lock() {
        *up = Some(UploadProgressItem {
            task_id: tid.clone(),
            filename: fname.clone(),
            uploaded_bytes: 0,
            total_bytes: total_hint,
            stage: if ctrl.pause.load(std::sync::atomic::Ordering::SeqCst) {
                "paused".to_string()
            } else {
                "uploading".to_string()
            },
        });
    }
    let core_prog = core.clone();
    let tid_prog = tid.clone();
    let fname_prog = fname.clone();
    let stage_proc = ctrl.stage_processing.clone();
    let en = core_is_english(&core);
    let res = core.rt.block_on(cli.upload_vault_file_with_progress_pausable(
        &path,
        &fname,
        ctrl.pause.clone(),
        ctrl.cancel.clone(),
        Some(ctrl.active_upload_id.clone()),
        |sent, tot, stage| {
            if stage == "processing" {
                stage_proc.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            if let Ok(mut up) = core_prog.upload_progress.lock() {
                *up = Some(UploadProgressItem {
                    task_id: tid_prog.clone(),
                    filename: fname_prog.clone(),
                    uploaded_bytes: sent,
                    total_bytes: tot,
                    stage: stage.to_string(),
                });
            }
        },
    ));
    if let Ok(mut map) = core.upload_controls.lock() {
        map.remove(&tid);
    }
    if let Ok(mut active_tid) = core.active_upload_task_id.lock() {
        if *active_tid == tid {
            active_tid.clear();
        }
    }
    if let Ok(mut up) = core.upload_progress.lock() {
        if up.as_ref().is_some_and(|i| i.task_id == tid) {
            *up = None;
        }
    }
    match res {
        Ok(()) => ok_json(true),
        Err(e) => {
            if ctrl.cancel.load(std::sync::atomic::Ordering::SeqCst)
                && !ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst)
            {
                err_json("CANCELLED")
            } else {
                err_json_api(&e, en)
            }
        }
    }
}

pub fn op_upload_vault_file_resumable(
    task_id: &str,
    local_path: &str,
    filename: &str,
    resume_upload_id: &str,
    resume_offset: u64,
) -> String {
    op_upload_vault_file_resumable_to(task_id, local_path, filename, resume_upload_id, resume_offset, "")
}

pub fn op_upload_vault_file_resumable_to(
    task_id: &str,
    local_path: &str,
    filename: &str,
    resume_upload_id: &str,
    resume_offset: u64,
    storage_id: &str,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let path = PathBuf::from(local_path);
    let fname = filename.trim().to_string();
    if fname.is_empty() {
        return err_json("Nama berkas tidak valid");
    }
    let tid = if task_id.trim().is_empty() {
        fname.clone()
    } else {
        task_id.trim().to_string()
    };
    let resume = {
        let rid = resume_upload_id.trim();
        if !rid.is_empty() {
            Some((rid.to_string(), resume_offset))
        } else {
            None
        }
    };
    let ctrl = UploadTaskControl {
        pause: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        stage_processing: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        active_upload_id: Arc::new(std::sync::RwLock::new(None)),
    };
    let pre_cancelled = {
        let mut map = core.upload_controls.lock().unwrap();
        let mut pauses = core.pending_upload_pauses.lock().unwrap();
        let mut cancels = core.pending_upload_cancels.lock().unwrap();
        let is_paused = pauses.remove(&tid);
        let is_cancelled = cancels.remove(&tid);
        if is_paused && !is_cancelled {
            ctrl.pause.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if is_cancelled {
            ctrl.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        } else {
            map.insert(tid.clone(), ctrl.clone());
        }
        is_cancelled
    };
    if pre_cancelled {
        if let Some((uid, _)) = resume {
            let c = cli.clone();
            core.rt.spawn(async move {
                c.cancel_vault_upload_logged(&uid).await;
            });
        }
        return err_json("CANCELLED");
    }
    if ctrl.pause.load(std::sync::atomic::Ordering::SeqCst) {
        if let Ok(mut map) = core.upload_controls.lock() {
            map.remove(&tid);
        }
        let total_hint = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        return ok_json(UploadResumePayload {
            status: "paused".to_string(),
            upload_id: resume.as_ref().map(|(id, _)| id.clone()).unwrap_or_default(),
            offset: resume.as_ref().map(|(_, off)| *off).unwrap_or(0),
            total_size: total_hint,
            ..Default::default()
        });
    }
    let total_hint = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if let Ok(mut active_tid) = core.active_upload_task_id.lock() {
        *active_tid = tid.clone();
    }
    if let Ok(mut up) = core.upload_progress.lock() {
        *up = Some(UploadProgressItem {
            task_id: tid.clone(),
            filename: fname.clone(),
            uploaded_bytes: resume.as_ref().map(|(_, off)| *off).unwrap_or(0),
            total_bytes: total_hint,
            stage: "uploading".to_string(),
        });
    }
    let core_prog = core.clone();
    let tid_prog = tid.clone();
    let fname_prog = fname.clone();
    let stage_proc = ctrl.stage_processing.clone();
    let en = core_is_english(&core);
    let mut on_prog = |sent: u64, tot: u64, stage: &'static str| {
        if stage == "processing" {
            stage_proc.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Ok(mut up) = core_prog.upload_progress.lock() {
            *up = Some(UploadProgressItem {
                task_id: tid_prog.clone(),
                filename: fname_prog.clone(),
                uploaded_bytes: sent,
                total_bytes: tot,
                stage: stage.to_string(),
            });
        }
    };
    let target_storage = {
        let s = storage_id.trim();
        if s.is_empty() { None } else { Some(s) }
    };
    let res = core.rt.block_on(cli.upload_vault_file_resumable_to(
        &path,
        &fname,
        target_storage,
        resume,
        ctrl.pause.clone(),
        ctrl.cancel.clone(),
        Some(ctrl.active_upload_id.clone()),
        &mut on_prog,
    ));
    if let Ok(mut map) = core.upload_controls.lock() {
        map.remove(&tid);
    }
    if let Ok(mut active_tid) = core.active_upload_task_id.lock() {
        if *active_tid == tid {
            active_tid.clear();
        }
    }
    if let Ok(mut up) = core.upload_progress.lock() {
        if up.as_ref().is_some_and(|i| i.task_id == tid) {
            *up = None;
        }
    }
    match res {
        Ok(banksal_core::UploadOutcome::Completed(summary)) => ok_json(UploadResumePayload {
            status: "completed".to_string(),
            upload_id: String::new(),
            offset: 0,
            total_size: total_hint,
            avg_bps: summary.avg_bps,
            had_slow_chunk: summary.had_slow_chunk,
            had_retry: summary.had_retry,
        }),
        Ok(banksal_core::UploadOutcome::Paused {
            upload_id,
            offset,
            total_size,
        }) => ok_json(UploadResumePayload {
            status: "paused".to_string(),
            upload_id,
            offset,
            total_size,
            ..Default::default()
        }),
        Err(e) => {
            if ctrl.cancel.load(std::sync::atomic::Ordering::SeqCst)
                && !ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst)
            {
                err_json("CANCELLED")
            } else {
                err_json_api(&e, en)
            }
        }
    }
}

pub fn op_set_upload_paused(task_id: &str, paused: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let target = task_id.trim();
    let mut updated = false;
    {
        let map = core.upload_controls.lock().unwrap();
        let mut pauses = core.pending_upload_pauses.lock().unwrap();
        if target.is_empty() {
            if !paused {
                pauses.clear();
            }
            for ctrl in map.values() {
                if !ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst) {
                    ctrl.pause.store(paused, std::sync::atomic::Ordering::SeqCst);
                    updated = true;
                }
            }
        } else if let Some(ctrl) = map.get(target) {
            if !ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst) {
                ctrl.pause.store(paused, std::sync::atomic::Ordering::SeqCst);
                updated = true;
            }
        } else if paused {
            if pauses.len() < 256 {
                pauses.insert(target.to_string());
            }
            updated = true;
        } else {
            updated = pauses.remove(target);
        }
    }
    if updated {
        let active_tid = core.active_upload_task_id.lock().unwrap().clone();
        if target.is_empty() || (!active_tid.is_empty() && active_tid == target) {
            if let Ok(mut up) = core.upload_progress.lock() {
                if let Some(ref mut item) = *up {
                    if item.stage == "uploading" && paused {
                        item.stage = "paused".to_string();
                    } else if item.stage == "paused" && !paused {
                        item.stage = "uploading".to_string();
                    }
                }
            }
        }
    }
    ok_json(updated)
}

pub fn op_cancel_upload(task_id: &str) -> String {
    op_cancel_upload_with_session(task_id, "")
}

pub fn op_cancel_upload_with_session(task_id: &str, saved_upload_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let target = task_id.trim();
    let saved_uid = saved_upload_id.trim();
    let mut upload_ids = Vec::new();
    let mut cancelled = false;
    {
        let map = core.upload_controls.lock().unwrap();
        let mut pauses = core.pending_upload_pauses.lock().unwrap();
        let mut cancels = core.pending_upload_cancels.lock().unwrap();
        if target.is_empty() {
            pauses.clear();
            for ctrl in map.values() {
                if ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst) {
                    continue;
                }
                ctrl.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                ctrl.pause.store(false, std::sync::atomic::Ordering::SeqCst);
                if let Ok(mut g) = ctrl.active_upload_id.write() {
                    if let Some(uid) = g.take() {
                        upload_ids.push(uid);
                    }
                }
                cancelled = true;
            }
        } else if let Some(ctrl) = map.get(target) {
            pauses.remove(target);
            if !ctrl.stage_processing.load(std::sync::atomic::Ordering::SeqCst) {
                ctrl.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                ctrl.pause.store(false, std::sync::atomic::Ordering::SeqCst);
                if let Ok(mut g) = ctrl.active_upload_id.write() {
                    if let Some(uid) = g.take() {
                        upload_ids.push(uid);
                    }
                }
                cancelled = true;
            }
        } else {
            pauses.remove(target);
            if !saved_uid.is_empty() {
                upload_ids.push(saved_uid.to_string());
                cancelled = true;
            } else {
                if cancels.len() < 256 {
                    cancels.insert(target.to_string());
                }
                cancelled = true;
            }
        }
    }
    if !saved_uid.is_empty() && !upload_ids.iter().any(|u| u == saved_uid) {
        upload_ids.push(saved_uid.to_string());
    }
    if let Some(cli) = core.client.lock().unwrap().clone() {
        for uid in upload_ids {
            let c = cli.clone();
            core.rt.spawn(async move {
                c.cancel_vault_upload_logged(&uid).await;
            });
        }
    }
    ok_json(cancelled)
}

pub fn op_get_upload_progress() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let snap = core
        .upload_progress
        .lock()
        .ok()
        .and_then(|g| g.clone());
    ok_json(snap)
}

pub fn op_enqueue_next(track_json: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let track: PlayerTrack = match serde_json::from_str(track_json) {
        Ok(t) => t,
        Err(e) => return err_json(format!("JSON track tidak valid: {e}")),
    };
    let should_start = {
        let mut pb = core.playback.lock().unwrap();
        if pb.queue.is_empty() {
            pb.queue.push(track.clone());
            pb.queue_index = Some(0);
            pb.generation = pb.generation.wrapping_add(1);
            pb.last_ended_gen = None;
            Some((track.clone(), pb.generation))
        } else {
            let insert_at = pb
                .queue_index
                .map(|i| (i + 1).min(pb.queue.len()))
                .unwrap_or(pb.queue.len());
            // Hindari duplikasi ID tepat di sebelah posisi sekarang
            if let Some(existing) = pb.queue.iter().position(|t| t.id == track.id) {
                if Some(existing) != pb.queue_index {
                    let removed = pb.queue.remove(existing);
                    if let Some(cur) = pb.queue_index {
                        if existing < cur {
                            pb.queue_index = Some(cur - 1);
                        }
                    }
                    let new_pos = pb
                        .queue_index
                        .map(|i| (i + 1).min(pb.queue.len()))
                        .unwrap_or(pb.queue.len());
                    pb.queue.insert(new_pos, removed);
                }
            } else {
                pb.queue.insert(insert_at, track);
            }
            if pb.shuffle_on {
                let len = pb.queue.len();
                let cur = pb.queue_index.unwrap_or(0);
                pb.shuffle_order = build_shuffle_order(len, cur, current_seed());
            }
            pb.preloaded_for_gen = None;
            pb.preloaded_next_idx = None;
            None
        }
    };
    if should_start.is_none() {
        core.audio.clear_next();
    }
    let started = should_start.is_some();
    if let Some((trk, gen)) = should_start {
        if let Err(e) = start_track_on_engine(&core, &trk, 0, gen) {
            return err_json(e.to_string());
        }
    }
    save_session_now(&core, if started { Some(0) } else { None });
    ok_json(build_player_state(&core))
}

pub fn op_remove_queue_index(index: i32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let idx = index.max(0) as usize;
    let changed = {
        let mut guard = core.playback.lock().unwrap();
        let pb = &mut *guard;
        let ok = remove_queue_index_in_place(&mut pb.queue, &mut pb.queue_index, idx);
        if ok {
            if pb.shuffle_on {
                let len = pb.queue.len();
                let cur = pb.queue_index.unwrap_or(0);
                pb.shuffle_order = build_shuffle_order(len, cur, current_seed());
            }
            pb.preloaded_for_gen = None;
            pb.preloaded_next_idx = None;
        }
        ok
    };
    if changed {
        core.audio.clear_next();
        save_session_now(&core, None);
    }
    ok_json(build_player_state(&core))
}

pub fn op_move_queue_item(from: i32, to: i32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let f = from.max(0) as usize;
    let t = to.max(0) as usize;
    let changed = {
        let mut guard = core.playback.lock().unwrap();
        let pb = &mut *guard;
        let ok = move_queue_item_in_place(&mut pb.queue, &mut pb.queue_index, f, t);
        if ok {
            if pb.shuffle_on {
                let len = pb.queue.len();
                let cur = pb.queue_index.unwrap_or(0);
                pb.shuffle_order = build_shuffle_order(len, cur, current_seed());
            }
            pb.preloaded_for_gen = None;
            pb.preloaded_next_idx = None;
        }
        ok
    };
    if changed {
        core.audio.clear_next();
        save_session_now(&core, None);
    }
    ok_json(build_player_state(&core))
}

pub fn op_clear_upcoming_queue() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let changed = {
        let mut guard = core.playback.lock().unwrap();
        let pb = &mut *guard;
        let ok = clear_upcoming_queue_in_place(&mut pb.queue, &mut pb.queue_index);
        if ok {
            pb.shuffle_order.clear();
            pb.preloaded_for_gen = None;
            pb.preloaded_next_idx = None;
        }
        ok
    };
    if changed {
        core.audio.clear_next();
        save_session_now(&core, None);
    }
    ok_json(build_player_state(&core))
}

pub fn op_get_lyric_offset(track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core.store.get_lyric_offset_ms(track_id) {
        Ok(ms) => ok_json(ms),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_set_lyric_offset(track_id: &str, offset_ms: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core.store.set_lyric_offset_ms(track_id, offset_ms) {
        Ok(ms) => ok_json(ms),
        Err(e) => err_json(e.to_string()),
    }
}

fn remove_queue_index_in_place<T>(
    queue: &mut Vec<T>,
    queue_index: &mut Option<usize>,
    idx: usize,
) -> bool {
    if idx >= queue.len() || Some(idx) == *queue_index {
        return false;
    }
    queue.remove(idx);
    if let Some(cur) = *queue_index {
        if idx < cur {
            *queue_index = Some(cur - 1);
        }
    }
    true
}

fn move_queue_item_in_place<T>(
    queue: &mut Vec<T>,
    queue_index: &mut Option<usize>,
    from: usize,
    to: usize,
) -> bool {
    let len = queue.len();
    if from >= len || to >= len || from == to {
        return false;
    }
    let item = queue.remove(from);
    queue.insert(to, item);
    if let Some(cur) = *queue_index {
        *queue_index = Some(if cur == from {
            to
        } else if from < cur && cur <= to {
            cur - 1
        } else if to <= cur && cur < from {
            cur + 1
        } else {
            cur
        });
    }
    true
}

fn clear_upcoming_queue_in_place<T>(queue: &mut Vec<T>, queue_index: &mut Option<usize>) -> bool {
    let Some(cur) = *queue_index else {
        if queue.is_empty() {
            return false;
        }
        queue.clear();
        return true;
    };
    if cur >= queue.len() || queue.len() <= 1 {
        return false;
    }
    let keep = queue.remove(cur);
    queue.clear();
    queue.push(keep);
    *queue_index = Some(0);
    true
}

pub fn op_get_cached_track_path(track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct_id = current_account_id(&core);
    let p = core
        .store
        .get_cached_track_path_for(&acct_id, track_id)
        .ok()
        .flatten()
        .map(|pb| pb.display().to_string());
    ok_json(p)
}

pub fn op_get_cached_track_path_for(account_id: &str, track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct = if account_id.trim().is_empty() {
        current_account_id(&core)
    } else {
        account_id.trim().to_string()
    };
    let p = core
        .store
        .get_cached_track_path_for(&acct, track_id)
        .ok()
        .flatten()
        .map(|pb| pb.display().to_string());
    ok_json(p)
}

pub fn op_update_cached_track_path(track_id: &str, new_path: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct_id = current_account_id(&core);
    match core.store.update_cached_track_path_for(&acct_id, track_id, new_path) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_update_cached_track_path_for(account_id: &str, track_id: &str, new_path: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct = if account_id.trim().is_empty() {
        current_account_id(&core)
    } else {
        account_id.trim().to_string()
    };
    match core.store.update_cached_track_path_for(&acct, track_id, new_path) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_list_offline() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct_id = current_account_id(&core);
    let entries = core
        .store
        .list_cached_tracks_for(&acct_id)
        .unwrap_or_default();
    let total_bytes: i64 = entries.iter().map(|c| c.size_bytes.max(0)).sum();
    let display_dir = entries
        .first()
        .and_then(|e| std::path::Path::new(&e.local_path).parent())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "/storage/emulated/0/Music/banksal".to_string());
    ok_json(OfflinePayload {
        entries,
        total_bytes,
        cache_dir: display_dir,
    })
}

pub fn op_remove_offline(track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct_id = current_account_id(&core);
    let _ = core.store.remove_cached_track_for(&acct_id, track_id);
    op_list_offline()
}

pub fn op_clear_cache() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let acct_id = current_account_id(&core);
    let _ = core.store.clear_audio_cache_for(&acct_id);
    let _ = core.store.clear_unclaimed_legacy_cached_tracks();
    op_list_offline()
}

// ── Ekspor JNI untuk Android (`id.banksal.player.core.BanksalNativeBridge`) ─

#[cfg(target_os = "android")]
mod android_jni {
    use std::path::PathBuf;
    use std::sync::Once;

    use jni::objects::{JClass, JObject, JString};
    use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
    use jni::JNIEnv;

    use super::*;

    static NDK_CTX_INIT: Once = Once::new();

    fn jstr(env: &mut JNIEnv<'_>, s: JString<'_>) -> String {
        if s.is_null() {
            return String::new();
        }
        env.get_string(&s)
            .map(|js| js.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    fn ret_str(env: &JNIEnv<'_>, s: String) -> jstring {
        env.new_string(s)
            .map(|js| js.into_raw())
            .unwrap_or(std::ptr::null_mut())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeInit(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        context: JObject<'_>,
        data_dir: JString<'_>,
    ) -> jstring {
        NDK_CTX_INIT.call_once(|| {
            if let Ok(vm) = env.get_java_vm() {
                let app_ctx = env
                    .call_method(
                        &context,
                        "getApplicationContext",
                        "()Landroid/content/Context;",
                        &[],
                    )
                    .ok()
                    .and_then(|v| v.l().ok())
                    .filter(|o| !o.is_null())
                    .unwrap_or(context);
                let _ = env.exception_clear();
                if let Ok(global) = env.new_global_ref(app_ctx) {
                    let leaked = Box::leak(Box::new(global));
                    unsafe {
                        ndk_context::initialize_android_context(
                            vm.get_java_vm_pointer().cast(),
                            leaked.as_obj().as_raw().cast(),
                        );
                    }
                }
            }
        });

        let dir = PathBuf::from(jstr(&mut env, data_dir));
        let out = match init_core(dir) {
            Ok(s) => s,
            Err(e) => err_json(e.to_string()),
        };
        ret_str(&env, out)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLogin(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        server: JString<'_>,
        user: JString<'_>,
        pass: JString<'_>,
    ) -> jstring {
        let (s, u, p) = (jstr(&mut env, server), jstr(&mut env, user), jstr(&mut env, pass));
        ret_str(&env, op_login(&s, &u, &p))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLoginToken(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        server: JString<'_>,
        token: JString<'_>,
    ) -> jstring {
        let (s, t) = (jstr(&mut env, server), jstr(&mut env, token));
        ret_str(&env, op_login_token(&s, &t))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLogout(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_logout())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeVaultQuota(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_vault_quota())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLoadLibrary(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        scope: JString<'_>,
        query: JString<'_>,
    ) -> jstring {
        let (sc, q) = (jstr(&mut env, scope), jstr(&mut env, query));
        ret_str(&env, op_load_library(&sc, &q))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLoadAlbumDetail(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        artist: JString<'_>,
        album: JString<'_>,
        scope: JString<'_>,
    ) -> jstring {
        let (ar, al, sc) = (jstr(&mut env, artist), jstr(&mut env, album), jstr(&mut env, scope));
        ret_str(&env, op_load_album_detail(&ar, &al, &sc))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeLoadArtistTracks(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        artist: JString<'_>,
        scope: JString<'_>,
    ) -> jstring {
        let (ar, sc) = (jstr(&mut env, artist), jstr(&mut env, scope));
        ret_str(&env, op_load_artist_tracks(&ar, &sc))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeScanLocalMusic(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        mode: JString<'_>,
        custom_folders: JString<'_>,
        min_secs: jint,
    ) -> jstring {
        let (m, f) = (jstr(&mut env, mode), jstr(&mut env, custom_folders));
        ret_str(&env, op_scan_local_music(&m, &f, min_secs.max(0) as u32))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeFetchCoverPath(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        cover_hash: JString<'_>,
    ) -> jstring {
        let h = jstr(&mut env, cover_hash);
        ret_str(&env, op_fetch_cover_path(&h))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeFetchLyrics(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_fetch_lyrics(&tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeFetchLyricsFromSource(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        provider: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        let prov = jstr(&mut env, provider);
        ret_str(&env, op_fetch_lyrics_from_source(&tid, &prov))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativePlayQueue(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        tracks_json: JString<'_>,
        index: jint,
        start_pos_ms: jlong,
    ) -> jstring {
        let tj = jstr(&mut env, tracks_json);
        ret_str(&env, op_play_queue(&tj, index, start_pos_ms.max(0) as u64))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativePlayQueueIndex(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        index: jint,
    ) -> jstring {
        ret_str(&env, op_play_queue_index(index))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeTogglePlay(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_toggle_play())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativePause(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_pause())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeResume(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_resume())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeStopAndRelease(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_stop_and_release())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeFocusLossRelease(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_focus_loss_release())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeNext(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_next())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativePrev(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_prev())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSeekMs(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        ms: jlong,
    ) -> jstring {
        ret_str(&env, op_seek_ms(ms.max(0) as u64))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetVolume(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        vol: jfloat,
    ) -> jstring {
        ret_str(&env, op_set_volume(vol))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetMuted(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        muted: jboolean,
    ) -> jstring {
        ret_str(&env, op_set_muted(muted != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetShuffle(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        on: jboolean,
    ) -> jstring {
        ret_str(&env, op_set_shuffle(on != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetRepeatMode(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        mode: JString<'_>,
    ) -> jstring {
        let m = jstr(&mut env, mode);
        ret_str(&env, op_set_repeat_mode(&m))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetPlayerState(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_player_state())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetSettings(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_settings())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSaveSettings(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        settings_json: JString<'_>,
    ) -> jstring {
        let sj = jstr(&mut env, settings_json);
        ret_str(&env, op_save_settings(&sj))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListDacDevices(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_dac_devices())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRequestUsbPermission(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        hw_id: JString<'_>,
    ) -> jstring {
        let id = jstr(&mut env, hw_id);
        ret_str(&env, op_request_usb_permission(&id))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeToggleFavorite(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        favorite: jboolean,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_toggle_favorite(&tid, favorite != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeToggleCache(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_json: JString<'_>,
    ) -> jstring {
        let tj = jstr(&mut env, track_json);
        ret_str(&env, op_toggle_cache(&tj))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListOffline(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_offline())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRemoveOffline(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_remove_offline(&tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeEnqueueNext(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_json: JString<'_>,
    ) -> jstring {
        let tj = jstr(&mut env, track_json);
        ret_str(&env, op_enqueue_next(&tj))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetCachedTrackPath(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_get_cached_track_path(&tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetCachedTrackPathFor(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let aid = jstr(&mut env, account_id);
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_get_cached_track_path_for(&aid, &tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateCachedTrackPath(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        new_path: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        let np = jstr(&mut env, new_path);
        ret_str(&env, op_update_cached_track_path(&tid, &np))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateCachedTrackPathFor(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
        track_id: JString<'_>,
        new_path: JString<'_>,
    ) -> jstring {
        let aid = jstr(&mut env, account_id);
        let tid = jstr(&mut env, track_id);
        let np = jstr(&mut env, new_path);
        ret_str(&env, op_update_cached_track_path_for(&aid, &tid, &np))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearCache(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_clear_cache())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetDownloadProgress(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_download_progress())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListFavorites(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_favorites())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListPlaylists(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_playlists())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetPlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        id: JString<'_>,
    ) -> jstring {
        let pid = jstr(&mut env, id);
        ret_str(&env, op_get_playlist(&pid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCreatePlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        name: JString<'_>,
        description: JString<'_>,
    ) -> jstring {
        let nm = jstr(&mut env, name);
        let desc = jstr(&mut env, description);
        ret_str(&env, op_create_playlist(&nm, &desc))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdatePlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        id: JString<'_>,
        name: JString<'_>,
        description: JString<'_>,
    ) -> jstring {
        let pid = jstr(&mut env, id);
        let nm = jstr(&mut env, name);
        let desc = jstr(&mut env, description);
        ret_str(&env, op_update_playlist(&pid, &nm, &desc))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDeletePlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        id: JString<'_>,
    ) -> jstring {
        let pid = jstr(&mut env, id);
        ret_str(&env, op_delete_playlist(&pid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeAddTrackToPlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        playlist_id: JString<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let pid = jstr(&mut env, playlist_id);
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_add_track_to_playlist(&pid, &tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRemoveTrackFromPlaylist(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        playlist_id: JString<'_>,
        position: jint,
    ) -> jstring {
        let pid = jstr(&mut env, playlist_id);
        ret_str(&env, op_remove_track_from_playlist(&pid, position))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListAccounts(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_accounts())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSwitchAccount(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
    ) -> jstring {
        let aid = jstr(&mut env, account_id);
        ret_str(&env, op_switch_account(&aid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRemoveAccount(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
    ) -> jstring {
        let aid = jstr(&mut env, account_id);
        ret_str(&env, op_remove_account(&aid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetProfileStats(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_profile_stats())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetProfileStatsPeriod(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        limit: jni::sys::jint,
        period: JString<'_>,
        tz_offset_minutes: jni::sys::jint,
        tz_iana: JString<'_>,
    ) -> jstring {
        let p = jstr(&mut env, period);
        let tz = jstr(&mut env, tz_iana);
        ret_str(
            &env,
            op_get_profile_stats_period(limit as i64, &p, tz_offset_minutes, &tz),
        )
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeConsumeAuthExpiredAccount(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_consume_auth_expired_account())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetProfile(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_profile())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateProfile(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        display_name: JString<'_>,
        bio: JString<'_>,
        email: JString<'_>,
    ) -> jstring {
        let dn = jstr(&mut env, display_name);
        let b = jstr(&mut env, bio);
        let e = jstr(&mut env, email);
        ret_str(&env, op_update_profile(&dn, &b, &e))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeChangePassword(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        current_password: JString<'_>,
        new_password: JString<'_>,
    ) -> jstring {
        let cur = jstr(&mut env, current_password);
        let new = jstr(&mut env, new_password);
        ret_str(&env, op_change_password(&cur, &new))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetResolvedLocale(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        is_english: jni::sys::jboolean,
    ) -> jstring {
        ret_str(&env, op_set_resolved_locale(is_english != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCheckUsername(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        username: JString<'_>,
    ) -> jstring {
        let u = jstr(&mut env, username);
        ret_str(&env, op_check_username(&u))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeChangeUsername(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        username: JString<'_>,
        current_password: JString<'_>,
    ) -> jstring {
        let u = jstr(&mut env, username);
        let pw = jstr(&mut env, current_password);
        ret_str(&env, op_change_username(&u, &pw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateProfileV2(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        display_name: JString<'_>,
        bio: JString<'_>,
        email: JString<'_>,
        current_password: JString<'_>,
    ) -> jstring {
        let dn = jstr(&mut env, display_name);
        let b = jstr(&mut env, bio);
        let e = jstr(&mut env, email);
        let pw = jstr(&mut env, current_password);
        ret_str(&env, op_update_profile_v2(&dn, &b, &e, &pw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRequestEmailBind(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        email: JString<'_>,
        current_password: JString<'_>,
    ) -> jstring {
        let e = jstr(&mut env, email);
        let pw = jstr(&mut env, current_password);
        ret_str(&env, op_request_email_bind(&e, &pw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeConfirmEmailBind(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        code: JString<'_>,
    ) -> jstring {
        let c = jstr(&mut env, code);
        ret_str(&env, op_confirm_email_bind(&c))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCancelPendingEmail(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_cancel_pending_email())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRequestPasswordChangeCode(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_request_password_change_code())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeChangePasswordWithCode(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        current_password: JString<'_>,
        new_password: JString<'_>,
        code: JString<'_>,
    ) -> jstring {
        let cur = jstr(&mut env, current_password);
        let new = jstr(&mut env, new_password);
        let c = jstr(&mut env, code);
        ret_str(&env, op_change_password_with_code(&cur, &new, &c))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRequestPasswordReset(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        server_url: JString<'_>,
        email: JString<'_>,
    ) -> jstring {
        let srv = jstr(&mut env, server_url);
        let em = jstr(&mut env, email);
        ret_str(&env, op_request_password_reset(&srv, &em))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeConfirmPasswordReset(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        server_url: JString<'_>,
        email: JString<'_>,
        code: JString<'_>,
        new_password: JString<'_>,
    ) -> jstring {
        let srv = jstr(&mut env, server_url);
        let em = jstr(&mut env, email);
        let c = jstr(&mut env, code);
        let pw = jstr(&mut env, new_password);
        ret_str(&env, op_confirm_password_reset(&srv, &em, &c, &pw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUploadAvatar(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        file_path: JString<'_>,
    ) -> jstring {
        let p = jstr(&mut env, file_path);
        ret_str(&env, op_upload_avatar(&p))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDeleteAvatar(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_delete_avatar())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeFetchAvatarPath(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        user_id: jlong,
        version: JString<'_>,
    ) -> jstring {
        let v = jstr(&mut env, version);
        ret_str(&env, op_fetch_avatar_path(user_id, &v))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDeleteVaultTracks(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_ids_json: JString<'_>,
        delete_file: jboolean,
    ) -> jstring {
        let ids = jstr(&mut env, track_ids_json);
        ret_str(&env, op_delete_vault_tracks(&ids, delete_file != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateVaultVisibility(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_ids_json: JString<'_>,
        visibility: JString<'_>,
    ) -> jstring {
        let ids = jstr(&mut env, track_ids_json);
        let vis = jstr(&mut env, visibility);
        ret_str(&env, op_update_vault_visibility(&ids, &vis))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUploadVaultFile(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        local_path: JString<'_>,
        filename: JString<'_>,
    ) -> jstring {
        let lp = jstr(&mut env, local_path);
        let fnm = jstr(&mut env, filename);
        ret_str(&env, op_upload_vault_file(&lp, &fnm))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUploadVaultFileV2(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
        local_path: JString<'_>,
        filename: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        let lp = jstr(&mut env, local_path);
        let fnm = jstr(&mut env, filename);
        ret_str(&env, op_upload_vault_file_v2(&tid, &lp, &fnm))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetUploadPaused(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
        paused: jni::sys::jboolean,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        ret_str(&env, op_set_upload_paused(&tid, paused != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUploadVaultFileResumable(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
        local_path: JString<'_>,
        filename: JString<'_>,
        resume_upload_id: JString<'_>,
        resume_offset: jni::sys::jlong,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        let lp = jstr(&mut env, local_path);
        let fnm = jstr(&mut env, filename);
        let rid = jstr(&mut env, resume_upload_id);
        let off = resume_offset.max(0) as u64;
        ret_str(&env, op_upload_vault_file_resumable(&tid, &lp, &fnm, &rid, off))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUploadVaultFileResumableTo(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
        local_path: JString<'_>,
        filename: JString<'_>,
        resume_upload_id: JString<'_>,
        resume_offset: jni::sys::jlong,
        storage_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        let lp = jstr(&mut env, local_path);
        let fnm = jstr(&mut env, filename);
        let rid = jstr(&mut env, resume_upload_id);
        let off = resume_offset.max(0) as u64;
        let sid = jstr(&mut env, storage_id);
        ret_str(&env, op_upload_vault_file_resumable_to(&tid, &lp, &fnm, &rid, off, &sid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCancelUploadSession(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
        saved_upload_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        let rid = jstr(&mut env, saved_upload_id);
        ret_str(&env, op_cancel_upload_with_session(&tid, &rid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCancelUpload(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        task_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, task_id);
        ret_str(&env, op_cancel_upload(&tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetUploadProgress(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_upload_progress())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRemoveQueueIndex(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        index: jint,
    ) -> jstring {
        ret_str(&env, op_remove_queue_index(index))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeMoveQueueItem(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        from: jint,
        to: jint,
    ) -> jstring {
        ret_str(&env, op_move_queue_item(from, to))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearUpcomingQueue(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_clear_upcoming_queue())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetLyricOffset(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_get_lyric_offset(&tid))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetLyricOffset(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        offset_ms: jlong,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_set_lyric_offset(&tid, offset_ms))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListOutputProfiles(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_list_output_profiles())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSaveOutputProfile(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        profile_json: JString<'_>,
    ) -> jstring {
        let pj = jstr(&mut env, profile_json);
        ret_str(&env, op_save_output_profile(&pj))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDeleteOutputProfile(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        profile_key: JString<'_>,
    ) -> jstring {
        let pk = jstr(&mut env, profile_key);
        ret_str(&env, op_delete_output_profile(&pk))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeActivateOutputProfile(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        profile_key: JString<'_>,
        display_name: JString<'_>,
        output_kind: JString<'_>,
        direct_hw_id: JString<'_>,
    ) -> jstring {
        let pk = jstr(&mut env, profile_key);
        let dn = jstr(&mut env, display_name);
        let ok = jstr(&mut env, output_kind);
        let hw = jstr(&mut env, direct_hw_id);
        ret_str(&env, op_activate_output_profile(&pk, &dn, &ok, &hw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUsbDacDetached(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_usb_dac_detached())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeEjectUsbDac(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_eject_usb_dac())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeParseAutoEq(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        raw_text: JString<'_>,
        profile_name: JString<'_>,
    ) -> jstring {
        let raw = jstr(&mut env, raw_text);
        let name = jstr(&mut env, profile_name);
        ret_str(&env, op_parse_autoeq(&raw, &name))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDeleteVaultTrack(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        delete_file: jboolean,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        ret_str(&env, op_delete_vault_track(&tid, delete_file != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeUpdateVaultTrackMetadata(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_id: JString<'_>,
        title: JString<'_>,
        artist: JString<'_>,
        album: JString<'_>,
        album_artist: JString<'_>,
        update_album_artist: jboolean,
        track_no: jint,
    ) -> jstring {
        let tid = jstr(&mut env, track_id);
        let ti = jstr(&mut env, title);
        let ar = jstr(&mut env, artist);
        let al = jstr(&mut env, album);
        let aa = if update_album_artist != 0 {
            Some(jstr(&mut env, album_artist))
        } else {
            None
        };
        ret_str(
            &env,
            op_update_vault_track_metadata(&tid, &ti, &ar, &al, aa.as_deref(), track_no),
        )
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeRestorePlaybackSession(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_restore_playback_session())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSavePlaybackSession(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_save_playback_session())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearPlaybackSession(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_clear_playback_session())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSaveTrackProgress(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_key: JString<'_>,
        position_ms: jlong,
        duration_ms: jlong,
    ) -> jstring {
        let key = jstr(&mut env, track_key);
        ret_str(&env, op_save_track_progress(&key, position_ms.max(0) as u64, duration_ms))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetTrackProgress(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_key: JString<'_>,
    ) -> jstring {
        let key = jstr(&mut env, track_key);
        ret_str(&env, op_get_track_progress(&key))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearTrackProgress(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        track_key: JString<'_>,
    ) -> jstring {
        let key = jstr(&mut env, track_key);
        ret_str(&env, op_clear_track_progress(&key))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetStreamCacheSettings(
        _env: JNIEnv<'_>,
        _cls: JClass<'_>,
        prefetch_secs: jint,
        max_mb: jint,
        enabled: jboolean,
    ) -> jstring {
        ret_str(
            &_env,
            op_set_stream_cache_settings(
                prefetch_secs.max(0) as u32,
                max_mb.max(0) as u32,
                enabled != 0,
            ),
        )
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeStreamCacheStats(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_stream_cache_stats())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearStreamCache(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_clear_stream_cache())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingPlans(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_billing_plans())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingChannels(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_billing_channels())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingSubscription(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_billing_subscription())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingCheckout(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        req_json: JString<'_>,
    ) -> jstring {
        let raw = jstr(&mut env, req_json);
        ret_str(&env, op_billing_checkout(&raw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingOrders(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_billing_orders())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingOrder(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        order_id: JString<'_>,
    ) -> jstring {
        let id = jstr(&mut env, order_id);
        ret_str(&env, op_billing_order(&id))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingConfirm(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        order_id: JString<'_>,
        payer_note: JString<'_>,
    ) -> jstring {
        let id = jstr(&mut env, order_id);
        let note = jstr(&mut env, payer_note);
        ret_str(&env, op_billing_confirm(&id, &note))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeBillingCancel(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        order_id: JString<'_>,
    ) -> jstring {
        let id = jstr(&mut env, order_id);
        ret_str(&env, op_billing_cancel(&id))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeQrMatrix(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        payload: JString<'_>,
    ) -> jstring {
        let raw = jstr(&mut env, payload);
        ret_str(&env, op_encode_qr_matrix(&raw))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCheckAppUpdate(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        channel: JString<'_>,
        force: jni::sys::jboolean,
        installed_version: JString<'_>,
    ) -> jstring {
        let ch = jstr(&mut env, channel);
        let ver = jstr(&mut env, installed_version);
        ret_str(&env, op_check_app_update(&ch, force != 0, &ver))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDownloadAppUpdate(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        release_json: JString<'_>,
        dest_dir: JString<'_>,
    ) -> jstring {
        let rel = jstr(&mut env, release_json);
        let dir = jstr(&mut env, dest_dir);
        ret_str(&env, op_download_app_update(&rel, &dir))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeCancelAppUpdate(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_cancel_app_update())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeGetUpdateProgress(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_get_update_progress())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeListAnnouncements(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        platform: JString<'_>,
    ) -> jstring {
        let plat = jstr(&mut env, platform);
        ret_str(&env, op_list_announcements(&plat))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeMarkAnnouncementRead(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        id: jni::sys::jlong,
    ) -> jstring {
        ret_str(&env, op_mark_announcement_read(id))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeDismissAnnouncement(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        id: jni::sys::jlong,
    ) -> jstring {
        ret_str(&env, op_dismiss_announcement(id))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeHasNotifiedAnnouncement(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
        id: jni::sys::jlong,
        updated_at: jni::sys::jlong,
    ) -> jstring {
        let acct = jstr(&mut env, account_id);
        ret_str(&env, op_has_notified_announcement(&acct, id, updated_at))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeMarkAnnouncementNotified(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
        id: jni::sys::jlong,
        updated_at: jni::sys::jlong,
    ) -> jstring {
        let acct = jstr(&mut env, account_id);
        ret_str(&env, op_mark_announcement_notified(&acct, id, updated_at))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearAnnouncementState(
        mut env: JNIEnv<'_>,
        _cls: JClass<'_>,
        account_id: JString<'_>,
    ) -> jstring {
        let acct = jstr(&mut env, account_id);
        ret_str(&env, op_clear_announcement_state(&acct))
    }
}

pub fn op_billing_plans() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_plans()) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_channels() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_channels()) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_subscription() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_subscription()) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_checkout(req_json: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let input: banksal_core::BillingCheckoutInput = match serde_json::from_str(req_json) {
        Ok(v) => v,
        Err(e) => return err_json(format!("Payload checkout tidak valid: {e}")),
    };
    match core.rt.block_on(cli.billing_checkout(&input)) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_orders() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_orders()) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_order(order_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_order(order_id.trim())) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_confirm(order_id: &str, payer_note: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core
        .rt
        .block_on(cli.billing_confirm(order_id.trim(), payer_note))
    {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_billing_cancel(order_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.billing_cancel(order_id.trim())) {
        Ok(v) => ok_json(v),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_encode_qr_matrix(payload: &str) -> String {
    match banksal_core::encode_qr_matrix(payload) {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e),
    }
}

fn update_cancel_flag() -> &'static Arc<std::sync::atomic::AtomicBool> {
    static FLAG: OnceLock<Arc<std::sync::atomic::AtomicBool>> = OnceLock::new();
    FLAG.get_or_init(|| Arc::new(std::sync::atomic::AtomicBool::new(false)))
}

fn update_progress_slot() -> &'static Mutex<banksal_core::updater::DownloadProgress> {
    static SLOT: OnceLock<Mutex<banksal_core::updater::DownloadProgress>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(banksal_core::updater::DownloadProgress::default()))
}

pub fn op_check_app_update(channel_raw: &str, force: bool, installed_version: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let channel = banksal_core::updater::UpdateChannel::parse(channel_raw);
    let current_ver = if installed_version.trim().is_empty() {
        env!("CARGO_PKG_VERSION")
    } else {
        installed_version.trim()
    };
    let res = core.rt.block_on(banksal_core::updater::check_for_update(
        &core.store,
        channel,
        current_ver,
        banksal_core::updater::PlatformTarget::AndroidArm64Apk,
        force,
    ));
    ok_json(res)
}

pub fn op_download_app_update(release_json: &str, dest_dir: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let rel: banksal_core::updater::UpdateReleaseInfo = match serde_json::from_str(release_json) {
        Ok(r) => r,
        Err(e) => return err_json(format!("Invalid release payload: {e}")),
    };
    let flag = update_cancel_flag();
    flag.store(false, std::sync::atomic::Ordering::SeqCst);
    let dest = std::path::Path::new(dest_dir.trim());
    let current_ver = env!("CARGO_PKG_VERSION");
    let res = core.rt.block_on(banksal_core::updater::download_and_verify_asset(
        &rel,
        dest,
        current_ver,
        flag,
        |prog| {
            if let Ok(mut slot) = update_progress_slot().lock() {
                *slot = prog;
            }
        },
    ));
    match res {
        Ok(path) => ok_json(path.to_string_lossy().to_string()),
        Err(e) => {
            if let Ok(mut slot) = update_progress_slot().lock() {
                slot.stage = banksal_core::updater::DownloadStage::Failed;
                slot.message = e.to_string();
            }
            err_json(e.to_string())
        }
    }
}

pub fn op_cancel_app_update() -> String {
    update_cancel_flag().store(true, std::sync::atomic::Ordering::SeqCst);
    ok_json(true)
}

pub fn op_get_update_progress() -> String {
    let snap = update_progress_slot()
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    ok_json(snap)
}

pub fn op_list_announcements(platform: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return ok_json(banksal_core::announcements::AnnouncementsResponse::default());
    };
    let en = core_is_english(&core);
    let plat = if platform.trim().is_empty() {
        banksal_core::announcements::ANNOUNCEMENT_PLATFORM_ANDROID
    } else {
        platform.trim()
    };
    match core.rt.block_on(cli.list_announcements(plat, None)) {
        Ok(Some(v)) => ok_json(v),
        Ok(None) => ok_json(banksal_core::announcements::AnnouncementsResponse::default()),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_mark_announcement_read(id: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.mark_announcement_read(id)) {
        Ok(()) => ok_json(true),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_dismiss_announcement(id: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, _)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    match core.rt.block_on(cli.dismiss_announcement(id)) {
        Ok(()) => ok_json(true),
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_has_notified_announcement(account_id: &str, id: i64, updated_at: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core
        .store
        .has_notified_announcement(account_id, id, updated_at)
    {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_mark_announcement_notified(account_id: &str, id: i64, updated_at: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core
        .store
        .mark_announcement_notified(account_id, id, updated_at)
    {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_clear_announcement_state(account_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    match core.store.clear_announcement_state_for_account(account_id) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}

#[derive(Serialize)]
struct VaultMetadataUpdateResult {
    synced_to_server: bool,
    title: String,
    artist: String,
    album: String,
    album_artist: String,
    album_artist_updated: bool,
    track_no: i32,
}

pub fn op_delete_vault_track(track_id: &str, delete_file: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let Some((cli, acct_id)) = session_snapshot(&core) else {
        return err_json("Belum login");
    };
    let en = core_is_english(&core);
    let id = track_id.trim().to_string();
    if id.is_empty() {
        return err_json("ID lagu kosong");
    }
    match core.rt.block_on(cli.delete_vault_tracks(std::slice::from_ref(&id), delete_file)) {
        Ok(resp) => {
            let _ = core.store.remove_cached_track_for(&acct_id, &id);
            let _ = core.store.delete_track_meta_override(&id);
            ok_json(resp)
        }
        Err(e) => err_json_api(&e, en),
    }
}

pub fn op_update_vault_track_metadata(
    track_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    album_artist: Option<&str>,
    track_no: i32,
) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let id = track_id.trim().to_string();
    let title = title.trim().to_string();
    let artist = artist.trim().to_string();
    let album = album.trim().to_string();
    let aa_opt = album_artist.map(|s| s.trim().to_string());
    let track_no = track_no.max(0);
    if id.is_empty() || title.is_empty() {
        return err_json("ID dan judul lagu wajib diisi");
    }

    let synced_to_server = if let Some(cli) = core.client.lock().unwrap().clone() {
        match core.rt.block_on(cli.update_vault_track_metadata(
            &id,
            &title,
            &artist,
            &album,
            aa_opt.as_deref(),
            track_no,
        )) {
            Ok(synced) => synced,
            Err(e) => return err_json(e.to_string()),
        }
    } else {
        false
    };

    if synced_to_server {
        let _ = core.store.delete_track_meta_override(&id);
    } else {
        let _ = core.store.save_track_meta_override(&TrackMetaOverride {
            track_id: id,
            title: title.clone(),
            artist: artist.clone(),
            album: album.clone(),
            album_artist: aa_opt.clone(),
            track_no,
        });
    }

    ok_json(VaultMetadataUpdateResult {
        synced_to_server,
        title,
        artist,
        album,
        album_artist: aa_opt.clone().unwrap_or_default(),
        album_artist_updated: aa_opt.is_some(),
        track_no,
    })
}

pub fn op_eject_usb_dac() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.audio.clear_next();
    let pos = core.audio.snapshot().position_ms;
    save_current_track_progress(&core, Some(pos), false);
    save_session_now(&core, Some(pos));
    {
        let mut pb = core.playback.lock().unwrap();
        pb.generation = pb.generation.wrapping_add(1);
        pb.preloaded_next_idx = None;
        pb.preloaded_for_gen = None;
        if pb.queue_index.is_some() {
            pb.released_resume_pos_ms = Some(pos);
            pb.restored_position_ms = Some(pos);
        }
    }
    core.audio.stop_and_release_sync();
    ok_json(build_player_state(&core))
}

pub fn op_parse_autoeq(raw_text: &str, profile_name: &str) -> String {
    let res = banksal_core::eq::parse_autoeq_txt(raw_text, profile_name);
    if res.filters.is_empty() {
        let en = get_core().map(|c| core_is_english(&c)).unwrap_or(true);
        return err_json(if en {
            "No valid Parametric EQ filter lines found in the AutoEQ text."
        } else {
            "Tidak ada baris Filter Parametric EQ valid yang ditemukan pada teks AutoEQ."
        });
    }
    ok_json(res)
}


// ── Persistensi sesi & resume posisi (Fase 13) ──────────────────────────────

/// Memuat sesi pemutaran tersimpan milik akun aktif ke state pemutar (tanpa autoplay).
pub fn op_restore_playback_session() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if core.audio.is_stream_active() {
        return ok_json(build_player_state(&core));
    }
    let account_id = current_account_id(&core);
    match core.store.load_playback_session(&account_id) {
        Ok(Some(session)) => {
            if session.queue.is_empty() {
                return ok_json(build_player_state(&core));
            }
            let len = session.queue.len();
            let idx = session.current_index.min(len - 1);
            let pos = session.position_ms;
            let shuffle = session.shuffle_on;
            let restored_mode = match session.repeat_mode.trim().to_ascii_lowercase().as_str() {
                "one" | "single" | "track" => "one".to_string(),
                "all" | "queue" => "all".to_string(),
                "off" => "off".to_string(),
                _ => {
                    if session.repeat_on {
                        "all".to_string()
                    } else {
                        "off".to_string()
                    }
                }
            };
            {
                let mut pb = core.playback.lock().unwrap();
                pb.queue = session.queue;
                pb.queue_index = Some(idx);
                pb.shuffle_on = shuffle;
                pb.repeat_on = restored_mode != "off";
                pb.repeat_mode = restored_mode;
                pb.shuffle_order = if shuffle {
                    build_shuffle_order(len, idx, current_seed())
                } else {
                    Vec::new()
                };
                pb.generation = pb.generation.wrapping_add(1);
                pb.last_ended_gen = None;
                pb.preloaded_for_gen = None;
                pb.preloaded_next_idx = None;
                pb.resume_applied_ms = None;
                pb.restored_position_ms = Some(pos);
                pb.released_resume_pos_ms = Some(pos);
            }
            ok_json(build_player_state(&core))
        }
        Ok(None) => ok_json(build_player_state(&core)),
        Err(e) => err_json(e.to_string()),
    }
}

/// Menyimpan snapshot sesi pemutaran saat ini secara eksplisit.
pub fn op_save_playback_session() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let snap = core.audio.snapshot();
    if snap.status != PlaybackStatus::Stopped {
        save_current_track_progress(&core, None, false);
    }
    save_session_now(&core, None);
    ok_json(true)
}

/// Menghapus sesi pemutaran tersimpan milik akun aktif dan mereset state restore.
pub fn op_clear_playback_session() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let account_id = current_account_id(&core);
    let _ = core.store.clear_all_playback_state(&account_id);
    {
        let mut pb = core.playback.lock().unwrap();
        pb.restored_position_ms = None;
        pb.released_resume_pos_ms = None;
        pb.resume_applied_ms = None;
    }
    ok_json(true)
}

/// Menyimpan progres posisi sebuah track secara manual (di-key akun aktif).
pub fn op_save_track_progress(track_key: &str, position_ms: u64, duration_ms: i64) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let account_id = current_account_id(&core);
    match core
        .store
        .set_track_progress(&account_id, track_key, position_ms, duration_ms)
    {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}

/// Mengambil progres posisi tersimpan sebuah track (default 0 bila tidak ada).
pub fn op_get_track_progress(track_key: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let account_id = current_account_id(&core);
    match core.store.get_track_progress(&account_id, track_key) {
        Ok(Some(prog)) => ok_json(TrackProgressPayload {
            position_ms: prog.position_ms,
            duration_ms: prog.duration_ms,
            updated_at: prog.updated_at,
        }),
        Ok(None) => ok_json(TrackProgressPayload::default()),
        Err(e) => err_json(e.to_string()),
    }
}

/// Menghapus progres posisi sebuah track.
pub fn op_clear_track_progress(track_key: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let account_id = current_account_id(&core);
    match core.store.clear_track_progress(&account_id, track_key) {
        Ok(()) => ok_json(true),
        Err(e) => err_json(e.to_string()),
    }
}


// ── Kontrol buffer & cache streaming (Fase 15) ──────────────────────────────

pub fn op_set_stream_cache_settings(prefetch_secs: u32, max_mb: u32, enabled: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let saved = {
        let mut s = core.settings.lock().unwrap();
        s.stream_prefetch_secs = prefetch_secs.clamp(2, 30);
        s.stream_cache_max_mb = max_mb.clamp(32, 4096);
        s.stream_cache_enabled = enabled;
        let _ = core.store.save_settings(&s);
        core.audio.set_stream_cache_prefetch_secs(s.stream_prefetch_secs);
        let _ = core.audio.apply_stream_cache_max_mb_sync(s.stream_cache_max_mb);
        core.audio.set_stream_cache_enabled(s.stream_cache_enabled);
        s.clone()
    };
    ok_json(saved)
}

pub fn op_stream_cache_stats() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    ok_json(core.audio.stream_cache_stats())
}

pub fn op_clear_stream_cache() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if let Err(e) = core.audio.clear_stream_cache() {
        return err_json(e.to_string());
    }
    ok_json(core.audio.stream_cache_stats())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_queue_preserves_target_index() {
        let mk = |id: &str| PlayerTrack {
            id: id.into(),
            title: id.into(),
            ..Default::default()
        };
        let (q, idx) = dedup_queue(vec![mk("a"), mk("b"), mk("a"), mk("c")], 3);
        assert_eq!(q.len(), 3);
        assert_eq!(idx, 2);
        assert_eq!(q[idx].id, "c");
    }

    #[test]
    fn sequential_queue_walks_in_strict_order_and_respects_repeat() {
        assert_eq!(resolve_next_queue_index(5, 0, 1, false, false, &[]), Some(1));
        assert_eq!(resolve_next_queue_index(5, 1, 1, false, false, &[]), Some(2));
        assert_eq!(resolve_next_queue_index(5, 4, 1, false, false, &[]), None);
        assert_eq!(resolve_next_queue_index(5, 4, 1, false, true, &[]), Some(0));
        assert_eq!(resolve_next_queue_index(5, 2, -1, false, false, &[]), Some(1));
        assert_eq!(resolve_next_queue_index(5, 0, -1, false, false, &[]), Some(0));
        assert_eq!(resolve_next_queue_index(5, 0, -1, false, true, &[]), Some(4));
    }

    #[test]
    fn fisher_yates_shuffle_visits_every_track_once_and_supports_prev_next() {
        let order = build_shuffle_order(8, 3, 123456789);
        assert_eq!(order.len(), 8);
        assert_eq!(order[0], 3);
        let uniq: HashSet<usize> = order.iter().copied().collect();
        assert_eq!(uniq.len(), 8);

        // Walk forward through entire shuffled cycle
        let mut cur = order[0];
        let mut visited = vec![cur];
        while let Some(nxt) = resolve_next_queue_index(8, cur, 1, true, false, &order) {
            visited.push(nxt);
            cur = nxt;
        }
        assert_eq!(visited, order);

        // Prev returns to exact previous track in shuffle order
        assert_eq!(
            resolve_next_queue_index(8, order[2], -1, true, false, &order),
            Some(order[1])
        );
    }

    #[test]
    fn queue_editor_preserves_currently_playing_track() {
        let mut q = vec!["a", "b", "c", "d"];
        let mut cur = Some(1usize); // "b" sedang diputar

        // Tidak boleh menghapus lagu yang sedang diputar
        assert!(!remove_queue_index_in_place(&mut q, &mut cur, 1));
        assert_eq!(q, vec!["a", "b", "c", "d"]);
        assert_eq!(cur, Some(1));

        // Hapus index 0 ("a") -> cur geser dari 1 ke 0 ("b")
        assert!(remove_queue_index_in_place(&mut q, &mut cur, 0));
        assert_eq!(q, vec!["b", "c", "d"]);
        assert_eq!(cur, Some(0));

        // Pindah index 2 ("d") ke index 1 -> ["b", "d", "c"], cur tetap 0 ("b")
        assert!(move_queue_item_in_place(&mut q, &mut cur, 2, 1));
        assert_eq!(q, vec!["b", "d", "c"]);
        assert_eq!(cur, Some(0));

        // Pindah index 1 ("d") ke index 0 -> ["d", "b", "c"], cur geser ke 1 ("b")
        assert!(move_queue_item_in_place(&mut q, &mut cur, 1, 0));
        assert_eq!(q, vec!["d", "b", "c"]);
        assert_eq!(cur, Some(1));

        // Kosongkan antrean selain yang sedang diputar -> tinggal ["b"], cur = 0
        assert!(clear_upcoming_queue_in_place(&mut q, &mut cur));
        assert_eq!(q, vec!["b"]);
        assert_eq!(cur, Some(0));
    }

    #[test]
    fn auto_resume_eligibility_respects_thresholds() {
        assert!(!auto_resume_eligible(0, 180_000));
        assert!(!auto_resume_eligible(5_000, 180_000));
        assert!(auto_resume_eligible(5_001, 180_000));
        assert!(auto_resume_eligible(90_000, 180_000));
        assert!(!auto_resume_eligible(170_000, 180_000));
        assert!(!auto_resume_eligible(171_000, 180_000));
        assert!(auto_resume_eligible(169_000, 180_000));
        // Durasi tidak diketahui: tetap resume selama > 5 detik
        assert!(auto_resume_eligible(6_000, 0));
    }

    #[test]
    fn pipeline_status_translation_covers_shared_audioflinger() {
        let input = "Nonaktif — AAudio Shared melalui AudioFlinger (AAudio Shared)";
        let out = translate_pipeline_status(input);
        assert_eq!(out, "Inactive — AAudio Shared via AudioFlinger (AAudio Shared)");
        assert!(!out.contains("melalui"));
        assert_eq!(
            translate_pipeline_status("Aktif (Android AudioFlinger Shared)"),
            "Active (Android AudioFlinger Shared)"
        );
        assert_eq!(
            translate_pipeline_status("Aktif — Bit-Perfect AAudio 1:1 ke Speaker (AAudio Shared · AudioFlinger dilewati)"),
            "Active — Bit-Perfect AAudio 1:1 to Speaker (AAudio Shared · AudioFlinger bypassed)"
        );
    }

    #[test]
    fn unsupported_codec_guard_flags_dsd_and_opus_only() {
        let mk = |codec: &str| PlayerTrack {
            codec: codec.into(),
            ..Default::default()
        };
        assert!(unsupported_codec_reason(&mk("flac")).is_none());
        assert!(unsupported_codec_reason(&mk("alac")).is_none());
        assert!(unsupported_codec_reason(&mk("mp3")).is_none());
        assert!(unsupported_codec_reason(&mk("dsd")).is_some());
        assert!(unsupported_codec_reason(&mk("DSF")).is_some());
        assert!(unsupported_codec_reason(&mk("opus")).is_some());
    }

    #[test]
    fn track_progress_key_falls_back_to_title_artist() {
        let mut t = PlayerTrack {
            id: String::new(),
            title: " Teh Hijau ".into(),
            artist: " Tulus ".into(),
            ..Default::default()
        };
        assert_eq!(track_progress_key(&t), "Teh Hijau|Tulus");
        t.id = "trk-7".into();
        assert_eq!(track_progress_key(&t), "trk-7");
    }
}
