use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use banksal_core::eq::{parse_autoeq_txt, EqConfig};
use banksal_core::local_music::{
    default_auto_music_dirs, parse_custom_folders, scan_local_music_with_options,
};
use banksal_core::lyrics::{
    clean_lyric_lines, clean_plain_lyrics, fetch_lyrics_from_provider, fetch_online_lyrics,
    fetch_word_synced_lyrics, has_word_timing, lyrics_duration_plausible, lyrics_text_compatible,
};
use banksal_core::{
    normalize_tier,
    AlbumSummary, AppSettings, AudioEngine, AudioInput, AudioSnapshot,
    BanksalClient, DacDeviceInfo, HistoryItem, ListeningChartPoint, LocalStore, LyricLine,
    PlaybackSessionSnapshot, PlaybackStatus, PlayerTrack, PlaylistSummary, ProfileStatsResponse,
    SavedAccount, ThemeMode, UserInfo, VaultQuota,
};
use gpui::{
    point, px, Bounds, ClipboardItem, Context, KeystrokeEvent, Pixels, RenderImage, ScrollHandle,
    Window,
};

pub const TONEARM_PARK_RAD: f32 = 0.46;
pub const TONEARM_PLAY_START_RAD: f32 = 0.80;
pub const TONEARM_PLAY_END_RAD: f32 = 1.24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsDrag {
    TurntableScale,
    PlayerTextScale,
    LyricGlow,
    LyricBlur,
    BalanceLr,
    EqBand(usize),
}

use crate::media::{OsMediaCmd, OsMediaController};
use crate::theme::Palette;
use crate::tray::{TrayCmd, TrayController, TraySnapshot};

pub const EQ_PRESETS: &[(&str, &str, [f32; 10])] = &[
    ("flat", "Flat", [0.0; 10]),
    (
        "warm",
        "Hi-Fi Warm",
        [2.5, 2.0, 1.2, 0.5, 0.0, 0.5, 0.8, 0.3, -0.5, -1.0],
    ),
    (
        "bass",
        "Bass Boost",
        [5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.5, 1.0, 1.5, 1.0],
    ),
    (
        "vocal",
        "Vocal Clarity",
        [-1.0, -0.5, 0.5, 1.5, 2.5, 3.0, 2.0, 1.0, 0.0, -0.5],
    ),
    (
        "harman",
        "Harman",
        [3.0, 2.5, 1.0, 0.0, -0.5, 0.5, 2.0, 2.5, 1.5, 0.5],
    ),
    (
        "treble",
        "Air & Detail",
        [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 2.0, 3.0, 3.5, 3.0],
    ),
];

pub const EQ_BAND_LABELS: [&str; 10] = [
    "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    Home,
    Browse,
    AlbumDetail,
    Collections,
    Vault,
    Offline,
    Player,
    Settings,
    Profile,
    Billing,
    Login,
}

impl Route {
    pub fn label(self, en: bool) -> &'static str {
        match self {
            Route::Home => {
                if en {
                    "Home"
                } else {
                    "Beranda"
                }
            }
            Route::Browse => {
                if en {
                    "Browse"
                } else {
                    "Jelajah"
                }
            }
            Route::AlbumDetail => "Album",
            Route::Collections => {
                if en {
                    "Collections"
                } else {
                    "Koleksi"
                }
            }
            Route::Vault => "Vault",
            Route::Offline => "Offline",
            Route::Player => {
                if en {
                    "Now Playing"
                } else {
                    "Pemutar"
                }
            }
            Route::Settings => {
                if en {
                    "Settings"
                } else {
                    "Setelan"
                }
            }
            Route::Profile => {
                if en {
                    "Profile"
                } else {
                    "Profil"
                }
            }
            Route::Billing => {
                if en {
                    "Plans & Donation"
                } else {
                    "Paket & Donasi"
                }
            }
            Route::Login => {
                if en {
                    "Sign In"
                } else {
                    "Masuk"
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ActiveInput {
    BrowseSearch,
    VaultSearch,
    OfflineSearch,
    NewPlaylistName,
    NewPlaylistNote,
    PlaylistEditName,
    PlaylistEditNote,
    CollectionsSearch,
    QueuePlaylistName,
    VaultEditTitle,
    VaultEditArtist,
    VaultEditAlbum,
    VaultEditAlbumArtist,
    VaultUploadPath,
    LoginServer,
    LoginUsername,
    LoginPassword,
    LoginToken,
    ProfileUsername,
    ProfileUsernamePassword,
    ProfileDisplay,
    ProfileBio,
    ProfileEmail,
    ProfileEmailPassword,
    ProfileEmailOtp,
    PasswordCurrent,
    PasswordNew,
    PasswordConfirm,
    PasswordOtp,
    ResetEmail,
    ResetCode,
    ResetNewPassword,
    ResetConfirmPassword,
    TurntableScaleInput,
    PlayerTextScaleInput,
    LyricGlowInput,
    LyricBlurInput,
    AutoEqPath,
    BillingMobile,
    BillingEmail,
    BillingCashtag,
    BillingPayerNote,
    BillingDonationAmount,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadDenial {
    Allowed,
    Local,
    OwnerStreamOnly,
    TierUpgradeRequired,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct DownloadJob {
    pub track: PlayerTrack,
    pub status: DownloadStatus,
    pub progress_pct: u8,
    pub message: String,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
pub struct UploadProgress {
    pub filename: String,
    pub index: usize,
    pub total_files: usize,
    pub sent_bytes: u64,
    pub total_bytes: u64,
    pub stage: String,
    pub pct: u8,
}

#[derive(Clone, Debug)]
pub struct VaultUploadItem {
    pub id: u64,
    pub path: PathBuf,
    pub storage_id: String,
    pub filename: String,
    pub target_label: String,
    pub sent_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub speed_sample_bytes: u64,
    pub speed_sample_at: Option<Instant>,
    pub stage: String, // "queued" | "uploading" | "paused" | "processing" | "done" | "cancelled" | "failed"
    pub pct: u8,
    pub error: String,
    pub pause: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
    pub saved_upload_id: Arc<std::sync::RwLock<Option<String>>>,
    pub done_at: Option<Instant>,
}

#[derive(Debug, Clone)]
pub enum StatsChartState {
    Loading,
    Ready(ProfileStatsResponse),
    UnsupportedFallback,
    Error(String),
}

pub enum BgEvent {
    AccountSynced {
        gen: u64,
        account_id: String,
        profile: Option<UserInfo>,
        avatar_gen: u64,
        avatar_path: Option<PathBuf>,
        avatar_cleared: bool,
        albums: Vec<AlbumSummary>,
        library_tracks: Vec<PlayerTrack>,
        favorite_tracks: Vec<PlayerTrack>,
        playlists: Vec<PlaylistSummary>,
        history_items: Vec<HistoryItem>,
        stats: Option<ProfileStatsResponse>,
        stats_fallback: bool,
        chart_gen: u64,
        chart_period: String,
        chart_state: StatsChartState,
        vault_quota: Option<VaultQuota>,
        vault_tracks: Vec<PlayerTrack>,
        restored_session: Option<PlaybackSessionSnapshot>,
        accounts: Vec<SavedAccount>,
        session_expired: bool,
    },
    SessionExpired {
        gen: u64,
        account_id: String,
    },
    StatsChartLoaded {
        gen: u64,
        account_gen: u64,
        period: String,
        state: StatsChartState,
    },
    AccountAvatarsLoaded {
        gen: u64,
        avatars: HashMap<String, (u64, Option<PathBuf>)>,
    },
    LocalScanDone {
        gen: u64,
        tracks: Vec<PlayerTrack>,
        albums: Vec<AlbumSummary>,
    },
    AlbumDetailLoaded {
        gen: u64,
        artist: String,
        album: String,
        tracks: Vec<PlayerTrack>,
    },
    PlaylistDetailLoaded {
        gen: u64,
        req_gen: u64,
        id: String,
        name: String,
        tracks: Vec<PlayerTrack>,
        error: Option<String>,
    },
    BrowsePlaylistDetailLoaded {
        gen: u64,
        req_gen: u64,
        id: String,
        name: String,
        description: String,
        tracks: Vec<PlayerTrack>,
        error: Option<String>,
    },
    PlaylistUpdated {
        gen: u64,
        playlist: PlaylistSummary,
    },
    CollectionsRefreshed {
        gen: u64,
        req_gen: u64,
        playlists: Vec<PlaylistSummary>,
        favorites: Vec<PlayerTrack>,
    },
    CollectionsTracksRemoved {
        gen: u64,
        playlist_id: Option<String>,
        removed_count: usize,
        failed_count: usize,
    },
    CoverReady {
        hash: String,
        path: PathBuf,
    },
    LyricsLoaded {
        gen: u64,
        lines: Vec<LyricLine>,
        plain: String,
        source: String,
    },
    DownloadProgress {
        run_gen: u64,
        track_id: String,
        status: DownloadStatus,
        pct: u8,
        message: String,
    },
    DownloadFinished {
        run_gen: u64,
        track_id: String,
        ok: bool,
        message: String,
    },
    UploadUpdate {
        gen: u64,
        progress: Option<UploadProgress>,
    },
    UploadItemUpdate {
        gen: u64,
        item_id: u64,
        sent_bytes: u64,
        total_bytes: u64,
        stage: String,
        error: Option<String>,
    },
    VaultMutated(String),
    LoginResult {
        ok: bool,
        message: String,
        account: Option<SavedAccount>,
    },
    ProfileUpdated {
        gen: u64,
        account_id: String,
        user: UserInfo,
        /// `None` = avatar tidak diubah; `Some(Some(p))` = avatar baru; `Some(None)` = avatar dihapus.
        avatar_change: Option<Option<PathBuf>>,
        from_avatar_action: bool,
        toast: String,
    },
    AvatarActionFailed {
        gen: u64,
        toast: String,
    },
    EmailOtpActionDone {
        gen: u64,
        account_id: String,
        user: Option<UserInfo>,
        clear_otp: bool,
        toast: String,
    },
    PasswordCodeSent {
        gen: u64,
        masked_email: Option<String>,
        toast: String,
    },
    UsernameCheckResult {
        gen: u64,
        account_id: String,
        status: &'static str,
        reason: String,
    },
    UsernameChanged {
        gen: u64,
        account_id: String,
        user: UserInfo,
        toast: String,
    },
    PasswordResetResult {
        gen: u64,
        from_profile: bool,
        ok: bool,
        next_mode: &'static str,
        info: String,
        error: String,
    },
    PasswordChanged {
        gen: u64,
        account_id: String,
        new_token: Option<String>,
        message: String,
    },
    Toast(String),
    PlaybackError(String),
    StreamCacheStats(banksal_core::StreamCacheStats),
    BillingLoaded {
        gen: u64,
        account_id: String,
        plans: Result<banksal_core::BillingPlansResponse, String>,
        channels: Result<Vec<banksal_core::BillingChannel>, String>,
        subscription: Result<banksal_core::BillingSubscriptionResponse, String>,
        orders: Vec<banksal_core::BillingOrder>,
    },
    BillingOrderUpdated {
        gen: u64,
        account_id: String,
        expected_order_id: Option<String>,
        poll_seq: u64,
        order: Result<banksal_core::BillingOrder, String>,
        from_checkout: bool,
        is_action: bool,
        conflict_active_order: Option<banksal_core::BillingOrder>,
    },
    UpdateCheckFinished {
        gen: u64,
        channel: banksal_core::updater::UpdateChannel,
        result: banksal_core::updater::UpdateCheckResult,
    },
    UpdateDownloadProgress(banksal_core::updater::DownloadProgress),
    UpdateDownloadFinished(Result<std::path::PathBuf, String>),
    AnnouncementsLoaded {
        gen: u64,
        account_id: String,
        result: Result<Option<banksal_core::announcements::AnnouncementsResponse>, String>,
    },
}

#[derive(Clone, Debug)]
pub struct BillingCheckoutTarget {
    pub kind: String,
    pub title: String,
    pub tier_slug: Option<String>,
    pub billing_period: Option<String>,
    pub amount_idr: i64,
}

pub struct BanksalApp {
    pub rt: Arc<tokio::runtime::Runtime>,
    pub store: Arc<LocalStore>,
    pub audio: Arc<AudioEngine>,
    pub client: Option<BanksalClient>,
    pub settings: AppSettings,
    pub accounts: Vec<SavedAccount>,
    pub account_id: String,
    pub server_url: String,
    pub profile: Option<UserInfo>,
    pub user_can_download: bool,
    pub avatar_path: Option<PathBuf>,
    pub avatar_busy: bool,
    pub avatar_mutation_gens: Arc<std::sync::Mutex<HashMap<String, u64>>>,
    pub account_avatar_paths: HashMap<String, PathBuf>,

    // Navigation & Shell UI
    pub route: Route,
    pub player_return_route: Route,
    pub album_return_route: Route,
    pub sidebar_expanded: bool,
    pub queue_drawer_open: bool,
    pub active_input: Option<ActiveInput>,
    pub input_cursor: usize,
    pub input_anchor: Option<usize>,
    pub input_dragging: bool,
    pub input_scroll_x: Rc<Cell<f32>>,
    pub bio_scroll_y: Rc<Cell<f32>>,
    pub bio_input_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub input_text_bounds: Rc<std::cell::RefCell<HashMap<ActiveInput, Bounds<Pixels>>>>,
    pub account_popover_open: bool,
    pub download_popover_open: bool,
    pub scheme_popover_open: bool,
    pub scheme_popover_from_player: bool,
    pub pipeline_modal_open: bool,
    pub live_pipeline_modal_open: bool,
    pub lyrics_popup_open: bool,
    pub player_actions_open: bool,
    pub player_save_pl_open: bool,
    pub active_dropdown: Option<&'static str>,
    pub track_menu_track: Option<PlayerTrack>,
    pub track_menu_pos: Option<(f32, f32)>,
    pub track_menu_playlist_open: bool,
    pub inspector_track: Option<PlayerTrack>,
    pub toast: Option<(String, Instant)>,

    // Library & Collections Data
    pub albums: Vec<AlbumSummary>,
    pub library_tracks: Vec<PlayerTrack>,
    pub local_tracks: Vec<PlayerTrack>,
    pub local_albums: Vec<AlbumSummary>,
    pub local_folder: String,
    pub local_scanning: bool,
    pub favorite_tracks: Vec<PlayerTrack>,
    pub favorite_ids: HashSet<String>,
    pub playlists: Vec<PlaylistSummary>,
    pub selected_playlist_id: String,
    pub selected_playlist_name: String,
    pub playlist_tracks: Vec<PlayerTrack>,
    pub playlist_req_gen: u64,
    pub history_items: Vec<HistoryItem>,
    pub profile_stats: Option<ProfileStatsResponse>,
    pub stats_from_history_fallback: bool,
    pub stats_capped: bool,
    pub stats_period: String, // "day" | "week" | "month" | "year"
    pub stats_metric: String, // "plays" | "time"
    pub stats_chart_state: StatsChartState,
    pub stats_chart_selected_idx: Option<usize>,
    pub stats_chart_gen: Arc<AtomicU64>,
    pub top_song_tracks: Vec<PlayerTrack>,
    pub top_song_counts: Vec<usize>,
    pub home_hires_tracks: Vec<PlayerTrack>,

    // Browse & Album Detail State
    pub browse_scope: String,
    pub browse_collection_tab: String,
    pub browse_playlist_id: String,
    pub browse_playlist_name: String,
    pub browse_playlist_desc: String,
    pub browse_playlist_tracks: Vec<PlayerTrack>,
    pub browse_playlist_loading: bool,
    pub browse_playlist_error: String,
    pub browse_playlist_req_gen: u64,
    pub browse_tab: String,
    pub browse_search: String,
    pub browse_sort: String,
    pub browse_lossless_filter: bool,
    pub browse_hi_res_only: bool,
    pub browse_page: usize,
    pub browse_scroll: ScrollHandle,
    pub browse_last_scroll_y: f32,
    pub browse_scrollbar_dragging: bool,
    pub browse_scrollbar_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub hovered_album_key: Option<String>,
    pub album_hover_t: HashMap<String, f32>,
    pub detail_album: Option<AlbumSummary>,
    pub detail_tracks: Vec<PlayerTrack>,
    pub detail_loading: bool,

    // Collections State
    pub collections_tab: String,
    pub collections_page: usize,
    pub collections_search: String,
    pub playlist_loading: bool,
    pub playlist_error: String,
    pub collections_refresh_gen: u64,
    pub collections_selected_positions: HashSet<usize>,
    pub collections_selected_favs: HashSet<String>,
    pub collections_mutating: bool,
    pub new_playlist_name: String,
    pub new_playlist_note: String,
    pub editing_playlist_id: String,
    pub editing_playlist_name: String,
    pub editing_playlist_note: String,
    pub queue_playlist_name: String,

    // Offline State
    pub offline_tracks: Vec<PlayerTrack>,
    pub cached_ids: HashSet<String>,
    pub offline_tab: String,
    pub offline_search: String,
    pub offline_page: usize,
    pub offline_expanded: HashSet<String>,
    pub cache_count: usize,
    pub cache_bytes: i64,

    // Vault State
    pub vault_tracks: Vec<PlayerTrack>,
    pub vault_quota: VaultQuota,
    pub vault_quota_loaded: bool,
    pub vault_section: String,
    pub vault_source_filter: String,
    pub byo_guide_open: bool,
    pub vault_upload_target_id: String,
    pub vault_upload_target_touched: bool,
    pub vault_tab: String,
    pub vault_search: String,
    pub vault_page: usize,
    pub vault_selected: HashSet<String>,
    pub vault_expanded: HashSet<String>,
    pub vault_edit_title: String,
    pub vault_edit_artist: String,
    pub vault_edit_album: String,
    pub vault_edit_album_artist: String,
    pub vault_edit_album_artist_initial: String,
    pub vault_edit_clear_album_artist: bool,
    pub vault_edit_vis: String,
    pub vault_confirm_public_download: bool,
    pub vault_upload_path: String,
    pub upload_selected_paths: Vec<PathBuf>,
    pub upload_progress: Option<UploadProgress>,
    pub upload_queue: Vec<VaultUploadItem>,
    pub upload_next_id: u64,
    pub upload_paused_all: bool,
    pub upload_run_gen: Arc<AtomicU64>,
    pub upload_cancel_file: Arc<AtomicBool>,
    pub upload_cancel_all: Arc<AtomicBool>,
    pub upload_active_id: Arc<std::sync::RwLock<Option<String>>>,
    pub upload_active_abort: Arc<Mutex<Option<tokio::task::AbortHandle>>>,

    // Player & Lyrics & Audio State
    pub queue: Vec<PlayerTrack>,
    pub queue_index: Option<usize>,
    pub shuffle_on: bool,
    pub shuffle_order: Vec<usize>,
    pub repeat_mode: String, // "off" | "all" | "one"
    pub player_tab: String,  // "queue" | "lyrics"
    pub snap: AudioSnapshot,
    pub lyrics: Vec<LyricLine>,
    pub plain_lyrics: String,
    pub lyrics_source: String,
    pub lyric_offset_ms: i64,
    pub turntable_scale_pct: u32,
    pub player_text_scale_pct: u32,
    pub lyric_glow_pct: u32,
    pub lyric_blur_pct: u32,
    pub turntable_scale_str: String,
    pub player_text_scale_str: String,
    pub lyric_glow_str: String,
    pub lyric_blur_str: String,
    pub spin_angle_rad: f32,
    pub tonearm_angle_rad: f32,
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub turntable_src_hash: String,
    pub turntable_src_bgra: Option<Arc<(u32, Vec<u8>)>>,
    pub turntable_rotated_img: Option<Arc<RenderImage>>,
    pub turntable_last_rendered_angle: f32,
    pub cover_aura_color: Option<gpui::Hsla>,
    pub cover_aura_colors: HashMap<String, gpui::Hsla>,
    pub smooth_pos_ms: f64,
    pub last_tick_instant: Instant,
    pub smooth_watt: f32,
    pub smooth_bass_db: f32,
    pub smooth_peak_l_db: f32,
    pub smooth_peak_r_db: f32,
    pub smooth_rms_db: f32,
    pub smooth_peak_db: f32,
    pub sleep_deadline: Option<Instant>,
    pub sleep_end_of_track: bool,
    pub sleep_label: String,
    pub vol_dragging: bool,
    pub vol_rail_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub seek_dragging: bool,
    pub seek_arc_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub seek_arc_center: Rc<Cell<(f32, f32)>>,
    pub pending_resume_pos_ms: Option<u64>,
    pub lyric_btn_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub player_root_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub lyrics_scroll: ScrollHandle,
    pub lyrics_scroll_target_y: Option<f32>,
    pub lyrics_last_anim_y: Option<f32>,
    pub lyrics_last_active_idx: Option<usize>,
    pub lyrics_user_scroll_until: Option<Instant>,

    // Audio / Settings State
    pub settings_tab: String, // "01" | "02" | "03" | "04"
    pub settings_scroll: ScrollHandle,
    pub settings_scroll_target_y: Option<f32>,
    pub settings_last_anim_y: Option<f32>,
    pub settings_last_scroll_y: f32,
    pub settings_dial_angle_deg: f32,
    pub settings_spy_lock_until: Option<Instant>,
    pub settings_drag: Option<SettingsDrag>,
    pub tt_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub txt_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub lglow_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub lblur_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub bal_slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub eq_band_bounds: [Rc<Cell<Bounds<Pixels>>>; 10],
    pub autoeq_path: String,
    pub billing_loading: bool,
    pub billing_submitting: bool,
    pub billing_error: String,
    pub billing_plans: banksal_core::BillingPlansResponse,
    pub billing_channels: Vec<banksal_core::BillingChannel>,
    pub billing_channels_error: String,
    pub billing_sub: Option<banksal_core::BillingSubscriptionResponse>,
    pub billing_sub_error: String,
    pub billing_orders: Vec<banksal_core::BillingOrder>,
    pub billing_yearly: bool,
    pub billing_donation_input: String,
    pub billing_target: Option<BillingCheckoutTarget>,
    pub billing_selected_channel: String,
    pub billing_mobile_input: String,
    pub billing_email_input: String,
    pub billing_cashtag_input: String,
    pub billing_payer_note_input: String,
    pub billing_confirm_cancel: bool,
    pub billing_order: Option<banksal_core::BillingOrder>,
    pub billing_qr_cache: Option<(String, Arc<RenderImage>)>,
    pub billing_last_poll_at: Option<Instant>,
    pub billing_gen: Arc<AtomicU64>,
    pub billing_poll_seq: Arc<AtomicU64>,
    pub dac_devices: Vec<DacDeviceInfo>,
    pub audio_devices: Vec<String>,
    pub stream_cache_mb: f64,
    pub stream_cache_entries: usize,
    pub stream_cache_last_applied_mb: Option<u32>,
    pub crash_enabled: bool,
    pub crash_last_log: Option<String>,

    // Profile & Login Form State
    pub profile_tab: String, // "overview" | "edit"
    pub profile_username_input: String,
    pub profile_username_password_input: String,
    pub username_check_status: String, // "" | "checking" | "available" | "taken" | "invalid" | "unchanged" | "error"
    pub username_check_reason: String,
    pub username_check_gen: Arc<AtomicU64>,
    pub username_busy: bool,
    pub profile_display_input: String,
    pub profile_bio_input: String,
    pub profile_email_input: String,
    pub profile_email_password_input: String,
    pub profile_email_otp_input: String,
    pub email_otp_busy: bool,
    pub password_current_input: String,
    pub password_new_input: String,
    pub password_confirm_input: String,
    pub password_otp_input: String,
    pub password_otp_sent_to: String,
    pub password_code_busy: bool,
    pub login_mode: String,         // "credentials" | "token"
    pub login_reset_mode: String,   // "" | "request" | "confirm"
    pub profile_reset_mode: String, // "" | "request" | "confirm"
    pub reset_email_input: String,
    pub reset_code_input: String,
    pub reset_new_password_input: String,
    pub reset_confirm_password_input: String,
    pub reset_busy: bool,
    pub reset_gen: u64,
    pub reset_info: String,
    pub reset_error: String,
    pub login_is_add_account: bool,
    pub expired_session_info: Option<(String, String, String)>,
    pub login_show_custom_server: bool,
    pub login_server_input: String,
    pub login_username_input: String,
    pub login_password_input: String,
    pub login_token_input: String,
    pub login_busy: bool,
    pub login_error: String,

    // Downloads & Covers
    pub download_jobs: Vec<DownloadJob>,
    pub download_worker_active: bool,
    pub downloads_paused: bool,
    pub download_active_track_id: Option<String>,
    pub download_active_abort: Option<tokio::task::AbortHandle>,
    pub download_run_gen: u64,
    pub cover_paths: HashMap<String, PathBuf>,
    pub cover_inflight: HashSet<String>,

    // Concurrency & OS Integrations
    pub playback_gen: Arc<AtomicU64>,
    pub preload_seq: Arc<AtomicU64>,
    pub account_gen: Arc<AtomicU64>,
    pub playback_start_lock: Arc<Mutex<()>>,
    pub local_scan_gen: Arc<AtomicU64>,
    pub last_ended_gen: Option<u64>,
    pub preloaded_for_gen: Option<u64>,
    pub last_gapless_transitions: u64,
    pub bg_tx: mpsc::Sender<BgEvent>,
    pub bg_rx: Arc<Mutex<mpsc::Receiver<BgEvent>>>,
    pub os_media: Option<OsMediaController>,
    pub media_rx: Arc<Mutex<mpsc::Receiver<OsMediaCmd>>>,
    pub tray: Option<TrayController>,
    pub tray_rx: Arc<Mutex<mpsc::Receiver<TrayCmd>>>,
    pub last_tray_playing: bool,
    pub last_tray_track_id: String,
    pub last_tray_bg_playback: bool,
    pub last_media_status: PlaybackStatus,
    pub last_media_track_id: String,
    pub revealed_inputs: HashSet<ActiveInput>,
    pub revealed_until: HashMap<ActiveInput, Instant>,
    pub last_active_input: Option<ActiveInput>,
    pub quitting: Arc<AtomicBool>,
    pub tick_counter: u64,
    pub should_quit: bool,
    pub install_kind: crate::updater_install::DesktopInstallKind,
    pub update_checking: bool,
    pub update_check_gen: u64,
    pub update_check_result: Option<banksal_core::updater::UpdateCheckResult>,
    pub update_downloading: bool,
    pub update_progress: banksal_core::updater::DownloadProgress,
    pub update_cancel_flag: Arc<AtomicBool>,
    pub update_pkg_command: Option<String>,
    pub pending_channel_switch: Option<banksal_core::updater::UpdateChannel>,
    pub welcome_open: bool,
    pub welcome_step: usize,
    pub active_guide_page: Option<String>,
    pub announcements: Vec<banksal_core::announcements::Announcement>,
    pub announcement_unread: u32,
    pub announcements_open: bool,
    pub announcements_loading: bool,
    pub announcements_account_id: String,
}

impl BanksalApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let rt = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("gagal membuat tokio runtime"),
        );
        let (store, store_fallback_warn) = match LocalStore::open_default() {
            Ok(s) => (Arc::new(s), false),
            Err(err) => {
                tracing::error!(
                    "gagal membuka LocalStore default: {err}; menggunakan folder sementara"
                );
                let tmp = std::env::temp_dir().join("banksal-player-fallback");
                match LocalStore::open_in(&tmp) {
                    Ok(s) => (Arc::new(s), true),
                    Err(err2) => {
                        eprintln!(
                            "FATAL: gagal membuka penyimpanan lokal: {err}; fallback gagal: {err2}"
                        );
                        std::process::exit(1);
                    }
                }
            }
        };
        let settings = store.load_settings().unwrap_or_default();
        banksal_core::client::set_default_client_source("desktop");
        let _ = banksal_core::diag_log::init_default();
        crate::components::set_reduce_motion(settings.reduce_motion);
        banksal_core::client::set_default_accept_language(
            if language_is_english(&settings.language) {
                "en"
            } else {
                "id"
            },
        );
        let init_tt_scale = settings.turntable_scale_pct.clamp(70, 200);
        let init_txt_scale = settings.player_text_scale_pct.clamp(75, 150);
        let init_lglow = settings.lyric_glow_pct.clamp(0, 150);
        let init_welcome_open = !settings.onboarding_completed;
        let init_lblur = settings.lyric_blur_pct.clamp(0, 100);
        let init_bg_playback = settings.background_playback;
        let init_stream_cache_max_mb = settings.stream_cache_max_mb;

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
        audio.set_crossfade_secs(settings.crossfade_secs);
        audio.set_eq_config(eq_config_from_settings(&settings));

        let audio_devices: Vec<String> = AudioEngine::list_output_devices()
            .into_iter()
            .map(|d| d.name)
            .collect();
        let dac_devices = AudioEngine::list_dac_devices();

        let default_local = if !settings.local_music_folder.trim().is_empty()
            && !settings.local_music_folder.starts_with("/storage/emulated")
        {
            settings.local_music_folder.clone()
        } else {
            "~/Music".to_string()
        };

        let accounts = store.list_accounts().unwrap_or_default();
        let active_acct = store.active_account().ok().flatten();
        let active_acct_id = active_acct
            .as_ref()
            .map(|a| a.id.clone())
            .unwrap_or_default();
        if !active_acct_id.is_empty() {
            let _ = store.claim_legacy_cached_tracks(&active_acct_id);
        }
        let cached_entries = if active_acct_id.is_empty() {
            Vec::new()
        } else {
            store
                .list_cached_tracks_for(&active_acct_id)
                .unwrap_or_default()
        };
        let cached_ids: HashSet<String> =
            cached_entries.iter().map(|c| c.track.id.clone()).collect();
        let offline_tracks: Vec<PlayerTrack> =
            cached_entries.into_iter().map(|c| c.track).collect();
        let (cache_count, cache_bytes) = if active_acct_id.is_empty() {
            (0, 0)
        } else {
            store
                .cache_total_bytes_for(&active_acct_id)
                .unwrap_or((0, 0))
        };
        let mut account_avatar_paths = HashMap::new();
        for a in &accounts {
            if let Some(path) = store.read_account_avatar(&a.id) {
                account_avatar_paths.insert(a.id.clone(), path);
            }
        }

        let (bg_tx, bg_rx) = mpsc::channel();
        let (media_tx, media_rx) = mpsc::channel();
        let (tray_tx, tray_rx) = mpsc::channel();

        let os_media = Some(OsMediaController::start(move |cmd| {
            let _ = media_tx.send(cmd);
        }));
        let tray = Some(TrayController::spawn(
            TraySnapshot {
                background_playback: settings.background_playback,
                ..Default::default()
            },
            move |cmd| {
                let _ = tray_tx.send(cmd);
            },
        ));

        let snap = audio.snapshot();
        let initial_route = if active_acct.is_some() {
            Route::Home
        } else {
            Route::Login
        };
        let avatar_path = active_acct
            .as_ref()
            .and_then(|a| account_avatar_paths.get(&a.id).cloned());

        let mut app = Self {
            rt,
            store,
            audio,
            client: None,
            settings,
            accounts,
            account_id: active_acct
                .as_ref()
                .map(|a| a.id.clone())
                .unwrap_or_default(),
            server_url: active_acct
                .as_ref()
                .map(|a| a.server_url.clone())
                .unwrap_or_else(|| "https://api.banksal.my.id".to_string()),
            profile: None,
            user_can_download: true,
            avatar_path,
            avatar_busy: false,
            avatar_mutation_gens: Arc::new(std::sync::Mutex::new(HashMap::new())),
            account_avatar_paths,
            route: initial_route,
            player_return_route: Route::Home,
            album_return_route: Route::Browse,
            sidebar_expanded: false,
            queue_drawer_open: false,
            active_input: None,
            input_cursor: 0,
            input_anchor: None,
            input_dragging: false,
            input_scroll_x: Rc::new(Cell::new(0.0)),
            bio_scroll_y: Rc::new(Cell::new(0.0)),
            bio_input_bounds: Rc::new(Cell::new(Bounds::default())),
            input_text_bounds: Rc::new(std::cell::RefCell::new(HashMap::new())),
            account_popover_open: false,
            download_popover_open: false,
            scheme_popover_open: false,
            scheme_popover_from_player: false,
            pipeline_modal_open: false,
            live_pipeline_modal_open: false,
            lyrics_popup_open: false,
            player_actions_open: false,
            player_save_pl_open: false,
            active_dropdown: None,
            track_menu_track: None,
            track_menu_pos: None,
            track_menu_playlist_open: false,
            inspector_track: None,
            toast: None,
            albums: Vec::new(),
            library_tracks: Vec::new(),
            local_tracks: Vec::new(),
            local_albums: Vec::new(),
            local_folder: default_local,
            local_scanning: false,
            favorite_tracks: Vec::new(),
            favorite_ids: HashSet::new(),
            playlists: Vec::new(),
            selected_playlist_id: String::new(),
            selected_playlist_name: String::new(),
            playlist_tracks: Vec::new(),
            playlist_req_gen: 0,
            history_items: Vec::new(),
            profile_stats: None,
            stats_from_history_fallback: false,
            stats_capped: false,
            stats_period: "week".to_string(),
            stats_metric: "plays".to_string(),
            stats_chart_state: StatsChartState::Loading,
            stats_chart_selected_idx: None,
            stats_chart_gen: Arc::new(AtomicU64::new(0)),
            top_song_tracks: Vec::new(),
            top_song_counts: Vec::new(),
            home_hires_tracks: Vec::new(),
            browse_scope: "all".to_string(),
            browse_collection_tab: "playlists".to_string(),
            browse_playlist_id: String::new(),
            browse_playlist_name: String::new(),
            browse_playlist_desc: String::new(),
            browse_playlist_tracks: Vec::new(),
            browse_playlist_loading: false,
            browse_playlist_error: String::new(),
            browse_playlist_req_gen: 0,
            browse_tab: "albums".to_string(),
            browse_search: String::new(),
            browse_sort: "default".to_string(),
            browse_lossless_filter: false,
            browse_hi_res_only: false,
            browse_page: 0,
            browse_scroll: ScrollHandle::new(),
            browse_last_scroll_y: 0.0,
            browse_scrollbar_dragging: false,
            browse_scrollbar_bounds: Rc::new(Cell::new(Bounds::default())),
            hovered_album_key: None,
            album_hover_t: HashMap::new(),
            detail_album: None,
            detail_tracks: Vec::new(),
            detail_loading: false,
            collections_tab: "playlists".to_string(),
            collections_page: 0,
            collections_search: String::new(),
            playlist_loading: false,
            playlist_error: String::new(),
            collections_refresh_gen: 0,
            collections_selected_positions: HashSet::new(),
            collections_selected_favs: HashSet::new(),
            collections_mutating: false,
            new_playlist_name: String::new(),
            new_playlist_note: String::new(),
            editing_playlist_id: String::new(),
            editing_playlist_name: String::new(),
            editing_playlist_note: String::new(),
            queue_playlist_name: String::new(),
            offline_tracks,
            cached_ids,
            offline_tab: "artists".to_string(),
            offline_search: String::new(),
            offline_page: 0,
            offline_expanded: HashSet::new(),
            cache_count,
            cache_bytes,
            vault_tracks: Vec::new(),
            vault_quota: VaultQuota::default(),
            vault_quota_loaded: false,
            vault_section: "vault".to_string(),
            vault_source_filter: "all".to_string(),
            byo_guide_open: false,
            vault_upload_target_id: String::new(),
            vault_upload_target_touched: false,
            vault_tab: "artists".to_string(),
            vault_search: String::new(),
            vault_page: 0,
            vault_selected: HashSet::new(),
            vault_expanded: HashSet::new(),
            vault_edit_title: String::new(),
            vault_edit_artist: String::new(),
            vault_edit_album: String::new(),
            vault_edit_album_artist: String::new(),
            vault_edit_album_artist_initial: String::new(),
            vault_edit_clear_album_artist: false,
            vault_edit_vis: "private".to_string(),
            vault_confirm_public_download: false,
            vault_upload_path: String::new(),
            upload_selected_paths: Vec::new(),
            upload_progress: None,
            upload_queue: Vec::new(),
            upload_next_id: 1,
            upload_paused_all: false,
            upload_run_gen: Arc::new(AtomicU64::new(0)),
            upload_cancel_file: Arc::new(AtomicBool::new(false)),
            upload_cancel_all: Arc::new(AtomicBool::new(false)),
            upload_active_id: Arc::new(std::sync::RwLock::new(None)),
            upload_active_abort: Arc::new(Mutex::new(None)),
            queue: Vec::new(),
            queue_index: None,
            shuffle_on: false,
            shuffle_order: Vec::new(),
            repeat_mode: "off".to_string(),
            player_tab: "queue".to_string(),
            snap,
            lyrics: Vec::new(),
            plain_lyrics: String::new(),
            lyrics_source: String::new(),
            lyric_offset_ms: 0,
            turntable_scale_pct: init_tt_scale,
            player_text_scale_pct: init_txt_scale,
            lyric_glow_pct: init_lglow,
            lyric_blur_pct: init_lblur,
            turntable_scale_str: init_tt_scale.to_string(),
            player_text_scale_str: init_txt_scale.to_string(),
            lyric_glow_str: init_lglow.to_string(),
            lyric_blur_str: init_lblur.to_string(),
            spin_angle_rad: 0.0,
            tonearm_angle_rad: TONEARM_PARK_RAD,
            viewport_w: 1360.0,
            viewport_h: 840.0,
            turntable_src_hash: String::new(),
            turntable_src_bgra: None,
            turntable_rotated_img: None,
            turntable_last_rendered_angle: f32::NAN,
            cover_aura_color: None,
            cover_aura_colors: HashMap::new(),
            smooth_pos_ms: 0.0,
            last_tick_instant: Instant::now(),
            smooth_watt: 0.0,
            smooth_bass_db: -60.0,
            smooth_peak_l_db: -96.0,
            smooth_peak_r_db: -96.0,
            smooth_rms_db: -96.0,
            smooth_peak_db: -96.0,
            sleep_deadline: None,
            sleep_end_of_track: false,
            sleep_label: String::new(),
            vol_dragging: false,
            vol_rail_bounds: Rc::new(Cell::new(Bounds::default())),
            seek_dragging: false,
            seek_arc_bounds: Rc::new(Cell::new(Bounds::default())),
            seek_arc_center: Rc::new(Cell::new((0.0, 0.0))),
            pending_resume_pos_ms: None,
            lyric_btn_bounds: Rc::new(Cell::new(Bounds::default())),
            player_root_bounds: Rc::new(Cell::new(Bounds::default())),
            lyrics_scroll: ScrollHandle::new(),
            lyrics_scroll_target_y: None,
            lyrics_last_anim_y: None,
            lyrics_last_active_idx: None,
            lyrics_user_scroll_until: None,
            settings_tab: "01".to_string(),
            settings_scroll: ScrollHandle::new(),
            settings_scroll_target_y: None,
            settings_last_anim_y: None,
            settings_last_scroll_y: 0.0,
            settings_dial_angle_deg: 0.0,
            settings_spy_lock_until: None,
            settings_drag: None,
            tt_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            txt_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            lglow_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            lblur_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            bal_slider_bounds: Rc::new(Cell::new(Bounds::default())),
            eq_band_bounds: std::array::from_fn(|_| Rc::new(Cell::new(Bounds::default()))),
            autoeq_path: String::new(),
            billing_loading: false,
            billing_submitting: false,
            billing_error: String::new(),
            billing_plans: banksal_core::BillingPlansResponse::default(),
            billing_channels: Vec::new(),
            billing_channels_error: String::new(),
            billing_sub: None,
            billing_sub_error: String::new(),
            billing_orders: Vec::new(),
            billing_yearly: false,
            billing_donation_input: "50000".to_string(),
            billing_target: None,
            billing_selected_channel: String::new(),
            billing_mobile_input: String::new(),
            billing_email_input: String::new(),
            billing_cashtag_input: String::new(),
            billing_payer_note_input: String::new(),
            billing_confirm_cancel: false,
            billing_order: None,
            billing_qr_cache: None,
            billing_last_poll_at: None,
            billing_gen: Arc::new(AtomicU64::new(0)),
            billing_poll_seq: Arc::new(AtomicU64::new(0)),
            dac_devices,
            audio_devices,
            stream_cache_mb: 0.0,
            stream_cache_entries: 0,
            stream_cache_last_applied_mb: Some(init_stream_cache_max_mb),
            crash_enabled: crate::crash::is_enabled(),
            crash_last_log: crate::crash::read_last_crash(),
            profile_tab: "overview".to_string(),
            profile_username_input: String::new(),
            profile_username_password_input: String::new(),
            username_check_status: String::new(),
            username_check_reason: String::new(),
            username_check_gen: Arc::new(AtomicU64::new(0)),
            username_busy: false,
            profile_display_input: String::new(),
            profile_bio_input: String::new(),
            profile_email_input: String::new(),
            profile_email_password_input: String::new(),
            profile_email_otp_input: String::new(),
            email_otp_busy: false,
            password_current_input: String::new(),
            password_new_input: String::new(),
            password_confirm_input: String::new(),
            password_otp_input: String::new(),
            password_otp_sent_to: String::new(),
            password_code_busy: false,
            login_mode: "credentials".to_string(),
            login_reset_mode: String::new(),
            profile_reset_mode: String::new(),
            reset_email_input: String::new(),
            reset_code_input: String::new(),
            reset_new_password_input: String::new(),
            reset_confirm_password_input: String::new(),
            reset_busy: false,
            reset_gen: 0,
            reset_info: String::new(),
            reset_error: String::new(),
            login_is_add_account: false,
            expired_session_info: None,
            login_show_custom_server: false,
            login_server_input: "https://api.banksal.my.id".to_string(),
            login_username_input: String::new(),
            login_password_input: String::new(),
            login_token_input: String::new(),
            login_busy: false,
            login_error: String::new(),
            download_jobs: Vec::new(),
            download_worker_active: false,
            downloads_paused: false,
            download_active_track_id: None,
            download_active_abort: None,
            download_run_gen: 0,
            cover_paths: HashMap::new(),
            cover_inflight: HashSet::new(),
            playback_gen: Arc::new(AtomicU64::new(0)),
            preload_seq: Arc::new(AtomicU64::new(0)),
            account_gen: Arc::new(AtomicU64::new(0)),
            playback_start_lock: Arc::new(Mutex::new(())),
            local_scan_gen: Arc::new(AtomicU64::new(0)),
            last_ended_gen: None,
            preloaded_for_gen: None,
            last_gapless_transitions: 0,
            bg_tx,
            bg_rx: Arc::new(Mutex::new(bg_rx)),
            os_media,
            media_rx: Arc::new(Mutex::new(media_rx)),
            tray,
            tray_rx: Arc::new(Mutex::new(tray_rx)),
            last_tray_playing: false,
            last_tray_track_id: String::new(),
            last_tray_bg_playback: init_bg_playback,
            last_media_status: PlaybackStatus::Stopped,
            last_media_track_id: String::new(),
            revealed_inputs: HashSet::new(),
            revealed_until: HashMap::new(),
            last_active_input: None,
            quitting: Arc::new(AtomicBool::new(false)),
            tick_counter: 0,
            should_quit: false,
            install_kind: crate::updater_install::detect_install_kind(),
            update_checking: false,
            update_check_gen: 0,
            update_check_result: None,
            update_downloading: false,
            update_progress: banksal_core::updater::DownloadProgress::default(),
            update_cancel_flag: Arc::new(AtomicBool::new(false)),
            update_pkg_command: None,
            pending_channel_switch: None,
            welcome_open: init_welcome_open,
            welcome_step: 0,
            active_guide_page: None,
            announcements: Vec::new(),
            announcement_unread: 0,
            announcements_open: false,
            announcements_loading: false,
            announcements_account_id: String::new(),
        };

        if store_fallback_warn {
            app.show_toast("Penyimpanan utama tidak dapat dibuka; memakai penyimpanan sementara.");
        }
        if let Some(acct) = active_acct {
            app.sync_account(acct);
            app.refresh_announcements(cx);
        }
        if app.settings.local_music_enabled {
            app.trigger_local_scan(false);
        }
        if app.settings.auto_check_updates {
            app.check_for_updates(false, cx);
        }

        // Loop tick ringan 33ms (~30fps saat idle, sangat hemat CPU, smooth untuk turntable/lirik/watt meter)
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(33))
                .await;
            let alive = weak
                .update(cx, |this, cx| {
                    this.on_tick(cx);
                })
                .is_ok();
            if !alive {
                break;
            }
        })
        .detach();

        app
    }

    pub fn palette(&self) -> Palette {
        Palette::resolve_styled(
            self.is_dark(),
            &self.settings.color_scheme,
            &self.settings.ui_style,
        )
    }

    pub fn content_width(&self) -> f32 {
        let sb = if self.route == Route::Login || self.route == Route::Player {
            0.0
        } else if self.sidebar_expanded {
            228.0
        } else {
            72.0
        };
        let qd = if self.route != Route::Login
            && self.route != Route::Player
            && self.queue_drawer_open
        {
            320.0
        } else {
            0.0
        };
        (self.viewport_w - sb - qd).max(320.0)
    }

    /// Bangun frame gambar sampul berputar (BGRA 220×220, circular anti-aliased) untuk piringan hitam
    pub fn refresh_turntable_disc_image(&mut self, cx: &mut Context<Self>) -> bool {
        let hash = self
            .current_track()
            .map(|t| t.cover_hash.clone())
            .unwrap_or_default();

        if hash.is_empty() {
            if self.turntable_rotated_img.is_some()
                || !self.turntable_src_hash.is_empty()
                || self.cover_aura_color.is_some()
            {
                self.turntable_src_hash.clear();
                self.turntable_src_bgra = None;
                self.turntable_last_rendered_angle = f32::NAN;
                self.cover_aura_color = None;
                if let Some(old) = self.turntable_rotated_img.take() {
                    cx.drop_image(old, None);
                }
                return true;
            }
            return false;
        }

        if self.turntable_src_hash != hash || self.turntable_src_bgra.is_none() {
            let Some(path) = self.cover_paths.get(&hash).cloned() else {
                if self.turntable_src_hash != hash {
                    self.turntable_src_hash = hash;
                    self.turntable_src_bgra = None;
                    self.turntable_last_rendered_angle = f32::NAN;
                    self.cover_aura_color = None;
                    if let Some(old) = self.turntable_rotated_img.take() {
                        cx.drop_image(old, None);
                    }
                    return true;
                }
                return false;
            };
            let loaded = load_square_cover_bgra(&path, 220).map(Arc::new);
            if let Some(ref buf) = loaded {
                if let Some(&cached) = self.cover_aura_colors.get(&hash) {
                    self.cover_aura_color = Some(cached);
                } else {
                    let extracted = extract_dominant_aura_color(buf.0, &buf.1);
                    if let Some(col) = extracted {
                        self.cover_aura_colors.insert(hash.clone(), col);
                    }
                    self.cover_aura_color = extracted;
                }
            } else {
                self.cover_aura_color = None;
            }
            self.turntable_src_hash = hash;
            self.turntable_src_bgra = loaded;
            self.turntable_last_rendered_angle = f32::NAN;
        }

        let Some(src) = self.turntable_src_bgra.as_ref() else {
            return false;
        };

        let angle = self.spin_angle_rad;
        let need_rebuild = self.turntable_rotated_img.is_none()
            || !self.turntable_last_rendered_angle.is_finite()
            || (angle - self.turntable_last_rendered_angle).abs() > 0.005;
        if !need_rebuild {
            return false;
        }

        let next_img = rotate_disc_bgra(src.0, &src.1, angle);
        if let Some(old) = self.turntable_rotated_img.replace(next_img) {
            cx.drop_image(old, None);
        }
        self.turntable_last_rendered_angle = angle;
        true
    }

    pub fn is_dark(&self) -> bool {
        !matches!(self.settings.theme, ThemeMode::Light)
    }

    pub fn is_neu(&self) -> bool {
        self.settings.ui_style.eq_ignore_ascii_case("neumorphism")
    }

    pub fn is_brutal(&self) -> bool {
        self.settings.ui_style.eq_ignore_ascii_case("brutalism")
    }

    pub fn is_english(&self) -> bool {
        language_is_english(&self.settings.language)
    }

    pub fn current_track(&self) -> Option<&PlayerTrack> {
        self.queue_index.and_then(|i| self.queue.get(i))
    }

    pub fn is_playing(&self) -> bool {
        self.snap.status == PlaybackStatus::Playing
    }

    pub fn is_buffering(&self) -> bool {
        self.snap.status == PlaybackStatus::Loading
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }

    pub fn close_overlays(&mut self) {
        self.account_popover_open = false;
        self.download_popover_open = false;
        self.scheme_popover_open = false;
        self.scheme_popover_from_player = false;
        self.lyrics_popup_open = false;
        self.player_actions_open = false;
        self.player_save_pl_open = false;
        self.active_dropdown = None;
        self.track_menu_track = None;
        self.track_menu_pos = None;
        self.track_menu_playlist_open = false;
    }

    pub fn has_open_popup(&self) -> bool {
        self.account_popover_open
            || self.download_popover_open
            || self.scheme_popover_open
            || self.lyrics_popup_open
            || self.player_actions_open
            || self.player_save_pl_open
            || self.active_dropdown.is_some()
            || self.track_menu_track.is_some()
    }

    pub fn update_volume_from_y(&mut self, y: Pixels) {
        if self.snap.bit_perfect_active && !self.snap.app_volume_enabled {
            return;
        }
        let b = self.vol_rail_bounds.get();
        let h = f32::from(b.size.height);
        if h <= 4.0 {
            return;
        }
        let ratio = (1.0 - (f32::from(y) - f32::from(b.top())) / h).clamp(0.0, 1.0);
        self.set_volume(ratio);
    }

    pub fn update_seek_from_point(&mut self, pos: gpui::Point<Pixels>) {
        let dur = self.effective_duration_ms();
        if dur == 0 {
            return;
        }
        let b = self.seek_arc_bounds.get();
        if f32::from(b.size.height) <= 10.0 {
            return;
        }
        let (cx, cy) = self.seek_arc_center.get();
        let dx = f32::from(pos.x) - cx;
        let dy = f32::from(pos.y) - cy;
        let start_rad = -84.0_f32 * std::f32::consts::PI / 180.0;
        let end_rad = 84.0_f32 * std::f32::consts::PI / 180.0;
        let angle = dy.atan2(dx).clamp(start_rad, end_rad);
        let ratio = ((angle - start_rad) / (end_rad - start_rad)).clamp(0.0, 1.0);
        self.seek_ms((dur as f32 * ratio) as u64);
    }

    pub fn is_current_album(&self, album: &str, artist: &str) -> bool {
        self.current_track()
            .map(|t| t.album == album && t.artist == artist)
            .unwrap_or(false)
    }

    pub fn set_turntable_scale(&mut self, pct: u32) {
        let clamped = pct.clamp(70, 200);
        self.turntable_scale_pct = clamped;
        self.turntable_scale_str = clamped.to_string();
        if self.settings.turntable_scale_pct != clamped {
            self.settings.turntable_scale_pct = clamped;
            if self.settings_drag.is_none() {
                self.save_settings();
            }
        }
    }

    pub fn set_player_text_scale(&mut self, pct: u32) {
        let clamped = pct.clamp(75, 150);
        self.player_text_scale_pct = clamped;
        self.player_text_scale_str = clamped.to_string();
        if self.settings.player_text_scale_pct != clamped {
            self.settings.player_text_scale_pct = clamped;
            if self.settings_drag.is_none() {
                self.save_settings();
            }
        }
    }

    pub fn set_lyric_glow(&mut self, pct: u32) {
        let clamped = pct.clamp(0, 150);
        self.lyric_glow_pct = clamped;
        self.lyric_glow_str = clamped.to_string();
        if self.settings.lyric_glow_pct != clamped {
            self.settings.lyric_glow_pct = clamped;
            if self.settings_drag.is_none() {
                self.save_settings();
            }
        }
    }

    pub fn set_lyric_blur(&mut self, pct: u32) {
        let clamped = pct.clamp(0, 100);
        self.lyric_blur_pct = clamped;
        self.lyric_blur_str = clamped.to_string();
        if self.settings.lyric_blur_pct != clamped {
            self.settings.lyric_blur_pct = clamped;
            if self.settings_drag.is_none() {
                self.save_settings();
            }
        }
    }

    pub fn set_lyric_glow_mode(&mut self, mode: &str) {
        let norm = if mode.eq_ignore_ascii_case("char") {
            "char"
        } else {
            "word"
        };
        if self.settings.lyric_glow_mode != norm {
            self.settings.lyric_glow_mode = norm.to_string();
            self.save_settings();
        }
    }

    pub fn set_lyric_lift_mode(&mut self, mode: &str) {
        let norm = match mode.to_ascii_lowercase().as_str() {
            "off" => "off",
            "char" => "char",
            "wave" => "wave",
            _ => "word",
        };
        if self.settings.lyric_lift_mode != norm {
            self.settings.lyric_lift_mode = norm.to_string();
            self.save_settings();
        }
    }

    pub fn update_browse_scroll_from_y(&mut self, y: Pixels) {
        let b = self.browse_scrollbar_bounds.get();
        let h = f32::from(b.size.height);
        if h <= 16.0 {
            return;
        }
        let max_scroll = f32::from(self.browse_scroll.max_offset().y).max(0.0);
        if max_scroll <= 0.5 {
            return;
        }
        let ratio = ((f32::from(y) - f32::from(b.top())) / h).clamp(0.0, 1.0);
        let target_y = -(ratio * max_scroll);
        self.browse_scroll.set_offset(point(px(0.0), px(target_y)));
        self.browse_last_scroll_y = target_y;
    }

    pub fn set_sleep_timer(&mut self, minutes: Option<u32>, end_of_track: bool) {
        if end_of_track {
            self.sleep_deadline = None;
            self.sleep_end_of_track = true;
            self.sleep_label = if self.is_english() {
                "End of track".into()
            } else {
                "Akhir lagu".into()
            };
            self.invalidate_gapless_preload();
        } else if let Some(m) = minutes.filter(|&v| v > 0) {
            self.sleep_deadline = Some(Instant::now() + Duration::from_secs(u64::from(m) * 60));
            self.sleep_end_of_track = false;
            self.sleep_label = format!("{m}m");
        } else {
            self.sleep_deadline = None;
            self.sleep_end_of_track = false;
            self.sleep_label.clear();
        }
    }

    pub fn navigate(&mut self, target: Route) {
        self.close_overlays();
        if target == Route::Player && self.route != Route::Player {
            self.player_return_route = self.route;
        }
        self.route = target;
        self.active_input = None;
        self.clear_revealed_passwords();
        self.hovered_album_key = None;
        self.album_hover_t.clear();
        if target == Route::Settings {
            let st = self.audio.stream_cache_stats();
            self.stream_cache_mb = st.bytes_used as f64 / (1024.0 * 1024.0);
            self.stream_cache_entries = st.entries;
        }
    }

    pub fn save_settings(&self) {
        crate::components::set_reduce_motion(self.settings.reduce_motion);
        banksal_core::client::set_default_accept_language(if self.is_english() {
            "en"
        } else {
            "id"
        });
        let _ = self.store.save_settings(&self.settings);
    }

    pub fn toggle_theme(&mut self) {
        self.settings.theme = if self.is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        self.save_settings();
    }

    pub fn set_color_scheme(&mut self, scheme: &str) {
        self.settings.color_scheme = scheme.to_string();
        self.save_settings();
    }

    pub fn set_ui_style(&mut self, style: &str) {
        self.settings.ui_style = banksal_core::normalize_ui_style(style);
        self.save_settings();
    }

    pub fn set_theme(&mut self, mode: ThemeMode) {
        self.settings.theme = mode;
        self.save_settings();
    }

    pub fn set_language(&mut self, lang: &str) {
        self.settings.language = lang.trim().to_ascii_lowercase();
        banksal_core::client::set_default_accept_language(if self.is_english() {
            "en"
        } else {
            "id"
        });
        self.save_settings();
    }

    pub fn settings_angle_for_sec(sec: &str) -> f32 {
        match sec {
            "02" => 60.0,
            "03" => 120.0,
            "04" => 180.0,
            "05" => 240.0,
            "06" => 300.0,
            _ => 0.0,
        }
    }

    pub fn scroll_settings_to(&mut self, sec: &str) {
        let child_ix = match sec {
            "01" => 1usize,
            "02" => 3,
            "03" => 5,
            "04" => 7,
            "05" => 9,
            "06" => 11,
            _ => 1,
        };
        self.settings_tab = sec.to_string();
        let vp_top = f32::from(self.settings_scroll.bounds().top());
        let max_scroll = f32::from(self.settings_scroll.max_offset().y).max(0.0);
        let target_opt = if sec == "01" {
            Some(0.0_f32)
        } else {
            self.settings_scroll.bounds_for_item(child_ix).map(|cb| {
                let raw_target = (vp_top + 24.0) - f32::from(cb.top());
                raw_target.clamp(-max_scroll, 0.0)
            })
        };
        if let Some(target_y) = target_opt {
            if self.settings.reduce_motion {
                self.settings_scroll
                    .set_offset(point(px(0.0), px(target_y)));
                self.settings_scroll_target_y = None;
                self.settings_last_anim_y = None;
                self.settings_spy_lock_until = None;
                self.settings_dial_angle_deg = Self::settings_angle_for_sec(sec);
            } else {
                self.settings_scroll_target_y = Some(target_y);
                self.settings_last_anim_y = Some(f32::from(self.settings_scroll.offset().y));
                self.settings_spy_lock_until = Some(Instant::now() + Duration::from_millis(550));
            }
        } else {
            self.settings_scroll.scroll_to_top_of_item(child_ix);
        }
    }

    pub fn update_settings_drag(&mut self, pos: gpui::Point<Pixels>) {
        let Some(kind) = self.settings_drag else {
            return;
        };
        match kind {
            SettingsDrag::TurntableScale => {
                let b = self.tt_slider_bounds.get();
                let w = f32::from(b.size.width);
                if w > 8.0 {
                    let ratio = ((f32::from(pos.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let raw = 70.0 + ratio * 130.0;
                    let snapped = ((raw / 5.0).round() * 5.0) as u32;
                    self.set_turntable_scale(snapped);
                }
            }
            SettingsDrag::PlayerTextScale => {
                let b = self.txt_slider_bounds.get();
                let w = f32::from(b.size.width);
                if w > 8.0 {
                    let ratio = ((f32::from(pos.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let raw = 75.0 + ratio * 75.0;
                    let snapped = ((raw / 5.0).round() * 5.0) as u32;
                    self.set_player_text_scale(snapped);
                }
            }
            SettingsDrag::LyricGlow => {
                let b = self.lglow_slider_bounds.get();
                let w = f32::from(b.size.width);
                if w > 8.0 {
                    let ratio = ((f32::from(pos.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let raw = ratio * 150.0;
                    let snapped = ((raw / 5.0).round() * 5.0) as u32;
                    self.set_lyric_glow(snapped);
                }
            }
            SettingsDrag::LyricBlur => {
                let b = self.lblur_slider_bounds.get();
                let w = f32::from(b.size.width);
                if w > 8.0 {
                    let ratio = ((f32::from(pos.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let raw = ratio * 100.0;
                    let snapped = ((raw / 5.0).round() * 5.0) as u32;
                    self.set_lyric_blur(snapped);
                }
            }
            SettingsDrag::BalanceLr => {
                let b = self.bal_slider_bounds.get();
                let w = f32::from(b.size.width);
                if w > 8.0 {
                    let ratio = ((f32::from(pos.x) - f32::from(b.left())) / w).clamp(0.0, 1.0);
                    let raw = -6.0 + ratio * 12.0;
                    let snapped = (raw * 2.0).round() * 0.5;
                    if (self.settings.balance_lr_db - snapped).abs() > 0.01 {
                        self.settings.balance_lr_db = snapped.clamp(-6.0, 6.0);
                        self.apply_eq_settings();
                    }
                }
            }
            SettingsDrag::EqBand(idx) if idx < 10 => {
                let b = self.eq_band_bounds[idx].get();
                let h = f32::from(b.size.height);
                if h > 8.0 {
                    let ratio = (1.0 - (f32::from(pos.y) - f32::from(b.top())) / h).clamp(0.0, 1.0);
                    let raw = -12.0 + ratio * 24.0;
                    let snapped = (raw * 2.0).round() * 0.5;
                    if (self.settings.eq_bands[idx] - snapped).abs() > 0.01
                        || !self.settings.eq_enabled
                    {
                        self.settings.eq_enabled = true;
                        self.settings.eq_mode = "geq".into();
                        self.settings.eq_preset = "custom".into();
                        self.settings.eq_bands[idx] = snapped.clamp(-12.0, 12.0);
                        self.apply_eq_settings();
                    }
                }
            }
            _ => {}
        }
    }

    pub fn persist_playback_session(&self) {
        if self.account_id.is_empty() || self.queue.is_empty() {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let sess = PlaybackSessionSnapshot {
            queue: self.queue.clone(),
            current_index: self.queue_index.unwrap_or(0),
            position_ms: self.snap.position_ms,
            shuffle_on: self.shuffle_on,
            repeat_on: self.repeat_mode != "off",
            repeat_mode: self.repeat_mode.clone(),
            updated_at: now,
        };
        let _ = self.store.save_playback_session(&self.account_id, &sess);
    }

    // ─── Account Sync & Isolation ────────────────────────────────────────────────

    pub fn sync_account(&mut self, acct: SavedAccount) {
        if acct.token.trim().is_empty() {
            self.client = None;
            self.account_id.clear();
            self.route = Route::Login;
            self.login_error = if self.is_english() {
                "Saved account has no API token. Please sign in again.".into()
            } else {
                "Akun tersimpan tidak memiliki token API. Silakan masuk ulang.".into()
            };
            return;
        }
        let gen = self.account_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) else {
            self.show_toast("URL server akun tidak valid.");
            return;
        };
        self.client = Some(cli.clone());
        self.account_id = acct.id.clone();
        self.server_url = acct.server_url.clone();
        self.audio.set_stream_cache_account(&acct.id);
        let _ = self.store.claim_legacy_cached_tracks(&acct.id);
        self.reload_offline_cache();

        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let rt = self.rt.clone();
        let avatar_gens = self.avatar_mutation_gens.clone();
        let sync_av_gen = current_avatar_gen(&avatar_gens, &acct.id);
        let chart_gen = self.stats_chart_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let chart_period = self.stats_period.clone();
        let tz_offset = local_tz_offset_minutes();
        let tz_iana = local_iana_timezone();
        self.stats_chart_state = StatsChartState::Loading;
        rt.spawn(async move {
            let (
                prof_res,
                albums_res,
                tracks_res,
                fav_res,
                pl_res,
                hist_res,
                stats_res,
                chart_res,
                quota_res,
                vault_res,
            ) = tokio::join!(
                cli.get_me_profile(),
                cli.list_all_albums("all", "", ""),
                cli.list_all_tracks("all", "", "", ""),
                cli.list_favorites(),
                cli.list_playlists(),
                cli.list_history(200),
                cli.get_me_stats(10),
                cli.get_me_stats_for_period(5, &chart_period, tz_offset, tz_iana.as_deref()),
                cli.vault_quota(),
                cli.list_all_tracks("personal", "", "", ""),
            );

            let mut avatar_path = None;
            let mut avatar_cleared = false;
            match prof_res {
                Ok(ref user) => {
                    let _ = store.backfill_account_identity(
                        &acct.id,
                        user.id,
                        &user.username,
                        &user.tier,
                    );
                    if user.avatar_url.trim().is_empty() {
                        if let Ok(guard) = avatar_gens.lock() {
                            if guard.get(&acct.id).copied().unwrap_or(0) == sync_av_gen {
                                let _ = store.delete_account_avatar(&acct.id);
                                avatar_cleared = true;
                            }
                        }
                    } else {
                        let thumb_opt =
                            match cli.fetch_user_avatar_bytes(user.id, &user.avatar_url).await {
                                Ok(bytes) if !bytes.is_empty() => {
                                    Some(downscale_square_avatar(&bytes, 256))
                                }
                                _ => None,
                            };
                        if let Ok(guard) = avatar_gens.lock() {
                            if guard.get(&acct.id).copied().unwrap_or(0) == sync_av_gen {
                                if let Some(thumb) = thumb_opt {
                                    avatar_path = store
                                        .write_account_avatar(&acct.id, &thumb)
                                        .ok()
                                        .or_else(|| store.read_account_avatar(&acct.id));
                                } else {
                                    avatar_path = store.read_account_avatar(&acct.id);
                                }
                            }
                        }
                    }
                }
                Err(_) => {
                    if let Ok(guard) = avatar_gens.lock() {
                        if guard.get(&acct.id).copied().unwrap_or(0) == sync_av_gen {
                            avatar_path = store.read_account_avatar(&acct.id);
                        }
                    }
                }
            }

            let session_expired = prof_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || albums_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || tracks_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || fav_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || pl_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || hist_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || stats_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || chart_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || quota_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || vault_res.as_ref().err().is_some_and(|e| e.is_session_expired());

            let mut lib_tracks = tracks_res.map(|p| p.tracks).unwrap_or_default();
            store.apply_track_meta_overrides(&mut lib_tracks);
            let mut fav_tracks = fav_res.map(|p| p.tracks).unwrap_or_default();
            store.apply_track_meta_overrides(&mut fav_tracks);
            let mut v_tracks = vault_res.map(|p| p.tracks).unwrap_or_default();
            store.apply_track_meta_overrides(&mut v_tracks);

            let (stats, stats_fallback) = match stats_res {
                Ok(Some(s)) => (Some(s), false),
                Ok(None) => (None, true),
                Err(_) => (None, false),
            };
            let chart_state = match chart_res {
                Ok(Some(s)) if !s.series.is_empty() => StatsChartState::Ready(s),
                Ok(_) => StatsChartState::UnsupportedFallback,
                Err(e) => StatsChartState::Error(e.to_string()),
            };

            let restored_session = store.load_playback_session(&acct.id).ok().flatten();
            let accounts = store.list_accounts().unwrap_or_default();

            let _ = tx.send(BgEvent::AccountSynced {
                gen,
                account_id: acct.id.clone(),
                profile: prof_res.ok(),
                avatar_gen: sync_av_gen,
                avatar_path,
                avatar_cleared,
                albums: albums_res.map(|p| p.albums).unwrap_or_default(),
                library_tracks: lib_tracks,
                favorite_tracks: fav_tracks,
                playlists: pl_res.map(|p| p.playlists).unwrap_or_default(),
                history_items: hist_res.map(|p| p.history).unwrap_or_default(),
                stats,
                stats_fallback,
                chart_gen,
                chart_period,
                chart_state,
                vault_quota: quota_res.ok(),
                vault_tracks: v_tracks,
                restored_session,
                accounts: accounts.clone(),
                session_expired,
            });

            // Ambil avatar akun lain untuk Account Switcher popover
            let mut other_map: HashMap<String, (u64, Option<PathBuf>)> = HashMap::new();
            for oa in accounts
                .into_iter()
                .filter(|a| a.id != acct.id && !a.token.trim().is_empty())
            {
                let oa_av_gen = current_avatar_gen(&avatar_gens, &oa.id);
                if let Ok(oc) = BanksalClient::new(&oa.server_url, Some(oa.token.clone())) {
                    if let Ok(u) = oc.get_me_profile().await {
                        if u.avatar_url.trim().is_empty() {
                            if let Ok(guard) = avatar_gens.lock() {
                                let still_saved = store
                                    .list_accounts()
                                    .map(|v| v.iter().any(|a| a.id == oa.id))
                                    .unwrap_or(false);
                                if still_saved
                                    && guard.get(&oa.id).copied().unwrap_or(0) == oa_av_gen
                                {
                                    let _ = store.delete_account_avatar(&oa.id);
                                    other_map.insert(oa.id.clone(), (oa_av_gen, None));
                                }
                            }
                        } else if let Ok(bytes) =
                            oc.fetch_user_avatar_bytes(u.id, &u.avatar_url).await
                        {
                            if !bytes.is_empty() {
                                let thumb = downscale_square_avatar(&bytes, 192);
                                if let Ok(guard) = avatar_gens.lock() {
                                    let still_saved = store
                                        .list_accounts()
                                        .map(|v| v.iter().any(|a| a.id == oa.id))
                                        .unwrap_or(false);
                                    if still_saved
                                        && guard.get(&oa.id).copied().unwrap_or(0) == oa_av_gen
                                    {
                                        if let Ok(p) = store.write_account_avatar(&oa.id, &thumb) {
                                            other_map.insert(oa.id.clone(), (oa_av_gen, Some(p)));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !other_map.is_empty() {
                let _ = tx.send(BgEvent::AccountAvatarsLoaded {
                    gen,
                    avatars: other_map,
                });
            }
        });
    }

    pub fn refresh_current_account(&mut self) {
        if let Ok(Some(acct)) = self.store.active_account() {
            self.sync_account(acct);
            self.refresh_announcements_bg();
            self.show_toast(if self.is_english() {
                "Refreshing library…"
            } else {
                "Menyegarkan pustaka…"
            });
        }
    }

    pub fn refresh_current_view(&mut self) {
        if self.route == Route::Login {
            return;
        }
        let reload_album = if self.route == Route::AlbumDetail {
            self.detail_album.clone()
        } else {
            None
        };
        self.refresh_current_account();
        if let Some(album) = reload_album {
            self.open_album_detail(album);
        }
    }

    fn reset_playback_and_account_state(&mut self, cx: &mut Context<Self>) {
        // Simpan posisi akun lama sebelum antrean dibersihkan
        if !self.account_id.is_empty() && !self.queue.is_empty() {
            self.persist_playback_session();
        }
        // Invalidasi seluruh task async akun/pemutaran lama dan hentikan audio secara atomik
        {
            let _start_guard = self
                .playback_start_lock
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            self.account_gen.fetch_add(1, Ordering::SeqCst);
            self.playback_gen.fetch_add(1, Ordering::SeqCst);
            self.preload_seq.fetch_add(1, Ordering::SeqCst);
            self.last_ended_gen = None;
            self.preloaded_for_gen = None;
            self.audio.clear_next();
            self.audio.stop();
            self.audio.stop_and_release_sync();
        }

        // Batalkan semua unduhan, unggahan Vault, dan state billing akun lama
        self.billing_gen.fetch_add(1, Ordering::SeqCst);
        self.billing_poll_seq.fetch_add(1, Ordering::SeqCst);
        self.billing_loading = false;
        self.billing_submitting = false;
        self.billing_error.clear();
        self.billing_channels_error.clear();
        self.billing_channels.clear();
        self.billing_selected_channel.clear();
        self.billing_plans = banksal_core::BillingPlansResponse::default();
        self.billing_sub = None;
        self.billing_sub_error.clear();
        self.billing_orders.clear();
        self.billing_target = None;
        self.billing_payer_note_input.clear();
        self.billing_confirm_cancel = false;
        self.billing_order = None;
        self.billing_qr_cache = None;
        self.billing_last_poll_at = None;
        self.billing_email_input.clear();
        self.announcements.clear();
        self.announcement_unread = 0;
        self.announcements_open = false;
        self.announcements_loading = false;
        self.announcements_account_id.clear();
        self.cancel_all_downloads();
        self.download_jobs.clear();
        self.cancel_all_uploads_silent();
        self.vault_upload_path.clear();
        self.upload_selected_paths.clear();

        self.snap = self.audio.snapshot();
        self.pending_resume_pos_ms = None;
        self.offline_tracks.clear();
        self.cached_ids.clear();
        self.cache_count = 0;
        self.cache_bytes = 0;
        self.smooth_pos_ms = 0.0;
        self.smooth_watt = 0.0;
        self.smooth_bass_db = -60.0;
        self.smooth_peak_l_db = -96.0;
        self.smooth_peak_r_db = -96.0;
        self.smooth_rms_db = -96.0;
        self.smooth_peak_db = -96.0;
        self.last_media_track_id.clear();
        self.last_media_status = PlaybackStatus::Stopped;
        self.last_tray_track_id.clear();
        self.last_tray_playing = false;
        if let Some(ref mut media) = self.os_media {
            media.set_playback(PlaybackStatus::Stopped, 0);
        }

        // Bersihkan antrean, lirik, sleep timer, dan cache texture turntable akun sebelumnya
        self.queue.clear();
        self.queue_index = None;
        self.shuffle_order.clear();
        self.lyrics.clear();
        self.plain_lyrics.clear();
        self.lyrics_source.clear();
        self.lyric_offset_ms = 0;
        self.lyrics_last_active_idx = None;
        self.sleep_deadline = None;
        self.sleep_end_of_track = false;
        self.sleep_label.clear();
        self.turntable_src_hash.clear();
        self.turntable_src_bgra = None;
        self.turntable_last_rendered_angle = f32::NAN;
        if let Some(old) = self.turntable_rotated_img.take() {
            cx.drop_image(old, None);
        }

        // Bersihkan seluruh data katalog, statistik, dan Vault milik akun sebelumnya
        self.albums.clear();
        self.library_tracks.clear();
        self.hovered_album_key = None;
        self.album_hover_t.clear();
        self.detail_album = None;
        self.detail_tracks.clear();
        self.home_hires_tracks.clear();
        self.vault_tracks.clear();
        self.vault_selected.clear();
        self.vault_expanded.clear();
        self.vault_quota = VaultQuota::default();
        self.vault_quota_loaded = false;
        self.byo_guide_open = false;
        self.vault_upload_target_id.clear();
        self.vault_upload_target_touched = false;
        self.vault_section = "vault".to_string();
        self.vault_source_filter = "all".to_string();
        self.favorite_tracks.clear();
        self.favorite_ids.clear();
        self.history_items.clear();
        self.playlists.clear();
        self.browse_playlist_id.clear();
        self.browse_playlist_name.clear();
        self.browse_playlist_desc.clear();
        self.browse_playlist_tracks.clear();
        self.browse_playlist_loading = false;
        self.browse_playlist_error.clear();
        self.browse_playlist_req_gen = self.browse_playlist_req_gen.wrapping_add(1);
        self.selected_playlist_id.clear();
        self.selected_playlist_name.clear();
        self.playlist_tracks.clear();
        self.playlist_loading = false;
        self.playlist_error.clear();
        self.collections_refresh_gen = self.collections_refresh_gen.wrapping_add(1);
        self.collections_selected_positions.clear();
        self.collections_selected_favs.clear();
        self.collections_mutating = false;
        self.editing_playlist_id.clear();
        self.editing_playlist_name.clear();
        self.editing_playlist_note.clear();
        self.playlist_req_gen = self.playlist_req_gen.wrapping_add(1);
        self.profile = None;
        self.profile_username_input.clear();
        self.profile_username_password_input.clear();
        self.username_check_status.clear();
        self.username_check_reason.clear();
        self.username_check_gen.fetch_add(1, Ordering::SeqCst);
        self.username_busy = false;
        self.profile_display_input.clear();
        self.profile_bio_input.clear();
        self.profile_email_input.clear();
        self.profile_email_password_input.clear();
        self.profile_email_otp_input.clear();
        self.email_otp_busy = false;
        self.password_otp_input.clear();
        self.password_otp_sent_to.clear();
        self.password_code_busy = false;
        self.cancel_password_reset();
        self.profile_stats = None;
        self.stats_from_history_fallback = false;
        self.stats_capped = false;
        self.stats_chart_state = StatsChartState::Loading;
        self.stats_chart_selected_idx = None;
        self.stats_chart_gen.fetch_add(1, Ordering::SeqCst);
        self.top_song_tracks.clear();
        self.top_song_counts.clear();
        self.avatar_path = None;
        self.avatar_busy = false;
        self.user_can_download = true;
        self.clear_revealed_passwords();
    }

    pub fn is_owner(&self) -> bool {
        self.profile
            .as_ref()
            .map(|u| u.role.eq_ignore_ascii_case("owner"))
            .unwrap_or(false)
    }

    pub fn is_password_field(field: ActiveInput) -> bool {
        matches!(
            field,
            ActiveInput::LoginPassword
                | ActiveInput::LoginToken
                | ActiveInput::ProfileUsernamePassword
                | ActiveInput::ProfileEmailPassword
                | ActiveInput::PasswordCurrent
                | ActiveInput::PasswordNew
                | ActiveInput::PasswordConfirm
                | ActiveInput::ResetNewPassword
                | ActiveInput::ResetConfirmPassword
        )
    }

    pub fn is_input_masked(&self, field: ActiveInput) -> bool {
        Self::is_password_field(field) && !self.revealed_inputs.contains(&field)
    }

    pub fn clear_revealed_passwords(&mut self) {
        self.revealed_inputs.clear();
        self.revealed_until.clear();
    }

    pub fn prune_revealed_for_focus(&mut self, next: Option<ActiveInput>) {
        self.revealed_inputs.retain(|f| Some(*f) == next);
        self.revealed_until.retain(|f, _| Some(*f) == next);
    }

    pub fn toggle_input_reveal(&mut self, field: ActiveInput) {
        if self.revealed_inputs.remove(&field) {
            self.revealed_until.remove(&field);
        } else {
            self.active_input = Some(field);
            self.last_active_input = Some(field);
            self.prune_revealed_for_focus(Some(field));
            self.revealed_inputs.insert(field);
            self.revealed_until
                .insert(field, Instant::now() + Duration::from_secs(15));
        }
    }

    fn revoke_token_async(&self, server_url: &str, token: String) {
        let tok = token.trim().to_string();
        if server_url.trim().is_empty() || tok.is_empty() {
            return;
        }
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        if let Ok(cli) = BanksalClient::new(server_url, Some(tok)) {
            self.rt.spawn(async move {
                match tokio::time::timeout(Duration::from_secs(5), cli.logout()).await {
                    Ok(Ok(_)) => {}
                    _ => {
                        let _ = tx.send(BgEvent::Toast(
                            if en {
                                "Could not confirm token revocation on server."
                            } else {
                                "Pencabutan token belum terkonfirmasi di server."
                            }
                            .into(),
                        ));
                    }
                }
            });
        }
    }

    pub fn switch_account(&mut self, id: &str, cx: &mut Context<Self>) {
        self.close_overlays();
        self.expired_session_info = None;
        let stay_on_profile = self.route == Route::Profile;
        self.reset_playback_and_account_state(cx);

        if let Ok(Some(acct)) = self.store.switch_active_account(id) {
            self.avatar_path = self.account_avatar_paths.get(&acct.id).cloned();
            self.route = if stay_on_profile {
                Route::Profile
            } else {
                Route::Home
            };
            self.sync_account(acct);
            self.refresh_announcements(cx);
            self.show_toast(if self.is_english() {
                "Switching account…"
            } else {
                "Berpindah akun…"
            });
        }
    }

    /// Keluar dari sesi saat ini tanpa menghapus akun tersimpan, unduhan offline,
    /// progres putar, maupun avatar lokal (dipakai setelah reset kata sandi dari Profile).
    pub fn sign_out_preserving_data(&mut self, cx: &mut Context<Self>) {
        let acct_id = self.account_id.clone();
        if let Some(tok) = self.client.as_ref().and_then(|c| c.bearer_token()) {
            let server = self.server_url.clone();
            self.revoke_token_async(&server, tok);
        }
        self.reset_playback_and_account_state(cx);
        if !acct_id.is_empty() {
            let _ = self.store.clear_account_token(&acct_id);
        }
        self.accounts = self.store.list_accounts().unwrap_or_default();
        self.client = None;
        self.account_id.clear();
        self.route = Route::Login;
        self.login_is_add_account = false;
    }

    pub fn handle_session_expired(&mut self, account_id: &str, cx: &mut Context<Self>) {
        if self.account_id != account_id || account_id.is_empty() {
            return;
        }
        let en = self.is_english();
        let (exp_user, exp_server) = self
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| (a.username.clone(), a.server_url.clone()))
            .unwrap_or_else(|| (self.account_id.clone(), self.server_url.clone()));
        let msg = if en {
            "Password changed or session expired. Pick another saved account or sign in again."
        } else {
            "Kata sandi berubah atau sesi berakhir. Pilih akun tersimpan lain atau masuk kembali."
        }
        .to_string();
        self.remove_account_inner(account_id, true, cx);
        self.expired_session_info = Some((exp_user, exp_server, msg));
        self.login_is_add_account = false;
        self.login_error.clear();
        self.route = Route::Login;
    }

    pub fn retry_expired_login(&mut self) {
        if let Some((user, srv, _)) = self.expired_session_info.take() {
            if !srv.is_empty() {
                self.login_server_input = srv;
            }
            self.login_username_input = user;
            self.login_password_input.clear();
            self.login_token_input.clear();
            self.login_mode = "credentials".into();
            self.login_error.clear();
        }
    }

    pub fn dismiss_expired_to_other_login(&mut self) {
        self.expired_session_info = None;
        self.login_username_input.clear();
        self.login_password_input.clear();
        self.login_token_input.clear();
        self.login_error.clear();
    }

    pub fn set_crash_report_enabled(&mut self, enabled: bool) {
        let en = self.is_english();
        match crate::crash::set_enabled(enabled) {
            Ok(()) => self.crash_enabled = enabled,
            Err(e) => self.show_toast(if en {
                format!("Failed to update crash report setting: {e}")
            } else {
                format!("Gagal menyimpan setelan laporan crash: {e}")
            }),
        }
    }

    pub fn clear_crash_log(&mut self) {
        let en = self.is_english();
        match crate::crash::clear() {
            Ok(()) => self.crash_last_log = None,
            Err(e) => self.show_toast(if en {
                format!("Failed to clear crash log: {e}")
            } else {
                format!("Gagal menghapus log crash: {e}")
            }),
        }
    }

    pub fn remove_account(&mut self, id: &str, cx: &mut Context<Self>) {
        self.remove_account_inner(id, false, cx);
    }

    fn remove_account_inner(
        &mut self,
        id: &str,
        force_login_picker: bool,
        cx: &mut Context<Self>,
    ) {
        let was_active = self.account_id == id;
        if let Some(acct) = self.accounts.iter().find(|a| a.id == id).cloned() {
            self.revoke_token_async(&acct.server_url, acct.token);
        }
        if was_active {
            self.reset_playback_and_account_state(cx);
            let _ = self.store.clear_all_playback_state(id);
        }
        if let Ok(mut guard) = self.avatar_mutation_gens.lock() {
            let e = guard.entry(id.to_string()).or_insert(0);
            *e = e.wrapping_add(1);
            let _ = self.store.delete_account_avatar(id);
        } else {
            let _ = self.store.delete_account_avatar(id);
        }
        self.account_avatar_paths.remove(id);
        let _ = self.store.remove_account(id);
        self.accounts = self.store.list_accounts().unwrap_or_default();
        if was_active {
            if !force_login_picker {
                if let Some(next_acct) = self.accounts.first().cloned() {
                    self.switch_account(&next_acct.id, cx);
                    return;
                }
            }
            self.client = None;
            self.account_id.clear();
            self.route = Route::Login;
            self.login_is_add_account = false;
        }
    }

    pub fn open_add_account(&mut self) {
        self.close_overlays();
        self.expired_session_info = None;
        self.login_is_add_account = true;
        self.login_error.clear();
        self.login_username_input.clear();
        self.login_password_input.clear();
        self.login_token_input.clear();
        self.route = Route::Login;
    }

    pub fn submit_login(&mut self) {
        if self.login_busy {
            return;
        }
        let en = self.is_english();
        let server = self.login_server_input.trim().to_string();
        if server.is_empty() {
            self.login_error = if en {
                "Server address is required."
            } else {
                "Alamat server tidak boleh kosong."
            }
            .into();
            return;
        }
        let mode = self.login_mode.clone();
        let username = self.login_username_input.trim().to_string();
        let password = self.login_password_input.clone();
        let token_raw = self.login_token_input.trim().to_string();

        self.login_busy = true;
        self.login_error.clear();
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let rt = self.rt.clone();

        rt.spawn(async move {
            let res: Result<SavedAccount, String> = async {
                if mode == "token" {
                    if token_raw.is_empty() {
                        return Err(if en {
                            "API token (bks_pat_...) is required."
                        } else {
                            "Token API (bks_pat_...) wajib diisi."
                        }
                        .into());
                    }
                    let cli = BanksalClient::new(&server, Some(token_raw.clone()))
                        .map_err(|e| e.user_message(en))?;
                    let user = cli
                        .get_me_profile()
                        .await
                        .map_err(|e| e.user_message(en))?;
                    let acct = SavedAccount {
                        id: String::new(),
                        server_url: server.trim_end_matches('/').to_string(),
                        username: user.username.clone(),
                        server_user_id: user.id,
                        tier: normalize_tier(&user.tier),
                        token: token_raw.clone(),
                        token_hint: token_raw.chars().take(12).collect(),
                        active: true,
                    };
                    let acct = store
                        .reconcile_login_account(acct, true)
                        .map_err(|_| {
                            if en {
                                "Couldn't save your account locally."
                            } else {
                                "Gagal menyimpan akun di perangkat ini."
                            }
                            .to_string()
                        })?;
                    Ok(acct)
                } else {
                    if username.is_empty() || password.is_empty() {
                        return Err(if en {
                            "Username and password are required."
                        } else {
                            "Username dan kata sandi wajib diisi."
                        }
                        .into());
                    }
                    let cli = BanksalClient::new(&server, None)
                        .map_err(|e| e.user_message(en))?;
                    let (sess, minted) = cli
                        .login_and_mint_token(&username, &password, "BANKSAL Desktop")
                        .await
                        .map_err(|e| e.user_message(en))?;
                    let user = sess.user.ok_or_else(|| {
                        if en {
                            "Sign-in didn't return account details. Please try again."
                        } else {
                            "Login tidak mengembalikan data akun. Silakan coba lagi."
                        }
                        .to_string()
                    })?;
                    let tok = match minted.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
                        Some(t) => t,
                        None => {
                            let _ = cli.logout().await;
                            return Err(if en {
                                "Couldn't create a desktop session token. Please sign in with an API token (bks_pat_...)."
                            } else {
                                "Gagal membuat token sesi desktop. Gunakan Token API (bks_pat_...)."
                            }
                            .to_string());
                        }
                    };
                    let acct = SavedAccount {
                        id: String::new(),
                        server_url: server.trim_end_matches('/').to_string(),
                        username: user.username.clone(),
                        server_user_id: user.id,
                        tier: normalize_tier(&user.tier),
                        token: tok.clone(),
                        token_hint: tok.chars().take(12).collect(),
                        active: true,
                    };
                    let acct = store
                        .reconcile_login_account(acct, true)
                        .map_err(|_| {
                            if en {
                                "Couldn't save your account locally."
                            } else {
                                "Gagal menyimpan akun di perangkat ini."
                            }
                            .to_string()
                        })?;
                    Ok(acct)
                }
            }
            .await;

            match res {
                Ok(acct) => {
                    let _ = tx.send(BgEvent::LoginResult {
                        ok: true,
                        message: if en {
                            format!("Signed in as @{}", acct.username)
                        } else {
                            format!("Masuk sebagai @{}", acct.username)
                        },
                        account: Some(acct),
                    });
                }
                Err(msg) => {
                    let _ = tx.send(BgEvent::LoginResult {
                        ok: false,
                        message: msg,
                        account: None,
                    });
                }
            }
        });
    }

    // ─── Local Music Auto-Scan ───────────────────────────────────────────────────

    pub fn trigger_local_scan(&mut self, show_toast_on_done: bool) {
        let gen = self.local_scan_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.local_scanning = true;
        let folder = self.local_folder.clone();
        let min_secs = if self.settings.local_skip_short_enabled {
            self.settings.local_min_duration_secs
        } else {
            0
        };
        let skip_banksal = self.settings.local_skip_banksal_folder;
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let rt = self.rt.clone();

        rt.spawn_blocking(move || {
            let roots = if folder.trim().is_empty() || folder.trim() == "~/Music" {
                let mut d = default_auto_music_dirs();
                if d.is_empty() {
                    d = parse_custom_folders(&folder);
                }
                d
            } else {
                parse_custom_folders(&folder)
            };
            let tracks =
                scan_local_music_with_options(&roots, min_secs, skip_banksal, Some(&store));
            let albums = build_local_albums(&tracks);
            let count = tracks.len();
            let _ = tx.send(BgEvent::LocalScanDone {
                gen,
                tracks,
                albums,
            });
            if show_toast_on_done {
                let _ = tx.send(BgEvent::Toast(format!(
                    "Pemindaian selesai: {count} lagu lokal ditemukan."
                )));
            }
        });
    }

    // ─── Cover Thumbnails ────────────────────────────────────────────────────────

    pub fn request_cover(&mut self, hash: &str) -> Option<PathBuf> {
        let h = hash.trim();
        if h.is_empty() {
            return None;
        }
        if let Some(p) = self.cover_paths.get(h) {
            return Some(p.clone());
        }
        let thumb_key = format!("gpui_t256_{h}");
        if let Ok(Some(p)) = self.store.read_or_write_cover(&thumb_key, None) {
            self.cover_paths.insert(h.to_string(), p.clone());
            return Some(p);
        }
        if let Ok(Some(orig)) = self.store.read_or_write_cover(h, None) {
            if let Ok(bytes) = std::fs::read(&orig) {
                let thumb = downscale_thumbnail(&bytes, 256);
                if let Ok(Some(p)) = self.store.read_or_write_cover(&thumb_key, Some(&thumb)) {
                    self.cover_paths.insert(h.to_string(), p.clone());
                    return Some(p);
                }
            }
            self.cover_paths.insert(h.to_string(), orig.clone());
            return Some(orig);
        }
        if self.cover_inflight.contains(h) {
            return None;
        }
        let Some(cli) = self.client.clone() else {
            return None;
        };
        self.cover_inflight.insert(h.to_string());
        let hash_owned = h.to_string();
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            if let Ok(bytes) = cli.fetch_cover_bytes(&hash_owned).await {
                if !bytes.is_empty() {
                    let _ = store.read_or_write_cover(&hash_owned, Some(&bytes));
                    let thumb = downscale_thumbnail(&bytes, 256);
                    if let Ok(Some(p)) = store.read_or_write_cover(&thumb_key, Some(&thumb)) {
                        let _ = tx.send(BgEvent::CoverReady {
                            hash: hash_owned,
                            path: p,
                        });
                    }
                }
            }
        });
        None
    }

    // ─── Playback & Queue Engine ─────────────────────────────────────────────────

    pub fn play_queue(&mut self, tracks: Vec<PlayerTrack>, start_idx: usize) {
        if tracks.is_empty() {
            return;
        }
        let (deduped, mapped) = dedup_queue_with_target(tracks, start_idx);
        let target = mapped.min(deduped.len() - 1);
        self.queue = deduped;
        self.queue_index = Some(target);
        if self.shuffle_on {
            self.shuffle_order = build_shuffle_order(self.queue.len(), target);
        } else {
            self.shuffle_order.clear();
        }
        self.pending_resume_pos_ms = None;
        self.play_current_track(0);
    }

    pub fn play_queue_shuffled(&mut self, tracks: Vec<PlayerTrack>) {
        if tracks.is_empty() {
            return;
        }
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize ^ (d.as_secs() as usize))
            .unwrap_or(0);
        let start = seed % tracks.len();
        self.shuffle_on = true;
        self.play_queue(tracks, start);
    }

    pub fn enqueue_next(&mut self, track: PlayerTrack) {
        let _ = self.sync_gapless_transition();
        let en = self.is_english();
        if self.queue.is_empty() || self.queue_index.is_none() {
            self.play_queue(vec![track], 0);
            return;
        }
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        let title = track.title.clone();
        let mut cur = self.queue_index.unwrap_or(0);
        if self.queue.get(cur).map(|t| t.id == track.id).unwrap_or(false) {
            self.show_toast(if en {
                format!("Already playing: {title}")
            } else {
                format!("Sedang diputar: {title}")
            });
            return;
        }
        if let Some(existing) = self.queue.iter().position(|t| t.id == track.id) {
            self.queue.remove(existing);
            if existing < cur {
                cur = cur.saturating_sub(1);
                self.queue_index = Some(cur);
            }
            if self.shuffle_on && !self.shuffle_order.is_empty() {
                self.shuffle_order.retain(|&i| i != existing);
                for slot in &mut self.shuffle_order {
                    if *slot > existing {
                        *slot -= 1;
                    }
                }
            }
        }
        let insert_idx = (cur + 1).min(self.queue.len());
        self.queue.insert(insert_idx, track);
        if self.shuffle_on {
            if self.shuffle_order.len() + 1 == self.queue.len() {
                for slot in &mut self.shuffle_order {
                    if *slot >= insert_idx {
                        *slot += 1;
                    }
                }
                let cur_pos = self
                    .shuffle_order
                    .iter()
                    .position(|&i| i == cur)
                    .unwrap_or(0);
                self.shuffle_order
                    .insert((cur_pos + 1).min(self.shuffle_order.len()), insert_idx);
            } else {
                self.shuffle_order = build_shuffle_order(self.queue.len(), cur);
            }
        }
        self.refresh_gapless_preload(prev_upcoming);
        self.persist_playback_session();
        self.show_toast(if en {
            format!("Playing next: {title}")
        } else {
            format!("Diputar berikutnya: {title}")
        });
    }

    pub fn enqueue_end(&mut self, track: PlayerTrack) {
        let _ = self.sync_gapless_transition();
        let en = self.is_english();
        if self.queue.is_empty() || self.queue_index.is_none() {
            self.play_queue(vec![track], 0);
            return;
        }
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        let title = track.title.clone();
        if self.queue.iter().any(|t| t.id == track.id) {
            self.show_toast(if en {
                format!("Already in queue: {title}")
            } else {
                format!("Sudah ada di antrean: {title}")
            });
            return;
        }
        let new_idx = self.queue.len();
        self.queue.push(track);
        if self.shuffle_on {
            if self.shuffle_order.len() + 1 == self.queue.len() {
                self.shuffle_order.push(new_idx);
            } else {
                self.shuffle_order =
                    build_shuffle_order(self.queue.len(), self.queue_index.unwrap_or(0));
            }
        }
        self.refresh_gapless_preload(prev_upcoming);
        self.persist_playback_session();
        self.show_toast(if en {
            format!("Added to queue: {title}")
        } else {
            format!("Ditambahkan ke antrean: {title}")
        });
    }

    pub fn add_existing_track_to_playlist(
        &mut self,
        playlist_id: String,
        playlist_name: String,
        track_id: String,
    ) {
        let en = self.is_english();
        if track_id.starts_with("local::") {
            self.show_toast(if en {
                "Local tracks cannot be added to server playlists."
            } else {
                "Lagu lokal tidak dapat ditambahkan ke playlist server."
            });
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.add_track_to_playlist(&playlist_id, &track_id).await {
                Ok(_) => {
                    let msg = if en {
                        format!("Added to \"{playlist_name}\".")
                    } else {
                        format!("Ditambahkan ke \"{playlist_name}\".")
                    };
                    let _ = tx.send(BgEvent::VaultMutated(msg));
                }
                Err(e) => {
                    let msg = if en {
                        format!("Failed to add to playlist: {e}")
                    } else {
                        format!("Gagal menambahkan ke playlist: {e}")
                    };
                    let _ = tx.send(BgEvent::Toast(msg));
                }
            }
        });
    }

    pub fn play_current_track(&mut self, explicit_start_ms: u64) {
        let Some(track) = self.current_track().cloned() else {
            return;
        };
        self.pending_resume_pos_ms = None;
        let gen = self.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let _pseq = self.preload_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let agen = self.account_gen.load(Ordering::SeqCst);
        self.last_ended_gen = None;
        self.preloaded_for_gen = None;
        self.lyrics.clear();
        self.plain_lyrics.clear();
        self.lyrics_source.clear();
        self.lyric_offset_ms = self.store.get_lyric_offset_ms(&track.id).unwrap_or(0);
        self.smooth_pos_ms = explicit_start_ms as f64;
        self.audio.clear_next();
        self.audio.mark_loading();
        self.snap.status = PlaybackStatus::Loading;
        self.snap.position_ms = explicit_start_ms;
        self.snap.duration_ms = track.duration_ms.max(0) as u64;
        self.snap.buffer_fill_pct = 0;
        self.snap.stream_buffered_ahead_ms = 0;
        self.persist_playback_session();

        let pref = if self.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(self.settings.output_device.clone())
        };
        let exclusive = self.settings.exclusive_bit_perfect;
        let remember_pos = self.settings.remember_track_position;
        let auto_lyrics = self.settings.auto_lyrics_enabled;
        let account_id = self.account_id.clone();

        let start_pos_ms = if explicit_start_ms > 0 {
            explicit_start_ms
        } else if remember_pos && !account_id.is_empty() {
            self.store
                .get_track_progress(&account_id, &track.id)
                .ok()
                .flatten()
                .and_then(|p| {
                    let dur = track.duration_ms.max(0) as u64;
                    if p.position_ms >= 5_000 && (dur == 0 || p.position_ms + 10_000 < dur) {
                        Some(p.position_ms)
                    } else {
                        None
                    }
                })
                .unwrap_or(0)
        } else {
            0
        };

        let store = self.store.clone();
        let audio = self.audio.clone();
        let client = self.client.clone();
        let pgen = self.playback_gen.clone();
        let agen_ref = self.account_gen.clone();
        let start_lock = self.playback_start_lock.clone();
        let tx = self.bg_tx.clone();
        let trk_play = track.clone();
        let acct_id_play = account_id.clone();

        self.rt.spawn(async move {
            let input_res =
                resolve_audio_input(&trk_play, &store, &acct_id_play, client.as_ref()).await;
            if pgen.load(Ordering::SeqCst) != gen || agen_ref.load(Ordering::SeqCst) != agen {
                return;
            }
            match input_res {
                Ok(input) => {
                    let started = {
                        let _start_guard = start_lock.lock().unwrap_or_else(|e| e.into_inner());
                        if pgen.load(Ordering::SeqCst) == gen
                            && agen_ref.load(Ordering::SeqCst) == agen
                        {
                            audio.play_at(input, pref, exclusive, start_pos_ms);
                            true
                        } else {
                            false
                        }
                    };
                    if !started {
                        return;
                    }
                    if let Some(ref cli) = client {
                        if trk_play.scope != "local"
                            && pgen.load(Ordering::SeqCst) == gen
                            && agen_ref.load(Ordering::SeqCst) == agen
                        {
                            let _ = cli.record_history(&trk_play.id, 0).await;
                        }
                    }
                }
                Err((err, session_expired)) => {
                    if pgen.load(Ordering::SeqCst) == gen && agen_ref.load(Ordering::SeqCst) == agen
                    {
                        audio.stop();
                        if session_expired {
                            let _ = tx.send(BgEvent::SessionExpired {
                                gen: agen,
                                account_id: acct_id_play,
                            });
                        } else {
                            let _ = tx.send(BgEvent::PlaybackError(err));
                        }
                    }
                }
            }
        });

        self.spawn_lyrics_fetch(track, gen, auto_lyrics);
    }

    fn resolve_upcoming_track(&mut self) -> Option<PlayerTrack> {
        let cur = self.queue_index?;
        if self.queue.is_empty() {
            return None;
        }
        if self.repeat_mode == "one" {
            return self.queue.get(cur).cloned();
        }
        if self.shuffle_on && self.shuffle_order.len() != self.queue.len() {
            self.shuffle_order = build_shuffle_order(self.queue.len(), cur);
        }
        resolve_next_queue_index(
            self.queue.len(),
            cur,
            1,
            self.repeat_mode != "off",
            self.shuffle_on,
            &self.shuffle_order,
        )
        .and_then(|ni| self.queue.get(ni).cloned())
    }

    fn spawn_lyrics_fetch(&self, trk: PlayerTrack, gen: u64, auto_lyrics: bool) {
        let store = self.store.clone();
        let client = self.client.clone();
        let pgen = self.playback_gen.clone();
        let tx = self.bg_tx.clone();

        self.rt.spawn(async move {
            let mut found: Option<(Vec<LyricLine>, String, String)> = None;
            let trk_dur = trk.duration_ms;

            if let Ok(Some(cached)) = store.get_cached_lyrics(&trk.id) {
                if lyrics_duration_plausible(&cached.0, trk_dur)
                    && (!cached.0.is_empty() || !cached.1.trim().is_empty())
                {
                    found = Some(cached);
                }
            }

            if found.is_none() {
                if let Some(ref cli) = client {
                    if trk.scope != "local" {
                        if let Ok(res) = cli.track_lyrics(&trk.id).await {
                            let lines = clean_lyric_lines(res.lines);
                            let plain = clean_plain_lyrics(&res.text);
                            if lyrics_duration_plausible(&lines, trk_dur)
                                && (!lines.is_empty() || !plain.is_empty())
                            {
                                let _ = store.save_cached_lyrics(&trk.id, "Server", &lines, &plain);
                                found = Some((lines, plain, "Server".to_string()));
                            }
                        }
                    }
                }
            }

            let mut need_word_upgrade = false;
            if let Some((ref lines, ref plain, ref src)) = found {
                let is_manual = src.ends_with("(Manual)");
                need_word_upgrade = auto_lyrics && !is_manual && !has_word_timing(lines);
                if pgen.load(Ordering::SeqCst) == gen {
                    let _ = tx.send(BgEvent::LyricsLoaded {
                        gen,
                        lines: lines.clone(),
                        plain: plain.clone(),
                        source: src.clone(),
                    });
                }
            }

            if (found.is_none() && auto_lyrics) || need_word_upgrade {
                let online_opt = if need_word_upgrade {
                    fetch_word_synced_lyrics(&trk.title, &trk.artist, &trk.album, trk.duration_ms)
                        .await
                } else {
                    fetch_online_lyrics(&trk.title, &trk.artist, &trk.album, trk.duration_ms).await
                };
                if let Some(online) = online_opt {
                    let lines = clean_lyric_lines(online.lines);
                    let plain = clean_plain_lyrics(&online.text);
                    let upgrade_valid = if let Some((ref existing, _, _)) = found {
                        has_word_timing(&lines)
                            && (existing.is_empty() || lyrics_text_compatible(existing, &lines))
                    } else {
                        true
                    };
                    if upgrade_valid && (!lines.is_empty() || !plain.is_empty()) {
                        let src = if online.source.is_empty() {
                            "Online".to_string()
                        } else {
                            online.source
                        };
                        let _ = store.save_cached_lyrics(&trk.id, &src, &lines, &plain);
                        if pgen.load(Ordering::SeqCst) == gen {
                            let _ = tx.send(BgEvent::LyricsLoaded {
                                gen,
                                lines,
                                plain,
                                source: src,
                            });
                        }
                    }
                }
            }
        });
    }

    pub fn switch_lyrics_provider(&mut self, provider: &str) {
        let Some(trk) = self.current_track().cloned() else {
            return;
        };
        let gen = self.playback_gen.load(Ordering::SeqCst);
        let prov = provider.to_string();
        let store = self.store.clone();
        let client = self.client.clone();
        let pgen = self.playback_gen.clone();
        let tx = self.bg_tx.clone();
        self.lyrics_popup_open = false;
        self.show_toast(format!("Memuat lirik dari {prov}…"));

        self.rt.spawn(async move {
            let fetched = if prov.eq_ignore_ascii_case("server") {
                if let Some(ref cli) = client {
                    cli.track_lyrics(&trk.id).await.ok().map(|r| {
                        (
                            clean_lyric_lines(r.lines),
                            clean_plain_lyrics(&r.text),
                            "Server".to_string(),
                        )
                    })
                } else {
                    None
                }
            } else {
                fetch_lyrics_from_provider(
                    &prov,
                    &trk.title,
                    &trk.artist,
                    &trk.album,
                    trk.duration_ms,
                )
                .await
                .map(|r| {
                    (
                        clean_lyric_lines(r.lines),
                        clean_plain_lyrics(&r.text),
                        if r.source.is_empty() {
                            prov.clone()
                        } else {
                            r.source
                        },
                    )
                })
            };

            if let Some((lines, plain, src)) = fetched {
                if !lines.is_empty() || !plain.is_empty() {
                    let tagged = if !prov.eq_ignore_ascii_case("auto") && !src.ends_with("(Manual)")
                    {
                        format!("{src} (Manual)")
                    } else {
                        src
                    };
                    let _ = store.save_cached_lyrics(&trk.id, &tagged, &lines, &plain);
                    if pgen.load(Ordering::SeqCst) == gen {
                        let _ = tx.send(BgEvent::LyricsLoaded {
                            gen,
                            lines,
                            plain,
                            source: tagged,
                        });
                    }
                    return;
                }
            }
            let _ = tx.send(BgEvent::Toast(format!(
                "Lirik tidak ditemukan pada sumber {prov}."
            )));
        });
    }

    pub fn adjust_lyric_offset(&mut self, delta_ms: i64) {
        let Some(trk) = self.current_track().cloned() else {
            return;
        };
        let next = (self.lyric_offset_ms + delta_ms).clamp(-15_000, 15_000);
        self.lyric_offset_ms = self
            .store
            .set_lyric_offset_ms(&trk.id, next)
            .unwrap_or(next);
    }

    pub fn reset_lyric_offset(&mut self) {
        let Some(trk) = self.current_track().cloned() else {
            return;
        };
        self.lyric_offset_ms = self.store.set_lyric_offset_ms(&trk.id, 0).unwrap_or(0);
    }

    pub fn ensure_playing(&mut self) {
        match self.snap.status {
            PlaybackStatus::Playing | PlaybackStatus::Loading => {}
            PlaybackStatus::Paused => {
                self.audio.resume();
                self.snap = self.audio.snapshot();
            }
            _ => {
                let resume_ms = self.pending_resume_pos_ms.take().unwrap_or(0);
                if self.current_track().is_some() {
                    self.play_current_track(resume_ms);
                } else if !self.queue.is_empty() {
                    self.queue_index = Some(0);
                    self.play_current_track(resume_ms);
                }
                self.snap = self.audio.snapshot();
            }
        }
    }

    pub fn toggle_play(&mut self) {
        match self.snap.status {
            PlaybackStatus::Playing => {
                self.audio.pause();
                self.persist_playback_session();
            }
            PlaybackStatus::Loading => {
                self.playback_gen.fetch_add(1, Ordering::SeqCst);
                self.audio.stop();
                self.persist_playback_session();
            }
            PlaybackStatus::Paused => {
                self.audio.resume();
            }
            _ => {
                let resume_ms = self.pending_resume_pos_ms.take().unwrap_or(0);
                if self.current_track().is_some() {
                    self.play_current_track(resume_ms);
                } else if !self.queue.is_empty() {
                    self.queue_index = Some(0);
                    self.play_current_track(resume_ms);
                }
            }
        }
        self.snap = self.audio.snapshot();
    }

    pub fn step_track(&mut self, delta: isize) {
        if self.queue.is_empty() {
            return;
        }
        self.pending_resume_pos_ms = None;
        let cur = self.queue_index.unwrap_or(0);
        if self.shuffle_on && self.shuffle_order.len() != self.queue.len() {
            self.shuffle_order = build_shuffle_order(self.queue.len(), cur);
        }
        if let Some(ni) = resolve_next_queue_index(
            self.queue.len(),
            cur,
            delta,
            self.repeat_mode != "off",
            self.shuffle_on,
            &self.shuffle_order,
        ) {
            self.queue_index = Some(ni);
            self.play_current_track(0);
        } else {
            self.audio.stop();
            self.snap = self.audio.snapshot();
        }
    }

    pub fn seek_ratio(&mut self, ratio: f64) {
        let dur = self.effective_duration_ms();
        if dur == 0 {
            return;
        }
        let target = ((dur as f64) * ratio.clamp(0.0, 1.0)).round() as u64;
        self.audio.seek_ms(target);
        self.smooth_pos_ms = target as f64;
    }

    pub fn seek_ms(&mut self, ms: u64) {
        self.audio.seek_ms(ms);
        self.smooth_pos_ms = ms as f64;
    }

    pub fn effective_duration_ms(&self) -> u64 {
        if self.snap.duration_ms > 0 {
            self.snap.duration_ms
        } else {
            self.current_track()
                .map(|t| t.duration_ms.max(0) as u64)
                .unwrap_or(0)
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        let clamped = v.clamp(0.0, 1.0);
        self.settings.volume = clamped;
        if clamped > 0.0 && self.settings.muted {
            self.settings.muted = false;
            self.audio.set_muted(false);
        }
        self.audio.set_volume(clamped);
        self.save_settings();
    }

    pub fn toggle_mute(&mut self) {
        self.settings.muted = !self.settings.muted;
        self.audio.set_muted(self.settings.muted);
        self.save_settings();
    }

    pub fn toggle_shuffle(&mut self) {
        let _ = self.sync_gapless_transition();
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        self.shuffle_on = !self.shuffle_on;
        if self.shuffle_on && !self.queue.is_empty() {
            let cur = self.queue_index.unwrap_or(0);
            self.shuffle_order = build_shuffle_order(self.queue.len(), cur);
        } else {
            self.shuffle_order.clear();
        }
        self.refresh_gapless_preload(prev_upcoming);
        self.persist_playback_session();
    }

    pub fn cycle_repeat_mode(&mut self) {
        let _ = self.sync_gapless_transition();
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        self.repeat_mode = match self.repeat_mode.as_str() {
            "off" => "all".to_string(),
            "all" => "one".to_string(),
            _ => "off".to_string(),
        };
        self.refresh_gapless_preload(prev_upcoming);
        self.persist_playback_session();
    }

    fn invalidate_gapless_preload(&mut self) {
        let _start_guard = self
            .playback_start_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        self.preload_seq.fetch_add(1, Ordering::SeqCst);
        self.preloaded_for_gen = None;
        self.audio.clear_next();
    }

    fn maybe_trigger_gapless_preload(&mut self) {
        if !self.settings.gapless_playback || self.sleep_end_of_track || self.current_track().is_none()
        {
            return;
        }
        if self.snap.status != PlaybackStatus::Playing {
            return;
        }
        let cur_gen = self.playback_gen.load(Ordering::SeqCst);
        if self.preloaded_for_gen == Some(cur_gen) {
            return;
        }
        let dur = self.effective_duration_ms();
        if should_trigger_gapless_preload(dur, self.snap.position_ms) {
            self.preloaded_for_gen = Some(cur_gen);
            self.spawn_gapless_preload(cur_gen);
        }
    }

    fn sync_gapless_transition(&mut self) -> bool {
        let g_count = self.audio.gapless_transitions();
        if g_count <= self.last_gapless_transitions {
            return false;
        }
        self.last_gapless_transitions = g_count;
        let switched = if self.repeat_mode == "one" {
            true
        } else if let Some(cur) = self.queue_index {
            if let Some(ni) = resolve_next_queue_index(
                self.queue.len(),
                cur,
                1,
                self.repeat_mode != "off",
                self.shuffle_on,
                &self.shuffle_order,
            ) {
                self.queue_index = Some(ni);
                true
            } else {
                false
            }
        } else {
            false
        };
        if switched {
            let new_gen = self.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
            self.last_ended_gen = None;
            self.preloaded_for_gen = None;
            self.lyrics.clear();
            self.plain_lyrics.clear();
            self.lyrics_source.clear();
            self.smooth_pos_ms = 0.0;
            if let Some(new_trk) = self.current_track().cloned() {
                self.lyric_offset_ms = self.store.get_lyric_offset_ms(&new_trk.id).unwrap_or(0);
                self.persist_playback_session();
                self.spawn_lyrics_fetch(new_trk, new_gen, self.settings.auto_lyrics_enabled);
            }
        }
        true
    }

    fn spawn_gapless_preload(&mut self, gen: u64) {
        let pseq = self.preload_seq.fetch_add(1, Ordering::SeqCst) + 1;
        if !self.settings.gapless_playback || self.sleep_end_of_track || self.current_track().is_none()
        {
            return;
        }
        if let Some(next_trk) = self.resolve_upcoming_track() {
            let store = self.store.clone();
            let audio = self.audio.clone();
            let client = self.client.clone();
            let pgen = self.playback_gen.clone();
            let pseq_ref = self.preload_seq.clone();
            let agen = self.account_gen.load(Ordering::SeqCst);
            let agen_ref = self.account_gen.clone();
            let start_lock = self.playback_start_lock.clone();
            let acct_id = self.account_id.clone();
            self.rt.spawn(async move {
                if let Ok(ni) =
                    resolve_audio_input(&next_trk, &store, &acct_id, client.as_ref()).await
                {
                    let _start_guard = start_lock.lock().unwrap_or_else(|e| e.into_inner());
                    if pgen.load(Ordering::SeqCst) == gen
                        && agen_ref.load(Ordering::SeqCst) == agen
                        && pseq_ref.load(Ordering::SeqCst) == pseq
                    {
                        audio.preload_next(ni);
                    }
                }
            });
        }
    }

    fn refresh_gapless_preload(&mut self, prev_upcoming: Option<String>) {
        if !self.settings.gapless_playback
            || self.sleep_end_of_track
            || self.current_track().is_none()
        {
            self.invalidate_gapless_preload();
            return;
        }
        let next_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        if prev_upcoming == next_upcoming {
            return;
        }
        self.invalidate_gapless_preload();
        self.maybe_trigger_gapless_preload();
    }

    pub fn queue_move(&mut self, from: usize, to: usize) {
        let _ = self.sync_gapless_transition();
        if from >= self.queue.len() || to >= self.queue.len() || from == to {
            return;
        }
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        let item = self.queue.remove(from);
        self.queue.insert(to, item);
        let remap = |idx: usize| -> usize {
            if idx == from {
                to
            } else if from < idx && idx <= to {
                idx - 1
            } else if to <= idx && idx < from {
                idx + 1
            } else {
                idx
            }
        };
        if let Some(cur) = self.queue_index {
            self.queue_index = Some(remap(cur));
        }
        if self.shuffle_on && !self.shuffle_order.is_empty() {
            for slot in &mut self.shuffle_order {
                *slot = remap(*slot);
            }
        }
        self.refresh_gapless_preload(prev_upcoming);
        self.persist_playback_session();
    }

    pub fn queue_remove(&mut self, idx: usize) {
        let _ = self.sync_gapless_transition();
        if idx >= self.queue.len() {
            return;
        }
        let prev_upcoming = self.resolve_upcoming_track().map(|t| t.id);
        let was_current = self.queue_index == Some(idx);
        self.queue.remove(idx);
        if self.shuffle_on && !self.shuffle_order.is_empty() {
            self.shuffle_order.retain(|&i| i != idx);
            for slot in &mut self.shuffle_order {
                if *slot > idx {
                    *slot -= 1;
                }
            }
        }
        if self.queue.is_empty() {
            self.queue_index = None;
            self.invalidate_gapless_preload();
            self.audio.stop();
        } else if let Some(cur) = self.queue_index {
            if was_current {
                let next = idx.min(self.queue.len() - 1);
                self.queue_index = Some(next);
                self.play_current_track(0);
            } else {
                if idx < cur {
                    self.queue_index = Some(cur - 1);
                }
                self.refresh_gapless_preload(prev_upcoming);
            }
        }
        self.persist_playback_session();
    }

    pub fn queue_clear_upcoming(&mut self) {
        let _ = self.sync_gapless_transition();
        if let Some(cur) = self.queue_index {
            if cur < self.queue.len() {
                let keep = self.queue[cur].clone();
                self.queue = vec![keep];
                self.queue_index = Some(0);
                self.shuffle_order.clear();
                self.invalidate_gapless_preload();
                self.persist_playback_session();
            }
        }
    }

    // ─── Album Detail, Favorites, Playlists ──────────────────────────────────────

    pub fn play_album_direct(&mut self, album: AlbumSummary) {
        if self.is_current_album(&album.album, &album.artist) {
            self.toggle_play();
            return;
        }
        let mut tracks: Vec<PlayerTrack> = if album.scope == "local" {
            self.local_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect()
        } else if self.route == Route::Browse && self.browse_scope == "personal" {
            self.vault_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect()
        } else if self.route == Route::Browse && self.browse_scope == "global" {
            self.library_tracks
                .iter()
                .filter(|t| {
                    (t.scope == "global" || t.scope.is_empty() || t.is_public_vault())
                        && track_matches_album(t, &album)
                })
                .cloned()
                .collect()
        } else {
            let mut list: Vec<PlayerTrack> = self
                .library_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect();
            if list.is_empty() && album.scope == "personal" {
                list = self
                    .vault_tracks
                    .iter()
                    .filter(|t| track_matches_album(t, &album))
                    .cloned()
                    .collect();
            }
            list
        };
        tracks.sort_by(|a, b| {
            a.disc_no
                .cmp(&b.disc_no)
                .then_with(|| a.track_no.cmp(&b.track_no))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        if !tracks.is_empty() {
            self.play_queue(tracks, 0);
        } else {
            self.open_album_detail(album);
        }
    }

    pub fn open_album_detail(&mut self, album: AlbumSummary) {
        // Rekam halaman asal hanya saat membuka album baru (dan jangan pernah kembali ke Main Player!)
        if self.route != Route::AlbumDetail {
            self.album_return_route = match self.route {
                Route::Player | Route::Login => Route::Browse,
                other => other,
            };
        }
        self.detail_album = Some(album.clone());
        self.detail_tracks.clear();
        self.navigate(Route::AlbumDetail);

        if album.scope == "local" {
            let mut trks: Vec<PlayerTrack> = self
                .local_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect();
            trks.sort_by(|a, b| {
                a.disc_no
                    .cmp(&b.disc_no)
                    .then_with(|| a.track_no.cmp(&b.track_no))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            });
            self.detail_tracks = trks;
            self.detail_loading = false;
            return;
        }

        // Gunakan scope tampilan pengguna (bukan album.scope!) agar album Vault Publik milik akun lain
        // tetap dapat diambil lewat scope=all/global dan tidak terfilter oleh scope=personal pemilik aktif.
        let scope_arg: String = if self.album_return_route == Route::Browse {
            match self.browse_scope.as_str() {
                "global" => "global".to_string(),
                "personal" => "personal".to_string(),
                _ => "all".to_string(),
            }
        } else {
            "all".to_string()
        };

        // Tampilkan hasil lokal segera dari daftar track tersinkron, lalu segarkan dari server
        let mut quick: Vec<PlayerTrack> = match scope_arg.as_str() {
            "personal" => self
                .vault_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect(),
            "global" => self
                .library_tracks
                .iter()
                .filter(|t| {
                    (t.scope == "global" || t.scope.is_empty() || t.is_public_vault())
                        && track_matches_album(t, &album)
                })
                .cloned()
                .collect(),
            _ => self
                .library_tracks
                .iter()
                .filter(|t| track_matches_album(t, &album))
                .cloned()
                .collect(),
        };
        quick.sort_by(|a, b| {
            a.disc_no
                .cmp(&b.disc_no)
                .then_with(|| a.track_no.cmp(&b.track_no))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        if !quick.is_empty() {
            self.detail_tracks = quick;
        }

        let Some(cli) = self.client.clone() else {
            return;
        };
        self.detail_loading = self.detail_tracks.is_empty();
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        let artist = album.artist.clone();
        let title = album.album.clone();
        self.rt.spawn(async move {
            if let Ok(resp) = cli.album_detail(&artist, &title, &scope_arg).await {
                if agen_ref.load(Ordering::SeqCst) != gen {
                    return;
                }
                let mut trks = resp.tracks;
                trks.sort_by(|a, b| {
                    a.disc_no
                        .cmp(&b.disc_no)
                        .then_with(|| a.track_no.cmp(&b.track_no))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
                store.apply_track_meta_overrides(&mut trks);
                let _ = tx.send(BgEvent::AlbumDetailLoaded {
                    gen,
                    artist,
                    album: title,
                    tracks: trks,
                });
            }
        });
    }

    pub fn toggle_favorite(&mut self, track: PlayerTrack) {
        if track.scope == "local" {
            self.show_toast("Lagu lokal tidak dapat difavoritkan ke server.");
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let next_active = !self.favorite_ids.contains(&track.id);
        if next_active {
            self.favorite_ids.insert(track.id.clone());
            if !self.favorite_tracks.iter().any(|t| t.id == track.id) {
                self.favorite_tracks.insert(0, track.clone());
            }
        } else {
            self.favorite_ids.remove(&track.id);
            self.favorite_tracks.retain(|t| t.id != track.id);
        }
        self.collections_refresh_gen = self.collections_refresh_gen.wrapping_add(1);
        let tx = self.bg_tx.clone();
        let tid = track.id.clone();
        self.rt.spawn(async move {
            if let Err(e) = cli.set_favorite(&tid, next_active).await {
                let _ = tx.send(BgEvent::Toast(format!("Gagal mengubah favorit: {e}")));
            }
        });
    }

    pub fn refresh_collections(&mut self) {
        if self.collections_mutating {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.collections_refresh_gen = self.collections_refresh_gen.wrapping_add(1);
        let req_gen = self.collections_refresh_gen;
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            let (pl_res, fav_res) = tokio::join!(cli.list_playlists(), cli.list_favorites());
            if agen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            if let (Ok(pls), Ok(favs)) = (pl_res, fav_res) {
                let _ = tx.send(BgEvent::CollectionsRefreshed {
                    gen,
                    req_gen,
                    playlists: pls.playlists,
                    favorites: favs.tracks,
                });
            }
        });
    }

    pub fn open_browse_playlist(&mut self, pl: PlaylistSummary) {
        self.browse_playlist_req_gen = self.browse_playlist_req_gen.wrapping_add(1);
        let req_gen = self.browse_playlist_req_gen;
        let id = pl.id.clone();
        let name = pl.name.clone();
        let desc = pl.description.clone();
        self.browse_playlist_id = id.clone();
        self.browse_playlist_name = name.clone();
        self.browse_playlist_desc = desc.clone();
        self.browse_playlist_tracks.clear();
        self.browse_playlist_loading = true;
        self.browse_playlist_error.clear();
        self.browse_page = 0;
        let Some(cli) = self.client.clone() else {
            self.browse_playlist_loading = false;
            return;
        };
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            match cli.get_playlist(&id).await {
                Ok(detail) => {
                    if agen_ref.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let _ = tx.send(BgEvent::BrowsePlaylistDetailLoaded {
                        gen,
                        req_gen,
                        id,
                        name: detail.playlist.name,
                        description: detail.playlist.description,
                        tracks: detail.tracks,
                        error: None,
                    });
                }
                Err(e) => {
                    if agen_ref.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let msg = if en {
                        format!("Failed to load playlist tracks: {e}")
                    } else {
                        format!("Gagal memuat daftar lagu playlist: {e}")
                    };
                    let _ = tx.send(BgEvent::BrowsePlaylistDetailLoaded {
                        gen,
                        req_gen,
                        id,
                        name,
                        description: desc,
                        tracks: Vec::new(),
                        error: Some(msg),
                    });
                }
            }
        });
    }

    pub fn close_browse_playlist(&mut self) {
        self.browse_playlist_req_gen = self.browse_playlist_req_gen.wrapping_add(1);
        self.browse_playlist_id.clear();
        self.browse_playlist_name.clear();
        self.browse_playlist_desc.clear();
        self.browse_playlist_tracks.clear();
        self.browse_playlist_loading = false;
        self.browse_playlist_error.clear();
        self.browse_page = 0;
    }

    pub fn open_playlist(&mut self, id: String, name: String) {
        self.playlist_req_gen = self.playlist_req_gen.wrapping_add(1);
        let req_gen = self.playlist_req_gen;
        self.selected_playlist_id = id.clone();
        self.selected_playlist_name = name.clone();
        self.playlist_tracks.clear();
        self.playlist_loading = true;
        self.playlist_error.clear();
        self.collections_selected_positions.clear();
        let Some(cli) = self.client.clone() else {
            self.playlist_loading = false;
            return;
        };
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            let (tracks, error) = match cli.get_playlist(&id).await {
                Ok(detail) => (detail.tracks, None),
                Err(e) => (
                    Vec::new(),
                    Some(if en {
                        format!("Failed to load playlist tracks: {e}")
                    } else {
                        format!("Gagal memuat daftar lagu playlist: {e}")
                    }),
                ),
            };
            if agen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            let _ = tx.send(BgEvent::PlaylistDetailLoaded {
                gen,
                req_gen,
                id,
                name,
                tracks,
                error,
            });
        });
    }

    pub fn select_playlist_for_manage(&mut self, pl: PlaylistSummary) {
        if self.selected_playlist_id == pl.id {
            self.deselect_playlist_manage();
            return;
        }
        self.editing_playlist_id = pl.id.clone();
        self.editing_playlist_name = pl.name.clone();
        self.editing_playlist_note = pl.description.clone();
        if matches!(
            self.active_input,
            Some(
                ActiveInput::NewPlaylistName
                    | ActiveInput::NewPlaylistNote
                    | ActiveInput::PlaylistEditName
                    | ActiveInput::PlaylistEditNote
            )
        ) {
            self.active_input = None;
        }
        self.open_playlist(pl.id, pl.name);
    }

    pub fn deselect_playlist_manage(&mut self) {
        self.playlist_req_gen = self.playlist_req_gen.wrapping_add(1);
        self.selected_playlist_id.clear();
        self.selected_playlist_name.clear();
        self.playlist_tracks.clear();
        self.playlist_loading = false;
        self.playlist_error.clear();
        self.collections_selected_positions.clear();
        self.cancel_edit_playlist();
    }

    pub fn remove_selected_playlist_tracks(&mut self) {
        if self.collections_mutating
            || self.selected_playlist_id.is_empty()
            || self.collections_selected_positions.is_empty()
        {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let pid = self.selected_playlist_id.clone();
        // Resolve each displayed index to the server's persisted playlist_position (fallback to index on older servers).
        let mut positions: Vec<usize> = self
            .collections_selected_positions
            .iter()
            .copied()
            .filter_map(|idx| {
                self.playlist_tracks
                    .get(idx)
                    .map(|t| t.playlist_position.unwrap_or(idx))
            })
            .collect();
        if positions.is_empty() {
            self.collections_selected_positions.clear();
            return;
        }
        // Delete from highest persisted position to lowest so server position compaction does not shift earlier indices.
        positions.sort_unstable_by(|a, b| b.cmp(a));
        positions.dedup();
        self.collections_mutating = true;
        self.collections_refresh_gen = self.collections_refresh_gen.wrapping_add(1);
        self.collections_selected_positions.clear();
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            let mut removed_count = 0usize;
            let mut failed_count = 0usize;
            for pos in positions {
                if agen_ref.load(Ordering::SeqCst) != gen {
                    return;
                }
                match cli.remove_track_from_playlist(&pid, pos).await {
                    Ok(()) => removed_count += 1,
                    Err(_) => failed_count += 1,
                }
            }
            if agen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            let _ = tx.send(BgEvent::CollectionsTracksRemoved {
                gen,
                playlist_id: Some(pid),
                removed_count,
                failed_count,
            });
        });
    }

    pub fn remove_selected_favorites(&mut self, visible_ids: Vec<String>) {
        if self.collections_mutating || visible_ids.is_empty() {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let id_set: HashSet<String> = visible_ids.iter().cloned().collect();
        self.collections_mutating = true;
        self.collections_refresh_gen = self.collections_refresh_gen.wrapping_add(1);
        self.collections_selected_favs.retain(|id| !id_set.contains(id));
        self.favorite_ids.retain(|id| !id_set.contains(id));
        self.favorite_tracks.retain(|t| !id_set.contains(&t.id));
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            let mut removed_count = 0usize;
            let mut failed_count = 0usize;
            for tid in visible_ids {
                if agen_ref.load(Ordering::SeqCst) != gen {
                    return;
                }
                match cli.set_favorite(&tid, false).await {
                    Ok(()) => removed_count += 1,
                    Err(_) => failed_count += 1,
                }
            }
            if agen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            let _ = tx.send(BgEvent::CollectionsTracksRemoved {
                gen,
                playlist_id: None,
                removed_count,
                failed_count,
            });
        });
    }

    pub fn create_playlist(&mut self, name: String, tracks: Vec<String>) {
        self.create_playlist_with_desc(name, String::new(), tracks);
    }

    pub fn create_playlist_with_desc(
        &mut self,
        name: String,
        description: String,
        tracks: Vec<String>,
    ) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let desc = description.trim().to_string();
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.create_playlist(&trimmed, &desc).await {
                Ok(created) => {
                    for tid in tracks {
                        if !tid.starts_with("local::") {
                            let _ = cli.add_track_to_playlist(&created.id, &tid).await;
                        }
                    }
                    let msg = if en {
                        format!("Playlist \"{trimmed}\" created.")
                    } else {
                        format!("Playlist \"{trimmed}\" dibuat.")
                    };
                    let _ = tx.send(BgEvent::VaultMutated(msg));
                }
                Err(e) => {
                    let msg = if en {
                        format!("Failed to create playlist: {e}")
                    } else {
                        format!("Gagal membuat playlist: {e}")
                    };
                    let _ = tx.send(BgEvent::Toast(msg));
                }
            }
        });
    }

    pub fn start_edit_playlist(&mut self, pl: PlaylistSummary) {
        self.editing_playlist_id = pl.id;
        self.editing_playlist_name = pl.name;
        self.editing_playlist_note = pl.description;
        self.active_input = Some(ActiveInput::PlaylistEditName);
    }

    pub fn cancel_edit_playlist(&mut self) {
        self.editing_playlist_id.clear();
        self.editing_playlist_name.clear();
        self.editing_playlist_note.clear();
        if matches!(
            self.active_input,
            Some(ActiveInput::PlaylistEditName | ActiveInput::PlaylistEditNote)
        ) {
            self.active_input = None;
        }
    }

    pub fn save_edit_playlist(&mut self) {
        let id = self.editing_playlist_id.clone();
        let name = self.editing_playlist_name.trim().to_string();
        let desc = self.editing_playlist_note.trim().to_string();
        if id.is_empty() || name.is_empty() {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            match cli.update_playlist(&id, &name, &desc).await {
                Ok(playlist) => {
                    if agen_ref.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let _ = tx.send(BgEvent::PlaylistUpdated { gen, playlist });
                }
                Err(e) => {
                    let msg = if en {
                        format!("Failed to update playlist: {e}")
                    } else {
                        format!("Gagal memperbarui playlist: {e}")
                    };
                    let _ = tx.send(BgEvent::Toast(msg));
                }
            }
        });
    }

    pub fn delete_playlist(&mut self, id: String) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.playlists.retain(|p| p.id != id);
        if self.editing_playlist_id == id {
            self.cancel_edit_playlist();
        }
        if self.selected_playlist_id == id {
            self.playlist_req_gen = self.playlist_req_gen.wrapping_add(1);
            self.selected_playlist_id.clear();
            self.selected_playlist_name.clear();
            self.playlist_tracks.clear();
            self.playlist_loading = false;
            self.collections_selected_positions.clear();
        }
        if self.browse_playlist_id == id {
            self.close_browse_playlist();
        }
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = cli.delete_playlist(&id).await {
                let msg = if en {
                    format!("Failed to delete playlist: {e}")
                } else {
                    format!("Gagal menghapus playlist: {e}")
                };
                let _ = tx.send(BgEvent::Toast(msg));
            }
        });
    }

    // ─── Offline Downloads (Cancel / Retry) & Deletion ───────────────────────────

    pub fn is_own_vault_track(&self, track: &PlayerTrack) -> bool {
        if track.scope != "personal" {
            return false;
        }
        if self.vault_tracks.iter().any(|vt| vt.id == track.id) {
            return true;
        }
        self.profile
            .as_ref()
            .map(|u| {
                !track.owner_username.is_empty()
                    && u.username.eq_ignore_ascii_case(&track.owner_username)
            })
            .unwrap_or(false)
    }

    pub fn download_denial(&self, track: &PlayerTrack) -> DownloadDenial {
        classify_download(
            &track.scope,
            &track.visibility,
            &track.download_deny_reason,
            track.download_allowed,
            self.is_own_vault_track(track),
            self.user_can_download,
        )
    }

    pub fn download_denial_message(&self, denial: DownloadDenial) -> &'static str {
        let en = self.is_english();
        match denial {
            DownloadDenial::TierUpgradeRequired => crate::i18n::tr("dl_tier_upgrade_required", en),
            DownloadDenial::OwnerStreamOnly => crate::i18n::tr("dl_owner_stream_only", en),
            DownloadDenial::Local => {
                if en {
                    "This track is already stored locally on your device."
                } else {
                    "Lagu ini sudah tersimpan lokal di perangkat Anda."
                }
            }
            DownloadDenial::Allowed => "",
        }
    }

    pub fn is_download_permitted(&self, track: &PlayerTrack) -> bool {
        self.download_denial(track) == DownloadDenial::Allowed
    }

    pub fn enqueue_download(&mut self, track: PlayerTrack) {
        if self.cached_ids.contains(&track.id) {
            self.show_toast(if self.is_english() {
                "Track is already saved offline."
            } else {
                "Lagu sudah tersimpan offline."
            });
            return;
        }
        let denial = self.download_denial(&track);
        if denial != DownloadDenial::Allowed {
            self.show_toast(self.download_denial_message(denial));
            return;
        }
        if self.download_jobs.iter().any(|j| {
            j.track.id == track.id
                && matches!(
                    j.status,
                    DownloadStatus::Queued | DownloadStatus::Downloading
                )
        }) {
            return;
        }
        self.download_jobs.retain(|j| j.track.id != track.id);
        self.download_jobs.push(DownloadJob {
            track,
            status: DownloadStatus::Queued,
            progress_pct: 0,
            message: "Menunggu…".into(),
            cancel: Arc::new(AtomicBool::new(false)),
        });
        self.pump_download_queue();
    }

    pub fn enqueue_downloads(&mut self, tracks: Vec<PlayerTrack>) {
        let mut added = 0usize;
        let mut blocked_tier = 0usize;
        let mut blocked_owner = 0usize;
        for t in tracks {
            if self.cached_ids.contains(&t.id) || t.scope == "local" {
                continue;
            }
            match self.download_denial(&t) {
                DownloadDenial::Allowed => {}
                DownloadDenial::TierUpgradeRequired => {
                    blocked_tier += 1;
                    continue;
                }
                DownloadDenial::OwnerStreamOnly => {
                    blocked_owner += 1;
                    continue;
                }
                DownloadDenial::Local => continue,
            }
            if !self.download_jobs.iter().any(|j| {
                j.track.id == t.id
                    && matches!(
                        j.status,
                        DownloadStatus::Queued | DownloadStatus::Downloading
                    )
            }) {
                self.download_jobs.retain(|j| j.track.id != t.id);
                self.download_jobs.push(DownloadJob {
                    track: t,
                    status: DownloadStatus::Queued,
                    progress_pct: 0,
                    message: "Menunggu…".into(),
                    cancel: Arc::new(AtomicBool::new(false)),
                });
                added += 1;
            }
        }
        if added > 0 {
            self.show_toast(if self.is_english() {
                format!("{added} tracks added to download queue.")
            } else {
                format!("{added} lagu ditambahkan ke antrean unduhan.")
            });
            self.pump_download_queue();
        } else if blocked_owner > 0 && blocked_tier == 0 {
            self.show_toast(self.download_denial_message(DownloadDenial::OwnerStreamOnly));
        } else if blocked_tier > 0 && blocked_owner == 0 {
            self.show_toast(self.download_denial_message(DownloadDenial::TierUpgradeRequired));
        } else if blocked_owner > 0 || blocked_tier > 0 {
            self.show_toast(if self.is_english() {
                format!(
                    "Cannot download: {blocked_owner} restricted by owner, {blocked_tier} require Pro/Premium."
                )
            } else {
                format!(
                    "Tidak dapat diunduh: {blocked_owner} dibatasi pemilik lagu, {blocked_tier} butuh langganan Pro/Premium."
                )
            });
        }
    }

    pub fn cancel_download(&mut self, track_id: &str) {
        let cancel_msg = if self.is_english() {
            "Cancelled"
        } else {
            "Dibatalkan"
        };
        let mut was_active = false;
        if let Some(j) = self
            .download_jobs
            .iter_mut()
            .find(|j| j.track.id == track_id)
        {
            j.cancel.store(true, Ordering::SeqCst);
            if j.status == DownloadStatus::Downloading {
                was_active = true;
            }
            j.status = DownloadStatus::Cancelled;
            j.progress_pct = 0;
            j.message = cancel_msg.into();
        }
        if was_active || self.download_active_track_id.as_deref() == Some(track_id) {
            if let Some(abort) = self.download_active_abort.take() {
                abort.abort();
            }
            self.download_active_track_id = None;
            self.download_worker_active = false;
            self.download_run_gen = self.download_run_gen.wrapping_add(1);
            self.pump_download_queue();
        }
    }

    pub fn cancel_all_downloads(&mut self) {
        if let Some(abort) = self.download_active_abort.take() {
            abort.abort();
        }
        self.download_active_track_id = None;
        self.download_worker_active = false;
        self.downloads_paused = false;
        self.download_run_gen = self.download_run_gen.wrapping_add(1);
        let msg = if self.is_english() {
            "Cancelled"
        } else {
            "Dibatalkan"
        };
        for j in &mut self.download_jobs {
            if matches!(
                j.status,
                DownloadStatus::Queued | DownloadStatus::Downloading
            ) {
                j.cancel.store(true, Ordering::SeqCst);
                j.status = DownloadStatus::Cancelled;
                j.progress_pct = 0;
                j.message = msg.into();
            }
        }
    }

    pub fn toggle_pause_downloads(&mut self) {
        if self.downloads_paused {
            self.downloads_paused = false;
            let queued_msg = if self.is_english() {
                "Queued"
            } else {
                "Menunggu…"
            };
            for j in &mut self.download_jobs {
                if j.status == DownloadStatus::Queued {
                    j.message = queued_msg.into();
                }
            }
            self.pump_download_queue();
        } else {
            self.downloads_paused = true;
            if let Some(abort) = self.download_active_abort.take() {
                abort.abort();
            }
            let paused_msg = if self.is_english() {
                "Paused"
            } else {
                "Dijeda"
            };
            if let Some(active_tid) = self.download_active_track_id.take() {
                if let Some(j) = self
                    .download_jobs
                    .iter_mut()
                    .find(|j| j.track.id == active_tid)
                {
                    if j.status == DownloadStatus::Downloading {
                        j.status = DownloadStatus::Queued;
                        j.cancel = Arc::new(AtomicBool::new(false));
                        j.message = paused_msg.into();
                    }
                }
            }
            for j in &mut self.download_jobs {
                if j.status == DownloadStatus::Queued {
                    j.message = paused_msg.into();
                }
            }
            self.download_worker_active = false;
            self.download_run_gen = self.download_run_gen.wrapping_add(1);
        }
    }

    pub fn remove_download_item(&mut self, track_id: &str) {
        self.cancel_download(track_id);
        self.download_jobs.retain(|j| j.track.id != track_id);
    }

    pub fn retry_download(&mut self, track_id: &str) {
        let queued_msg = if self.is_english() {
            "Queued"
        } else {
            "Menunggu ulang…"
        };
        self.downloads_paused = false;
        if let Some(j) = self
            .download_jobs
            .iter_mut()
            .find(|j| j.track.id == track_id)
        {
            j.cancel = Arc::new(AtomicBool::new(false));
            j.status = DownloadStatus::Queued;
            j.progress_pct = 0;
            j.message = queued_msg.into();
        }
        self.pump_download_queue();
    }

    pub fn clear_finished_downloads(&mut self) {
        self.download_jobs.retain(|j| {
            matches!(
                j.status,
                DownloadStatus::Queued | DownloadStatus::Downloading
            )
        });
    }

    pub fn pump_download_queue(&mut self) {
        if self.download_worker_active || self.downloads_paused {
            return;
        }
        let dl_msg = if self.is_english() {
            "Downloading…"
        } else {
            "Mengunduh…"
        };
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.download_run_gen = self.download_run_gen.wrapping_add(1);
        let run_gen = self.download_run_gen;
        let Some(job) = self
            .download_jobs
            .iter_mut()
            .find(|j| j.status == DownloadStatus::Queued)
        else {
            return;
        };
        job.status = DownloadStatus::Downloading;
        job.message = dl_msg.into();
        let trk = job.track.clone();
        let cancel = job.cancel.clone();
        self.download_worker_active = true;
        self.download_active_track_id = Some(trk.id.clone());

        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let account_id = self.account_id.clone();
        let en = self.is_english();
        let handle = self.rt.spawn(async move {
            let tid = trk.id.clone();
            let res: Result<(), String> = async {
                if cancel.load(Ordering::SeqCst) {
                    return Err(if en { "Canceled" } else { "Dibatalkan" }.into());
                }
                let stream = cli
                    .track_stream(&tid)
                    .await
                    .map_err(|e| e.user_message(en))?;
                let mut last_pct: u8 = 0;
                let cancel_cb = cancel.clone();
                let bytes = cli
                    .download_stream_bytes_with_progress(&stream, |dl, total| {
                        if cancel_cb.load(Ordering::SeqCst) {
                            return;
                        }
                        if total > 0 {
                            let pct = ((dl * 100) / total).min(100) as u8;
                            if pct >= last_pct.saturating_add(3) || pct == 100 {
                                last_pct = pct;
                                let _ = tx.send(BgEvent::DownloadProgress {
                                    run_gen,
                                    track_id: tid.clone(),
                                    status: DownloadStatus::Downloading,
                                    pct,
                                    message: format!("{pct}%"),
                                });
                            }
                        }
                    })
                    .await
                    .map_err(|e| e.user_message(en))?;
                if cancel.load(Ordering::SeqCst) {
                    return Err(if en { "Canceled" } else { "Dibatalkan" }.into());
                }
                store
                    .store_cached_audio_for(&account_id, &trk, &bytes)
                    .map_err(|_| {
                        if en {
                            "Couldn't save track offline."
                        } else {
                            "Gagal menyimpan lagu offline."
                        }
                        .to_string()
                    })?;
                Ok(())
            }
            .await;

            match res {
                Ok(()) => {
                    let _ = tx.send(BgEvent::DownloadFinished {
                        run_gen,
                        track_id: tid,
                        ok: true,
                        message: if en { "Done" } else { "Selesai" }.into(),
                    });
                }
                Err(msg) => {
                    let _ = tx.send(BgEvent::DownloadFinished {
                        run_gen,
                        track_id: tid,
                        ok: false,
                        message: msg,
                    });
                }
            }
        });
        self.download_active_abort = Some(handle.abort_handle());
    }

    pub fn reload_offline_cache(&mut self) {
        if self.account_id.is_empty() {
            self.cached_ids.clear();
            self.offline_tracks.clear();
            self.cache_count = 0;
            self.cache_bytes = 0;
            return;
        }
        let entries = self
            .store
            .list_cached_tracks_for(&self.account_id)
            .unwrap_or_default();
        self.cached_ids = entries.iter().map(|c| c.track.id.clone()).collect();
        self.offline_tracks = entries.into_iter().map(|c| c.track).collect();
        let (cnt, bytes) = self
            .store
            .cache_total_bytes_for(&self.account_id)
            .unwrap_or((0, 0));
        self.cache_count = cnt;
        self.cache_bytes = bytes;
    }

    pub fn delete_offline_tracks(&mut self, ids: &[String]) {
        for id in ids {
            let _ = self.store.remove_cached_track_for(&self.account_id, id);
        }
        self.reload_offline_cache();
        self.show_toast(format!("{} lagu offline dihapus.", ids.len()));
    }

    pub fn clear_all_offline(&mut self) {
        let _ = self.store.clear_audio_cache_for(&self.account_id);
        self.reload_offline_cache();
        self.show_toast(if self.is_english() {
            "All offline downloads cleared."
        } else {
            "Semua unduhan musik offline dihapus."
        });
    }

    // ─── Personal Vault Operations ───────────────────────────────────────────────

    pub fn set_upload_selected_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        self.vault_upload_path = if paths.len() == 1 {
            paths[0].to_string_lossy().to_string()
        } else {
            paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("; ")
        };
        self.upload_selected_paths = paths;
    }

    pub fn upload_from_path_input(&mut self) -> bool {
        let en = self.is_english();
        let raw = self.vault_upload_path.trim().to_string();
        if raw.is_empty() && self.upload_selected_paths.is_empty() {
            return false;
        }
        let candidates: Vec<PathBuf> = if !self.upload_selected_paths.is_empty() {
            self.upload_selected_paths.clone()
        } else {
            let unquoted = raw.trim_matches('"').trim_matches('\'');
            let direct = PathBuf::from(unquoted);
            if direct.is_file() {
                vec![direct]
            } else {
                raw.split(['\n', ';'])
                    .map(|part| part.trim().trim_matches('"').trim_matches('\''))
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .collect()
            }
        };
        let valid: Vec<PathBuf> = candidates.into_iter().filter(|p| p.is_file()).collect();
        if valid.is_empty() {
            self.show_toast(if en {
                "File path not found."
            } else {
                "Path berkas tidak ditemukan."
            });
            return true;
        }
        self.vault_upload_path.clear();
        self.upload_selected_paths.clear();
        self.upload_vault_files(valid);
        true
    }

    pub fn toggle_upload_pause_item(&mut self, item_id: u64) {
        let Some(item) = self.upload_queue.iter_mut().find(|u| u.id == item_id) else {
            return;
        };
        if matches!(item.stage.as_str(), "done" | "cancelled" | "failed" | "processing") {
            return;
        }
        let next_paused = !item.pause.load(Ordering::SeqCst);
        item.pause.store(next_paused, Ordering::SeqCst);
        item.speed_bps = 0;
        item.speed_sample_at = None;
        if next_paused {
            item.stage = "paused".into();
        } else if item.stage == "paused" {
            item.stage = "queued".into();
        }
        let mut has_any = false;
        let mut all_paused = true;
        for u in &self.upload_queue {
            if matches!(u.stage.as_str(), "queued" | "uploading" | "waiting" | "paused") {
                has_any = true;
                if !u.pause.load(Ordering::SeqCst) {
                    all_paused = false;
                }
            }
        }
        self.upload_paused_all = has_any && all_paused;
    }

    pub fn toggle_upload_pause_all(&mut self) {
        let has_active = self
            .upload_queue
            .iter()
            .any(|u| matches!(u.stage.as_str(), "queued" | "uploading" | "waiting" | "paused"));
        if !has_active {
            return;
        }
        let next_paused = !self.upload_paused_all;
        self.upload_paused_all = next_paused;
        for item in &mut self.upload_queue {
            if matches!(item.stage.as_str(), "queued" | "uploading" | "waiting" | "paused") {
                item.pause.store(next_paused, Ordering::SeqCst);
                item.speed_bps = 0;
                item.speed_sample_at = None;
                if next_paused {
                    item.stage = "paused".into();
                } else if item.stage == "paused" {
                    item.stage = "queued".into();
                }
            }
        }
    }

    pub fn cancel_upload_item(&mut self, item_id: u64) {
        let mut abort_now = false;
        let mut blocked_processing = false;
        let mut saved_uid: Option<String> = None;
        if let Some(item) = self.upload_queue.iter_mut().find(|u| u.id == item_id) {
            if matches!(item.stage.as_str(), "done" | "cancelled" | "failed") {
                self.upload_queue.retain(|u| u.id != item_id);
                return;
            }
            if item.stage == "processing" {
                blocked_processing = true;
            } else {
                item.cancel.store(true, Ordering::SeqCst);
                item.pause.store(false, Ordering::SeqCst);
                abort_now = item.stage == "uploading";
                if let Ok(mut g) = item.saved_upload_id.write() {
                    saved_uid = g.take();
                }
                item.stage = "cancelled".into();
                item.done_at = Some(Instant::now());
            }
        }
        if blocked_processing {
            let en = self.is_english();
            self.show_toast(if en {
                "Finalizing upload on server — cannot cancel now."
            } else {
                "Sedang menyelesaikan indeks di server — tidak dapat dibatalkan."
            });
            return;
        }
        if let (Some(cli), Some(uid)) = (self.client.clone(), saved_uid) {
            self.rt.spawn(async move {
                cli.cancel_vault_upload_logged(&uid).await;
            });
        }
        if abort_now {
            self.cancel_current_upload();
        }
    }

    pub fn clear_completed_uploads(&mut self) {
        self.upload_queue
            .retain(|u| !matches!(u.stage.as_str(), "done" | "cancelled" | "failed"));
    }

    pub fn retry_upload_item(&mut self, item_id: u64) {
        let en = self.is_english();
        if self.upload_progress.is_some() {
            self.show_toast(if en {
                "Wait for the current upload batch to finish before retrying."
            } else {
                "Tunggu antrean unggah selesai sebelum mengulang."
            });
            return;
        }
        let Some(pos) = self.upload_queue.iter().position(|u| u.id == item_id) else {
            return;
        };
        if !matches!(self.upload_queue[pos].stage.as_str(), "failed" | "cancelled") {
            return;
        }
        let path = self.upload_queue[pos].path.clone();
        let storage_id = self.upload_queue[pos].storage_id.clone();
        if !path.is_file() {
            self.show_toast(if en {
                "Local file is no longer accessible."
            } else {
                "Berkas lokal sudah tidak dapat diakses."
            });
            return;
        }
        if self.start_vault_upload_batch(vec![path], storage_id, false) {
            self.upload_queue.retain(|u| u.id != item_id);
        }
    }

    pub fn cancel_current_upload(&mut self) {
        if self.upload_progress.is_none() {
            return;
        }
        let en = self.is_english();
        let single_file = self
            .upload_progress
            .as_ref()
            .map(|u| u.total_files <= 1)
            .unwrap_or(true);
        self.upload_cancel_file.store(true, Ordering::SeqCst);
        let active_id = self
            .upload_active_id
            .write()
            .ok()
            .and_then(|mut g| g.take());
        if let Ok(mut ab) = self.upload_active_abort.lock() {
            if let Some(handle) = ab.take() {
                handle.abort();
            }
        }
        if let (Some(cli), Some(uid)) = (self.client.clone(), active_id) {
            self.rt.spawn(async move {
                tokio::time::sleep(Duration::from_millis(50)).await;
                let _ = cli.cancel_vault_upload(&uid).await;
            });
        }
        if single_file {
            self.upload_run_gen.fetch_add(1, Ordering::SeqCst);
            self.upload_cancel_all.store(true, Ordering::SeqCst);
            self.upload_progress = None;
            self.upload_paused_all = false;
            self.show_toast(if en {
                "Upload cancelled."
            } else {
                "Unggahan dibatalkan."
            });
        } else {
            self.show_toast(if en {
                "Skipping current file…"
            } else {
                "Membatalkan berkas ini…"
            });
        }
    }

    fn cancel_all_uploads_inner(&mut self, clear_queue: bool) {
        let has_processing = self.upload_queue.iter().any(|u| u.stage == "processing");
        let mut saved_ids: Vec<String> = Vec::new();
        if clear_queue {
            self.upload_run_gen.fetch_add(1, Ordering::SeqCst);
            self.upload_cancel_all.store(true, Ordering::SeqCst);
            self.upload_cancel_file.store(true, Ordering::SeqCst);
            for item in &mut self.upload_queue {
                item.cancel.store(true, Ordering::SeqCst);
                item.pause.store(false, Ordering::SeqCst);
                if let Ok(mut g) = item.saved_upload_id.write() {
                    if let Some(uid) = g.take() {
                        saved_ids.push(uid);
                    }
                }
            }
            self.upload_queue.clear();
            self.upload_progress = None;
        } else {
            for item in &mut self.upload_queue {
                if matches!(item.stage.as_str(), "queued" | "uploading" | "waiting" | "paused") {
                    item.cancel.store(true, Ordering::SeqCst);
                    item.pause.store(false, Ordering::SeqCst);
                    if let Ok(mut g) = item.saved_upload_id.write() {
                        if let Some(uid) = g.take() {
                            saved_ids.push(uid);
                        }
                    }
                    item.stage = "cancelled".into();
                    item.done_at = Some(Instant::now());
                }
            }
            if !has_processing {
                self.upload_run_gen.fetch_add(1, Ordering::SeqCst);
                self.upload_cancel_all.store(true, Ordering::SeqCst);
                self.upload_cancel_file.store(true, Ordering::SeqCst);
                self.upload_progress = None;
            }
        }
        self.upload_paused_all = false;
        if let Some(cli) = self.client.clone() {
            for uid in saved_ids {
                let c = cli.clone();
                self.rt.spawn(async move {
                    c.cancel_vault_upload_logged(&uid).await;
                });
            }
        }
        if clear_queue || !has_processing {
            let active_id = self
                .upload_active_id
                .write()
                .ok()
                .and_then(|mut g| g.take());
            if let Ok(mut ab) = self.upload_active_abort.lock() {
                if let Some(handle) = ab.take() {
                    handle.abort();
                }
            }
            if let (Some(cli), Some(uid)) = (self.client.clone(), active_id) {
                self.rt.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let _ = cli.cancel_vault_upload(&uid).await;
                });
            }
        }
    }

    pub fn cancel_all_uploads_silent(&mut self) {
        self.cancel_all_uploads_inner(true);
    }

    pub fn cancel_all_uploads(&mut self) {
        let had_cancellable = self
            .upload_queue
            .iter()
            .any(|u| matches!(u.stage.as_str(), "queued" | "uploading" | "waiting" | "paused"));
        let had_processing = self.upload_queue.iter().any(|u| u.stage == "processing");
        self.cancel_all_uploads_inner(false);
        if had_cancellable || had_processing {
            let en = self.is_english();
            self.show_toast(if had_processing {
                if en {
                    "Pending uploads cancelled. Finalizing file cannot be cancelled."
                } else {
                    "Antrean dibatalkan. Berkas yang sedang diindeks tetap diselesaikan."
                }
            } else if en {
                "All uploads cancelled."
            } else {
                "Semua unggahan dibatalkan."
            });
        }
    }

    pub fn upload_vault_files(&mut self, paths: Vec<PathBuf>) {
        let target = self.vault_upload_target_id.clone();
        self.upload_vault_files_to(paths, target);
    }

    pub fn upload_target_label(&self, storage_id: &str) -> String {
        let sid = storage_id.trim();
        if sid.is_empty() {
            return if self.is_english() {
                "Server Vault".to_string()
            } else {
                "Vault Server".to_string()
            };
        }
        if let Some(st) = self.vault_quota.byo_storages.iter().find(|s| s.id == sid) {
            let name = if st.label.trim().is_empty() {
                st.bucket.as_str()
            } else {
                st.label.as_str()
            };
            format!("BYO R2 · {name}")
        } else {
            "BYO R2".to_string()
        }
    }

    pub fn reconcile_vault_upload_target(&mut self) {
        let is_owner = self
            .profile
            .as_ref()
            .map(|u| u.role.eq_ignore_ascii_case("owner"))
            .unwrap_or(false);
        if !self.vault_quota.byo_active
            || (!self.vault_upload_target_id.is_empty()
                && !self
                    .vault_quota
                    .byo_storages
                    .iter()
                    .any(|s| s.id == self.vault_upload_target_id))
        {
            if !self.vault_upload_target_id.is_empty() {
                self.vault_upload_target_touched = true;
            }
            self.vault_upload_target_id.clear();
        }
        if !self.vault_upload_target_touched
            && self.vault_upload_target_id.is_empty()
            && self.vault_quota.byo_active
            && !is_owner
            && !self.vault_quota.quota_unlimited
            && self.vault_quota.quota_bytes <= 0
        {
            self.vault_upload_target_id = self
                .vault_quota
                .byo_storages
                .iter()
                .find(|s| s.status == "verified")
                .map(|s| s.id.clone())
                .unwrap_or_default();
        }
    }

    pub fn upload_vault_files_to(&mut self, paths: Vec<PathBuf>, storage_id: String) {
        let _ = self.start_vault_upload_batch(paths, storage_id, true);
    }

    fn start_vault_upload_batch(
        &mut self,
        paths: Vec<PathBuf>,
        storage_id: String,
        clear_finished: bool,
    ) -> bool {
        let Some(cli) = self.client.clone() else {
            return false;
        };
        if paths.is_empty() {
            return false;
        }
        let en = self.is_english();
        let target_sid = storage_id.trim().to_string();
        let is_owner = self
            .profile
            .as_ref()
            .map(|u| u.role.eq_ignore_ascii_case("owner"))
            .unwrap_or(false);
        if target_sid.is_empty()
            && self.vault_quota_loaded
            && !is_owner
            && !self.vault_quota.quota_unlimited
            && self.vault_quota.quota_bytes <= 0
        {
            self.show_toast(if en {
                "Server Vault quota is 0 B. Select a BYO R2 bucket or upgrade your plan."
            } else {
                "Kuota Vault server 0 B. Pilih bucket BYO R2 atau upgrade paket."
            });
            return false;
        }
        if !target_sid.is_empty() && self.vault_quota_loaded && !self.vault_quota.byo_active {
            self.show_toast(if en {
                "BYO R2 is not enabled on this account."
            } else {
                "Fitur BYO R2 belum aktif pada akun ini."
            });
            return false;
        }
        if self.upload_progress.is_some() {
            self.show_toast(if en {
                "An upload is already in progress. Cancel it first or wait."
            } else {
                "Unggahan sedang berlangsung. Batalkan dulu atau tunggu selesai."
            });
            return false;
        }

        let target_label = self.upload_target_label(&target_sid);

        let run_gen = self.upload_run_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let run_gen_arc = self.upload_run_gen.clone();
        let cancel_file = Arc::new(AtomicBool::new(false));
        let cancel_all = Arc::new(AtomicBool::new(false));
        self.upload_cancel_file = cancel_file.clone();
        self.upload_cancel_all = cancel_all.clone();
        if let Ok(mut g) = self.upload_active_id.write() {
            *g = None;
        }
        let active_id_slot = self.upload_active_id.clone();
        let abort_slot = self.upload_active_abort.clone();

        let total_files = paths.len();
        if clear_finished {
            self.upload_queue
                .retain(|u| !matches!(u.stage.as_str(), "done" | "cancelled" | "failed"));
        }
        self.upload_paused_all = false;
        struct UploadJobSpec {
            id: u64,
            path: PathBuf,
            fname: String,
            size: u64,
            pause: Arc<AtomicBool>,
            cancel: Arc<AtomicBool>,
            saved_upload_id: Arc<std::sync::RwLock<Option<String>>>,
            resume_state: Option<(String, u64)>,
        }
        let mut job_specs: Vec<UploadJobSpec> = Vec::with_capacity(total_files);
        for p in paths {
            let id = self.upload_next_id;
            self.upload_next_id = self.upload_next_id.wrapping_add(1);
            let fname = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("audio.flac")
                .to_string();
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let pause = Arc::new(AtomicBool::new(false));
            let cancel = Arc::new(AtomicBool::new(false));
            let saved_upload_id = Arc::new(std::sync::RwLock::new(None));
            self.upload_queue.push(VaultUploadItem {
                id,
                path: p.clone(),
                storage_id: target_sid.clone(),
                filename: fname.clone(),
                target_label: target_label.clone(),
                sent_bytes: 0,
                total_bytes: size,
                speed_bps: 0,
                speed_sample_bytes: 0,
                speed_sample_at: None,
                stage: "queued".into(),
                pct: 0,
                error: String::new(),
                pause: pause.clone(),
                cancel: cancel.clone(),
                saved_upload_id: saved_upload_id.clone(),
                done_at: None,
            });
            job_specs.push(UploadJobSpec {
                id,
                path: p,
                fname,
                size,
                pause,
                cancel,
                saved_upload_id,
                resume_state: None,
            });
        }

        let first_name = job_specs[0].fname.clone();
        self.upload_progress = Some(UploadProgress {
            filename: format!("[1/{total_files}] {first_name}"),
            index: 1,
            total_files,
            sent_bytes: 0,
            total_bytes: job_specs[0].size,
            stage: "uploading".into(),
            pct: 0,
        });

        let tx = self.bg_tx.clone();
        let rt_inner = self.rt.clone();
        let target_sid_arc = if target_sid.is_empty() {
            None
        } else {
            Some(target_sid)
        };
        self.rt.spawn(async move {
            let mut ok_cnt = 0usize;
            let mut cancelled_cnt = 0usize;
            let mut idx = 0usize;
            let mut slot_warned = false;
            let mut work_queue = std::collections::VecDeque::from(job_specs);
            while let Some(mut job) = work_queue.pop_front() {
                if run_gen_arc.load(Ordering::SeqCst) != run_gen
                    || cancel_all.load(Ordering::SeqCst)
                {
                    break;
                }
                if job.cancel.load(Ordering::SeqCst) {
                    if let Some((uid, _)) = job.resume_state.take() {
                        cli.cancel_vault_upload_logged(&uid).await;
                    }
                    if let Ok(mut g) = job.saved_upload_id.write() {
                        *g = None;
                    }
                    cancelled_cnt += 1;
                    let _ = tx.send(BgEvent::UploadItemUpdate {
                        gen: run_gen,
                        item_id: job.id,
                        sent_bytes: 0,
                        total_bytes: job.size,
                        stage: "cancelled".into(),
                        error: None,
                    });
                    continue;
                }
                let open_paused = work_queue
                    .iter()
                    .filter(|j| j.resume_state.is_some())
                    .count();
                if job.pause.load(Ordering::SeqCst)
                    && work_queue.iter().any(|j| {
                        !j.pause.load(Ordering::SeqCst)
                            && !j.cancel.load(Ordering::SeqCst)
                            && (j.resume_state.is_some() || open_paused < 4)
                    })
                {
                    work_queue.push_back(job);
                    continue;
                }
                // Server caps active upload sessions per user at 4.
                if job.resume_state.is_none() && open_paused >= 4 {
                    if !slot_warned {
                        slot_warned = true;
                        let _ = tx.send(BgEvent::Toast(if en {
                            "Max 4 paused uploads reached — resume or cancel one to continue.".into()
                        } else {
                            "Maksimal 4 unggahan dijeda tercapai — lanjutkan atau batalkan salah satunya.".into()
                        }));
                    }
                    work_queue.push_back(job);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                if job.pause.load(Ordering::SeqCst) {
                    let sent_now = job.resume_state.as_ref().map(|(_, off)| *off).unwrap_or(0);
                    let _ = tx.send(BgEvent::UploadItemUpdate {
                        gen: run_gen,
                        item_id: job.id,
                        sent_bytes: sent_now,
                        total_bytes: job.size,
                        stage: "paused".into(),
                        error: None,
                    });
                    work_queue.push_back(job);
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    continue;
                }
                slot_warned = false;
                idx += 1;
                let cur_idx = idx.min(total_files);
                let start_off = job.resume_state.as_ref().map(|(_, off)| *off).unwrap_or(0);
                cancel_file.store(false, Ordering::SeqCst);
                let _ = tx.send(BgEvent::UploadItemUpdate {
                    gen: run_gen,
                    item_id: job.id,
                    sent_bytes: start_off,
                    total_bytes: job.size,
                    stage: "uploading".into(),
                    error: None,
                });
                let cli_f = cli.clone();
                let tx_p = tx.clone();
                let fname_c = job.fname.clone();
                let fname_arg = job.fname.clone();
                let p_c = job.path.clone();
                let item_id = job.id;
                let resume_arg = job.resume_state.clone();
                let cf = cancel_file.clone();
                let ca = cancel_all.clone();
                let ic = job.cancel.clone();
                let ic_prog = ic.clone();
                let ip = job.pause.clone();
                let rg_p = run_gen_arc.clone();
                let aid = active_id_slot.clone();
                let tsid = target_sid_arc.clone();

                let child = rt_inner.spawn(async move {
                    let mut on_prog = move |sent: u64, total: u64, stage: &'static str| {
                        if rg_p.load(Ordering::SeqCst) != run_gen
                            || cf.load(Ordering::SeqCst)
                            || ca.load(Ordering::SeqCst)
                            || ic_prog.load(Ordering::SeqCst)
                        {
                            return;
                        }
                        let pct = if total > 0 {
                            ((sent * 100) / total).min(100) as u8
                        } else {
                            0
                        };
                        let _ = tx_p.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id,
                            sent_bytes: sent,
                            total_bytes: total,
                            stage: stage.to_string(),
                            error: None,
                        });
                        let _ = tx_p.send(BgEvent::UploadUpdate {
                            gen: run_gen,
                            progress: Some(UploadProgress {
                                filename: format!("[{cur_idx}/{total_files}] {fname_c}"),
                                index: cur_idx,
                                total_files,
                                sent_bytes: sent,
                                total_bytes: total,
                                stage: stage.to_string(),
                                pct,
                            }),
                        });
                    };
                    cli_f
                        .upload_vault_file_resumable_to(
                            &p_c,
                            &fname_arg,
                            tsid.as_deref(),
                            resume_arg,
                            ip,
                            ic,
                            Some(aid),
                            &mut on_prog,
                        )
                        .await
                });
                if let Ok(mut ab) = abort_slot.lock() {
                    *ab = Some(child.abort_handle());
                }
                let join_res = child.await;
                if let Ok(mut ab) = abort_slot.lock() {
                    *ab = None;
                }
                if let Ok(mut g) = active_id_slot.write() {
                    *g = None;
                }
                if run_gen_arc.load(Ordering::SeqCst) != run_gen
                    || cancel_all.load(Ordering::SeqCst)
                {
                    break;
                }
                match join_res {
                    Ok(Ok(banksal_core::UploadOutcome::Completed(summary))) => {
                        if let Ok(mut g) = job.saved_upload_id.write() {
                            *g = None;
                        }
                        ok_cnt += 1;
                        let _ = tx.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id: job.id,
                            sent_bytes: job.size,
                            total_bytes: job.size,
                            stage: "done".into(),
                            error: None,
                        });
                        // Adapt the breather between files to the previous upload's stability and speed.
                        let open_paused = work_queue
                            .iter()
                            .filter(|j| j.resume_state.is_some())
                            .count();
                        let next_job = work_queue
                            .iter()
                            .find(|j| {
                                !j.pause.load(Ordering::SeqCst)
                                    && !j.cancel.load(Ordering::SeqCst)
                                    && (j.resume_state.is_some() || open_paused < 4)
                            })
                            .map(|j| {
                                let sent = j
                                    .resume_state
                                    .as_ref()
                                    .map(|(_, off)| *off)
                                    .unwrap_or(0);
                                (j.id, sent, j.size, j.pause.clone(), j.cancel.clone())
                            });
                        if let Some((next_id, next_sent, next_size, next_pause, next_cancel)) =
                            next_job
                        {
                            let cooldown_ms =
                                summary.cooldown_ms(next_size.saturating_sub(next_sent));
                            if cooldown_ms > 0 {
                                let _ = tx.send(BgEvent::UploadItemUpdate {
                                    gen: run_gen,
                                    item_id: next_id,
                                    sent_bytes: next_sent,
                                    total_bytes: next_size,
                                    stage: "waiting".into(),
                                    error: None,
                                });
                                let mut waited = 0u64;
                                while waited < cooldown_ms {
                                    if run_gen_arc.load(Ordering::SeqCst) != run_gen
                                        || cancel_all.load(Ordering::SeqCst)
                                        || next_pause.load(Ordering::SeqCst)
                                        || next_cancel.load(Ordering::SeqCst)
                                    {
                                        break;
                                    }
                                    let step = (cooldown_ms - waited).min(150);
                                    tokio::time::sleep(Duration::from_millis(step)).await;
                                    waited += step;
                                }
                            }
                        }
                    }
                    Ok(Ok(banksal_core::UploadOutcome::Paused {
                        upload_id,
                        offset,
                        total_size,
                    })) => {
                        if upload_id.is_empty() {
                            if let Ok(mut g) = job.saved_upload_id.write() {
                                *g = None;
                            }
                            job.resume_state = None;
                        } else {
                            if let Ok(mut g) = job.saved_upload_id.write() {
                                *g = Some(upload_id.clone());
                            }
                            job.resume_state = Some((upload_id, offset));
                        }
                        let _ = tx.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id: job.id,
                            sent_bytes: offset,
                            total_bytes: total_size,
                            stage: "paused".into(),
                            error: None,
                        });
                        work_queue.push_back(job);
                    }
                    _ if cancel_file.load(Ordering::SeqCst) || job.cancel.load(Ordering::SeqCst) => {
                        if let Ok(mut g) = job.saved_upload_id.write() {
                            *g = None;
                        }
                        cancelled_cnt += 1;
                        let _ = tx.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id: job.id,
                            sent_bytes: 0,
                            total_bytes: job.size,
                            stage: "cancelled".into(),
                            error: None,
                        });
                    }
                    Ok(Err(e)) => {
                        if let Ok(mut g) = job.saved_upload_id.write() {
                            *g = None;
                        }
                        let _ = tx.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id: job.id,
                            sent_bytes: 0,
                            total_bytes: job.size,
                            stage: "failed".into(),
                            error: Some(e.user_message(en)),
                        });
                    }
                    Err(e) => {
                        if let Ok(mut g) = job.saved_upload_id.write() {
                            *g = None;
                        }
                        let _ = tx.send(BgEvent::UploadItemUpdate {
                            gen: run_gen,
                            item_id: job.id,
                            sent_bytes: 0,
                            total_bytes: job.size,
                            stage: "failed".into(),
                            error: Some(e.to_string()),
                        });
                    }
                }
            }
            if run_gen_arc.load(Ordering::SeqCst) != run_gen {
                return;
            }
            let _ = tx.send(BgEvent::UploadUpdate {
                gen: run_gen,
                progress: None,
            });
            if ok_cnt > 0 {
                let msg = if cancelled_cnt > 0 {
                    if en {
                        format!("{ok_cnt}/{total_files} uploaded to Vault ({cancelled_cnt} cancelled).")
                    } else {
                        format!("{ok_cnt}/{total_files} berkas diunggah ke Vault ({cancelled_cnt} dibatalkan).")
                    }
                } else if en {
                    format!("{ok_cnt}/{total_files} files uploaded to Vault.")
                } else {
                    format!("{ok_cnt}/{total_files} berkas berhasil diunggah ke Vault.")
                };
                let _ = tx.send(BgEvent::VaultMutated(msg));
            } else if cancelled_cnt > 0 {
                let _ = tx.send(BgEvent::Toast(if en {
                    "Upload cancelled.".into()
                } else {
                    "Unggahan dibatalkan.".into()
                }));
            } else {
                let _ = tx.send(BgEvent::Toast(if en {
                    "Failed to upload file(s) to Vault.".into()
                } else {
                    "Gagal mengunggah berkas ke Vault.".into()
                }));
            }
        });
        true
    }

    pub fn set_vault_visibility(&mut self, ids: Vec<String>, visibility: &str) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        let vis = visibility.to_string();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.update_vault_visibility(&ids, &vis).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::VaultMutated(format!(
                        "Visibilitas {} track diubah ke {vis}.",
                        ids.len()
                    )));
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Toast(format!("Gagal mengubah visibilitas: {e}")));
                }
            }
        });
    }

    pub fn delete_vault_selected(&mut self) {
        let ids: Vec<String> = self.vault_selected.iter().cloned().collect();
        if ids.is_empty() {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.vault_selected.clear();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.delete_vault_tracks(&ids, true).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::VaultMutated(format!(
                        "{} track Vault dihapus.",
                        ids.len()
                    )));
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Toast(format!("Gagal menghapus track Vault: {e}")));
                }
            }
        });
    }

    pub fn sync_vault_edit_fields(&mut self) {
        let selected: Vec<&PlayerTrack> = self
            .vault_tracks
            .iter()
            .filter(|t| self.vault_selected.contains(&t.id))
            .collect();
        match selected.as_slice() {
            [] => {
                self.vault_edit_title.clear();
                self.vault_edit_artist.clear();
                self.vault_edit_album.clear();
                self.vault_edit_album_artist.clear();
                self.vault_edit_vis = "private".into();
            }
            [one] => {
                self.vault_edit_title = one.title.clone();
                self.vault_edit_artist = one.artist.clone();
                self.vault_edit_album = one.album.clone();
                self.vault_edit_album_artist = one.album_artist.clone();
                self.vault_edit_vis = if one.visibility.is_empty() {
                    "private".into()
                } else {
                    one.visibility.clone()
                };
            }
            many => {
                // Multi-pilih (mis. 1 album atau banyak track): judul TIDAK boleh berubah seragam.
                self.vault_edit_title.clear();
                let first_artist = many[0].artist.as_str();
                self.vault_edit_artist = if many.iter().all(|t| t.artist == first_artist) {
                    first_artist.to_string()
                } else {
                    String::new()
                };
                let first_album = many[0].album.as_str();
                self.vault_edit_album = if many.iter().all(|t| t.album == first_album) {
                    first_album.to_string()
                } else {
                    String::new()
                };
                let first_album_artist = many[0].album_artist.as_str();
                self.vault_edit_album_artist =
                    if many.iter().all(|t| t.album_artist == first_album_artist) {
                        first_album_artist.to_string()
                    } else {
                        String::new()
                    };
                fn norm_vis(v: &str) -> &str {
                    if v.trim().is_empty() {
                        "private"
                    } else {
                        v.trim()
                    }
                }
                let first_vis = norm_vis(&many[0].visibility);
                self.vault_edit_vis = if many.iter().all(|t| norm_vis(&t.visibility) == first_vis) {
                    first_vis.to_string()
                } else {
                    String::new()
                };
            }
        }
        self.vault_edit_album_artist_initial = self.vault_edit_album_artist.trim().to_string();
        self.vault_edit_clear_album_artist = false;
        self.vault_confirm_public_download = false;
    }

    pub fn vault_selected_has_byo(&self) -> bool {
        self.vault_tracks.iter().any(|t| {
            self.vault_selected.contains(&t.id)
                && t.storage_id.as_deref().is_some_and(|s| !s.trim().is_empty())
        })
    }

    pub fn confirm_vault_public_download(&mut self) {
        let ids: Vec<String> = self.vault_selected.iter().cloned().collect();
        self.vault_confirm_public_download = false;
        if ids.is_empty() {
            return;
        }
        self.set_vault_visibility(ids, "public_download");
    }

    pub fn apply_vault_visibility_selected(&mut self) {
        let ids: Vec<String> = self.vault_selected.iter().cloned().collect();
        let en = self.is_english();
        if ids.is_empty() {
            self.show_toast(if en {
                "Select Vault track(s) first."
            } else {
                "Pilih track Vault terlebih dahulu."
            });
            return;
        }
        let vis = self.vault_edit_vis.trim().to_string();
        if vis.is_empty() {
            self.show_toast(if en {
                "Choose a visibility option first."
            } else {
                "Pilih opsi visibilitas terlebih dahulu."
            });
            return;
        }
        if vis == "public_stream" && self.vault_selected_has_byo() {
            self.vault_edit_vis = "private".into();
            self.show_toast(if en {
                "BYO R2 tracks only support Private or Public download."
            } else {
                "Lagu BYO R2 hanya mendukung Private atau Public download."
            });
            return;
        }
        if vis == "public_download" {
            self.vault_confirm_public_download = true;
            return;
        }
        self.vault_confirm_public_download = false;
        self.set_vault_visibility(ids, &vis);
    }

    pub fn save_vault_selected_metadata(&mut self) {
        let ids: Vec<String> = self.vault_selected.iter().cloned().collect();
        let en = self.is_english();
        if ids.is_empty() {
            self.show_toast(if en {
                "Select Vault track(s) first."
            } else {
                "Pilih track Vault terlebih dahulu."
            });
            return;
        }
        let title = self.vault_edit_title.trim().to_string();
        let artist = self.vault_edit_artist.trim().to_string();
        let album = self.vault_edit_album.trim().to_string();
        let album_artist = self.vault_edit_album_artist.trim().to_string();

        if ids.len() == 1 {
            let tid = ids[0].clone();
            if let Some(trk) = self.vault_tracks.iter().find(|t| t.id == tid).cloned() {
                if title.is_empty()
                    && artist.is_empty()
                    && album.is_empty()
                    && album_artist.is_empty()
                    && trk.album_artist.trim().is_empty()
                {
                    self.show_toast(if en {
                        "Enter at least one metadata field to save."
                    } else {
                        "Isi minimal satu kolom metadata."
                    });
                    return;
                }
                let next_title = if title.is_empty() {
                    trk.title.clone()
                } else {
                    title
                };
                let next_artist = if artist.is_empty() {
                    trk.artist.clone()
                } else {
                    artist
                };
                let next_album = if album.is_empty() {
                    trk.album.clone()
                } else {
                    album
                };
                let explicit_aa: Option<&str> = if album_artist != trk.album_artist.trim() {
                    Some(album_artist.as_str())
                } else {
                    None
                };
                let (album_artist_patch, next_album_artist) =
                    banksal_core::plan_vault_album_artist_update(
                        &trk.artist,
                        &trk.album_artist,
                        &next_artist,
                        explicit_aa,
                    );
                self.vault_edit_album_artist = next_album_artist.clone();
                self.vault_edit_album_artist_initial = next_album_artist.clone();
                self.vault_edit_clear_album_artist = false;
                // Terapkan langsung ke state memori agar Vault & Album Detail langsung berubah
                for list in [
                    &mut self.vault_tracks,
                    &mut self.library_tracks,
                    &mut self.favorite_tracks,
                    &mut self.detail_tracks,
                    &mut self.queue,
                ] {
                    for item in list.iter_mut() {
                        if item.id == tid {
                            item.title = next_title.clone();
                            item.artist = next_artist.clone();
                            item.album = next_album.clone();
                            item.album_artist = next_album_artist.clone();
                        }
                    }
                }
                let store = self.store.clone();
                let cli = self.client.clone();
                let tx = self.bg_tx.clone();
                self.rt.spawn(async move {
                    let server_ok = match cli {
                        Some(ref c) => matches!(
                            c.update_vault_track_metadata(
                                &tid,
                                &next_title,
                                &next_artist,
                                &next_album,
                                album_artist_patch.as_deref(),
                                trk.track_no,
                            )
                            .await,
                            Ok(true)
                        ),
                        None => false,
                    };
                    if !server_ok {
                        let _ = store.save_track_meta_override(&banksal_core::TrackMetaOverride {
                            track_id: tid,
                            title: next_title,
                            artist: next_artist,
                            album: next_album,
                            album_artist: Some(next_album_artist),
                            track_no: trk.track_no,
                        });
                        let _ = tx.send(BgEvent::VaultMutated(if en {
                            "Metadata saved locally (server endpoint unavailable).".into()
                        } else {
                            "Metadata disimpan secara lokal (endpoint server belum tersedia)."
                                .into()
                        }));
                    } else {
                        let _ = store.delete_track_meta_override(&tid);
                        let _ = tx.send(BgEvent::VaultMutated(if en {
                            "Vault track metadata updated.".into()
                        } else {
                            "Metadata track Vault diperbarui.".into()
                        }));
                    }
                });
            }
            return;
        }

        // Bulk edit (2+ track, mis. satu album): ubah artis, album, dan/atau album artist saja; judul tetap milik masing-masing track.
        let explicit_bulk_aa: Option<String> = if self.vault_edit_clear_album_artist {
            Some(String::new())
        } else if album_artist != self.vault_edit_album_artist_initial {
            Some(album_artist.clone())
        } else {
            None
        };
        if artist.is_empty() && album.is_empty() && explicit_bulk_aa.is_none() {
            self.show_toast(if en {
                "Enter Artist, Album, or Album Artist (or choose Clear) to apply to selected tracks."
            } else {
                "Isi Artis, Album, atau Artis Album (atau pilih Kosongkan) untuk diterapkan ke track terpilih."
            });
            return;
        }
        let targets: Vec<PlayerTrack> = self
            .vault_tracks
            .iter()
            .filter(|t| self.vault_selected.contains(&t.id))
            .cloned()
            .collect();
        if targets.is_empty() {
            return;
        }
        let resolved_by_id: std::collections::HashMap<String, (Option<String>, String)> = targets
            .iter()
            .map(|trk| {
                let next_artist = if artist.is_empty() {
                    trk.artist.clone()
                } else {
                    artist.clone()
                };
                (
                    trk.id.clone(),
                    banksal_core::plan_vault_album_artist_update(
                        &trk.artist,
                        &trk.album_artist,
                        &next_artist,
                        explicit_bulk_aa.as_deref(),
                    ),
                )
            })
            .collect();
        // Terapkan langsung ke state memori agar Vault & Album Detail langsung berubah
        for list in [
            &mut self.vault_tracks,
            &mut self.library_tracks,
            &mut self.favorite_tracks,
            &mut self.detail_tracks,
            &mut self.queue,
        ] {
            for item in list.iter_mut() {
                if let Some((_, next_aa)) = resolved_by_id.get(&item.id) {
                    if !artist.is_empty() {
                        item.artist = artist.clone();
                    }
                    if !album.is_empty() {
                        item.album = album.clone();
                    }
                    item.album_artist = next_aa.clone();
                }
            }
        }
        if let Some(ref aa) = explicit_bulk_aa {
            self.vault_edit_album_artist = aa.clone();
            self.vault_edit_album_artist_initial = aa.clone();
        }
        self.vault_edit_clear_album_artist = false;
        let store = self.store.clone();
        let cli = self.client.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let mut local_count = 0usize;
            let total = targets.len();
            for trk in targets {
                let next_title = trk.title.clone();
                let next_artist = if artist.is_empty() {
                    trk.artist.clone()
                } else {
                    artist.clone()
                };
                let next_album = if album.is_empty() {
                    trk.album.clone()
                } else {
                    album.clone()
                };
                let (patch_aa, next_aa) = resolved_by_id
                    .get(&trk.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        banksal_core::plan_vault_album_artist_update(
                            &trk.artist,
                            &trk.album_artist,
                            &next_artist,
                            explicit_bulk_aa.as_deref(),
                        )
                    });
                let server_ok = match cli {
                    Some(ref c) => matches!(
                        c.update_vault_track_metadata(
                            &trk.id,
                            &next_title,
                            &next_artist,
                            &next_album,
                            patch_aa.as_deref(),
                            trk.track_no,
                        )
                        .await,
                        Ok(true)
                    ),
                    None => false,
                };
                if !server_ok {
                    local_count += 1;
                    let _ = store.save_track_meta_override(&banksal_core::TrackMetaOverride {
                        track_id: trk.id,
                        title: next_title,
                        artist: next_artist,
                        album: next_album,
                        album_artist: Some(next_aa),
                        track_no: trk.track_no,
                    });
                } else {
                    let _ = store.delete_track_meta_override(&trk.id);
                }
            }
            let msg = if local_count == 0 {
                if en {
                    format!("Updated metadata for {total} tracks (titles preserved).")
                } else {
                    format!("Metadata {total} lagu diperbarui (judul tetap).")
                }
            } else if en {
                format!("Saved metadata locally for {local_count}/{total} tracks (titles preserved).")
            } else {
                format!("Metadata disimpan lokal untuk {local_count}/{total} lagu (judul tetap).")
            };
            let _ = tx.send(BgEvent::VaultMutated(msg));
        });
    }

    // ─── Profile Editing & Listening Chart ───────────────────────────────────────

    pub fn set_stats_period(&mut self, period: &str) {
        let norm = match period {
            "day" | "week" | "month" | "year" => period,
            _ => "week",
        };
        if self.stats_period == norm && matches!(self.stats_chart_state, StatsChartState::Ready(_))
        {
            return;
        }
        self.stats_period = norm.to_string();
        self.stats_chart_selected_idx = None;
        self.stats_chart_state = StatsChartState::Loading;
        self.fetch_stats_chart();
    }

    pub fn fetch_stats_chart(&mut self) {
        let gen = self.stats_chart_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let Some(cli) = self.client.clone() else {
            self.stats_chart_state = StatsChartState::Error("Tidak terhubung ke server.".into());
            return;
        };
        let account_gen = self.account_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let period = self.stats_period.clone();
        let tz_offset = local_tz_offset_minutes();
        let tz_iana = local_iana_timezone();
        let tx = self.bg_tx.clone();
        self.stats_chart_state = StatsChartState::Loading;
        self.rt.spawn(async move {
            let state = match cli
                .get_me_stats_for_period(5, &period, tz_offset, tz_iana.as_deref())
                .await
            {
                Ok(Some(s)) if !s.series.is_empty() => StatsChartState::Ready(s),
                Ok(_) => StatsChartState::UnsupportedFallback,
                Err(e) => {
                    if e.is_session_expired() {
                        let _ = tx.send(BgEvent::SessionExpired {
                            gen: account_gen,
                            account_id,
                        });
                        return;
                    }
                    StatsChartState::Error(e.to_string())
                }
            };
            let _ = tx.send(BgEvent::StatsChartLoaded {
                gen,
                account_gen,
                period,
                state,
            });
        });
    }

    pub fn is_stats_chart_loading(&self) -> bool {
        matches!(self.stats_chart_state, StatsChartState::Loading)
    }

    /// Mengembalikan `(series, from_history_fallback, error_msg)`.
    /// Fallback riwayat lokal HANYA aktif ketika endpoint server tidak mendukung `series` (404/405/server lama);
    /// error jaringan atau 5xx dikembalikan sebagai `error_msg` agar tidak menyamarkan kegagalan.
    pub fn effective_chart_series(&self) -> (Vec<ListeningChartPoint>, bool, Option<&str>) {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        match &self.stats_chart_state {
            StatsChartState::Ready(st) => (st.series.clone(), false, None),
            StatsChartState::UnsupportedFallback => (
                compute_chart_series_from_history(
                    &self.history_items,
                    &self.stats_period,
                    local_tz_offset_minutes(),
                    now_secs,
                ),
                true,
                None,
            ),
            StatsChartState::Loading => (
                empty_chart_series(&self.stats_period, local_tz_offset_minutes(), now_secs),
                false,
                None,
            ),
            StatsChartState::Error(err) => (
                empty_chart_series(&self.stats_period, local_tz_offset_minutes(), now_secs),
                false,
                Some(err.as_str()),
            ),
        }
    }

    pub fn save_profile_edit(&mut self) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let disp = self.profile_display_input.trim().to_string();
        let bio = self.profile_bio_input.trim().to_string();
        if bio.chars().count() > 300 {
            self.show_toast(if en {
                "Bio must be 300 characters or fewer."
            } else {
                "Bio maksimal 300 karakter."
            });
            return;
        }
        let email = self.profile_email_input.trim().to_string();
        if !email.is_empty() && !is_valid_email_format(&email) {
            self.show_toast(crate::i18n::tr("invalid_email", en));
            return;
        }
        let cur_email = self
            .profile
            .as_ref()
            .map(|u| u.email.trim().to_string())
            .unwrap_or_default();
        let email_verified = self.profile.as_ref().map_or(false, |u| u.email_verified);
        let needs_reauth = email_verified && !email.eq_ignore_ascii_case(&cur_email);
        let cur_pw = self.profile_email_password_input.clone();
        if needs_reauth && cur_pw.is_empty() {
            self.show_toast(if en {
                "Enter your current password to change or remove a verified email."
            } else {
                "Masukkan kata sandi saat ini untuk mengubah atau menghapus email terverifikasi."
            });
            return;
        }
        if needs_reauth {
            self.profile_email_password_input.clear();
        }
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli
                .update_me_profile_with_password(
                    Some(&disp),
                    Some(&bio),
                    Some(&email),
                    if needs_reauth {
                        Some(cur_pw.as_str())
                    } else {
                        None
                    },
                )
                .await
            {
                Ok(res) => {
                    let toast = if res.verification_sent && !res.pending_email.is_empty() {
                        if en {
                            format!("Verification code sent to {}.", res.pending_email)
                        } else {
                            format!("Kode verifikasi dikirim ke {}.", res.pending_email)
                        }
                    } else if en {
                        "Profile updated.".into()
                    } else {
                        "Profil diperbarui.".into()
                    };
                    let _ = tx.send(BgEvent::ProfileUpdated {
                        gen,
                        account_id: acct_id,
                        user: res.user,
                        avatar_change: None,
                        from_avatar_action: false,
                        toast,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Toast(e.user_message(en)));
                }
            }
        });
    }

    pub fn send_email_verification(&mut self, email_override: Option<String>) {
        if self.email_otp_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let target = email_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref em) = target {
            if !is_valid_email_format(em) {
                self.show_toast(crate::i18n::tr("invalid_email", en));
                return;
            }
        }
        self.email_otp_busy = true;
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.request_email_bind(target.as_deref()).await {
                Ok(res) => {
                    let msg = if en {
                        format!("Verification code sent to {}.", res.pending_email)
                    } else {
                        format!("Kode verifikasi dikirim ke {}.", res.pending_email)
                    };
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: Some(res.user),
                        clear_otp: false,
                        toast: msg,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: None,
                        clear_otp: false,
                        toast: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn confirm_pending_email(&mut self) {
        if self.email_otp_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let code = self.profile_email_otp_input.trim().to_string();
        if code.len() != 6 {
            self.show_toast(if en {
                "Enter the 6-digit verification code."
            } else {
                "Masukkan kode verifikasi 6 digit."
            });
            return;
        }
        self.email_otp_busy = true;
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.confirm_email_bind(&code).await {
                Ok(user) => {
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: Some(user),
                        clear_otp: true,
                        toast: if en {
                            "Email verified successfully.".into()
                        } else {
                            "Email berhasil diverifikasi.".into()
                        },
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: None,
                        clear_otp: false,
                        toast: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn cancel_pending_email(&mut self) {
        if self.email_otp_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        self.email_otp_busy = true;
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.cancel_pending_email().await {
                Ok(user) => {
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: Some(user),
                        clear_otp: true,
                        toast: if en {
                            "Pending email canceled.".into()
                        } else {
                            "Perubahan email dibatalkan.".into()
                        },
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::EmailOtpActionDone {
                        gen,
                        account_id: acct_id,
                        user: None,
                        clear_otp: false,
                        toast: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn send_password_change_code(&mut self) {
        if self.password_code_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        self.password_code_busy = true;
        let gen = self.account_gen.load(Ordering::SeqCst);
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.request_password_change_code().await {
                Ok(res) => {
                    let msg = if en {
                        format!("Confirmation code sent to {}.", res.email_masked)
                    } else {
                        format!("Kode konfirmasi dikirim ke {}.", res.email_masked)
                    };
                    let _ = tx.send(BgEvent::PasswordCodeSent {
                        gen,
                        masked_email: Some(res.email_masked),
                        toast: msg,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::PasswordCodeSent {
                        gen,
                        masked_email: None,
                        toast: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn submit_password_change(&mut self) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        if self.password_new_input.chars().count() < 8 {
            self.show_toast(if en {
                "New password must be at least 8 characters."
            } else {
                "Kata sandi baru minimal 8 karakter."
            });
            return;
        }
        if self.password_new_input != self.password_confirm_input {
            self.show_toast(if en {
                "Password confirmation does not match."
            } else {
                "Konfirmasi kata sandi tidak cocok."
            });
            return;
        }
        let needs_otp = self.profile.as_ref().map_or(false, |u| u.email_verified);
        let otp = self.password_otp_input.trim().to_string();
        if needs_otp && otp.len() != 6 {
            self.show_toast(if en {
                "Enter the 6-digit code sent to your email."
            } else {
                "Masukkan kode konfirmasi 6 digit dari email Anda."
            });
            return;
        }
        let cur = self.password_current_input.clone();
        let next = self.password_new_input.clone();
        self.password_current_input.clear();
        self.password_new_input.clear();
        self.password_confirm_input.clear();
        self.password_otp_input.clear();
        self.password_otp_sent_to.clear();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let agen_ref = self.account_gen.clone();
        let tx = self.bg_tx.clone();
        let code_opt = if needs_otp { Some(otp) } else { None };
        self.rt.spawn(async move {
            match cli
                .change_password_with_code(&cur, &next, code_opt.as_deref())
                .await
            {
                Ok(new_token) => {
                    // Advance account_gen atomically before queuing PasswordChanged so stale 401s cannot log out the renewed session.
                    let event_gen = if new_token.is_some() {
                        match agen_ref.compare_exchange(
                            gen,
                            gen + 1,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        ) {
                            Ok(_) => gen + 1,
                            Err(cur) => cur,
                        }
                    } else {
                        gen
                    };
                    let msg = if new_token.is_some() {
                        if en {
                            "Password updated. Other devices have been signed out.".into()
                        } else {
                            "Kata sandi diperbarui. Perangkat lain otomatis keluar.".into()
                        }
                    } else if en {
                        "Password updated. Please sign in again.".into()
                    } else {
                        "Kata sandi diperbarui. Silakan masuk kembali.".into()
                    };
                    let _ = tx.send(BgEvent::PasswordChanged {
                        gen: event_gen,
                        account_id: acct_id,
                        new_token,
                        message: msg,
                    });
                }
                Err(e) => {
                    if agen_ref.load(Ordering::SeqCst) == gen {
                        let _ = tx.send(BgEvent::Toast(e.user_message(en)));
                    }
                }
            }
        });
    }

    pub fn schedule_username_check(&mut self) {
        let gen = self.username_check_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = self.username_check_gen.clone();
        self.username_check_reason.clear();
        let val = self.profile_username_input.trim().to_string();
        let current = self
            .profile
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_default();
        if val.is_empty() {
            self.username_check_status = "invalid".into();
            self.username_check_reason = if self.is_english() {
                "Username is required.".into()
            } else {
                "Username wajib diisi.".into()
            };
            return;
        }
        if val == current {
            self.username_check_status = "unchanged".into();
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let en = self.is_english();
        let acct_id = self.account_id.clone();
        self.username_check_status = "checking".into();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            // Debounce sesungguhnya: batalkan sebelum mengirim request HTTP bila ada ketikan baru.
            if gen_ref.load(Ordering::SeqCst) != gen {
                return;
            }
            match cli.check_username_availability(&val).await {
                Ok(res) => {
                    if gen_ref.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let (status, reason) = if !res.valid {
                        (
                            "invalid",
                            if res.reason.is_empty() {
                                if en {
                                    "Invalid username format.".to_string()
                                } else {
                                    "Format username tidak valid.".to_string()
                                }
                            } else {
                                res.reason
                            },
                        )
                    } else if res.unchanged {
                        ("unchanged", String::new())
                    } else if res.available {
                        ("available", String::new())
                    } else {
                        (
                            "taken",
                            if res.reason.is_empty() {
                                if en {
                                    "This username is already taken.".to_string()
                                } else {
                                    "Username sudah dipakai.".to_string()
                                }
                            } else {
                                res.reason
                            },
                        )
                    };
                    let _ = tx.send(BgEvent::UsernameCheckResult {
                        gen,
                        account_id: acct_id,
                        status,
                        reason,
                    });
                }
                Err(e) => {
                    if gen_ref.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let _ = tx.send(BgEvent::UsernameCheckResult {
                        gen,
                        account_id: acct_id,
                        status: "error",
                        reason: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn submit_username_change(&mut self) {
        if self.username_busy {
            return;
        }
        let en = self.is_english();
        let next = self.profile_username_input.trim().to_string();
        let cur = self
            .profile
            .as_ref()
            .map(|u| u.username.clone())
            .unwrap_or_default();
        if next.is_empty() || next == cur {
            return;
        }
        if matches!(
            self.username_check_status.as_str(),
            "taken" | "invalid" | "checking"
        ) {
            return;
        }
        if self.profile_username_password_input.is_empty() {
            self.show_toast(if en {
                "Enter your current password to change your username."
            } else {
                "Masukkan kata sandi saat ini untuk mengubah username."
            });
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let pw = self.profile_username_password_input.clone();
        self.username_busy = true;
        // Batalkan pengecekan username lama yang mungkin masih berjalan.
        self.username_check_gen.fetch_add(1, Ordering::SeqCst);
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        let acct_id = self.account_id.clone();
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.change_username(&next, &pw).await {
                Ok(user) => {
                    let _ = store.update_account_username(&acct_id, &user.username);
                    if agen_ref.load(Ordering::SeqCst) == gen {
                        let msg = if en {
                            format!("Username updated to {}.", user.username)
                        } else {
                            format!("Username diubah menjadi {}.", user.username)
                        };
                        let _ = tx.send(BgEvent::UsernameChanged {
                            gen,
                            account_id: acct_id,
                            user,
                            toast: msg,
                        });
                    }
                }
                Err(e) => {
                    if agen_ref.load(Ordering::SeqCst) == gen {
                        let _ = tx.send(BgEvent::UsernameCheckResult {
                            gen: 0,
                            account_id: acct_id,
                            status: "error",
                            reason: e.user_message(en),
                        });
                        let _ = tx.send(BgEvent::Toast(e.user_message(en)));
                    }
                }
            }
        });
    }

    pub fn open_profile_password_reset(&mut self) {
        self.reset_gen = self.reset_gen.wrapping_add(1);
        self.reset_busy = false;
        self.login_reset_mode.clear();
        self.profile_reset_mode = "request".into();
        self.reset_email_input = self
            .profile
            .as_ref()
            .map(|u| u.email.clone())
            .unwrap_or_default();
        self.reset_code_input.clear();
        self.reset_new_password_input.clear();
        self.reset_confirm_password_input.clear();
        self.reset_info.clear();
        self.reset_error.clear();
    }

    pub fn cancel_password_reset(&mut self) {
        self.reset_gen = self.reset_gen.wrapping_add(1);
        self.reset_busy = false;
        self.login_reset_mode.clear();
        self.profile_reset_mode.clear();
        self.reset_code_input.clear();
        self.reset_new_password_input.clear();
        self.reset_confirm_password_input.clear();
        self.reset_info.clear();
        self.reset_error.clear();
    }

    pub fn restart_password_reset(&mut self) {
        let from_profile = !self.profile_reset_mode.is_empty();
        self.reset_gen = self.reset_gen.wrapping_add(1);
        self.reset_busy = false;
        if from_profile {
            self.profile_reset_mode = "request".into();
        } else {
            self.login_reset_mode = "request".into();
        }
        self.reset_code_input.clear();
        self.reset_new_password_input.clear();
        self.reset_confirm_password_input.clear();
        self.reset_info.clear();
        self.reset_error.clear();
    }

    pub fn submit_password_reset_request(&mut self) {
        if self.reset_busy {
            return;
        }
        let en = self.is_english();
        let from_profile = !self.profile_reset_mode.is_empty();
        let server = if from_profile {
            self.server_url.trim().to_string()
        } else {
            self.login_server_input.trim().to_string()
        };
        let email = self.reset_email_input.trim().to_string();
        if server.is_empty() {
            self.reset_error = if en {
                "Server URL is required.".into()
            } else {
                "Alamat server wajib diisi.".into()
            };
            return;
        }
        if !is_valid_email_format(&email) {
            self.reset_error = crate::i18n::tr("invalid_email", en).into();
            return;
        }
        self.reset_gen = self.reset_gen.wrapping_add(1);
        let gen = self.reset_gen;
        self.reset_busy = true;
        self.reset_error.clear();
        self.reset_info.clear();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let cli = BanksalClient::new(&server, None).map_err(|e| e.user_message(en))?;
                cli.request_password_reset(&email)
                    .await
                    .map_err(|e| e.user_message(en))?;
                Ok::<(), String>(())
            }
            .await;
            match res {
                Ok(()) => {
                    let _ = tx.send(BgEvent::PasswordResetResult {
                        gen,
                        from_profile,
                        ok: true,
                        next_mode: "confirm",
                        info: if en {
                            "If this email is registered and verified, a reset code has been sent."
                        } else {
                            "Jika email terdaftar dan terverifikasi, kode reset telah dikirim."
                        }
                        .into(),
                        error: String::new(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::PasswordResetResult {
                        gen,
                        from_profile,
                        ok: false,
                        next_mode: "request",
                        info: String::new(),
                        error: e,
                    });
                }
            }
        });
    }

    pub fn submit_password_reset_confirm(&mut self) {
        if self.reset_busy {
            return;
        }
        let en = self.is_english();
        let from_profile = !self.profile_reset_mode.is_empty();
        let server = if from_profile {
            self.server_url.trim().to_string()
        } else {
            self.login_server_input.trim().to_string()
        };
        let email = self.reset_email_input.trim().to_string();
        let code = self.reset_code_input.trim().to_string();
        let new_pw = self.reset_new_password_input.clone();
        let cfm = self.reset_confirm_password_input.clone();
        if code.len() != 6 {
            self.reset_error = if en {
                "Enter the 6-digit reset code.".into()
            } else {
                "Masukkan kode reset 6 digit.".into()
            };
            return;
        }
        if new_pw.chars().count() < 8 {
            self.reset_error = if en {
                "New password must be at least 8 characters.".into()
            } else {
                "Kata sandi baru minimal 8 karakter.".into()
            };
            return;
        }
        if new_pw != cfm {
            self.reset_error = if en {
                "Password confirmation does not match.".into()
            } else {
                "Konfirmasi kata sandi tidak cocok.".into()
            };
            return;
        }
        self.reset_gen = self.reset_gen.wrapping_add(1);
        let gen = self.reset_gen;
        self.reset_busy = true;
        self.reset_error.clear();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let cli = BanksalClient::new(&server, None).map_err(|e| e.user_message(en))?;
                cli.confirm_password_reset(&email, &code, &new_pw)
                    .await
                    .map_err(|e| e.user_message(en))?;
                Ok::<(), String>(())
            }
            .await;
            match res {
                Ok(()) => {
                    let _ = tx.send(BgEvent::PasswordResetResult {
                        gen,
                        from_profile,
                        ok: true,
                        next_mode: "",
                        info: if en {
                            "Password reset. Please sign in with your new password.".into()
                        } else {
                            "Kata sandi berhasil direset. Silakan masuk dengan kata sandi baru."
                                .into()
                        },
                        error: String::new(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::PasswordResetResult {
                        gen,
                        from_profile,
                        ok: false,
                        next_mode: "confirm",
                        info: String::new(),
                        error: e,
                    });
                }
            }
        });
    }

    pub fn upload_avatar_file(&mut self, path: PathBuf) {
        if self.avatar_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.avatar_busy = true;
        let store = self.store.clone();
        let avatar_gens = self.avatar_mutation_gens.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let av_gen = bump_avatar_gen(&avatar_gens, &acct_id);
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let bytes = match std::fs::read(&path) {
                Ok(b) if !b.is_empty() => b,
                _ => {
                    let _ = tx.send(BgEvent::AvatarActionFailed {
                        gen,
                        toast: if en {
                            "Failed to read image file.".into()
                        } else {
                            "Gagal membaca berkas gambar.".into()
                        },
                    });
                    return;
                }
            };
            match cli.upload_avatar_bytes(&bytes).await {
                Ok(user) => {
                    let thumb = downscale_square_avatar(&bytes, 256);
                    let avatar_change = if let Ok(guard) = avatar_gens.lock() {
                        if guard.get(&acct_id).copied().unwrap_or(0) == av_gen {
                            match store.write_account_avatar(&acct_id, &thumb) {
                                Ok(p) => Some(Some(p)),
                                Err(_) => None,
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let _ = tx.send(BgEvent::ProfileUpdated {
                        gen,
                        account_id: acct_id,
                        user,
                        avatar_change,
                        from_avatar_action: true,
                        toast: if en {
                            "Profile photo updated.".into()
                        } else {
                            "Foto profil diperbarui.".into()
                        },
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::AvatarActionFailed {
                        gen,
                        toast: e.user_message(en),
                    });
                }
            }
        });
    }

    pub fn delete_avatar(&mut self) {
        if self.avatar_busy {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.avatar_busy = true;
        let store = self.store.clone();
        let avatar_gens = self.avatar_mutation_gens.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let acct_id = self.account_id.clone();
        let av_gen = bump_avatar_gen(&avatar_gens, &acct_id);
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.delete_avatar().await {
                Ok(user) => {
                    if let Ok(guard) = avatar_gens.lock() {
                        if guard.get(&acct_id).copied().unwrap_or(0) == av_gen {
                            let _ = store.delete_account_avatar(&acct_id);
                        }
                    }
                    let _ = tx.send(BgEvent::ProfileUpdated {
                        gen,
                        account_id: acct_id,
                        user,
                        avatar_change: Some(None),
                        from_avatar_action: true,
                        toast: if en {
                            "Profile photo removed.".into()
                        } else {
                            "Foto profil dihapus.".into()
                        },
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::AvatarActionFailed {
                        gen,
                        toast: if en {
                            format!("Failed to remove photo: {e}")
                        } else {
                            format!("Gagal menghapus foto profil: {e}")
                        },
                    });
                }
            }
        });
    }

    // ─── DSP & Audio Settings Helpers ────────────────────────────────────────────

    pub fn apply_audio_settings(&mut self) {
        self.audio.set_buffer_ms(self.settings.buffer_ms);
        self.audio
            .set_replay_gain_mode(&self.settings.replay_gain_mode);
        self.audio.set_channel_mode(&self.settings.channel_mode);
        self.audio
            .set_bit_perfect_app_volume(self.settings.bit_perfect_app_volume);
        self.audio
            .set_direct_dac_device(&self.settings.direct_dac_device);
        self.audio.set_crossfade_secs(self.settings.crossfade_secs);
        self.audio
            .set_replay_gain_bypass_bit_perfect(self.settings.replay_gain_bypass_bit_perfect);
        self.audio
            .set_stream_cache_enabled(self.settings.stream_cache_enabled);
        self.audio
            .set_stream_cache_prefetch_secs(self.settings.stream_prefetch_secs);
        let new_cache_mb = self.settings.stream_cache_max_mb;
        let audio_for_cache = self.audio.clone();
        let tx_for_cache = self.bg_tx.clone();
        let prev_cache_mb = self
            .stream_cache_last_applied_mb
            .replace(new_cache_mb);
        if prev_cache_mb != Some(new_cache_mb) {
            self.rt.spawn(async move {
                if let Ok(stats) = tokio::task::spawn_blocking(move || {
                    audio_for_cache.apply_stream_cache_max_mb_sync(new_cache_mb)
                })
                .await
                {
                    let _ = tx_for_cache.send(BgEvent::StreamCacheStats(stats));
                }
            });
        }
        let pref = if self.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(self.settings.output_device.clone())
        };
        self.audio
            .reconfigure_output(pref, self.settings.exclusive_bit_perfect);
        self.save_settings();
    }

    pub fn apply_eq_settings(&mut self) {
        self.audio
            .set_eq_config(eq_config_from_settings(&self.settings));
        self.save_settings();
    }

    pub fn rescan_dacs(&mut self) {
        self.audio_devices = AudioEngine::list_output_devices()
            .into_iter()
            .map(|d| d.name)
            .collect();
        self.dac_devices = AudioEngine::list_dac_devices();
        self.show_toast(format!(
            "Terdeteksi {} perangkat output · {} DAC langsung.",
            self.audio_devices.len(),
            self.dac_devices.len()
        ));
    }

    pub fn save_output_profile(&mut self) {
        let dev = if self.settings.direct_dac_device != "auto"
            && !self.settings.direct_dac_device.is_empty()
        {
            self.settings.direct_dac_device.clone()
        } else if !self.settings.output_device.is_empty() {
            self.settings.output_device.clone()
        } else {
            "default".to_string()
        };
        let mut prof = banksal_core::OutputDeviceProfile::default_for(&dev, &dev, "usb_dac");
        prof.exclusive_bit_perfect = self.settings.exclusive_bit_perfect;
        prof.bit_perfect_app_volume = self.settings.bit_perfect_app_volume;
        prof.safe_volume = self.settings.volume;
        prof.eq_enabled = self.settings.eq_enabled;
        prof.eq_preset = self.settings.eq_preset.clone();
        if self.store.upsert_output_profile(prof).is_ok() {
            self.show_toast(if self.is_english() {
                "Output device profile saved."
            } else {
                "Profil perangkat output tersimpan."
            });
        }
    }

    pub fn import_autoeq_file(&mut self, path: PathBuf) {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            self.show_toast("Gagal membaca berkas AutoEQ.");
            return;
        };
        let fallback = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("AutoEQ")
            .to_string();
        let parsed = parse_autoeq_txt(&raw, &fallback);
        if parsed.filters.is_empty() {
            self.show_toast("Format filter AutoEQ tidak ditemukan di berkas.");
            return;
        }
        let n = parsed.filters.len();
        self.settings.eq_enabled = true;
        self.settings.eq_mode = "peq".to_string();
        self.settings.peq_profile_name = parsed.name.clone();
        self.settings.eq_preamp_db = parsed.preamp_db;
        self.settings.peq_filters = parsed.filters;
        self.apply_eq_settings();
        self.show_toast(format!("AutoEQ \"{}\" dimuat ({n} filter).", parsed.name));
    }

    // ─── Keyboard & Text Input Handling ──────────────────────────────────────────

    pub fn handle_keystroke(
        &mut self,
        ev: &KeystrokeEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        if ks.key == "escape" {
            self.active_input = None;
            self.input_anchor = None;
            self.input_dragging = false;
            self.close_overlays();
            self.pipeline_modal_open = false;
            self.live_pipeline_modal_open = false;
            self.inspector_track = None;
            self.announcements_open = false;
            self.pending_channel_switch = None;
            self.active_guide_page = None;
            if self.welcome_open {
                self.complete_welcome(false, cx);
                return;
            }
            cx.notify();
            return;
        }

        if let Some(field) = self.active_input {
            let is_ctrl = ks.modifiers.control || ks.modifiers.platform;
            let shift = ks.modifiers.shift;
            let masked = Self::is_password_field(field);
            let char_len = self.input_value(field).chars().count();
            if self.input_cursor > char_len {
                self.input_cursor = char_len;
            }

            if is_ctrl && ks.key.eq_ignore_ascii_case("a") {
                self.input_anchor = Some(0);
                self.input_cursor = char_len;
                cx.notify();
                return;
            }
            if is_ctrl && ks.key.eq_ignore_ascii_case("c") {
                if !masked {
                    let sel = self.selected_text(field);
                    if !sel.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                    }
                }
                return;
            }
            if is_ctrl && ks.key.eq_ignore_ascii_case("x") {
                if !masked {
                    let sel = self.selected_text(field);
                    if !sel.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                        self.delete_selection_if_any(field);
                        cx.notify();
                    }
                }
                return;
            }
            if is_ctrl && ks.key.eq_ignore_ascii_case("v") {
                if let Some(clip) = cx.read_from_clipboard() {
                    if let Some(text) = clip.text() {
                        let clean = if field == ActiveInput::ProfileBio {
                            text.replace("\r\n", "\n").replace('\r', "\n")
                        } else {
                            text.replace(['\r', '\n'], "")
                        };
                        self.replace_selection_with(field, &clean);
                        cx.notify();
                    }
                }
                return;
            }
            if ks.key == "left" {
                let target = if is_ctrl {
                    word_left_idx(self.input_value(field), self.input_cursor)
                } else if !shift {
                    if let Some((lo, _)) = self.active_selection_range() {
                        lo
                    } else {
                        self.input_cursor.saturating_sub(1)
                    }
                } else {
                    self.input_cursor.saturating_sub(1)
                };
                self.move_input_cursor(target, shift);
                cx.notify();
                return;
            }
            if ks.key == "right" {
                let target = if is_ctrl {
                    word_right_idx(self.input_value(field), self.input_cursor)
                } else if !shift {
                    if let Some((_, hi)) = self.active_selection_range() {
                        hi
                    } else {
                        (self.input_cursor + 1).min(char_len)
                    }
                } else {
                    (self.input_cursor + 1).min(char_len)
                };
                self.move_input_cursor(target, shift);
                cx.notify();
                return;
            }
            if ks.key == "home" {
                self.move_input_cursor(0, shift);
                cx.notify();
                return;
            }
            if ks.key == "end" {
                self.move_input_cursor(char_len, shift);
                cx.notify();
                return;
            }
            if ks.key == "backspace" {
                if !self.delete_selection_if_any(field) {
                    if is_ctrl {
                        let start = word_left_idx(self.input_value(field), self.input_cursor);
                        self.delete_char_range(field, start, self.input_cursor);
                    } else if self.input_cursor > 0 {
                        self.delete_char_range(field, self.input_cursor - 1, self.input_cursor);
                    }
                }
                cx.notify();
                return;
            }
            if ks.key == "delete" {
                if !self.delete_selection_if_any(field) && self.input_cursor < char_len {
                    self.delete_char_range(field, self.input_cursor, self.input_cursor + 1);
                }
                cx.notify();
                return;
            }
            if ks.key == "enter" {
                if field == ActiveInput::ProfileBio {
                    self.replace_selection_with(field, "\n");
                    cx.notify();
                    return;
                }
                self.input_anchor = None;
                self.input_dragging = false;
                match field {
                    ActiveInput::NewPlaylistName => {
                        let name = std::mem::take(&mut self.new_playlist_name);
                        let note = std::mem::take(&mut self.new_playlist_note);
                        self.create_playlist_with_desc(name, note, Vec::new());
                        self.active_input = None;
                    }
                    ActiveInput::PlaylistEditName | ActiveInput::PlaylistEditNote => {
                        self.save_edit_playlist();
                    }
                    ActiveInput::QueuePlaylistName => {
                        let name = std::mem::take(&mut self.queue_playlist_name);
                        let ids: Vec<String> = self.queue.iter().map(|t| t.id.clone()).collect();
                        self.create_playlist(name, ids);
                        self.active_input = None;
                    }
                    ActiveInput::LoginServer
                    | ActiveInput::LoginUsername
                    | ActiveInput::LoginPassword
                    | ActiveInput::LoginToken => {
                        self.submit_login();
                    }
                    ActiveInput::TurntableScaleInput => {
                        if let Ok(v) = self.turntable_scale_str.trim().parse::<u32>() {
                            self.set_turntable_scale(v);
                        } else {
                            self.turntable_scale_str = self.turntable_scale_pct.to_string();
                        }
                        self.active_input = None;
                    }
                    ActiveInput::PlayerTextScaleInput => {
                        if let Ok(v) = self.player_text_scale_str.trim().parse::<u32>() {
                            self.set_player_text_scale(v);
                        } else {
                            self.player_text_scale_str = self.player_text_scale_pct.to_string();
                        }
                        self.active_input = None;
                    }
                    ActiveInput::LyricGlowInput => {
                        if let Ok(v) = self.lyric_glow_str.trim().parse::<u32>() {
                            self.set_lyric_glow(v);
                        } else {
                            self.lyric_glow_str = self.lyric_glow_pct.to_string();
                        }
                        self.active_input = None;
                    }
                    ActiveInput::LyricBlurInput => {
                        if let Ok(v) = self.lyric_blur_str.trim().parse::<u32>() {
                            self.set_lyric_blur(v);
                        } else {
                            self.lyric_blur_str = self.lyric_blur_pct.to_string();
                        }
                        self.active_input = None;
                    }
                    ActiveInput::AutoEqPath => {
                        let p = self.autoeq_path.trim().to_string();
                        if !p.is_empty() {
                            self.import_autoeq_file(PathBuf::from(p));
                        }
                        self.active_input = None;
                    }
                    ActiveInput::BillingMobile
                    | ActiveInput::BillingEmail
                    | ActiveInput::BillingCashtag
                    | ActiveInput::BillingPayerNote
                    | ActiveInput::BillingDonationAmount => {
                        self.active_input = None;
                    }
                    ActiveInput::VaultUploadPath => {
                        let _ = self.upload_from_path_input();
                        self.active_input = None;
                    }
                    _ => {
                        self.active_input = None;
                    }
                }
                cx.notify();
                return;
            }
            if !is_ctrl && !ks.modifiers.alt {
                if let Some(ch) = ks.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().all(|c| c.is_control()) {
                        self.replace_selection_with(field, ch);
                        cx.notify();
                        return;
                    }
                } else if ks.key == "space" {
                    self.replace_selection_with(field, " ");
                    cx.notify();
                    return;
                }
            }
            return;
        }

        // Global shortcuts saat tidak sedang mengetik
        let is_ctrl = ks.modifiers.control || ks.modifiers.platform;
        if (ks.key == "f5" || (is_ctrl && ks.key.eq_ignore_ascii_case("r"))) && self.route != Route::Login {
            self.refresh_current_view();
            cx.notify();
            return;
        }
        if !ks.modifiers.control && !ks.modifiers.alt && !ks.modifiers.platform {
            if ks.key == "space" && self.route != Route::Login {
                self.toggle_play();
                cx.notify();
            }
        }
    }

    pub fn input_value(&self, field: ActiveInput) -> &str {
        match field {
            ActiveInput::BrowseSearch => &self.browse_search,
            ActiveInput::VaultSearch => &self.vault_search,
            ActiveInput::OfflineSearch => &self.offline_search,
            ActiveInput::NewPlaylistName => &self.new_playlist_name,
            ActiveInput::NewPlaylistNote => &self.new_playlist_note,
            ActiveInput::PlaylistEditName => &self.editing_playlist_name,
            ActiveInput::PlaylistEditNote => &self.editing_playlist_note,
            ActiveInput::CollectionsSearch => &self.collections_search,
            ActiveInput::QueuePlaylistName => &self.queue_playlist_name,
            ActiveInput::VaultEditTitle => &self.vault_edit_title,
            ActiveInput::VaultEditArtist => &self.vault_edit_artist,
            ActiveInput::VaultEditAlbum => &self.vault_edit_album,
            ActiveInput::VaultEditAlbumArtist => &self.vault_edit_album_artist,
            ActiveInput::VaultUploadPath => &self.vault_upload_path,
            ActiveInput::LoginServer => &self.login_server_input,
            ActiveInput::LoginUsername => &self.login_username_input,
            ActiveInput::LoginPassword => &self.login_password_input,
            ActiveInput::LoginToken => &self.login_token_input,
            ActiveInput::ProfileUsername => &self.profile_username_input,
            ActiveInput::ProfileUsernamePassword => &self.profile_username_password_input,
            ActiveInput::ProfileDisplay => &self.profile_display_input,
            ActiveInput::ProfileBio => &self.profile_bio_input,
            ActiveInput::ProfileEmail => &self.profile_email_input,
            ActiveInput::ProfileEmailPassword => &self.profile_email_password_input,
            ActiveInput::ProfileEmailOtp => &self.profile_email_otp_input,
            ActiveInput::PasswordCurrent => &self.password_current_input,
            ActiveInput::PasswordNew => &self.password_new_input,
            ActiveInput::PasswordConfirm => &self.password_confirm_input,
            ActiveInput::PasswordOtp => &self.password_otp_input,
            ActiveInput::ResetEmail => &self.reset_email_input,
            ActiveInput::ResetCode => &self.reset_code_input,
            ActiveInput::ResetNewPassword => &self.reset_new_password_input,
            ActiveInput::ResetConfirmPassword => &self.reset_confirm_password_input,
            ActiveInput::TurntableScaleInput => &self.turntable_scale_str,
            ActiveInput::PlayerTextScaleInput => &self.player_text_scale_str,
            ActiveInput::LyricGlowInput => &self.lyric_glow_str,
            ActiveInput::LyricBlurInput => &self.lyric_blur_str,
            ActiveInput::AutoEqPath => &self.autoeq_path,
            ActiveInput::BillingMobile => &self.billing_mobile_input,
            ActiveInput::BillingEmail => &self.billing_email_input,
            ActiveInput::BillingCashtag => &self.billing_cashtag_input,
            ActiveInput::BillingPayerNote => &self.billing_payer_note_input,
            ActiveInput::BillingDonationAmount => &self.billing_donation_input,
        }
    }

    fn input_value_mut(&mut self, field: ActiveInput) -> &mut String {
        match field {
            ActiveInput::BrowseSearch => {
                self.browse_page = 0;
                &mut self.browse_search
            }
            ActiveInput::VaultSearch => {
                self.vault_page = 0;
                &mut self.vault_search
            }
            ActiveInput::OfflineSearch => {
                self.offline_page = 0;
                &mut self.offline_search
            }
            ActiveInput::NewPlaylistName => &mut self.new_playlist_name,
            ActiveInput::NewPlaylistNote => &mut self.new_playlist_note,
            ActiveInput::PlaylistEditName => &mut self.editing_playlist_name,
            ActiveInput::PlaylistEditNote => &mut self.editing_playlist_note,
            ActiveInput::CollectionsSearch => {
                self.collections_page = 0;
                &mut self.collections_search
            }
            ActiveInput::QueuePlaylistName => &mut self.queue_playlist_name,
            ActiveInput::VaultEditTitle => &mut self.vault_edit_title,
            ActiveInput::VaultEditArtist => &mut self.vault_edit_artist,
            ActiveInput::VaultEditAlbum => &mut self.vault_edit_album,
            ActiveInput::VaultEditAlbumArtist => {
                self.vault_edit_clear_album_artist = false;
                &mut self.vault_edit_album_artist
            }
            ActiveInput::VaultUploadPath => {
                self.upload_selected_paths.clear();
                &mut self.vault_upload_path
            }
            ActiveInput::LoginServer => &mut self.login_server_input,
            ActiveInput::LoginUsername => &mut self.login_username_input,
            ActiveInput::LoginPassword => &mut self.login_password_input,
            ActiveInput::LoginToken => &mut self.login_token_input,
            ActiveInput::ProfileUsername => &mut self.profile_username_input,
            ActiveInput::ProfileUsernamePassword => &mut self.profile_username_password_input,
            ActiveInput::ProfileDisplay => &mut self.profile_display_input,
            ActiveInput::ProfileBio => &mut self.profile_bio_input,
            ActiveInput::ProfileEmail => &mut self.profile_email_input,
            ActiveInput::ProfileEmailPassword => &mut self.profile_email_password_input,
            ActiveInput::ProfileEmailOtp => &mut self.profile_email_otp_input,
            ActiveInput::PasswordCurrent => &mut self.password_current_input,
            ActiveInput::PasswordNew => &mut self.password_new_input,
            ActiveInput::PasswordConfirm => &mut self.password_confirm_input,
            ActiveInput::PasswordOtp => &mut self.password_otp_input,
            ActiveInput::ResetEmail => &mut self.reset_email_input,
            ActiveInput::ResetCode => &mut self.reset_code_input,
            ActiveInput::ResetNewPassword => &mut self.reset_new_password_input,
            ActiveInput::ResetConfirmPassword => &mut self.reset_confirm_password_input,
            ActiveInput::TurntableScaleInput => &mut self.turntable_scale_str,
            ActiveInput::PlayerTextScaleInput => &mut self.player_text_scale_str,
            ActiveInput::LyricGlowInput => &mut self.lyric_glow_str,
            ActiveInput::LyricBlurInput => &mut self.lyric_blur_str,
            ActiveInput::AutoEqPath => &mut self.autoeq_path,
            ActiveInput::BillingMobile => &mut self.billing_mobile_input,
            ActiveInput::BillingEmail => &mut self.billing_email_input,
            ActiveInput::BillingCashtag => &mut self.billing_cashtag_input,
            ActiveInput::BillingPayerNote => &mut self.billing_payer_note_input,
            ActiveInput::BillingDonationAmount => &mut self.billing_donation_input,
        }
    }

    pub fn active_selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.input_anchor?;
        if anchor == self.input_cursor {
            None
        } else {
            Some((anchor.min(self.input_cursor), anchor.max(self.input_cursor)))
        }
    }

    pub fn selected_text(&self, field: ActiveInput) -> String {
        let Some((lo, hi)) = self.active_selection_range() else {
            return String::new();
        };
        let s = self.input_value(field);
        let b0 = char_to_byte(s, lo);
        let b1 = char_to_byte(s, hi);
        s[b0..b1].to_string()
    }

    pub fn move_input_cursor(&mut self, target: usize, extend: bool) {
        if extend {
            if self.input_anchor.is_none() {
                self.input_anchor = Some(self.input_cursor);
            }
        } else {
            self.input_anchor = None;
        }
        self.input_cursor = target;
    }

    pub fn delete_char_range(&mut self, field: ActiveInput, lo: usize, hi: usize) {
        if lo >= hi {
            return;
        }
        let s = self.input_value_mut(field);
        let b0 = char_to_byte(s, lo);
        let b1 = char_to_byte(s, hi);
        s.replace_range(b0..b1, "");
        self.input_cursor = lo;
        self.input_anchor = None;
        if field == ActiveInput::ProfileUsername {
            self.schedule_username_check();
        }
    }

    pub fn delete_selection_if_any(&mut self, field: ActiveInput) -> bool {
        let Some((lo, hi)) = self.active_selection_range() else {
            return false;
        };
        self.delete_char_range(field, lo, hi);
        true
    }

    pub fn replace_selection_with(&mut self, field: ActiveInput, text: &str) {
        let (lo, hi) = if let Some((a, b)) = self.active_selection_range() {
            (a, b)
        } else {
            let cur = self
                .input_cursor
                .min(self.input_value(field).chars().count());
            (cur, cur)
        };
        let max_len = match field {
            ActiveInput::ProfileBio => Some(300usize),
            ActiveInput::ProfileUsername => Some(32usize),
            _ => None,
        };
        let clipped: String = if let Some(cap) = max_len {
            let existing_len = self.input_value(field).chars().count();
            let remaining = cap.saturating_sub(existing_len.saturating_sub(hi.saturating_sub(lo)));
            text.chars().take(remaining).collect()
        } else {
            text.to_string()
        };
        let insert_len = clipped.chars().count();
        let s = self.input_value_mut(field);
        let b0 = char_to_byte(s, lo);
        let b1 = char_to_byte(s, hi);
        s.replace_range(b0..b1, &clipped);
        self.input_cursor = lo + insert_len;
        self.input_anchor = None;
        if field == ActiveInput::ProfileUsername {
            self.schedule_username_check();
        }
    }

    pub fn update_multiline_pointer(
        &mut self,
        field: ActiveInput,
        x: Pixels,
        y: Pixels,
        window: &mut Window,
        extend: bool,
    ) {
        let switching = self.active_input != Some(field);
        if switching {
            self.active_input = Some(field);
            self.input_anchor = None;
        }
        let raw = self.input_value(field).to_string();
        let char_len = raw.chars().count();
        let b = self.bio_input_bounds.get();
        let target_char = if raw.is_empty() || f32::from(b.size.width) <= 1.0 {
            0
        } else {
            let vw = f32::from(b.size.width).max(40.0);
            let lines = crate::components::wrap_multiline_lines(
                &raw,
                vw,
                gpui::rgba(0xffffffff).into(),
                window,
            );
            let line_h_f = 18.0_f32;
            let scroll_y = self.bio_scroll_y.get().max(0.0);
            let rel_y = (f32::from(y - b.top()) + scroll_y).max(0.0);
            let row_idx = ((rel_y / line_h_f).floor() as usize).min(lines.len().saturating_sub(1));
            let (lstart, lend, line_str) = &lines[row_idx];
            if line_str.is_empty() {
                *lstart
            } else {
                let run = gpui::TextRun {
                    len: line_str.len(),
                    font: gpui::font(crate::theme::font_sans()),
                    color: gpui::rgba(0xffffffff).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(
                    gpui::SharedString::from(line_str.clone()),
                    px(13.0),
                    &[run],
                    None,
                );
                let rel_x = (x - b.left()).max(px(0.0));
                let byte_idx = shaped.closest_index_for_x(rel_x);
                let local_chars = line_str[..byte_idx.min(line_str.len())].chars().count();
                (*lstart + local_chars).min(*lend).min(char_len)
            }
        };
        if extend {
            if self.input_anchor.is_none() {
                self.input_anchor = Some(self.input_cursor.min(char_len));
            }
        } else {
            self.input_anchor = None;
        }
        self.input_cursor = target_char;
    }

    pub fn update_input_pointer(
        &mut self,
        field: ActiveInput,
        x: Pixels,
        masked: bool,
        window: &mut Window,
        extend: bool,
    ) {
        let switching = self.active_input != Some(field);
        let prev_scroll = if switching {
            0.0
        } else {
            self.input_scroll_x.get()
        };
        if switching {
            self.active_input = Some(field);
            self.input_scroll_x.set(0.0);
            self.input_anchor = None;
        }
        let raw = self.input_value(field);
        let display: String = if masked {
            "•".repeat(raw.chars().count())
        } else {
            raw.to_string()
        };
        let char_len = display.chars().count();
        let bounds_opt = self.input_text_bounds.borrow().get(&field).copied();
        let target_char = if let Some(b) = bounds_opt {
            if display.is_empty() {
                0
            } else {
                let run = gpui::TextRun {
                    len: display.len(),
                    font: gpui::font(crate::theme::font_sans()),
                    color: gpui::rgba(0xffffffff).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(
                    gpui::SharedString::from(display.clone()),
                    px(13.0),
                    &[run],
                    None,
                );
                let local_x = (x - b.left() + px(prev_scroll)).max(px(0.0));
                let byte_idx = shaped.closest_index_for_x(local_x);
                byte_to_char(&display, byte_idx)
            }
        } else {
            char_len
        };
        if extend && !switching {
            if self.input_anchor.is_none() {
                self.input_anchor = Some(self.input_cursor);
            }
        } else {
            self.input_anchor = None;
        }
        self.input_cursor = target_char.min(char_len);
    }

    pub fn copy_share_text(&mut self, track: &PlayerTrack, cx: &mut Context<Self>) {
        let header = if track.album.trim().is_empty() {
            format!("{} — {}", track.title, track.artist)
        } else {
            format!("{} — {} ({})", track.title, track.artist, track.album)
        };
        let is_shareable = is_shareable_web_track(track);
        let text = if is_shareable {
            match web_share_track_url(&self.server_url, &track.id) {
                Some(url) => format!("{header}\n{url}\nPlayed with BANKSAL Player"),
                None => format!("{header}\nPlayed with BANKSAL Player"),
            }
        } else {
            format!("{header}\nPlayed with BANKSAL Player")
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let en = self.is_english();
        self.show_toast(if is_shareable {
            if en {
                "Track link copied to clipboard."
            } else {
                "Tautan lagu disalin ke papan klip."
            }
        } else if en {
            "Track info copied (private/local track has no public link)."
        } else {
            "Info lagu disalin (lagu privat/lokal tanpa tautan publik)."
        });
    }

    // ─── Main Tick Loop (33ms) ───────────────────────────────────────────────────

    pub fn on_tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick_instant)
            .as_secs_f32()
            .min(0.15);
        self.last_tick_instant = now;
        self.tick_counter = self.tick_counter.wrapping_add(1);

        // Auto-bersihkan item unggahan Vault yang sudah selesai setelah 5 detik
        let before_up = self.upload_queue.len();
        self.upload_queue.retain(|u| {
            if u.stage == "done" {
                u.done_at
                    .map(|t| now.duration_since(t) < Duration::from_secs(5))
                    .unwrap_or(true)
            } else {
                true
            }
        });
        let mut dirty = self.upload_queue.len() != before_up
            || self
                .upload_queue
                .iter()
                .any(|u| matches!(u.stage.as_str(), "waiting" | "processing"));

        // 0. Sembunyikan otomatis password yang sudah melewati batas 15 detik atau kehilangan fokus
        if self.active_input != self.last_active_input {
            if !self.revealed_inputs.is_empty() {
                self.prune_revealed_for_focus(self.active_input);
                dirty = true;
            }
            self.last_active_input = self.active_input;
        }
        if !self.revealed_until.is_empty() {
            let expired: Vec<ActiveInput> = self
                .revealed_until
                .iter()
                .filter_map(|(f, until)| (now >= *until).then_some(*f))
                .collect();
            if !expired.is_empty() {
                for f in expired {
                    self.revealed_until.remove(&f);
                    self.revealed_inputs.remove(&f);
                }
                dirty = true;
            }
        }

        // 1. Proses event latar belakang
        let events: Vec<BgEvent> = {
            let rx = self.bg_rx.lock().unwrap();
            rx.try_iter().collect()
        };
        for ev in events {
            dirty = true;
            self.apply_bg_event(ev, cx);
        }

        // 2. Proses perintah OS Media (MPRIS / SMTC)
        let media_cmds: Vec<OsMediaCmd> = {
            let rx = self.media_rx.lock().unwrap();
            rx.try_iter().collect()
        };
        for cmd in media_cmds {
            dirty = true;
            match cmd {
                OsMediaCmd::Play => self.ensure_playing(),
                OsMediaCmd::Pause => {
                    self.audio.pause();
                    self.persist_playback_session();
                }
                OsMediaCmd::Toggle => self.toggle_play(),
                OsMediaCmd::Next => self.step_track(1),
                OsMediaCmd::Previous => self.step_track(-1),
                OsMediaCmd::Stop => {
                    self.playback_gen.fetch_add(1, Ordering::SeqCst);
                    self.audio.clear_next();
                    self.audio.stop();
                    self.persist_playback_session();
                }
                OsMediaCmd::SeekToMs(ms) => self.seek_ms(ms),
                OsMediaCmd::SeekByMs(d) => {
                    let cur = self.snap.position_ms as i64;
                    self.seek_ms((cur + d).max(0) as u64);
                }
            }
        }

        // 3. Proses perintah System Tray & sinyal single-instance
        if crate::single_instance::take_activate_request() {
            dirty = true;
            let windows = cx.windows();
            if windows.is_empty() {
                crate::open_main_window(cx);
            } else {
                cx.activate(true);
                cx.defer(move |cx| {
                    for handle in windows {
                        let _ = handle.update(cx, |_, window, _| {
                            window.activate_window();
                        });
                    }
                });
            }
        }
        let tray_cmds: Vec<TrayCmd> = {
            let rx = self.tray_rx.lock().unwrap();
            rx.try_iter().collect()
        };
        for cmd in tray_cmds {
            dirty = true;
            match cmd {
                TrayCmd::TogglePlay => self.toggle_play(),
                TrayCmd::NextTrack => self.step_track(1),
                TrayCmd::PrevTrack => self.step_track(-1),
                TrayCmd::ToggleBackground => {
                    self.settings.background_playback = !self.settings.background_playback;
                    self.save_settings();
                }
                TrayCmd::ToggleWindow => {
                    if cx.windows().is_empty() {
                        crate::open_main_window(cx);
                    } else {
                        cx.activate(true);
                    }
                }
                TrayCmd::Quit => {
                    self.persist_playback_session();
                    self.audio.stop_and_release_sync();
                    self.should_quit = true;
                    cx.quit();
                    return;
                }
            }
        }

        // 4. Snapshot Audio Engine + Deteksi Gapless & Auto-Advance
        if self.route == Route::Billing {
            if let Some(ref ord) = self.billing_order {
                if ord.status == "creating"
                    || ord.status == "pending"
                    || ord.status == "awaiting_verification"
                {
                    let now_sec = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let age = now_sec.saturating_sub(ord.created_at);
                    let interval = Duration::from_secs(if ord.status == "creating" {
                        5
                    } else if ord.status == "awaiting_verification" {
                        30
                    } else if age < 120 {
                        15
                    } else {
                        60
                    });
                    let due = self
                        .billing_last_poll_at
                        .map(|t| t.elapsed() >= interval)
                        .unwrap_or(true);
                    if due {
                        self.poll_billing_order();
                    }
                    dirty = true;
                }
            }
        }
        let prev_status = self.snap.status;
        let prev_pos = self.snap.position_ms;
        self.snap = self.audio.snapshot();
        let spinner_visible = self.route != Route::Login && self.current_track().is_some();
        if self.snap.status != prev_status
            || (spinner_visible && self.snap.status == PlaybackStatus::Loading)
            || self.snap.position_ms / 250 != prev_pos / 250
        {
            dirty = true;
        }

        // Transisi gapless & preload lagu berikutnya (hindari preload pada tick transisi
        // sebelum snapshot baru dibaca agar posisi akhir track lama tidak memicu preload di t=0).
        if self.sync_gapless_transition() {
            self.snap = self.audio.snapshot();
            dirty = true;
        } else {
            self.maybe_trigger_gapless_preload();
        }

        // Auto-advance saat lagu berakhir normal (+ sleep timer)
        if let Some(dl) = self.sleep_deadline {
            if now >= dl {
                self.sleep_deadline = None;
                self.sleep_label.clear();
                {
                    let _start_guard = self
                        .playback_start_lock
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    self.playback_gen.fetch_add(1, Ordering::SeqCst);
                    self.preload_seq.fetch_add(1, Ordering::SeqCst);
                    self.audio.clear_next();
                    self.audio.stop();
                }
                self.show_toast("Sleep timer aktif — pemutaran dihentikan.");
                dirty = true;
            }
        }
        let cur_gen = self.playback_gen.load(Ordering::SeqCst);
        if self.snap.status == PlaybackStatus::Ended && self.last_ended_gen != Some(cur_gen) {
            self.last_ended_gen = Some(cur_gen);
            dirty = true;
            if self.sleep_end_of_track {
                self.sleep_end_of_track = false;
                self.sleep_label.clear();
                self.audio.stop();
                self.show_toast("Sleep timer: pemutaran dihentikan di akhir lagu.");
            } else if self.repeat_mode == "one" {
                self.play_current_track(0);
            } else {
                self.step_track(1);
            }
        }

        // 5. Interpolasi 30fps untuk Turntable, Tonearm, Lirik Word-Sync, & Bass Watt Meter
        if self.snap.status == PlaybackStatus::Playing {
            if self.settings.spin_disc && !self.settings.reduce_motion {
                self.spin_angle_rad = (self.spin_angle_rad + dt * 0.42) % std::f32::consts::TAU;
            }
            let engine_ms = self.snap.position_ms as f64;
            let advanced = self.smooth_pos_ms + (dt as f64) * 1000.0;
            if (advanced - engine_ms).abs() > 260.0 {
                self.smooth_pos_ms = engine_ms;
            } else {
                self.smooth_pos_ms = advanced * 0.8 + engine_ms * 0.2;
            }

            // Watt meter responsif terhadap bass_db & rms_db nyata dari engine
            let bass_norm = ((self.snap.live_bass_db + 54.0) / 52.0).clamp(0.0, 1.0);
            let rms_norm = ((self.snap.live_rms_db + 54.0) / 52.0).clamp(0.0, 1.0);
            let energy = (bass_norm * 0.72 + rms_norm * 0.28).powf(1.45);
            let target_w = energy * 240.0;
            let attack = if target_w > self.smooth_watt {
                0.42
            } else {
                0.14
            };
            self.smooth_watt += (target_w - self.smooth_watt) * attack;
            self.smooth_bass_db += (self.snap.live_bass_db - self.smooth_bass_db) * 0.35;

            let lerp_db = |cur: f32, target: f32| -> f32 {
                let t = if target.is_finite() {
                    target.clamp(-96.0, 0.0)
                } else {
                    -96.0
                };
                let k = if t > cur { 0.55 } else { 0.24 };
                cur + (t - cur) * k
            };
            self.smooth_peak_l_db = lerp_db(self.smooth_peak_l_db, self.snap.live_peak_l_db);
            self.smooth_peak_r_db = lerp_db(self.smooth_peak_r_db, self.snap.live_peak_r_db);
            self.smooth_rms_db = lerp_db(self.smooth_rms_db, self.snap.live_rms_db);
            self.smooth_peak_db = lerp_db(self.smooth_peak_db, self.snap.live_peak_db);

            if self.route == Route::Player
                || self.route == Route::Settings
                || self.live_pipeline_modal_open
            {
                dirty = true;
            }
        } else {
            self.smooth_pos_ms = self.snap.position_ms as f64;
            if self.smooth_watt > 0.2 {
                self.smooth_watt *= 0.82;
                if self.route == Route::Settings || self.live_pipeline_modal_open {
                    dirty = true;
                }
            } else {
                self.smooth_watt = 0.0;
            }
            if self.smooth_peak_l_db > -95.0
                || self.smooth_peak_r_db > -95.0
                || self.smooth_rms_db > -95.0
            {
                self.smooth_peak_l_db = (self.smooth_peak_l_db - 4.5).max(-96.0);
                self.smooth_peak_r_db = (self.smooth_peak_r_db - 4.5).max(-96.0);
                self.smooth_rms_db = (self.smooth_rms_db - 4.5).max(-96.0);
                self.smooth_peak_db = (self.smooth_peak_db - 4.5).max(-96.0);
                if self.live_pipeline_modal_open {
                    dirty = true;
                }
            }
        }

        // 5a. Animasi halus jarum tonearm (parkir di pinggir saat pause ↔ turun ke piringan saat play)
        {
            let dur_ms = self.effective_duration_ms();
            let prog = if dur_ms > 0 {
                (self.smooth_pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let target_arm = if self.snap.status == PlaybackStatus::Playing {
                TONEARM_PLAY_START_RAD + (TONEARM_PLAY_END_RAD - TONEARM_PLAY_START_RAD) * prog
            } else {
                TONEARM_PARK_RAD
            };
            if self.settings.reduce_motion {
                if (self.tonearm_angle_rad - target_arm).abs() > 0.001 {
                    self.tonearm_angle_rad = target_arm;
                    if self.route == Route::Player {
                        dirty = true;
                    }
                }
            } else {
                let arm_diff = target_arm - self.tonearm_angle_rad;
                if arm_diff.abs() > 0.0015 {
                    let k = 1.0 - (-dt * 7.2).exp();
                    self.tonearm_angle_rad += arm_diff * k;
                    if self.route == Route::Player {
                        dirty = true;
                    }
                } else if arm_diff.abs() > 0.0 {
                    self.tonearm_angle_rad = target_arm;
                    if self.route == Route::Player {
                        dirty = true;
                    }
                }
            }
        }

        if self.route == Route::Player && self.refresh_turntable_disc_image(cx) {
            dirty = true;
        }

        // 5a. Animasi kilau slide pada lencana TIER dan emblem Hi-Res hanya saat terlihat & motion aktif
        if !self.settings.reduce_motion && crate::components::tier_sheen_phase().is_some() {
            let sheen_visible = self.route == Route::Profile
                || self.route == Route::Vault
                || self.account_popover_open
                || match self.route {
                    Route::Player => self.current_track().map(|t| t.is_hi_res()).unwrap_or(false),
                    Route::AlbumDetail => self.detail_tracks.iter().any(|t| t.is_hi_res()),
                    Route::Collections => {
                        self.playlist_tracks.iter().any(|t| t.is_hi_res())
                            || self.favorite_tracks.iter().any(|t| t.is_hi_res())
                    }
                    Route::Home => self
                        .library_tracks
                        .iter()
                        .chain(self.local_tracks.iter())
                        .any(|t| t.is_hi_res()),
                    Route::Browse => {
                        if self.browse_scope == "collections" {
                            self.favorite_tracks.iter().any(|t| t.is_hi_res())
                                || self.browse_playlist_tracks.iter().any(|t| t.is_hi_res())
                        } else {
                            self.browse_tab == "tracks"
                                && self
                                    .library_tracks
                                    .iter()
                                    .chain(self.vault_tracks.iter())
                                    .chain(self.local_tracks.iter())
                                    .any(|t| t.is_hi_res())
                        }
                    }
                    Route::Offline => self
                        .offline_tracks
                        .iter()
                        .any(|t| t.is_hi_res()),
                    _ => false,
                };
            if sheen_visible {
                dirty = true;
            }
        }

        // 5a. Animasi hover kartu album (ease-out halus, 0% CPU saat diam)
        if self.hovered_album_key.is_some() || !self.album_hover_t.is_empty() {
            let active_key = self.hovered_album_key.clone();
            if let Some(ref k) = active_key {
                let entry = self.album_hover_t.entry(k.clone()).or_insert(0.0);
                if *entry < 1.0 {
                    *entry = (*entry + dt * 8.0).min(1.0);
                    dirty = true;
                }
            }
            let mut to_remove = Vec::new();
            for (k, val) in self.album_hover_t.iter_mut() {
                if active_key.as_deref() != Some(k.as_str()) {
                    *val = (*val - dt * 6.5).max(0.0);
                    dirty = true;
                    if *val <= 0.001 {
                        to_remove.push(k.clone());
                    }
                }
            }
            for k in to_remove {
                self.album_hover_t.remove(&k);
            }
        }

        if self.route == Route::Browse {
            let live_scroll_y = f32::from(self.browse_scroll.offset().y);
            if (live_scroll_y - self.browse_last_scroll_y).abs() > 0.5 {
                self.browse_last_scroll_y = live_scroll_y;
                if self.active_dropdown.is_some() {
                    self.active_dropdown = None;
                }
                dirty = true;
            }
        }

        // 5b. Settings Scroll Spy + Smooth Scroll + Sticky Header Glide + Animasi Rotary Dial
        if self.route == Route::Settings {
            let live_scroll_y = f32::from(self.settings_scroll.offset().y);
            if (live_scroll_y - self.settings_last_scroll_y).abs() > 0.5 {
                self.settings_last_scroll_y = live_scroll_y;
                if self.active_dropdown.is_some() {
                    self.active_dropdown = None;
                }
                dirty = true;
            }
            if let Some(target_y) = self.settings_scroll_target_y {
                let cur_y = f32::from(self.settings_scroll.offset().y);
                let user_interrupted = self
                    .settings_last_anim_y
                    .is_some_and(|prev| (cur_y - prev).abs() > 3.5);
                if user_interrupted {
                    self.settings_scroll_target_y = None;
                    self.settings_last_anim_y = None;
                    self.settings_spy_lock_until = None;
                } else {
                    let diff = target_y - cur_y;
                    if diff.abs() < 1.5 {
                        self.settings_scroll
                            .set_offset(point(px(0.0), px(target_y)));
                        self.settings_scroll_target_y = None;
                        self.settings_last_anim_y = None;
                        dirty = true;
                    } else {
                        let next_y = cur_y + diff * 0.28;
                        self.settings_scroll.set_offset(point(px(0.0), px(next_y)));
                        self.settings_last_anim_y = Some(next_y);
                        dirty = true;
                    }
                }
            } else if self
                .settings_spy_lock_until
                .map_or(true, |until| now >= until)
            {
                self.settings_spy_lock_until = None;
                let offset_y = f32::from(self.settings_scroll.offset().y);
                let max_y = f32::from(self.settings_scroll.max_offset().y);
                let vp = self.settings_scroll.bounds();
                let vp_top = f32::from(vp.top());
                let vp_h = f32::from(vp.size.height);
                if max_y > 1.0 && vp_h > 10.0 {
                    let best = if -offset_y >= max_y - 36.0 {
                        "06"
                    } else {
                        let threshold = vp_top + (vp_h * 0.28).min(180.0);
                        let mut chosen = "01";
                        for &(sec_id, child_ix) in &[
                            ("01", 1usize),
                            ("02", 3),
                            ("03", 5),
                            ("04", 7),
                            ("05", 9),
                            ("06", 11),
                        ] {
                            if let Some(cb) = self.settings_scroll.bounds_for_item(child_ix) {
                                let screen_top = f32::from(cb.top()) + offset_y;
                                if screen_top <= threshold {
                                    chosen = sec_id;
                                }
                            }
                        }
                        chosen
                    };
                    if self.settings_tab != best {
                        self.settings_tab = best.to_string();
                        dirty = true;
                    }
                }
            }

            let target_deg = Self::settings_angle_for_sec(&self.settings_tab);
            if self.settings.reduce_motion {
                if (self.settings_dial_angle_deg - target_deg).abs() > 0.01 {
                    self.settings_dial_angle_deg = target_deg;
                    dirty = true;
                }
            } else {
                let diff = target_deg - self.settings_dial_angle_deg;
                if diff.abs() > 0.35 {
                    self.settings_dial_angle_deg += diff * 0.26;
                    dirty = true;
                } else if diff.abs() > 0.0 {
                    self.settings_dial_angle_deg = target_deg;
                    dirty = true;
                }
            }
        }

        // 5c. Auto-scroll halus Lirik Apple-Music-style di Main Player
        if self.route == Route::Player && self.player_tab == "lyrics" && !self.lyrics.is_empty() {
            let latency_comp = (self.snap.buffer_ms.min(120) as i64) / 2;
            let eff_ms = (self.smooth_pos_ms as i64) - latency_comp + self.lyric_offset_ms;
            let cur_active = find_active_lyric_index(&self.lyrics, eff_ms);

            if cur_active != self.lyrics_last_active_idx {
                self.lyrics_last_active_idx = cur_active;
                let allow_auto = self
                    .lyrics_user_scroll_until
                    .map_or(true, |until| now >= until);
                if allow_auto {
                    if let Some(idx) = cur_active {
                        let vp = self.lyrics_scroll.bounds();
                        let vp_top = f32::from(vp.top());
                        let vp_h = f32::from(vp.size.height);
                        let max_y = f32::from(self.lyrics_scroll.max_offset().y).max(0.0);
                        if let Some(cb) = self.lyrics_scroll.bounds_for_item(idx) {
                            let line_center = f32::from(cb.top()) + f32::from(cb.size.height) * 0.5;
                            let desired_center = vp_top + vp_h * 0.44;
                            let target_y = (desired_center - line_center).clamp(-max_y, 0.0);
                            if self.settings.reduce_motion {
                                self.lyrics_scroll.set_offset(point(px(0.0), px(target_y)));
                                self.lyrics_scroll_target_y = None;
                                self.lyrics_last_anim_y = None;
                            } else {
                                self.lyrics_scroll_target_y = Some(target_y);
                                self.lyrics_last_anim_y =
                                    Some(f32::from(self.lyrics_scroll.offset().y));
                            }
                            dirty = true;
                        }
                    } else {
                        self.lyrics_scroll.set_offset(point(px(0.0), px(0.0)));
                        self.lyrics_scroll_target_y = None;
                        self.lyrics_last_anim_y = None;
                    }
                }
            }

            if let Some(target_y) = self.lyrics_scroll_target_y {
                let cur_y = f32::from(self.lyrics_scroll.offset().y);
                let user_moved = self
                    .lyrics_last_anim_y
                    .is_some_and(|prev| (cur_y - prev).abs() > 4.0);
                if user_moved {
                    self.lyrics_scroll_target_y = None;
                    self.lyrics_last_anim_y = None;
                    self.lyrics_user_scroll_until = Some(now + Duration::from_millis(3200));
                } else {
                    let diff = target_y - cur_y;
                    if diff.abs() < 1.2 {
                        self.lyrics_scroll.set_offset(point(px(0.0), px(target_y)));
                        self.lyrics_scroll_target_y = None;
                        self.lyrics_last_anim_y = None;
                        dirty = true;
                    } else {
                        let next_y = cur_y + diff * 0.22;
                        self.lyrics_scroll.set_offset(point(px(0.0), px(next_y)));
                        self.lyrics_last_anim_y = Some(next_y);
                        dirty = true;
                    }
                }
            }
        }

        // 6. Auto-expire Toast
        if let Some((_, exp)) = &self.toast {
            if now >= *exp {
                self.toast = None;
                dirty = true;
            }
        }

        // 7. Sinkronisasi OS Media & Tray + Simpan progress berkala (~5 detik)
        if self.tick_counter % 15 == 0 {
            self.sync_os_integrations();
        }
        if self.tick_counter % 150 == 0 && self.snap.status == PlaybackStatus::Playing {
            self.persist_playback_session();
            if self.settings.remember_track_position && !self.account_id.is_empty() {
                if let Some(t) = self.current_track() {
                    let _ = self.store.set_track_progress(
                        &self.account_id,
                        &t.id,
                        self.snap.position_ms,
                        t.duration_ms,
                    );
                }
            }
        }

        if dirty {
            cx.notify();
        }
    }

    fn sync_os_integrations(&mut self) {
        let playing = self.snap.status == PlaybackStatus::Playing;
        let cur = self.current_track().cloned();
        let cur_id = cur.as_ref().map(|t| t.id.clone()).unwrap_or_default();

        if self.last_tray_playing != playing
            || self.last_tray_track_id != cur_id
            || self.last_tray_bg_playback != self.settings.background_playback
        {
            self.last_tray_playing = playing;
            self.last_tray_track_id = cur_id.clone();
            self.last_tray_bg_playback = self.settings.background_playback;
            if let Some(ref tray) = self.tray {
                tray.update(TraySnapshot {
                    playing,
                    title: cur
                        .as_ref()
                        .map(|t| t.title.clone())
                        .unwrap_or_else(|| "Belum ada lagu diputar".into()),
                    artist: cur
                        .as_ref()
                        .map(|t| t.artist.clone())
                        .unwrap_or_else(|| "BANKSAL".into()),
                    window_visible: true,
                    background_playback: self.settings.background_playback,
                });
            }
        }

        if self.last_media_track_id != cur_id {
            self.last_media_track_id = cur_id;
            if let (Some(ref t), Some(ref mut media)) = (&cur, &mut self.os_media) {
                let cover_uri = if !t.cover_hash.is_empty() {
                    self.store
                        .read_or_write_cover(&t.cover_hash, None)
                        .ok()
                        .flatten()
                        .map(|p| format!("file://{}", p.display()))
                } else {
                    None
                };
                media.set_metadata(
                    &t.title,
                    &t.artist,
                    &t.album,
                    t.duration_ms.max(0) as u64,
                    cover_uri.as_deref(),
                );
            }
        }

        if self.last_media_status != self.snap.status || self.tick_counter % 60 == 0 {
            self.last_media_status = self.snap.status;
            if let Some(ref mut media) = self.os_media {
                media.set_playback(self.snap.status, self.snap.position_ms);
            }
        }
        if self.tick_counter % 9000 == 0 && !self.announcements_loading && self.client.is_some() {
            self.refresh_announcements_bg();
        }
    }

    fn apply_bg_event(&mut self, ev: BgEvent, cx: &mut Context<Self>) {
        match ev {
            BgEvent::AccountSynced {
                gen,
                account_id,
                profile,
                avatar_gen,
                avatar_path,
                avatar_cleared,
                albums,
                library_tracks,
                favorite_tracks,
                playlists,
                history_items,
                stats,
                stats_fallback,
                chart_gen,
                chart_period,
                chart_state,
                vault_quota,
                vault_tracks,
                restored_session,
                accounts,
                session_expired,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                if session_expired {
                    self.handle_session_expired(&account_id, cx);
                    return;
                }
                self.accounts = accounts;
                if let Some(user) = profile {
                    self.user_can_download = user.can_download;
                    self.profile_username_input = user.username.clone();
                    self.profile_display_input = user.display.clone();
                    self.profile_bio_input = user.bio.clone();
                    self.profile_email_input = user.email.clone();
                    self.profile = Some(user);
                }
                if current_avatar_gen(&self.avatar_mutation_gens, &account_id) == avatar_gen {
                    if let Some(p) = avatar_path {
                        self.avatar_path = Some(p.clone());
                        self.account_avatar_paths.insert(account_id.clone(), p);
                    } else if avatar_cleared {
                        self.avatar_path = None;
                        self.account_avatar_paths.remove(&account_id);
                    }
                }
                self.albums = albums;
                self.library_tracks = library_tracks;
                self.favorite_ids = favorite_tracks.iter().map(|t| t.id.clone()).collect();
                self.favorite_tracks = favorite_tracks;
                self.playlists = playlists;
                self.history_items = history_items;
                self.vault_tracks = vault_tracks;
                if let Some(q) = vault_quota {
                    self.vault_quota = q;
                    self.vault_quota_loaded = true;
                    self.reconcile_vault_upload_target();
                }

                if let Some(st) = stats {
                    self.top_song_tracks = st.top_songs.iter().map(|s| s.track.clone()).collect();
                    self.top_song_counts = st
                        .top_songs
                        .iter()
                        .map(|s| s.plays.max(0) as usize)
                        .collect();
                    self.stats_from_history_fallback = false;
                    self.stats_capped = st.history_capped;
                    self.profile_stats = Some(st);
                } else if stats_fallback {
                    self.profile_stats = None;
                    self.stats_from_history_fallback = true;
                    self.stats_capped = self.history_items.len() >= 200;
                    let (ts, cnts) = compute_top_songs_from_history(&self.history_items);
                    self.top_song_tracks = ts;
                    self.top_song_counts = cnts;
                }

                if self.stats_chart_gen.load(Ordering::SeqCst) == chart_gen
                    && self.stats_period == chart_period
                {
                    self.stats_chart_state = chart_state;
                    self.stats_chart_selected_idx = None;
                }

                self.recompute_home_hires();

                if self.queue.is_empty() {
                    if let Some(sess) = restored_session {
                        if !sess.queue.is_empty() {
                            let idx = sess.current_index.min(sess.queue.len() - 1);
                            self.queue = sess.queue;
                            self.queue_index = Some(idx);
                            self.shuffle_on = sess.shuffle_on;
                            if sess.shuffle_on {
                                self.shuffle_order = build_shuffle_order(self.queue.len(), idx);
                            }
                            self.repeat_mode =
                                match sess.repeat_mode.trim().to_ascii_lowercase().as_str() {
                                    "one" | "single" | "track" => "one".to_string(),
                                    "all" | "queue" => "all".to_string(),
                                    "off" => "off".to_string(),
                                    _ => {
                                        if sess.repeat_on {
                                            "all".to_string()
                                        } else {
                                            "off".to_string()
                                        }
                                    }
                                };
                            let dur = self
                                .queue
                                .get(idx)
                                .map(|t| t.duration_ms.max(0) as u64)
                                .unwrap_or(0);
                            self.pending_resume_pos_ms = if sess.position_ms >= 1_000
                                && (dur == 0 || sess.position_ms + 3_000 < dur)
                            {
                                self.smooth_pos_ms = sess.position_ms as f64;
                                Some(sess.position_ms)
                            } else {
                                None
                            };
                        }
                    }
                }
            }
            BgEvent::SessionExpired { gen, account_id } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                self.handle_session_expired(&account_id, cx);
            }
            BgEvent::StatsChartLoaded {
                gen,
                account_gen,
                period,
                state,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != account_gen
                    || self.stats_chart_gen.load(Ordering::SeqCst) != gen
                    || self.stats_period != period
                {
                    return;
                }
                self.stats_chart_state = state;
                self.stats_chart_selected_idx = None;
            }
            BgEvent::AccountAvatarsLoaded { gen, avatars } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                for (id, (ev_gen, p)) in avatars {
                    if !self.accounts.iter().any(|a| a.id == id)
                        || current_avatar_gen(&self.avatar_mutation_gens, &id) != ev_gen
                    {
                        continue;
                    }
                    match p {
                        Some(path) => {
                            self.account_avatar_paths.insert(id, path);
                        }
                        None => {
                            self.account_avatar_paths.remove(&id);
                        }
                    }
                }
            }
            BgEvent::LocalScanDone {
                gen,
                tracks,
                albums,
            } => {
                if self.local_scan_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.local_scanning = false;
                self.local_tracks = tracks;
                self.local_albums = albums;
                self.recompute_home_hires();
            }
            BgEvent::AlbumDetailLoaded {
                gen,
                artist,
                album,
                tracks,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if let Some(ref cur) = self.detail_album {
                    if cur.artist == artist && cur.album == album {
                        self.detail_tracks = tracks;
                        self.detail_loading = false;
                    }
                }
            }
            BgEvent::PlaylistDetailLoaded {
                gen,
                req_gen,
                id,
                name,
                tracks,
                error,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if self.playlist_req_gen == req_gen && self.selected_playlist_id == id {
                    self.selected_playlist_name = name;
                    let len = tracks.len();
                    self.playlist_tracks = tracks;
                    self.playlist_loading = false;
                    self.playlist_error = error.unwrap_or_default();
                    self.collections_selected_positions.retain(|&pos| pos < len);
                }
            }
            BgEvent::BrowsePlaylistDetailLoaded {
                gen,
                req_gen,
                id,
                name,
                description,
                tracks,
                error,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if self.browse_playlist_req_gen == req_gen && self.browse_playlist_id == id {
                    self.browse_playlist_name = name;
                    self.browse_playlist_desc = description;
                    self.browse_playlist_tracks = tracks;
                    self.browse_playlist_loading = false;
                    self.browse_playlist_error = error.unwrap_or_default();
                }
            }
            BgEvent::PlaylistUpdated { gen, playlist } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                let updated_name = playlist.name.clone();
                if let Some(existing) = self.playlists.iter_mut().find(|p| p.id == playlist.id) {
                    *existing = playlist.clone();
                }
                if self.selected_playlist_id == playlist.id {
                    self.selected_playlist_name = updated_name.clone();
                    self.editing_playlist_id = playlist.id.clone();
                    self.editing_playlist_name = updated_name.clone();
                    self.editing_playlist_note = playlist.description.clone();
                } else if self.editing_playlist_id == playlist.id {
                    self.cancel_edit_playlist();
                }
                if self.browse_playlist_id == playlist.id {
                    self.browse_playlist_name = updated_name.clone();
                    self.browse_playlist_desc = playlist.description.clone();
                }
                let msg = if self.is_english() {
                    format!("Playlist \"{updated_name}\" updated.")
                } else {
                    format!("Playlist \"{updated_name}\" diperbarui.")
                };
                self.show_toast(msg);
            }
            BgEvent::CollectionsRefreshed {
                gen,
                req_gen,
                playlists,
                favorites,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen
                    || req_gen != self.collections_refresh_gen
                    || self.collections_mutating
                {
                    return;
                }
                self.playlists = playlists;
                self.favorite_ids = favorites.iter().map(|t| t.id.clone()).collect();
                self.favorite_tracks = favorites;
                self.collections_selected_favs
                    .retain(|id| self.favorite_ids.contains(id));
                if !self.selected_playlist_id.is_empty() {
                    if let Some(pl) = self
                        .playlists
                        .iter()
                        .find(|p| p.id == self.selected_playlist_id)
                        .cloned()
                    {
                        self.selected_playlist_name = pl.name;
                    } else {
                        self.deselect_playlist_manage();
                    }
                }
                if !self.browse_playlist_id.is_empty()
                    && !self.playlists.iter().any(|p| p.id == self.browse_playlist_id)
                {
                    self.close_browse_playlist();
                }
            }
            BgEvent::CollectionsTracksRemoved {
                gen,
                playlist_id,
                removed_count,
                failed_count,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.collections_mutating = false;
                let en = self.is_english();
                if let Some(pid) = playlist_id {
                    if self.selected_playlist_id == pid {
                        let name = self.selected_playlist_name.clone();
                        self.open_playlist(pid.clone(), name);
                    }
                    if self.browse_playlist_id == pid {
                        if let Some(pl) = self.playlists.iter().find(|p| p.id == pid).cloned() {
                            self.open_browse_playlist(pl);
                        }
                    }
                    self.refresh_collections();
                    let msg = if failed_count > 0 {
                        if en {
                            format!("Removed {removed_count} track(s) ({failed_count} failed).")
                        } else {
                            format!("{removed_count} lagu dihapus ({failed_count} gagal).")
                        }
                    } else if en {
                        format!("Removed {removed_count} track(s) from playlist.")
                    } else {
                        format!("{removed_count} lagu dihapus dari playlist.")
                    };
                    self.show_toast(msg);
                } else {
                    self.refresh_collections();
                    let msg = if failed_count > 0 {
                        if en {
                            format!("Removed {removed_count} favorite(s) ({failed_count} failed).")
                        } else {
                            format!("{removed_count} favorit dihapus ({failed_count} gagal).")
                        }
                    } else if en {
                        format!("Removed {removed_count} track(s) from favorites.")
                    } else {
                        format!("{removed_count} lagu dihapus dari favorit.")
                    };
                    self.show_toast(msg);
                }
            }
            BgEvent::CoverReady { hash, path } => {
                self.cover_inflight.remove(&hash);
                self.cover_paths.insert(hash, path);
            }
            BgEvent::LyricsLoaded {
                gen,
                lines,
                plain,
                source,
            } => {
                if self.playback_gen.load(Ordering::SeqCst) == gen {
                    self.lyrics = lines;
                    self.plain_lyrics = plain;
                    self.lyrics_source = source;
                }
            }
            BgEvent::DownloadProgress {
                run_gen,
                track_id,
                status,
                pct,
                message,
            } => {
                if run_gen != self.download_run_gen || self.downloads_paused {
                    return;
                }
                if let Some(j) = self
                    .download_jobs
                    .iter_mut()
                    .find(|j| j.track.id == track_id)
                {
                    if j.status == DownloadStatus::Downloading {
                        j.status = status;
                        j.progress_pct = pct;
                        j.message = message;
                    }
                }
            }
            BgEvent::DownloadFinished {
                run_gen,
                track_id,
                ok,
                message,
            } => {
                if run_gen != self.download_run_gen {
                    return;
                }
                self.download_worker_active = false;
                self.download_active_track_id = None;
                self.download_active_abort = None;
                if let Some(j) = self
                    .download_jobs
                    .iter_mut()
                    .find(|j| j.track.id == track_id)
                {
                    if j.status != DownloadStatus::Cancelled {
                        j.status = if ok {
                            DownloadStatus::Done
                        } else {
                            DownloadStatus::Failed
                        };
                        j.progress_pct = if ok { 100 } else { j.progress_pct };
                        j.message = message;
                    }
                }
                if ok {
                    self.reload_offline_cache();
                }
                self.pump_download_queue();
            }
            BgEvent::UploadUpdate { gen, progress } => {
                if gen == self.upload_run_gen.load(Ordering::SeqCst) {
                    self.upload_progress = progress;
                    if self.upload_progress.is_none() {
                        self.upload_paused_all = false;
                    }
                }
            }
            BgEvent::UploadItemUpdate {
                gen,
                item_id,
                sent_bytes,
                total_bytes,
                stage,
                error,
            } => {
                if gen == self.upload_run_gen.load(Ordering::SeqCst) {
                    if let Some(item) = self.upload_queue.iter_mut().find(|u| u.id == item_id) {
                        let is_terminal_incoming =
                            matches!(stage.as_str(), "done" | "cancelled" | "failed");
                        let locally_cancelled = item.stage == "cancelled"
                            || item.cancel.load(Ordering::SeqCst);
                        let locally_paused = item.pause.load(Ordering::SeqCst);
                        // Guard against stale queued progress events overwriting terminal states
                        if item.stage == "done" {
                            return;
                        }
                        if locally_cancelled && !is_terminal_incoming {
                            return;
                        }
                        if locally_paused && matches!(stage.as_str(), "uploading" | "waiting") {
                            return;
                        }
                        item.sent_bytes = sent_bytes;
                        if total_bytes > 0 {
                            item.total_bytes = total_bytes;
                        }
                        if stage == "uploading" {
                            let now = Instant::now();
                            if let Some(prev_at) = item.speed_sample_at {
                                if sent_bytes < item.speed_sample_bytes {
                                    item.speed_sample_bytes = sent_bytes;
                                    item.speed_sample_at = Some(now);
                                    item.speed_bps = 0;
                                } else {
                                    let dt = now.duration_since(prev_at).as_secs_f64();
                                    if dt >= 0.35 && sent_bytes > item.speed_sample_bytes {
                                        let inst = ((sent_bytes - item.speed_sample_bytes) as f64 / dt) as u64;
                                        item.speed_bps = if item.speed_bps > 0 {
                                            ((item.speed_bps as f64 * 0.6) + (inst as f64 * 0.4)) as u64
                                        } else {
                                            inst
                                        };
                                        item.speed_sample_bytes = sent_bytes;
                                        item.speed_sample_at = Some(now);
                                    } else if dt >= 1.5 && sent_bytes == item.speed_sample_bytes {
                                        item.speed_bps = 0;
                                    }
                                }
                            } else {
                                item.speed_sample_bytes = sent_bytes;
                                item.speed_sample_at = Some(now);
                            }
                        } else {
                            item.speed_bps = 0;
                            item.speed_sample_at = None;
                            item.speed_sample_bytes = sent_bytes;
                        }
                        item.pct = if item.total_bytes > 0 {
                            ((sent_bytes * 100) / item.total_bytes).min(100) as u8
                        } else if stage == "done" {
                            100
                        } else {
                            item.pct
                        };
                        if let Some(err) = error {
                            item.error = err;
                        }
                        if is_terminal_incoming {
                            item.done_at = Some(Instant::now());
                        }
                        item.stage = stage;
                    }
                }
            }
            BgEvent::VaultMutated(msg) => {
                self.show_toast(msg);
                self.refresh_current_account();
            }
            BgEvent::LoginResult {
                ok,
                message,
                account,
            } => {
                self.login_busy = false;
                if ok {
                    if let Some(acct) = account {
                        self.reset_playback_and_account_state(cx);
                        self.expired_session_info = None;
                        self.login_is_add_account = false;
                        self.login_password_input.clear();
                        self.login_token_input.clear();
                        self.route = Route::Home;
                        self.sync_account(acct);
                        self.show_toast(message);
                    }
                } else {
                    self.login_error = message;
                }
            }
            BgEvent::ProfileUpdated {
                gen,
                account_id,
                user,
                avatar_change,
                from_avatar_action,
                toast,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                if from_avatar_action {
                    self.avatar_busy = false;
                }
                self.profile_username_input = user.username.clone();
                self.profile_display_input = user.display.clone();
                self.profile_bio_input = user.bio.clone();
                self.profile_email_input = user.email.clone();
                self.profile = Some(user);
                if let Some(change) = avatar_change {
                    match change {
                        Some(p) => {
                            self.avatar_path = Some(p.clone());
                            self.account_avatar_paths.insert(account_id, p);
                        }
                        None => {
                            self.avatar_path = None;
                            self.account_avatar_paths.remove(&account_id);
                        }
                    }
                }
                self.show_toast(toast);
            }
            BgEvent::AvatarActionFailed { gen, toast } => {
                if self.account_gen.load(Ordering::SeqCst) == gen {
                    self.avatar_busy = false;
                    self.show_toast(toast);
                }
            }
            BgEvent::EmailOtpActionDone {
                gen,
                account_id,
                user,
                clear_otp,
                toast,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                self.email_otp_busy = false;
                if clear_otp {
                    self.profile_email_otp_input.clear();
                }
                if let Some(u) = user {
                    self.profile_email_input = u.email.clone();
                    self.profile = Some(u);
                }
                self.show_toast(toast);
            }
            BgEvent::PasswordCodeSent {
                gen,
                masked_email,
                toast,
            } => {
                if self.account_gen.load(Ordering::SeqCst) == gen {
                    self.password_code_busy = false;
                    if let Some(m) = masked_email {
                        self.password_otp_sent_to = m;
                    }
                    self.show_toast(toast);
                }
            }
            BgEvent::UsernameCheckResult {
                gen,
                account_id,
                status,
                reason,
            } => {
                if self.account_id != account_id {
                    return;
                }
                if gen == 0 {
                    // Error dari submit_username_change
                    self.username_busy = false;
                    self.username_check_status = status.to_string();
                    self.username_check_reason = reason;
                    return;
                }
                if gen != self.username_check_gen.load(Ordering::SeqCst) {
                    return;
                }
                self.username_check_status = status.to_string();
                self.username_check_reason = reason;
            }
            BgEvent::UsernameChanged {
                gen,
                account_id,
                user,
                toast,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                self.username_busy = false;
                self.profile_username_input = user.username.clone();
                self.profile_username_password_input.clear();
                self.username_check_status = "unchanged".into();
                self.username_check_reason.clear();
                self.profile = Some(user);
                self.accounts = self.store.list_accounts().unwrap_or_default();
                self.show_toast(toast);
            }
            BgEvent::PasswordResetResult {
                gen,
                from_profile,
                ok,
                next_mode,
                info,
                error,
            } => {
                if gen != self.reset_gen {
                    return;
                }
                self.reset_busy = false;
                if from_profile {
                    self.profile_reset_mode = next_mode.to_string();
                } else {
                    self.login_reset_mode = next_mode.to_string();
                }
                self.reset_info = info.clone();
                self.reset_error = error;
                if ok && next_mode.is_empty() {
                    self.reset_code_input.clear();
                    self.reset_new_password_input.clear();
                    self.reset_confirm_password_input.clear();
                    self.login_password_input.clear();
                    self.login_error.clear();
                    if from_profile {
                        let own_email = self
                            .profile
                            .as_ref()
                            .map(|u| u.email.trim().to_string())
                            .unwrap_or_default();
                        if !own_email.is_empty()
                            && self
                                .reset_email_input
                                .trim()
                                .eq_ignore_ascii_case(&own_email)
                        {
                            self.sign_out_preserving_data(cx);
                        }
                    }
                    self.show_toast(info);
                }
            }
            BgEvent::PasswordChanged {
                gen,
                account_id,
                new_token,
                message,
            } => {
                let is_active = self.account_id == account_id
                    && self.account_gen.load(Ordering::SeqCst) == gen;
                if let Some(tok) = new_token {
                    let save_res = self.store.update_account_token(&account_id, &tok);
                    if let Ok(list) = self.store.list_accounts() {
                        self.accounts = list;
                    }
                    if let Err(_) = save_res {
                        let warn = if self.is_english() {
                            "Password updated, but failed to save the new session locally. You may need to sign in again after restarting."
                        } else {
                            "Kata sandi diperbarui, tetapi sesi baru gagal disimpan lokal. Kamu mungkin perlu masuk ulang setelah restart."
                        };
                        self.show_toast(warn.to_string());
                    } else if is_active {
                        self.show_toast(message);
                    }
                } else if is_active {
                    self.sign_out_preserving_data(cx);
                    self.show_toast(message);
                }
            }
            BgEvent::Toast(msg) => self.show_toast(msg),
            BgEvent::PlaybackError(err) => self.show_toast(err),
            BgEvent::StreamCacheStats(st) => {
                self.stream_cache_mb = st.bytes_used as f64 / (1024.0 * 1024.0);
                self.stream_cache_entries = st.entries;
            }
            BgEvent::BillingLoaded {
                gen,
                account_id,
                plans,
                channels,
                subscription,
                orders,
            } => {
                if self.billing_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                self.billing_loading = false;
                match plans {
                    Ok(p) => {
                        self.billing_plans = p;
                        self.billing_error.clear();
                    }
                    Err(e) => self.billing_error = e,
                }
                match channels {
                    Ok(list) => {
                        self.billing_channels_error.clear();
                        let still_valid = !self.billing_selected_channel.is_empty()
                            && list.iter().any(|c| c.code == self.billing_selected_channel);
                        if !still_valid {
                            self.billing_selected_channel = list
                                .first()
                                .map(|c| c.code.clone())
                                .unwrap_or_default();
                        }
                        self.billing_channels = list;
                    }
                    Err(e) => {
                        self.billing_channels.clear();
                        self.billing_selected_channel.clear();
                        self.billing_channels_error = e;
                    }
                }
                match subscription {
                    Ok(s) => {
                        self.billing_sub = Some(s);
                        self.billing_sub_error.clear();
                    }
                    Err(e) => {
                        self.billing_sub = None;
                        self.billing_sub_error = e;
                    }
                }
                self.billing_orders = orders;
            }
            BgEvent::BillingOrderUpdated {
                gen,
                account_id,
                expected_order_id,
                poll_seq,
                order,
                from_checkout,
                is_action,
                conflict_active_order,
            } => {
                if self.billing_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
                    return;
                }
                if from_checkout {
                    self.billing_submitting = false;
                } else {
                    if self.billing_poll_seq.load(Ordering::SeqCst) != poll_seq {
                        return;
                    }
                    if let Some(ref want_id) = expected_order_id {
                        if self.billing_order.as_ref().map(|o| o.id.as_str())
                            != Some(want_id.as_str())
                        {
                            return;
                        }
                    }
                    if is_action {
                        self.billing_submitting = false;
                    }
                }
                match order {
                    Ok(ord) => {
                        let prev_id = self
                            .billing_order
                            .as_ref()
                            .map(|o| o.id.clone())
                            .unwrap_or_default();
                        let prev_status = self
                            .billing_order
                            .as_ref()
                            .map(|o| o.status.clone())
                            .unwrap_or_default();
                        let cur_is_paid = prev_id == ord.id && prev_status == "paid";
                        // Jangan pernah menurunkan status terminal paid kembali ke pending.
                        if cur_is_paid && ord.status != "paid" {
                            return;
                        }
                        let became_paid = ord.status == "paid" && !cur_is_paid;
                        let reset_local_inputs =
                            from_checkout || is_action || prev_id != ord.id || prev_status != ord.status;
                        self.billing_error.clear();
                        if reset_local_inputs {
                            self.billing_confirm_cancel = false;
                            self.billing_payer_note_input = ord.payer_note.clone();
                        }
                        self.billing_poll_seq.fetch_add(1, Ordering::SeqCst);
                        self.upsert_billing_order(&ord);
                        self.cache_billing_qr(&ord);
                        self.billing_order = Some(ord);
                        if became_paid {
                            self.show_toast(if self.is_english() {
                                "Payment verified!"
                            } else {
                                "Pembayaran berhasil diverifikasi!"
                            });
                            self.refresh_current_account();
                        }
                    }
                    Err(e) => {
                        if from_checkout || is_action {
                            self.billing_error = e;
                            if let Some(active) = conflict_active_order {
                                self.upsert_billing_order(&active);
                                self.cache_billing_qr(&active);
                                self.billing_target = None;
                                self.billing_confirm_cancel = false;
                                self.billing_payer_note_input = active.payer_note.clone();
                                self.billing_order = Some(active);
                                self.poll_billing_order();
                            }
                        }
                    }
                }
            }
            BgEvent::UpdateCheckFinished {
                gen,
                channel,
                result: res,
            } => {
                let active_channel =
                    banksal_core::updater::UpdateChannel::parse(&self.settings.update_channel);
                if gen != self.update_check_gen || channel != active_channel {
                    return;
                }
                self.update_checking = false;
                let en = self.is_english();
                if res.status == banksal_core::updater::UpdateCheckStatus::UpdateAvailable {
                    if let Some(rel) = res.release.as_ref() {
                        if rel.tag_name != self.settings.skipped_update_tag {
                            self.show_toast(if en {
                                format!("Update available: {}", rel.tag_name)
                            } else {
                                format!("Pembaruan tersedia: {}", rel.tag_name)
                            });
                        }
                    }
                }
                self.update_check_result = Some(res);
            }
            BgEvent::UpdateDownloadProgress(prog) => {
                self.update_progress = prog;
            }
            BgEvent::UpdateDownloadFinished(res) => {
                self.update_downloading = false;
                if self.update_cancel_flag.load(Ordering::SeqCst) {
                    self.update_progress.stage = banksal_core::updater::DownloadStage::Idle;
                    return;
                }
                let en = self.is_english();
                match res {
                    Ok(path) => {
                        self.update_progress = banksal_core::updater::DownloadProgress {
                            stage: banksal_core::updater::DownloadStage::ReadyToInstall,
                            downloaded_bytes: self.update_progress.total_bytes,
                            total_bytes: self.update_progress.total_bytes,
                            message: String::new(),
                        };
                        self.audio.stop_and_release_sync();
                        match crate::updater_install::apply_verified_update(self.install_kind, &path)
                        {
                            Ok(crate::updater_install::InstallOutcome::RestartRequested) => {
                                self.should_quit = true;
                                cx.quit();
                            }
                            Ok(crate::updater_install::InstallOutcome::ExternalPackageReady {
                                command,
                                ..
                            }) => {
                                self.update_pkg_command = Some(command);
                                self.show_toast(if en {
                                    "Package verified. Install it using the shown command."
                                } else {
                                    "Paket terverifikasi. Pasang menggunakan perintah yang tampil."
                                });
                            }
                            Err(e) => {
                                self.show_toast(e);
                            }
                        }
                    }
                    Err(e) => {
                        self.update_progress.stage = banksal_core::updater::DownloadStage::Failed;
                        self.update_progress.message = e.clone();
                        self.show_toast(e);
                    }
                }
            }
            BgEvent::AnnouncementsLoaded {
                gen,
                account_id,
                result,
            } => {
                if gen != self.account_gen.load(Ordering::SeqCst) || account_id != self.account_id {
                    return;
                }
                self.announcements_loading = false;
                if let Ok(Some(resp)) = result {
                    let en = self.is_english();
                    if self.settings.announcement_notifications_enabled {
                        for ann in &resp.announcements {
                            if ann.is_read || ann.is_dismissed {
                                continue;
                            }
                            let already = self
                                .store
                                .has_notified_announcement(&account_id, ann.id, ann.updated_at)
                                .unwrap_or(false);
                            if !already {
                                let posted = crate::updater_install::send_os_notification(
                                    ann.localized_title(en),
                                    ann.localized_body(en),
                                );
                                if posted {
                                    let _ = self.store.mark_announcement_notified(
                                        &account_id,
                                        ann.id,
                                        ann.updated_at,
                                    );
                                }
                            }
                        }
                    }
                    self.announcement_unread = resp.unread_count;
                    self.announcements = resp.announcements;
                    self.announcements_account_id = account_id;
                }
            }
        }
    }

    pub fn request_update_channel(
        &mut self,
        target: banksal_core::updater::UpdateChannel,
        cx: &mut Context<Self>,
    ) {
        if self.update_downloading {
            self.show_toast(if self.is_english() {
                "Cancel the active download before switching channels."
            } else {
                "Batalkan unduhan aktif sebelum mengganti channel."
            });
            return;
        }
        let cur = banksal_core::updater::UpdateChannel::parse(&self.settings.update_channel);
        if cur == target {
            return;
        }
        self.pending_channel_switch = Some(target);
        cx.notify();
    }

    pub fn confirm_update_channel(
        &mut self,
        target: banksal_core::updater::UpdateChannel,
        cx: &mut Context<Self>,
    ) {
        if self.update_downloading {
            self.pending_channel_switch = None;
            return;
        }
        self.pending_channel_switch = None;
        self.settings.update_channel = target.as_str().to_string();
        self.settings.skipped_update_tag.clear();
        self.update_check_result = None;
        self.update_pkg_command = None;
        self.save_settings();
        self.check_for_updates(true, cx);
    }

    pub fn check_for_updates(&mut self, force: bool, cx: &mut Context<Self>) {
        self.update_check_gen = self.update_check_gen.wrapping_add(1);
        let gen = self.update_check_gen;
        self.update_checking = true;
        let store = self.store.clone();
        let tx = self.bg_tx.clone();
        let channel = banksal_core::updater::UpdateChannel::parse(&self.settings.update_channel);
        let target = self.install_kind.to_platform_target();
        let current_ver = option_env!("BANKSAL_PREVIEW_VERSION")
            .unwrap_or(env!("CARGO_PKG_VERSION"))
            .to_string();
        self.rt.spawn(async move {
            let res = banksal_core::updater::check_for_update(
                &store,
                channel,
                &current_ver,
                target,
                force,
            )
            .await;
            let _ = tx.send(BgEvent::UpdateCheckFinished {
                gen,
                channel,
                result: res,
            });
        });
        cx.notify();
    }

    pub fn start_update_download_and_install(&mut self, cx: &mut Context<Self>) {
        if self.update_downloading {
            return;
        }
        let Some(rel) = self
            .update_check_result
            .as_ref()
            .and_then(|r| r.release.clone())
        else {
            return;
        };
        self.update_downloading = true;
        self.update_pkg_command = None;
        self.update_cancel_flag.store(false, Ordering::SeqCst);
        let cancel = self.update_cancel_flag.clone();
        let tx = self.bg_tx.clone();
        let dest = crate::updater_install::update_cache_dir();
        let current_ver = env!("CARGO_PKG_VERSION").to_string();
        self.rt.spawn(async move {
            let mut last_sent = std::time::Instant::now()
                .checked_sub(Duration::from_secs(1))
                .unwrap_or_else(std::time::Instant::now);
            let tx_prog = tx.clone();
            let res = banksal_core::updater::download_and_verify_asset(
                &rel,
                &dest,
                &current_ver,
                &cancel,
                move |prog| {
                    let is_stage_boundary = !matches!(
                        prog.stage,
                        banksal_core::updater::DownloadStage::Downloading
                    );
                    if is_stage_boundary || last_sent.elapsed() >= Duration::from_millis(120) {
                        last_sent = std::time::Instant::now();
                        let _ = tx_prog.send(BgEvent::UpdateDownloadProgress(prog));
                    }
                },
            )
            .await
            .map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::UpdateDownloadFinished(res));
        });
        cx.notify();
    }

    pub fn cancel_update_download(&mut self, cx: &mut Context<Self>) {
        self.update_cancel_flag.store(true, Ordering::SeqCst);
        cx.notify();
    }

    pub fn skip_current_update_tag(&mut self, cx: &mut Context<Self>) {
        if let Some(tag) = self
            .update_check_result
            .as_ref()
            .and_then(|r| r.release.as_ref())
            .map(|rel| rel.tag_name.clone())
        {
            self.settings.skipped_update_tag = tag;
            self.save_settings();
            self.show_toast(if self.is_english() {
                "Skipped this release version."
            } else {
                "Versi rilis ini dilewati."
            });
            cx.notify();
        }
    }

    pub fn open_announcements(&mut self, cx: &mut Context<Self>) {
        self.announcements_open = true;
        self.refresh_announcements_bg();
        cx.notify();
    }

    pub fn refresh_announcements(&mut self, cx: &mut Context<Self>) {
        self.refresh_announcements_bg();
        cx.notify();
    }

    pub fn refresh_announcements_bg(&mut self) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        let gen = self.account_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        if account_id.is_empty() {
            return;
        }
        self.announcements_loading = true;
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            let result = cli
                .list_announcements(
                    banksal_core::announcements::ANNOUNCEMENT_PLATFORM_DESKTOP,
                    None,
                )
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::AnnouncementsLoaded {
                gen,
                account_id,
                result,
            });
        });
    }

    pub fn mark_announcement_read(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        for ann in &mut self.announcements {
            if ann.id == id && !ann.is_read {
                ann.is_read = true;
                self.announcement_unread = self.announcement_unread.saturating_sub(1);
            }
        }
        self.rt.spawn(async move {
            let _ = cli.mark_announcement_read(id).await;
        });
        cx.notify();
    }

    pub fn dismiss_announcement(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        for ann in &mut self.announcements {
            if ann.id == id {
                if !ann.is_read {
                    ann.is_read = true;
                    self.announcement_unread = self.announcement_unread.saturating_sub(1);
                }
                ann.is_dismissed = true;
            }
        }
        self.rt.spawn(async move {
            let _ = cli.dismiss_announcement(id).await;
        });
        cx.notify();
    }

    pub fn complete_welcome(&mut self, start_tour: bool, cx: &mut Context<Self>) {
        self.welcome_open = false;
        self.settings.onboarding_completed = true;
        self.settings.guide_version = crate::views::onboarding::CURRENT_GUIDE_VERSION;
        self.save_settings();
        if start_tour {
            self.open_current_page_guide(cx);
        } else {
            cx.notify();
        }
    }

    pub fn open_current_page_guide(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = crate::views::onboarding::route_guide_key(self.route) {
            self.active_guide_page = Some(key.to_string());
            cx.notify();
        }
    }

    pub fn dismiss_page_guide(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.settings.seen_page_guides.iter().any(|k| k == key) {
            self.settings.seen_page_guides.push(key.to_string());
            self.save_settings();
        }
        self.active_guide_page = None;
        cx.notify();
    }

    pub fn replay_welcome_and_guides(&mut self, cx: &mut Context<Self>) {
        self.settings.onboarding_completed = false;
        self.settings.seen_page_guides.clear();
        self.save_settings();
        self.welcome_step = 0;
        self.welcome_open = true;
        cx.notify();
    }

    fn upsert_billing_order(&mut self, ord: &banksal_core::BillingOrder) {
        if let Some(existing) = self.billing_orders.iter_mut().find(|o| o.id == ord.id) {
            *existing = ord.clone();
        } else {
            self.billing_orders.insert(0, ord.clone());
        }
    }

    pub fn cache_billing_qr(&mut self, ord: &banksal_core::BillingOrder) {
        let Some(ref inst) = ord.instrument else {
            self.billing_qr_cache = None;
            return;
        };
        if inst.kind != "qris" || inst.qr_string.trim().is_empty() {
            self.billing_qr_cache = None;
            return;
        }
        if let Some((ref cached_payload, _)) = self.billing_qr_cache {
            if cached_payload == &inst.qr_string {
                return;
            }
        }
        self.billing_qr_cache =
            build_qr_render_image(&inst.qr_string).map(|img| (inst.qr_string.clone(), img));
    }

    pub fn open_existing_billing_order(&mut self, ord: banksal_core::BillingOrder) {
        self.billing_error.clear();
        self.billing_target = None;
        self.billing_submitting = false;
        self.billing_confirm_cancel = false;
        self.billing_payer_note_input = ord.payer_note.clone();
        self.billing_last_poll_at = Some(Instant::now());
        self.cache_billing_qr(&ord);
        self.billing_order = Some(ord);
        self.poll_billing_order();
    }

    pub fn active_billing_order(&self) -> Option<banksal_core::BillingOrder> {
        self.billing_orders
            .iter()
            .find(|o| {
                o.status == "creating"
                    || o.status == "pending"
                    || o.status == "awaiting_verification"
            })
            .cloned()
    }

    pub fn billing_plan_relation(&self, plan: &banksal_core::BillingPlan) -> &'static str {
        let Some(ref sub_resp) = self.billing_sub else {
            return "new";
        };
        if sub_resp.is_owner {
            return "new";
        }
        let Some(ref sub) = sub_resp.subscription else {
            return "new";
        };
        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let active_paid = (sub.status == "active"
            && (sub.current_period_end > now_sec || sub.grace_until > now_sec))
            || (sub.status == "grace" && sub.grace_until > now_sec);
        if !active_paid {
            return "new";
        }
        let cur_slug = sub.tier_slug.to_ascii_lowercase();
        let target_slug = plan.slug.to_ascii_lowercase();
        if cur_slug == target_slug {
            return "renew";
        }
        let cur_sort = sub_resp.tier_sort_order;
        let cur_monthly = if sub_resp.tier_price_monthly_idr > 0 {
            Some(sub_resp.tier_price_monthly_idr)
        } else {
            self.billing_plans
                .plans
                .iter()
                .find(|p| p.slug.eq_ignore_ascii_case(&cur_slug))
                .map(|p| p.price_monthly_idr)
        };
        let is_lower = plan.sort_order < cur_sort
            || (plan.sort_order == cur_sort
                && cur_monthly
                    .map(|price| plan.price_monthly_idr < price)
                    .unwrap_or(false));
        if is_lower {
            "blocked_downgrade"
        } else {
            "upgrade"
        }
    }

    pub fn open_billing(&mut self) {
        self.route = Route::Billing;
        self.billing_target = None;
        self.billing_order = None;
        self.billing_qr_cache = None;
        self.billing_confirm_cancel = false;
        self.billing_payer_note_input.clear();
        self.billing_submitting = false;
        self.billing_poll_seq.fetch_add(1, Ordering::SeqCst);
        self.billing_error.clear();
        self.billing_channels_error.clear();
        self.billing_sub_error.clear();
        if self.billing_email_input.is_empty() {
            if let Some(ref u) = self.profile {
                self.billing_email_input = u.email.clone();
            }
        }
        self.load_billing_data();
    }

    pub fn load_billing_data(&mut self) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        let gen = self.billing_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.billing_poll_seq.fetch_add(1, Ordering::SeqCst);
        self.billing_submitting = false;
        let account_gen = self.account_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        self.billing_loading = true;
        self.billing_error.clear();
        self.billing_channels_error.clear();
        self.billing_sub_error.clear();
        self.rt.spawn(async move {
            let plans_res = cli.billing_plans().await;
            let channels_res = cli.billing_channels().await;
            let sub_res = cli.billing_subscription().await;
            let orders_res = cli.billing_orders().await;
            if plans_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || channels_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || sub_res.as_ref().err().is_some_and(|e| e.is_session_expired())
                || orders_res.as_ref().err().is_some_and(|e| e.is_session_expired())
            {
                let _ = tx.send(BgEvent::SessionExpired {
                    gen: account_gen,
                    account_id,
                });
                return;
            }
            let plans = plans_res.map_err(|e| e.user_message(en));
            let channels = channels_res
                .map(|r| r.channels)
                .map_err(|e| e.user_message(en));
            let subscription = sub_res.map_err(|e| e.user_message(en));
            let orders = orders_res.unwrap_or_default();
            let _ = tx.send(BgEvent::BillingLoaded {
                gen,
                account_id,
                plans,
                channels,
                subscription,
                orders,
            });
        });
    }

    pub fn submit_billing_checkout(&mut self) {
        if self.billing_submitting {
            return;
        }
        let Some(target) = self.billing_target.clone() else {
            return;
        };
        let Some(cli) = self.client.clone() else {
            return;
        };
        let channel = self.billing_selected_channel.trim().to_string();
        let is_qris_manual = channel == "qris_manual";
        let mobile = self.billing_mobile_input.trim().to_string();
        let email = self.billing_email_input.trim().to_string();
        let cashtag = self.billing_cashtag_input.trim().to_string();
        let en = self.is_english();
        let channel_valid = !channel.is_empty()
            && self.billing_channels.iter().any(|c| c.code == channel);
        if !channel_valid || (!is_qris_manual && mobile.is_empty()) {
            self.billing_error = if en {
                if is_qris_manual {
                    "Select an available payment method."
                } else {
                    "Select an available payment method and enter your phone number."
                }
            } else if is_qris_manual {
                "Pilih metode pembayaran yang aktif."
            } else {
                "Pilih metode pembayaran yang aktif dan masukkan nomor telepon."
            }
            .into();
            return;
        }
        let gen = self.billing_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let poll_seq = self.billing_poll_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.bg_tx.clone();
        self.billing_submitting = true;
        self.billing_error.clear();
        self.billing_last_poll_at = Some(Instant::now());
        let input = banksal_core::BillingCheckoutInput {
            kind: target.kind,
            tier_slug: target.tier_slug,
            billing_period: target.billing_period,
            amount_idr: Some(target.amount_idr),
            channel_code: channel.clone(),
            mobile: if mobile.is_empty() {
                None
            } else {
                Some(mobile)
            },
            email: if email.is_empty() { None } else { Some(email) },
            cashtag: if channel == "ewallet/jenius" && !cashtag.is_empty() {
                Some(cashtag)
            } else {
                None
            },
        };
        self.rt.spawn(async move {
            let raw_res = cli.billing_checkout(&input).await;
            let mut conflict_active_order = None;
            let res = match raw_res {
                Ok(ord) => Ok(ord),
                Err(err) => {
                    if let banksal_core::ApiError::Http {
                        status,
                        ref code,
                        ..
                    } = err
                    {
                        if status.as_u16() == 409
                            && code.as_deref() == Some("active order exists")
                        {
                            conflict_active_order = cli.billing_orders().await.ok().and_then(|list| {
                                list.into_iter().find(|o| {
                                    o.status == "creating"
                                        || o.status == "pending"
                                        || o.status == "awaiting_verification"
                                })
                            });
                        }
                    }
                    Err(err.user_message(en))
                }
            };
            let _ = tx.send(BgEvent::BillingOrderUpdated {
                gen,
                account_id,
                expected_order_id: None,
                poll_seq,
                order: res,
                from_checkout: true,
                is_action: false,
                conflict_active_order,
            });
        });
    }

    pub fn confirm_billing_order(&mut self) {
        if self.billing_submitting {
            return;
        }
        let Some(ord) = self.billing_order.clone() else {
            return;
        };
        let Some(cli) = self.client.clone() else {
            return;
        };
        let gen = self.billing_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let order_id = ord.id.clone();
        let note = self.billing_payer_note_input.trim().to_string();
        let poll_seq = self.billing_poll_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        self.billing_submitting = true;
        self.billing_error.clear();
        self.billing_last_poll_at = Some(Instant::now());
        self.rt.spawn(async move {
            let res = cli
                .billing_confirm(&order_id, &note)
                .await
                .map_err(|e| e.user_message(en));
            let _ = tx.send(BgEvent::BillingOrderUpdated {
                gen,
                account_id,
                expected_order_id: Some(order_id),
                poll_seq,
                order: res,
                from_checkout: false,
                is_action: true,
                conflict_active_order: None,
            });
        });
    }

    pub fn cancel_billing_order(&mut self) {
        if self.billing_submitting {
            return;
        }
        let Some(ord) = self.billing_order.clone() else {
            return;
        };
        let Some(cli) = self.client.clone() else {
            return;
        };
        let gen = self.billing_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let order_id = ord.id.clone();
        let poll_seq = self.billing_poll_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        self.billing_submitting = true;
        self.billing_error.clear();
        self.billing_confirm_cancel = false;
        self.rt.spawn(async move {
            let res = cli
                .billing_cancel(&order_id)
                .await
                .map_err(|e| e.user_message(en));
            let _ = tx.send(BgEvent::BillingOrderUpdated {
                gen,
                account_id,
                expected_order_id: Some(order_id),
                poll_seq,
                order: res,
                from_checkout: false,
                is_action: true,
                conflict_active_order: None,
            });
        });
    }

    pub fn save_billing_qris_png(&mut self) {
        let Some(ord) = self.billing_order.clone() else {
            return;
        };
        let Some(inst) = ord.instrument.as_ref() else {
            return;
        };
        if inst.qr_string.trim().is_empty() {
            return;
        }
        let en = self.is_english();
        let Some(img) = build_qr_rgba_image(&inst.qr_string, 560) else {
            self.show_toast(if en {
                "Failed to generate QRIS image."
            } else {
                "Gagal membuat gambar QRIS."
            });
            return;
        };
        let base_dir = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(std::path::PathBuf::from)
            .map(|p| {
                let dl = p.join("Downloads");
                if dl.is_dir() {
                    dl
                } else {
                    p
                }
            })
            .unwrap_or_else(std::env::temp_dir);
        let safe_id: String = ord
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let path = base_dir.join(format!("banksal-qris-{safe_id}.png"));
        match img.save(&path) {
            Ok(()) => {
                self.show_toast(if en {
                    format!("Saved QRIS to {}", path.display())
                } else {
                    format!("QRIS disimpan ke {}", path.display())
                });
            }
            Err(e) => {
                self.show_toast(if en {
                    format!("Failed to save QRIS: {e}")
                } else {
                    format!("Gagal menyimpan QRIS: {e}")
                });
            }
        }
    }

    pub fn poll_billing_order(&mut self) {
        let Some(ord) = self.billing_order.clone() else {
            return;
        };
        let Some(cli) = self.client.clone() else {
            return;
        };
        let gen = self.billing_gen.load(Ordering::SeqCst);
        let account_id = self.account_id.clone();
        let order_id = ord.id.clone();
        let poll_seq = self.billing_poll_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        self.billing_last_poll_at = Some(Instant::now());
        self.rt.spawn(async move {
            let res = cli
                .billing_order(&order_id)
                .await
                .map_err(|e| e.user_message(en));
            let _ = tx.send(BgEvent::BillingOrderUpdated {
                gen,
                account_id,
                expected_order_id: Some(order_id),
                poll_seq,
                order: res,
                from_checkout: false,
                is_action: false,
                conflict_active_order: None,
            });
        });
    }

    fn recompute_home_hires(&mut self) {
        let mut hires: Vec<PlayerTrack> = self
            .library_tracks
            .iter()
            .chain(self.local_tracks.iter())
            .filter(|t| t.is_hi_res())
            .take(16)
            .cloned()
            .collect();
        if hires.is_empty() {
            hires = self.library_tracks.iter().take(10).cloned().collect();
        }
        self.home_hires_tracks = hires;
    }

    // ─── Filtered Views Helpers ──────────────────────────────────────────────────

    pub fn track_matches_quality_filter(&self, t: &PlayerTrack) -> bool {
        match (self.browse_lossless_filter, self.browse_hi_res_only) {
            (false, false) => true,
            (true, true) => t.is_lossless(),
            (true, false) => t.is_lossless() && !t.is_hi_res(),
            (false, true) => t.is_hi_res(),
        }
    }

    pub fn filtered_albums(&self) -> Vec<AlbumSummary> {
        let q = self.browse_search.trim().to_lowercase();
        let mut out: Vec<AlbumSummary> = match self.browse_scope.as_str() {
            "local" => self.local_albums.clone(),
            "global" => self
                .albums
                .iter()
                .filter(|a| {
                    a.scope == "global"
                        || a.scope.is_empty()
                        || a.scope == "mixed"
                        || self
                            .library_tracks
                            .iter()
                            .any(|t| t.is_public_vault() && track_matches_album(t, a))
                })
                .cloned()
                .collect(),
            "personal" => self
                .albums
                .iter()
                .filter(|a| self.vault_tracks.iter().any(|t| track_matches_album(t, a)))
                .cloned()
                .collect(),
            _ => {
                let mut all = self.albums.clone();
                all.extend(self.local_albums.iter().cloned());
                all
            }
        };
        let scoped_tracks: Vec<&PlayerTrack> = match self.browse_scope.as_str() {
            "local" => self.local_tracks.iter().collect(),
            "global" => self
                .library_tracks
                .iter()
                .filter(|t| t.scope == "global" || t.scope.is_empty() || t.is_public_vault())
                .collect(),
            "personal" => self.vault_tracks.iter().collect(),
            _ => self
                .library_tracks
                .iter()
                .chain(self.vault_tracks.iter())
                .chain(self.local_tracks.iter())
                .collect(),
        };
        if self.browse_lossless_filter || self.browse_hi_res_only {
            out.retain(|a| {
                scoped_tracks
                    .iter()
                    .any(|t| track_matches_album(t, a) && self.track_matches_quality_filter(t))
            });
        }
        if !q.is_empty() {
            out.retain(|a| {
                a.album.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q)
            });
        }
        match self.browse_sort.as_str() {
            "recent" => {
                let mut added_map: HashMap<(String, String), i64> = HashMap::new();
                for t in &scoped_tracks {
                    let alb_key = if t.album.trim().is_empty() {
                        if t.scope == "local" {
                            "single lokal".to_string()
                        } else {
                            "single / tanpa album".to_string()
                        }
                    } else {
                        t.album.trim().to_lowercase()
                    };
                    let art_key = if !t.album_artist.trim().is_empty() {
                        t.album_artist.trim().to_lowercase()
                    } else {
                        t.artist.trim().to_lowercase()
                    };
                    for k in [
                        (art_key, alb_key.clone()),
                        (t.artist.trim().to_lowercase(), alb_key),
                    ] {
                        let entry = added_map.entry(k).or_insert(0);
                        if t.added_at > *entry {
                            *entry = t.added_at;
                        }
                    }
                }
                out.sort_by(|a, b| {
                    let ta = a.added_at.max(
                        added_map
                            .get(&(
                                a.artist.trim().to_lowercase(),
                                a.album.trim().to_lowercase(),
                            ))
                            .copied()
                            .unwrap_or(0),
                    );
                    let tb = b.added_at.max(
                        added_map
                            .get(&(
                                b.artist.trim().to_lowercase(),
                                b.album.trim().to_lowercase(),
                            ))
                            .copied()
                            .unwrap_or(0),
                    );
                    tb.cmp(&ta)
                        .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                });
            }
            "title" => out.sort_by(|a, b| a.album.to_lowercase().cmp(&b.album.to_lowercase())),
            "artist" => out.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
            "quality" => {
                let mut rank_map: HashMap<(String, String), u8> = HashMap::new();
                for t in &scoped_tracks {
                    let r = if t.is_hi_res() {
                        2u8
                    } else if t.is_lossless() {
                        1u8
                    } else {
                        0u8
                    };
                    let alb_key = if t.album.trim().is_empty() {
                        if t.scope == "local" {
                            "single lokal".to_string()
                        } else {
                            "single / tanpa album".to_string()
                        }
                    } else {
                        t.album.trim().to_lowercase()
                    };
                    let art_key = if !t.album_artist.trim().is_empty() {
                        t.album_artist.trim().to_lowercase()
                    } else {
                        t.artist.trim().to_lowercase()
                    };
                    for k in [
                        (art_key, alb_key.clone()),
                        (t.artist.trim().to_lowercase(), alb_key),
                    ] {
                        let entry = rank_map.entry(k).or_insert(0);
                        if r > *entry {
                            *entry = r;
                        }
                    }
                }
                out.sort_by(|a, b| {
                    let ra = rank_map
                        .get(&(
                            a.artist.trim().to_lowercase(),
                            a.album.trim().to_lowercase(),
                        ))
                        .copied()
                        .unwrap_or(0);
                    let rb = rank_map
                        .get(&(
                            b.artist.trim().to_lowercase(),
                            b.album.trim().to_lowercase(),
                        ))
                        .copied()
                        .unwrap_or(0);
                    rb.cmp(&ra)
                        .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                });
            }
            _ => {}
        }
        out
    }

    pub fn filtered_tracks(&self) -> Vec<PlayerTrack> {
        let q = self.browse_search.trim().to_lowercase();
        let mut out: Vec<PlayerTrack> = match self.browse_scope.as_str() {
            "collections" => {
                if self.browse_collection_tab == "favorites" {
                    self.favorite_tracks.clone()
                } else if !self.browse_playlist_id.is_empty() {
                    self.browse_playlist_tracks.clone()
                } else {
                    Vec::new()
                }
            }
            "local" => self.local_tracks.clone(),
            "global" => self
                .library_tracks
                .iter()
                .filter(|t| t.scope == "global" || t.scope.is_empty() || t.is_public_vault())
                .cloned()
                .collect(),
            "personal" => self.vault_tracks.clone(),
            _ => {
                let mut all = self.library_tracks.clone();
                all.extend(self.local_tracks.iter().cloned());
                all
            }
        };
        if self.browse_lossless_filter || self.browse_hi_res_only {
            out.retain(|t| self.track_matches_quality_filter(t));
        }
        if !q.is_empty() {
            out.retain(|t| {
                t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            });
        }
        match self.browse_sort.as_str() {
            "recent" => out.sort_by(|a, b| {
                b.added_at
                    .cmp(&a.added_at)
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }),
            "title" => out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            "artist" => out.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
            "quality" => out.sort_by(|a, b| {
                (b.is_hi_res(), b.is_lossless(), b.bit_depth, b.sample_rate)
                    .cmp(&(a.is_hi_res(), a.is_lossless(), a.bit_depth, a.sample_rate))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }),
            _ => {}
        }
        out
    }
}

// ─── Utility Functions ───────────────────────────────────────────────────────────

fn language_is_english(setting: &str) -> bool {
    let norm = setting.trim().to_ascii_lowercase();
    if norm == "id" || norm == "in" || norm == "indonesian" {
        return false;
    }
    if norm == "en" || norm == "english" {
        return true;
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let v = val.trim().to_ascii_lowercase();
            if v.is_empty() || v == "c" || v == "posix" {
                continue;
            }
            return !(v == "id"
                || v == "in"
                || v.starts_with("id_")
                || v.starts_with("id-")
                || v.starts_with("in_")
                || v.starts_with("in-"));
        }
    }
    true
}

/// Mencocokkan track terhadap ringkasan album (mendukung album_artist kompilasi, beda kapitalisasi,
/// serta track tanpa tag album yang dikelompokkan sebagai `"Single / Tanpa Album"` atau `"Single Lokal"`).
pub fn track_matches_album(t: &PlayerTrack, album: &AlbumSummary) -> bool {
    let want_alb = album.album.trim();
    let alb_ok = if want_alb.eq_ignore_ascii_case("Single / Tanpa Album")
        || want_alb.eq_ignore_ascii_case("Single Lokal")
    {
        t.album.trim().is_empty() || t.album.trim().eq_ignore_ascii_case(want_alb)
    } else {
        t.album.trim().to_lowercase() == want_alb.to_lowercase()
    };
    if !alb_ok {
        return false;
    }
    let want_art = album.artist.trim().to_lowercase();
    t.artist.trim().to_lowercase() == want_art
        || (!t.album_artist.trim().is_empty() && t.album_artist.trim().to_lowercase() == want_art)
}

/// Offset zona waktu lokal terhadap UTC dalam menit (contoh: WIB = +420).
#[cfg(unix)]
pub fn local_tz_offset_minutes() -> i32 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return 0;
        }
        ((tm.tm_gmtoff / 60) as i32).clamp(-720, 840)
    }
}

#[cfg(target_os = "windows")]
pub fn local_tz_offset_minutes() -> i32 {
    #[repr(C)]
    struct SystemTimeWin {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTimeWin,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTimeWin,
        daylight_bias: i32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTimeZoneInformation(lp_time_zone_information: *mut TimeZoneInformation) -> u32;
    }
    const TIME_ZONE_ID_STANDARD: u32 = 1;
    const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
    let mut tzi: TimeZoneInformation = unsafe { std::mem::zeroed() };
    let mode = unsafe { GetTimeZoneInformation(&mut tzi) };
    if mode == u32::MAX {
        return 0;
    }
    let bias = match mode {
        TIME_ZONE_ID_DAYLIGHT => tzi.bias.saturating_add(tzi.daylight_bias),
        TIME_ZONE_ID_STANDARD => tzi.bias.saturating_add(tzi.standard_bias),
        _ => tzi.bias,
    };
    (-bias).clamp(-720, 840)
}

#[cfg(not(any(unix, target_os = "windows")))]
pub fn local_tz_offset_minutes() -> i32 {
    0
}

fn sanitize_iana_tz(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches(':');
    let stripped = trimmed
        .strip_prefix("posix/")
        .or_else(|| trimmed.strip_prefix("right/"))
        .unwrap_or(trimmed);
    if stripped.is_empty()
        || stripped.len() > 64
        || !stripped.contains('/')
        || stripped.contains("..")
        || !stripped
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'+'))
    {
        return None;
    }
    Some(stripped.to_string())
}

/// Mendeteksi identitas zona waktu IANA klien (mis. "Asia/Jakarta", "America/New_York")
/// tanpa dependensi tambahan agar backend dapat melakukan pengelompokan sadar DST.
pub fn local_iana_timezone() -> Option<String> {
    if let Ok(tz) = std::env::var("TZ") {
        if let Some(valid) = sanitize_iana_tz(&tz) {
            return Some(valid);
        }
    }
    #[cfg(unix)]
    {
        if let Ok(target) = std::fs::canonicalize("/etc/localtime") {
            let s = target.to_string_lossy();
            if let Some((_, rest)) = s.rsplit_once("/zoneinfo/") {
                if let Some(valid) = sanitize_iana_tz(rest) {
                    return Some(valid);
                }
            }
        }
        if let Ok(contents) = std::fs::read_to_string("/etc/timezone") {
            if let Some(valid) = sanitize_iana_tz(&contents) {
                return Some(valid);
            }
        }
    }
    None
}

pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (day as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

pub fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// 0 = Minggu/Sun, 1 = Senin/Mon, ..., 6 = Sabtu/Sat
pub fn weekday_from_days(days_since_epoch: i64) -> usize {
    (days_since_epoch + 4).rem_euclid(7) as usize
}

fn current_avatar_gen(gens: &std::sync::Mutex<HashMap<String, u64>>, account_id: &str) -> u64 {
    gens.lock()
        .ok()
        .and_then(|m| m.get(account_id).copied())
        .unwrap_or(0)
}

fn bump_avatar_gen(gens: &std::sync::Mutex<HashMap<String, u64>>, account_id: &str) -> u64 {
    if let Ok(mut m) = gens.lock() {
        let e = m.entry(account_id.to_string()).or_insert(0);
        *e = e.wrapping_add(1);
        *e
    } else {
        0
    }
}

/// Konversi satu timestamp Unix (detik) menjadi `(year, month, day, hour)` lokal
/// menggunakan aturan DST historis OS pada waktu tersebut.
#[cfg(unix)]
pub fn local_calendar_parts(unix_secs: i64) -> Option<(i64, u32, u32, u32)> {
    unsafe {
        let ts = unix_secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&ts, &mut tm).is_null() {
            return None;
        }
        Some((
            (tm.tm_year as i64) + 1900,
            (tm.tm_mon as u32) + 1,
            tm.tm_mday as u32,
            tm.tm_hour as u32,
        ))
    }
}

#[cfg(target_os = "windows")]
pub fn local_calendar_parts(unix_secs: i64) -> Option<(i64, u32, u32, u32)> {
    #[repr(C)]
    struct SystemTimeWin {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTimeWin,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTimeWin,
        daylight_bias: i32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTimeZoneInformationForYear(
            w_year: u16,
            pdtzi: *const std::ffi::c_void,
            ptzi: *mut TimeZoneInformation,
        ) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            lp_time_zone_information: *const TimeZoneInformation,
            lp_universal_time: *const SystemTimeWin,
            lp_local_time: *mut SystemTimeWin,
        ) -> i32;
    }
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    if !(1601..=30827).contains(&y) {
        return None;
    }
    let utc_st = SystemTimeWin {
        w_year: y as u16,
        w_month: m as u16,
        w_day_of_week: weekday_from_days(days) as u16,
        w_day: d as u16,
        w_hour: (rem / 3600) as u16,
        w_minute: ((rem % 3600) / 60) as u16,
        w_second: (rem % 60) as u16,
        w_milliseconds: 0,
    };
    let mut tzi: TimeZoneInformation = unsafe { std::mem::zeroed() };
    let tzi_ptr =
        if unsafe { GetTimeZoneInformationForYear(y as u16, std::ptr::null(), &mut tzi) } != 0 {
            &tzi as *const TimeZoneInformation
        } else {
            std::ptr::null()
        };
    let mut local_st: SystemTimeWin = unsafe { std::mem::zeroed() };
    if unsafe { SystemTimeToTzSpecificLocalTime(tzi_ptr, &utc_st, &mut local_st) } == 0 {
        return None;
    }
    Some((
        local_st.w_year as i64,
        local_st.w_month as u32,
        local_st.w_day as u32,
        local_st.w_hour as u32,
    ))
}

#[cfg(not(any(unix, target_os = "windows")))]
pub fn local_calendar_parts(_unix_secs: i64) -> Option<(i64, u32, u32, u32)> {
    None
}

fn fixed_offset_calendar_parts(unix_secs: i64, tz_offset_min: i32) -> (i64, u32, u32, u32) {
    let tz_sec = (tz_offset_min.clamp(-720, 840) as i64) * 60;
    let local = unix_secs + tz_sec;
    let days = local.div_euclid(86_400);
    let hour = local.rem_euclid(86_400).div_euclid(3600) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, hour)
}

/// Membuat deret bucket kosong (zero-filled) untuk periode day/week/month/year.
pub fn empty_chart_series(
    period: &str,
    tz_offset_min: i32,
    now_unix_secs: i64,
) -> Vec<ListeningChartPoint> {
    let to_local = |ts: i64| {
        local_calendar_parts(ts).unwrap_or_else(|| fixed_offset_calendar_parts(ts, tz_offset_min))
    };
    compute_chart_series_from_history_with(&[], period, now_unix_secs, to_local)
}

/// Menghitung seri grafik harian/mingguan/bulanan/tahunan langsung dari riwayat pemutaran
/// sebagai fallback saat server belum menyediakan `series` pada `/api/v1/me/stats`.
/// Memakai aturan zona waktu/DST OS pada tiap timestamp historis (jatuh ke `tz_offset_min`
/// bila API OS tidak tersedia).
pub fn compute_chart_series_from_history(
    items: &[HistoryItem],
    period: &str,
    tz_offset_min: i32,
    now_unix_secs: i64,
) -> Vec<ListeningChartPoint> {
    let to_local = |ts: i64| {
        local_calendar_parts(ts).unwrap_or_else(|| fixed_offset_calendar_parts(ts, tz_offset_min))
    };
    compute_chart_series_from_history_with(items, period, now_unix_secs, to_local)
}

pub fn compute_chart_series_from_history_with<F>(
    items: &[HistoryItem],
    period: &str,
    now_unix_secs: i64,
    to_local: F,
) -> Vec<ListeningChartPoint>
where
    F: Fn(i64) -> (i64, u32, u32, u32),
{
    let (now_y, now_m, now_d, _) = to_local(now_unix_secs);
    let today = days_from_civil(now_y, now_m, now_d);
    let mut series: Vec<ListeningChartPoint> = Vec::new();
    let mut index_by_key: HashMap<String, usize> = HashMap::new();

    match period {
        "day" => {
            for hour in 0..24_u32 {
                let key = format!("{now_y:04}-{now_m:02}-{now_d:02}T{hour:02}");
                let label = format!("{hour:02}");
                index_by_key.insert(key.clone(), series.len());
                series.push(ListeningChartPoint {
                    key,
                    label,
                    plays: 0,
                    listen_ms: 0,
                    hires_plays: 0,
                    hires_listen_ms: 0,
                });
            }
            for h in items {
                let (y, m, d, hour) = to_local(h.played_at);
                if y != now_y || m != now_m || d != now_d {
                    continue;
                }
                let key = format!("{y:04}-{m:02}-{d:02}T{hour:02}");
                if let Some(&idx) = index_by_key.get(&key) {
                    let dur = if h.duration_played_ms > 0 {
                        h.duration_played_ms
                    } else {
                        h.track.duration_ms.max(0)
                    };
                    series[idx].plays += 1;
                    series[idx].listen_ms += dur;
                    if h.track.is_hi_res() {
                        series[idx].hires_plays += 1;
                        series[idx].hires_listen_ms += dur;
                    }
                }
            }
        }
        "month" => {
            for i in 0..30_i64 {
                let day = today - 29 + i;
                let (y, m, d) = civil_from_days(day);
                let key = format!("{y:04}-{m:02}-{d:02}");
                let label = format!("{d:02}/{m:02}");
                index_by_key.insert(key.clone(), series.len());
                series.push(ListeningChartPoint {
                    key,
                    label,
                    plays: 0,
                    listen_ms: 0,
                    hires_plays: 0,
                    hires_listen_ms: 0,
                });
            }
            for h in items {
                let (y, m, d, _) = to_local(h.played_at);
                let key = format!("{y:04}-{m:02}-{d:02}");
                if let Some(&idx) = index_by_key.get(&key) {
                    let dur = if h.duration_played_ms > 0 {
                        h.duration_played_ms
                    } else {
                        h.track.duration_ms.max(0)
                    };
                    series[idx].plays += 1;
                    series[idx].listen_ms += dur;
                    if h.track.is_hi_res() {
                        series[idx].hires_plays += 1;
                        series[idx].hires_listen_ms += dur;
                    }
                }
            }
        }
        "year" => {
            let cur_abs_month = now_y * 12 + (now_m as i64 - 1);
            for i in 0..12_i64 {
                let abs_m = cur_abs_month - 11 + i;
                let y = abs_m.div_euclid(12);
                let m = (abs_m.rem_euclid(12) + 1) as u32;
                let key = format!("{y:04}-{m:02}");
                let label = format!("{m:02}/{:02}", y.rem_euclid(100));
                index_by_key.insert(key.clone(), series.len());
                series.push(ListeningChartPoint {
                    key,
                    label,
                    plays: 0,
                    listen_ms: 0,
                    hires_plays: 0,
                    hires_listen_ms: 0,
                });
            }
            for h in items {
                let (y, m, _, _) = to_local(h.played_at);
                let key = format!("{y:04}-{m:02}");
                if let Some(&idx) = index_by_key.get(&key) {
                    let dur = if h.duration_played_ms > 0 {
                        h.duration_played_ms
                    } else {
                        h.track.duration_ms.max(0)
                    };
                    series[idx].plays += 1;
                    series[idx].listen_ms += dur;
                    if h.track.is_hi_res() {
                        series[idx].hires_plays += 1;
                        series[idx].hires_listen_ms += dur;
                    }
                }
            }
        }
        _ => {
            for i in 0..7_i64 {
                let day = today - 6 + i;
                let (y, m, d) = civil_from_days(day);
                let key = format!("{y:04}-{m:02}-{d:02}");
                let label = format!("{d:02}/{m:02}");
                index_by_key.insert(key.clone(), series.len());
                series.push(ListeningChartPoint {
                    key,
                    label,
                    plays: 0,
                    listen_ms: 0,
                    hires_plays: 0,
                    hires_listen_ms: 0,
                });
            }
            for h in items {
                let (y, m, d, _) = to_local(h.played_at);
                let key = format!("{y:04}-{m:02}-{d:02}");
                if let Some(&idx) = index_by_key.get(&key) {
                    let dur = if h.duration_played_ms > 0 {
                        h.duration_played_ms
                    } else {
                        h.track.duration_ms.max(0)
                    };
                    series[idx].plays += 1;
                    series[idx].listen_ms += dur;
                    if h.track.is_hi_res() {
                        series[idx].hires_plays += 1;
                        series[idx].hires_listen_ms += dur;
                    }
                }
            }
        }
    }

    series
}

/// Mengubah key bucket statistik (`YYYY-MM-DD HH`, `YYYY-MM-DD`, `YYYY-MM`) menjadi
/// `(label_sumbu_x_ringkas, label_detail_terbaca)` sesuai bahasa.
pub fn format_chart_bucket_display(
    period: &str,
    key: &str,
    fallback_label: &str,
    en: bool,
) -> (String, String) {
    const MONTHS_EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MONTHS_ID: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    const DAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const DAYS_ID: [&str; 7] = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
    let months = if en { MONTHS_EN } else { MONTHS_ID };
    let days = if en { DAYS_EN } else { DAYS_ID };

    match period {
        "day" => {
            if let Some((date_part, hour_part)) =
                key.split_once('T').or_else(|| key.split_once(' '))
            {
                let mut parts = date_part.split('-');
                if let (Some(y), Some(m), Some(d)) = (
                    parts.next().and_then(|v| v.parse::<i64>().ok()),
                    parts.next().and_then(|v| v.parse::<u32>().ok()),
                    parts.next().and_then(|v| v.parse::<u32>().ok()),
                ) {
                    if (1..=12).contains(&m) {
                        let m_name = months[(m - 1) as usize];
                        return (
                            hour_part.to_string(),
                            format!("{d:02} {m_name} {y} · {hour_part}:00"),
                        );
                    }
                }
                return (hour_part.to_string(), format!("{hour_part}:00"));
            }
        }
        "week" | "month" => {
            let mut parts = key.split('-');
            if let (Some(y), Some(m), Some(d)) = (
                parts.next().and_then(|v| v.parse::<i64>().ok()),
                parts.next().and_then(|v| v.parse::<u32>().ok()),
                parts.next().and_then(|v| v.parse::<u32>().ok()),
            ) {
                if (1..=12).contains(&m) && (1..=31).contains(&d) {
                    let wd = days[weekday_from_days(days_from_civil(y, m, d))];
                    let m_name = months[(m - 1) as usize];
                    let axis = if period == "week" {
                        wd.to_string()
                    } else {
                        format!("{d:02}/{m:02}")
                    };
                    let detail = format!("{wd}, {d:02} {m_name} {y}");
                    return (axis, detail);
                }
            }
        }
        "year" => {
            let mut parts = key.split('-');
            if let (Some(y), Some(m)) = (
                parts.next().and_then(|v| v.parse::<i64>().ok()),
                parts.next().and_then(|v| v.parse::<u32>().ok()),
            ) {
                if (1..=12).contains(&m) {
                    let m_name = months[(m - 1) as usize];
                    return (m_name.to_string(), format!("{m_name} {y}"));
                }
            }
        }
        _ => {}
    }

    (fallback_label.to_string(), fallback_label.to_string())
}

pub fn downscale_thumbnail(bytes: &[u8], max_dim: u32) -> Vec<u8> {
    if let Ok(img) = image::load_from_memory(bytes) {
        let resized = if img.width() > max_dim || img.height() > max_dim {
            img.thumbnail(max_dim, max_dim)
        } else {
            img
        };
        let mut out = std::io::Cursor::new(Vec::new());
        if resized.write_to(&mut out, image::ImageFormat::Jpeg).is_ok() {
            return out.into_inner();
        }
    }
    bytes.to_vec()
}

pub fn downscale_square_avatar(bytes: &[u8], dim: u32) -> Vec<u8> {
    if let Ok(img) = image::load_from_memory(bytes) {
        let (w, h) = (img.width(), img.height());
        let side = w.min(h).max(1);
        let x0 = (w.saturating_sub(side)) / 2;
        let y0 = (h.saturating_sub(side)) / 2;
        let cropped = img.crop_imm(x0, y0, side, side);
        let resized = if side > dim {
            cropped.resize_exact(dim, dim, image::imageops::FilterType::Lanczos3)
        } else {
            cropped
        };
        let mut out = std::io::Cursor::new(Vec::new());
        if resized.write_to(&mut out, image::ImageFormat::Png).is_ok() {
            return out.into_inner();
        }
    }
    bytes.to_vec()
}

pub fn build_local_albums(tracks: &[PlayerTrack]) -> Vec<AlbumSummary> {
    let mut map: BTreeMap<(String, String), AlbumSummary> = BTreeMap::new();
    for t in tracks {
        let artist = if t.artist.trim().is_empty() {
            "Artis Tidak Diketahui".to_string()
        } else {
            t.artist.clone()
        };
        let album = if t.album.trim().is_empty() {
            "Single Lokal".to_string()
        } else {
            t.album.clone()
        };
        let entry = map
            .entry((artist.to_lowercase(), album.to_lowercase()))
            .or_insert_with(|| AlbumSummary {
                album: album.clone(),
                artist: artist.clone(),
                year: t.year,
                cover_hash: t.cover_hash.clone(),
                cover_url: t.cover_url.clone(),
                track_count: 0,
                duration_ms: 0,
                scope: "local".to_string(),
                added_at: t.added_at,
            });
        entry.track_count += 1;
        entry.duration_ms += t.duration_ms.max(0);
        if entry.cover_hash.is_empty() && !t.cover_hash.is_empty() {
            entry.cover_hash = t.cover_hash.clone();
        }
    }
    map.into_values().collect()
}

pub fn eq_config_from_settings(s: &AppSettings) -> EqConfig {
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

pub fn dedup_queue_with_target(
    tracks: Vec<PlayerTrack>,
    target: usize,
) -> (Vec<PlayerTrack>, usize) {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(tracks.len());
    let mut mapped = 0usize;
    for (i, t) in tracks.into_iter().enumerate() {
        if let Some(pos) = out.iter().position(|x: &PlayerTrack| x.id == t.id) {
            if i == target {
                mapped = pos;
            }
            continue;
        }
        seen.insert(t.id.clone());
        if i == target {
            mapped = out.len();
        }
        out.push(t);
    }
    (out, mapped)
}

fn extract_dominant_aura_color(dim: u32, bgra: &[u8]) -> Option<gpui::Hsla> {
    if dim == 0 || bgra.len() < (dim * dim * 4) as usize {
        return None;
    }
    const BINS: usize = 18;
    let mut weights = [0.0f32; BINS];
    let mut sum_h_sin = [0.0f32; BINS];
    let mut sum_h_cos = [0.0f32; BINS];
    let mut sum_s = [0.0f32; BINS];

    let step = (dim / 48).max(1) as usize;
    let dim_u = dim as usize;
    let mut y = 0usize;
    while y < dim_u {
        let mut x = 0usize;
        while x < dim_u {
            let idx = (y * dim_u + x) * 4;
            let b = bgra[idx] as f32 / 255.0;
            let g = bgra[idx + 1] as f32 / 255.0;
            let r = bgra[idx + 2] as f32 / 255.0;
            let a = bgra[idx + 3] as f32 / 255.0;
            if a > 0.5 {
                let max = r.max(g).max(b);
                let min = r.min(g).min(b);
                let delta = max - min;
                let l = (max + min) * 0.5;
                if delta > 0.08 && l > 0.10 && l < 0.90 {
                    let s = delta / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4);
                    let mut h = if (max - r).abs() < 1e-4 {
                        ((g - b) / delta).rem_euclid(6.0)
                    } else if (max - g).abs() < 1e-4 {
                        (b - r) / delta + 2.0
                    } else {
                        (r - g) / delta + 4.0
                    } / 6.0;
                    if h < 0.0 {
                        h += 1.0;
                    }
                    let w = s * s * (1.0 - (2.0 * l - 1.0).abs()) * (0.35 + 0.65 * max);
                    let bin = ((h * BINS as f32) as usize).min(BINS - 1);
                    let rad = h * std::f32::consts::TAU;
                    weights[bin] += w;
                    sum_h_sin[bin] += rad.sin() * w;
                    sum_h_cos[bin] += rad.cos() * w;
                    sum_s[bin] += s * w;
                }
            }
            x += step;
        }
        y += step;
    }

    let (best_bin, &best_w) = weights
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;
    if best_w < 0.2 {
        return None;
    }
    let avg_rad = sum_h_sin[best_bin].atan2(sum_h_cos[best_bin]);
    let hue = (avg_rad / std::f32::consts::TAU).rem_euclid(1.0);
    let sat = (sum_s[best_bin] / best_w).clamp(0.55, 0.92);
    Some(gpui::hsla(hue, sat, 0.54, 1.0))
}

pub fn build_shuffle_order(len: usize, current: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).filter(|&i| i != current).collect();
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ (d.as_secs() << 13))
        .unwrap_or(0x5eed1234);
    for i in (1..order.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let j = (seed as usize) % (i + 1);
        order.swap(i, j);
    }
    let mut res = Vec::with_capacity(len);
    if current < len {
        res.push(current);
    }
    res.extend(order);
    res
}

pub fn resolve_next_queue_index(
    len: usize,
    cur: usize,
    delta: isize,
    repeat: bool,
    shuffle: bool,
    order: &[usize],
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if shuffle && order.len() == len {
        let pos = order.iter().position(|&i| i == cur).unwrap_or(0) as isize;
        let next = pos + delta;
        if next >= 0 && (next as usize) < len {
            return Some(order[next as usize]);
        }
        if repeat {
            let wrapped = next.rem_euclid(len as isize) as usize;
            return Some(order[wrapped]);
        }
        return None;
    }
    let next = (cur as isize) + delta;
    if next >= 0 && (next as usize) < len {
        return Some(next as usize);
    }
    if repeat {
        return Some(next.rem_euclid(len as isize) as usize);
    }
    None
}

async fn resolve_audio_input(
    trk: &PlayerTrack,
    store: &LocalStore,
    account_id: &str,
    client: Option<&BanksalClient>,
) -> Result<AudioInput, (String, bool)> {
    let codec_hint = if !trk.codec.trim().is_empty() {
        trk.codec.trim().to_ascii_lowercase()
    } else if !trk.container.trim().is_empty() {
        trk.container.trim().to_ascii_lowercase()
    } else {
        "flac".to_string()
    };

    if let Some(rest) = trk.id.strip_prefix("local::") {
        let p = PathBuf::from(rest);
        if p.exists() {
            return Ok(AudioInput::LocalFile {
                path: p,
                codec_hint,
            });
        }
    }
    if let Ok(Some(cached)) = store.get_cached_track_path_for(account_id, &trk.id) {
        return Ok(AudioInput::LocalFile {
            path: cached,
            codec_hint,
        });
    }
    if let Some(cli) = client {
        let stream = cli
            .track_stream(&trk.id)
            .await
            .map_err(|e| (e.user_message(true), e.is_session_expired()))?;
        let url = cli.resolve_asset_url(&stream.url);
        let auth_header = cli.stream_auth_header(&stream);
        let bps = Some(trk.estimated_bytes_per_sec(Some(&stream)));
        return Ok(AudioInput::HttpUrl {
            url,
            codec_hint,
            expected_bytes_per_sec: bps,
            auth_header,
        });
    }
    Err(("Tidak terhubung ke server BANKSAL.".to_string(), false))
}

pub(crate) fn web_portal_origin(server_url: &str) -> Option<String> {
    let trimmed = server_url.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http", r)
    } else {
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("https://") {
            ("https", &trimmed[8..])
        } else if lower.starts_with("http://") {
            ("http", &trimmed[7..])
        } else {
            return None;
        }
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host_only = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host_only == "api.banksal.my.id" {
        return Some("https://banksal.my.id".to_string());
    }
    Some(format!("{scheme}://{authority}"))
}

pub(crate) fn web_share_track_url(server_url: &str, track_id: &str) -> Option<String> {
    let id = track_id.trim();
    if id.is_empty() || id.starts_with("local::") {
        return None;
    }
    let origin = web_portal_origin(server_url)?;
    let encoded: String = id
        .bytes()
        .flat_map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                vec![b as char]
            } else {
                format!("%{b:02X}").chars().collect()
            }
        })
        .collect();
    Some(format!("{origin}/player?track={encoded}"))
}

pub(crate) fn is_shareable_web_track(track: &PlayerTrack) -> bool {
    let id = track.id.trim();
    if id.is_empty() || id.starts_with("local::") {
        return false;
    }
    if track.scope.eq_ignore_ascii_case("local") {
        return false;
    }
    if track.scope.eq_ignore_ascii_case("personal") {
        let vis = track.visibility.trim().to_ascii_lowercase();
        return matches!(vis.as_str(), "public" | "public_stream" | "public_download");
    }
    true
}

/// Menentukan kapan track berikutnya layak di-preload untuk transisi gapless tanpa
/// berebut bandwidth startup:
/// - Durasi diketahui: saat track pendek (<= 35 dtk) atau sisa <= 30 dtk.
/// - Durasi tidak diketahui (`0`, mis. FLAC tanpa total sample count): sekali setelah
///   masa tenggang 5 detik pemutaran aktif agar startup stream utama tetap bersih.
pub(crate) fn should_trigger_gapless_preload(duration_ms: u64, position_ms: u64) -> bool {
    if duration_ms == 0 {
        return position_ms >= 5_000;
    }
    duration_ms <= 35_000 || duration_ms.saturating_sub(position_ms) <= 30_000
}

#[cfg(test)]
mod share_url_tests {
    use super::{is_shareable_web_track, web_portal_origin, web_share_track_url};
    use banksal_core::PlayerTrack;

    #[test]
    fn builds_direct_share_url_matching_mobile() {
        assert_eq!(
            web_portal_origin("https://api.banksal.my.id"),
            Some("https://banksal.my.id".into())
        );
        assert_eq!(
            web_share_track_url("https://api.banksal.my.id", "340289f6322fcb5d6cf2eaa3670dd2a6"),
            Some("https://banksal.my.id/player?track=340289f6322fcb5d6cf2eaa3670dd2a6".into())
        );
        assert_eq!(
            web_share_track_url("https://music.example.com/api", "abc def"),
            Some("https://music.example.com/player?track=abc%20def".into())
        );
        assert_eq!(
            web_share_track_url("https://api.banksal.my.id", "local::/tmp/a.flac"),
            None
        );

        let mut trk = PlayerTrack {
            id: "t1".into(),
            scope: "personal".into(),
            visibility: "private".into(),
            ..Default::default()
        };
        assert!(!is_shareable_web_track(&trk));
        trk.visibility = "public_stream".into();
        assert!(is_shareable_web_track(&trk));
        trk.scope = "global".into();
        trk.visibility = String::new();
        assert!(is_shareable_web_track(&trk));
    }
}

fn compute_top_songs_from_history(items: &[HistoryItem]) -> (Vec<PlayerTrack>, Vec<usize>) {
    let mut map: HashMap<String, (PlayerTrack, usize)> = HashMap::new();
    for h in items {
        let e = map
            .entry(h.track.id.clone())
            .or_insert_with(|| (h.track.clone(), 0));
        e.1 += 1;
    }
    let mut vec: Vec<(PlayerTrack, usize)> = map.into_values().collect();
    vec.sort_by(|a, b| b.1.cmp(&a.1));
    vec.truncate(10);
    let tracks = vec.iter().map(|(t, _)| t.clone()).collect();
    let counts = vec.iter().map(|(_, c)| *c).collect();
    (tracks, counts)
}

pub fn format_ms(ms: u64) -> String {
    let total = ms / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

pub fn format_bytes(b: i64) -> String {
    let bf = b.max(0) as f64;
    if bf >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", bf / (1024.0 * 1024.0 * 1024.0))
    } else if bf >= 1024.0 * 1024.0 {
        format!("{:.1} MB", bf / (1024.0 * 1024.0))
    } else if bf >= 1024.0 {
        format!("{:.0} KB", bf / 1024.0)
    } else {
        format!("{b} B")
    }
}

pub fn find_active_lyric_index(lines: &[LyricLine], pos_ms: i64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let mut active = None;
    for (i, line) in lines.iter().enumerate() {
        if line.time_ms <= pos_ms {
            active = Some(i);
        } else {
            break;
        }
    }
    active
}

fn load_square_cover_bgra(path: &std::path::Path, dim: u32) -> Option<(u32, Vec<u8>)> {
    // Cache cover disimpan tanpa ekstensi berkas, jadi deteksi format dari magic bytes (bukan ekstensi)!
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (w, h) = (img.width(), img.height());
    let side = w.min(h).max(1);
    let x0 = (w.saturating_sub(side)) / 2;
    let y0 = (h.saturating_sub(side)) / 2;
    let cropped = img.crop_imm(x0, y0, side, side);
    let resized = cropped.resize_exact(dim, dim, image::imageops::FilterType::Triangle);
    let mut bgra = resized.into_rgba8().into_raw();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2); // GPUI RenderImage expects BGRA byte order
    }
    Some((dim, bgra))
}

fn rotate_disc_bgra(n: u32, src: &[u8], angle_rad: f32) -> Arc<RenderImage> {
    let ni = n as usize;
    let mut out = vec![0u8; ni * ni * 4];
    let half = (n as f32) * 0.5 - 0.5;
    let radius = (n as f32) * 0.5 - 0.75;
    let r_inner = (radius - 1.4).max(0.0);
    let r2_outer = radius * radius;
    let r2_inner = r_inner * r_inner;
    let (sin_a, cos_a) = angle_rad.sin_cos();
    let max_c = (n.saturating_sub(1)) as f32;

    for y in 0..ni {
        let dy = y as f32 - half;
        let dy2 = dy * dy;
        let row_off = y * ni * 4;
        for x in 0..ni {
            let dx = x as f32 - half;
            let d2 = dx * dx + dy2;
            if d2 > r2_outer {
                continue;
            }
            // Inverse clockwise rotation map: dest (dx, dy) -> src (sx, sy)
            let sx = (dx * cos_a + dy * sin_a + half).clamp(0.0, max_c);
            let sy = (-dx * sin_a + dy * cos_a + half).clamp(0.0, max_c);

            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(ni - 1);
            let y1 = (y0 + 1).min(ni - 1);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;

            let i00 = (y0 * ni + x0) * 4;
            let i10 = (y0 * ni + x1) * 4;
            let i01 = (y1 * ni + x0) * 4;
            let i11 = (y1 * ni + x1) * 4;

            let edge_alpha = if d2 <= r2_inner {
                1.0
            } else {
                ((radius - d2.sqrt()) / 1.4).clamp(0.0, 1.0)
            };

            let dst = row_off + x * 4;
            for c in 0..3 {
                let v = src[i00 + c] as f32 * w00
                    + src[i10 + c] as f32 * w10
                    + src[i01 + c] as f32 * w01
                    + src[i11 + c] as f32 * w11;
                out[dst + c] = v.round().clamp(0.0, 255.0) as u8;
            }
            let a = src[i00 + 3] as f32 * w00
                + src[i10 + 3] as f32 * w10
                + src[i01 + 3] as f32 * w01
                + src[i11 + 3] as f32 * w11;
            out[dst + 3] = (a * edge_alpha).round().clamp(0.0, 255.0) as u8;
        }
    }

    let img_buf =
        image::RgbaImage::from_raw(n, n, out).unwrap_or_else(|| image::RgbaImage::new(n, n));
    Arc::new(RenderImage::new(vec![image::Frame::new(img_buf)]))
}

fn build_qr_rgba_image(payload: &str, target_px: u32) -> Option<image::RgbaImage> {
    let mat = banksal_core::encode_qr_matrix(payload).ok()?;
    let w = mat.width as usize;
    if w == 0 || mat.modules.len() != w * w {
        return None;
    }
    let quiet = 4usize;
    let total_modules = w + quiet * 2;
    let scale = (target_px as usize / total_modules).max(2);
    let dim = (total_modules * scale) as u32;
    let mut img = image::RgbaImage::from_pixel(dim, dim, image::Rgba([255, 255, 255, 255]));
    let bytes = mat.modules.as_bytes();
    for y in 0..w {
        for x in 0..w {
            if bytes[y * w + x] != b'1' {
                continue;
            }
            let px0 = ((x + quiet) * scale) as u32;
            let py0 = ((y + quiet) * scale) as u32;
            for sy in 0..(scale as u32) {
                for sx in 0..(scale as u32) {
                    img.put_pixel(px0 + sx, py0 + sy, image::Rgba([0, 0, 0, 255]));
                }
            }
        }
    }
    Some(img)
}

fn build_qr_render_image(payload: &str) -> Option<Arc<RenderImage>> {
    let img_buf = build_qr_rgba_image(payload, 280)?;
    Arc::new(RenderImage::new(vec![image::Frame::new(img_buf)])).into()
}

pub fn char_to_byte(s: &str, ci: usize) -> usize {
    if ci == 0 {
        return 0;
    }
    s.char_indices()
        .nth(ci)
        .map(|(bi, _)| bi)
        .unwrap_or(s.len())
}

pub fn byte_to_char(s: &str, bi: usize) -> usize {
    s.char_indices().take_while(|(i, _)| *i < bi).count()
}

fn word_left_idx(s: &str, cursor: usize) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let mut i = cursor.min(chars.len());
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    while i > 0
        && !chars[i - 1].is_whitespace()
        && !matches!(chars[i - 1], '/' | '\\' | '-' | '_' | '.')
    {
        i -= 1;
    }
    i
}

fn is_valid_email_format(email: &str) -> bool {
    if email.len() > 160 || email.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.starts_with('-')
        && !domain.ends_with('-')
}

fn word_right_idx(s: &str, cursor: usize) -> usize {
    let chars: Vec<char> = s.chars().collect();
    let mut i = cursor.min(chars.len());
    while i < chars.len()
        && !chars[i].is_whitespace()
        && !matches!(chars[i], '/' | '\\' | '-' | '_' | '.')
    {
        i += 1;
    }
    while i < chars.len()
        && (chars[i].is_whitespace() || matches!(chars[i], '/' | '\\' | '-' | '_' | '.'))
    {
        i += 1;
    }
    i
}

pub(crate) fn classify_download(
    scope: &str,
    visibility: &str,
    deny_reason: &str,
    download_allowed: bool,
    is_own: bool,
    user_can_download: bool,
) -> DownloadDenial {
    if scope == "local" {
        return DownloadDenial::Local;
    }
    if is_own {
        return DownloadDenial::Allowed;
    }
    let reason = deny_reason.trim().to_ascii_lowercase();
    let vis = visibility.trim().to_ascii_lowercase();
    // Kebijakan pemilik lagu diprioritaskan di atas tier akun karena upgrade
    // tier pun tetap tidak membuka unduhan untuk track stream-only milik orang lain.
    if reason == "owner_stream_only" || vis == "public_stream" {
        return DownloadDenial::OwnerStreamOnly;
    }
    if reason == "tier_upgrade_required" || !user_can_download {
        return DownloadDenial::TierUpgradeRequired;
    }
    if !download_allowed {
        return DownloadDenial::OwnerStreamOnly;
    }
    DownloadDenial::Allowed
}

#[cfg(test)]
mod stats_chart_tests {
    use super::*;

    fn mk_history(
        played_at: i64,
        duration_played_ms: i64,
        codec: &str,
        bit_depth: i32,
        sample_rate: i32,
    ) -> HistoryItem {
        let mut t = PlayerTrack::default();
        t.id = format!("t-{played_at}");
        t.codec = codec.to_string();
        t.bit_depth = bit_depth;
        t.sample_rate = sample_rate;
        t.duration_ms = 200_000;
        HistoryItem {
            id: played_at,
            played_at,
            duration_played_ms,
            source_client: "desktop".into(),
            track: t,
        }
    }

    #[test]
    fn civil_date_roundtrip_and_weekday() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(weekday_from_days(0), 4); // Thursday

        let d = days_from_civil(2026, 12, 23);
        assert_eq!(civil_from_days(d), (2026, 12, 23));
        assert_eq!(weekday_from_days(d), 3); // Wednesday

        // Leap year check (2024-02-29)
        let leap = days_from_civil(2024, 2, 29);
        assert_eq!(civil_from_days(leap), (2024, 2, 29));
        assert_eq!(civil_from_days(leap + 1), (2024, 3, 1));
    }

    #[test]
    fn chart_series_fallback_bucketing_periods() {
        // 2026-12-23 10:30:00 WIB (+07:00) == 2026-12-23 03:30:00 UTC
        let tz = 420;
        let to_wib = |ts: i64| fixed_offset_calendar_parts(ts, tz);
        let now_utc = days_from_civil(2026, 12, 23) * 86_400 + 3 * 3600 + 30 * 60;
        let items = vec![
            // Same hour: Hi-Res FLAC
            mk_history(now_utc - 600, 180_000, "flac", 24, 96_000),
            // 2 days ago: lossy AAC (must NOT count as Hi-Res even with high sample_rate)
            mk_history(now_utc - 2 * 86_400, 120_000, "aac", 24, 96_000),
            // 10 days ago: lossless CD FLAC (16/44.1, not Hi-Res)
            mk_history(now_utc - 10 * 86_400, 0, "flac", 16, 44_100),
            // 60 days ago: Hi-Res ALAC
            mk_history(now_utc - 60 * 86_400, 240_000, "alac", 24, 48_000),
        ];

        let day = compute_chart_series_from_history_with(&items, "day", now_utc, to_wib);
        assert_eq!(day.len(), 24);
        assert_eq!(day.iter().map(|p| p.plays).sum::<i64>(), 1);
        assert_eq!(day[10].key, "2026-12-23T10");
        assert_eq!(day[10].plays, 1);
        assert_eq!(day[10].hires_plays, 1);
        assert_eq!(day[10].listen_ms, 180_000);
        assert_eq!(day[10].hires_listen_ms, 180_000);

        let (axis_d, detail_d) = format_chart_bucket_display("day", "2026-12-23T10", "10", false);
        assert_eq!(axis_d, "10");
        assert_eq!(detail_d, "23 Des 2026 · 10:00");

        let week = compute_chart_series_from_history_with(&items, "week", now_utc, to_wib);
        assert_eq!(week.len(), 7);
        assert_eq!(week.iter().map(|p| p.plays).sum::<i64>(), 2);
        assert_eq!(week.iter().map(|p| p.hires_plays).sum::<i64>(), 1);
        assert_eq!(week.iter().map(|p| p.hires_listen_ms).sum::<i64>(), 180_000);

        let month = compute_chart_series_from_history_with(&items, "month", now_utc, to_wib);
        assert_eq!(month.len(), 30);
        assert_eq!(month.iter().map(|p| p.plays).sum::<i64>(), 3);
        // 10 days ago item had duration_played_ms=0 so fallback to track.duration_ms=200_000
        assert_eq!(month.iter().map(|p| p.listen_ms).sum::<i64>(), 500_000);
        assert_eq!(
            month.iter().map(|p| p.hires_listen_ms).sum::<i64>(),
            180_000
        );

        let year = compute_chart_series_from_history_with(&items, "year", now_utc, to_wib);
        assert_eq!(year.len(), 12);
        assert_eq!(year.iter().map(|p| p.plays).sum::<i64>(), 4);
        assert_eq!(year.iter().map(|p| p.hires_plays).sum::<i64>(), 2);
        assert_eq!(year.iter().map(|p| p.hires_listen_ms).sum::<i64>(), 420_000);

        let (axis_w, detail_w) = format_chart_bucket_display("week", "2026-12-23", "23/12", false);
        assert_eq!(axis_w, "Rab");
        assert_eq!(detail_w, "Rab, 23 Des 2026");

        let (axis_y, detail_y) = format_chart_bucket_display("year", "2026-05", "05/26", true);
        assert_eq!(axis_y, "May");
        assert_eq!(detail_y, "May 2026");
    }

    #[test]
    fn chart_series_fallback_handles_dst_transitions() {
        // Simulasi aturan America/New_York pada 2026:
        // EDT (UTC-4 = -240m) dari 2026-03-08 07:00Z s/d 2026-11-01 06:00Z, selebihnya EST (-300m).
        let edt_start = days_from_civil(2026, 3, 8) * 86_400 + 7 * 3600;
        let edt_end = days_from_civil(2026, 11, 1) * 86_400 + 6 * 3600;
        let to_ny = |ts: i64| {
            let off = if ts >= edt_start && ts < edt_end {
                -240
            } else {
                -300
            };
            fixed_offset_calendar_parts(ts, off)
        };

        // Sekarang Desember 2026 (EST -300m)
        let now_utc = days_from_civil(2026, 12, 23) * 86_400 + 17 * 3600;
        // 1. 2026-07-01 04:30Z -> 2026-07-01 00:30 EDT (harus masuk 2026-07, bukan 2026-06!)
        let july_play = days_from_civil(2026, 7, 1) * 86_400 + 4 * 3600 + 30 * 60;
        // 2. 2026-12-01 04:30Z -> 2026-11-30 23:30 EST (harus masuk 2026-11, bukan 2026-12!)
        let nov_play = days_from_civil(2026, 12, 1) * 86_400 + 4 * 3600 + 30 * 60;

        let items = vec![
            mk_history(july_play, 60_000, "flac", 24, 96_000),
            mk_history(nov_play, 3_540_000, "aac", 16, 44_100),
        ];

        let year = compute_chart_series_from_history_with(&items, "year", now_utc, to_ny);
        let find = |k: &str| year.iter().find(|p| p.key == k).unwrap();
        assert_eq!(find("2026-06").plays, 0);
        assert_eq!(find("2026-07").plays, 1);
        assert_eq!(find("2026-07").hires_listen_ms, 60_000);
        assert_eq!(find("2026-11").plays, 1);
        assert_eq!(find("2026-11").listen_ms, 3_540_000);
        assert_eq!(find("2026-11").hires_listen_ms, 0);
        assert_eq!(find("2026-12").plays, 0);
    }

    #[test]
    fn email_format_validation_rules() {
        assert!(is_valid_email_format("user@banksal.my.id"));
        assert!(is_valid_email_format("a.b+tag@example.co.id"));
        assert!(!is_valid_email_format(""));
        assert!(!is_valid_email_format("user@localhost"));
        assert!(!is_valid_email_format("user@.example.com"));
        assert!(!is_valid_email_format("user@example.com."));
        assert!(!is_valid_email_format("user @example.com"));
        assert!(!is_valid_email_format("user@a@b.com"));
        assert!(!is_valid_email_format("user\n@example.com"));
    }

    #[test]
    fn download_denial_precedence() {
        assert_eq!(
            classify_download("local", "", "", false, false, false),
            DownloadDenial::Local
        );
        assert_eq!(
            classify_download(
                "personal",
                "public_stream",
                "owner_stream_only",
                false,
                true,
                false
            ),
            DownloadDenial::Allowed
        );
        assert_eq!(
            classify_download(
                "personal",
                "public_stream",
                "owner_stream_only",
                false,
                false,
                false
            ),
            DownloadDenial::OwnerStreamOnly
        );
        assert_eq!(
            classify_download(
                "personal",
                "public_stream",
                "owner_stream_only",
                false,
                false,
                true
            ),
            DownloadDenial::OwnerStreamOnly
        );
        assert_eq!(
            classify_download("global", "", "tier_upgrade_required", false, false, false),
            DownloadDenial::TierUpgradeRequired
        );
        assert_eq!(
            classify_download("global", "", "", true, false, false),
            DownloadDenial::TierUpgradeRequired
        );
        assert_eq!(
            classify_download("global", "", "", true, false, true),
            DownloadDenial::Allowed
        );
    }

    #[test]
    fn deferred_gapless_preload_handles_known_and_unknown_durations() {
        assert!(!super::should_trigger_gapless_preload(180_000, 0));
        assert!(!super::should_trigger_gapless_preload(180_000, 149_000));
        assert!(super::should_trigger_gapless_preload(180_000, 150_000));
        assert!(super::should_trigger_gapless_preload(180_000, 175_000));
        assert!(super::should_trigger_gapless_preload(28_000, 0));
        assert!(!super::should_trigger_gapless_preload(0, 0));
        assert!(!super::should_trigger_gapless_preload(0, 4_999));
        assert!(super::should_trigger_gapless_preload(0, 5_000));
    }
}
