use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use banksal_core::{
    audio::format_hz_khz,
    eq::{parse_autoeq_txt, EqConfig},
    lyrics::{
        clean_lyric_lines, clean_plain_lyrics, fetch_lyrics_from_provider, fetch_online_lyrics,
    },
    AlbumSummary, AppSettings, AudioEngine, AudioInput, AudioSnapshot, BanksalClient, HistoryItem,
    LocalStore, LyricLine, OutputDeviceProfile, PlaybackSessionSnapshot, PlaybackStatus, PlayerTrack,
    PlaylistSummary, ProfileStatsResponse, SavedAccount, ThemeMode, TrackMetaOverride, UserInfo,
    VaultQuota, normalize_tier,
};
mod media;
mod tray;

use media::{OsMediaCmd, OsMediaController};
use slint::{
    CloseRequestResponse, ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer,
    SharedString, Timer, TimerMode, VecModel, Weak,
};
use tokio::runtime::Runtime;
use tray::{TrayCmd, TrayController, TraySnapshot};

slint::include_modules!();

enum UiMsg {
    LoginFinished(Result<(BanksalClient, SavedAccount), String>),
    ProfileDataLoaded {
        favorites: Option<Vec<PlayerTrack>>,
        playlists: Option<Vec<PlaylistSummary>>,
        history: Option<Vec<HistoryItem>>,
        stats: Option<ProfileStatsResponse>,
        stats_capped: bool,
        quota: Option<VaultQuota>,
    },
    ProfileLoaded {
        profile: Result<UserInfo, String>,
        avatar: Option<SharedPixelBuffer<Rgba8Pixel>>,
        message: Option<String>,
    },
    ProfileMessage(String),
    VaultTracksLoaded(Result<Vec<PlayerTrack>, String>),
    VaultActionDone(String),
    AlbumsLoaded(Result<Vec<AlbumSummary>, String>),
    TracksLoaded(Result<Vec<PlayerTrack>, String>),
    AlbumDetailLoaded(Result<Vec<PlayerTrack>, String>),
    PlaylistTracksLoaded {
        id: String,
        name: String,
        tracks: Vec<PlayerTrack>,
    },
    PlaylistCreated(Result<PlaylistSummary, String>),
    PlaylistDeleted(Result<String, String>),
    PlayQueueLoaded(Result<Vec<PlayerTrack>, String>),
    CoversDecoded(Vec<(String, SharedPixelBuffer<Rgba8Pixel>)>),
    LyricsLoaded {
        track_id: String,
        lines: Vec<LyricLine>,
        text: String,
        source: String,
    },
    FavoriteToggled {
        track_id: String,
        favorite: bool,
    },
    LocalTracksLoaded(Vec<PlayerTrack>, String),
    OfflineCached(Result<PlayerTrack, String>),
    PlaybackFailed(String),
    Tray(TrayCmd),
    OsMedia(OsMediaCmd),
}

struct UiContext {
    ui: Weak<MainWindow>,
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
        let Some(u) = ctx.ui.upgrade() else { return };
        for msg in msgs {
            handle_ui_msg(&u, &ctx.state, msg);
        }
    });
}

struct AppState {
    rt: Arc<Runtime>,
    store: Arc<LocalStore>,
    audio: Arc<AudioEngine>,
    client: Option<BanksalClient>,
    settings: AppSettings,
    profile: Option<UserInfo>,
    avatar: Option<Image>,
    vault_tracks: Vec<PlayerTrack>,
    vault_selected: HashSet<String>,
    user_can_download: bool,
    account_id: String,
    lyric_offset_ms: i64,
    sleep_deadline: Option<Instant>,
    sleep_end_of_track: bool,
    sleep_label: String,
    last_status_text: String,
    status_ticks: u16,

    albums: Vec<AlbumSummary>,
    library_tracks: Vec<PlayerTrack>,
    local_tracks: Vec<PlayerTrack>,
    local_albums: Vec<AlbumSummary>,
    local_folder: String,
    library_tab: String,
    sort_mode: String,
    hi_res_only: bool,
    detail_tracks: Vec<PlayerTrack>,
    collection_tracks: Vec<PlayerTrack>,
    favorite_tracks: Vec<PlayerTrack>,
    history_tracks: Vec<PlayerTrack>,
    home_hires_tracks: Vec<PlayerTrack>,
    playlists: Vec<PlaylistSummary>,
    selected_playlist_id: String,
    offline_tracks: Vec<PlayerTrack>,
    vault_group_mode: String,
    vault_search: String,
    vault_expanded_artists: HashSet<String>,
    vault_expanded_albums: HashSet<String>,
    offline_group_mode: String,
    offline_search: String,
    offline_expanded_artists: HashSet<String>,
    offline_expanded_albums: HashSet<String>,
    top_song_tracks: Vec<PlayerTrack>,
    top_song_counts: Vec<usize>,
    queue: Vec<PlayerTrack>,
    queue_index: Option<usize>,

    lyrics: Vec<LyricLine>,
    plain_lyrics: String,
    lyrics_source: String,
    last_active_lyric_idx: i32,
    cached_ids: HashSet<String>,
    cover_cache: HashMap<String, Image>,
    active_scope: String,
    search_query: String,
    repeat_on: bool,
    shuffle_on: bool,
    shuffle_order: Vec<usize>,
    playback_gen: Arc<AtomicU64>,
    last_ended_gen: Option<u64>,
    disc_angle: f32,
    tray: TrayController,
    media: OsMediaController,
    window_visible: bool,
    last_tray_playing: bool,
    last_tray_track_id: String,
    last_media_status: PlaybackStatus,
    last_media_track_id: String,
    media_pos_ticks: u8,
}

impl AppState {
    fn new(
        rt: Arc<Runtime>,
        store: Arc<LocalStore>,
        settings: AppSettings,
        window: &slint::Window,
    ) -> Self {
        let audio = Arc::new(AudioEngine::start(settings.volume, settings.muted));
        audio.set_buffer_ms(settings.buffer_ms);
        audio.set_replay_gain_mode(&settings.replay_gain_mode);
        audio.set_channel_mode(&settings.channel_mode);
        audio.set_bit_perfect_app_volume(settings.bit_perfect_app_volume);
        audio.set_direct_dac_device(&settings.direct_dac_device);
        audio.set_stream_cache_enabled(settings.stream_cache_enabled);
        audio.set_stream_cache_prefetch_secs(settings.stream_prefetch_secs);
        audio.set_stream_cache_max_mb(settings.stream_cache_max_mb);
        audio.set_replay_gain_bypass_bit_perfect(settings.replay_gain_bypass_bit_perfect);
        audio.set_eq_config(eq_config_from_settings(&settings));
        let media = OsMediaController::start(window, |cmd| post_ui(UiMsg::OsMedia(cmd)));
        let tray = TrayController::spawn(
            &rt,
            TraySnapshot {
                playing: false,
                title: "Belum ada lagu diputar".into(),
                artist: "BANKSAL".into(),
                window_visible: true,
                background_playback: settings.background_playback,
            },
            |cmd| post_ui(UiMsg::Tray(cmd)),
        );
        let cached_ids = store
            .list_cached_tracks()
            .unwrap_or_default()
            .into_iter()
            .map(|c| c.track.id)
            .collect();

        Self {
            rt,
            store,
            audio,
            client: None,
            settings,
            profile: None,
            avatar: None,
            vault_tracks: Vec::new(),
            vault_selected: HashSet::new(),
            user_can_download: true,
            account_id: String::new(),
            lyric_offset_ms: 0,
            sleep_deadline: None,
            sleep_end_of_track: false,
            sleep_label: String::new(),
            last_status_text: String::new(),
            status_ticks: 0,
            albums: Vec::new(),
            library_tracks: Vec::new(),
            local_tracks: Vec::new(),
            local_albums: Vec::new(),
            local_folder: "~/Music".to_string(),
            library_tab: "albums".to_string(),
            sort_mode: "default".to_string(),
            hi_res_only: false,
            detail_tracks: Vec::new(),
            collection_tracks: Vec::new(),
            favorite_tracks: Vec::new(),
            history_tracks: Vec::new(),
            home_hires_tracks: Vec::new(),
            playlists: Vec::new(),
            selected_playlist_id: String::new(),
            offline_tracks: Vec::new(),
            vault_group_mode: "artist".to_string(),
            vault_search: String::new(),
            vault_expanded_artists: HashSet::new(),
            vault_expanded_albums: HashSet::new(),
            offline_group_mode: "artist".to_string(),
            offline_search: String::new(),
            offline_expanded_artists: HashSet::new(),
            offline_expanded_albums: HashSet::new(),
            top_song_tracks: Vec::new(),
            top_song_counts: Vec::new(),
            queue: Vec::new(),
            queue_index: None,
            lyrics: Vec::new(),
            plain_lyrics: String::new(),
            lyrics_source: String::new(),
            last_active_lyric_idx: -1,
            cached_ids,
            cover_cache: HashMap::new(),
            active_scope: "all".to_string(),
            search_query: String::new(),
            repeat_on: false,
            shuffle_on: false,
            shuffle_order: Vec::new(),
            playback_gen: Arc::new(AtomicU64::new(0)),
            last_ended_gen: None,
            disc_angle: 0.0,
            tray,
            media,
            window_visible: true,
            last_tray_playing: false,
            last_tray_track_id: String::new(),
            last_media_status: PlaybackStatus::Stopped,
            last_media_track_id: String::new(),
            media_pos_ticks: 0,
        }
    }

    fn current_track(&self) -> Option<&PlayerTrack> {
        self.queue_index.and_then(|i| self.queue.get(i))
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let rt = Arc::new(Runtime::new()?);
    let store = Arc::new(LocalStore::open_default()?);
    let settings = store.load_settings().unwrap_or_default();

    let ui = MainWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::new(
        rt.clone(),
        store.clone(),
        settings,
        ui.window(),
    )));

    UI_CTX.with(|cell| {
        *cell.borrow_mut() = Some(UiContext {
            ui: ui.as_weak(),
            state: state.clone(),
        });
    });

    sync_settings_to_ui(&ui, &state.borrow());
    refresh_accounts_and_cache_ui(&ui, &state.borrow());

    bind_callbacks(&ui, &state);
    start_ui_tick_timer(&ui, &state);

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.window().on_close_requested(move || {
            let bg = st.borrow().settings.background_playback;
            if bg {
                if let Some(u) = ui_w.upgrade() {
                    let _ = u.window().hide();
                }
                let mut s = st.borrow_mut();
                s.window_visible = false;
                sync_tray(&s);
                CloseRequestResponse::KeepWindowShown
            } else {
                st.borrow().audio.stop();
                let _ = slint::quit_event_loop();
                CloseRequestResponse::HideWindow
            }
        });
    }

    if let Ok(Some(acct)) = store.active_account() {
        connect_with_account(&ui, &state, acct);
    }

    ui.show()?;
    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn handle_ui_msg(ui: &MainWindow, state: &Rc<RefCell<AppState>>, msg: UiMsg) {
    match msg {
        UiMsg::LoginFinished(res) => {
            ui.set_login_busy(false);
            match res {
                Ok((cli, acct)) => {
                    reset_playback_state(ui, state);
                    state.borrow_mut().client = Some(cli);
                    ui.set_logged_in(true);
                    ui.set_show_add_account(false);
                    ui.set_profile_username(acct.username.into());
                    ui.set_profile_subtitle(
                        format!("{} · {}", acct.server_url, acct.tier.to_uppercase()).into(),
                    );
                    refresh_accounts_and_cache_ui(ui, &state.borrow());
                    load_library_and_profile(ui, state);
                }
                Err(err) => ui.set_login_error(err.into()),
            }
        }
        UiMsg::ProfileLoaded {
            profile,
            avatar,
            message,
        } => {
            match profile {
                Ok(user) => {
                    let tier = normalize_tier(&user.tier);
                    let display = if user.display.trim().is_empty() {
                        user.username.clone()
                    } else {
                        user.display.clone()
                    };
                    state.borrow_mut().profile = Some(user.clone());
                    state.borrow_mut().user_can_download = user.can_download;
                    ui.set_profile_display_name(display.clone().into());
                    ui.set_profile_bio(user.bio.clone().into());
                    ui.set_profile_email(user.email.clone().into());
                    ui.set_profile_username(display.clone().into());
                    ui.set_profile_subtitle(
                        format!("@{} · {}", user.username, tier.to_uppercase()).into(),
                    );
                    ui.set_profile_tier_label(tier.to_uppercase().into());
                    ui.set_profile_tier_style(tier.clone().into());
                    ui.set_profile_is_owner(user.role.eq_ignore_ascii_case("owner"));
                    if let Some(buf) = avatar {
                        let img = Image::from_rgba8(buf);
                        state.borrow_mut().avatar = Some(img.clone());
                        ui.set_profile_avatar(img);
                        ui.set_has_profile_avatar(true);
                    } else if !user.avatar_url.trim().is_empty() {
                        // Avatar URL exists but bytes failed to load; keep initials fallback.
                    } else {
                        state.borrow_mut().avatar = None;
                        ui.set_has_profile_avatar(false);
                    }
                }
                Err(err) => {
                    ui.set_profile_status(format!("Gagal memuat profil: {err}").into());
                }
            }
            if let Some(msg) = message {
                ui.set_profile_status(msg.into());
            }
        }
        UiMsg::ProfileMessage(msg) => {
            ui.set_profile_status(msg.into());
            ui.set_status_text(ui.get_profile_status());
        }
        UiMsg::VaultTracksLoaded(res) => match res {
            Ok(mut tracks) => {
                let mut s = state.borrow_mut();
                let store = s.store.clone();
                store.apply_track_meta_overrides(&mut tracks);
                s.vault_tracks = tracks;
                let valid: HashSet<String> = s.vault_tracks.iter().map(|t| t.id.clone()).collect();
                s.vault_selected.retain(|id| valid.contains(id));
                s.vault_expanded_artists.clear();
                s.vault_expanded_albums.clear();
                ui.set_vault_selected_count(s.vault_selected.len() as i32);
                ui.set_vault_tracks(build_vault_model(&s));
                ui.set_vault_group_rows(build_vault_group_model(&s));
            }
            Err(err) => ui.set_status_text(format!("Gagal memuat Vault: {err}").into()),
        },
        UiMsg::VaultActionDone(msg) => {
            ui.set_profile_status(msg.clone().into());
            ui.set_status_text(msg.into());
            load_library_and_profile(ui, state);
        }
        UiMsg::ProfileDataLoaded {
            favorites,
            playlists,
            history,
            stats,
            stats_capped,
            quota,
        } => {
            let mut s = state.borrow_mut();
            let history_track_list: Option<Vec<PlayerTrack>> = history
                .as_ref()
                .map(|items| items.iter().map(|h| h.track.clone()).collect());
            if let Some(fav) = favorites {
                s.favorite_tracks = fav.clone();
                if s.selected_playlist_id.is_empty() {
                    s.collection_tracks = fav;
                    ui.set_collection_tracks(build_track_model(&s, &s.collection_tracks));
                }
            }
            if let Some(pls) = playlists {
                s.playlists = pls;
                ui.set_playlists(build_playlist_model(&s.playlists));
            }
            if let Some(hist) = history_track_list {
                s.history_tracks = hist;
            }
            if let Some(st) = stats {
                apply_profile_stats(ui, &mut s, &st, stats_capped);
            } else if let Some(hist) = history {
                apply_listening_stats(ui, &mut s, &hist);
                if s.history_tracks.is_empty() {
                    s.history_tracks = hist.into_iter().map(|h| h.track).collect();
                }
            }
            if let Some(q) = quota {
                let ratio = if q.quota_bytes > 0 {
                    (q.used_bytes as f32) / (q.quota_bytes as f32)
                } else {
                    0.0
                };
                let pct = (ratio.clamp(0.0, 1.0) * 100.0).round() as i32;
                ui.set_vault_quota_ratio(ratio.clamp(0.0, 1.0));
                ui.set_vault_quota_pct(format!("{pct}%").into());
                ui.set_vault_quota_text(
                    format!(
                        "{:.2} / {:.2} GB · {}%",
                        bytes_gb(q.used_bytes),
                        bytes_gb(q.quota_bytes),
                        pct
                    )
                    .into(),
                );
            }
            sync_home_models(ui, &s);
            let auto_playlist = if s.selected_playlist_id.is_empty() {
                s.playlists.first().cloned()
            } else {
                None
            };
            if let Some(pl) = auto_playlist {
                let cli = s.client.clone();
                let rt = s.rt.clone();
                drop(s);
                if let Some(cli) = cli {
                    rt.spawn(async move {
                        if let Ok(detail) = cli.get_playlist(&pl.id).await {
                            post_ui(UiMsg::PlaylistTracksLoaded {
                                id: detail.playlist.id,
                                name: detail.playlist.name,
                                tracks: detail.tracks,
                            });
                        }
                    });
                }
            }
        }
        UiMsg::PlaylistTracksLoaded { id, name, tracks } => {
            let mut s = state.borrow_mut();
            s.selected_playlist_id = id.clone();
            s.collection_tracks = tracks;
            ui.set_selected_playlist_id(id.into());
            ui.set_selected_playlist_name(name.into());
            ui.set_collection_tracks(build_track_model(&s, &s.collection_tracks));
            ui.set_status_text("".into());
        }
        UiMsg::PlaylistCreated(res) => match res {
            Ok(pl) => {
                let mut s = state.borrow_mut();
                s.playlists.insert(0, pl.clone());
                s.selected_playlist_id = pl.id.clone();
                s.collection_tracks.clear();
                ui.set_playlists(build_playlist_model(&s.playlists));
                ui.set_selected_playlist_id(pl.id.into());
                ui.set_selected_playlist_name(pl.name.into());
                ui.set_new_playlist_name("".into());
                ui.set_collection_tracks(build_track_model(&s, &s.collection_tracks));
                ui.set_status_text("Playlist dibuat.".into());
            }
            Err(err) => ui.set_status_text(format!("Gagal buat playlist: {err}").into()),
        },
        UiMsg::PlaylistDeleted(res) => match res {
            Ok(id) => {
                let mut s = state.borrow_mut();
                s.playlists.retain(|p| p.id != id);
                s.selected_playlist_id.clear();
                s.collection_tracks = s.favorite_tracks.clone();
                ui.set_playlists(build_playlist_model(&s.playlists));
                ui.set_selected_playlist_id("".into());
                ui.set_selected_playlist_name("".into());
                ui.set_collection_tracks(build_track_model(&s, &s.collection_tracks));
                ui.set_status_text("Playlist dihapus.".into());
            }
            Err(err) => ui.set_status_text(format!("Gagal hapus playlist: {err}").into()),
        },
        UiMsg::PlayQueueLoaded(res) => match res {
            Ok(tracks) => {
                if !tracks.is_empty() {
                    start_queue_at(ui, state, tracks, 0);
                } else {
                    ui.set_status_text("Tidak ada lagu pada filter saat ini.".into());
                }
            }
            Err(err) => ui.set_status_text(format!("Gagal memuat daftar lagu: {err}").into()),
        },
        UiMsg::AlbumsLoaded(res) => match res {
            Ok(albums) => {
                let cover_hashes: Vec<String> = albums
                    .iter()
                    .map(|a| a.cover_hash.clone())
                    .filter(|h| !h.is_empty())
                    .collect();
                {
                    let mut s = state.borrow_mut();
                    let mut albums = albums;
                    if s.active_scope == "all" && !s.local_albums.is_empty() {
                        albums.extend(s.local_albums.clone());
                    }
                    s.albums = albums;
                    refresh_album_models(ui, &s);
                    ui.set_status_text(
                        if s.albums.is_empty() {
                            "Belum ada album di pustaka.".into()
                        } else {
                            "".into()
                        },
                    );
                }
                prefetch_covers(ui, state, cover_hashes);
            }
            Err(err) => {
                if err.contains("401") || err.to_ascii_lowercase().contains("unauthorized") {
                    ui.set_logged_in(false);
                    ui.set_login_error("Sesi berakhir atau tidak sah, silakan masuk kembali.".into());
                } else {
                    ui.set_status_text(format!("Gagal memuat pustaka: {err}").into());
                }
            }
        },
        UiMsg::TracksLoaded(res) => match res {
            Ok(mut tracks) => {
                let mut s = state.borrow_mut();
                let store = s.store.clone();
                store.apply_track_meta_overrides(&mut tracks);
                if s.active_scope == "all" && !s.local_tracks.is_empty() {
                    tracks.extend(s.local_tracks.clone());
                }
                s.library_tracks = tracks;
                recompute_home_hires(&mut s);
                ui.set_library_tracks(build_filtered_library_tracks(&s));
                sync_home_models(ui, &s);
            }
            Err(err) => ui.set_status_text(format!("Gagal memuat daftar lagu: {err}").into()),
        },
        UiMsg::LocalTracksLoaded(tracks, folder) => {
            let mut s = state.borrow_mut();
            s.local_folder = folder.clone();
            s.local_albums = build_local_albums(&tracks);
            s.local_tracks = tracks;
            u_apply_local_tracks(ui, &mut s);
        }
        UiMsg::AlbumDetailLoaded(res) => match res {
            Ok(mut tracks) => {
                tracks.sort_by(|a, b| {
                    a.disc_no
                        .cmp(&b.disc_no)
                        .then_with(|| a.track_no.cmp(&b.track_no))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
                let mut s = state.borrow_mut();
                let count = tracks.len();
                let total_ms: u64 = tracks.iter().map(|t| t.duration_ms.max(0) as u64).sum();
                let spec = tracks
                    .first()
                    .map(|t| t.quality_label())
                    .unwrap_or_else(|| "Lossless".into());
                s.detail_tracks = tracks;
                ui.set_detail_tracks(build_track_model(&s, &s.detail_tracks));
                if count > 0 {
                    let is_en = resolve_is_english(&s.settings.language);
                    let unit = if is_en { "tracks" } else { "lagu" };
                    ui.set_selected_album_meta(
                        format!("{count} {unit} · {} · {spec}", format_ms(total_ms)).into(),
                    );
                }
                ui.set_status_text("".into());
            }
            Err(err) => ui.set_status_text(err.into()),
        },
        UiMsg::CoversDecoded(items) => {
            let mut s = state.borrow_mut();
            let cur_hash = s
                .current_track()
                .map(|t| t.cover_hash.clone())
                .unwrap_or_default();
            let mut cur_updated = false;
            for (h, buf) in items {
                if !cur_hash.is_empty() && h == cur_hash {
                    cur_updated = true;
                }
                s.cover_cache.insert(h, Image::from_rgba8(buf));
            }
            refresh_album_models(ui, &s);
            sync_home_models(ui, &s);
            sync_current_cover(ui, &s);
            if cur_updated {
                sync_os_media_metadata(&mut s);
            }
        }
        UiMsg::LyricsLoaded {
            track_id,
            lines,
            text,
            source,
        } => {
            let mut s = state.borrow_mut();
            if s.current_track().map(|t| t.id.as_str()) != Some(track_id.as_str()) {
                return;
            }
            s.lyrics = clean_lyric_lines(lines);
            s.plain_lyrics = clean_plain_lyrics(&text);
            s.lyrics_source = source;
            let pos_ms = s.audio.snapshot().position_ms as i64;
            let (model, active_idx) = build_lyric_model_with_active(&s.lyrics, pos_ms);
            s.last_active_lyric_idx = active_idx;
            ui.set_plain_lyrics(s.plain_lyrics.clone().into());
            ui.set_lyrics_source(s.lyrics_source.clone().into());
            ui.set_lyric_lines(model);
            ui.set_active_lyric_index(active_idx);
        }
        UiMsg::FavoriteToggled { track_id, favorite } => {
            let mut s = state.borrow_mut();
            let st = &mut *s;
            for t in st
                .queue
                .iter_mut()
                .chain(st.detail_tracks.iter_mut())
                .chain(st.collection_tracks.iter_mut())
                .chain(st.top_song_tracks.iter_mut())
                .chain(st.favorite_tracks.iter_mut())
                .chain(st.library_tracks.iter_mut())
                .chain(st.history_tracks.iter_mut())
                .chain(st.home_hires_tracks.iter_mut())
            {
                if t.id == track_id {
                    t.favorite = favorite;
                }
            }
            if !favorite {
                st.favorite_tracks.retain(|t| t.id != track_id);
            }
            if st.current_track().map(|t| t.id.as_str()) == Some(track_id.as_str()) {
                ui.set_cur_favorite(favorite);
            }
            refresh_track_list_models(ui, st);
        }
        UiMsg::OfflineCached(res) => match res {
            Ok(trk) => {
                state.borrow_mut().cached_ids.insert(trk.id.clone());
                ui.set_status_text(format!("{} disimpan ke cache offline.", trk.title).into());
                refresh_accounts_and_cache_ui(ui, &state.borrow());
                refresh_track_list_models(ui, &state.borrow());
            }
            Err(err) => ui.set_status_text(format!("Gagal simpan offline: {err}").into()),
        },
        UiMsg::PlaybackFailed(err) => {
            ui.set_status_text(format!("Gagal memutar: {err}").into());
            ui.set_playing(false);
        }
        UiMsg::Tray(cmd) => match cmd {
            TrayCmd::ToggleWindow => {
                let mut s = state.borrow_mut();
                if s.window_visible {
                    let _ = ui.window().hide();
                    s.window_visible = false;
                } else {
                    let _ = ui.window().show();
                    s.window_visible = true;
                }
                sync_tray(&s);
            }
            TrayCmd::TogglePlay => {
                toggle_play_or_resume(ui, state);
            }
            TrayCmd::NextTrack => {
                advance_queue(ui, state, 1);
            }
            TrayCmd::PrevTrack => {
                advance_queue(ui, state, -1);
            }
            TrayCmd::ToggleBackground => {
                let next = {
                    let mut s = state.borrow_mut();
                    s.settings.background_playback = !s.settings.background_playback;
                    let _ = s.store.save_settings(&s.settings);
                    sync_tray(&s);
                    s.settings.background_playback
                };
                ui.set_background_playback(next);
            }
            TrayCmd::Quit => {
                state.borrow().audio.stop();
                let _ = ui.window().hide();
                let _ = slint::quit_event_loop();
            }
        },
        UiMsg::OsMedia(cmd) => match cmd {
            OsMediaCmd::Play => {
                let s = state.borrow();
                let snap = s.audio.snapshot();
                match snap.status {
                    PlaybackStatus::Paused => {
                        s.audio.resume();
                        ui.set_playing(true);
                        let pos = snap.position_ms;
                        drop(s);
                        let mut s = state.borrow_mut();
                        sync_tray(&s);
                        sync_os_media_playback(&mut s, PlaybackStatus::Playing, pos);
                    }
                    PlaybackStatus::Playing => {}
                    _ => {
                        let q = s.queue.clone();
                        let idx = s.queue_index;
                        drop(s);
                        if let Some(i) = idx {
                            start_queue_at(ui, state, q, i);
                        }
                    }
                }
            }
            OsMediaCmd::Pause => {
                let s = state.borrow();
                let snap = s.audio.snapshot();
                if snap.status == PlaybackStatus::Playing {
                    s.audio.pause();
                    ui.set_playing(false);
                    let pos = snap.position_ms;
                    drop(s);
                    let mut s = state.borrow_mut();
                    sync_tray(&s);
                    sync_os_media_playback(&mut s, PlaybackStatus::Paused, pos);
                }
            }
            OsMediaCmd::Toggle => toggle_play_or_resume(ui, state),
            OsMediaCmd::Next => advance_queue(ui, state, 1),
            OsMediaCmd::Previous => advance_queue(ui, state, -1),
            OsMediaCmd::Stop => {
                let s = state.borrow();
                s.audio.stop();
                ui.set_playing(false);
                drop(s);
                let mut s = state.borrow_mut();
                sync_tray(&s);
                sync_os_media_playback(&mut s, PlaybackStatus::Stopped, 0);
            }
            OsMediaCmd::SeekToMs(pos_ms) => {
                let mut s = state.borrow_mut();
                s.audio.seek_ms(pos_ms);
                let status = s.audio.snapshot().status;
                sync_os_media_playback(&mut s, status, pos_ms);
            }
            OsMediaCmd::SeekByMs(delta_ms) => {
                let mut s = state.borrow_mut();
                let snap = s.audio.snapshot();
                let target = ((snap.position_ms as i64) + delta_ms).max(0) as u64;
                let clamped = if snap.duration_ms > 0 {
                    target.min(snap.duration_ms)
                } else {
                    target
                };
                s.audio.seek_ms(clamped);
                sync_os_media_playback(&mut s, snap.status, clamped);
            }
        },
    }
}

fn bind_callbacks(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_login_credentials(move |server, user, pass| {
            let server_s = server.to_string();
            let user_s = user.to_string();
            let pass_s = pass.to_string();
            if server_s.trim().is_empty() || user_s.trim().is_empty() || pass_s.is_empty() {
                if let Some(u) = ui_w.upgrade() {
                    u.set_login_error("Server, username, dan kata sandi wajib diisi.".into());
                }
                return;
            }
            if let Some(u) = ui_w.upgrade() {
                u.set_login_busy(true);
                u.set_login_error("".into());
            }
            let rt = st.borrow().rt.clone();
            let store = st.borrow().store.clone();
            rt.spawn(async move {
                let res = async {
                    let cli = BanksalClient::new(&server_s, None)?;
                    let (sess, minted_tok) = cli
                        .login_and_mint_token(&user_s, &pass_s, "BANKSAL Desktop")
                        .await?;
                    let user_info = sess
                        .user
                        .ok_or_else(|| anyhow::anyhow!("respons sesi tidak berisi profil"))?;
                    let token_str = minted_tok.unwrap_or_default();
                    let hint = if token_str.len() > 10 {
                        format!("{}••••", &token_str[..10])
                    } else {
                        "sesi cookie".to_string()
                    };
                    let acct = SavedAccount {
                        id: format!("{}@{}", user_info.username, cli.base_url()),
                        server_url: cli.base_url().to_string(),
                        username: user_info.username,
                        tier: user_info.tier,
                        token: token_str,
                        token_hint: hint,
                        active: true,
                    };
                    store.upsert_account(acct.clone(), true)?;
                    Ok::<_, anyhow::Error>((cli, acct))
                }
                .await
                .map_err(|e| e.to_string());
                post_ui(UiMsg::LoginFinished(res));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_login_token(move |server, token| {
            let server_s = server.to_string();
            let token_s = token.trim().to_string();
            if server_s.trim().is_empty() || token_s.is_empty() {
                if let Some(u) = ui_w.upgrade() {
                    u.set_login_error("Server dan token bks_pat_ wajib diisi.".into());
                }
                return;
            }
            if let Some(u) = ui_w.upgrade() {
                u.set_login_busy(true);
                u.set_login_error("".into());
            }
            let rt = st.borrow().rt.clone();
            let store = st.borrow().store.clone();
            rt.spawn(async move {
                let res = async {
                    let cli = BanksalClient::new(&server_s, Some(token_s.clone()))?;
                    let sess = cli.get_session().await?;
                    if !sess.authenticated {
                        anyhow::bail!("token ditolak atau tidak sah");
                    }
                    let user_info = sess
                        .user
                        .ok_or_else(|| anyhow::anyhow!("respons sesi kosong"))?;
                    let hint = if token_s.len() > 10 {
                        format!("{}••••", &token_s[..10])
                    } else {
                        "bks_pat_".to_string()
                    };
                    let acct = SavedAccount {
                        id: format!("{}@{}", user_info.username, cli.base_url()),
                        server_url: cli.base_url().to_string(),
                        username: user_info.username,
                        tier: user_info.tier,
                        token: token_s,
                        token_hint: hint,
                        active: true,
                    };
                    store.upsert_account(acct.clone(), true)?;
                    Ok::<_, anyhow::Error>((cli, acct))
                }
                .await
                .map_err(|e| e.to_string());
                post_ui(UiMsg::LoginFinished(res));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        ui.on_cancel_login(move || {
            if let Some(u) = ui_w.upgrade() {
                u.set_show_add_account(false);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_navigate(move |route| {
            let Some(u) = ui_w.upgrade() else { return };
            let r = route.to_string();
            u.set_active_route(route);
            if r == "vault" {
                u.set_album_open(false);
                st.borrow_mut().active_scope = "personal".into();
                u.set_scope("personal".into());
                load_library_and_profile(&u, &st);
            } else if r == "browse" {
                u.set_album_open(false);
                let was_vault = st.borrow().active_scope == "personal";
                if was_vault {
                    st.borrow_mut().active_scope = "all".into();
                    u.set_scope("all".into());
                    load_albums(&u, &st);
                }
            } else if r == "offline" {
                refresh_accounts_and_cache_ui(&u, &st.borrow());
            } else if r == "settings" {
                refresh_audio_devices_ui(&u, &st.borrow());
            } else if r == "collections" || r == "profile" {
                load_library_and_profile(&u, &st);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_theme(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let next_dark = !Theme::get(&u).get_is_dark();
            Theme::get(&u).set_is_dark(next_dark);
            let mode_str = if next_dark { "dark" } else { "light" };
            u.set_theme_mode(mode_str.into());
            let mut s = st.borrow_mut();
            s.settings.theme = if next_dark { ThemeMode::Dark } else { ThemeMode::Light };
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_theme_selected(move |mode| {
            let Some(u) = ui_w.upgrade() else { return };
            let mode_s = mode.to_string();
            let (theme_enum, is_dark) = match mode_s.as_str() {
                "light" => (ThemeMode::Light, false),
                "system" => (ThemeMode::System, true),
                _ => (ThemeMode::Dark, true),
            };
            Theme::get(&u).set_is_dark(is_dark);
            u.set_theme_mode(mode);
            let mut s = st.borrow_mut();
            s.settings.theme = theme_enum;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_color_scheme_selected(move |scheme| {
            let Some(u) = ui_w.upgrade() else { return };
            let norm = match scheme.as_str() {
                "emerald" | "cobalt" | "rose" | "monochrome" | "amber" => scheme.to_string(),
                _ => "amber".to_string(),
            };
            Theme::get(&u).set_color_scheme(norm.clone().into());
            u.set_color_scheme(norm.clone().into());
            let mut s = st.borrow_mut();
            s.settings.color_scheme = norm;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_inspect_track(move |track_id| {
            let Some(u) = ui_w.upgrade() else { return };
            let id_s = track_id.to_string();
            let s = st.borrow();
            if let Some(trk) = find_track_by_id(&s, &id_s) {
                open_track_inspector(&u, &s, &trk);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_inspect_current_track(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let s = st.borrow();
            if let Some(trk) = s.current_track().cloned() {
                open_track_inspector(&u, &s, &trk);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_language_selected(move |lang| {
            let Some(u) = ui_w.upgrade() else { return };
            let lang_s = match lang.as_str() {
                "id" => "id".to_string(),
                "en" => "en".to_string(),
                _ => "system".to_string(),
            };
            let is_en = resolve_is_english(&lang_s);
            Theme::get(&u).set_is_english(is_en);
            u.set_language_mode(lang_s.clone().into());
            let mut s = st.borrow_mut();
            s.settings.language = lang_s;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_auto_lyrics_changed(move |enabled| {
            let mut s = st.borrow_mut();
            s.settings.auto_lyrics_enabled = enabled;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_ui_scale_changed(move |pct| {
            let mut s = st.borrow_mut();
            s.settings.ui_scale_pct = pct.clamp(85, 130) as u32;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_scope_changed(move |scope| {
            let Some(u) = ui_w.upgrade() else { return };
            let scope_s = scope.to_string();
            let is_local = scope_s == "local";
            {
                let mut s = st.borrow_mut();
                s.active_scope = scope_s.clone();
                u.set_scope(scope_s.clone().into());
                if is_local {
                    s.albums = s.local_albums.clone();
                    refresh_album_models(&u, &s);
                    s.library_tracks = s.local_tracks.clone();
                    u.set_library_tracks(build_filtered_library_tracks(&s));
                    recompute_home_hires(&mut s);
                    sync_home_models(&u, &s);
                    u.set_status_text(
                        if s.local_tracks.is_empty() {
                            "Belum ada musik lokal. Pindai folder di menu Offline.".into()
                        } else {
                            "".into()
                        },
                    );
                }
            }
            if !is_local {
                load_albums(&u, &st);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_search_submitted(move |q| {
            let Some(u) = ui_w.upgrade() else { return };
            let q_s = q.to_string();
            let local = {
                let mut s = st.borrow_mut();
                s.search_query = q_s.clone();
                s.active_scope == "local"
            };
            if local {
                let s = st.borrow();
                let ql = q_s.trim().to_lowercase();
                let filtered: Vec<PlayerTrack> = s
                    .local_tracks
                    .iter()
                    .filter(|t| {
                        ql.is_empty()
                            || t.title.to_lowercase().contains(&ql)
                            || t.artist.to_lowercase().contains(&ql)
                            || t.album.to_lowercase().contains(&ql)
                    })
                    .cloned()
                    .collect();
                u.set_library_tracks(build_track_model(&s, &filtered));
            } else {
                load_albums(&u, &st);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_open_album(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let is_local;
            let (cli, rt, album, artist, scope, meta, cov_opt) = {
                let s = st.borrow();
                let Some(a) = s.albums.get(idx as usize) else { return };
                is_local = a.scope == "local";
                let cov = s.cover_cache.get(&a.cover_hash).cloned();
                let m = if a.year > 0 {
                    format!("{} · {} lagu", a.year, a.track_count)
                } else {
                    format!("{} lagu", a.track_count)
                };
                if is_local {
                    (
                        None,
                        s.rt.clone(),
                        a.album.clone(),
                        a.artist.clone(),
                        "local".to_string(),
                        m,
                        cov,
                    )
                } else {
                    let Some(c) = s.client.clone() else { return };
                    (
                        Some(c),
                        s.rt.clone(),
                        a.album.clone(),
                        a.artist.clone(),
                        s.active_scope.clone(),
                        m,
                        cov,
                    )
                }
            };
            u.set_selected_album_title(album.clone().into());
            u.set_selected_album_artist(artist.clone().into());
            u.set_selected_album_meta(meta.into());
            if let Some(img) = cov_opt {
                u.set_selected_album_cover(img);
                u.set_selected_album_has_cover(true);
            } else {
                u.set_selected_album_has_cover(false);
            }
            if is_local {
                let mut s = st.borrow_mut();
                let mut tracks: Vec<PlayerTrack> = s
                    .local_tracks
                    .iter()
                    .filter(|t| {
                        let alb = if t.album.trim().is_empty() { "Single" } else { t.album.trim() };
                        alb == album && t.artist.trim() == artist
                    })
                    .cloned()
                    .collect();
                tracks.sort_by(|a, b| a.track_no.cmp(&b.track_no).then_with(|| a.title.cmp(&b.title)));
                s.detail_tracks = tracks;
                u.set_detail_tracks(build_track_model(&s, &s.detail_tracks));
                u.set_album_open(true);
                u.set_status_text("".into());
                return;
            }
            st.borrow_mut().detail_tracks.clear();
            u.set_detail_tracks(ModelRc::default());
            u.set_album_open(true);
            u.set_status_text("".into());

            if let Some(cli) = cli {
                rt.spawn(async move {
                    let res = cli
                        .album_detail(&artist, &album, &scope)
                        .await
                        .map(|d| d.tracks)
                        .map_err(|e| e.to_string());
                    post_ui(UiMsg::AlbumDetailLoaded(res));
                });
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        ui.on_close_album(move || {
            if let Some(u) = ui_w.upgrade() {
                u.set_album_open(false);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_album(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let tracks = st.borrow().detail_tracks.clone();
            if !tracks.is_empty() {
                start_queue_at(&u, &st, tracks, 0);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_album_shuffled(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let tracks = st.borrow().detail_tracks.clone();
            let len = tracks.len();
            if len == 0 {
                return;
            }
            let start_idx = if len > 1 {
                let seed = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                seed % len
            } else {
                0
            };
            {
                let mut s = st.borrow_mut();
                s.shuffle_on = true;
                s.shuffle_order = build_shuffle_order(len, start_idx);
            }
            u.set_shuffle(true);
            start_queue_at_internal(&u, &st, tracks, start_idx, 0, true);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_inspector(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let next = {
                let mut s = st.borrow_mut();
                s.settings.browse_queue_inspector = !s.settings.browse_queue_inspector;
                let _ = s.store.save_settings(&s.settings);
                s.settings.browse_queue_inspector
            };
            u.set_show_inspector(next);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_all_library(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let local_only = st.borrow().active_scope == "local";
            if local_only {
                let tracks = st.borrow().local_tracks.clone();
                if tracks.is_empty() {
                    u.set_status_text("Belum ada musik lokal untuk diputar.".into());
                } else {
                    start_queue_at(&u, &st, tracks, 0);
                }
                return;
            }
            let (cli, rt, scope, q) = {
                let s = st.borrow();
                let Some(c) = s.client.clone() else { return };
                (c, s.rt.clone(), s.active_scope.clone(), s.search_query.clone())
            };
            u.set_status_text("Memuat antrean pustaka...".into());
            rt.spawn(async move {
                let res = cli
                    .list_all_tracks(&scope, &q, "", "")
                    .await
                    .map(|p| p.tracks)
                    .map_err(|e| e.to_string());
                post_ui(UiMsg::PlayQueueLoaded(res));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_select_playlist(move |pl_id| {
            let Some(u) = ui_w.upgrade() else { return };
            let id_s = pl_id.to_string();
            let (cli, rt) = {
                let s = st.borrow();
                let Some(c) = s.client.clone() else { return };
                (c, s.rt.clone())
            };
            u.set_status_text("Memuat playlist...".into());
            rt.spawn(async move {
                match cli.get_playlist(&id_s).await {
                    Ok(detail) => post_ui(UiMsg::PlaylistTracksLoaded {
                        id: detail.playlist.id,
                        name: detail.playlist.name,
                        tracks: detail.tracks,
                    }),
                    Err(_) => {}
                }
            });
        });
    }

    {
        let st = state.clone();
        ui.on_create_playlist(move |name| {
            let trimmed = name.trim().to_string();
            if trimmed.is_empty() {
                return;
            }
            let (cli, rt) = {
                let s = st.borrow();
                let Some(c) = s.client.clone() else { return };
                (c, s.rt.clone())
            };
            rt.spawn(async move {
                let res = cli
                    .create_playlist(&trimmed, "")
                    .await
                    .map_err(|e| e.to_string());
                post_ui(UiMsg::PlaylistCreated(res));
            });
        });
    }

    {
        let st = state.clone();
        ui.on_delete_playlist(move |id| {
            let id_s = id.to_string();
            if id_s.is_empty() {
                return;
            }
            let (cli, rt) = {
                let s = st.borrow();
                let Some(c) = s.client.clone() else { return };
                (c, s.rt.clone())
            };
            rt.spawn(async move {
                let res = cli
                    .delete_playlist(&id_s)
                    .await
                    .map(|_| id_s)
                    .map_err(|e| e.to_string());
                post_ui(UiMsg::PlaylistDeleted(res));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_track_in_list(move |list_kind, idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let tracks = {
                let s = st.borrow();
                match list_kind.as_str() {
                    "detail" => s.detail_tracks.clone(),
                    "collections" => s.collection_tracks.clone(),
                    "favorites" => s.favorite_tracks.clone(),
                    "history" => s.history_tracks.clone(),
                    "home-hires" => s.home_hires_tracks.clone(),
                    "offline" => cached_offline_tracks(&s),
                    "library" => s.library_tracks.clone(),
                    _ => s.queue.clone(),
                }
            };
            start_queue_at(&u, &st, tracks, idx as usize);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_queue_index(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let q = st.borrow().queue.clone();
            start_queue_at_internal(&u, &st, q, idx as usize, 0, true);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_top_song_index(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let tracks = st.borrow().top_song_tracks.clone();
            start_queue_at(&u, &st, tracks, idx as usize);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_play(move || {
            let Some(u) = ui_w.upgrade() else { return };
            toggle_play_or_resume(&u, &st);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_next_track(move || {
            if let Some(u) = ui_w.upgrade() {
                advance_queue(&u, &st, 1);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_prev_track(move || {
            if let Some(u) = ui_w.upgrade() {
                advance_queue(&u, &st, -1);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_shuffle(move || {
            if let Some(u) = ui_w.upgrade() {
                let mut s = st.borrow_mut();
                s.shuffle_on = !s.shuffle_on;
                if s.shuffle_on {
                    let len = s.queue.len();
                    let cur = s.queue_index.unwrap_or(0);
                    s.shuffle_order = build_shuffle_order(len, cur);
                } else {
                    s.shuffle_order.clear();
                }
                u.set_shuffle(s.shuffle_on);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_cycle_repeat(move || {
            if let Some(u) = ui_w.upgrade() {
                let mut s = st.borrow_mut();
                s.repeat_on = !s.repeat_on;
                u.set_repeat_on(s.repeat_on);
            }
        });
    }

    {
        let st = state.clone();
        ui.on_seek_ratio(move |ratio| {
            let s = st.borrow();
            let dur = s.audio.snapshot().duration_ms;
            if dur > 0 {
                let target = ((dur as f64) * (ratio.clamp(0.0, 1.0) as f64)) as u64;
                s.audio.seek_ms(target);
            }
        });
    }

    {
        let st = state.clone();
        ui.on_seek_ms(move |ms| {
            if ms >= 0 {
                st.borrow().audio.seek_ms(ms as u64);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_switch_lyrics_source(move |provider| {
            let prov = provider.to_string();
            let (track_opt, cli_opt, store, rt, is_en) = {
                let s = st.borrow();
                (
                    s.current_track().cloned(),
                    s.client.clone(),
                    s.store.clone(),
                    s.rt.clone(),
                    resolve_is_english(&s.settings.language),
                )
            };
            let Some(track) = track_opt else { return };
            if let Some(u) = ui_w.upgrade() {
                u.set_lyrics_source(if is_en { "Searching..." } else { "Mencari..." }.into());
            }
            let tid = track.id.clone();
            let title = track.title.clone();
            let artist = track.artist.clone();
            let album = track.album.clone();
            let dur_ms = track.duration_ms;
            let cache_key = format!(
                "{}::{}",
                artist.trim().to_ascii_lowercase(),
                title.trim().to_ascii_lowercase()
            );
            rt.spawn(async move {
                if prov.eq_ignore_ascii_case("server") {
                    if let Some(c) = cli_opt {
                        if let Ok(l) = c.track_lyrics(&tid).await {
                            let lines = clean_lyric_lines(l.lines);
                            let text = clean_plain_lyrics(&l.text);
                            if !lines.is_empty() || !text.is_empty() {
                                let _ = store.save_cached_lyrics(&cache_key, "Server", &lines, &text);
                                post_ui(UiMsg::LyricsLoaded {
                                    track_id: tid,
                                    lines,
                                    text,
                                    source: "Server".to_string(),
                                });
                                return;
                            }
                        }
                    }
                    post_ui(UiMsg::LyricsLoaded {
                        track_id: tid,
                        lines: Vec::new(),
                        text: String::new(),
                        source: "Server (0)".to_string(),
                    });
                    return;
                }

                if let Some(fetched) =
                    fetch_lyrics_from_provider(&prov, &title, &artist, &album, dur_ms).await
                {
                    let lines = clean_lyric_lines(fetched.lines);
                    let text = clean_plain_lyrics(&fetched.text);
                    if !lines.is_empty() || !text.is_empty() {
                        let _ = store.save_cached_lyrics(&cache_key, &fetched.source, &lines, &text);
                        post_ui(UiMsg::LyricsLoaded {
                            track_id: tid,
                            lines,
                            text,
                            source: fetched.source,
                        });
                        return;
                    }
                }
                post_ui(UiMsg::LyricsLoaded {
                    track_id: tid,
                    lines: Vec::new(),
                    text: String::new(),
                    source: format!("{prov} (0)"),
                });
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_volume_changed(move |vol| {
            let clamped = vol.clamp(0.0, 1.0);
            let mut s = st.borrow_mut();
            let snap = s.audio.snapshot();
            if snap.bit_perfect_active && !s.settings.bit_perfect_app_volume {
                return;
            }
            s.settings.volume = clamped;
            s.settings.muted = false;
            s.audio.set_volume(clamped);
            s.audio.set_muted(false);
            let _ = s.store.save_settings(&s.settings);
            if let Some(u) = ui_w.upgrade() {
                u.set_volume(clamped);
                u.set_muted(false);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_mute(move || {
            let mut s = st.borrow_mut();
            s.settings.muted = !s.settings.muted;
            s.audio.set_muted(s.settings.muted);
            let _ = s.store.save_settings(&s.settings);
            if let Some(u) = ui_w.upgrade() {
                u.set_muted(s.settings.muted);
            }
        });
    }

    {
        let st = state.clone();
        ui.on_toggle_favorite(move |id| {
            toggle_favorite_by_id(&st, id.to_string());
        });
    }

    {
        let st = state.clone();
        ui.on_toggle_cur_favorite(move || {
            let id = st.borrow().current_track().map(|t| t.id.clone());
            if let Some(tid) = id {
                toggle_favorite_by_id(&st, tid);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_cache(move |id| {
            if let Some(u) = ui_w.upgrade() {
                toggle_offline_cache(&u, &st, id.to_string());
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_clear_offline_cache(move || {
            let Some(u) = ui_w.upgrade() else { return };
            {
                let mut s = st.borrow_mut();
                let _ = s.store.clear_audio_cache();
                s.cached_ids.clear();
                s.offline_expanded_artists.clear();
                s.offline_expanded_albums.clear();
            }
            refresh_accounts_and_cache_ui(&u, &st.borrow());
            refresh_track_list_models(&u, &st.borrow());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_device_selected(move |dev| {
            let Some(u) = ui_w.upgrade() else { return };
            {
                let mut s = st.borrow_mut();
                s.settings.output_device = dev.to_string();
                s.audio.set_preferred_device(Some(dev.to_string()));
                let _ = s.store.save_settings(&s.settings);
                u.set_selected_device(dev);
            }
            reopen_current_track_if_active(&u, &st);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_dac_selected(move |hw_id| {
            let Some(u) = ui_w.upgrade() else { return };
            {
                let mut s = st.borrow_mut();
                let id_str = hw_id.to_string();
                s.settings.direct_dac_device = id_str.clone();
                s.audio.set_direct_dac_device(&id_str);
                let _ = s.store.save_settings(&s.settings);
                refresh_audio_devices_ui(&u, &s);
            }
            reopen_current_track_if_active(&u, &st);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_scan_dacs(move || {
            if let Some(u) = ui_w.upgrade() {
                refresh_audio_devices_ui(&u, &st.borrow());
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_audio_toggles_changed(move |ex, gp| {
            let prev_ex = {
                let mut s = st.borrow_mut();
                let prev = s.settings.exclusive_bit_perfect;
                s.settings.exclusive_bit_perfect = ex;
                s.settings.gapless_playback = gp;
                let _ = s.store.save_settings(&s.settings);
                prev
            };
            if ex != prev_ex {
                if let Some(u) = ui_w.upgrade() {
                    reopen_current_track_if_active(&u, &st);
                }
            }
        });
    }

    {
        let st = state.clone();
        ui.on_bit_perfect_app_volume_changed(move |enabled| {
            let mut s = st.borrow_mut();
            s.settings.bit_perfect_app_volume = enabled;
            s.audio.set_bit_perfect_app_volume(enabled);
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_replay_gain_changed(move |mode| {
            let mode_s = mode.to_string();
            let mut s = st.borrow_mut();
            s.settings.replay_gain_mode = mode_s.clone();
            s.audio.set_replay_gain_mode(&mode_s);
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_channel_mode_changed(move |mode| {
            let mode_s = mode.to_string();
            {
                let mut s = st.borrow_mut();
                s.settings.channel_mode = mode_s.clone();
                s.audio.set_channel_mode(&mode_s);
                let _ = s.store.save_settings(&s.settings);
            }
            if let Some(u) = ui_w.upgrade() {
                reopen_current_track_if_active(&u, &st);
            }
        });
    }

    {
        let st = state.clone();
        ui.on_buffer_ms_changed(move |ms| {
            let val = ms.clamp(16, 500) as u32;
            let mut s = st.borrow_mut();
            s.settings.buffer_ms = val;
            s.audio.set_buffer_ms(val);
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_stream_cache_changed(move |enabled, prefetch, max_mb| {
            let mut s = st.borrow_mut();
            s.settings.stream_cache_enabled = enabled;
            s.settings.stream_prefetch_secs = prefetch.clamp(2, 30) as u32;
            s.settings.stream_cache_max_mb = max_mb.clamp(32, 4096) as u32;
            s.audio.set_stream_cache_enabled(enabled);
            s.audio.set_stream_cache_prefetch_secs(s.settings.stream_prefetch_secs);
            s.audio.set_stream_cache_max_mb(s.settings.stream_cache_max_mb);
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_remember_position_changed(move |enabled| {
            let mut s = st.borrow_mut();
            s.settings.remember_track_position = enabled;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_clear_stream_cache(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let s = st.borrow();
            match s.audio.clear_stream_cache() {
                Ok(()) => {
                    u.set_status_text("Cache streaming dibersihkan.".into());
                }
                Err(err) => {
                    let msg = format!("Gagal membersihkan cache streaming: {err}");
                    u.set_status_text(msg.into());
                }
            }
        });
    }

    {
        let st = state.clone();
        ui.on_anim_toggles_changed(move |spin, red, aura, insp| {
            let mut s = st.borrow_mut();
            s.settings.spin_disc = spin;
            s.settings.reduce_motion = red;
            s.settings.depth_aura = aura;
            s.settings.browse_queue_inspector = insp;
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let st = state.clone();
        ui.on_background_playback_changed(move |bg| {
            let mut s = st.borrow_mut();
            s.settings.background_playback = bg;
            let _ = s.store.save_settings(&s.settings);
            sync_tray(&s);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_logout(move || {
            let Some(u) = ui_w.upgrade() else { return };
            reset_playback_state(&u, &st);
            let (cli, rt, store) = {
                let mut s = st.borrow_mut();
                (s.client.take(), s.rt.clone(), s.store.clone())
            };
            if let Ok(Some(act)) = store.active_account() {
                let _ = store.remove_account(&act.id);
            }
            if let Some(c) = cli {
                rt.spawn(async move {
                    let _ = c.logout().await;
                });
            }
            u.set_logged_in(false);
            refresh_accounts_and_cache_ui(&u, &st.borrow());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_switch_account(move |id| {
            let Some(u) = ui_w.upgrade() else { return };
            reset_playback_state(&u, &st);
            let store = st.borrow().store.clone();
            if let Ok(Some(acct)) = store.switch_active_account(&id) {
                connect_with_account(&u, &st, acct);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_remove_account(move |id| {
            let Some(u) = ui_w.upgrade() else { return };
            let store = st.borrow().store.clone();
            let _ = store.remove_account(&id);
            refresh_accounts_and_cache_ui(&u, &st.borrow());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_play_all_top_songs(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let tracks = st.borrow().top_song_tracks.clone();
            if !tracks.is_empty() {
                start_queue_at(&u, &st, tracks, 0);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        ui.on_add_account(move || {
            if let Some(u) = ui_w.upgrade() {
                u.set_login_error("".into());
                u.set_login_username("".into());
                u.set_login_password("".into());
                u.set_login_token_input("".into());
                u.set_show_add_account(true);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_refresh_stats(move || {
            if let Some(u) = ui_w.upgrade() {
                load_library_and_profile(&u, &st);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_library_tab_changed(move |tab| {
            let Some(u) = ui_w.upgrade() else { return };
            let tab = match tab.as_str() {
                "albums" | "tracks" => tab.to_string(),
                _ => "tracks".to_string(),
            };
            u.set_album_open(false);
            st.borrow_mut().library_tab = tab.clone();
            u.set_library_tab(tab.into());
            u.set_library_tracks(build_filtered_library_tracks(&st.borrow()));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_cycle_sort_mode(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let modes = ["default", "title", "artist", "quality"];
            let mut s = st.borrow_mut();
            let idx = modes.iter().position(|m| *m == s.sort_mode).unwrap_or(0);
            let next = modes[(idx + 1) % modes.len()];
            s.sort_mode = next.to_string();
            u.set_sort_mode(next.into());
            u.set_library_tracks(build_filtered_library_tracks(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_hi_res_only(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.hi_res_only = !s.hi_res_only;
            u.set_hi_res_only(s.hi_res_only);
            u.set_library_tracks(build_filtered_library_tracks(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_scan_local_music(move |folder| {
            let Some(u) = ui_w.upgrade() else { return };
            let folder = folder.trim().to_string();
            if folder.is_empty() {
                u.set_status_text("Path folder musik lokal wajib diisi.".into());
                return;
            }
            let (rt, store) = {
                let s = st.borrow();
                (s.rt.clone(), s.store.clone())
            };
            u.set_status_text("Memindai musik lokal...".into());
            rt.spawn(async move {
                let tracks = banksal_core::local_music::scan_local_music(
                    &[std::path::PathBuf::from(&folder)],
                    45,
                    Some(&store),
                );
                let count = tracks.len();
                post_ui(UiMsg::LocalTracksLoaded(tracks, folder.clone()));
                post_ui(UiMsg::ProfileMessage(format!(
                    "Scan lokal selesai: {count} lagu dari {folder}"
                )));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_save_profile(move |display, bio, email| {
            let Some(u) = ui_w.upgrade() else { return };
            let display = display.trim().to_string();
            let bio = bio.trim().to_string();
            let email = email.trim().to_string();
            if display.is_empty() {
                u.set_profile_status(if u.get_language_mode() == "en" {
                    "Display name is required.".into()
                } else {
                    "Nama tampilan wajib diisi.".into()
                });
                return;
            }
            let cli = st.borrow().client.clone();
            let Some(cli) = cli else { return };
            let rt = st.borrow().rt.clone();
            u.set_profile_status("Menyimpan profil...".into());
            rt.spawn(async move {
                let res = cli
                    .update_me_profile(Some(&display), Some(&bio), Some(&email))
                    .await
                    .map_err(|e| e.to_string());
                match res {
                    Ok(user) => post_ui(UiMsg::ProfileLoaded {
                        profile: Ok(user),
                        avatar: None,
                        message: Some("Profil berhasil disimpan.".into()),
                    }),
                    Err(err) => post_ui(UiMsg::ProfileMessage(format!("Gagal simpan profil: {err}"))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_change_password(move |current, new_password| {
            let Some(u) = ui_w.upgrade() else { return };
            let current = current.to_string();
            let new_password = new_password.to_string();
            if current.is_empty() || new_password.len() < 8 {
                u.set_profile_status(
                    "Kata sandi saat ini wajib diisi dan kata sandi baru minimal 8 karakter.".into(),
                );
                return;
            }
            let cli = st.borrow().client.clone();
            let Some(cli) = cli else { return };
            let rt = st.borrow().rt.clone();
            u.set_profile_status("Mengganti kata sandi...".into());
            rt.spawn(async move {
                match cli.change_password(&current, &new_password).await {
                    Ok(()) => post_ui(UiMsg::ProfileMessage(
                        "Kata sandi berhasil diganti.".into(),
                    )),
                    Err(err) => post_ui(UiMsg::ProfileMessage(format!(
                        "Gagal mengganti kata sandi: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_upload_avatar(move |path| {
            let Some(u) = ui_w.upgrade() else { return };
            let path = path.trim().to_string();
            if path.is_empty() {
                u.set_profile_status("Pilih berkas avatar terlebih dahulu.".into());
                return;
            }
            let cli = st.borrow().client.clone();
            let Some(cli) = cli else { return };
            let rt = st.borrow().rt.clone();
            u.set_profile_status("Mengunggah avatar...".into());
            rt.spawn(async move {
                let bytes = match std::fs::read(&path) {
                    Ok(b) if !b.is_empty() && b.len() <= 1024 * 1024 => b,
                    Ok(_) => {
                        post_ui(UiMsg::ProfileMessage(
                            "Ukuran avatar harus 1 KB–1 MB.".into(),
                        ));
                        return;
                    }
                    Err(err) => {
                        post_ui(UiMsg::ProfileMessage(format!("Gagal membaca avatar: {err}")));
                        return;
                    }
                };
                let avatar = decode_pixel_buffer(&bytes);
                match cli.upload_avatar_bytes(&bytes).await {
                    Ok(user) => post_ui(UiMsg::ProfileLoaded {
                        profile: Ok(user),
                        avatar,
                        message: Some("Avatar berhasil diperbarui.".into()),
                    }),
                    Err(err) => post_ui(UiMsg::ProfileMessage(format!("Gagal unggah avatar: {err}"))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_delete_avatar(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let cli = st.borrow().client.clone();
            let Some(cli) = cli else { return };
            let rt = st.borrow().rt.clone();
            u.set_profile_status("Menghapus avatar...".into());
            rt.spawn(async move {
                match cli.delete_avatar().await {
                    Ok(user) => post_ui(UiMsg::ProfileLoaded {
                        profile: Ok(user),
                        avatar: None,
                        message: Some("Avatar dihapus.".into()),
                    }),
                    Err(err) => post_ui(UiMsg::ProfileMessage(format!("Gagal hapus avatar: {err}"))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_dismiss_status(move || {
            let Some(u) = ui_w.upgrade() else { return };
            st.borrow_mut().last_status_text.clear();
            u.set_status_text("".into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_queue_remove(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            let idx = idx.max(0) as usize;
            if idx >= s.queue.len() {
                return;
            }
            let cur = s.queue_index.unwrap_or(0);
            s.queue.remove(idx);
            if s.queue.is_empty() {
                s.queue_index = None;
            } else {
                s.queue_index = Some(if idx < cur { cur - 1 } else { cur.min(s.queue.len() - 1) });
            }
            u.set_queue_tracks(build_track_model_indexed(&s, &s.queue, s.queue_index));
            save_playback_session(&s);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_queue_move_up(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            let idx = idx.max(0) as usize;
            if idx == 0 || idx >= s.queue.len() {
                return;
            }
            s.queue.swap(idx, idx - 1);
            if s.queue_index == Some(idx) {
                s.queue_index = Some(idx - 1);
            } else if s.queue_index == Some(idx - 1) {
                s.queue_index = Some(idx);
            }
            u.set_queue_tracks(build_track_model_indexed(&s, &s.queue, s.queue_index));
            save_playback_session(&s);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_queue_move_down(move |idx| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            let idx = idx.max(0) as usize;
            if idx + 1 >= s.queue.len() {
                return;
            }
            s.queue.swap(idx, idx + 1);
            if s.queue_index == Some(idx) {
                s.queue_index = Some(idx + 1);
            } else if s.queue_index == Some(idx + 1) {
                s.queue_index = Some(idx);
            }
            u.set_queue_tracks(build_track_model_indexed(&s, &s.queue, s.queue_index));
            save_playback_session(&s);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_queue_clear_upcoming(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            if let Some(cur) = s.queue_index {
                s.queue.truncate(cur + 1);
                u.set_queue_tracks(build_track_model_indexed(&s, &s.queue, s.queue_index));
                save_playback_session(&s);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_save_queue_playlist(move |name| {
            let Some(u) = ui_w.upgrade() else { return };
            let name = name.trim().to_string();
            if name.is_empty() {
                u.set_status_text("Nama playlist wajib diisi.".into());
                return;
            }
            let (cli, rt, tracks) = {
                let s = st.borrow();
                let Some(cli) = s.client.clone() else { return };
                (cli, s.rt.clone(), s.queue.clone())
            };
            if tracks.is_empty() {
                u.set_status_text("Antrean kosong.".into());
                return;
            }
            rt.spawn(async move {
                let res = async {
                    let pl = cli.create_playlist(&name, "Disimpan dari antrean desktop").await?;
                    for t in tracks {
                        let _ = cli.add_track_to_playlist(&pl.id, &t.id).await;
                    }
                    Ok::<_, anyhow::Error>(pl)
                }
                .await
                .map_err(|e| e.to_string());
                post_ui(UiMsg::PlaylistCreated(res));
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_lyric_offset_step(move |delta| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            let next = (s.lyric_offset_ms + delta as i64 * 100).clamp(-10_000, 10_000);
            s.lyric_offset_ms = next;
            if let Some(tid) = s.current_track().map(|t| t.id.clone()) {
                let _ = s.store.set_lyric_offset_ms(&tid, next);
            }
            u.set_lyric_offset_ms(next as i32);
            u.set_status_text(format!("Offset lirik: {} ms", next).into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_sleep_timer_start(move |minutes| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            if minutes <= 0 {
                s.sleep_deadline = None;
                s.sleep_end_of_track = false;
                s.sleep_label.clear();
                u.set_sleep_timer_label("".into());
                u.set_status_text("Sleep timer dibatalkan.".into());
            } else {
                s.sleep_deadline = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
                s.sleep_end_of_track = false;
                s.sleep_label = format!("{minutes} menit");
                u.set_sleep_timer_label(s.sleep_label.clone().into());
                u.set_status_text(format!("Sleep timer aktif: {minutes} menit.").into());
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_sleep_timer_end_of_track(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.sleep_deadline = None;
            s.sleep_end_of_track = true;
            s.sleep_label = "akhir lagu".into();
            u.set_sleep_timer_label(s.sleep_label.clone().into());
            u.set_status_text("Sleep timer: berhenti di akhir lagu.".into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_open_web_player(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let s = st.borrow();
            let Some(track) = s.current_track() else {
                u.set_status_text("Tidak ada lagu aktif untuk dibagikan.".into());
                return;
            };
            let Some(acct) = s.store.active_account().ok().flatten() else { return };
            let base = acct
                .server_url
                .replace("api.", "")
                .trim_end_matches('/')
                .to_string();
            let url = format!("{base}/player?track={}", track.id);
            let mut cmd = if cfg!(target_os = "windows") {
                let mut c = std::process::Command::new("cmd");
                c.args(["/C", "start", "", &url]);
                c
            } else if cfg!(target_os = "macos") {
                let mut c = std::process::Command::new("open");
                c.arg(&url);
                c
            } else {
                let mut c = std::process::Command::new("xdg-open");
                c.arg(&url);
                c
            };
            let _ = cmd.spawn();
            u.set_status_text(format!("Membuka web player: {url}").into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_eq_toggled(move |enabled| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.settings.eq_enabled = enabled;
            s.audio.set_eq_config(eq_config_from_settings(&s.settings));
            let _ = s.store.save_settings(&s.settings);
            u.set_eq_enabled(enabled);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_eq_preset_cycled(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let presets = ["flat", "harman", "warm_vocal", "bass_boost", "acoustic"];
            let mut s = st.borrow_mut();
            let idx = presets
                .iter()
                .position(|p| *p == s.settings.eq_preset)
                .unwrap_or(0);
            let next = presets[(idx + 1) % presets.len()];
            if let Some((preamp, bands)) = EqConfig::preset_gains(next) {
                s.settings.eq_preset = next.to_string();
                s.settings.eq_preamp_db = preamp;
                s.settings.eq_bands = bands;
                s.settings.eq_mode = "geq".to_string();
                s.settings.eq_enabled = true;
                s.audio.set_eq_config(eq_config_from_settings(&s.settings));
                let _ = s.store.save_settings(&s.settings);
                u.set_eq_enabled(true);
                u.set_eq_preset_label(next.to_uppercase().replace('_', " ").into());
                u.set_profile_status(format!("EQ preset: {next}").into());
                u.set_status_text(format!("EQ preset: {next}").into());
            }
        });
    }

    {
        let st = state.clone();
        ui.on_crossfeed_toggled(move |enabled| {
            let mut s = st.borrow_mut();
            s.settings.crossfeed_enabled = enabled;
            s.audio.set_eq_config(eq_config_from_settings(&s.settings));
            let _ = s.store.save_settings(&s.settings);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_balance_step(move |delta| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.settings.balance_lr_db = (s.settings.balance_lr_db + delta as f32 * 0.5)
                .clamp(-12.0, 12.0);
            s.audio.set_eq_config(eq_config_from_settings(&s.settings));
            let _ = s.store.save_settings(&s.settings);
            u.set_balance_lr_db(s.settings.balance_lr_db);
            u.set_status_text(format!("Balance L/R: {:+.1} dB", s.settings.balance_lr_db).into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_import_autoeq(move |path| {
            let Some(u) = ui_w.upgrade() else { return };
            let path = path.trim().to_string();
            if path.is_empty() {
                u.set_status_text("Path berkas AutoEQ .txt wajib diisi.".into());
                return;
            }
            let raw = match std::fs::read_to_string(&path) {
                Ok(raw) => raw,
                Err(err) => {
                    u.set_status_text(format!("Gagal membaca AutoEQ: {err}").into());
                    return;
                }
            };
            let fallback = std::path::Path::new(&path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("AutoEQ");
            let parsed = parse_autoeq_txt(&raw, fallback);
            if parsed.filters.is_empty() {
                u.set_status_text("Tidak ada filter PEQ yang terbaca.".into());
                return;
            }
            let mut s = st.borrow_mut();
            s.settings.eq_enabled = true;
            s.settings.eq_mode = "peq".to_string();
            s.settings.peq_profile_name = parsed.name.clone();
            s.settings.eq_preamp_db = parsed.preamp_db;
            s.settings.peq_filters = parsed.filters.clone();
            s.audio.set_eq_config(eq_config_from_settings(&s.settings));
            let _ = s.store.save_settings(&s.settings);
            u.set_eq_enabled(true);
            u.set_eq_mode("peq".into());
            u.set_peq_profile_name(parsed.name.clone().into());
            u.set_profile_status(format!("AutoEQ dimuat: {} ({} filter)", parsed.name, parsed.filters.len()).into());
            u.set_status_text(format!("AutoEQ dimuat: {} ({} filter)", parsed.name, parsed.filters.len()).into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_save_output_profile(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let s = st.borrow();
            let key = if !s.settings.direct_dac_device.trim().is_empty() && s.settings.direct_dac_device != "auto" {
                format!("dac:{}", s.settings.direct_dac_device)
            } else if !s.settings.output_device.trim().is_empty() {
                format!("out:{}", s.settings.output_device)
            } else {
                "default".to_string()
            };
            let display = if s.settings.output_device.trim().is_empty() {
                "Default Output".to_string()
            } else {
                s.settings.output_device.clone()
            };
            let mut profile = OutputDeviceProfile::default_for(&key, &display, "desktop");
            profile.exclusive_bit_perfect = s.settings.exclusive_bit_perfect;
            profile.bit_perfect_app_volume = s.settings.bit_perfect_app_volume;
            profile.eq_enabled = s.settings.eq_enabled;
            profile.eq_preset = s.settings.eq_preset.clone();
            match s.store.upsert_output_profile(profile) {
                Ok(_) => {
                    u.set_profile_status("Profil output tersimpan.".into());
                    u.set_status_text("Profil output tersimpan.".into());
                }
                Err(err) => u.set_status_text(format!("Gagal simpan profil output: {err}").into()),
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_refresh_vault(move || {
            let Some(u) = ui_w.upgrade() else { return };
            load_library_and_profile(&u, &st);
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_upload_vault(move |path| {
            let Some(u) = ui_w.upgrade() else { return };
            let path = path.trim().to_string();
            if path.is_empty() {
                u.set_profile_status("Path berkas audio wajib diisi.".into());
                return;
            }
            let cli = st.borrow().client.clone();
            let Some(cli) = cli else { return };
            let rt = st.borrow().rt.clone();
            u.set_profile_status("Mengunggah berkas ke Vault...".into());
            rt.spawn(async move {
                let file_path = std::path::PathBuf::from(&path);
                let filename = file_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("audio.flac")
                    .to_string();
                match cli
                    .upload_vault_file_with_progress(&file_path, &filename, |_, _, _| {})
                    .await
                {
                    Ok(()) => post_ui(UiMsg::VaultActionDone(format!(
                        "\"{filename}\" berhasil diunggah ke Vault."
                    ))),
                    Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                        "Gagal mengunggah ke Vault: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_vault_select(move |id| {
            let Some(u) = ui_w.upgrade() else { return };
            let id_s = id.to_string();
            let mut s = st.borrow_mut();
            if s.vault_selected.contains(&id_s) {
                s.vault_selected.remove(&id_s);
            } else {
                s.vault_selected.insert(id_s);
            }
            u.set_vault_selected_count(s.vault_selected.len() as i32);
            u.set_vault_tracks(build_vault_model(&s));
            u.set_vault_group_rows(build_vault_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_select_all_vault(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            if s.vault_selected.len() == s.vault_tracks.len() && !s.vault_tracks.is_empty() {
                s.vault_selected.clear();
            } else {
                s.vault_selected = s.vault_tracks.iter().map(|t| t.id.clone()).collect();
            }
            u.set_vault_selected_count(s.vault_selected.len() as i32);
            u.set_vault_tracks(build_vault_model(&s));
            u.set_vault_group_rows(build_vault_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_delete_selected_vault(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let (cli, rt, ids) = {
                let mut s = st.borrow_mut();
                let ids: Vec<String> = s.vault_selected.iter().cloned().collect();
                if ids.is_empty() {
                    u.set_profile_status("Pilih minimal satu lagu Vault.".into());
                    return;
                }
                s.vault_selected.clear();
                u.set_vault_selected_count(0);
                (s.client.clone(), s.rt.clone(), ids)
            };
            let Some(cli) = cli else { return };
            u.set_profile_status(format!("Menghapus {} lagu Vault...", ids.len()).into());
            rt.spawn(async move {
                match cli.delete_vault_tracks(&ids, true).await {
                    Ok(res) => post_ui(UiMsg::VaultActionDone(format!(
                        "{} lagu dihapus dari Vault.",
                        res.deleted
                    ))),
                    Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                        "Gagal menghapus lagu Vault: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_set_vault_visibility(move |visibility| {
            let Some(u) = ui_w.upgrade() else { return };
            let vis = match visibility.as_str() {
                "public_stream" | "public_download" | "private" => visibility.to_string(),
                _ => return,
            };
            let (cli, rt, ids) = {
                let s = st.borrow();
                let ids: Vec<String> = s.vault_selected.iter().cloned().collect();
                if ids.is_empty() {
                    u.set_profile_status("Pilih minimal satu lagu Vault.".into());
                    return;
                }
                (s.client.clone(), s.rt.clone(), ids)
            };
            let Some(cli) = cli else { return };
            u.set_profile_status(format!("Mengubah visibilitas {} lagu...", ids.len()).into());
            rt.spawn(async move {
                match cli.update_vault_visibility(&ids, &vis).await {
                    Ok(res) => post_ui(UiMsg::VaultActionDone(format!(
                        "{} lagu diubah ke {}.",
                        res.updated, res.visibility
                    ))),
                    Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                        "Gagal mengubah visibilitas: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_save_vault_metadata(move |id, title, artist, album| {
            let Some(u) = ui_w.upgrade() else { return };
            let target_id = if id.trim().is_empty() {
                st.borrow()
                    .vault_selected
                    .iter()
                    .next()
                    .cloned()
                    .unwrap_or_default()
            } else {
                id.trim().to_string()
            };
            if target_id.is_empty() {
                u.set_profile_status("Pilih satu lagu Vault terlebih dahulu.".into());
                return;
            }
            let title = title.trim().to_string();
            let artist = artist.trim().to_string();
            let album = album.trim().to_string();
            if title.is_empty() {
                u.set_profile_status("Judul lagu wajib diisi.".into());
                return;
            }
            let (cli, rt, store, track_no) = {
                let s = st.borrow();
                let track_no = s
                    .vault_tracks
                    .iter()
                    .find(|t| t.id == target_id)
                    .map(|t| t.track_no.max(1))
                    .unwrap_or(1);
                (s.client.clone(), s.rt.clone(), s.store.clone(), track_no)
            };
            let Some(cli) = cli else { return };
            u.set_profile_status("Menyimpan metadata Vault...".into());
            rt.spawn(async move {
                match cli
                    .update_vault_track_metadata(&target_id, &title, &artist, &album, track_no)
                    .await
                {
                    Ok(true) => post_ui(UiMsg::VaultActionDone(
                        "Metadata Vault diperbarui di server.".into(),
                    )),
                    Ok(false) => {
                        let saved = store.save_track_meta_override(&TrackMetaOverride {
                            track_id: target_id.clone(),
                            title: title.clone(),
                            artist: artist.clone(),
                            album: album.clone(),
                            track_no,
                        });
                        match saved {
                            Ok(()) => post_ui(UiMsg::VaultActionDone(
                                "Endpoint edit server belum aktif; metadata disimpan lokal di perangkat.".into(),
                            )),
                            Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                                "Gagal menyimpan override lokal: {err}"
                            ))),
                        }
                    }
                    Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                        "Gagal memperbarui metadata: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_collections_tab_changed(move |tab| {
            let Some(u) = ui_w.upgrade() else { return };
            let tab_s = tab.to_string();
            let mut s = st.borrow_mut();
            match tab_s.as_str() {
                "favorites" => {
                    s.selected_playlist_id.clear();
                    s.collection_tracks = s.favorite_tracks.clone();
                    u.set_selected_playlist_id("".into());
                    u.set_selected_playlist_name("".into());
                    u.set_collection_tracks(build_track_model(&s, &s.collection_tracks));
                }
                "playlists" => {
                    if s.selected_playlist_id.is_empty() {
                        if let Some(pl) = s.playlists.first().cloned() {
                            let cli = s.client.clone();
                            let rt = s.rt.clone();
                            drop(s);
                            if let Some(cli) = cli {
                                u.set_status_text("Memuat playlist...".into());
                                rt.spawn(async move {
                                    if let Ok(detail) = cli.get_playlist(&pl.id).await {
                                        post_ui(UiMsg::PlaylistTracksLoaded {
                                            id: detail.playlist.id,
                                            name: detail.playlist.name,
                                            tracks: detail.tracks,
                                        });
                                    }
                                });
                            }
                        }
                    }
                }
                _ => {}
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_vault_group(move |kind, key| {
            let Some(u) = ui_w.upgrade() else { return };
            let kind_s = kind.to_string();
            let key_s = key.to_string();
            let mut s = st.borrow_mut();
            if kind_s == "artist" {
                if !s.vault_expanded_artists.remove(&key_s) {
                    s.vault_expanded_artists.insert(key_s);
                }
            } else if kind_s == "album" {
                if !s.vault_expanded_albums.remove(&key_s) {
                    s.vault_expanded_albums.insert(key_s);
                }
            }
            u.set_vault_group_rows(build_vault_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_vault_group_mode_changed(move |mode| {
            let Some(u) = ui_w.upgrade() else { return };
            let mode_s = match mode.as_str() {
                "artist" | "album" | "file" => mode.to_string(),
                _ => "artist".to_string(),
            };
            let mut s = st.borrow_mut();
            s.vault_group_mode = mode_s.clone();
            u.set_vault_group_mode(mode_s.into());
            u.set_vault_group_rows(build_vault_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_vault_search_changed(move |query| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.vault_search = query.to_string();
            u.set_vault_group_rows(build_vault_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_delete_vault_track(move |id| {
            let Some(u) = ui_w.upgrade() else { return };
            let id_s = id.to_string();
            let (cli, rt) = {
                let mut s = st.borrow_mut();
                s.vault_selected.remove(&id_s);
                u.set_vault_selected_count(s.vault_selected.len() as i32);
                (s.client.clone(), s.rt.clone())
            };
            let Some(cli) = cli else { return };
            u.set_profile_status("Menghapus lagu Vault...".into());
            rt.spawn(async move {
                match cli.delete_vault_tracks(&[id_s.clone()], true).await {
                    Ok(res) => post_ui(UiMsg::VaultActionDone(format!(
                        "{} lagu dihapus dari Vault.",
                        res.deleted
                    ))),
                    Err(err) => post_ui(UiMsg::VaultActionDone(format!(
                        "Gagal menghapus lagu Vault: {err}"
                    ))),
                }
            });
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_toggle_offline_group(move |kind, key| {
            let Some(u) = ui_w.upgrade() else { return };
            let kind_s = kind.to_string();
            let key_s = key.to_string();
            let mut s = st.borrow_mut();
            if kind_s == "artist" {
                if !s.offline_expanded_artists.remove(&key_s) {
                    s.offline_expanded_artists.insert(key_s);
                }
            } else if kind_s == "album" {
                if !s.offline_expanded_albums.remove(&key_s) {
                    s.offline_expanded_albums.insert(key_s);
                }
            }
            u.set_offline_group_rows(build_offline_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_offline_group_mode_changed(move |mode| {
            let Some(u) = ui_w.upgrade() else { return };
            let mode_s = match mode.as_str() {
                "artist" | "album" | "recent" => mode.to_string(),
                _ => "artist".to_string(),
            };
            let mut s = st.borrow_mut();
            s.offline_group_mode = mode_s.clone();
            u.set_offline_group_mode(mode_s.into());
            u.set_offline_group_rows(build_offline_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_offline_search_changed(move |query| {
            let Some(u) = ui_w.upgrade() else { return };
            let mut s = st.borrow_mut();
            s.offline_search = query.to_string();
            u.set_offline_group_rows(build_offline_group_model(&s));
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_cache_album(move || {
            let Some(u) = ui_w.upgrade() else { return };
            let ids: Vec<String> = {
                let s = st.borrow();
                s.detail_tracks
                    .iter()
                    .filter(|t| !s.cached_ids.contains(&t.id))
                    .map(|t| t.id.clone())
                    .collect()
            };
            if ids.is_empty() {
                u.set_status_text("Semua lagu album sudah tersimpan offline.".into());
                return;
            }
            for id in ids {
                toggle_offline_cache(&u, &st, id);
            }
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_eq_mode_changed(move |mode| {
            let Some(u) = ui_w.upgrade() else { return };
            let mode_s = match mode.as_str() {
                "peq" => "peq".to_string(),
                _ => "geq".to_string(),
            };
            {
                let mut s = st.borrow_mut();
                s.settings.eq_mode = mode_s.clone();
                s.audio.set_eq_config(eq_config_from_settings(&s.settings));
                let _ = s.store.save_settings(&s.settings);
            }
            u.set_eq_mode(mode_s.into());
        });
    }

    {
        let ui_w = ui.as_weak();
        let st = state.clone();
        ui.on_balance_reset(move || {
            let Some(u) = ui_w.upgrade() else { return };
            {
                let mut s = st.borrow_mut();
                s.settings.balance_lr_db = 0.0;
                s.audio.set_eq_config(eq_config_from_settings(&s.settings));
                let _ = s.store.save_settings(&s.settings);
            }
            u.set_balance_lr_db(0.0);
            u.set_status_text("Balance L/R: 0.0 dB".into());
        });
    }
}

fn connect_with_account(ui: &MainWindow, state: &Rc<RefCell<AppState>>, acct: SavedAccount) {
    reset_playback_state(ui, state);
    if acct.token.trim().is_empty() {
        ui.set_logged_in(false);
        ui.set_login_server_url(acct.server_url.into());
        ui.set_login_username(acct.username.into());
        ui.set_login_error(
            "Token sesi belum tersimpan untuk akun ini. Silakan masuk sekali lagi.".into(),
        );
        return;
    }
    if let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
        {
            let mut s = state.borrow_mut();
            s.client = Some(cli);
            s.account_id = acct.id.clone();
            s.audio.set_stream_cache_account(&acct.id);
            if let Ok(Some(session)) = s.store.load_playback_session(&acct.id) {
                s.queue = session.queue;
                s.queue_index = if s.queue.is_empty() {
                    None
                } else {
                    Some(session.current_index.min(s.queue.len() - 1))
                };
                s.shuffle_on = session.shuffle_on;
                s.repeat_on = session.repeat_on;
                ui.set_shuffle(s.shuffle_on);
                ui.set_repeat_on(s.repeat_on);
                if let Some(ai) = s.queue_index {
                    s.shuffle_order = if s.shuffle_on {
                        build_shuffle_order(s.queue.len(), ai)
                    } else {
                        Vec::new()
                    };
                }
                ui.set_queue_tracks(build_track_model_indexed(
                    &s,
                    &s.queue,
                    s.queue_index,
                ));
                if let Some(trk) = s.current_track().cloned() {
                    ui.set_cur_title(trk.title.clone().into());
                    ui.set_cur_artist(trk.artist.to_uppercase().into());
                    ui.set_cur_spec(trk.quality_label().into());
                    ui.set_cur_album_line(trk.album.to_uppercase().into());
                    ui.set_cur_quality_badge(trk.quality_label().into());
                    ui.set_cur_is_hi_res(trk.is_hi_res());
                    ui.set_cur_favorite(trk.favorite);
                    ui.set_progress(if trk.duration_ms > 0 {
                        (session.position_ms as f32 / trk.duration_ms as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    });
                    ui.set_time_elapsed(format_ms(session.position_ms).into());
                    ui.set_time_total(format_ms(trk.duration_ms.max(0) as u64).into());
                }
            }
        }
        ui.set_logged_in(true);
        ui.set_show_add_account(false);
        ui.set_login_server_url(acct.server_url.clone().into());
    ui.set_profile_username(acct.username.clone().into());
    ui.set_profile_subtitle(
        format!(
            "{} · {}",
            acct.server_url,
            normalize_tier(&acct.tier).to_uppercase()
        )
        .into(),
    );
        refresh_accounts_and_cache_ui(ui, &state.borrow());
        load_library_and_profile(ui, state);
    }
}

fn eq_config_from_settings(s: &AppSettings) -> EqConfig {
    EqConfig {
        enabled: s.eq_enabled,
        mode: s.eq_mode.clone(),
        preset: s.eq_preset.clone(),
        preamp_db: s.eq_preamp_db,
        bands: s.eq_bands,
        peq_filters: s.peq_filters.clone(),
        balance_lr_db: s.balance_lr_db,
        crossfeed_enabled: s.crossfeed_enabled,
        crossfeed_level: s.crossfeed_level,
    }
}

fn save_playback_session(state: &AppState) {
    if state.account_id.trim().is_empty() {
        return;
    }
    let snap = state.audio.snapshot();
    let updated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let session = PlaybackSessionSnapshot {
        queue: state.queue.clone(),
        current_index: state.queue_index.unwrap_or(0),
        position_ms: snap.position_ms,
        shuffle_on: state.shuffle_on,
        repeat_on: state.repeat_on,
        updated_at,
    };
    let _ = state.store.save_playback_session(&state.account_id, &session);
    if state.settings.remember_track_position {
        if let Some(track) = state.current_track() {
            if !track.id.starts_with("local::") {
                let _ = state.store.set_track_progress(
                    &state.account_id,
                    &track.id,
                    snap.position_ms,
                    track.duration_ms.max(0),
                );
            }
        }
    }
}

fn load_library_and_profile(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    load_albums(ui, state);

    let (cli, rt) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone())
    };

    {
        let cli_profile = cli.clone();
        rt.spawn(async move {
            let res = async {
                let user = cli_profile
                    .get_me_profile()
                    .await
                    .map_err(|e| e.to_string())?;
                let version = avatar_version_from_url(&user.avatar_url);
                let avatar = if user.id > 0 && !version.is_empty() {
                    cli_profile
                        .fetch_user_avatar_bytes(user.id, &version)
                        .await
                        .ok()
                        .and_then(|bytes| decode_pixel_buffer(&bytes))
                } else {
                    None
                };
                Ok::<_, String>((user, avatar))
            }
            .await;
            match res {
                Ok((user, avatar)) => post_ui(UiMsg::ProfileLoaded {
                    profile: Ok(user),
                    avatar,
                    message: None,
                }),
                Err(err) => post_ui(UiMsg::ProfileLoaded {
                    profile: Err(err),
                    avatar: None,
                    message: None,
                }),
            }
        });
    }

    rt.spawn(async move {
        let (fav_res, pl_res, quota_res, vault_res) = tokio::join!(
            cli.list_favorites(),
            cli.list_playlists(),
            cli.vault_quota(),
            cli.list_all_tracks("personal", "", "", "")
        );
        let (stats_res, hist_res) = tokio::join!(cli.get_me_stats(5), cli.list_history(200));
        let history = hist_res.ok().map(|h| h.history);
        let stats = match stats_res {
            Ok(Some(st)) => Some(st),
            _ => None,
        };
        let stats_capped = stats
            .as_ref()
            .map(|st| st.history_capped)
            .unwrap_or_else(|| history.as_ref().map(|h| h.len() >= 200).unwrap_or(false));
        post_ui(UiMsg::ProfileDataLoaded {
            favorites: fav_res.ok().map(|f| f.tracks),
            playlists: pl_res.ok().map(|p| p.playlists),
            history,
            stats,
            stats_capped,
            quota: quota_res.ok(),
        });
        post_ui(UiMsg::VaultTracksLoaded(
            vault_res.map(|p| p.tracks).map_err(|e| e.to_string()),
        ));
    });
}

fn avatar_version_from_url(url: &str) -> String {
    let query = url.split('?').nth(1).unwrap_or("");
    query
        .split('&')
        .find_map(|p| p.strip_prefix("v=").map(|v| v.to_string()))
        .unwrap_or_default()
}

fn load_albums(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    let (cli, rt, scope, q) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone(), s.active_scope.clone(), s.search_query.clone())
    };
    ui.set_status_text("Memuat pustaka...".into());

    rt.spawn(async move {
        let res = cli
            .list_albums(&scope, &q, "recent", 60, 0)
            .await
            .map(|p| p.albums)
            .map_err(|e| e.to_string());
        post_ui(UiMsg::AlbumsLoaded(res));
    });
    let (cli_tracks, rt_tracks, scope_t, q_t) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        (c, s.rt.clone(), s.active_scope.clone(), s.search_query.clone())
    };
    rt_tracks.spawn(async move {
        let res = cli_tracks
            .list_all_tracks(&scope_t, &q_t, "", "")
            .await
            .map(|p| p.tracks)
            .map_err(|e| e.to_string());
        post_ui(UiMsg::TracksLoaded(res));
    });
}

fn build_filtered_library_tracks(state: &AppState) -> ModelRc<TrackRowData> {
    let mut list: Vec<PlayerTrack> = state
        .library_tracks
        .iter()
        .filter(|t| !state.hi_res_only || t.is_hi_res())
        .cloned()
        .collect();
    match state.sort_mode.as_str() {
        "title" => list.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
        "artist" => list.sort_by(|a, b| {
            a.artist
                .to_lowercase()
                .cmp(&b.artist.to_lowercase())
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        }),
        "quality" => list.sort_by(|a, b| {
            b.is_hi_res()
                .cmp(&a.is_hi_res())
                .then_with(|| b.sample_rate.cmp(&a.sample_rate))
        }),
        _ => {}
    }
    build_track_model(state, &list)
}

fn prefetch_covers(ui: &MainWindow, state: &Rc<RefCell<AppState>>, hashes: Vec<String>) {
    let (cli, rt, store, missing) = {
        let mut s = state.borrow_mut();
        let Some(c) = s.client.clone() else { return };
        let mut todo = Vec::new();
        for h in hashes {
            if s.cover_cache.contains_key(&h) {
                continue;
            }
            if let Ok(Some(path)) = s.store.read_or_write_cover(&h, None) {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Some(buf) = decode_pixel_buffer(&bytes) {
                        s.cover_cache.insert(h.clone(), Image::from_rgba8(buf));
                        continue;
                    }
                }
            }
            if !todo.contains(&h) {
                todo.push(h);
            }
        }
        (c, s.rt.clone(), s.store.clone(), todo)
    };

    if missing.is_empty() {
        ui.set_albums(build_album_model(&state.borrow()));
        return;
    }

    rt.spawn(async move {
        let mut decoded_batch = Vec::new();
        for h in missing.into_iter().take(24) {
            if let Ok(bytes) = cli.fetch_cover_bytes(&h).await {
                let _ = store.read_or_write_cover(&h, Some(&bytes));
                if let Some(buf) = decode_pixel_buffer(&bytes) {
                    decoded_batch.push((h, buf));
                }
            }
        }
        if !decoded_batch.is_empty() {
            post_ui(UiMsg::CoversDecoded(decoded_batch));
        }
    });
}

fn dedup_queue_with_target(tracks: Vec<PlayerTrack>, idx: usize) -> (Vec<PlayerTrack>, usize) {
    if tracks.is_empty() || idx >= tracks.len() {
        return (tracks, 0);
    }
    let target_id = tracks[idx].id.clone();
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(tracks.len());
    for t in tracks {
        if seen.insert(t.id.clone()) {
            unique.push(t);
        }
    }
    let new_idx = unique
        .iter()
        .position(|t| t.id == target_id)
        .unwrap_or(0);
    (unique, new_idx)
}

fn start_queue_at(
    ui: &MainWindow,
    state: &Rc<RefCell<AppState>>,
    tracks: Vec<PlayerTrack>,
    idx: usize,
) {
    start_queue_at_internal(ui, state, tracks, idx, 0, false);
}

fn build_shuffle_order(len: usize, anchor_idx: usize) -> Vec<usize> {
    if len == 0 {
        return Vec::new();
    }
    let anchor = anchor_idx.min(len - 1);
    let mut rest: Vec<usize> = (0..len).filter(|&i| i != anchor).collect();
    if rest.len() > 1 {
        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        for i in (1..rest.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed as usize) % (i + 1);
            rest.swap(i, j);
        }
    }
    let mut order = Vec::with_capacity(len);
    order.push(anchor);
    order.extend(rest);
    order
}

fn resolve_next_queue_index(
    len: usize,
    cur_idx: usize,
    shuffle_on: bool,
    shuffle_order: &[usize],
    repeat_on: bool,
    delta: isize,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let cur = cur_idx.min(len - 1);
    if shuffle_on && shuffle_order.len() == len {
        let pos = shuffle_order.iter().position(|&x| x == cur).unwrap_or(0) as isize;
        let next_pos = pos + delta;
        if delta >= 0 {
            if next_pos >= len as isize {
                if repeat_on {
                    shuffle_order.first().copied()
                } else {
                    None
                }
            } else {
                shuffle_order.get(next_pos as usize).copied()
            }
        } else if next_pos < 0 {
            if repeat_on {
                shuffle_order.last().copied()
            } else {
                shuffle_order.first().copied()
            }
        } else {
            shuffle_order.get(next_pos as usize).copied()
        }
    } else if delta >= 0 {
        let nxt = (cur as isize) + delta;
        if nxt >= len as isize {
            if repeat_on { Some(0) } else { None }
        } else {
            Some(nxt as usize)
        }
    } else {
        let prv = (cur as isize) + delta;
        if prv < 0 {
            if repeat_on { Some(len - 1) } else { Some(0) }
        } else {
            Some(prv as usize)
        }
    }
}

fn resolve_is_english(lang: &str) -> bool {
    match lang.trim().to_ascii_lowercase().as_str() {
        "en" | "english" => true,
        "id" | "indonesian" => false,
        _ => {
            let env_lang = std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LC_MESSAGES"))
                .or_else(|_| std::env::var("LANG"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            env_lang.starts_with("en")
        }
    }
}

fn reopen_current_track_if_active(_ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    let s = state.borrow();
    let snap = s.audio.snapshot();
    if !matches!(
        snap.status,
        PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
    ) {
        return;
    }
    let pref_dev = if s.settings.output_device.is_empty() {
        None
    } else {
        Some(s.settings.output_device.clone())
    };
    s.audio
        .reconfigure_output(pref_dev, s.settings.exclusive_bit_perfect);
}

fn start_queue_at_internal(
    ui: &MainWindow,
    state: &Rc<RefCell<AppState>>,
    tracks: Vec<PlayerTrack>,
    idx: usize,
    start_pos_ms: u64,
    preserve_shuffle: bool,
) {
    if tracks.is_empty() || idx >= tracks.len() {
        return;
    }
    let (tracks, idx) = dedup_queue_with_target(tracks, idx);
    let track = tracks[idx].clone();
    let mut start_pos_ms = start_pos_ms;
    if start_pos_ms == 0 {
        let (account_id, remember) = {
            let s = state.borrow();
            (s.account_id.clone(), s.settings.remember_track_position)
        };
        if remember && !track.id.starts_with("local::") {
            if let Ok(Some(prog)) =
                state
                    .borrow()
                    .store
                    .get_track_progress(&account_id, &track.id)
            {
                if prog.duration_ms > 0
                    && prog.position_ms > 1000
                    && prog.position_ms + 4000 < prog.duration_ms as u64
                {
                    start_pos_ms = prog.position_ms;
                }
            }
        }
    }
    let (cli, rt, store, audio, pref_dev, exclusive, auto_lyrics, playback_gen, my_gen) = {
        let mut s = state.borrow_mut();
        let queue_changed = s.queue.len() != tracks.len()
            || s.queue.iter().zip(tracks.iter()).any(|(a, b)| a.id != b.id);
        let len = tracks.len();
        s.queue = tracks;
        s.queue_index = Some(idx);
        if s.shuffle_on {
            if !preserve_shuffle || queue_changed || s.shuffle_order.len() != len {
                s.shuffle_order = build_shuffle_order(len, idx);
            }
        } else {
            s.shuffle_order.clear();
        }
        s.lyrics.clear();
        s.plain_lyrics.clear();
        s.lyrics_source.clear();
        s.last_active_lyric_idx = -1;
        let next_gen = s.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
        s.last_ended_gen = None;
        s.lyric_offset_ms = s.store.get_lyric_offset_ms(&track.id).unwrap_or(0);
        ui.set_lyric_offset_ms(s.lyric_offset_ms as i32);
        // Tandai audio Loading secara sinkron agar 60ms tick timer tidak salah baca status Ended lama
        s.audio.mark_loading();
        (
            s.client.clone(),
            s.rt.clone(),
            s.store.clone(),
            s.audio.clone(),
            if s.settings.output_device.is_empty() {
                None
            } else {
                Some(s.settings.output_device.clone())
            },
            s.settings.exclusive_bit_perfect,
            s.settings.auto_lyrics_enabled,
            s.playback_gen.clone(),
            next_gen,
        )
    };

    {
        let mut s = state.borrow_mut();
        ui.set_cur_title(track.title.clone().into());
        ui.set_cur_artist(track.artist.to_uppercase().into());
        ui.set_cur_spec(track.quality_label().into());
        ui.set_cur_album_line(track.album.to_uppercase().into());
        ui.set_cur_quality_badge(track.quality_label().into());
        ui.set_cur_is_hi_res(track.is_hi_res());
        ui.set_cur_detail_codec(track.codec_container_text().into());
        ui.set_cur_detail_sample(track.sample_format_text().into());
        ui.set_cur_detail_bitrate(track.bitrate_text().into());
        ui.set_cur_detail_channels(track.channels_text().into());
        ui.set_cur_detail_size(track.size_text().into());
        ui.set_cur_pos_str(format!("{:02}.", idx + 1).into());
        ui.set_cur_favorite(track.favorite);
        ui.set_time_elapsed("00:00".into());
        ui.set_time_total(format_ms(track.duration_ms.max(0) as u64).into());
        ui.set_progress(0.0);
        ui.set_playing(true);
        ui.set_plain_lyrics("".into());
        ui.set_lyrics_source("".into());
        ui.set_lyric_lines(ModelRc::new(VecModel::<LyricRowData>::default()));
        ui.set_active_lyric_index(-1);
        sync_current_cover(ui, &s);
        refresh_track_list_models(ui, &s);
        sync_os_media_metadata(&mut s);
        sync_os_media_playback(&mut s, PlaybackStatus::Playing, 0);
    }
    save_playback_session(&state.borrow());

    if let Ok(Some(local_path)) = store.get_cached_track_path(&track.id) {
        audio.play_at(
            AudioInput::LocalFile {
                path: local_path,
                codec_hint: track.codec.clone(),
            },
            pref_dev,
            exclusive,
            start_pos_ms,
        );
    } else if let Some(ref c) = cli {
        let c_play = c.clone();
        let track_id = track.id.clone();
        let codec_hint = track.codec.clone();
        let gen_ref = playback_gen.clone();
        rt.spawn(async move {
            match c_play.track_stream(&track_id).await {
                Ok(stream) => {
                    if gen_ref.load(Ordering::SeqCst) != my_gen {
                        return;
                    }
                    let full_url = c_play.resolve_asset_url(&stream.url);
                    let auth_header = c_play.stream_auth_header(&stream);
                    audio.play_at(
                        AudioInput::HttpUrl {
                            url: full_url,
                            codec_hint,
                            expected_bytes_per_sec: None,
                            auth_header,
                        },
                        pref_dev,
                        exclusive,
                        start_pos_ms,
                    );
                }
                Err(err) => {
                    if gen_ref.load(Ordering::SeqCst) == my_gen {
                        post_ui(UiMsg::PlaybackFailed(err.to_string()));
                    }
                }
            }
        });
    }

    // Ambil lirik (prioritas: Server -> SQLite Cache -> Online multi-provider) + catat riwayat
    {
        let cli_opt = cli.clone();
        let store_lyr = store.clone();
        let tid = track.id.clone();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let album = track.album.clone();
        let dur_ms = track.duration_ms;
        let cache_key = format!(
            "{}::{}",
            artist.trim().to_ascii_lowercase(),
            title.trim().to_ascii_lowercase()
        );
        rt.spawn(async move {
            let mut server_lyr = None;
            if let Some(c) = cli_opt {
                let _ = c.record_history(&tid, dur_ms).await;
                // Jika pengguna sudah pernah menyimpan pilihan sumber lirik di cache SQLite, hormati itu dulu.
                if let Ok(Some((lines, text, source))) = store_lyr.get_cached_lyrics(&cache_key) {
                    let lines = clean_lyric_lines(lines);
                    let text = clean_plain_lyrics(&text);
                    if !lines.is_empty() || !text.is_empty() {
                        post_ui(UiMsg::LyricsLoaded {
                            track_id: tid,
                            lines,
                            text,
                            source,
                        });
                        return;
                    }
                }
                server_lyr = c.track_lyrics(&tid).await.ok();
            } else if let Ok(Some((lines, text, source))) = store_lyr.get_cached_lyrics(&cache_key) {
                let lines = clean_lyric_lines(lines);
                let text = clean_plain_lyrics(&text);
                if !lines.is_empty() || !text.is_empty() {
                    post_ui(UiMsg::LyricsLoaded {
                        track_id: tid,
                        lines,
                        text,
                        source,
                    });
                    return;
                }
            }
            if let Some(l) = server_lyr {
                let lines = clean_lyric_lines(l.lines);
                let text = clean_plain_lyrics(&l.text);
                if !lines.is_empty() || !text.is_empty() {
                    post_ui(UiMsg::LyricsLoaded {
                        track_id: tid,
                        lines,
                        text,
                        source: "Server".to_string(),
                    });
                    return;
                }
            }
            if auto_lyrics {
                if let Some(fetched) = fetch_online_lyrics(&title, &artist, &album, dur_ms).await {
                    let lines = clean_lyric_lines(fetched.lines);
                    let text = clean_plain_lyrics(&fetched.text);
                    if !lines.is_empty() || !text.is_empty() {
                        let _ = store_lyr.save_cached_lyrics(
                            &cache_key,
                            &fetched.source,
                            &lines,
                            &text,
                        );
                        post_ui(UiMsg::LyricsLoaded {
                            track_id: tid,
                            lines,
                            text,
                            source: fetched.source,
                        });
                    }
                }
            }
        });
    }
}

fn toggle_play_or_resume(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    let s = state.borrow();
    let snap = s.audio.snapshot();
    match snap.status {
        PlaybackStatus::Playing => {
            s.audio.pause();
            ui.set_playing(false);
            drop(s);
            sync_tray(&state.borrow());
        }
        PlaybackStatus::Paused => {
            s.audio.resume();
            ui.set_playing(true);
            drop(s);
            sync_tray(&state.borrow());
        }
        _ => {
            let q = s.queue.clone();
            let idx = s.queue_index;
            drop(s);
            if let Some(i) = idx {
                start_queue_at(ui, state, q, i);
            }
        }
    }
}

fn resolve_cover_uri(state: &AppState, cover_hash: &str) -> Option<String> {
    if cover_hash.trim().is_empty() {
        return None;
    }
    if let Ok(Some(path)) = state.store.read_or_write_cover(cover_hash, None) {
        return Some(format!("file://{}", path.to_string_lossy()));
    }
    state
        .client
        .as_ref()
        .map(|c| c.resolve_asset_url(&format!("/api/v1/covers/{}", cover_hash)))
}

fn sync_os_media_metadata(state: &mut AppState) {
    let cover_uri = state
        .current_track()
        .and_then(|t| resolve_cover_uri(state, &t.cover_hash));
    if let Some((title, artist, album, dur_ms)) = state.current_track().map(|t| {
        (
            t.title.clone(),
            t.artist.clone(),
            t.album.clone(),
            t.duration_ms.max(0) as u64,
        )
    }) {
        state.media.set_metadata(
            &title,
            &artist,
            &album,
            dur_ms,
            cover_uri.as_deref(),
        );
    } else {
        state.media.set_metadata("", "", "", 0, None);
    }
}

fn sync_os_media_playback(state: &mut AppState, status: PlaybackStatus, position_ms: u64) {
    state.media.set_playback(status, position_ms);
}

fn reset_playback_state(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    {
        let mut s = state.borrow_mut();
        s.audio.stop();
        s.queue.clear();
        s.queue_index = None;
        s.albums.clear();
        s.detail_tracks.clear();
        s.collection_tracks.clear();
        s.favorite_tracks.clear();
        s.playlists.clear();
        s.selected_playlist_id.clear();
        s.top_song_tracks.clear();
        s.top_song_counts.clear();
        s.lyrics.clear();
        s.plain_lyrics.clear();
        s.lyrics_source.clear();
        s.last_active_lyric_idx = -1;
        s.shuffle_order.clear();
        s.playback_gen.fetch_add(1, Ordering::SeqCst);
        s.last_ended_gen = None;
        s.disc_angle = 0.0;
        s.last_tray_playing = false;
        s.last_tray_track_id.clear();
        s.last_media_status = PlaybackStatus::Stopped;
        s.last_media_track_id.clear();
        s.media_pos_ticks = 0;
        s.account_id.clear();
        s.lyric_offset_ms = 0;
        s.sleep_deadline = None;
        s.sleep_end_of_track = false;
        s.sleep_label.clear();
        s.profile = None;
        s.avatar = None;

        ui.set_now_open(false);
        ui.set_album_open(false);
        ui.set_has_profile_avatar(false);
        ui.set_profile_status("".into());
        ui.set_profile_display_name("".into());
        ui.set_profile_bio("".into());
        ui.set_profile_email("".into());
        ui.set_profile_tier_label("FREE".into());
        ui.set_profile_tier_style("free".into());
        ui.set_profile_is_owner(false);
        ui.set_profile_password_current("".into());
        ui.set_profile_password_new("".into());
        ui.set_playing(false);
        ui.set_has_cover(false);
        ui.set_cur_title("".into());
        ui.set_cur_artist("".into());
        ui.set_cur_spec("".into());
        ui.set_cur_album_line("".into());
        ui.set_cur_quality_badge("Lossless".into());
        ui.set_cur_is_hi_res(false);
        ui.set_cur_pos_str("00.".into());
        ui.set_cur_favorite(false);
        ui.set_time_elapsed("00:00".into());
        ui.set_time_total("00:00".into());
        ui.set_progress(0.0);
        ui.set_plain_lyrics("".into());
        ui.set_lyrics_source("".into());
        ui.set_lyric_lines(ModelRc::new(VecModel::<LyricRowData>::default()));
        ui.set_active_lyric_index(-1);
        ui.set_albums(ModelRc::new(VecModel::<AlbumCardData>::default()));
        ui.set_detail_tracks(ModelRc::new(VecModel::<TrackRowData>::default()));
        ui.set_queue_tracks(ModelRc::new(VecModel::<TrackRowData>::default()));
        ui.set_collection_tracks(ModelRc::new(VecModel::<TrackRowData>::default()));
        ui.set_playlists(ModelRc::new(VecModel::<PlaylistRowData>::default()));
        ui.set_selected_playlist_id("".into());
        ui.set_selected_playlist_name("".into());
        ui.set_vault_quota_ratio(0.0);
        ui.set_vault_quota_pct("0%".into());
        ui.set_vault_quota_text("0.00 / 0.00 GB · 0%".into());
        let idle_snap = s.audio.snapshot();
        sync_audio_pipeline_to_ui(ui, &idle_snap, &s.settings);
        apply_listening_stats(ui, &mut s, &[]);
        sync_tray(&s);
        sync_os_media_metadata(&mut s);
        sync_os_media_playback(&mut s, PlaybackStatus::Stopped, 0);
    }
}

fn sync_tray(state: &AppState) {
    let snap = state.audio.snapshot();
    let (title, artist) = state
        .current_track()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("Belum ada lagu diputar".into(), "BANKSAL".into()));
    state.tray.update(
        &state.rt,
        TraySnapshot {
            playing: snap.status == PlaybackStatus::Playing,
            title,
            artist,
            window_visible: state.window_visible,
            background_playback: state.settings.background_playback,
        },
    );
}

fn advance_queue(ui: &MainWindow, state: &Rc<RefCell<AppState>>, delta: isize) {
    let (tracks, next_idx) = {
        let mut s = state.borrow_mut();
        let len = s.queue.len();
        if len == 0 {
            return;
        }
        let cur = s.queue_index.unwrap_or(0);
        if s.shuffle_on && s.shuffle_order.len() != len {
            s.shuffle_order = build_shuffle_order(len, cur);
        }
        let Some(target) = resolve_next_queue_index(
            len,
            cur,
            s.shuffle_on,
            &s.shuffle_order,
            s.repeat_on,
            delta,
        ) else {
            return;
        };
        (s.queue.clone(), target)
    };
    start_queue_at_internal(ui, state, tracks, next_idx, 0, true);
}

fn toggle_favorite_by_id(state: &Rc<RefCell<AppState>>, id: String) {
    let (cli, rt, target_fav) = {
        let s = state.borrow();
        let Some(c) = s.client.clone() else { return };
        let cur_fav = s
            .queue
            .iter()
            .chain(s.detail_tracks.iter())
            .chain(s.collection_tracks.iter())
            .find(|t| t.id == id)
            .map(|t| t.favorite)
            .unwrap_or(false);
        (c, s.rt.clone(), !cur_fav)
    };

    rt.spawn(async move {
        if cli.set_favorite(&id, target_fav).await.is_ok() {
            post_ui(UiMsg::FavoriteToggled {
                track_id: id,
                favorite: target_fav,
            });
        }
    });
}

fn download_permitted(track: &PlayerTrack, user_can_download: bool) -> bool {
    if track.id.starts_with("local::") || track.scope == "local" {
        return true;
    }
    if !track.download_allowed
        || (track.scope == "personal" && track.visibility == "public_stream")
    {
        return false;
    }
    user_can_download
}

fn download_blocked_message(track: &PlayerTrack, is_en: bool) -> String {
    if track.scope == "personal" && track.visibility == "public_stream" {
        if is_en {
            "This track is stream-only (downloads are not allowed).".into()
        } else {
            "Lagu ini hanya bisa di-stream (unduhan tidak diizinkan).".into()
        }
    } else if is_en {
        "Your account does not include offline downloads. Subscribe to PRO or PREMIUM first.".into()
    } else {
        "Akun Anda belum termasuk unduhan offline. Berlangganan paket PRO atau PREMIUM terlebih dahulu.".into()
    }
}

fn toggle_offline_cache(ui: &MainWindow, state: &Rc<RefCell<AppState>>, id: String) {
    let is_cached = state.borrow().cached_ids.contains(&id);
    if is_cached {
        {
            let mut s = state.borrow_mut();
            let _ = s.store.remove_cached_track(&id);
            s.cached_ids.remove(&id);
        }
        refresh_accounts_and_cache_ui(ui, &state.borrow());
        refresh_track_list_models(ui, &state.borrow());
        return;
    }

    let (cli, rt, store, track_opt, allowed, is_en) = {
        let s = state.borrow();
        let trk = s
            .detail_tracks
            .iter()
            .chain(s.queue.iter())
            .chain(s.collection_tracks.iter())
            .chain(s.vault_tracks.iter())
            .chain(s.offline_tracks.iter())
            .find(|t| t.id == id)
            .cloned();
        let allowed = trk
            .as_ref()
            .map(|t| download_permitted(t, s.user_can_download))
            .unwrap_or(false);
        (
            s.client.clone(),
            s.rt.clone(),
            s.store.clone(),
            trk,
            allowed,
            resolve_is_english(&s.settings.language),
        )
    };
    let (Some(_cli), Some(trk)) = (cli, track_opt) else { return };
    if !allowed {
        ui.set_status_text(download_blocked_message(&trk, is_en).into());
        return;
    }
    let cli = _cli;
    ui.set_status_text(format!("Mengunduh {} untuk cache offline...", trk.title).into());

    rt.spawn(async move {
        let res = async {
            let stream = cli.track_stream(&trk.id).await?;
            let bytes = cli.download_stream_bytes(&stream).await?;
            store.store_cached_audio(&trk, &bytes)?;
            Ok::<_, anyhow::Error>(trk)
        }
        .await
        .map_err(|e| e.to_string());
        post_ui(UiMsg::OfflineCached(res));
    });
}

fn start_ui_tick_timer(ui: &MainWindow, state: &Rc<RefCell<AppState>>) {
    let timer = Timer::default();
    let ui_w = ui.as_weak();
    let st = state.clone();

    timer.start(TimerMode::Repeated, Duration::from_millis(60), move || {
        drain_ui_mailbox();
        let Some(u) = ui_w.upgrade() else { return };
        let (snap, should_advance, tray_dirty, media_sync) = {
            let mut s = st.borrow_mut();
            let snap = s.audio.snapshot();
            let is_playing = snap.status == PlaybackStatus::Playing;
            if is_playing && s.settings.spin_disc && !s.settings.reduce_motion {
                s.disc_angle = (s.disc_angle + 1.1) % 360.0;
            }
            let cur_id = s
                .current_track()
                .map(|t| t.id.clone())
                .unwrap_or_default();
            let dirty = is_playing != s.last_tray_playing || cur_id != s.last_tray_track_id;
            if dirty {
                s.last_tray_playing = is_playing;
                s.last_tray_track_id = cur_id.clone();
            }
            s.media_pos_ticks = s.media_pos_ticks.wrapping_add(1);
            let media_status_changed =
                snap.status != s.last_media_status || cur_id != s.last_media_track_id;
            if media_status_changed {
                s.last_media_status = snap.status;
                s.last_media_track_id = cur_id;
                s.media_pos_ticks = 0;
            }
            let sync_media = media_status_changed || (is_playing && s.media_pos_ticks % 8 == 0);
            let cur_gen = s.playback_gen.load(Ordering::SeqCst);
            let ended = snap.status == PlaybackStatus::Ended && s.last_ended_gen != Some(cur_gen);
            if ended {
                s.last_ended_gen = Some(cur_gen);
            }
            (snap, ended, dirty, sync_media)
        };
        if tray_dirty {
            sync_tray(&st.borrow());
        }
        if media_sync {
            sync_os_media_playback(&mut st.borrow_mut(), snap.status, snap.position_ms);
        }

        let mut s = st.borrow_mut();
        let dur_ms = snap.duration_ms.max(
            s.current_track()
                .map(|t| t.duration_ms.max(0) as u64)
                .unwrap_or(0),
        );
        u.set_playing(snap.status == PlaybackStatus::Playing);
        sync_audio_pipeline_to_ui(&u, &snap, &s.settings);
        u.set_time_elapsed(format_ms(snap.position_ms).into());
        u.set_time_total(format_ms(dur_ms).into());
        u.set_progress(if dur_ms > 0 {
            (snap.position_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        });
        u.set_disc_angle_deg(s.disc_angle);
        let lyric_update = if !s.lyrics.is_empty() {
            let lyric_pos = (snap.position_ms as i64 + s.lyric_offset_ms).max(0);
            let active_idx = find_active_lyric_index(&s.lyrics, lyric_pos);
            if active_idx != s.last_active_lyric_idx {
                Some(build_lyric_model_with_active(&s.lyrics, lyric_pos))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(err) = snap.last_error {
            u.set_status_text(err.into());
        }
        let sleep_expired = s
            .sleep_deadline
            .map(|d| Instant::now() >= d)
            .unwrap_or(false);
        let sleep_end_now = s.sleep_end_of_track && snap.status == PlaybackStatus::Ended;
        if sleep_expired || sleep_end_now {
            s.audio.pause();
            s.sleep_deadline = None;
            s.sleep_end_of_track = false;
            s.sleep_label.clear();
            u.set_playing(false);
            u.set_sleep_timer_label("".into());
            u.set_status_text("Sleep timer selesai — pemutaran dijeda.".into());
        }
        let should_save = snap.status == PlaybackStatus::Playing && s.media_pos_ticks % 80 == 0;
        drop(s);
        let current_status = u.get_status_text().to_string();
        {
            let mut s = st.borrow_mut();
            if current_status != s.last_status_text {
                s.last_status_text = current_status;
                s.status_ticks = 0;
            } else if !current_status.is_empty() {
                s.status_ticks = s.status_ticks.saturating_add(1);
                if s.status_ticks > 83 {
                    u.set_status_text("".into());
                    s.last_status_text.clear();
                    s.status_ticks = 0;
                }
            }
        }
        if should_save {
            save_playback_session(&st.borrow());
        }

        if let Some((model, active_idx)) = lyric_update {
            st.borrow_mut().last_active_lyric_idx = active_idx;
            u.set_lyric_lines(model);
            u.set_active_lyric_index(active_idx);
        }

        if should_advance {
            let stop_for_sleep = st.borrow().sleep_end_of_track;
            save_playback_session(&st.borrow());
            if stop_for_sleep {
                let mut s = st.borrow_mut();
                s.audio.pause();
                s.sleep_end_of_track = false;
                s.sleep_label.clear();
                u.set_playing(false);
                u.set_sleep_timer_label("".into());
                u.set_status_text("Sleep timer selesai di akhir lagu.".into());
            } else {
                advance_queue(&u, &st, 1);
            }
        }
    });
    std::mem::forget(timer);
}

fn refresh_audio_devices_ui(ui: &MainWindow, state: &AppState) {
    let devs = AudioEngine::list_output_devices();
    let mut names: Vec<SharedString> = devs.iter().map(|d| d.name.clone().into()).collect();
    if names.is_empty() {
        names.push("Default Output".into());
    }
    let stored_clean = state
        .settings
        .output_device
        .trim()
        .to_string();
    let is_stored_available = !stored_clean.is_empty()
        && devs.iter().any(|d| d.name == stored_clean);
    let selected = if is_stored_available {
        stored_clean
    } else {
        devs.iter()
            .find(|d| d.is_default)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "Default Output".to_string())
    };
    ui.set_audio_devices(ModelRc::new(VecModel::from(names)));
    ui.set_selected_device(selected.into());

    let sel_dac = if state.settings.direct_dac_device.trim().is_empty() {
        "auto".to_string()
    } else {
        state.settings.direct_dac_device.clone()
    };
    let dacs = AudioEngine::list_dac_devices();
    let dac_rows: Vec<DacDeviceRowData> = dacs
        .into_iter()
        .map(|d| DacDeviceRowData {
            selected: sel_dac == d.hw_id,
            hw_id: d.hw_id.into(),
            name: d.name.into(),
            subtitle: d.subtitle.into(),
            rates_label: d.rates_label.into(),
            is_usb: d.is_usb,
        })
        .collect();
    ui.set_dac_devices(ModelRc::new(VecModel::from(dac_rows)));
    ui.set_selected_dac(sel_dac.into());
}

fn sync_settings_to_ui(ui: &MainWindow, state: &AppState) {
    refresh_audio_devices_ui(ui, state);
    ui.set_exclusive_bit_perfect(state.settings.exclusive_bit_perfect);
    ui.set_bit_perfect_app_volume(state.settings.bit_perfect_app_volume);
    ui.set_gapless(state.settings.gapless_playback);
    ui.set_replay_gain_mode(state.settings.replay_gain_mode.clone().into());
    ui.set_channel_mode(state.settings.channel_mode.clone().into());
    let snap = state.audio.snapshot();
    sync_audio_pipeline_to_ui(ui, &snap, &state.settings);
    ui.set_buffer_ms(state.settings.buffer_ms as i32);
    ui.set_stream_cache_enabled(state.settings.stream_cache_enabled);
    ui.set_stream_prefetch_secs(state.settings.stream_prefetch_secs as i32);
    ui.set_stream_cache_max_mb(state.settings.stream_cache_max_mb as i32);
    ui.set_remember_track_position(state.settings.remember_track_position);
    let sc_stats = state.audio.stream_cache_stats();
    ui.set_stream_cache_usage(
        format!(
            "{:.1} MB",
            sc_stats.bytes_used as f64 / (1024.0 * 1024.0)
        )
        .into(),
    );
    ui.set_eq_enabled(state.settings.eq_enabled);
    ui.set_eq_mode(state.settings.eq_mode.clone().into());
    ui.set_eq_preset_label(
        state.settings.eq_preset.to_uppercase().replace('_', " ").into(),
    );
    ui.set_peq_profile_name(state.settings.peq_profile_name.clone().into());
    ui.set_lyric_offset_ms(state.lyric_offset_ms as i32);
    ui.set_sleep_timer_label(state.sleep_label.clone().into());
    ui.set_crossfeed_enabled(state.settings.crossfeed_enabled);
    ui.set_balance_lr_db(state.settings.balance_lr_db);
    ui.set_spin_disc(state.settings.spin_disc);
    ui.set_reduce_motion(state.settings.reduce_motion);
    ui.set_depth_aura(state.settings.depth_aura);
    ui.set_show_inspector(state.settings.browse_queue_inspector);
    ui.set_background_playback(state.settings.background_playback);
    ui.set_ui_scale_pct(state.settings.ui_scale_pct as i32);
    ui.set_volume(state.settings.volume);
    ui.set_muted(state.settings.muted);
    let theme_str = match state.settings.theme {
        ThemeMode::Light => "light",
        ThemeMode::System => "system",
        ThemeMode::Dark => "dark",
    };
    ui.set_theme_mode(theme_str.into());
    Theme::get(ui).set_is_dark(state.settings.theme != ThemeMode::Light);
    let scheme_str = match state.settings.color_scheme.as_str() {
        "emerald" | "cobalt" | "rose" | "monochrome" | "amber" => state.settings.color_scheme.as_str(),
        _ => "amber",
    };
    ui.set_color_scheme(scheme_str.into());
    Theme::get(ui).set_color_scheme(scheme_str.into());
    let lang_str = if state.settings.language.trim().is_empty() {
        "system".to_string()
    } else {
        state.settings.language.clone()
    };
    ui.set_language_mode(lang_str.clone().into());
    ui.set_auto_lyrics_enabled(state.settings.auto_lyrics_enabled);
    Theme::get(ui).set_is_english(resolve_is_english(&lang_str));
}

fn is_snapshot_buffering(snap: &AudioSnapshot) -> bool {
    snap.status == PlaybackStatus::Loading
        || (snap.status == PlaybackStatus::Playing
            && snap.stream_range_supported
            && snap.stream_buffered_ahead_ms <= 500)
}

fn sync_audio_pipeline_to_ui(ui: &MainWindow, snap: &AudioSnapshot, settings: &AppSettings) {
    ui.set_buffering(is_snapshot_buffering(snap));
    ui.set_bit_perfect_active(snap.bit_perfect_active);
    ui.set_app_volume_enabled(snap.app_volume_enabled || settings.bit_perfect_app_volume);
    ui.set_audio_pipeline_text(snap.pipeline_summary().into());
    ui.set_bp_reason_text(snap.bit_perfect_reason.clone().into());
    let output_label = if snap.status == PlaybackStatus::Stopped {
        if settings.exclusive_bit_perfect {
            let dac_model = ui.get_dac_devices();
            let matched = (0..dac_model.row_count()).find_map(|i| {
                let row = dac_model.row_data(i)?;
                if row.selected || (settings.direct_dac_device == "auto" && row.is_usb) {
                    Some(format!("DAC · {} [{}]", row.name, row.hw_id))
                } else {
                    None
                }
            });
            matched.unwrap_or_else(|| "DAC · Direct (Siap)".to_string())
        } else {
            let shared_name = if settings.output_device.trim().is_empty() {
                "Default Output".to_string()
            } else {
                settings.output_device.clone()
            };
            format!("Shared · {shared_name}")
        }
    } else {
        snap.short_output_label()
    };
    ui.set_active_output_label(output_label.into());
    if snap.status == PlaybackStatus::Stopped {
        ui.set_pipe_src_rate("—".into());
        ui.set_pipe_pcm_rate("—".into());
        ui.set_pipe_resampler("Menunggu aliran".into());
        ui.set_pipe_out_format("—".into());
        ui.set_pipe_out_rate("—".into());
        ui.set_pipe_out_channels(settings.channel_mode.clone().into());
    } else {
        ui.set_pipe_src_rate(
            format!(
                "{}-bit · {}",
                snap.source_bit_depth,
                format_hz_khz(snap.sample_rate)
            )
            .into(),
        );
        ui.set_pipe_pcm_rate(format!("{} kbps", snap.pcm_data_rate_kbps).into());
        ui.set_pipe_resampler(
            if !snap.resampling {
                "Passthrough 1:1 (None)"
            } else {
                "Linear Resampler"
            }
            .into(),
        );
        ui.set_pipe_out_format(snap.output_format.clone().into());
        ui.set_pipe_out_rate(format_hz_khz(snap.output_sample_rate).into());
        ui.set_pipe_out_channels(format!("{} ch ({})", snap.output_channels, snap.channel_mode).into());
    }
    ui.set_pipe_volume_mode(snap.volume_status.clone().into());
    ui.set_pipe_replay_gain(
        if snap.direct_exclusive_active {
            "Bypassed".to_string()
        } else {
            settings.replay_gain_mode.clone()
        }
        .into(),
    );
    ui.set_pipe_buffer(
        if snap.buffer_frames > 0 {
            format!("{} ms ({} frames)", snap.buffer_ms, snap.buffer_frames)
        } else {
            format!("{} ms", snap.buffer_ms)
        }
        .into(),
    );
    ui.set_pipe_api(snap.output_api.clone().into());
    ui.set_pipe_os_mixer(snap.os_mixer_status.clone().into());
}

fn build_local_albums(tracks: &[PlayerTrack]) -> Vec<AlbumSummary> {
    let mut map: HashMap<(String, String), AlbumSummary> = HashMap::new();
    for t in tracks {
        let album = if t.album.trim().is_empty() { "Single".to_string() } else { t.album.trim().to_string() };
        let artist = if t.artist.trim().is_empty() {
            "Artis Tidak Diketahui".to_string()
        } else {
            t.artist.trim().to_string()
        };
        let entry = map.entry((artist.clone(), album.clone())).or_insert_with(|| AlbumSummary {
            album,
            artist,
            year: t.year,
            cover_hash: t.cover_hash.clone(),
            cover_url: t.cover_url.clone(),
            track_count: 0,
            duration_ms: 0,
            scope: "local".to_string(),
            added_at: t.added_at,
        });
        entry.track_count += 1;
        entry.duration_ms += t.duration_ms;
        if entry.cover_hash.is_empty() && !t.cover_hash.is_empty() {
            entry.cover_hash = t.cover_hash.clone();
        }
    }
    let mut albums: Vec<AlbumSummary> = map.into_values().collect();
    albums.sort_by(|a, b| {
        a.album
            .to_lowercase()
            .cmp(&b.album.to_lowercase())
            .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
    });
    albums
}

fn u_apply_local_tracks(ui: &MainWindow, state: &mut AppState) {
    let folder = state.local_folder.clone();
    let count = state.local_tracks.len();
    ui.set_local_folder(folder.into());
    ui.set_local_count(count as i32);
    recompute_home_hires(state);
    if state.active_scope == "local" {
        state.albums = state.local_albums.clone();
        ui.set_albums(build_album_model(state));
        let album_slice: Vec<AlbumSummary> = state.albums.iter().take(7).cloned().collect();
        ui.set_home_albums(build_album_model_slice(state, &album_slice));
        state.library_tracks = state.local_tracks.clone();
        ui.set_library_tracks(build_filtered_library_tracks(state));
        ui.set_status_text(
            if count == 0 {
                "Belum ada musik lokal ditemukan. Periksa folder lalu pindai lagi.".into()
            } else {
                "".into()
            },
        );
    }
    sync_home_models(ui, state);
    ui.set_status_text(
        format!(
            "{} {}",
            count,
            if resolve_is_english(&state.settings.language) {
                "local tracks indexed."
            } else {
                "lagu lokal terindeks."
            }
        )
        .into(),
    );
}

fn fmt_size_bytes(bytes: i64) -> String {
    if bytes > 0 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        "—".to_string()
    }
}

fn cached_offline_tracks(state: &AppState) -> Vec<PlayerTrack> {
    state
        .store
        .list_cached_tracks()
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.track)
        .collect()
}

fn group_cover(state: &AppState, t: &PlayerTrack) -> (bool, Image) {
    if t.cover_hash.trim().is_empty() {
        return (false, Image::default());
    }
    match state.cover_cache.get(&t.cover_hash).cloned() {
        Some(img) => (true, img),
        None => (false, Image::default()),
    }
}

fn build_vault_group_model(state: &AppState) -> ModelRc<GroupRowData> {
    let is_en = resolve_is_english(&state.settings.language);
    let query = state.vault_search.trim().to_lowercase();
    let filtered: Vec<&PlayerTrack> = state
        .vault_tracks
        .iter()
        .filter(|t| {
            query.is_empty()
                || t.title.to_lowercase().contains(&query)
                || t.artist.to_lowercase().contains(&query)
                || t.album.to_lowercase().contains(&query)
        })
        .collect();
    let make_track = |t: &&PlayerTrack| -> GroupRowData {
        let (vis_label, vis_kind) = match t.visibility.as_str() {
            "public_stream" => (if is_en { "Public stream" } else { "Publik stream" }, "accent"),
            "public_download" => (if is_en { "Public download" } else { "Publik unduh" }, "vault"),
            _ => (if is_en { "Private" } else { "Privat" }, "neutral"),
        };
        let artist = if t.artist.trim().is_empty() {
            if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
        } else {
            t.artist.trim()
        };
        let sub = if t.album.trim().is_empty() {
            format!("{} · {}", artist, fmt_size_bytes(t.size_bytes))
        } else {
            format!("{} · {} · {}", artist, t.album.trim(), fmt_size_bytes(t.size_bytes))
        };
        GroupRowData {
            kind: "track".into(),
            key: t.id.clone().into(),
            title: t.title.clone().into(),
            subtitle: sub.into(),
            badge: vis_label.into(),
            badge_kind: vis_kind.into(),
            expanded: false,
            selected: state.vault_selected.contains(&t.id),
            active: false,
            track_id: t.id.clone().into(),
            index: 0,
            duration_str: format_ms(t.duration_ms.max(0) as u64).into(),
            has_cover: false,
            cover: Image::default(),
        }
    };

    let make_album_row = |artist: &str, album: &str, key: &str, list: &[&PlayerTrack]| -> GroupRowData {
        let total_size: i64 = list.iter().map(|t| t.size_bytes).sum();
        let quality = list.first().map(|t| t.quality_label()).unwrap_or_default();
        let (has_cover, cover) = list
            .first()
            .map(|t| group_cover(state, t))
            .unwrap_or((false, Image::default()));
        let count_label = if is_en {
            format!("{} tracks", list.len())
        } else {
            format!("{} lagu", list.len())
        };
        let sub_artist = if artist.trim().is_empty() {
            if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
        } else {
            artist
        };
        GroupRowData {
            kind: "album".into(),
            key: key.to_string().into(),
            title: album.to_string().into(),
            subtitle: format!("{} · {} · {} · {}", sub_artist, count_label, quality, fmt_size_bytes(total_size)).into(),
            badge: "".into(),
            badge_kind: "neutral".into(),
            expanded: state.vault_expanded_albums.contains(key),
            selected: false,
            active: false,
            track_id: "".into(),
            index: 0,
            duration_str: "".into(),
            has_cover,
            cover,
        }
    };

    let mut rows: Vec<GroupRowData> = Vec::new();
    match state.vault_group_mode.as_str() {
        "file" => {
            for t in filtered {
                rows.push(make_track(&t));
            }
        }
        "album" => {
            let mut albums: BTreeMap<(String, String), Vec<&PlayerTrack>> = BTreeMap::new();
            for t in filtered {
                let artist = if t.artist.trim().is_empty() {
                    if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
                } else {
                    t.artist.trim()
                };
                let album = if t.album.trim().is_empty() { "Single" } else { t.album.trim() };
                albums
                    .entry((album.to_string(), artist.to_string()))
                    .or_default()
                    .push(t);
            }
            for ((album, artist), list) in albums {
                let key = format!("album:{}\u{1f}{}", artist, album);
                let expanded = state.vault_expanded_albums.contains(&key);
                rows.push(make_album_row(&artist, &album, &key, &list));
                if expanded {
                    for t in list {
                        rows.push(make_track(&t));
                    }
                }
            }
        }
        _ => {
            let mut artists: BTreeMap<String, BTreeMap<String, Vec<&PlayerTrack>>> = BTreeMap::new();
            for t in filtered {
                let artist = if t.artist.trim().is_empty() {
                    if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
                } else {
                    t.artist.trim()
                };
                let album = if t.album.trim().is_empty() { "Single" } else { t.album.trim() };
                artists
                    .entry(artist.to_string())
                    .or_default()
                    .entry(album.to_string())
                    .or_default()
                    .push(t);
            }
            for (artist, albums) in artists {
                let artist_key = format!("artist:{}", artist);
                let expanded = state.vault_expanded_artists.contains(&artist_key);
                let track_count: usize = albums.values().map(|v| v.len()).sum();
                let total_size: i64 = albums.values().flat_map(|v| v.iter()).map(|t| t.size_bytes).sum();
                let unit_album = if is_en {
                    if albums.len() == 1 { "album" } else { "albums" }
                } else {
                    "album"
                };
                let unit_track = if is_en {
                    if track_count == 1 { "track" } else { "tracks" }
                } else {
                    "lagu"
                };
                rows.push(GroupRowData {
                    kind: "artist".into(),
                    key: artist_key.clone().into(),
                    title: artist.clone().into(),
                    subtitle: format!(
                        "{} {} · {} {} · {}",
                        albums.len(),
                        unit_album,
                        track_count,
                        unit_track,
                        fmt_size_bytes(total_size)
                    )
                    .into(),
                    badge: "".into(),
                    badge_kind: "neutral".into(),
                    expanded,
                    selected: false,
                    active: false,
                    track_id: "".into(),
                    index: 0,
                    duration_str: "".into(),
                    has_cover: false,
                    cover: Image::default(),
                });
                if expanded {
                    for (album, list) in albums {
                        let key = format!("album:{}\u{1f}{}", artist, album);
                        let album_expanded = state.vault_expanded_albums.contains(&key);
                        rows.push(make_album_row(&artist, &album, &key, &list));
                        if album_expanded {
                            for t in list {
                                rows.push(make_track(&t));
                            }
                        }
                    }
                }
            }
        }
    }
    ModelRc::new(VecModel::from(rows))
}

fn build_offline_group_model(state: &AppState) -> ModelRc<GroupRowData> {
    let is_en = resolve_is_english(&state.settings.language);
    let query = state.offline_search.trim().to_lowercase();
    let all = cached_offline_tracks(state);
    let current_id = state.current_track().map(|t| t.id.clone());
    let filtered: Vec<(usize, &PlayerTrack)> = all
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            query.is_empty()
                || t.title.to_lowercase().contains(&query)
                || t.artist.to_lowercase().contains(&query)
                || t.album.to_lowercase().contains(&query)
        })
        .collect();

    let make_track = |idx: usize, t: &PlayerTrack| -> GroupRowData {
        let artist = if t.artist.trim().is_empty() {
            if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
        } else {
            t.artist.trim()
        };
        let sub = if t.album.trim().is_empty() {
            artist.to_string()
        } else {
            format!("{} · {}", artist, t.album.trim())
        };
        GroupRowData {
            kind: "track".into(),
            key: t.id.clone().into(),
            title: t.title.clone().into(),
            subtitle: sub.into(),
            badge: t.quality_label().into(),
            badge_kind: "vault".into(),
            expanded: false,
            selected: false,
            active: current_id.as_deref() == Some(t.id.as_str()),
            track_id: t.id.clone().into(),
            index: idx as i32,
            duration_str: format_ms(t.duration_ms.max(0) as u64).into(),
            has_cover: false,
            cover: Image::default(),
        }
    };

    let make_album_row = |_artist: &str, album: &str, key: &str, list: &[(usize, &PlayerTrack)]| -> GroupRowData {
        let total_size: i64 = list.iter().map(|(_, t)| t.size_bytes).sum();
        let quality = list.first().map(|(_, t)| t.quality_label()).unwrap_or_default();
        let (has_cover, cover) = list
            .first()
            .map(|(_, t)| group_cover(state, t))
            .unwrap_or((false, Image::default()));
        let count_label = if is_en {
            format!("{} tracks", list.len())
        } else {
            format!("{} lagu", list.len())
        };
        GroupRowData {
            kind: "album".into(),
            key: key.to_string().into(),
            title: album.to_string().into(),
            subtitle: format!("{} · {} · {}", count_label, quality, fmt_size_bytes(total_size)).into(),
            badge: quality.into(),
            badge_kind: "vault".into(),
            expanded: state.offline_expanded_albums.contains(key),
            selected: false,
            active: false,
            track_id: "".into(),
            index: 0,
            duration_str: "".into(),
            has_cover,
            cover,
        }
    };

    let mut rows: Vec<GroupRowData> = Vec::new();
    match state.offline_group_mode.as_str() {
        "recent" => {
            for (idx, t) in filtered.into_iter().rev() {
                rows.push(make_track(idx, t));
            }
        }
        "album" => {
            let mut albums: BTreeMap<(String, String), Vec<(usize, &PlayerTrack)>> = BTreeMap::new();
            for (idx, t) in filtered {
                let artist = if t.artist.trim().is_empty() {
                    if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
                } else {
                    t.artist.trim()
                };
                let album = if t.album.trim().is_empty() { "Single" } else { t.album.trim() };
                albums
                    .entry((album.to_string(), artist.to_string()))
                    .or_default()
                    .push((idx, t));
            }
            for ((album, artist), list) in albums {
                let key = format!("album:{}\u{1f}{}", artist, album);
                let expanded = state.offline_expanded_albums.contains(&key);
                rows.push(make_album_row(&artist, &album, &key, &list));
                if expanded {
                    for (idx, t) in list {
                        rows.push(make_track(idx, t));
                    }
                }
            }
        }
        _ => {
            let mut artists: BTreeMap<String, BTreeMap<String, Vec<(usize, &PlayerTrack)>>> = BTreeMap::new();
            for (idx, t) in filtered {
                let artist = if t.artist.trim().is_empty() {
                    if is_en { "Unknown Artist" } else { "Artis Tidak Diketahui" }
                } else {
                    t.artist.trim()
                };
                let album = if t.album.trim().is_empty() { "Single" } else { t.album.trim() };
                artists
                    .entry(artist.to_string())
                    .or_default()
                    .entry(album.to_string())
                    .or_default()
                    .push((idx, t));
            }
            for (artist, albums) in artists {
                let artist_key = format!("artist:{}", artist);
                let expanded = state.offline_expanded_artists.contains(&artist_key);
                let track_count: usize = albums.values().map(|v| v.len()).sum();
                let total_size: i64 = albums.values().flat_map(|v| v.iter()).map(|(_, t)| t.size_bytes).sum();
                let unit_album = if is_en {
                    if albums.len() == 1 { "album" } else { "albums" }
                } else {
                    "album"
                };
                let unit_track = if is_en {
                    if track_count == 1 { "track" } else { "tracks" }
                } else {
                    "lagu"
                };
                rows.push(GroupRowData {
                    kind: "artist".into(),
                    key: artist_key.clone().into(),
                    title: artist.clone().into(),
                    subtitle: format!(
                        "{} {} · {} {} · {}",
                        albums.len(),
                        unit_album,
                        track_count,
                        unit_track,
                        fmt_size_bytes(total_size)
                    )
                    .into(),
                    badge: "".into(),
                    badge_kind: "neutral".into(),
                    expanded,
                    selected: false,
                    active: false,
                    track_id: "".into(),
                    index: 0,
                    duration_str: "".into(),
                    has_cover: false,
                    cover: Image::default(),
                });
                if expanded {
                    for (album, list) in albums {
                        let key = format!("album:{}\u{1f}{}", artist, album);
                        let album_expanded = state.offline_expanded_albums.contains(&key);
                        rows.push(make_album_row(&artist, &album, &key, &list));
                        if album_expanded {
                            for (idx, t) in list {
                                rows.push(make_track(idx, t));
                            }
                        }
                    }
                }
            }
        }
    }
    ModelRc::new(VecModel::from(rows))
}

fn recompute_home_hires(state: &mut AppState) {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<PlayerTrack> = Vec::new();
    for t in state.library_tracks.iter().chain(state.local_tracks.iter()) {
        if t.is_hi_res() && seen.insert(t.id.clone()) {
            out.push(t.clone());
            if out.len() >= 4 {
                break;
            }
        }
    }
    state.home_hires_tracks = out;
}

fn sync_home_models(ui: &MainWindow, state: &AppState) {
    let album_slice: Vec<AlbumSummary> = state.albums.iter().take(7).cloned().collect();
    ui.set_home_albums(build_album_model_slice(state, &album_slice));
    let all_top = top_song_rows(state, &state.top_song_tracks, &state.top_song_counts, 5);
    let home_top = top_song_rows(state, &state.top_song_tracks, &state.top_song_counts, 4);
    ui.set_top_songs(ModelRc::new(VecModel::from(all_top)));
    ui.set_home_top_songs(ModelRc::new(VecModel::from(home_top)));
    ui.set_favorite_tracks(build_track_model(state, &state.favorite_tracks));
    let preview: Vec<PlayerTrack> = state.favorite_tracks.iter().take(3).cloned().collect();
    ui.set_favorite_preview(build_track_model(state, &preview));
    ui.set_history_tracks(build_track_model(state, &state.history_tracks));
    ui.set_home_hires_tracks(build_track_model(state, &state.home_hires_tracks));
    ui.set_local_count(state.local_tracks.len() as i32);
    ui.set_local_folder(state.local_folder.clone().into());
}

fn refresh_album_models(ui: &MainWindow, state: &AppState) {
    ui.set_albums(build_album_model(state));
    let album_slice: Vec<AlbumSummary> = state.albums.iter().take(7).cloned().collect();
    ui.set_home_albums(build_album_model_slice(state, &album_slice));
}

fn refresh_accounts_and_cache_ui(ui: &MainWindow, state: &AppState) {
    let accounts = state.store.list_accounts().unwrap_or_default();
    let acct_rows: Vec<AccountRowData> = accounts
        .iter()
        .map(|a| {
            let initials: String = a
                .username
                .chars()
                .take(2)
                .collect::<String>()
                .to_uppercase();
            AccountRowData {
                id: a.id.clone().into(),
                initials: initials.into(),
                username: a.username.clone().into(),
                subtitle: format!("{} · {}", a.server_url, a.token_hint).into(),
                active: a.active,
            }
        })
        .collect();
    ui.set_saved_accounts(ModelRc::new(VecModel::from(acct_rows)));

    let offline_list = cached_offline_tracks(state);
    let (cnt, total_bytes) = state.store.cache_total_bytes().unwrap_or((0, 0));
    ui.set_offline_tracks(build_track_model(state, &offline_list));
    ui.set_offline_group_rows(build_offline_group_model(state));
    ui.set_cache_path(state.store.cache_dir_display().into());
    let summary = format!("{cnt} berkas · {:.1} MB", (total_bytes as f64) / (1024.0 * 1024.0));
    ui.set_offline_summary(summary.clone().into());
    ui.set_cache_usage_text(summary.into());
    ui.set_cache_ratio(((total_bytes as f32) / (10.0 * 1024.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0));
    ui.set_local_count(state.local_tracks.len() as i32);
    ui.set_local_folder(state.local_folder.clone().into());
}

fn refresh_track_list_models(ui: &MainWindow, state: &AppState) {
    ui.set_detail_tracks(build_track_model(state, &state.detail_tracks));
    ui.set_queue_tracks(build_track_model_indexed(
        state,
        &state.queue,
        state.queue_index,
    ));
    ui.set_collection_tracks(build_track_model(state, &state.collection_tracks));
    sync_home_models(ui, state);
    let offline_list = cached_offline_tracks(state);
    ui.set_offline_tracks(build_track_model(state, &offline_list));
    ui.set_offline_group_rows(build_offline_group_model(state));
}

fn sync_current_cover(ui: &MainWindow, state: &AppState) {
    if let Some(cur) = state.current_track() {
        if let Some(img) = state.cover_cache.get(&cur.cover_hash) {
            ui.set_cur_cover(img.clone());
            ui.set_has_cover(true);
            return;
        }
    }
    ui.set_has_cover(false);
}

fn build_album_model(state: &AppState) -> ModelRc<AlbumCardData> {
    build_album_model_slice(state, &state.albums)
}

fn build_album_model_slice(state: &AppState, albums: &[AlbumSummary]) -> ModelRc<AlbumCardData> {
    let is_en = resolve_is_english(&state.settings.language);
    let rows: Vec<AlbumCardData> = albums
        .iter()
        .map(|a| {
            let img_opt = state.cover_cache.get(&a.cover_hash).cloned();
            let spec = if a.scope == "personal" {
                "Vault".to_string()
            } else if a.scope == "local" {
                if is_en { "Local".to_string() } else { "Lokal".to_string() }
            } else if is_en {
                format!("{} tracks", a.track_count)
            } else {
                format!("{} lagu", a.track_count)
            };
            AlbumCardData {
                album: a.album.clone().into(),
                artist: a.artist.clone().into(),
                year: a.year,
                spec: spec.into(),
                scope: a.scope.clone().into(),
                track_count: a.track_count as i32,
                has_cover: img_opt.is_some(),
                cover: img_opt.unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_track_model(state: &AppState, list: &[PlayerTrack]) -> ModelRc<TrackRowData> {
    build_track_model_indexed(state, list, None)
}

fn build_track_model_indexed(
    state: &AppState,
    list: &[PlayerTrack],
    active_index: Option<usize>,
) -> ModelRc<TrackRowData> {
    let active_id = state.current_track().map(|t| t.id.as_str());
    let rows: Vec<TrackRowData> = list
        .iter()
        .enumerate()
        .map(|(idx, t)| TrackRowData {
            index: idx as i32,
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            album: t.album.clone().into(),
            duration_str: format_ms(t.duration_ms.max(0) as u64).into(),
            spec: t.quality_label().into(),
            scope: t.scope.clone().into(),
            favorite: t.favorite,
            cached: state.cached_ids.contains(&t.id),
            active: match active_index {
                Some(ai) => ai == idx,
                None => active_id == Some(t.id.as_str()),
            },
            credit: public_vault_credit(t, resolve_is_english(&state.settings.language)).into(),
            has_cover: state.cover_cache.contains_key(&t.cover_hash),
            cover: state.cover_cache.get(&t.cover_hash).cloned().unwrap_or_default(),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn public_vault_credit(t: &PlayerTrack, is_en: bool) -> String {
    let is_public_vault = t.scope == "personal"
        && (t.visibility == "public_stream" || t.visibility == "public_download");
    if !is_public_vault {
        return String::new();
    }
    let display = t.owner_display.trim();
    let username = t.owner_username.trim();
    let who = if !display.is_empty()
        && !username.is_empty()
        && !display.eq_ignore_ascii_case(username)
    {
        format!("{display} (@{username})")
    } else if !username.is_empty() {
        format!("@{username}")
    } else if !display.is_empty() {
        display.to_string()
    } else {
        return String::new();
    };
    if is_en {
        format!("Public Vault · {who}")
    } else {
        format!("Vault publik · {who}")
    }
}

fn build_vault_model(state: &AppState) -> ModelRc<VaultTrackRowData> {
    let rows: Vec<VaultTrackRowData> = state
        .vault_tracks
        .iter()
        .map(|t| VaultTrackRowData {
            id: t.id.clone().into(),
            title: t.title.clone().into(),
            artist: t.artist.clone().into(),
            album: t.album.clone().into(),
            visibility: match t.visibility.as_str() {
                "public_stream" => "public_stream".into(),
                "public_download" => "public_download".into(),
                _ => "private".into(),
            },
            size_str: if t.size_bytes > 0 {
                format!("{:.1} MB", t.size_bytes as f64 / (1024.0 * 1024.0)).into()
            } else {
                "—".into()
            },
            selected: state.vault_selected.contains(&t.id),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn find_active_lyric_index(lines: &[LyricLine], pos_ms: i64) -> i32 {
    let mut active_idx: i32 = -1;
    for (i, line) in lines.iter().enumerate() {
        if line.time_ms <= pos_ms {
            active_idx = i as i32;
        }
    }
    active_idx
}

fn build_lyric_model_with_active(
    lines: &[LyricLine],
    pos_ms: i64,
) -> (ModelRc<LyricRowData>, i32) {
    let active_idx = find_active_lyric_index(lines, pos_ms);
    let rows: Vec<LyricRowData> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| LyricRowData {
            time_ms: l.time_ms as i32,
            text: l.text.clone().into(),
            active: active_idx == i as i32,
        })
        .collect();
    (ModelRc::new(VecModel::from(rows)), active_idx)
}

fn build_playlist_model(list: &[PlaylistSummary]) -> ModelRc<PlaylistRowData> {
    let rows: Vec<PlaylistRowData> = list
        .iter()
        .map(|p| PlaylistRowData {
            id: p.id.clone().into(),
            name: p.name.clone().into(),
            count_text: format!("{}", p.track_count).into(),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn decode_pixel_buffer(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), w, h))
}

fn format_ms(ms: u64) -> String {
    let secs = ms / 1000;
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn bytes_gb(b: i64) -> f64 {
    (b.max(0) as f64) / (1024.0 * 1024.0 * 1024.0)
}

fn format_listen_duration(total_ms: i64) -> String {
    let mins = (total_ms.max(0) / 60_000) as u64;
    if mins >= 60 {
        format!("{}j {}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

fn find_track_by_id(state: &AppState, track_id: &str) -> Option<PlayerTrack> {
    state
        .detail_tracks
        .iter()
        .chain(state.queue.iter())
        .chain(state.collection_tracks.iter())
        .chain(state.top_song_tracks.iter())
        .find(|t| t.id == track_id)
        .cloned()
        .or_else(|| {
            state
                .store
                .list_cached_tracks()
                .ok()
                .and_then(|list| list.into_iter().find(|c| c.track.id == track_id).map(|c| c.track))
        })
}

fn open_track_inspector(ui: &MainWindow, state: &AppState, trk: &PlayerTrack) {
    let is_en = resolve_is_english(&state.settings.language);
    let dur_ms = if trk.duration_ms > 0 {
        trk.duration_ms as u64
    } else {
        (trk.duration.max(0) as u64) * 1000
    };
    let track_disc = match (trk.track_no > 0, trk.disc_no > 0) {
        (true, true) => format!("#{} · Disc {}", trk.track_no, trk.disc_no),
        (true, false) => format!("#{}", trk.track_no),
        (false, true) => format!("Disc {}", trk.disc_no),
        (false, false) => "—".to_string(),
    };
    let codec_container = match (trk.codec.trim().is_empty(), trk.container.trim().is_empty()) {
        (false, false) => format!("{} ({})", trk.codec.to_uppercase(), trk.container.to_uppercase()),
        (false, true) => trk.codec.to_uppercase(),
        (true, false) => trk.container.to_uppercase(),
        (true, true) => "FLAC".to_string(),
    };
    let sample_str = if trk.sample_rate > 0 && trk.bit_depth > 0 {
        format!("{} · {}-bit", format_hz_khz(trk.sample_rate as u32), trk.bit_depth)
    } else if trk.sample_rate > 0 {
        format_hz_khz(trk.sample_rate as u32)
    } else {
        "—".to_string()
    };
    let bitrate_str = if trk.bitrate > 0 {
        let kbps = if trk.bitrate > 10_000 { trk.bitrate / 1000 } else { trk.bitrate };
        format!("{kbps} kbps")
    } else {
        "—".to_string()
    };
    let channels_str = match trk.channels {
        1 => "1 ch (Mono)".to_string(),
        2 => "2 ch (Stereo)".to_string(),
        c if c > 2 => format!("{c} ch"),
        _ => "—".to_string(),
    };
    let size_str = if trk.size_bytes > 0 {
        format!("{:.2} MB ({} B)", (trk.size_bytes as f64) / (1024.0 * 1024.0), trk.size_bytes)
    } else {
        "—".to_string()
    };
    let source_str = match trk.scope.as_str() {
        "personal" => if is_en { "Personal Vault" } else { "Vault Pribadi" }.to_string(),
        "local" => if is_en { "Local Storage" } else { "Penyimpanan Lokal" }.to_string(),
        _ => if is_en { "Global Library" } else { "Pustaka Global" }.to_string(),
    };
    let lyrics_str = if trk.lyrics_synced {
        if is_en { "Synced (LRC)" } else { "Tersinkron (LRC)" }
    } else if trk.has_lyrics {
        if is_en { "Plain text" } else { "Teks biasa" }
    } else {
        if is_en { "Not embedded" } else { "Tidak tertanam" }
    };
    let offline_path = state
        .store
        .get_cached_track_path(&trk.id)
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| if is_en { "Not saved offline" } else { "Belum disimpan offline" }.to_string());

    ui.set_inspect_title(trk.title.clone().into());
    ui.set_inspect_artist(trk.artist.clone().into());
    ui.set_inspect_album(trk.album.clone().into());
    ui.set_inspect_album_artist(
        if trk.album_artist.trim().is_empty() { trk.artist.clone() } else { trk.album_artist.clone() }.into(),
    );
    ui.set_inspect_track_disc(track_disc.into());
    ui.set_inspect_year(if trk.year > 0 { trk.year.to_string() } else { "—".to_string() }.into());
    ui.set_inspect_duration(format_ms(dur_ms).into());
    ui.set_inspect_quality(trk.quality_label().into());
    ui.set_inspect_codec(codec_container.into());
    ui.set_inspect_sample(sample_str.into());
    ui.set_inspect_bitrate(bitrate_str.into());
    ui.set_inspect_channels(channels_str.into());
    ui.set_inspect_size(size_str.into());
    ui.set_inspect_source(source_str.into());
    ui.set_inspect_lyrics(lyrics_str.into());
    ui.set_inspect_isrc(if trk.isrc.trim().is_empty() { "—".to_string() } else { trk.isrc.clone() }.into());
    ui.set_inspect_path(offline_path.into());
    ui.set_inspect_id(trk.id.clone().into());
    ui.set_inspect_modal_open(true);
}

struct ListeningStats {
    total_plays: usize,
    unique_tracks: usize,
    total_ms: i64,
    unique_artists: usize,
    hires_pct: i32,
    dominance_label: String,
    top_album: String,
    top_album_sub: String,
    top_artists: Vec<(String, usize, i64)>,
    top_songs: Vec<(PlayerTrack, usize)>,
}

fn compute_listening_stats(items: &[HistoryItem]) -> ListeningStats {
    let total_plays = items.len();
    let mut total_ms: i64 = 0;
    let mut hires_plays: usize = 0;

    let mut artist_map: HashMap<String, (usize, i64)> = HashMap::new();
    let mut album_map: HashMap<(String, String), usize> = HashMap::new();
    let mut song_map: HashMap<String, (PlayerTrack, usize, i64)> = HashMap::new();

    for item in items {
        let t = &item.track;
        let ms = if item.duration_played_ms > 0 {
            item.duration_played_ms
        } else {
            t.duration_ms.max(0)
        };
        total_ms += ms;
        if t.is_hi_res() {
            hires_plays += 1;
        }
        let artist_name = if t.artist.trim().is_empty() {
            "Artis Tidak Diketahui".to_string()
        } else {
            t.artist.trim().to_string()
        };
        let a_entry = artist_map.entry(artist_name.clone()).or_insert((0, 0));
        a_entry.0 += 1;
        a_entry.1 += ms;

        if !t.album.trim().is_empty() {
            *album_map
                .entry((t.album.trim().to_string(), artist_name))
                .or_insert(0) += 1;
        }

        let s_entry = song_map
            .entry(t.id.clone())
            .or_insert_with(|| (t.clone(), 0, 0));
        s_entry.1 += 1;
        s_entry.2 += ms;
    }

    let unique_artists = artist_map.len();
    let unique_tracks = song_map.len();
    let hires_pct = if total_plays > 0 {
        ((hires_plays as f64 / total_plays as f64) * 100.0).round() as i32
    } else {
        0
    };
    let dominance_label = if total_plays == 0 || hires_plays * 2 >= total_plays {
        "Hi-Res Lossless".to_string()
    } else {
        "Lossless".to_string()
    };

    let (top_album, top_album_sub) = album_map
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.0.cmp(&a.0.0)))
        .map(|((alb, art), cnt)| (alb, format!("{art} · {cnt}x")))
        .unwrap_or_else(|| ("—".to_string(), "Belum ada data".to_string()));

    let mut top_artists: Vec<(String, usize, i64)> = artist_map
        .into_iter()
        .map(|(name, (cnt, ms))| (name, cnt, ms))
        .collect();
    top_artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    top_artists.truncate(5);

    let mut top_songs_raw: Vec<(PlayerTrack, usize, i64)> =
        song_map.into_values().collect();
    top_songs_raw.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    let top_songs = top_songs_raw
        .into_iter()
        .take(5)
        .map(|(t, cnt, _)| (t, cnt))
        .collect();

    ListeningStats {
        total_plays,
        unique_tracks,
        total_ms,
        unique_artists,
        hires_pct,
        dominance_label,
        top_album,
        top_album_sub,
        top_artists,
        top_songs,
    }
}

fn top_song_rows(
    state: &AppState,
    tracks: &[PlayerTrack],
    counts: &[usize],
    limit: usize,
) -> Vec<TopSongRowData> {
    let active_id = state.current_track().map(|t| t.id.as_str());
    tracks
        .iter()
        .enumerate()
        .take(limit)
        .map(|(idx, t)| {
            let cnt = counts.get(idx).copied().unwrap_or(1);
            let img_opt = state.cover_cache.get(&t.cover_hash).cloned();
            TopSongRowData {
                index: idx as i32,
                rank_str: format!("{:02}.", idx + 1).into(),
                title: t.title.clone().into(),
                subtitle: format!("{} · {}", t.artist, t.quality_label()).into(),
                plays_str: format!("{cnt}x").into(),
                is_first: idx == 0,
                active: active_id == Some(t.id.as_str()),
                has_cover: img_opt.is_some(),
                cover: img_opt.unwrap_or_default(),
            }
        })
        .collect()
}

fn build_top_song_model(
    state: &AppState,
    tracks: &[PlayerTrack],
    counts: &[usize],
) -> ModelRc<TopSongRowData> {
    let rows = top_song_rows(state, tracks, counts, tracks.len());
    ModelRc::new(VecModel::from(rows))
}

fn apply_listening_stats(ui: &MainWindow, state: &mut AppState, items: &[HistoryItem]) {
    let stats = compute_listening_stats(items);
    ui.set_stat_total_plays(if items.len() >= 200 { format!("{}x+", stats.total_plays).into() } else { format!("{}x", stats.total_plays).into() });
    ui.set_stat_total_sub(format!("{} lagu unik", stats.unique_tracks).into());
    ui.set_stat_listen_time(format_listen_duration(stats.total_ms).into());
    ui.set_stat_listen_sub(format!("{} artis unik", stats.unique_artists).into());
    ui.set_stat_hires_pct(format!("{}%", stats.hires_pct).into());
    ui.set_stat_hires_sub(stats.dominance_label.into());
    ui.set_stat_top_album(stats.top_album.into());
    ui.set_stat_top_album_sub(stats.top_album_sub.into());

    let max_artist_cnt = stats
        .top_artists
        .first()
        .map(|a| a.1.max(1) as f32)
        .unwrap_or(1.0);
    let artist_rows: Vec<TopArtistRowData> = stats
        .top_artists
        .iter()
        .enumerate()
        .map(|(idx, (name, cnt, ms))| TopArtistRowData {
            rank_str: format!("{:02}.", idx + 1).into(),
            artist: name.clone().into(),
            stat_str: format!("{cnt}x · {}", format_listen_duration(*ms)).into(),
            ratio: (*cnt as f32) / max_artist_cnt,
            is_first: idx == 0,
        })
        .collect();
    ui.set_top_artists(ModelRc::new(VecModel::from(artist_rows)));

    state.top_song_tracks = stats.top_songs.iter().map(|(t, _)| t.clone()).collect();
    state.top_song_counts = stats.top_songs.iter().map(|(_, c)| *c).collect();
    ui.set_top_songs(build_top_song_model(
        state,
        &state.top_song_tracks,
        &state.top_song_counts,
    ));
}

fn apply_profile_stats(
    ui: &MainWindow,
    state: &mut AppState,
    stats: &ProfileStatsResponse,
    history_capped: bool,
) {
    ui.set_stat_total_plays(
        if history_capped {
            format!("{}+", stats.total_plays).into()
        } else {
            format!("{}x", stats.total_plays).into()
        },
    );
    ui.set_stat_total_sub(format!("{} lagu unik", stats.unique_tracks).into());
    ui.set_stat_listen_time(format_listen_duration(stats.total_listen_ms).into());
    ui.set_stat_listen_sub(format!("{} artis unik", stats.unique_artists).into());
    ui.set_stat_hires_pct(format!("{}%", stats.hires_pct).into());
    ui.set_stat_hires_sub(
        if stats.total_plays == 0 || stats.hires_pct >= 50 {
            "Hi-Res Lossless".into()
        } else {
            "Lossless".into()
        },
    );
    if stats.top_album.trim().is_empty() {
        ui.set_stat_top_album("—".into());
        ui.set_stat_top_album_sub("Belum ada data".into());
    } else {
        ui.set_stat_top_album(stats.top_album.clone().into());
        ui.set_stat_top_album_sub(
            format!(
                "{} · {}x",
                stats.top_album_artist.trim(),
                stats.top_album_plays
            )
            .into(),
        );
    }

    let max_artist = stats
        .top_artists
        .first()
        .map(|a| a.plays.max(1) as f32)
        .unwrap_or(1.0);
    let artist_rows: Vec<TopArtistRowData> = stats
        .top_artists
        .iter()
        .enumerate()
        .map(|(idx, a)| TopArtistRowData {
            rank_str: format!("{:02}.", idx + 1).into(),
            artist: a.artist.clone().into(),
            stat_str: format!("{}x", a.plays).into(),
            ratio: (a.plays as f32 / max_artist).clamp(0.0, 1.0),
            is_first: idx == 0,
        })
        .collect();
    ui.set_top_artists(ModelRc::new(VecModel::from(artist_rows)));

    state.top_song_tracks = stats.top_songs.iter().map(|s| s.track.clone()).collect();
    state.top_song_counts = stats
        .top_songs
        .iter()
        .map(|s| s.plays.max(0) as usize)
        .collect();
    ui.set_top_songs(build_top_song_model(
        state,
        &state.top_song_tracks,
        &state.top_song_counts,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_queue_removes_duplicates_and_maps_target() {
        let mk = |id: &str, title: &str| PlayerTrack {
            id: id.into(),
            title: title.into(),
            ..Default::default()
        };
        let list = vec![
            mk("t1", "bye"),
            mk("t2", "intro"),
            mk("t1", "bye"),
            mk("t3", "oxytocin"),
            mk("t1", "bye"),
        ];
        let (uniq, idx) = dedup_queue_with_target(list, 3);
        assert_eq!(uniq.len(), 3);
        assert_eq!(uniq[idx].id, "t3");
        assert_eq!(idx, 2);
    }

    #[test]
    fn compute_listening_stats_aggregates_top_artists_songs_and_hires() {
        let mk_item = |id: &str, title: &str, artist: &str, album: &str, sr: i32, bd: i32, ms: i64| {
            HistoryItem {
                id: 1,
                played_at: 100,
                duration_played_ms: ms,
                source_client: "desktop".into(),
                track: PlayerTrack {
                    id: id.into(),
                    title: title.into(),
                    artist: artist.into(),
                    album: album.into(),
                    codec: "flac".into(),
                    sample_rate: sr,
                    bit_depth: bd,
                    duration_ms: ms,
                    ..Default::default()
                },
            }
        };
        let items = vec![
            mk_item("s1", "bye", "Ariana Grande", "eternal sunshine", 96000, 24, 180_000),
            mk_item("s1", "bye", "Ariana Grande", "eternal sunshine", 96000, 24, 180_000),
            mk_item("s1", "bye", "Ariana Grande", "eternal sunshine", 96000, 24, 180_000),
            mk_item("s2", "Getting Older", "Billie Eilish", "Happier Than Ever", 44100, 16, 240_000),
        ];
        let stats = compute_listening_stats(&items);
        assert_eq!(stats.total_plays, 4);
        assert_eq!(stats.unique_tracks, 2);
        assert_eq!(stats.unique_artists, 2);
        assert_eq!(stats.hires_pct, 75);
        assert_eq!(stats.top_album, "eternal sunshine");
        assert_eq!(stats.top_artists[0].0, "Ariana Grande");
        assert_eq!(stats.top_artists[0].1, 3);
        assert_eq!(stats.top_songs[0].0.title, "bye");
        assert_eq!(stats.top_songs[0].1, 3);
    }

    #[test]
    fn queue_advances_sequentially_and_respects_repeat() {
        assert_eq!(resolve_next_queue_index(5, 0, false, &[], false, 1), Some(1));
        assert_eq!(resolve_next_queue_index(5, 1, false, &[], false, 1), Some(2));
        assert_eq!(resolve_next_queue_index(5, 4, false, &[], false, 1), None);
        assert_eq!(resolve_next_queue_index(5, 4, false, &[], true, 1), Some(0));
        assert_eq!(resolve_next_queue_index(5, 0, false, &[], false, -1), Some(0));
        assert_eq!(resolve_next_queue_index(5, 0, false, &[], true, -1), Some(4));
    }

    #[test]
    fn shuffle_order_visits_all_tracks_once_starting_at_anchor() {
        let order = build_shuffle_order(8, 3);
        assert_eq!(order.len(), 8);
        assert_eq!(order[0], 3);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..8).collect::<Vec<_>>());

        let mut cur = 3;
        let mut visited = vec![cur];
        while let Some(nxt) = resolve_next_queue_index(8, cur, true, &order, false, 1) {
            visited.push(nxt);
            cur = nxt;
        }
        assert_eq!(visited, order);
        // Prev returns to previous track in shuffle order
        assert_eq!(
            resolve_next_queue_index(8, order[2], true, &order, false, -1),
            Some(order[1])
        );
    }

    #[test]
    fn language_resolution_handles_explicit_codes() {
        assert!(resolve_is_english("en"));
        assert!(!resolve_is_english("id"));
    }

    #[test]
    fn download_gate_respects_permission_and_visibility() {
        let local = PlayerTrack {
            id: "local::/tmp/a.flac".into(),
            scope: "local".into(),
            download_allowed: false,
            ..Default::default()
        };
        assert!(download_permitted(&local, false));

        let global = PlayerTrack {
            id: "g1".into(),
            scope: "global".into(),
            download_allowed: true,
            ..Default::default()
        };
        assert!(download_permitted(&global, true));
        assert!(!download_permitted(&global, false));

        let stream_only = PlayerTrack {
            id: "v1".into(),
            scope: "personal".into(),
            visibility: "public_stream".into(),
            download_allowed: true,
            ..Default::default()
        };
        assert!(!download_permitted(&stream_only, true));

        let blocked = PlayerTrack {
            id: "v2".into(),
            scope: "personal".into(),
            visibility: "public_download".into(),
            download_allowed: false,
            ..Default::default()
        };
        assert!(!download_permitted(&blocked, true));
    }

    #[test]
    fn public_vault_credit_is_only_exposed_for_published_vault_tracks() {
        let public = PlayerTrack {
            id: "v1".into(),
            scope: "personal".into(),
            visibility: "public_stream".into(),
            owner_username: "alice".into(),
            owner_display: "Alice".into(),
            ..Default::default()
        };
        assert_eq!(public_vault_credit(&public, false), "Vault publik · @alice");
        assert_eq!(public_vault_credit(&public, true), "Public Vault · @alice");

        let private = PlayerTrack {
            scope: "personal".into(),
            visibility: "private".into(),
            owner_username: "alice".into(),
            ..Default::default()
        };
        assert!(public_vault_credit(&private, true).is_empty());

        let global = PlayerTrack {
            scope: "global".into(),
            owner_username: "alice".into(),
            ..Default::default()
        };
        assert!(public_vault_credit(&global, true).is_empty());
    }

    #[test]
    fn language_resolution_handles_explicit_codes_legacy() {
        assert!(resolve_is_english("en"));
        assert!(!resolve_is_english("id"));
    }

    #[test]
    fn local_albums_group_tracks_by_artist_and_album() {
        let tracks = vec![
            PlayerTrack {
                id: "local::1".into(),
                title: "One".into(),
                artist: "Artist A".into(),
                album: "Album A".into(),
                scope: "local".into(),
                duration_ms: 120_000,
                size_bytes: 10,
                ..Default::default()
            },
            PlayerTrack {
                id: "local::2".into(),
                title: "Two".into(),
                artist: "Artist A".into(),
                album: "Album A".into(),
                scope: "local".into(),
                duration_ms: 180_000,
                ..Default::default()
            },
            PlayerTrack {
                id: "local::3".into(),
                title: "Three".into(),
                artist: "Artist A".into(),
                album: "Album B".into(),
                scope: "local".into(),
                ..Default::default()
            },
        ];
        let albums = build_local_albums(&tracks);
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].album, "Album A");
        assert_eq!(albums[0].track_count, 2);
        assert_eq!(albums[0].duration_ms, 300_000);
        assert_eq!(albums[0].scope, "local");
        assert_eq!(albums[1].album, "Album B");
    }
}
