//! Aplikasi Android Pure Rust BANKSAL Player (`N05`–`N08`).
//!
//! Lapisan UI memakai `ui/mobile.slint` (dikompilasi lewat `build.rs`), seluruh
//! logika pustaka, audio engine (`symphonia` + `cpal`/AAudio), dan cache SQLite
//! berjalan 100% di Rust via `banksal-core`, dikemas ke APK dengan `cargo-apk2`.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod android_media;

use android_media::BgUiEvent;
use banksal_core::{
    AlbumSummary, AppSettings, ArtistSummary, AudioEngine, AudioInput, AudioSnapshot,
    BanksalClient, CachedTrackEntry, LocalStore, LyricLine, PlaybackStatus, PlayerTrack,
    SavedAccount, ThemeMode, VaultQuota,
};
use slint::{
    ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel, Weak,
};

slint::include_modules!();

// ─── Kotak surat UI (aman dipanggil dari thread tokio) ──────────────────────

enum UiMsg {
    LoginDone(Box<Result<(BanksalClient, SavedAccount), String>>),
    SessionRestored(Box<Result<(BanksalClient, SavedAccount), String>>),
    ServerLibrary(Result<(Vec<PlayerTrack>, Vec<ArtistSummary>, Vec<AlbumSummary>), String>),
    LocalScanned {
        tracks: Vec<PlayerTrack>,
        covers: Vec<(String, SharedPixelBuffer<Rgba8Pixel>)>,
        status: String,
    },
    AlbumDetail(Result<(String, String, Vec<PlayerTrack>), String>),
    Covers(Vec<(String, SharedPixelBuffer<Rgba8Pixel>)>),
    Lyrics {
        track_id: String,
        lines: Vec<LyricLine>,
        text: String,
    },
    Cached(Result<PlayerTrack, String>),
    Favorite(Result<(String, bool), String>),
    Quota(Option<VaultQuota>),
    Error(String),
    DebouncedSearch(u64),
    BgEvent(BgUiEvent),
}

struct UiContext {
    ui: Weak<MobileWindow>,
    state: Rc<RefCell<AppState>>,
}

thread_local! {
    static UI_CTX: RefCell<Option<UiContext>> = const { RefCell::new(None) };
}

static UI_MAILBOX: Mutex<VecDeque<UiMsg>> = Mutex::new(VecDeque::new());

fn post_ui(msg: UiMsg) {
    if let Ok(mut q) = UI_MAILBOX.lock() {
        q.push_back(msg);
    }
    let _ = slint::invoke_from_event_loop(drain_ui_mailbox);
}

// ─── State aplikasi ────────────────────────────────────────────────────────

struct AppState {
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    audio: Arc<AudioEngine>,
    client: Option<BanksalClient>,
    account: Option<SavedAccount>,
    settings: AppSettings,
    logged_in: bool,

    server_tracks: Vec<PlayerTrack>,
    server_artists: Vec<ArtistSummary>,
    server_albums: Vec<AlbumSummary>,
    local_tracks: Vec<PlayerTrack>,
    visible_tracks: Vec<PlayerTrack>,
    visible_artists: Vec<ArtistSummary>,
    albums: Vec<AlbumSummary>,
    browse_tab: String,
    detail_tracks: Vec<PlayerTrack>,
    detail_album: String,
    detail_artist: String,
    offline: Vec<CachedTrackEntry>,
    covers: HashMap<String, Image>,
    cached_ids: HashSet<String>,
    queue: Vec<PlayerTrack>,
    queue_index: Option<usize>,
    lyrics: Vec<LyricLine>,
    plain_lyrics: String,
    shuffle_on: bool,
    repeat_on: bool,
    auto_advancing: bool,
    scope: String,
    query: String,
    vault: VaultQuota,
    search_epoch: u64,
}

impl AppState {
    fn current_track(&self) -> Option<&PlayerTrack> {
        self.queue_index.and_then(|i| self.queue.get(i))
    }
}

// ─── Kompatibilitas ABI NDK untuk prebuilt Skia ───────────────────────────

/// Prebuilt `libskia.a` (LLVM libc++ 21+) mereferensikan `std::__ndk1::__hash_memory`,
/// yang belum diekspor oleh `libc++_static.a` pada Android NDK r27/r28.
#[cfg(target_os = "android")]
#[unsafe(export_name = "_ZNSt6__ndk113__hash_memoryEPKvm")]
pub unsafe extern "C" fn ndk_compat_hash_memory(ptr: *const u8, len: usize) -> usize {
    if ptr.is_null() || len == 0 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h as usize
}

// ─── Titik masuk Android ───────────────────────────────────────────────────

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp"));
    let tmp_dir = data_dir.join("tmp");
    let _ = std::fs::create_dir_all(&tmp_dir);
    // Pastikan crate apa pun yang memanggil `std::env::temp_dir()` tidak jatuh ke `/data/local/tmp`.
    unsafe {
        std::env::set_var("TMPDIR", &tmp_dir);
    }
    slint::android::init(app).expect("gagal menginisialisasi Slint Android backend");

    let rt = Arc::new(tokio::runtime::Runtime::new().expect("tokio runtime"));
    let store = Arc::new(
        LocalStore::open_in(&data_dir).expect("gagal membuka penyimpanan lokal Android"),
    );
    let settings = store.load_settings().unwrap_or_default();
    let ui = MobileWindow::new().expect("gagal membuat MobileWindow");

    start_app(ui, rt, store, settings, Some(tmp_dir));
}

// ─── Bootstrap bersama (dipakai Android maupun `cargo check` host) ─────────

fn start_app(
    ui: MobileWindow,
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    settings: AppSettings,
    temp_dir: Option<std::path::PathBuf>,
) {
    let audio = Arc::new(AudioEngine::start(settings.volume, settings.muted));
    if let Some(dir) = temp_dir {
        audio.set_temp_dir(dir);
    }
    audio.set_direct_dac_device(&settings.direct_dac_device);
    audio.set_android_pcm_format(&settings.android_pcm_format);
    audio.set_android_perf_mode(&settings.android_perf_mode);
    audio.set_channel_mode(&settings.channel_mode);
    audio.set_bit_perfect_app_volume(settings.bit_perfect_app_volume);
    audio.set_buffer_ms(settings.buffer_ms);
    audio.set_replay_gain_mode(&settings.replay_gain_mode);

    android_media::init(
        audio.clone(),
        rt.clone(),
        store.clone(),
        settings.exclusive_bit_perfect,
        |ev| post_ui(UiMsg::BgEvent(ev)),
    );

    let offline = store.list_cached_tracks().unwrap_or_default();
    let cached_ids: HashSet<String> = offline.iter().map(|c| c.track.id.clone()).collect();

    let state = Rc::new(RefCell::new(AppState {
        rt,
        store,
        audio,
        client: None,
        account: None,
        settings,
        logged_in: false,
        server_tracks: Vec::new(),
        server_artists: Vec::new(),
        server_albums: Vec::new(),
        local_tracks: Vec::new(),
        visible_tracks: Vec::new(),
        visible_artists: Vec::new(),
        albums: Vec::new(),
        browse_tab: "tracks".to_string(),
        detail_tracks: Vec::new(),
        detail_album: String::new(),
        detail_artist: String::new(),
        offline,
        covers: HashMap::new(),
        cached_ids,
        queue: Vec::new(),
        queue_index: None,
        lyrics: Vec::new(),
        plain_lyrics: String::new(),
        shuffle_on: false,
        repeat_on: false,
        auto_advancing: false,
        scope: "all".to_string(),
        query: String::new(),
        vault: VaultQuota::default(),
        search_epoch: 0,
    }));

    UI_CTX.with(|cell| {
        *cell.borrow_mut() = Some(UiContext {
            ui: ui.as_weak(),
            state: state.clone(),
        });
    });

    bind_callbacks(&ui, &state);
    sync_settings_to_ui(&ui, &state.borrow());
    refresh_offline_ui(&ui, &state.borrow());
    restore_session(&ui, &state);
    if state.borrow().settings.local_music_enabled && android_media::has_storage_permission() {
        scan_local_music_async(&ui, &state, false);
    }
    start_tick_timer(&ui, &state);

    ui.run().expect("event loop Android berhenti tak terduga");
}

/// Pulihkan akun aktif yang tersimpan (token `bks_pat_`) langsung tanpa memblokir
/// startup atau memanggil `GET /api/v1/session` yang hanya memeriksa cookie web.
fn restore_session(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let stored = state.borrow().store.active_account().ok().flatten();
    let Some(acct) = stored else {
        ui.set_status_text("Masuk untuk mulai memutar koleksi lossless.".into());
        return;
    };
    ui.set_server_url(acct.server_url.clone().into());
    ui.set_username(acct.username.clone().into());
    if acct.token.trim().is_empty() {
        ui.set_status_text(
            "Token sesi belum tersimpan untuk akun ini. Silakan masuk sekali lagi.".into(),
        );
        return;
    }

    match BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
        Ok(client) => apply_session(ui, state, client, acct),
        Err(err) => {
            ui.set_status_text(format!("Server tersimpan tidak valid: {err}").into());
        }
    }
}

fn bind_callbacks(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_login(move |server, user, pass| {
        let server = server.to_string();
        let (user, pass) = (user.to_string(), pass.to_string());
        let Some(u) = ui_w.upgrade() else { return };
        if server.trim().is_empty() || user.trim().is_empty() || pass.is_empty() {
            u.set_status_text("Server, username, dan kata sandi wajib diisi.".into());
            return;
        }
        u.set_busy(true);
        u.set_status_text("Menghubungkan ke server...".into());

        let rt = st.borrow().rt.clone();
        rt.spawn(async move {
            let res = async {
                let client = BanksalClient::new(server.trim(), None)?;
                let (sess, token) = client
                    .login_and_mint_token(&user, &pass, "BANKSAL Android")
                    .await?;
                let token = token.unwrap_or_default();
                let user_info = sess.user.clone().unwrap_or_default();
                let acct = SavedAccount {
                    id: format!("{}|{}", server.trim(), user_info.username),
                    server_url: server.trim().to_string(),
                    username: user_info.username,
                    tier: user_info.tier,
                    token_hint: if token.is_empty() {
                        "sesi browser".to_string()
                    } else {
                        token.chars().take(10).collect::<String>() + "…"
                    },
                    token,
                    active: true,
                };
                Ok::<_, anyhow::Error>((client, acct))
            }
            .await
            .map_err(|e| e.to_string());
            post_ui(UiMsg::LoginDone(Box::new(res)));
        });
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_login_token(move |server, token| {
        let server = server.to_string();
        let token = token.trim().to_string();
        let Some(u) = ui_w.upgrade() else { return };
        if token.is_empty() {
            u.set_status_text("Tempel token bks_pat_ terlebih dahulu.".into());
            return;
        }
        u.set_busy(true);
        u.set_status_text("Memeriksa token...".into());

        let rt = st.borrow().rt.clone();
        rt.spawn(async move {
            let res = async {
                let client = BanksalClient::new(server.trim(), Some(token.clone()))?;
                // Validasi Bearer token melalui endpoint terautentikasi Bearer.
                let _ = client.list_albums("all", "", "recent", 1, 0).await?;
                let quota = client.vault_quota().await.ok();
                let tier = quota
                    .as_ref()
                    .map(|q| q.tier.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "member".to_string());
                let acct = SavedAccount {
                    id: format!("token@{}", server.trim()),
                    server_url: server.trim().to_string(),
                    username: "Token API".to_string(),
                    tier,
                    token_hint: token.chars().take(10).collect::<String>() + "…",
                    token,
                    active: true,
                };
                Ok::<_, anyhow::Error>((client, acct))
            }
            .await
            .map_err(|e| e.to_string());
            post_ui(UiMsg::SessionRestored(Box::new(res)));
        });
    });

    let ui_w = ui.as_weak();
    ui.on_set_auth_mode(move |mode| {
        if let Some(u) = ui_w.upgrade() {
            u.set_auth_mode(mode);
            u.set_status_text("".into());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_refresh_library(move || {
        let Some(u) = ui_w.upgrade() else { return };
        let scope = st.borrow().scope.clone();
        if scope == "local" || (scope == "all" && st.borrow().settings.local_music_enabled) {
            scan_local_music_async(&u, &st, scope == "local");
        }
        if scope != "local" {
            load_library(&u, &st);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_scope_changed(move |scope| {
        let Some(u) = ui_w.upgrade() else { return };
        let sc = scope.to_string();
        u.set_scope(scope);
        st.borrow_mut().scope = sc.clone();
        if sc == "local" {
            if st.borrow().local_tracks.is_empty() && st.borrow().settings.local_music_enabled {
                scan_local_music_async(&u, &st, true);
            }
            rebuild_browse_views(&u, &st);
        } else {
            rebuild_browse_views(&u, &st);
            load_library(&u, &st);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_browse_tab_changed(move |tab| {
        let Some(u) = ui_w.upgrade() else { return };
        let t = tab.to_string();
        u.set_browse_tab(tab);
        u.set_album_open(false);
        st.borrow_mut().browse_tab = t;
        rebuild_browse_views(&u, &st);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_play_browse_track(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let tracks = st.borrow().visible_tracks.clone();
        play_track_at(&u, &st, tracks, idx.max(0) as usize);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_open_artist(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        open_artist(&u, &st, idx.max(0) as usize);
    });

    let st = state.clone();
    ui.on_search_changed(move |q| {
        // Debounce: hanya muat ulang bila tidak ada ketikan baru selama 350 ms.
        let epoch = {
            let mut s = st.borrow_mut();
            s.query = q.to_string();
            s.search_epoch = s.search_epoch.wrapping_add(1);
            s.search_epoch
        };
        let rt = st.borrow().rt.clone();
        rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            post_ui(UiMsg::DebouncedSearch(epoch));
        });
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_open_album(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        open_album(&u, &st, idx as usize);
    });

    let ui_w = ui.as_weak();
    ui.on_close_album(move || {
        if let Some(u) = ui_w.upgrade() {
            u.set_album_open(false);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_play_album_track(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let tracks = st.borrow().detail_tracks.clone();
        play_track_at(&u, &st, tracks, idx.max(0) as usize);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_favorite_track(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let track = st
            .borrow()
            .detail_tracks
            .get(idx.max(0) as usize)
            .cloned();
        if let Some(t) = track {
            toggle_favorite(&u, &st, &t.id, !t.favorite);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_cache_track(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let track = st.borrow().detail_tracks.get(idx.max(0) as usize).cloned();
        if let Some(t) = track {
            toggle_cache(&u, &st, t);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_play_offline(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let entries = st.borrow().offline.clone();
        let tracks: Vec<PlayerTrack> = entries.iter().map(|e| e.track.clone()).collect();
        play_track_at(&u, &st, tracks, idx.max(0) as usize);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_remove_offline(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let entry = st.borrow().offline.get(idx.max(0) as usize).cloned();
        if let Some(e) = entry {
            let store = st.borrow().store.clone();
            let _ = store.remove_cached_track(&e.track.id);
            {
                let mut s = st.borrow_mut();
                s.cached_ids.remove(&e.track.id);
                s.offline.retain(|c| c.track.id != e.track.id);
            }
            refresh_offline_ui(&u, &st.borrow());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_clear_cache(move || {
        let Some(u) = ui_w.upgrade() else { return };
        {
            let s = st.borrow();
            let _ = s.store.clear_audio_cache();
        }
        {
            let mut s = st.borrow_mut();
            s.cached_ids.clear();
            s.offline.clear();
        }
        refresh_offline_ui(&u, &st.borrow());
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_play_queue_index(move |idx| {
        let Some(u) = ui_w.upgrade() else { return };
        let tracks = st.borrow().queue.clone();
        play_track_at(&u, &st, tracks, idx.max(0) as usize);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_play(move || {
        let Some(u) = ui_w.upgrade() else { return };
        toggle_play(&u, &st);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_next_track(move || {
        let Some(u) = ui_w.upgrade() else { return };
        advance_queue(&u, &st, 1);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_prev_track(move || {
        let Some(u) = ui_w.upgrade() else { return };
        advance_queue(&u, &st, -1);
    });

    let st = state.clone();
    ui.on_seek(move |ratio| {
        let elapsed_ms = st
            .borrow()
            .current_track()
            .map(|t| t.duration_ms.max(0) as f64 * ratio.clamp(0.0, 1.0) as f64)
            .unwrap_or(0.0);
        let audio = st.borrow().audio.clone();
        audio.seek_ms(elapsed_ms as u64);
        android_media::push_notification_update(true);
    });

    let st = state.clone();
    ui.on_seek_ms(move |ms| {
        let audio = st.borrow().audio.clone();
        audio.seek_ms(ms.max(0) as u64);
        android_media::push_notification_update(true);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_volume_changed(move |vol| {
        let v = vol.clamp(0.0, 1.0);
        {
            let mut s = st.borrow_mut();
            s.settings.volume = v;
            if v > 0.0 && s.settings.muted {
                s.settings.muted = false;
                s.audio.set_muted(false);
            }
            s.audio.set_volume(v);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_volume(v);
            if v > 0.0 {
                u.set_muted(false);
            }
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_mute(move || {
        let muted = {
            let mut s = st.borrow_mut();
            s.settings.muted = !s.settings.muted;
            s.audio.set_muted(s.settings.muted);
            let _ = s.store.save_settings(&s.settings);
            s.settings.muted
        };
        if let Some(u) = ui_w.upgrade() {
            u.set_muted(muted);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_shuffle(move || {
        let Some(u) = ui_w.upgrade() else { return };
        let (on, rep, ex) = {
            let mut s = st.borrow_mut();
            s.shuffle_on = !s.shuffle_on;
            (s.shuffle_on, s.repeat_on, s.settings.exclusive_bit_perfect)
        };
        android_media::set_flags(on, rep, ex);
        u.set_shuffle_on(on);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_cycle_repeat(move || {
        let Some(u) = ui_w.upgrade() else { return };
        let (shuf, on, ex) = {
            let mut s = st.borrow_mut();
            s.repeat_on = !s.repeat_on;
            (s.shuffle_on, s.repeat_on, s.settings.exclusive_bit_perfect)
        };
        android_media::set_flags(shuf, on, ex);
        u.set_repeat_on(on);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_favorite(move || {
        let Some(u) = ui_w.upgrade() else { return };
        let cur = st.borrow().current_track().cloned();
        if let Some(t) = cur {
            toggle_favorite(&u, &st, &t.id, !t.favorite);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_cache_current(move || {
        let Some(u) = ui_w.upgrade() else { return };
        if let Some(t) = st.borrow().current_track().cloned() {
            toggle_cache(&u, &st, t);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_toggle_theme(move || {
        let Some(u) = ui_w.upgrade() else { return };
        let mode = {
            let mut s = st.borrow_mut();
            let cur_dark = u.global::<Theme>().get_is_dark();
            s.settings.theme = if cur_dark {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            };
            let _ = s.store.save_settings(&s.settings);
            s.settings.theme
        };
        apply_theme_to_ui(&u, mode);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_theme_mode(move |mode_str| {
        let Some(u) = ui_w.upgrade() else { return };
        let mode = match mode_str.as_str() {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::System,
        };
        {
            let mut s = st.borrow_mut();
            s.settings.theme = mode;
            let _ = s.store.save_settings(&s.settings);
        }
        apply_theme_to_ui(&u, mode);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_local_music_enabled(move |on| {
        {
            let mut s = st.borrow_mut();
            s.settings.local_music_enabled = on;
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_local_music_enabled(on);
            if on {
                scan_local_music_async(&u, &st, true);
            } else {
                st.borrow_mut().local_tracks.clear();
                u.set_local_track_count(0);
                u.set_local_scan_status("Musik lokal dinonaktifkan.".into());
                rebuild_browse_views(&u, &st);
            }
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_local_music_mode(move |mode| {
        let m = mode.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.local_music_mode = m.clone();
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_local_music_mode(m.into());
            scan_local_music_async(&u, &st, true);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_local_music_folder(move |folder| {
        let f = folder.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.local_music_folder = f.clone();
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_local_music_folder(f.into());
            scan_local_music_async(&u, &st, true);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_local_skip_short(move |on| {
        {
            let mut s = st.borrow_mut();
            s.settings.local_skip_short_enabled = on;
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_local_skip_short(on);
            scan_local_music_async(&u, &st, false);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_local_min_secs(move |secs| {
        let v = secs.clamp(0, 600) as u32;
        {
            let mut s = st.borrow_mut();
            s.settings.local_min_duration_secs = v;
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_local_min_secs(v as i32);
            scan_local_music_async(&u, &st, false);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_rescan_local_music(move || {
        if let Some(u) = ui_w.upgrade() {
            scan_local_music_async(&u, &st, true);
        }
    });

    let st = state.clone();
    ui.on_set_bit_perfect(move |on| {
        let (shuf, rep) = {
            let mut s = st.borrow_mut();
            s.settings.exclusive_bit_perfect = on;
            s.audio.reconfigure_output(None, on);
            let _ = s.store.save_settings(&s.settings);
            (s.shuffle_on, s.repeat_on)
        };
        android_media::set_flags(shuf, rep, on);
    });

    let st = state.clone();
    ui.on_set_bit_perfect_app_volume(move |on| {
        let mut s = st.borrow_mut();
        s.settings.bit_perfect_app_volume = on;
        s.audio.set_bit_perfect_app_volume(on);
        let _ = s.store.save_settings(&s.settings);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_rescan_dac_devices(move || {
        if let Some(u) = ui_w.upgrade() {
            refresh_dac_devices(&u, &st.borrow());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_select_dac_device(move |hw_id| {
        let id = hw_id.to_string();
        let (audio, exclusive) = {
            let mut s = st.borrow_mut();
            s.settings.direct_dac_device = id.clone();
            s.audio.set_direct_dac_device(&id);
            let ex = s.settings.exclusive_bit_perfect;
            let _ = s.store.save_settings(&s.settings);
            (s.audio.clone(), ex)
        };
        if let Some(u) = ui_w.upgrade() {
            u.set_direct_dac_device(id.clone().into());
            refresh_dac_devices(&u, &st.borrow());
        }
        if id.starts_with("usb_direct:") {
            let id_bg = id.clone();
            let ui_bg = ui_w.clone();
            std::thread::spawn(move || {
                match AudioEngine::request_android_usb_permission(&id_bg) {
                    Ok(_) => {
                        audio.reconfigure_output(None, exclusive);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(u) = ui_bg.upgrade() {
                                u.invoke_rescan_dac_devices();
                            }
                        });
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(u) = ui_bg.upgrade() {
                                u.set_status_text(msg.into());
                            }
                        });
                    }
                }
            });
        } else {
            audio.reconfigure_output(None, exclusive);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_channel_mode(move |mode| {
        let m = mode.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.channel_mode = m.clone();
            s.audio.set_channel_mode(&m);
            let ex = s.settings.exclusive_bit_perfect;
            s.audio.reconfigure_output(None, ex);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_channel_mode(m.into());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_buffer_ms(move |ms| {
        let v = ms.clamp(16, 500) as u32;
        {
            let mut s = st.borrow_mut();
            s.settings.buffer_ms = v;
            s.audio.set_buffer_ms(v);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_buffer_ms(v as i32);
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_replay_gain_mode(move |mode| {
        let m = mode.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.replay_gain_mode = m.clone();
            s.audio.set_replay_gain_mode(&m);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_replay_gain_mode(m.into());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_android_pcm_format(move |fmt| {
        let f = fmt.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.android_pcm_format = f.clone();
            s.audio.set_android_pcm_format(&f);
            let ex = s.settings.exclusive_bit_perfect;
            s.audio.reconfigure_output(None, ex);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_android_pcm_format(f.into());
        }
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_set_android_perf_mode(move |mode| {
        let m = mode.to_string();
        {
            let mut s = st.borrow_mut();
            s.settings.android_perf_mode = m.clone();
            s.audio.set_android_perf_mode(&m);
            let ex = s.settings.exclusive_bit_perfect;
            s.audio.reconfigure_output(None, ex);
            let _ = s.store.save_settings(&s.settings);
        }
        if let Some(u) = ui_w.upgrade() {
            u.set_android_perf_mode(m.into());
        }
    });

    let st = state.clone();
    ui.on_set_gapless(move |on| {
        let mut s = st.borrow_mut();
        s.settings.gapless_playback = on;
        let _ = s.store.save_settings(&s.settings);
    });

    let st = state.clone();
    ui.on_set_spin(move |on| {
        let mut s = st.borrow_mut();
        s.settings.spin_disc = on;
        let _ = s.store.save_settings(&s.settings);
    });

    let st = state.clone();
    ui.on_set_reduce_motion(move |on| {
        let mut s = st.borrow_mut();
        s.settings.reduce_motion = on;
        let _ = s.store.save_settings(&s.settings);
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_stop_playback(move || {
        let Some(u) = ui_w.upgrade() else { return };
        {
            let s = st.borrow();
            s.audio.stop_and_release_sync();
        }
        android_media::stop_notification_service();
        u.set_playing(false);
        u.set_progress(0.0);
        u.set_time_elapsed("00:00".into());
        refresh_all_active_views(&u, &st.borrow());
    });

    let st = state.clone();
    let ui_w = ui.as_weak();
    ui.on_logout(move || {
        let Some(u) = ui_w.upgrade() else { return };
        {
            let s = st.borrow();
            s.audio.stop_and_release_sync();
            if let Some(acct) = &s.account {
                let _ = s.store.remove_account(&acct.id);
            }
        }
        android_media::stop_notification_service();
        android_media::set_client(None);
        android_media::set_queue_and_index(Vec::new(), None);
        {
            let mut s = st.borrow_mut();
            s.client = None;
            s.account = None;
            s.queue.clear();
            s.queue_index = None;
            s.lyrics.clear();
            s.plain_lyrics.clear();
            s.server_tracks.clear();
            s.server_artists.clear();
            s.server_albums.clear();
            s.visible_tracks.clear();
            s.visible_artists.clear();
            s.albums.clear();
            s.detail_tracks.clear();
            s.logged_in = false;
            s.vault = VaultQuota::default();
        }
        u.set_logged_in(false);
        u.set_album_open(false);
        u.set_now_open(false);
        u.set_now_panel("wheel".into());
        u.set_queue_tracks(ModelRc::new(VecModel::from(Vec::<TrackRowData>::new())));
        u.set_lyric_lines(ModelRc::new(VecModel::from(Vec::<LyricRowData>::new())));
        u.set_plain_lyrics("".into());
        u.set_browse_tracks(ModelRc::new(VecModel::from(Vec::<MobileTrackRowData>::new())));
        u.set_artists(ModelRc::new(VecModel::from(Vec::<MobileArtistRowData>::new())));
        u.set_albums(ModelRc::new(VecModel::from(Vec::<MobileAlbumCardData>::new())));
        u.set_status_text("".into());
    });
}

// ─── Alur sesi & pustaka ───────────────────────────────────────────────────

fn apply_session(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, client: BanksalClient, acct: SavedAccount) {
    android_media::set_client(Some(client.clone()));
    {
        let mut s = state.borrow_mut();
        s.client = Some(client);
        s.account = Some(acct.clone());
        s.logged_in = true;
        let _ = s.store.upsert_account(acct.clone(), true);
    }
    ui.set_logged_in(true);
    ui.set_busy(false);
    ui.set_status_text("".into());
    ui.set_acct_name(acct.username.clone().into());
    ui.set_acct_tier(
        if acct.tier.is_empty() {
            "free".to_string()
        } else {
            acct.tier.clone()
        }
        .into(),
    );
    ui.set_acct_server(acct.server_url.clone().into());
    load_library(ui, state);
    load_quota(ui, state);
}

fn load_quota(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let _ = ui;
    let (cli, rt) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone())
    };
    rt.spawn(async move {
        let quota = cli.vault_quota().await.ok();
        post_ui(UiMsg::Quota(quota));
    });
}

fn load_library(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let (cli, rt, scope, q) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else {
            rebuild_browse_views(ui, state);
            return;
        };
        (c, s.rt.clone(), s.scope.clone(), s.query.clone())
    };
    if scope == "local" {
        rebuild_browse_views(ui, state);
        return;
    }
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all".to_string()
    };
    ui.set_library_hint("Memuat pustaka...".into());
    rt.spawn(async move {
        let (tracks_r, artists_r, albums_r) = tokio::join!(
            cli.list_tracks(&api_scope, &q, "", "", 400, 0),
            cli.list_artists(&api_scope, &q, 200),
            cli.list_albums(&api_scope, &q, "recent", 160, 0)
        );
        let res = match (tracks_r, artists_r, albums_r) {
            (Ok(tp), Ok(arp), Ok(alp)) => Ok((tp.tracks, arp.artists, alp.albums)),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e.to_string()),
        };
        post_ui(UiMsg::ServerLibrary(res));
    });
}

fn scan_local_music_async(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, prompt_perm: bool) {
    let (rt, store, enabled, mode, folder, skip_short, min_secs) = {
        let s = state.borrow();
        (
            s.rt.clone(),
            s.store.clone(),
            s.settings.local_music_enabled,
            s.settings.local_music_mode.clone(),
            s.settings.local_music_folder.clone(),
            s.settings.local_skip_short_enabled,
            s.settings.local_min_duration_secs,
        )
    };
    if !enabled {
        ui.set_local_scan_status("Musik lokal nonaktif.".into());
        return;
    }
    if !android_media::has_storage_permission() {
        if prompt_perm {
            android_media::request_storage_permission();
        }
        ui.set_local_scan_status(
            "Izin penyimpanan audio belum diberikan — ketuk Izinkan lalu tekan Pindai ulang.".into(),
        );
        return;
    }

    let roots = if mode.eq_ignore_ascii_case("custom") {
        banksal_core::local_music::parse_custom_folders(&folder)
    } else {
        banksal_core::local_music::default_auto_music_dirs()
    };
    let effective_min = if skip_short { min_secs } else { 0 };
    ui.set_local_scan_status("Memindai file musik lokal...".into());

    rt.spawn_blocking(move || {
        let tracks = banksal_core::local_music::scan_local_music(&roots, effective_min, Some(&store));
        let mut covers = Vec::new();
        let mut seen = HashSet::new();
        for t in &tracks {
            if !t.cover_hash.is_empty() && seen.insert(t.cover_hash.clone()) {
                if let Ok(Some(path)) = store.read_or_write_cover(&t.cover_hash, None) {
                    if let Ok(bytes) = std::fs::read(path) {
                        if let Some(buf) = decode_pixel_buffer(&bytes) {
                            covers.push((t.cover_hash.clone(), buf));
                        }
                    }
                }
            }
        }
        let status = if tracks.is_empty() {
            if effective_min > 0 {
                format!("Tidak ditemukan file audio ≥ {effective_min} detik di folder terpilih.")
            } else {
                "Tidak ditemukan file audio di folder terpilih.".to_string()
            }
        } else if effective_min > 0 {
            format!("{} lagu lokal ditemukan (filter < {} dtk aktif).", tracks.len(), effective_min)
        } else {
            format!("{} lagu lokal ditemukan (semua durasi).", tracks.len())
        };
        post_ui(UiMsg::LocalScanned {
            tracks,
            covers,
            status,
        });
    });
}

fn open_artist(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, idx: usize) {
    let artist_item = state.borrow().visible_artists.get(idx).cloned();
    let Some(artist_item) = artist_item else { return };
    let artist_name = artist_item.artist.clone();

    let (cli, rt, scope, local_matches) = {
        let s = state.borrow();
        let locals: Vec<PlayerTrack> = s
            .local_tracks
            .iter()
            .filter(|t| t.artist.eq_ignore_ascii_case(&artist_name))
            .cloned()
            .collect();
        (s.client.clone(), s.rt.clone(), s.scope.clone(), locals)
    };

    ui.set_album_open(true);
    ui.set_album_title(artist_name.clone().into());
    ui.set_album_artist("Artis".into());
    ui.set_album_hint("Memuat lagu artis...".into());
    ui.set_album_tracks(ModelRc::new(VecModel::from(Vec::<TrackRowData>::new())));
    {
        let mut s = state.borrow_mut();
        s.detail_album = artist_name.clone();
        s.detail_artist = "Artis".to_string();
    }

    if scope == "local" || cli.is_none() {
        post_ui(UiMsg::AlbumDetail(Ok((
            artist_name,
            "Artis · Lokal".to_string(),
            local_matches,
        ))));
        return;
    }

    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all".to_string()
    };
    let cli = cli.unwrap();
    let name_req = artist_name.clone();
    rt.spawn(async move {
        let mut merged = match cli.list_tracks(&api_scope, "", &name_req, "", 300, 0).await {
            Ok(page) => page.tracks,
            Err(e) => {
                if !local_matches.is_empty() {
                    Vec::new()
                } else {
                    post_ui(UiMsg::AlbumDetail(Err(e.to_string())));
                    return;
                }
            }
        };
        if api_scope == "all" {
            merged.extend(local_matches);
        }
        post_ui(UiMsg::AlbumDetail(Ok((
            name_req,
            "Daftar lagu artis".to_string(),
            merged,
        ))));
    });
}

fn open_album(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, idx: usize) {
    let album = state.borrow().albums.get(idx).cloned();
    let Some(album) = album else { return };
    ui.set_album_open(true);
    ui.set_album_title(album.album.clone().into());
    ui.set_album_artist(album.artist.clone().into());
    ui.set_album_hint("Memuat daftar lagu...".into());
    ui.set_album_tracks(ModelRc::new(VecModel::from(Vec::<TrackRowData>::new())));
    {
        let mut s = state.borrow_mut();
        s.detail_album = album.album.clone();
        s.detail_artist = album.artist.clone();
    }

    if album.scope == "local" {
        let local_tracks: Vec<PlayerTrack> = state
            .borrow()
            .local_tracks
            .iter()
            .filter(|t| {
                t.album.eq_ignore_ascii_case(&album.album)
                    && t.artist.eq_ignore_ascii_case(&album.artist)
            })
            .cloned()
            .collect();
        post_ui(UiMsg::AlbumDetail(Ok((
            album.album,
            album.artist,
            local_tracks,
        ))));
        return;
    }

    let (cli, rt, scope) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone(), s.scope.clone())
    };
    let api_scope = if scope == "global" || scope == "personal" {
        scope
    } else {
        "all".to_string()
    };

    let (artist, name) = (album.artist.clone(), album.album.clone());
    rt.spawn(async move {
        let res = cli
            .album_detail(&artist, &name, &api_scope)
            .await
            .map(|d| (name, artist, d.tracks))
            .map_err(|e| e.to_string());
        post_ui(UiMsg::AlbumDetail(res));
    });
}

// ─── Pemutaran ─────────────────────────────────────────────────────────────

fn dedup_queue_with_target(tracks: Vec<PlayerTrack>, idx: usize) -> (Vec<PlayerTrack>, usize) {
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

fn play_track_at(
    ui: &MobileWindow,
    state: &Rc<RefCell<AppState>>,
    tracks: Vec<PlayerTrack>,
    idx: usize,
) {
    if tracks.is_empty() || idx >= tracks.len() {
        return;
    }
    let (tracks, idx) = dedup_queue_with_target(tracks, idx);
    let track = tracks[idx].clone();

    let (client, rt, store, audio, exclusive) = {
        let mut s = state.borrow_mut();
        s.queue = tracks.clone();
        s.queue_index = Some(idx);
        s.auto_advancing = false;
        (
            s.client.clone(),
            s.rt.clone(),
            s.store.clone(),
            s.audio.clone(),
            s.settings.exclusive_bit_perfect,
        )
    };
    android_media::set_queue_and_index(tracks, Some(idx));

    {
        let mut s = state.borrow_mut();
        s.lyrics.clear();
        s.plain_lyrics.clear();
        ui.set_cur_title(track.title.clone().into());
        ui.set_cur_artist(track.artist.to_uppercase().into());
        ui.set_favorite(track.favorite);
        ui.set_playing(true);
        ui.set_progress(0.0);
        ui.set_time_elapsed("00:00".into());
        ui.set_time_total(format_ms(track.duration_ms.max(0) as u64).into());
        ui.set_cur_cached(s.cached_ids.contains(&track.id));
        ui.set_cur_quality_badge(track.quality_label().into());
        ui.set_cur_is_hires(track.is_hi_res());
        ui.set_cur_spec_detail(
            format!("{} · {}", track.sample_format_text(), track.codec.to_uppercase()).into(),
        );
        ui.set_queue_tracks(build_track_model(&s, &s.queue));
        ui.set_plain_lyrics("".into());
        ui.set_lyric_lines(ModelRc::new(VecModel::from(Vec::<LyricRowData>::new())));
        ui.set_active_lyric_index(-1);
        ui.set_status_text("".into());
        sync_audio_telemetry(ui, &s.audio.snapshot());
        sync_current_cover(ui, &s);
        refresh_all_active_views(ui, &s);
    }

    if let Some(local_raw) = track.id.strip_prefix("local::") {
        let path = std::path::PathBuf::from(local_raw);
        let tid = track.id.clone();
        let path_lyr = path.clone();
        rt.spawn_blocking(move || {
            if let Some((lines, text)) = banksal_core::local_music::read_local_track_lyrics(&path_lyr) {
                post_ui(UiMsg::Lyrics {
                    track_id: tid,
                    lines,
                    text,
                });
            }
        });
        audio.play_at(
            AudioInput::LocalFile {
                path,
                codec_hint: track.codec.clone(),
            },
            None,
            exclusive,
            0,
        );
        android_media::push_notification_update(true);
        return;
    }

    if let Some(c) = client.clone() {
        let tid = track.id.clone();
        rt.spawn(async move {
            if let Ok(lyr) = c.track_lyrics(&tid).await {
                post_ui(UiMsg::Lyrics {
                    track_id: tid,
                    lines: lyr.lines,
                    text: lyr.text,
                });
            }
        });
    }

    if let Ok(Some(local)) = store.get_cached_track_path(&track.id) {
        audio.play_at(
            AudioInput::LocalFile {
                path: local,
                codec_hint: track.codec.clone(),
            },
            None,
            exclusive,
            0,
        );
    } else if let Some(c) = client {
        let (tid, codec) = (track.id.clone(), track.codec.clone());
        let c_stream = c.clone();
        rt.spawn(async move {
            match c_stream.track_stream(&tid).await {
                Ok(stream) => {
                    let url = c_stream.resolve_asset_url(&stream.url);
                    audio.play_at(AudioInput::HttpUrl { url, codec_hint: codec }, None, exclusive, 0);
                }
                Err(err) => post_ui(UiMsg::Error(format!("Gagal memutar: {err}"))),
            }
        });
        let c_hist = c;
        let (tid, dur) = (track.id.clone(), track.duration_ms);
        rt.spawn(async move {
            let _ = c_hist.record_history(&tid, dur).await;
        });
    }
    android_media::push_notification_update(true);
}

fn toggle_play(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let (snap, queued, idx) = {
        let s = state.borrow();
        (s.audio.snapshot(), s.queue.clone(), s.queue_index)
    };
    match snap.status {
        PlaybackStatus::Playing => {
            state.borrow().audio.pause();
            ui.set_playing(false);
            android_media::push_notification_update(true);
        }
        PlaybackStatus::Paused | PlaybackStatus::Loading => {
            state.borrow().audio.resume();
            ui.set_playing(true);
            android_media::push_notification_update(true);
        }
        _ => {
            if let Some(i) = idx {
                play_track_at(ui, state, queued, i);
            }
        }
    }
}

fn advance_queue(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, delta: isize) {
    let (queue, next) = {
        let s = state.borrow();
        let len = s.queue.len();
        if len == 0 {
            return;
        }
        let cur = s.queue_index.unwrap_or(0);
        let target = if s.shuffle_on {
            // Pilih acak selain lagu aktif bila ada lebih dari satu lagu.
            let mut pick = cur;
            if len > 1 {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                pick = seed % len;
                if pick == cur {
                    pick = (pick + 1) % len;
                }
            }
            pick
        } else if delta >= 0 {
            let nxt = cur as isize + delta;
            if nxt >= len as isize {
                if s.repeat_on {
                    0
                } else {
                    return;
                }
            } else {
                nxt as usize
            }
        } else {
            let prv = cur as isize + delta;
            if prv < 0 {
                0
            } else {
                prv as usize
            }
        };
        (s.queue.clone(), target)
    };
    play_track_at(ui, state, queue, next);
}

fn toggle_favorite(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, track_id: &str, target: bool) {
    let (cli, rt) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone())
    };
    let id = track_id.to_string();
    let _ = ui;
    rt.spawn(async move {
        let res = cli
            .set_favorite(&id, target)
            .await
            .map(|_| (id, target))
            .map_err(|e| e.to_string());
        post_ui(UiMsg::Favorite(res));
    });
}

fn toggle_cache(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, track: PlayerTrack) {
    let already = state.borrow().cached_ids.contains(&track.id);
    if already {
        {
            let s = state.borrow();
            let _ = s.store.remove_cached_track(&track.id);
        }
        {
            let mut s = state.borrow_mut();
            s.cached_ids.remove(&track.id);
            s.offline.retain(|c| c.track.id != track.id);
        }
        ui.set_cur_cached(false);
        refresh_offline_ui(ui, &state.borrow());
        return;
    }

    let (cli, rt, store) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone(), s.store.clone())
    };
    ui.set_library_hint(format!("Mengunduh {}...", track.title).into());
    rt.spawn(async move {
        let res = async {
            let stream = cli.track_stream(&track.id).await?;
            let bytes = cli.download_stream_bytes(&stream).await?;
            store.store_cached_audio(&track, &bytes)?;
            Ok::<_, anyhow::Error>(track)
        }
        .await
        .map_err(|e| e.to_string());
        post_ui(UiMsg::Cached(res));
    });
}

fn sync_current_cover(ui: &MobileWindow, state: &AppState) {
    if let Some(t) = state.current_track() {
        if let Some(img) = state.covers.get(&t.cover_hash) {
            ui.set_cur_cover(img.clone());
            ui.set_has_cover(true);
            return;
        }
    }
    ui.set_has_cover(false);
}

// ─── Timer UI ──────────────────────────────────────────────────────────────

fn start_tick_timer(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let timer = Timer::default();
    let ui_w = ui.as_weak();
    let st = state.clone();

    timer.start(TimerMode::Repeated, Duration::from_millis(400), move || {
        drain_ui_mailbox();
        let Some(u) = ui_w.upgrade() else { return };
        let snap = st.borrow().audio.snapshot();

        let dur_ms = snap.duration_ms.max(
            st.borrow()
                .current_track()
                .map(|t| t.duration_ms.max(0) as u64)
                .unwrap_or(0),
        );
        u.set_playing(snap.status == PlaybackStatus::Playing);
        u.set_time_elapsed(format_ms(snap.position_ms).into());
        u.set_time_total(format_ms(dur_ms).into());
        u.set_progress(if dur_ms > 0 {
            (snap.position_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        });
        sync_audio_telemetry(&u, &snap);
        if let Some(err) = snap.last_error.clone() {
            u.set_status_text(err.into());
        }

        if !st.borrow().lyrics.is_empty() {
            let s = st.borrow();
            let (model, active_idx) = build_lyric_model(&s.lyrics, snap.position_ms as i64);
            u.set_lyric_lines(model);
            u.set_active_lyric_index(active_idx);
        }

        // Tema Otomatis: sinkronkan perubahan mode gelap/terang perangkat Android
        if st.borrow().settings.theme == ThemeMode::System {
            let sys_dark = android_media::is_system_dark_mode();
            if u.global::<Theme>().get_is_dark() != sys_dark {
                u.global::<Theme>().set_is_dark(sys_dark);
            }
        }
    });
    std::mem::forget(timer);
}

// ─── Sinkronisasi UI ───────────────────────────────────────────────────────

fn refresh_offline_ui(ui: &MobileWindow, state: &AppState) {
    let total_bytes: i64 = state.offline.iter().map(|c| c.size_bytes.max(0)).sum();
    ui.set_offline_summary(
        format!("{} FLAC · {}", state.offline.len(), format_bytes(total_bytes)).into(),
    );
    ui.set_offline_ratio((total_bytes as f32 / (2.0 * 1024.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0));
    ui.set_cache_dir(state.store.cache_dir_display().into());
    ui.set_offline_tracks(build_offline_model(state));
}

fn apply_theme_to_ui(ui: &MobileWindow, mode: ThemeMode) {
    let (is_dark, label) = match mode {
        ThemeMode::Dark => (true, "dark"),
        ThemeMode::Light => (false, "light"),
        ThemeMode::System => (android_media::is_system_dark_mode(), "system"),
    };
    ui.global::<Theme>().set_is_dark(is_dark);
    ui.set_theme_mode(label.into());
}

fn sync_settings_to_ui(ui: &MobileWindow, state: &AppState) {
    apply_theme_to_ui(ui, state.settings.theme);
    ui.set_bit_perfect(state.settings.exclusive_bit_perfect);
    ui.set_bit_perfect_app_volume(state.settings.bit_perfect_app_volume);
    ui.set_direct_dac_device(state.settings.direct_dac_device.clone().into());
    ui.set_channel_mode(state.settings.channel_mode.clone().into());
    ui.set_buffer_ms(state.settings.buffer_ms as i32);
    ui.set_replay_gain_mode(state.settings.replay_gain_mode.clone().into());
    ui.set_android_pcm_format(state.settings.android_pcm_format.clone().into());
    ui.set_android_perf_mode(state.settings.android_perf_mode.clone().into());
    ui.set_local_music_enabled(state.settings.local_music_enabled);
    ui.set_local_music_mode(state.settings.local_music_mode.clone().into());
    ui.set_local_music_folder(state.settings.local_music_folder.clone().into());
    ui.set_local_skip_short(state.settings.local_skip_short_enabled);
    ui.set_local_min_secs(state.settings.local_min_duration_secs as i32);
    ui.set_local_track_count(state.local_tracks.len() as i32);
    ui.set_volume(state.settings.volume);
    ui.set_muted(state.settings.muted);
    ui.set_gapless(state.settings.gapless_playback);
    ui.set_spin_disc(state.settings.spin_disc);
    ui.set_reduce_motion(state.settings.reduce_motion);
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    refresh_dac_devices(ui, state);
    apply_quota_ui(ui, &state.vault);
}

fn refresh_dac_devices(ui: &MobileWindow, state: &AppState) {
    let cur = state.settings.direct_dac_device.trim();
    let mut rows = vec![DacDeviceRowData {
        hw_id: "auto".into(),
        name: "Otomatis (Prioritas USB DAC)".into(),
        subtitle: "Pilih USB DAC otomatis bila terhubung".into(),
        rates_label: "Auto".into(),
        is_usb: false,
        selected: cur.is_empty() || cur.eq_ignore_ascii_case("auto"),
    }];
    for d in AudioEngine::list_dac_devices() {
        let selected = cur.eq_ignore_ascii_case(&d.hw_id);
        rows.push(DacDeviceRowData {
            hw_id: d.hw_id.into(),
            name: d.name.into(),
            subtitle: d.subtitle.into(),
            rates_label: d.rates_label.into(),
            is_usb: d.is_usb,
            selected,
        });
    }
    ui.set_dac_devices(ModelRc::new(VecModel::from(rows)));
}

fn apply_quota_ui(ui: &MobileWindow, quota: &VaultQuota) {
    ui.set_vault_tier(
        if quota.tier.is_empty() {
            "free".to_string()
        } else {
            quota.tier.clone()
        }
        .into(),
    );
    ui.set_vault_usage(
        format!(
            "{} / {}",
            format_bytes(quota.used_bytes),
            format_bytes(quota.quota_bytes)
        )
        .into(),
    );
    ui.set_vault_ratio(if quota.quota_bytes > 0 {
        (quota.used_bytes as f32 / quota.quota_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    });
}

// ─── Kotak surat: penerapan pesan ─────────────────────────────────────────

fn drain_ui_mailbox() {
    let msgs: Vec<UiMsg> = {
        let Ok(mut q) = UI_MAILBOX.lock() else { return };
        q.drain(..).collect()
    };
    if msgs.is_empty() {
        return;
    }

    UI_CTX.with(|cell| {
        let borrow = cell.borrow();
        let Some(ctx) = borrow.as_ref() else { return };
        let Some(ui) = ctx.ui.upgrade() else { return };
        let state = ctx.state.clone();

        for msg in msgs {
            handle_ui_msg(&ui, &state, msg);
        }
    });
}

fn handle_ui_msg(ui: &MobileWindow, state: &Rc<RefCell<AppState>>, msg: UiMsg) {
    match msg {
        UiMsg::LoginDone(res) | UiMsg::SessionRestored(res) => match *res {
            Ok((client, acct)) => apply_session(ui, state, client, acct),
            Err(err) => {
                ui.set_busy(false);
                ui.set_logged_in(false);
                ui.set_status_text(err.into());
            }
        },
        UiMsg::ServerLibrary(res) => match res {
            Ok((tracks, artists, albums)) => {
                let mut hashes: Vec<String> = Vec::new();
                for t in &tracks {
                    if !t.cover_hash.is_empty() && !hashes.contains(&t.cover_hash) {
                        hashes.push(t.cover_hash.clone());
                    }
                }
                for a in &albums {
                    if !a.cover_hash.is_empty() && !hashes.contains(&a.cover_hash) {
                        hashes.push(a.cover_hash.clone());
                    }
                }
                {
                    let mut s = state.borrow_mut();
                    s.server_tracks = tracks;
                    s.server_artists = artists;
                    s.server_albums = albums;
                }
                rebuild_browse_views(ui, state);
                prefetch_covers(state, hashes);
            }
            Err(err) => {
                ui.set_library_hint(format!("Gagal memuat pustaka: {err}").into());
                rebuild_browse_views(ui, state);
            }
        },
        UiMsg::LocalScanned {
            tracks,
            covers,
            status,
        } => {
            let count = tracks.len() as i32;
            {
                let mut s = state.borrow_mut();
                for (hash, buf) in covers {
                    s.covers.insert(hash, Image::from_rgba8(buf));
                }
                s.local_tracks = tracks;
            }
            ui.set_local_track_count(count);
            ui.set_local_scan_status(status.into());
            rebuild_browse_views(ui, state);
        }
        UiMsg::AlbumDetail(res) => match res {
            Ok((album, artist, tracks)) => {
                {
                    let mut s = state.borrow_mut();
                    s.detail_album = album.clone();
                    s.detail_artist = artist.clone();
                    s.detail_tracks = tracks.clone();
                }
                ui.set_album_title(album.into());
                ui.set_album_artist(artist.into());
                ui.set_album_hint(format!("{} lagu", tracks.len()).into());
                ui.set_album_tracks(build_track_model(&state.borrow(), &tracks));
                let hashes: Vec<String> = tracks
                    .iter()
                    .map(|t| t.cover_hash.clone())
                    .filter(|h| !h.is_empty())
                    .collect();
                prefetch_covers(state, hashes);
            }
            Err(err) => ui.set_album_hint(format!("Gagal memuat album: {err}").into()),
        },
        UiMsg::Covers(batch) => {
            let mut hashes_ready = Vec::new();
            let mut s = state.borrow_mut();
            for (hash, buf) in batch {
                hashes_ready.push(hash.clone());
                s.covers.insert(hash, Image::from_rgba8(buf));
            }
            sync_current_cover(ui, &s);
            refresh_all_active_views(ui, &s);
            drop(s);
            for h in hashes_ready {
                android_media::notify_cover_ready(&h);
            }
        }
        UiMsg::Cached(res) => match res {
            Ok(track) => {
                ui.set_library_hint(format!("{} tersimpan untuk offline.", track.title).into());
                reload_offline(state);
                ui.set_cur_cached(true);
                refresh_offline_ui(ui, &state.borrow());
                refresh_album_tracks(ui, state);
            }
            Err(err) => ui.set_library_hint(format!("Gagal menyimpan offline: {err}").into()),
        },
        UiMsg::Favorite(res) => match res {
            Ok((id, fav)) => {
                {
                    let mut s = state.borrow_mut();
                    for t in s.detail_tracks.iter_mut() {
                        if t.id == id {
                            t.favorite = fav;
                        }
                    }
                    for t in s.queue.iter_mut() {
                        if t.id == id {
                            t.favorite = fav;
                        }
                    }
                    let is_current = s.current_track().map(|t| t.id == id).unwrap_or(false);
                    if is_current {
                        ui.set_favorite(fav);
                    }
                }
                refresh_album_tracks(ui, state);
            }
            Err(err) => ui.set_status_text(format!("Gagal memperbarui favorit: {err}").into()),
        },
        UiMsg::Quota(quota) => {
            if let Some(q) = quota {
                state.borrow_mut().vault = q.clone();
                apply_quota_ui(ui, &q);
            }
        }
        UiMsg::Lyrics {
            track_id,
            lines,
            text,
        } => {
            let matches_cur = state
                .borrow()
                .current_track()
                .map(|t| t.id == track_id)
                .unwrap_or(false);
            if matches_cur {
                let mut s = state.borrow_mut();
                s.lyrics = lines;
                s.plain_lyrics = text;
                let pos_ms = s.audio.snapshot().position_ms as i64;
                ui.set_plain_lyrics(s.plain_lyrics.clone().into());
                let (model, active_idx) = build_lyric_model(&s.lyrics, pos_ms);
                ui.set_lyric_lines(model);
                ui.set_active_lyric_index(active_idx);
            }
        }
        UiMsg::Error(err) => ui.set_status_text(err.into()),
        UiMsg::DebouncedSearch(epoch) => {
            if state.borrow().search_epoch == epoch {
                rebuild_browse_views(ui, state);
                if state.borrow().scope != "local" {
                    load_library(ui, state);
                }
            }
        }
        UiMsg::BgEvent(ev) => match ev {
            BgUiEvent::TrackChanged(new_idx) => {
                let (track_opt, client, rt) = {
                    let mut s = state.borrow_mut();
                    if new_idx < s.queue.len() {
                        s.queue_index = Some(new_idx);
                        s.auto_advancing = false;
                        s.lyrics.clear();
                        s.plain_lyrics.clear();
                        (Some(s.queue[new_idx].clone()), s.client.clone(), s.rt.clone())
                    } else {
                        (None, None, s.rt.clone())
                    }
                };
                if let Some(track) = track_opt {
                    let s = state.borrow();
                    ui.set_cur_title(track.title.clone().into());
                    ui.set_cur_artist(track.artist.to_uppercase().into());
                    ui.set_favorite(track.favorite);
                    ui.set_playing(true);
                    ui.set_progress(0.0);
                    ui.set_time_elapsed("00:00".into());
                    ui.set_time_total(format_ms(track.duration_ms.max(0) as u64).into());
                    ui.set_cur_cached(s.cached_ids.contains(&track.id));
                    ui.set_cur_quality_badge(track.quality_label().into());
                    ui.set_cur_is_hires(track.is_hi_res());
                    ui.set_cur_spec_detail(
                        format!("{} · {}", track.sample_format_text(), track.codec.to_uppercase()).into(),
                    );
                    ui.set_queue_tracks(build_track_model(&s, &s.queue));
                    ui.set_plain_lyrics("".into());
                    ui.set_lyric_lines(ModelRc::new(VecModel::from(Vec::<LyricRowData>::new())));
                    ui.set_active_lyric_index(-1);
                    sync_current_cover(ui, &s);
                    refresh_all_active_views(ui, &s);
                    let cover_hash = track.cover_hash.clone();
                    drop(s);

                    if !cover_hash.is_empty() {
                        prefetch_covers(state, vec![cover_hash]);
                    }
                    if let Some(local_raw) = track.id.strip_prefix("local::") {
                        let path_lyr = std::path::PathBuf::from(local_raw);
                        let tid = track.id.clone();
                        rt.spawn_blocking(move || {
                            if let Some((lines, text)) =
                                banksal_core::local_music::read_local_track_lyrics(&path_lyr)
                            {
                                post_ui(UiMsg::Lyrics {
                                    track_id: tid,
                                    lines,
                                    text,
                                });
                            }
                        });
                    } else if let Some(c) = client {
                        let tid = track.id.clone();
                        rt.spawn(async move {
                            if let Ok(lyr) = c.track_lyrics(&tid).await {
                                post_ui(UiMsg::Lyrics {
                                    track_id: tid,
                                    lines: lyr.lines,
                                    text: lyr.text,
                                });
                            }
                        });
                    }
                }
            }
            BgUiEvent::PlayStateChanged(is_playing) => {
                ui.set_playing(is_playing);
            }
            BgUiEvent::Stopped => {
                ui.set_playing(false);
                ui.set_progress(0.0);
                ui.set_time_elapsed("00:00".into());
                refresh_all_active_views(ui, &state.borrow());
            }
            BgUiEvent::Error(err) => ui.set_status_text(err.into()),
        },
    }
}

fn reload_offline(state: &Rc<RefCell<AppState>>) {
    let mut s = state.borrow_mut();
    let entries = s.store.list_cached_tracks().unwrap_or_default();
    s.cached_ids = entries.iter().map(|c| c.track.id.clone()).collect();
    s.offline = entries;
}

fn refresh_album_tracks(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let tracks = state.borrow().detail_tracks.clone();
    ui.set_album_tracks(build_track_model(&state.borrow(), &tracks));
}

fn prefetch_covers(state: &Rc<RefCell<AppState>>, hashes: Vec<String>) {
    let (cli, rt, store, missing) = {
        let mut s = state.borrow_mut();
        let Some(c) = s.client.clone() else { return };
        let mut todo = Vec::new();
        for h in hashes {
            if h.is_empty() || s.covers.contains_key(&h) || todo.contains(&h) {
                continue;
            }
            if let Ok(Some(path)) = s.store.read_or_write_cover(&h, None) {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Some(buf) = decode_pixel_buffer(&bytes) {
                        s.covers.insert(h.clone(), Image::from_rgba8(buf));
                        continue;
                    }
                }
            }
            todo.push(h);
        }
        (c, s.rt.clone(), s.store.clone(), todo)
    };
    if missing.is_empty() {
        return;
    }
    rt.spawn(async move {
        let mut batch = Vec::new();
        for h in missing.into_iter().take(30) {
            if let Ok(bytes) = cli.fetch_cover_bytes(&h).await {
                let _ = store.read_or_write_cover(&h, Some(&bytes));
                if let Some(buf) = decode_pixel_buffer(&bytes) {
                    batch.push((h, buf));
                }
            }
        }
        if !batch.is_empty() {
            post_ui(UiMsg::Covers(batch));
        }
    });
}

// ─── Model Slint & Penggabungan Pustaka Server + Lokal ─────────────────────

fn rebuild_browse_views(ui: &MobileWindow, state: &Rc<RefCell<AppState>>) {
    let mut s = state.borrow_mut();
    let scope = s.scope.clone();
    let q = s.query.trim().to_ascii_lowercase();

    let matches_q = |title: &str, artist: &str, album: &str| -> bool {
        if q.is_empty() {
            return true;
        }
        title.to_ascii_lowercase().contains(&q)
            || artist.to_ascii_lowercase().contains(&q)
            || album.to_ascii_lowercase().contains(&q)
    };

    let filtered_local: Vec<PlayerTrack> = if s.settings.local_music_enabled {
        s.local_tracks
            .iter()
            .filter(|t| matches_q(&t.title, &t.artist, &t.album))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    // 1. Daftar Lagu Satuan (default tab Jelajah)
    let mut tracks: Vec<PlayerTrack> = Vec::new();
    if scope != "local" {
        tracks.extend(
            s.server_tracks
                .iter()
                .filter(|t| matches_q(&t.title, &t.artist, &t.album))
                .cloned(),
        );
    }
    if scope == "local" || scope == "all" {
        tracks.extend(filtered_local.clone());
    }

    // 2. Bangun ringkasan Album & Artis dari file lokal
    let mut local_album_map: HashMap<(String, String), AlbumSummary> = HashMap::new();
    let mut local_artist_map: HashMap<String, (ArtistSummary, HashSet<String>)> = HashMap::new();
    for t in &filtered_local {
        let a_key = (t.artist.to_ascii_lowercase(), t.album.to_ascii_lowercase());
        let alb = local_album_map.entry(a_key).or_insert_with(|| AlbumSummary {
            album: t.album.clone(),
            artist: t.artist.clone(),
            year: t.year,
            cover_hash: t.cover_hash.clone(),
            track_count: 0,
            duration_ms: 0,
            scope: "local".to_string(),
            ..Default::default()
        });
        alb.track_count += 1;
        alb.duration_ms += t.duration_ms.max(0);
        if alb.cover_hash.is_empty() && !t.cover_hash.is_empty() {
            alb.cover_hash = t.cover_hash.clone();
        }

        let art_key = t.artist.to_ascii_lowercase();
        let entry = local_artist_map.entry(art_key).or_insert_with(|| {
            (
                ArtistSummary {
                    artist: t.artist.clone(),
                    album_count: 0,
                    track_count: 0,
                    cover_hash: t.cover_hash.clone(),
                    ..Default::default()
                },
                HashSet::new(),
            )
        });
        entry.0.track_count += 1;
        entry.1.insert(t.album.to_ascii_lowercase());
        entry.0.album_count = entry.1.len() as i64;
        if entry.0.cover_hash.is_empty() && !t.cover_hash.is_empty() {
            entry.0.cover_hash = t.cover_hash.clone();
        }
    }

    // 3. Gabungkan daftar Album
    let mut albums: Vec<AlbumSummary> = Vec::new();
    if scope != "local" {
        albums.extend(
            s.server_albums
                .iter()
                .filter(|a| matches_q("", &a.artist, &a.album))
                .cloned(),
        );
    }
    if scope == "local" || scope == "all" {
        let mut locals: Vec<AlbumSummary> = local_album_map.into_values().collect();
        locals.sort_by(|a, b| a.album.to_lowercase().cmp(&b.album.to_lowercase()));
        albums.extend(locals);
    }

    // 4. Gabungkan daftar Artis
    let mut artist_map: HashMap<String, ArtistSummary> = HashMap::new();
    if scope != "local" {
        for a in &s.server_artists {
            if matches_q("", &a.artist, "") {
                artist_map.insert(a.artist.to_ascii_lowercase(), a.clone());
            }
        }
    }
    if scope == "local" || scope == "all" {
        for (k, (la, _)) in local_artist_map {
            if let Some(existing) = artist_map.get_mut(&k) {
                existing.track_count += la.track_count;
                existing.album_count += la.album_count;
                if existing.cover_hash.is_empty() {
                    existing.cover_hash = la.cover_hash;
                }
            } else {
                artist_map.insert(k, la);
            }
        }
    }
    let mut artists: Vec<ArtistSummary> = artist_map.into_values().collect();
    artists.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()));

    let hint = match s.browse_tab.as_str() {
        "artists" if artists.is_empty() => {
            if scope == "local" {
                "Belum ada artis lokal. Periksa izin penyimpanan atau pindai di Setelan → Musik Lokal."
            } else {
                "Belum ada artis pada filter ini."
            }
        }
        "albums" if albums.is_empty() => {
            if scope == "local" {
                "Belum ada album lokal. Periksa folder musik di Setelan → Musik Lokal."
            } else {
                "Belum ada album pada filter ini."
            }
        }
        _ if tracks.is_empty() => {
            if scope == "local" {
                "Belum ada musik lokal terdeteksi. Buka Setelan → Musik Lokal untuk memindai."
            } else {
                "Belum ada lagu pada filter ini."
            }
        }
        _ => "",
    };

    s.visible_tracks = tracks;
    s.visible_artists = artists;
    s.albums = albums;
    ui.set_library_hint(hint.into());
    refresh_all_active_views(ui, &s);
}

fn refresh_all_active_views(ui: &MobileWindow, state: &AppState) {
    refresh_browse_tracks_model(ui, state);
    refresh_artist_model(ui, state);
    refresh_album_model(ui, state);
    if !state.detail_tracks.is_empty() {
        ui.set_album_tracks(build_track_model(state, &state.detail_tracks));
    }
    ui.set_offline_tracks(build_offline_model(state));
}

fn refresh_browse_tracks_model(ui: &MobileWindow, state: &AppState) {
    let active_id = state.current_track().map(|t| t.id.as_str());
    let rows: Vec<MobileTrackRowData> = state
        .visible_tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let img = state.covers.get(&t.cover_hash).cloned();
            MobileTrackRowData {
                index: i as i32,
                id: t.id.clone().into(),
                title: t.title.clone().into(),
                artist: t.artist.clone().into(),
                album: t.album.clone().into(),
                duration_str: format_ms(t.duration_ms.max(0) as u64).into(),
                spec: t.short_spec().into(),
                scope: t.scope.clone().into(),
                favorite: t.favorite,
                cached: state.cached_ids.contains(&t.id),
                active: active_id == Some(t.id.as_str()),
                has_cover: img.is_some(),
                cover: img.unwrap_or_default(),
            }
        })
        .collect();
    ui.set_browse_tracks(ModelRc::new(VecModel::from(rows)));
}

fn refresh_artist_model(ui: &MobileWindow, state: &AppState) {
    let cur_artist = state.current_track().map(|t| t.artist.as_str());
    let rows: Vec<MobileArtistRowData> = state
        .visible_artists
        .iter()
        .map(|a| {
            let img = state.covers.get(&a.cover_hash).cloned();
            let is_active = cur_artist
                .map(|ca| ca.eq_ignore_ascii_case(&a.artist))
                .unwrap_or(false);
            MobileArtistRowData {
                artist: a.artist.clone().into(),
                subtitle: format!("{} album · {} lagu", a.album_count.max(1), a.track_count).into(),
                scope: state.scope.clone().into(),
                has_cover: img.is_some(),
                cover: img.unwrap_or_default(),
                active: is_active,
            }
        })
        .collect();
    ui.set_artists(ModelRc::new(VecModel::from(rows)));
}

fn refresh_album_model(ui: &MobileWindow, state: &AppState) {
    let cur = state.current_track();
    let rows: Vec<MobileAlbumCardData> = state
        .albums
        .iter()
        .map(|a| {
            let img = state.covers.get(&a.cover_hash).cloned();
            let is_active = cur
                .map(|t| {
                    t.album.eq_ignore_ascii_case(&a.album)
                        && t.artist.eq_ignore_ascii_case(&a.artist)
                })
                .unwrap_or(false);
            MobileAlbumCardData {
                album: a.album.clone().into(),
                artist: a.artist.clone().into(),
                year: a.year,
                spec: if a.scope == "personal" {
                    "Vault".to_string()
                } else if a.scope == "local" {
                    "Lokal".to_string()
                } else {
                    a.track_count.to_string() + " lagu"
                }
                .into(),
                scope: a.scope.clone().into(),
                track_count: a.track_count as i32,
                has_cover: img.is_some(),
                cover: img.unwrap_or_default(),
                active: is_active,
            }
        })
        .collect();
    ui.set_albums(ModelRc::new(VecModel::from(rows)));
}

fn build_track_model(state: &AppState, list: &[PlayerTrack]) -> ModelRc<TrackRowData> {
    let active_id = state.current_track().map(|t| t.id.clone());
    let rows: Vec<TrackRowData> = list
        .iter()
        .enumerate()
        .map(|(i, t)| TrackRowData {
            index: i as i32,
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            album: t.album.clone().into(),
            duration_str: format_ms(t.duration_ms.max(0) as u64).into(),
            spec: t.short_spec().into(),
            scope: t.scope.clone().into(),
            favorite: t.favorite,
            cached: state.cached_ids.contains(&t.id),
            active: active_id.as_deref() == Some(t.id.as_str()),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_offline_model(state: &AppState) -> ModelRc<TrackRowData> {
    let active_id = state.current_track().map(|t| t.id.clone());
    let rows: Vec<TrackRowData> = state
        .offline
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let t = &entry.track;
            TrackRowData {
                index: i as i32,
                id: t.id.clone().into(),
                title: t.title.clone().into(),
                artist: t.artist.clone().into(),
                album: t.album.clone().into(),
                duration_str: format_bytes(entry.size_bytes).into(),
                spec: t.short_spec().into(),
                scope: t.scope.clone().into(),
                favorite: t.favorite,
                cached: true,
                active: active_id.as_deref() == Some(t.id.as_str()),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn decode_pixel_buffer(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        w,
        h,
    ))
}

fn format_ms(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn format_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

fn format_khz(hz: u32) -> String {
    if hz == 0 {
        return "—".to_string();
    }
    let khz = hz as f64 / 1000.0;
    if (khz - khz.round()).abs() < 0.05 {
        format!("{} kHz", khz.round() as i32)
    } else {
        format!("{:.1} kHz", khz)
    }
}

fn sync_audio_telemetry(ui: &MobileWindow, snap: &AudioSnapshot) {
    let dev = if snap.output_device.trim().is_empty() {
        "Default Output".to_string()
    } else {
        snap.output_device.clone()
    };
    let api = if snap.output_api.trim().is_empty() {
        "AAudio".to_string()
    } else {
        snap.output_api.clone()
    };
    ui.set_cur_dac(format!("{api} · {dev}").into());
    ui.set_cur_bit_perfect_active(snap.bit_perfect_active);

    let active = matches!(
        snap.status,
        PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
    );
    let src_khz = format_khz(snap.sample_rate);
    let out_khz = format_khz(snap.output_sample_rate);
    let status_label = if !active {
        "Idle".to_string()
    } else if snap.bit_perfect_active {
        "Bit-Perfect 1:1".to_string()
    } else if snap.direct_exclusive_active {
        "Exclusive (Resampled)".to_string()
    } else if snap.resampling {
        "Shared · Resampled".to_string()
    } else {
        "Shared".to_string()
    };

    ui.set_pipe_status(status_label.clone().into());
    ui.set_pipe_reason(if active {
        snap.bit_perfect_reason.clone().into()
    } else {
        "Putar lagu untuk memeriksa jalur Bit-Perfect & bypass mixer Android.".into()
    });
    ui.set_pipe_source(if active {
        format!(
            "{} · {}-bit / {} · {}ch",
            snap.codec_name.to_uppercase(),
            snap.source_bit_depth,
            src_khz,
            snap.channels
        )
        .into()
    } else {
        "—".into()
    });
    ui.set_pipe_bitrate(if active && snap.pcm_data_rate_kbps > 0 {
        format!("{} kbps (PCM Uncompressed)", snap.pcm_data_rate_kbps).into()
    } else {
        "—".into()
    });
    ui.set_pipe_output(if active {
        format!("{api} · {dev} · {out_khz} · {}", snap.output_format).into()
    } else {
        format!("{api} · {dev}").into()
    });
    ui.set_pipe_resampling(if !active {
        "—".into()
    } else if snap.resampling {
        format!("Ya ({src_khz} → {out_khz})").into()
    } else {
        format!("Tidak (1:1 Native {out_khz})").into()
    });
    ui.set_pipe_mixer(if active {
        snap.os_mixer_status.clone().into()
    } else {
        "—".into()
    });
    ui.set_pipe_volume(if active {
        snap.volume_status.clone().into()
    } else {
        "—".into()
    });
    ui.set_pipe_buffer(if active {
        if snap.buffer_frames > 0 {
            format!("{} ms ({} frames)", snap.buffer_ms, snap.buffer_frames).into()
        } else {
            format!("{} ms", snap.buffer_ms).into()
        }
    } else {
        format!("{} ms", snap.buffer_ms).into()
    });
    ui.set_cur_pipeline_detail(format!("{api} ({dev}) · {out_khz} · {status_label}").into());
}

fn build_lyric_model(lines: &[LyricLine], pos_ms: i64) -> (ModelRc<LyricRowData>, i32) {
    let mut active_idx: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if line.time_ms <= pos_ms {
            active_idx = Some(i);
        }
    }
    let rows: Vec<LyricRowData> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| LyricRowData {
            time_ms: l.time_ms as i32,
            text: l.text.clone().into(),
            active: active_idx == Some(i),
        })
        .collect();
    (
        ModelRc::new(VecModel::from(rows)),
        active_idx.map(|i| i as i32).unwrap_or(-1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> PlayerTrack {
        PlayerTrack {
            id: id.to_string(),
            title: format!("Track {id}"),
            ..Default::default()
        }
    }

    #[test]
    fn dedup_queue_keeps_target_index() {
        let tracks = vec![track("a"), track("b"), track("a"), track("c")];
        let (unique, idx) = dedup_queue_with_target(tracks, 2);
        assert_eq!(unique.len(), 3);
        assert_eq!(unique[idx].id, "a");
    }

    #[test]
    fn format_bytes_is_human_readable() {
        assert_eq!(format_bytes(0), "0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn format_ms_pads_minutes_and_seconds() {
        assert_eq!(format_ms(0), "00:00");
        assert_eq!(format_ms(65_000), "01:05");
    }
}