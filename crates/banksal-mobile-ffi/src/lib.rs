//! Jembatan FFI JNI tipis (`libbanksal_mobile_ffi.so`) untuk aplikasi Android Kotlin Jetpack Compose.
//!
//! Seluruh mesin audio (`symphonia`, USB-OTG Direct UAC1/UAC2, Oboe/AAudio), API client,
//! SQLite offline cache, dan pemindai musik lokal berjalan 100% di `banksal-core`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, Context};
use banksal_core::{
    AlbumSummary, AppSettings, ArtistSummary, AudioEngine, AudioInput, AudioSnapshot,
    BanksalClient, CachedTrackEntry, DacDeviceInfo, LocalStore, LyricLine, PlaybackStatus,
    PlayerTrack, SavedAccount, VaultQuota,
};
use serde::Serialize;

// ── State Global Mobile Core ────────────────────────────────────────────────

struct MobileCore {
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    audio: Arc<AudioEngine>,
    client: Mutex<Option<BanksalClient>>,
    account: Mutex<Option<SavedAccount>>,
    settings: Mutex<AppSettings>,
    playback: Mutex<PlaybackState>,
}

#[derive(Default)]
struct PlaybackState {
    queue: Vec<PlayerTrack>,
    queue_index: Option<usize>,
    shuffle_on: bool,
    repeat_on: bool,
    auto_advancing: bool,
    released_resume_pos_ms: Option<u64>,
}

static CORE: OnceLock<Arc<MobileCore>> = OnceLock::new();

#[derive(Serialize)]
struct ApiEnvelope<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&ApiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    })
    .unwrap_or_else(|e| err_json(e.to_string()))
}

fn err_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&ApiEnvelope::<()> {
        ok: false,
        data: None,
        error: Some(msg.into()),
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization error"}"#.to_string())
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
    volume: f32,
    muted: bool,
    current_cached: bool,
    current_cover_path: Option<String>,
    quality_label: String,
    is_hires: bool,
    spec_detail: String,
}

// ── Logika Core (Platform-Independent, dapat diuji via `cargo test`) ────────

pub fn init_core(data_dir: PathBuf) -> anyhow::Result<String> {
    let tmp_dir = data_dir.join("tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    unsafe {
        std::env::set_var("TMPDIR", &tmp_dir);
    }

    let core = if let Some(existing) = CORE.get() {
        existing.clone()
    } else {
        let rt = Arc::new(tokio::runtime::Runtime::new().context("tokio runtime")?);
        let store = Arc::new(LocalStore::open_in(&data_dir).context("buka SQLite lokal")?);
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
            playback: Mutex::new(PlaybackState::default()),
        });
        let _ = CORE.set(created.clone());
        spawn_background_supervisor(created.clone());
        created
    };

    let settings = core.settings.lock().unwrap().clone();
    let active_acct = core.store.active_account().ok().flatten();
    if let Some(ref acct) = active_acct {
        if !acct.token.trim().is_empty() {
            if let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
                *core.client.lock().unwrap() = Some(cli);
                *core.account.lock().unwrap() = Some(acct.clone());
            }
        }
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
    audio.set_buffer_ms(s.buffer_ms);
    audio.set_replay_gain_mode(&s.replay_gain_mode);
}

fn spawn_background_supervisor(core: Arc<MobileCore>) {
    let _ = std::thread::Builder::new()
        .name("banksal-mobile-supervisor".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            let should_advance = {
                let mut pb = core.playback.lock().unwrap();
                if pb.queue.is_empty() || pb.queue_index.is_none() {
                    false
                } else {
                    let snap = core.audio.snapshot();
                    if snap.status == PlaybackStatus::Ended && !pb.auto_advancing {
                        pb.auto_advancing = true;
                        true
                    } else {
                        false
                    }
                }
            };
            if should_advance {
                let _ = advance_queue(&core, 1, 0);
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

fn start_track_on_engine(core: &Arc<MobileCore>, track: &PlayerTrack, start_pos_ms: u64) -> anyhow::Result<()> {
    let exclusive = core.settings.lock().unwrap().exclusive_bit_perfect;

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
    if let Ok(Some(local)) = core.store.get_cached_track_path(&track.id) {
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

    // 3. Streaming dari server BANKSAL
    let cli = core
        .client
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| anyhow!("Belum login ke server BANKSAL"))?;
    let tid = track.id.clone();
    let codec = track.codec.clone();
    let dur = track.duration_ms;
    let audio = core.audio.clone();

    let cli_stream = cli.clone();
    core.rt.spawn(async move {
        match cli_stream.track_stream(&tid).await {
            Ok(stream) => {
                let url = cli_stream.resolve_asset_url(&stream.url);
                audio.play_at(
                    AudioInput::HttpUrl {
                        url,
                        codec_hint: codec,
                    },
                    None,
                    exclusive,
                    start_pos_ms,
                );
            }
            Err(err) => {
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
    let target_track = {
        let mut pb = core.playback.lock().unwrap();
        let len = pb.queue.len();
        if len == 0 {
            pb.auto_advancing = false;
            return Ok(None);
        }
        let cur = pb.queue_index.unwrap_or(0).min(len - 1);
        let next_idx = if delta == 0 {
            Some(cur)
        } else if pb.shuffle_on && len > 1 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let mut pick = seed % len;
            if pick == cur {
                pick = (pick + 1) % len;
            }
            Some(pick)
        } else if delta > 0 {
            let nxt = cur + delta as usize;
            if nxt >= len {
                if pb.repeat_on { Some(0) } else { None }
            } else {
                Some(nxt)
            }
        } else if cur == 0 {
            Some(if pb.repeat_on { len - 1 } else { 0 })
        } else {
            Some(cur - 1)
        };

        let Some(idx) = next_idx else {
            pb.auto_advancing = false;
            drop(pb);
            core.audio.stop_and_release_sync();
            return Ok(None);
        };
        pb.queue_index = Some(idx);
        pb.auto_advancing = false;
        pb.released_resume_pos_ms = None;
        pb.queue[idx].clone()
    };

    start_track_on_engine(core, &target_track, start_pos_ms)?;
    Ok(Some(target_track))
}

fn build_player_state(core: &Arc<MobileCore>) -> PlayerStatePayload {
    let snap = core.audio.snapshot();
    let settings = core.settings.lock().unwrap().clone();
    let pb = core.playback.lock().unwrap();
    let cur = pb.queue_index.and_then(|i| pb.queue.get(i).cloned());
    let current_cached = cur
        .as_ref()
        .map(|t| {
            t.id.starts_with("local::")
                || core
                    .store
                    .get_cached_track_path(&t.id)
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
        volume: settings.volume,
        muted: settings.muted,
        current_cached,
        current_cover_path,
        quality_label,
        is_hires,
        spec_detail,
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
        let acct = SavedAccount {
            id: format!("{server}|{}", u.username),
            server_url: server,
            username: u.username,
            tier: u.tier,
            token_hint: token.chars().take(10).collect::<String>() + "…",
            token,
            active: true,
        };
        Ok::<_, anyhow::Error>((client, acct))
    });
    match res {
        Ok((cli, acct)) => {
            let _ = core.store.upsert_account(acct.clone(), true);
            *core.client.lock().unwrap() = Some(cli);
            *core.account.lock().unwrap() = Some(acct.clone());
            ok_json(acct)
        }
        Err(e) => err_json(e.to_string()),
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
        let quota = client.vault_quota().await.ok();
        let tier = quota
            .as_ref()
            .map(|q| q.tier.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "member".to_string());
        let acct = SavedAccount {
            id: format!("token@{server}"),
            server_url: server,
            username: "Token API".to_string(),
            tier,
            token_hint: token.chars().take(10).collect::<String>() + "…",
            token,
            active: true,
        };
        Ok::<_, anyhow::Error>((client, acct))
    });
    match res {
        Ok((cli, acct)) => {
            let _ = core.store.upsert_account(acct.clone(), true);
            *core.client.lock().unwrap() = Some(cli);
            *core.account.lock().unwrap() = Some(acct.clone());
            ok_json(acct)
        }
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_logout() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.audio.stop_and_release_sync();
    if let Some(acct) = core.account.lock().unwrap().take() {
        let _ = core.store.remove_account(&acct.id);
    }
    *core.client.lock().unwrap() = None;
    let mut pb = core.playback.lock().unwrap();
    pb.queue.clear();
    pb.queue_index = None;
    pb.released_resume_pos_ms = None;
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
    match core.rt.block_on(cli.vault_quota()) {
        Ok(q) => ok_json(q),
        Err(e) => err_json(e.to_string()),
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
    let api_scope = if scope == "global" || scope == "personal" {
        scope.to_string()
    } else {
        "all".to_string()
    };
    let q = query.to_string();
    let res = core.rt.block_on(async {
        let (tracks_r, artists_r, albums_r) = tokio::join!(
            cli.list_tracks(&api_scope, &q, "", "", 400, 0),
            cli.list_artists(&api_scope, &q, 200),
            cli.list_albums(&api_scope, &q, "recent", 160, 0)
        );
        Ok::<_, anyhow::Error>(LibraryPayload {
            tracks: tracks_r?.tracks,
            artists: artists_r?.artists,
            albums: albums_r?.albums,
        })
    });
    match res {
        Ok(p) => ok_json(p),
        Err(e) => err_json(e.to_string()),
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
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all"
    };
    match core.rt.block_on(cli.album_detail(artist, album, api_scope)) {
        Ok(d) => ok_json(d.tracks),
        Err(e) => err_json(e.to_string()),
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
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all"
    };
    match core
        .rt
        .block_on(cli.list_tracks(api_scope, "", artist, "", 300, 0))
    {
        Ok(p) => ok_json(p.tracks),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_scan_local_music(mode: &str, custom_folders: &str, min_secs: u32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let roots = if mode.eq_ignore_ascii_case("custom") {
        banksal_core::local_music::parse_custom_folders(custom_folders)
    } else {
        banksal_core::local_music::default_auto_music_dirs()
    };
    let tracks = banksal_core::local_music::scan_local_music(&roots, min_secs, Some(&core.store));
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
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    if let Some(raw_path) = track_id.strip_prefix("local::") {
        let p = PathBuf::from(raw_path);
        if let Some((lines, text)) = banksal_core::local_music::read_local_track_lyrics(&p) {
            return ok_json(LyricsPayload { lines, text });
        }
        return ok_json(LyricsPayload {
            lines: Vec::new(),
            text: String::new(),
        });
    }
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return ok_json(LyricsPayload {
            lines: Vec::new(),
            text: String::new(),
        });
    };
    match core.rt.block_on(cli.track_lyrics(track_id)) {
        Ok(r) => ok_json(LyricsPayload {
            lines: r.lines,
            text: r.text,
        }),
        Err(_) => ok_json(LyricsPayload {
            lines: Vec::new(),
            text: String::new(),
        }),
    }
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
    {
        let mut pb = core.playback.lock().unwrap();
        pb.queue = tracks;
        pb.queue_index = Some(idx);
        pb.auto_advancing = false;
        pb.released_resume_pos_ms = None;
    }
    if let Err(e) = start_track_on_engine(&core, &track, start_pos_ms) {
        return err_json(e.to_string());
    }
    ok_json(build_player_state(&core))
}

pub fn op_play_queue_index(index: i32) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let track = {
        let mut pb = core.playback.lock().unwrap();
        let idx = index.max(0) as usize;
        if idx >= pb.queue.len() {
            return err_json("Indeks antrean di luar batas");
        }
        pb.queue_index = Some(idx);
        pb.auto_advancing = false;
        pb.released_resume_pos_ms = None;
        pb.queue[idx].clone()
    };
    if let Err(e) = start_track_on_engine(&core, &track, 0) {
        return err_json(e.to_string());
    }
    ok_json(build_player_state(&core))
}

pub fn op_toggle_play() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let resume_pos = core.playback.lock().unwrap().released_resume_pos_ms.take();
    if let Some(pos) = resume_pos {
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    match core.audio.snapshot().status {
        PlaybackStatus::Playing => core.audio.pause(),
        PlaybackStatus::Paused | PlaybackStatus::Loading => core.audio.resume(),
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
    core.audio.pause();
    ok_json(build_player_state(&core))
}

pub fn op_resume() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let resume_pos = core.playback.lock().unwrap().released_resume_pos_ms.take();
    if let Some(pos) = resume_pos {
        let _ = advance_queue(&core, 0, pos);
        return ok_json(build_player_state(&core));
    }
    match core.audio.snapshot().status {
        PlaybackStatus::Paused | PlaybackStatus::Loading => core.audio.resume(),
        PlaybackStatus::Playing => {}
        _ => {
            let _ = advance_queue(&core, 0, 0);
        }
    }
    ok_json(build_player_state(&core))
}

pub fn op_stop_and_release() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.playback.lock().unwrap().released_resume_pos_ms = None;
    core.audio.stop_and_release_sync();
    ok_json(build_player_state(&core))
}

pub fn op_focus_loss_release() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let pos = core.audio.snapshot().position_ms;
    core.playback.lock().unwrap().released_resume_pos_ms = Some(pos);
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
    }
    ok_json(v)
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
    core.playback.lock().unwrap().shuffle_on = on;
    ok_json(on)
}

pub fn op_set_repeat(on: bool) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    core.playback.lock().unwrap().repeat_on = on;
    ok_json(on)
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
            || guard.channel_mode != new_s.channel_mode;
        *guard = new_s.clone();
        let _ = core.store.save_settings(&guard);
        changed
    };
    apply_audio_settings(&core.audio, &new_s);
    if need_reconfigure {
        core.audio
            .reconfigure_output(None, new_s.exclusive_bit_perfect);
    }
    ok_json(new_s)
}

pub fn op_list_dac_devices() -> String {
    let mut devs = vec![DacDeviceInfo {
        hw_id: "auto".to_string(),
        name: "Otomatis (Prioritas USB DAC)".to_string(),
        subtitle: "Pilih USB Direct (UAC) otomatis bila terhubung".to_string(),
        rates_label: "Auto".to_string(),
        is_usb: false,
    }];
    devs.extend(AudioEngine::list_dac_devices());
    ok_json(devs)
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
        Err(e) => err_json(e.to_string()),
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
    if core
        .store
        .get_cached_track_path(&track.id)
        .ok()
        .flatten()
        .is_some()
    {
        let _ = core.store.remove_cached_track(&track.id);
        return ok_json(false);
    }
    let Some(cli) = core.client.lock().unwrap().clone() else {
        return err_json("Belum login");
    };
    let res = core.rt.block_on(async {
        let stream = cli.track_stream(&track.id).await?;
        let bytes = cli.download_stream_bytes(&stream).await?;
        core.store.store_cached_audio(&track, &bytes)?;
        Ok::<_, anyhow::Error>(true)
    });
    match res {
        Ok(v) => ok_json(v),
        Err(e) => err_json(e.to_string()),
    }
}

pub fn op_list_offline() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let entries = core.store.list_cached_tracks().unwrap_or_default();
    let total_bytes: i64 = entries.iter().map(|c| c.size_bytes.max(0)).sum();
    ok_json(OfflinePayload {
        entries,
        total_bytes,
        cache_dir: core.store.cache_dir_display(),
    })
}

pub fn op_remove_offline(track_id: &str) -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let _ = core.store.remove_cached_track(track_id);
    op_list_offline()
}

pub fn op_clear_cache() -> String {
    let core = match get_core() {
        Ok(c) => c,
        Err(e) => return err_json(e.to_string()),
    };
    let _ = core.store.clear_audio_cache();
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
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeSetRepeat(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
        on: jboolean,
    ) -> jstring {
        ret_str(&env, op_set_repeat(on != 0))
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
    pub extern "system" fn Java_id_banksal_player_core_BanksalNativeBridge_nativeClearCache(
        env: JNIEnv<'_>,
        _cls: JClass<'_>,
    ) -> jstring {
        ret_str(&env, op_clear_cache())
    }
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
}
