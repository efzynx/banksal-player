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
    normalize_tier, AdminApiKey, AdminIndexJob, AdminKeyInput, AdminKeysResponse,
    AdminOrganizePreviewResponse, AdminSettingsResponse, AdminSettingsValues, AdminStatsResponse,
    AdminStorageResponse, AdminTierDef, AdminTierTemplate, AdminTierTemplates, AdminUserDetail,
    AdminUsersResponse, AlbumSummary, AppSettings, AudioEngine, AudioInput, AudioSnapshot,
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

struct InflightKeyGuard {
    set: Arc<Mutex<HashSet<String>>>,
    key: String,
}

impl Drop for InflightKeyGuard {
    fn drop(&mut self) {
        if let Ok(mut set) = self.set.lock() {
            set.remove(&self.key);
        }
    }
}

fn admin_avatar_cache_key(server_url: &str, user_id: i64, avatar_url: &str) -> String {
    let base = format!(
        "{}\0{}\0{}",
        server_url.trim().trim_end_matches('/'),
        user_id,
        avatar_url.trim()
    );
    let h1 = banksal_core::cache::fnv1a64_hex(base.as_bytes());
    let mut salted = Vec::with_capacity(base.len() + 1);
    salted.push(0xA5);
    salted.extend_from_slice(base.as_bytes());
    let h2 = banksal_core::cache::fnv1a64_hex(&salted);
    format!("admav{h1}{h2}")
}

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
    Admin,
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
            Route::Admin => "Admin",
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
    CollectionsSearch,
    QueuePlaylistName,
    VaultEditTitle,
    VaultEditArtist,
    VaultEditAlbum,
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
    AdminUnlockPassword,
    AdminCreateUsername,
    AdminCreateDisplay,
    AdminCreatePassword,
    AdminQuotaGb,
    AdminResetPassword,
    AdminSetDurasi,
    AdminSetKuotaIp,
    AdminSetKuotaKey,
    AdminSetBudget,
    AdminSetConcurrent,
    AdminSetRate,
    AdminTplKeyDays,
    AdminTplDailyTracks,
    AdminTplDailyMb,
    AdminTplSlots,
    AdminTplVaultGb,
    AdminTierSlug,
    AdminTierName,
    AdminTierOrder,
    AdminTierKeyDays,
    AdminTierTracks,
    AdminTierMb,
    AdminTierSlots,
    AdminTierVaultGb,
    AdminKeySearch,
    AdminKeyCreateName,
    AdminKeyCreateTracks,
    AdminKeyCreateGb,
    AdminKeyCreateSlots,
    AdminKeyEditName,
    AdminKeyEditDays,
    AdminKeyEditTracks,
    AdminKeyEditGb,
    AdminKeyEditSlots,
    AdminStorageUploadPath,
    AdminStorageSearch,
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
        vault_quota: VaultQuota,
        vault_tracks: Vec<PlayerTrack>,
        restored_session: Option<PlaybackSessionSnapshot>,
        accounts: Vec<SavedAccount>,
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
        id: String,
        name: String,
        tracks: Vec<PlayerTrack>,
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
    AdminUnlocked {
        gen: u64,
        server_url: String,
        token: String,
        toast: String,
    },
    AdminUnlockFailed {
        gen: u64,
        error: String,
    },
    AdminStatsLoaded {
        gen: u64,
        req_id: u64,
        stats: AdminStatsResponse,
    },
    AdminUsersLoaded {
        gen: u64,
        req_id: u64,
        users: AdminUsersResponse,
    },
    AdminUserAvatarLoaded {
        gen: u64,
        req_id: u64,
        user_id: i64,
        avatar_url: String,
        path: PathBuf,
    },
    AdminSettingsLoaded {
        gen: u64,
        req_id: u64,
        settings: AdminSettingsResponse,
    },
    AdminKeysLoaded {
        gen: u64,
        req_id: u64,
        keys: AdminKeysResponse,
    },
    AdminKeyIssued {
        gen: u64,
        req_id: u64,
        name: String,
        plain: String,
    },
    AdminStorageLoaded {
        gen: u64,
        req_id: u64,
        storage: AdminStorageResponse,
    },
    AdminStorageJobLoaded {
        gen: u64,
        req_id: u64,
        job: Option<AdminIndexJob>,
    },
    AdminOrganizePreviewLoaded {
        gen: u64,
        req_id: u64,
        preview: AdminOrganizePreviewResponse,
    },
    AdminStorageUploadProgress {
        gen: u64,
        req_id: u64,
        sent: u64,
        total: u64,
    },
    AdminActionDone {
        gen: u64,
        req_id: u64,
        target_user_id: i64,
        toast: String,
        reload_users: bool,
        close_modal: &'static str,
    },
    AdminActionFailed {
        gen: u64,
        req_id: u64,
        target_user_id: i64,
        target: &'static str,
        error: String,
        lock_if_unauth: bool,
    },
    Toast(String),
    PlaybackError(String),
    StreamCacheStats(banksal_core::StreamCacheStats),
    BillingLoaded {
        gen: u64,
        account_id: String,
        plans: Result<banksal_core::BillingPlansResponse, String>,
        channels: Result<Vec<banksal_core::BillingChannel>, String>,
        subscription: Option<banksal_core::BillingSubscriptionResponse>,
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
    pub pipeline_modal_open: bool,
    pub live_pipeline_modal_open: bool,
    pub lyrics_popup_open: bool,
    pub player_actions_open: bool,
    pub player_save_pl_open: bool,
    pub active_dropdown: Option<&'static str>,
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
    pub browse_tab: String,
    pub browse_search: String,
    pub browse_sort: String,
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
    pub new_playlist_name: String,
    pub new_playlist_note: String,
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
    pub vault_tab: String,
    pub vault_search: String,
    pub vault_page: usize,
    pub vault_selected: HashSet<String>,
    pub vault_expanded: HashSet<String>,
    pub vault_edit_title: String,
    pub vault_edit_artist: String,
    pub vault_edit_album: String,
    pub vault_edit_vis: String,
    pub vault_upload_path: String,
    pub upload_selected_paths: Vec<PathBuf>,
    pub upload_progress: Option<UploadProgress>,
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
    pub account_gen: Arc<AtomicU64>,
    pub playback_start_lock: Arc<Mutex<()>>,
    pub local_scan_gen: Arc<AtomicU64>,
    pub last_ended_gen: Option<u64>,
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
    // Admin / Owner State (token admin disimpan hanya di memori, dicabut saat lock/logout/quit)
    pub admin_token: Option<String>,
    pub admin_tab: String, // "overview" | "keys" | "users" | "storage" | "settings"
    pub admin_loading_count: u32,
    pub admin_mutating: bool,
    pub admin_modal_open_seq: u64,
    pub admin_error: String,
    pub admin_unlock_password: String,
    pub admin_stats: Option<AdminStatsResponse>,
    pub admin_users: Option<AdminUsersResponse>,
    pub admin_user_avatars: HashMap<i64, PathBuf>,
    pub admin_user_avatar_versions: HashMap<i64, String>,
    pub admin_user_avatar_inflight: Arc<Mutex<HashSet<String>>>,
    pub admin_user_avatar_sem: Arc<tokio::sync::Semaphore>,
    pub admin_settings: Option<AdminSettingsResponse>,
    pub admin_settings_draft: AdminSettingsValues,
    pub admin_tier_templates_draft: AdminTierTemplates,
    pub admin_tpl_tab: String,
    pub admin_tpl_key_days: String,
    pub admin_tpl_daily_tracks: String,
    pub admin_tpl_daily_mb: String,
    pub admin_tpl_slots: String,
    pub admin_tpl_vault_gb: String,
    pub admin_tier_modal_open: bool,
    pub admin_tier_editing_slug: Option<String>,
    pub admin_tier_draft: AdminTierDef,
    pub admin_tier_slug: String,
    pub admin_tier_name: String,
    pub admin_tier_order: String,
    pub admin_tier_key_days: String,
    pub admin_tier_tracks: String,
    pub admin_tier_mb: String,
    pub admin_tier_slots: String,
    pub admin_tier_vault_gb: String,
    pub admin_tier_error: String,
    pub admin_tier_delete_confirm: Option<AdminTierDef>,
    pub admin_tier_delete_error: String,
    pub admin_set_durasi: String,
    pub admin_set_kuota_ip: String,
    pub admin_set_kuota_key: String,
    pub admin_set_budget: String,
    pub admin_set_concurrent: String,
    pub admin_set_rate: String,
    pub admin_create_open: bool,
    pub admin_create_username: String,
    pub admin_create_display: String,
    pub admin_create_role: String,
    pub admin_create_password: String,
    pub admin_create_error: String,
    pub admin_quota_user: Option<AdminUserDetail>,
    pub admin_quota_tier: String,
    pub admin_quota_gb: String,
    pub admin_quota_byo: bool,
    pub admin_quota_error: String,
    pub admin_reset_user: Option<AdminUserDetail>,
    pub admin_reset_password: String,
    pub admin_reset_error: String,
    pub admin_disable_user: Option<AdminUserDetail>,
    pub admin_disable_error: String,
    pub admin_delete_user: Option<AdminUserDetail>,
    pub admin_delete_error: String,
    pub admin_keys: Option<AdminKeysResponse>,
    pub admin_keys_query: String,
    pub admin_keys_status: String,
    pub admin_keys_sort: String,
    pub admin_keys_page: i64,
    pub admin_key_create_open: bool,
    pub admin_key_create_tier: String,
    pub admin_key_create_name: String,
    pub admin_key_create_tracks: String,
    pub admin_key_create_gb: String,
    pub admin_key_create_slots: String,
    pub admin_key_create_unlimited: bool,
    pub admin_key_create_error: String,
    pub admin_key_edit: Option<AdminApiKey>,
    pub admin_key_edit_name: String,
    pub admin_key_edit_status: String,
    pub admin_key_edit_original_status: String,
    pub admin_key_edit_days: String,
    pub admin_key_edit_original_days: String,
    pub admin_key_edit_tracks: String,
    pub admin_key_edit_gb: String,
    pub admin_key_edit_slots: String,
    pub admin_key_edit_unlimited: bool,
    pub admin_key_edit_error: String,
    pub admin_key_confirm: Option<AdminApiKey>,
    pub admin_key_confirm_kind: String,
    pub admin_key_confirm_error: String,
    pub admin_key_issued: Option<(String, String)>,
    pub admin_storage: Option<AdminStorageResponse>,
    pub admin_storage_prefix: String,
    pub admin_storage_status: String,
    pub admin_storage_after: String,
    pub admin_storage_query: String,
    pub admin_storage_selected: HashSet<String>,
    pub admin_storage_job: Option<AdminIndexJob>,
    pub admin_storage_job_loading: bool,
    pub admin_storage_organize: Option<AdminOrganizePreviewResponse>,
    pub admin_storage_upload_path: String,
    pub admin_storage_upload_active_path: Option<String>,
    pub admin_storage_auto_organize: bool,
    pub admin_storage_uploading: bool,
    pub admin_storage_progress: String,
    pub admin_storage_confirm: String,
    pub admin_storage_error: String,
    pub admin_settings_dirty: bool,
    pub admin_settings_confirm_discard: bool,
    pub admin_settings_save_req_id: u64,
    pub admin_stats_req_id: u64,
    pub admin_users_req_id: u64,
    pub admin_settings_req_id: u64,
    pub admin_create_req_id: u64,
    pub admin_keys_req_id: u64,
    pub admin_storage_req_id: u64,
    pub admin_storage_job_req_id: u64,
    pub admin_storage_upload_req_id: u64,
    pub admin_unlock_handles: Vec<tokio::task::JoinHandle<()>>,
    pub admin_gen: Arc<AtomicU64>,
    pub quitting: Arc<AtomicBool>,
    pub tick_counter: u64,
    pub should_quit: bool,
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
        let init_tt_scale = settings.turntable_scale_pct.clamp(70, 160);
        let init_txt_scale = settings.player_text_scale_pct.clamp(75, 150);
        let init_lglow = settings.lyric_glow_pct.clamp(0, 150);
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
            pipeline_modal_open: false,
            live_pipeline_modal_open: false,
            lyrics_popup_open: false,
            player_actions_open: false,
            player_save_pl_open: false,
            active_dropdown: None,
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
            browse_tab: "albums".to_string(),
            browse_search: String::new(),
            browse_sort: "default".to_string(),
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
            new_playlist_name: String::new(),
            new_playlist_note: String::new(),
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
            vault_tab: "artists".to_string(),
            vault_search: String::new(),
            vault_page: 0,
            vault_selected: HashSet::new(),
            vault_expanded: HashSet::new(),
            vault_edit_title: String::new(),
            vault_edit_artist: String::new(),
            vault_edit_album: String::new(),
            vault_edit_vis: "private".to_string(),
            vault_upload_path: String::new(),
            upload_selected_paths: Vec::new(),
            upload_progress: None,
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
            account_gen: Arc::new(AtomicU64::new(0)),
            playback_start_lock: Arc::new(Mutex::new(())),
            local_scan_gen: Arc::new(AtomicU64::new(0)),
            last_ended_gen: None,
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
            admin_token: None,
            admin_tab: "overview".to_string(),
            admin_loading_count: 0,
            admin_mutating: false,
            admin_modal_open_seq: 0,
            admin_error: String::new(),
            admin_unlock_password: String::new(),
            admin_stats: None,
            admin_users: None,
            admin_user_avatars: HashMap::new(),
            admin_user_avatar_versions: HashMap::new(),
            admin_user_avatar_inflight: Arc::new(Mutex::new(HashSet::new())),
            admin_user_avatar_sem: Arc::new(tokio::sync::Semaphore::new(4)),
            admin_settings: None,
            admin_settings_draft: AdminSettingsValues::default(),
            admin_tier_templates_draft: AdminTierTemplates::default(),
            admin_tpl_tab: "free".to_string(),
            admin_tpl_key_days: "7".to_string(),
            admin_tpl_daily_tracks: "20".to_string(),
            admin_tpl_daily_mb: "1024".to_string(),
            admin_tpl_slots: "1".to_string(),
            admin_tpl_vault_gb: "1".to_string(),
            admin_tier_modal_open: false,
            admin_tier_editing_slug: None,
            admin_tier_draft: AdminTierDef::default(),
            admin_tier_slug: String::new(),
            admin_tier_name: String::new(),
            admin_tier_order: "40".to_string(),
            admin_tier_key_days: "30".to_string(),
            admin_tier_tracks: "60".to_string(),
            admin_tier_mb: "5120".to_string(),
            admin_tier_slots: "2".to_string(),
            admin_tier_vault_gb: "10".to_string(),
            admin_tier_error: String::new(),
            admin_tier_delete_confirm: None,
            admin_tier_delete_error: String::new(),
            admin_set_durasi: String::new(),
            admin_set_kuota_ip: String::new(),
            admin_set_kuota_key: String::new(),
            admin_set_budget: String::new(),
            admin_set_concurrent: String::new(),
            admin_set_rate: String::new(),
            admin_create_open: false,
            admin_create_username: String::new(),
            admin_create_display: String::new(),
            admin_create_role: "member".to_string(),
            admin_create_password: String::new(),
            admin_create_error: String::new(),
            admin_quota_user: None,
            admin_quota_tier: "free".to_string(),
            admin_quota_gb: "1".to_string(),
            admin_quota_byo: false,
            admin_quota_error: String::new(),
            admin_reset_user: None,
            admin_reset_password: String::new(),
            admin_reset_error: String::new(),
            admin_disable_user: None,
            admin_disable_error: String::new(),
            admin_delete_user: None,
            admin_delete_error: String::new(),
            admin_keys: None,
            admin_keys_query: String::new(),
            admin_keys_status: String::new(),
            admin_keys_sort: "terbaru".to_string(),
            admin_keys_page: 1,
            admin_key_create_open: false,
            admin_key_create_tier: String::new(),
            admin_key_create_name: String::new(),
            admin_key_create_tracks: String::new(),
            admin_key_create_gb: String::new(),
            admin_key_create_slots: String::new(),
            admin_key_create_unlimited: false,
            admin_key_create_error: String::new(),
            admin_key_edit: None,
            admin_key_edit_name: String::new(),
            admin_key_edit_status: "aktif".to_string(),
            admin_key_edit_original_status: String::new(),
            admin_key_edit_days: String::new(),
            admin_key_edit_original_days: String::new(),
            admin_key_edit_tracks: String::new(),
            admin_key_edit_gb: String::new(),
            admin_key_edit_slots: String::new(),
            admin_key_edit_unlimited: false,
            admin_key_edit_error: String::new(),
            admin_key_confirm: None,
            admin_key_confirm_kind: String::new(),
            admin_key_confirm_error: String::new(),
            admin_key_issued: None,
            admin_storage: None,
            admin_storage_prefix: String::new(),
            admin_storage_status: String::new(),
            admin_storage_after: String::new(),
            admin_storage_query: String::new(),
            admin_storage_selected: HashSet::new(),
            admin_storage_job: None,
            admin_storage_job_loading: false,
            admin_storage_organize: None,
            admin_storage_upload_path: String::new(),
            admin_storage_upload_active_path: None,
            admin_storage_auto_organize: true,
            admin_storage_uploading: false,
            admin_storage_progress: String::new(),
            admin_storage_confirm: String::new(),
            admin_storage_error: String::new(),
            admin_settings_dirty: false,
            admin_settings_confirm_discard: false,
            admin_settings_save_req_id: 0,
            admin_stats_req_id: 0,
            admin_users_req_id: 0,
            admin_settings_req_id: 0,
            admin_create_req_id: 0,
            admin_keys_req_id: 0,
            admin_storage_req_id: 0,
            admin_storage_job_req_id: 0,
            admin_storage_upload_req_id: 0,
            admin_unlock_handles: Vec::new(),
            admin_gen: Arc::new(AtomicU64::new(0)),
            quitting: Arc::new(AtomicBool::new(false)),
            tick_counter: 0,
            should_quit: false,
        };

        if store_fallback_warn {
            app.show_toast("Penyimpanan utama tidak dapat dibuka; memakai penyimpanan sementara.");
        }
        if let Some(acct) = active_acct {
            app.sync_account(acct);
        }
        if app.settings.local_music_enabled {
            app.trigger_local_scan(false);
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
        Palette::resolve(self.is_dark(), &self.settings.color_scheme)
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
            if self.turntable_rotated_img.is_some() || !self.turntable_src_hash.is_empty() {
                self.turntable_src_hash.clear();
                self.turntable_src_bgra = None;
                self.turntable_last_rendered_angle = f32::NAN;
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
                    if let Some(old) = self.turntable_rotated_img.take() {
                        cx.drop_image(old, None);
                    }
                    return true;
                }
                return false;
            };
            self.turntable_src_hash = hash;
            self.turntable_src_bgra = load_square_cover_bgra(&path, 220).map(Arc::new);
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

    pub fn is_english(&self) -> bool {
        !self.settings.language.eq_ignore_ascii_case("id")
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
        self.lyrics_popup_open = false;
        self.player_actions_open = false;
        self.player_save_pl_open = false;
        self.active_dropdown = None;
    }

    pub fn has_open_popup(&self) -> bool {
        self.account_popover_open
            || self.download_popover_open
            || self.scheme_popover_open
            || self.lyrics_popup_open
            || self.player_actions_open
            || self.player_save_pl_open
            || self.active_dropdown.is_some()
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
        let clamped = pct.clamp(70, 160);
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
            self.audio.clear_next();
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
        self.settings.ui_style = style.to_string();
        self.save_settings();
    }

    pub fn settings_angle_for_sec(sec: &str) -> f32 {
        match sec {
            "02" => 90.0,
            "03" => 180.0,
            "04" => 270.0,
            _ => 0.0,
        }
    }

    pub fn scroll_settings_to(&mut self, sec: &str) {
        let child_ix = match sec {
            "01" => 1usize,
            "02" => 3,
            "03" => 5,
            "04" => 7,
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
                    let raw = 70.0 + ratio * 90.0;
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
                vault_quota: quota_res.unwrap_or_default(),
                vault_tracks: v_tracks,
                restored_session,
                accounts: accounts.clone(),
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
            self.show_toast(if self.is_english() {
                "Refreshing library…"
            } else {
                "Menyegarkan pustaka…"
            });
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
            self.last_ended_gen = None;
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
        self.billing_orders.clear();
        self.billing_target = None;
        self.billing_payer_note_input.clear();
        self.billing_confirm_cancel = false;
        self.billing_order = None;
        self.billing_qr_cache = None;
        self.billing_last_poll_at = None;
        self.billing_email_input.clear();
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
        self.favorite_tracks.clear();
        self.favorite_ids.clear();
        self.history_items.clear();
        self.playlists.clear();
        self.selected_playlist_id.clear();
        self.selected_playlist_name.clear();
        self.playlist_tracks.clear();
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
        self.revoke_admin_token_async();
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
                | ActiveInput::AdminUnlockPassword
                | ActiveInput::AdminCreatePassword
                | ActiveInput::AdminResetPassword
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

    pub fn revoke_admin_token_async(&mut self) {
        self.admin_gen.fetch_add(1, Ordering::SeqCst);
        self.admin_unlock_handles.retain(|h| !h.is_finished());
        if let Some(tok) = self.admin_token.take() {
            let server = self.server_url.clone();
            self.revoke_token_async(&server, tok);
        }
        self.clear_admin_ui_state();
    }

    pub fn revoke_admin_token_sync_for_quit(&mut self) {
        self.quitting.store(true, Ordering::SeqCst);
        self.admin_gen.fetch_add(1, Ordering::SeqCst);
        let handles = std::mem::take(&mut self.admin_unlock_handles);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
        if !handles.is_empty() {
            let _ = self.rt.block_on(tokio::time::timeout_at(deadline, async {
                for jh in handles {
                    let _ = jh.await;
                }
            }));
        }
        let queued: Vec<BgEvent> = {
            let rx = self.bg_rx.lock().unwrap();
            rx.try_iter().collect()
        };
        for ev in queued {
            if let BgEvent::AdminUnlocked {
                server_url, token, ..
            } = ev
            {
                if !token.trim().is_empty() && !server_url.trim().is_empty() {
                    if let Ok(cli) = BanksalClient::new(&server_url, Some(token)) {
                        let per_deadline =
                            deadline.min(tokio::time::Instant::now() + Duration::from_secs(3));
                        let _ = self
                            .rt
                            .block_on(tokio::time::timeout_at(per_deadline, cli.logout()));
                    }
                }
            }
        }
        if let Some(tok) = self.admin_token.take() {
            if let Ok(cli) = BanksalClient::new(&self.server_url, Some(tok)) {
                let per_deadline =
                    deadline.min(tokio::time::Instant::now() + Duration::from_secs(3));
                let _ = self
                    .rt
                    .block_on(tokio::time::timeout_at(per_deadline, cli.logout()));
            }
        }
        self.clear_admin_ui_state();
    }

    fn clear_admin_ui_state(&mut self) {
        self.admin_loading_count = 0;
        self.admin_mutating = false;
        self.admin_modal_open_seq = self.admin_modal_open_seq.wrapping_add(1);
        self.admin_error.clear();
        self.admin_unlock_password.clear();
        self.admin_stats = None;
        self.admin_users = None;
        self.admin_user_avatars.clear();
        self.admin_user_avatar_versions.clear();
        self.admin_user_avatar_inflight = Arc::new(Mutex::new(HashSet::new()));
        self.admin_settings = None;
        self.admin_settings_draft = AdminSettingsValues::default();
        self.admin_tier_templates_draft = AdminTierTemplates::default();
        self.admin_tpl_tab = "free".to_string();
        self.admin_tpl_key_days.clear();
        self.admin_tpl_daily_tracks.clear();
        self.admin_tpl_daily_mb.clear();
        self.admin_tpl_slots.clear();
        self.admin_tpl_vault_gb.clear();
        self.admin_tier_modal_open = false;
        self.admin_tier_editing_slug = None;
        self.admin_tier_draft = AdminTierDef::default();
        self.admin_tier_slug.clear();
        self.admin_tier_name.clear();
        self.admin_tier_order.clear();
        self.admin_tier_key_days.clear();
        self.admin_tier_tracks.clear();
        self.admin_tier_mb.clear();
        self.admin_tier_slots.clear();
        self.admin_tier_vault_gb.clear();
        self.admin_tier_error.clear();
        self.admin_tier_delete_confirm = None;
        self.admin_tier_delete_error.clear();
        self.admin_settings_dirty = false;
        self.admin_settings_confirm_discard = false;
        self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
        self.admin_stats_req_id = self.admin_stats_req_id.wrapping_add(1);
        self.admin_users_req_id = self.admin_users_req_id.wrapping_add(1);
        self.admin_settings_req_id = self.admin_settings_req_id.wrapping_add(1);
        self.admin_create_req_id = self.admin_create_req_id.wrapping_add(1);
        self.admin_keys_req_id = self.admin_keys_req_id.wrapping_add(1);
        self.admin_storage_req_id = self.admin_storage_req_id.wrapping_add(1);
        self.admin_storage_job_req_id = self.admin_storage_job_req_id.wrapping_add(1);
        self.admin_storage_upload_req_id = self.admin_storage_upload_req_id.wrapping_add(1);
        self.admin_set_durasi.clear();
        self.admin_set_kuota_ip.clear();
        self.admin_set_kuota_key.clear();
        self.admin_set_budget.clear();
        self.admin_set_concurrent.clear();
        self.admin_set_rate.clear();
        self.admin_create_open = false;
        self.admin_create_username.clear();
        self.admin_create_display.clear();
        self.admin_create_role = "member".to_string();
        self.admin_create_password.clear();
        self.admin_create_error.clear();
        self.admin_quota_user = None;
        self.admin_quota_error.clear();
        self.admin_reset_user = None;
        self.admin_reset_password.clear();
        self.admin_reset_error.clear();
        self.admin_disable_user = None;
        self.admin_disable_error.clear();
        self.admin_delete_user = None;
        self.admin_delete_error.clear();
        self.admin_keys = None;
        self.admin_keys_query.clear();
        self.admin_keys_status.clear();
        self.admin_keys_sort = "terbaru".to_string();
        self.admin_keys_page = 1;
        self.admin_key_create_open = false;
        self.admin_key_create_tier.clear();
        self.admin_key_create_name.clear();
        self.admin_key_create_tracks.clear();
        self.admin_key_create_gb.clear();
        self.admin_key_create_slots.clear();
        self.admin_key_create_unlimited = false;
        self.admin_key_create_error.clear();
        self.admin_key_edit = None;
        self.admin_key_edit_error.clear();
        self.admin_key_confirm = None;
        self.admin_key_confirm_kind.clear();
        self.admin_key_confirm_error.clear();
        self.admin_key_issued = None;
        self.admin_storage = None;
        self.admin_storage_prefix.clear();
        self.admin_storage_status.clear();
        self.admin_storage_after.clear();
        self.admin_storage_query.clear();
        self.admin_storage_selected.clear();
        self.admin_storage_job = None;
        self.admin_storage_job_loading = false;
        self.admin_storage_organize = None;
        self.admin_storage_upload_path.clear();
        self.admin_storage_upload_active_path = None;
        self.admin_storage_uploading = false;
        self.admin_storage_progress.clear();
        self.admin_storage_confirm.clear();
        self.admin_storage_error.clear();
        for f in [
            ActiveInput::AdminUnlockPassword,
            ActiveInput::AdminCreatePassword,
            ActiveInput::AdminResetPassword,
        ] {
            self.revealed_inputs.remove(&f);
            self.revealed_until.remove(&f);
        }
    }

    pub fn admin_client(&self) -> Option<BanksalClient> {
        let tok = self.admin_token.as_ref()?.trim().to_string();
        if tok.is_empty() || self.server_url.trim().is_empty() {
            return None;
        }
        BanksalClient::new(&self.server_url, Some(tok)).ok()
    }

    pub fn unlock_admin(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.client.clone() else {
            self.admin_error = if en {
                "Sign in first to unlock Admin."
            } else {
                "Masuk terlebih dahulu untuk membuka Admin."
            }
            .into();
            return;
        };
        let pw = self.admin_unlock_password.clone();
        if pw.is_empty() {
            self.admin_error = if en {
                "Enter your owner password."
            } else {
                "Masukkan kata sandi owner."
            }
            .into();
            return;
        }
        self.admin_unlock_handles.retain(|h| !h.is_finished());
        let gen = self.admin_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_arc = self.admin_gen.clone();
        let quitting = self.quitting.clone();
        let orig_server = self.server_url.clone();
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_error.clear();
        let jh = self.rt.spawn(async move {
            match cli.mint_admin_token("BANKSAL Desktop (Admin)", &pw).await {
                Ok(res) if !res.plain.trim().is_empty() => {
                    if gen_arc.load(Ordering::SeqCst) != gen || quitting.load(Ordering::SeqCst) {
                        if let Ok(rcli) = BanksalClient::new(&orig_server, Some(res.plain)) {
                            let _ =
                                tokio::time::timeout(Duration::from_secs(10), rcli.logout()).await;
                        }
                        return;
                    }
                    let _ = tx.send(BgEvent::AdminUnlocked {
                        gen,
                        server_url: orig_server,
                        token: res.plain,
                        toast: if en {
                            "Admin access unlocked for this session."
                        } else {
                            "Akses Admin dibuka untuk sesi ini."
                        }
                        .into(),
                    });
                }
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminUnlockFailed {
                        gen,
                        error: if en {
                            "Server did not return an admin token."
                        } else {
                            "Server tidak mengembalikan token admin."
                        }
                        .into(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::AdminUnlockFailed {
                        gen,
                        error: e.user_message(en),
                    });
                }
            }
        });
        self.admin_unlock_handles.push(jh);
    }

    pub fn lock_admin(&mut self) {
        let en = self.is_english();
        self.revoke_admin_token_async();
        self.show_toast(if en {
            "Admin access locked locally. Revoking token on server…"
        } else {
            "Akses Admin dikunci lokal. Mencabut token di server…"
        });
    }

    pub fn load_admin_all(&mut self) {
        self.load_admin_stats();
        self.load_admin_keys();
        self.load_admin_users();
        self.load_admin_storage();
        self.load_admin_storage_job();
        self.load_admin_settings();
    }

    pub fn load_admin_stats(&mut self) {
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_stats_req_id = self.admin_stats_req_id.wrapping_add(1);
        let req_id = self.admin_stats_req_id;
        self.admin_loading_count = self.admin_loading_count.saturating_add(1);
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_stats().await {
                Ok(stats) => {
                    let _ = tx.send(BgEvent::AdminStatsLoaded { gen, req_id, stats });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "stats",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn load_admin_users(&mut self) {
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_users_req_id = self.admin_users_req_id.wrapping_add(1);
        let req_id = self.admin_users_req_id;
        self.admin_loading_count = self.admin_loading_count.saturating_add(1);
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_list_users().await {
                Ok(users) => {
                    let _ = tx.send(BgEvent::AdminUsersLoaded { gen, req_id, users });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "users",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn load_admin_settings(&mut self) {
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_settings_req_id = self.admin_settings_req_id.wrapping_add(1);
        let req_id = self.admin_settings_req_id;
        self.admin_loading_count = self.admin_loading_count.saturating_add(1);
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_get_settings().await {
                Ok(settings) => {
                    let _ = tx.send(BgEvent::AdminSettingsLoaded {
                        gen,
                        req_id,
                        settings,
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "settings_load",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_create_user(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let username = self.admin_create_username.trim().to_string();
        let display = self.admin_create_display.trim().to_string();
        let role = if self.admin_create_role == "owner" {
            "owner".to_string()
        } else {
            "member".to_string()
        };
        let password = self.admin_create_password.clone();
        if username.is_empty() || username.contains(char::is_whitespace) {
            self.admin_create_error = if en {
                "Username is required and cannot contain spaces."
            } else {
                "Username wajib diisi dan tidak boleh mengandung spasi."
            }
            .into();
            return;
        }
        if password.chars().count() < 8 {
            self.admin_create_error = if en {
                "Password must be at least 8 characters."
            } else {
                "Kata sandi minimal 8 karakter."
            }
            .into();
            return;
        }
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_create_error.clear();
        self.rt.spawn(async move {
            let disp_opt = (!display.is_empty()).then_some(display.as_str());
            match cli
                .admin_create_user(&username, disp_opt, &role, &password)
                .await
            {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            "Account created."
                        } else {
                            "Akun baru berhasil dibuat."
                        }
                        .into(),
                        reload_users: true,
                        close_modal: "create",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "create",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_quota(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(target) = self.admin_quota_user.clone() else {
            return;
        };
        if target.role.eq_ignore_ascii_case("owner") {
            self.admin_quota_user = None;
            return;
        }
        let tier = self.admin_quota_tier.clone();
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_quota_error.clear();
        self.rt.spawn(async move {
            match cli.admin_patch_user_tier(target.id, &tier).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        toast: if en {
                            "User tier updated from template."
                        } else {
                            "Tier pengguna diperbarui mengikuti template."
                        }
                        .into(),
                        reload_users: true,
                        close_modal: "quota",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        target: "quota",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_reset_password(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(target) = self.admin_reset_user.clone() else {
            return;
        };
        let pw = self.admin_reset_password.clone();
        if pw.chars().count() < 8 {
            self.admin_reset_error = if en {
                "New password must be at least 8 characters."
            } else {
                "Kata sandi baru minimal 8 karakter."
            }
            .into();
            return;
        }
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_reset_error.clear();
        self.rt.spawn(async move {
            match cli.admin_reset_user_password(target.id, &pw).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        toast: if en {
                            "Password updated. The user must sign in again."
                        } else {
                            "Kata sandi diperbarui. Akun diminta masuk ulang."
                        }
                        .into(),
                        reload_users: true,
                        close_modal: "reset",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        target: "reset",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_disable_user(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(target) = self.admin_disable_user.clone() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_disable_error.clear();
        self.rt.spawn(async move {
            match cli.admin_disable_user(target.id).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        toast: if en {
                            "Account disabled and session ended."
                        } else {
                            "Akun dinonaktifkan dan sesinya diakhiri."
                        }
                        .into(),
                        reload_users: true,
                        close_modal: "disable",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        target: "disable",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_delete_user(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(target) = self.admin_delete_user.clone() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_delete_error.clear();
        self.rt.spawn(async move {
            match cli.admin_delete_user(target.id).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        toast: if en {
                            "Account permanently deleted."
                        } else {
                            "Akun berhasil dihapus permanen."
                        }
                        .into(),
                        reload_users: true,
                        close_modal: "delete",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        target: "delete",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    fn admin_tpl_ref(&self, tier: &str) -> &AdminTierTemplate {
        match tier {
            "pro" => &self.admin_tier_templates_draft.pro,
            "premium" => &self.admin_tier_templates_draft.premium,
            _ => &self.admin_tier_templates_draft.free,
        }
    }

    fn admin_tpl_mut(&mut self, tier: &str) -> &mut AdminTierTemplate {
        match tier {
            "pro" => &mut self.admin_tier_templates_draft.pro,
            "premium" => &mut self.admin_tier_templates_draft.premium,
            _ => &mut self.admin_tier_templates_draft.free,
        }
    }

    fn load_admin_tpl_inputs(&mut self, tier: &str) {
        let tpl = self.admin_tpl_ref(tier).clone();
        self.admin_tpl_key_days = tpl.key_days.max(1).to_string();
        self.admin_tpl_daily_tracks = tpl.daily_tracks.max(0).to_string();
        self.admin_tpl_daily_mb = tpl.daily_mb.max(0).to_string();
        self.admin_tpl_slots = tpl.slots.max(0).to_string();
        self.admin_tpl_vault_gb = tpl.vault_quota_gb.max(0).to_string();
    }

    fn commit_admin_tpl_inputs(&mut self) -> Result<(), String> {
        let en = self.is_english();
        let parse_range = |raw: &str, lo: i32, hi: i32, label: &str| -> Result<i32, String> {
            match raw.trim().parse::<i32>() {
                Ok(v) if (lo..=hi).contains(&v) => Ok(v),
                _ => Err(if en {
                    format!("{label} must be between {lo} and {hi}.")
                } else {
                    format!("{label} harus antara {lo} dan {hi}.")
                }),
            }
        };
        let days = parse_range(
            &self.admin_tpl_key_days,
            1,
            30,
            if en { "Template key days" } else { "Umur key template" },
        )?;
        let tracks = parse_range(
            &self.admin_tpl_daily_tracks,
            0,
            1000,
            if en {
                "Template tracks/day"
            } else {
                "Track/hari template"
            },
        )?;
        let mb = parse_range(
            &self.admin_tpl_daily_mb,
            0,
            1_024_000,
            if en {
                "Template MB/day"
            } else {
                "MB/hari template"
            },
        )?;
        let slots = parse_range(
            &self.admin_tpl_slots,
            0,
            64,
            if en {
                "Template concurrent streams"
            } else {
                "Stream bersamaan template"
            },
        )?;
        let vault_gb = parse_range(
            &self.admin_tpl_vault_gb,
            0,
            10_000,
            if en {
                "Template Vault quota (GB)"
            } else {
                "Kuota Vault template (GB)"
            },
        )?;
        let tab = self.admin_tpl_tab.clone();
        let tpl = self.admin_tpl_mut(&tab);
        tpl.key_days = days;
        tpl.daily_tracks = tracks;
        tpl.daily_mb = mb;
        tpl.slots = slots;
        tpl.vault_quota_gb = vault_gb;
        Ok(())
    }

    pub fn admin_select_tpl_tab(&mut self, next_tier: &str) {
        if self.admin_tpl_tab == next_tier {
            return;
        }
        if let Err(err) = self.commit_admin_tpl_inputs() {
            self.admin_error = err;
            return;
        }
        self.admin_error.clear();
        self.admin_tpl_tab = next_tier.to_string();
        self.load_admin_tpl_inputs(next_tier);
    }

    pub fn admin_toggle_tpl_unlimited(&mut self) {
        let tab = self.admin_tpl_tab.clone();
        let tpl = self.admin_tpl_mut(&tab);
        tpl.unlimited = !tpl.unlimited;
        self.admin_settings_dirty = true;
        self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
        self.admin_settings_confirm_discard = false;
    }

    pub fn admin_toggle_tpl_byo(&mut self) {
        let tab = self.admin_tpl_tab.clone();
        let tpl = self.admin_tpl_mut(&tab);
        tpl.byo_enabled = !tpl.byo_enabled;
        self.admin_settings_dirty = true;
        self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
        self.admin_settings_confirm_discard = false;
    }

    pub fn admin_open_create_tier(&mut self) {
        let next_order = self
            .admin_settings
            .as_ref()
            .map(|s| s.tiers.iter().map(|t| t.sort_order).max().unwrap_or(30) + 10)
            .unwrap_or(40);
        self.admin_tier_editing_slug = None;
        self.admin_tier_draft = AdminTierDef {
            slug: String::new(),
            name: String::new(),
            badge_color: "violet".to_string(),
            sort_order: next_order,
            is_default: false,
            can_stream: true,
            can_download: true,
            exempt_stream_quota: false,
            byo_enabled: true,
            vault_quota_gb: 10,
            vault_unlimited: false,
            key_days: 30,
            daily_tracks: 60,
            daily_tracks_unlimited: false,
            daily_mb: 5120,
            daily_mb_unlimited: false,
            slots: 2,
            slots_unlimited: false,
            key_unlimited: false,
            user_count: 0,
        };
        self.admin_tier_slug.clear();
        self.admin_tier_name.clear();
        self.admin_tier_order = next_order.to_string();
        self.admin_tier_key_days = "30".to_string();
        self.admin_tier_tracks = "60".to_string();
        self.admin_tier_mb = "5120".to_string();
        self.admin_tier_slots = "2".to_string();
        self.admin_tier_vault_gb = "10".to_string();
        self.admin_tier_error.clear();
        self.admin_modal_open_seq = self.admin_modal_open_seq.wrapping_add(1);
        self.admin_tier_modal_open = true;
    }

    pub fn admin_open_edit_tier(&mut self, t: AdminTierDef) {
        self.admin_tier_editing_slug = Some(t.slug.clone());
        self.admin_tier_slug = t.slug.clone();
        self.admin_tier_name = t.name.clone();
        self.admin_tier_order = t.sort_order.to_string();
        self.admin_tier_key_days = t.key_days.max(1).to_string();
        self.admin_tier_tracks = t.daily_tracks.max(0).to_string();
        self.admin_tier_mb = t.daily_mb.max(0).to_string();
        self.admin_tier_slots = t.slots.max(0).to_string();
        self.admin_tier_vault_gb = t.vault_quota_gb.max(0).to_string();
        self.admin_tier_draft = t;
        self.admin_tier_error.clear();
        self.admin_modal_open_seq = self.admin_modal_open_seq.wrapping_add(1);
        self.admin_tier_modal_open = true;
    }

    pub fn admin_tier_unlimited_all(&mut self) {
        self.admin_tier_draft.can_stream = true;
        self.admin_tier_draft.can_download = true;
        self.admin_tier_draft.exempt_stream_quota = true;
        self.admin_tier_draft.byo_enabled = true;
        self.admin_tier_draft.vault_unlimited = true;
        self.admin_tier_draft.daily_tracks_unlimited = true;
        self.admin_tier_draft.daily_mb_unlimited = true;
        self.admin_tier_draft.slots_unlimited = true;
        self.admin_tier_draft.key_unlimited = true;
    }

    pub fn admin_submit_tier(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let editing = self.admin_tier_editing_slug.clone();
        let slug = editing
            .clone()
            .unwrap_or_else(|| self.admin_tier_slug.trim().to_ascii_lowercase());
        if editing.is_none()
            && (slug.is_empty()
                || slug.len() > 32
                || !slug
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
                || slug.starts_with('-')
                || slug.starts_with('_'))
        {
            self.admin_tier_error = if en {
                "Slug must be lowercase letters, digits, '-' or '_' (1–32 chars)."
            } else {
                "Slug hanya boleh huruf kecil, angka, '-' atau '_' (1–32 karakter)."
            }
            .into();
            return;
        }
        let name = self.admin_tier_name.trim().to_string();
        if name.is_empty() {
            self.admin_tier_error = if en {
                "Display name is required."
            } else {
                "Nama tampilan tier wajib diisi."
            }
            .into();
            return;
        }
        let parse_range = |raw: &str, lo: i32, hi: i32, label: &str| -> Result<i32, String> {
            match raw.trim().parse::<i32>() {
                Ok(v) if (lo..=hi).contains(&v) => Ok(v),
                _ => Err(if en {
                    format!("{label} must be between {lo} and {hi}.")
                } else {
                    format!("{label} harus antara {lo} dan {hi}.")
                }),
            }
        };
        let mut payload = self.admin_tier_draft.clone();
        payload.slug = slug.clone();
        payload.name = name;
        payload.sort_order = match parse_range(&self.admin_tier_order, 0, 9999, "Sort order") {
            Ok(v) => v,
            Err(e) => {
                self.admin_tier_error = e;
                return;
            }
        };
        payload.key_days = match parse_range(&self.admin_tier_key_days, 1, 30, "Key days") {
            Ok(v) => v,
            Err(e) => {
                self.admin_tier_error = e;
                return;
            }
        };
        payload.daily_tracks = match parse_range(&self.admin_tier_tracks, 0, 1000, "Tracks/day") {
            Ok(v) => v,
            Err(e) => {
                self.admin_tier_error = e;
                return;
            }
        };
        payload.daily_mb = match parse_range(&self.admin_tier_mb, 0, 1_024_000, "MB/day") {
            Ok(v) => v,
            Err(e) => {
                self.admin_tier_error = e;
                return;
            }
        };
        payload.slots = match parse_range(&self.admin_tier_slots, 0, 64, "Streams") {
            Ok(v) => v,
            Err(e) => {
                self.admin_tier_error = e;
                return;
            }
        };
        payload.vault_quota_gb =
            match parse_range(&self.admin_tier_vault_gb, 0, 10_000, "Vault GB") {
                Ok(v) => v,
                Err(e) => {
                    self.admin_tier_error = e;
                    return;
                }
            };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_tier_error.clear();
        self.rt.spawn(async move {
            let res = if let Some(ref s) = editing {
                cli.admin_update_tier(s, &payload).await
            } else {
                cli.admin_create_tier(&payload).await
            };
            match res {
                Ok(saved) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            format!("Tier '{}' saved.", saved.name)
                        } else {
                            format!("Tier '{}' disimpan.", saved.name)
                        },
                        reload_users: true,
                        close_modal: "tier_modal",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "tier_modal",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_delete_tier(&mut self, slug: String) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_error.clear();
        self.admin_tier_delete_error.clear();
        self.rt.spawn(async move {
            match cli.admin_delete_tier(&slug).await {
                Ok(()) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            format!("Tier '{slug}' deleted.")
                        } else {
                            format!("Tier '{slug}' dihapus.")
                        },
                        reload_users: true,
                        close_modal: "tier_delete",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "tier_delete",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_settings(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let parse_pos =
            |raw: &str| -> Option<i32> { raw.trim().parse::<i32>().ok().filter(|&v| v >= 1) };
        let (Some(dur), Some(kip), Some(kmk), Some(bud), Some(con), Some(rate)) = (
            parse_pos(&self.admin_set_durasi).filter(|&v| v <= 30),
            parse_pos(&self.admin_set_kuota_ip),
            parse_pos(&self.admin_set_kuota_key),
            parse_pos(&self.admin_set_budget),
            parse_pos(&self.admin_set_concurrent),
            parse_pos(&self.admin_set_rate),
        ) else {
            self.admin_error = if en {
                "All numeric limits must be at least 1 (max key duration is 30 days)."
            } else {
                "Semua batas angka minimal 1 (durasi key maksimal 30 hari)."
            }
            .into();
            return;
        };
        let dynamic_tiers = self
            .admin_settings
            .as_ref()
            .map(|s| !s.tiers.is_empty())
            .unwrap_or(false);
        let tpls = if dynamic_tiers {
            None
        } else {
            if let Err(err) = self.commit_admin_tpl_inputs() {
                self.admin_error = err;
                return;
            }
            Some(self.admin_tier_templates_draft.clone())
        };
        let mut values = self.admin_settings_draft.clone();
        values.durasi_maksimal_key = dur;
        values.kuota_per_ip = kip;
        values.kuota_maks_per_key = kmk;
        values.budget_harian = bud;
        values.stream_bersamaan = con;
        values.buat_key_per_jam = rate;
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_settings_req_id = self.admin_settings_req_id.wrapping_add(1);
        let req_id = self.admin_settings_req_id;
        self.admin_settings_save_req_id = req_id;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_error.clear();
        self.rt.spawn(async move {
            match cli.admin_put_settings(&values, tpls.as_ref()).await {
                Ok(settings) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            "Server settings saved."
                        } else {
                            "Setelan server berhasil disimpan."
                        }
                        .into(),
                        reload_users: false,
                        close_modal: "settings",
                    });
                    let _ = tx.send(BgEvent::AdminSettingsLoaded {
                        gen,
                        req_id,
                        settings,
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "settings_save",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn load_admin_keys(&mut self) {
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_keys_req_id = self.admin_keys_req_id.wrapping_add(1);
        let req_id = self.admin_keys_req_id;
        self.admin_loading_count = self.admin_loading_count.saturating_add(1);
        let en = self.is_english();
        let (q, status, sort, page) = (
            self.admin_keys_query.clone(),
            self.admin_keys_status.clone(),
            self.admin_keys_sort.clone(),
            self.admin_keys_page,
        );
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_list_keys(&q, &status, &sort, page, 10).await {
                Ok(keys) => {
                    let _ = tx.send(BgEvent::AdminKeysLoaded { gen, req_id, keys });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "keys_load",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    fn admin_key_limits(&self) -> (i64, i64, i64) {
        // (max days, max tracks per key, budget GB) mengikuti batas global server.
        match &self.admin_keys {
            Some(k) if k.limits.days > 0 => {
                (k.limits.days, k.limits.max_per_key, k.limits.budget_gb)
            }
            _ => (30, 60, 20),
        }
    }

    fn parse_admin_key_quota(
        &self,
        tracks_raw: &str,
        gb_raw: &str,
        slots_raw: &str,
        en: bool,
    ) -> Result<(Option<i64>, Option<f64>, Option<i64>), String> {
        let (_, max_tracks, budget_gb) = self.admin_key_limits();
        let tracks = if tracks_raw.trim().is_empty() {
            None
        } else {
            match tracks_raw.trim().parse::<i64>() {
                Ok(n) if (0..=max_tracks).contains(&n) => Some(n),
                _ => {
                    return Err(if en {
                        format!("Daily track quota must be 0..{max_tracks}.")
                    } else {
                        format!("Kuota track harian harus 0..{max_tracks}.")
                    })
                }
            }
        };
        let gb = if gb_raw.trim().is_empty() {
            None
        } else {
            match gb_raw.trim().replace(',', ".").parse::<f64>() {
                Ok(g) if g >= 0.0 && g <= budget_gb as f64 => Some(g),
                _ => {
                    return Err(if en {
                        format!("Daily data limit must be at most {budget_gb} GB.")
                    } else {
                        format!("Batas data harian maksimal {budget_gb} GB.")
                    })
                }
            }
        };
        let slots = if slots_raw.trim().is_empty() {
            None
        } else {
            match slots_raw.trim().parse::<i64>() {
                Ok(n) if (0..=64).contains(&n) => Some(n),
                _ => {
                    return Err(if en {
                        "Concurrent streams must be 0..64.".into()
                    } else {
                        "Stream bersamaan harus 0..64.".into()
                    })
                }
            }
        };
        Ok((tracks, gb, slots))
    }

    pub fn admin_submit_create_key(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let name = self.admin_key_create_name.trim().to_string();
        if name.is_empty() || name.chars().count() > 40 {
            self.admin_key_create_error = if en {
                "Addon name is required (max 40 characters).".into()
            } else {
                "Nama addon wajib diisi (maksimal 40 karakter).".into()
            };
            return;
        }
        let (tracks, gb, slots) = match self.parse_admin_key_quota(
            &self.admin_key_create_tracks.clone(),
            &self.admin_key_create_gb.clone(),
            &self.admin_key_create_slots.clone(),
            en,
        ) {
            Ok(v) => v,
            Err(e) => {
                self.admin_key_create_error = e;
                return;
            }
        };
        let tier_opt = {
            let t = self.admin_key_create_tier.trim().to_ascii_lowercase();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        };
        let unlimited_opt = if tier_opt.is_some() && !self.admin_key_create_unlimited {
            None
        } else {
            Some(self.admin_key_create_unlimited)
        };
        let input = AdminKeyInput {
            name: Some(name),
            tier: tier_opt,
            unlimited: unlimited_opt,
            daily_tracks: tracks.filter(|&n| n > 0),
            daily_gb: gb.filter(|&g| g > 0.0),
            slots: slots.filter(|&n| n > 0),
            ..Default::default()
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_key_create_error.clear();
        self.rt.spawn(async move {
            match cli.admin_create_key(&input).await {
                Ok(env) => {
                    let _ = tx.send(BgEvent::AdminKeyIssued {
                        gen,
                        req_id,
                        name: env.key.name.clone(),
                        plain: env.plain.clone(),
                    });
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: env.key.id,
                        toast: if en {
                            "API key issued.".into()
                        } else {
                            "API key berhasil diterbitkan.".into()
                        },
                        reload_users: false,
                        close_modal: "key_create",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "key_create",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_submit_edit_key(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(target) = self.admin_key_edit.clone() else {
            return;
        };
        let name = self.admin_key_edit_name.trim().to_string();
        if name.chars().count() > 40 {
            self.admin_key_edit_error = if en {
                "Addon name is at most 40 characters.".into()
            } else {
                "Nama addon maksimal 40 karakter.".into()
            };
            return;
        }
        let (max_days, _, _) = self.admin_key_limits();
        let days = if self.admin_key_edit_days.trim().is_empty() {
            None
        } else {
            match self.admin_key_edit_days.trim().parse::<i64>() {
                Ok(d) if (1..=max_days).contains(&d) => Some(d),
                _ => {
                    self.admin_key_edit_error = if en {
                        format!("Validity must be 1..{max_days} days.")
                    } else {
                        format!("Masa berlaku harus 1..{max_days} hari.")
                    };
                    return;
                }
            }
        };
        let (tracks, gb, slots) = match self.parse_admin_key_quota(
            &self.admin_key_edit_tracks.clone(),
            &self.admin_key_edit_gb.clone(),
            &self.admin_key_edit_slots.clone(),
            en,
        ) {
            Ok(v) => v,
            Err(e) => {
                self.admin_key_edit_error = e;
                return;
            }
        };
        // Samakan web: field kuota kosong berarti 0 (ikut batas global).
        let input = AdminKeyInput {
            note: Some(name),
            status: if self.admin_key_edit_status == self.admin_key_edit_original_status {
                None
            } else {
                Some(self.admin_key_edit_status.clone())
            },
            days: if self.admin_key_edit_days.trim() == self.admin_key_edit_original_days.trim() {
                None
            } else {
                days
            },
            unlimited: Some(self.admin_key_edit_unlimited),
            daily_tracks: Some(tracks.unwrap_or(0)),
            daily_gb: Some(gb.unwrap_or(0.0)),
            slots: Some(slots.unwrap_or(0)),
            ..Default::default()
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_key_edit_error.clear();
        self.rt.spawn(async move {
            match cli.admin_patch_key(target.id, &input).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        toast: if en {
                            "Changes saved.".into()
                        } else {
                            "Perubahan disimpan.".into()
                        },
                        reload_users: false,
                        close_modal: "key_edit",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target.id,
                        target: "key_edit",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    /// Aksi konfirmasi key: revoke / restore / delete / revoke_all.
    pub fn admin_submit_key_confirm(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let kind = self.admin_key_confirm_kind.clone();
        let target_id = self.admin_key_confirm.as_ref().map(|k| k.id).unwrap_or(0);
        if kind != "revoke_all" && target_id == 0 {
            return;
        }
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_key_confirm_error.clear();
        self.rt.spawn(async move {
            let result: Result<String, banksal_core::ApiError> = match kind.as_str() {
                "revoke" => cli.admin_revoke_key(target_id).await.map(|_| {
                    if en {
                        "API key revoked."
                    } else {
                        "API key dicabut."
                    }
                    .to_string()
                }),
                "restore" => cli.admin_restore_key(target_id).await.map(|_| {
                    if en {
                        "API key restored."
                    } else {
                        "API key dipulihkan."
                    }
                    .to_string()
                }),
                "delete" => cli.admin_delete_key(target_id).await.map(|_| {
                    if en {
                        "API key permanently deleted."
                    } else {
                        "API key dihapus permanen."
                    }
                    .to_string()
                }),
                _ => cli.admin_revoke_all_keys().await.map(|r| {
                    if en {
                        format!("{} API keys revoked.", r.revoked)
                    } else {
                        format!("{} API key dicabut.", r.revoked)
                    }
                }),
            };
            match result {
                Ok(toast) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: target_id,
                        toast,
                        reload_users: false,
                        close_modal: "key_confirm",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: target_id,
                        target: "key_confirm",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn load_admin_storage(&mut self) {
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_storage_req_id = self.admin_storage_req_id.wrapping_add(1);
        let req_id = self.admin_storage_req_id;
        self.admin_loading_count = self.admin_loading_count.saturating_add(1);
        let en = self.is_english();
        let (prefix, status, after) = (
            self.admin_storage_prefix.clone(),
            self.admin_storage_status.clone(),
            self.admin_storage_after.clone(),
        );
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_list_storage(&prefix, &status, &after).await {
                Ok(storage) => {
                    let _ = tx.send(BgEvent::AdminStorageLoaded {
                        gen,
                        req_id,
                        storage,
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage_load",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn load_admin_storage_job(&mut self) {
        if self.admin_storage_job_loading {
            return;
        }
        let Some(cli) = self.admin_client() else {
            return;
        };
        self.admin_storage_job_loading = true;
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_storage_job_req_id = self.admin_storage_job_req_id.wrapping_add(1);
        let req_id = self.admin_storage_job_req_id;
        let en = self.is_english();
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.admin_storage_current_job().await {
                Ok(resp) => {
                    let _ = tx.send(BgEvent::AdminStorageJobLoaded {
                        gen,
                        req_id,
                        job: resp.job,
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage_job_load",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_storage_open_organize_preview(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let prefix = self.admin_storage_prefix.clone();
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_storage_error.clear();
        self.rt.spawn(async move {
            match cli.admin_storage_organize_preview(&prefix).await {
                Ok(preview) => {
                    let _ = tx.send(BgEvent::AdminOrganizePreviewLoaded {
                        gen,
                        req_id,
                        preview,
                    });
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: String::new(),
                        reload_users: false,
                        close_modal: "storage_organize_preview",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    /// Mengembalikan daftar key objek penyimpanan terpilih yang cocok dengan pencarian aktif.
    pub fn admin_storage_visible_selected(&self) -> Vec<String> {
        let query = self.admin_storage_query.trim().to_lowercase();
        let mut selected: Vec<String> = self
            .admin_storage_selected
            .iter()
            .filter(|key| {
                if query.is_empty() {
                    return true;
                }
                self.admin_storage
                    .as_ref()
                    .map(|data| {
                        data.objects.iter().any(|obj| {
                            &obj.key == *key
                                && (obj.name.to_lowercase().contains(&query)
                                    || obj
                                        .title
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(&query)
                                    || obj
                                        .artist
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(&query)
                                    || obj
                                        .album
                                        .as_deref()
                                        .unwrap_or("")
                                        .to_lowercase()
                                        .contains(&query))
                        })
                    })
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        selected.sort();
        selected
    }

    /// Aksi konfirmasi penyimpanan: delete (objek terpilih), organize,
    /// index_belum (indeks yang belum terindeks), index_selected.
    pub fn admin_submit_storage_confirm(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let kind = self.admin_storage_confirm.clone();
        let prefix = self.admin_storage_prefix.clone();
        let selected = self.admin_storage_visible_selected();
        if (kind == "delete" || kind == "index_selected") && selected.is_empty() {
            return;
        }
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.admin_storage_error.clear();
        self.rt.spawn(async move {
            let result: Result<String, banksal_core::ApiError> = match kind.as_str() {
                "delete" => cli.admin_storage_delete(&selected, true).await.map(|r| {
                    if en {
                        format!(
                            "{} objects deleted, {} failed.",
                            r.deleted_count, r.failed_count
                        )
                    } else {
                        format!(
                            "{} objek dihapus, {} gagal.",
                            r.deleted_count, r.failed_count
                        )
                    }
                }),
                "organize" => cli.admin_storage_organize_start(&prefix).await.map(|r| {
                    if r.already_organized == Some(true) {
                        if en {
                            "Everything is already organized.".to_string()
                        } else {
                            "Semua sudah terorganisasi.".to_string()
                        }
                    } else if en {
                        "Organize job started.".to_string()
                    } else {
                        "Job organize dimulai.".to_string()
                    }
                }),
                "index_selected" => cli.admin_storage_start_index(&selected, "").await.map(|_| {
                    if en {
                        "Index job started.".to_string()
                    } else {
                        "Job indeks dimulai.".to_string()
                    }
                }),
                _ => cli.admin_storage_start_index(&[], &prefix).await.map(|_| {
                    if en {
                        "Index job started.".to_string()
                    } else {
                        "Job indeks dimulai.".to_string()
                    }
                }),
            };
            match result {
                Ok(toast) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast,
                        reload_users: false,
                        close_modal: "storage_confirm",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage_confirm",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_storage_cancel_job(&mut self) {
        if self.admin_mutating {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let Some(job) = self.admin_storage_job.clone() else {
            return;
        };
        if job.status != "running" {
            return;
        }
        let gen = self.admin_gen.load(Ordering::SeqCst);
        let req_id = self.admin_modal_open_seq;
        let tx = self.bg_tx.clone();
        self.admin_mutating = true;
        self.rt.spawn(async move {
            match cli.admin_storage_cancel_job(&job.id).await {
                Ok(_) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            "Job cancellation requested.".into()
                        } else {
                            "Pembatalan job diminta.".into()
                        },
                        reload_users: false,
                        close_modal: "storage_job_cancel",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn admin_set_dropped_storage_file(&mut self, path: PathBuf) {
        let en = self.is_english();
        if !path.is_file() {
            self.admin_storage_error = if en {
                "Drop a single audio file (folders are not supported)."
            } else {
                "Seret satu berkas audio (folder tidak didukung)."
            }
            .into();
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "flac" | "m4a" | "alac") {
            self.admin_storage_error = if en {
                "Unsupported file format. Drop an audio file (.flac, .m4a, .alac)."
            } else {
                "Format berkas tidak didukung. Seret berkas audio (.flac, .m4a, .alac)."
            }
            .into();
            return;
        }
        self.admin_storage_upload_path = path.display().to_string();
        self.admin_storage_error.clear();
        if !self.admin_mutating && !self.admin_storage_uploading {
            self.admin_storage_upload();
        } else {
            self.show_toast(if en {
                "Audio path filled. Click Upload when the current task finishes."
            } else {
                "Path audio terisi. Klik Unggah setelah tugas saat ini selesai."
            });
        }
    }

    pub fn admin_storage_upload(&mut self) {
        if self.admin_mutating || self.admin_storage_uploading {
            return;
        }
        let en = self.is_english();
        let Some(cli) = self.admin_client() else {
            return;
        };
        let raw = self
            .admin_storage_upload_path
            .trim()
            .trim_matches('"')
            .to_string();
        let path = PathBuf::from(&raw);
        if raw.is_empty() || !path.is_file() {
            self.admin_storage_error = if en {
                "Choose an existing audio file path first.".into()
            } else {
                "Pilih path berkas audio yang ada terlebih dahulu.".into()
            };
            return;
        }
        let prefix = self.admin_storage_prefix.clone();
        let auto_organize = self.admin_storage_auto_organize;
        let gen = self.admin_gen.load(Ordering::SeqCst);
        self.admin_storage_upload_req_id = self.admin_storage_upload_req_id.wrapping_add(1);
        let req_id = self.admin_storage_upload_req_id;
        let tx = self.bg_tx.clone();
        self.admin_storage_uploading = true;
        self.admin_storage_upload_active_path = Some(raw.clone());
        self.admin_storage_progress.clear();
        self.admin_storage_error.clear();
        self.rt.spawn(async move {
            let tx_prog = tx.clone();
            let result = cli
                .admin_storage_upload_file(&path, &prefix, auto_organize, move |sent, total| {
                    let _ = tx_prog.send(BgEvent::AdminStorageUploadProgress {
                        gen,
                        req_id,
                        sent,
                        total,
                    });
                })
                .await;
            match result {
                Ok(()) => {
                    let _ = tx.send(BgEvent::AdminActionDone {
                        gen,
                        req_id,
                        target_user_id: 0,
                        toast: if en {
                            "Upload complete; indexing runs on the server.".into()
                        } else {
                            "Unggahan selesai; indeks berjalan di server.".into()
                        },
                        reload_users: false,
                        close_modal: "storage_upload",
                    });
                }
                Err(e) => {
                    let lock = e.is_unauthorized();
                    let _ = tx.send(BgEvent::AdminActionFailed {
                        gen,
                        req_id,
                        target_user_id: 0,
                        target: "storage_upload",
                        error: e.user_message(en),
                        lock_if_unauth: lock,
                    });
                }
            }
        });
    }

    pub fn switch_account(&mut self, id: &str, cx: &mut Context<Self>) {
        self.close_overlays();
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

    pub fn remove_account(&mut self, id: &str, cx: &mut Context<Self>) {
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
            if let Some(next_acct) = self.accounts.first().cloned() {
                self.switch_account(&next_acct.id, cx);
            } else {
                self.client = None;
                self.account_id.clear();
                self.route = Route::Login;
                self.login_is_add_account = false;
            }
        }
    }

    pub fn open_add_account(&mut self) {
        self.close_overlays();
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

    pub fn play_current_track(&mut self, explicit_start_ms: u64) {
        let Some(track) = self.current_track().cloned() else {
            return;
        };
        self.pending_resume_pos_ms = None;
        let gen = self.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let agen = self.account_gen.load(Ordering::SeqCst);
        self.last_ended_gen = None;
        self.lyrics.clear();
        self.plain_lyrics.clear();
        self.lyrics_source.clear();
        self.lyric_offset_ms = self.store.get_lyric_offset_ms(&track.id).unwrap_or(0);
        self.smooth_pos_ms = explicit_start_ms as f64;
        self.audio.mark_loading();
        self.audio.clear_next();
        self.persist_playback_session();

        let next_trk = self.resolve_upcoming_track();
        let pref = if self.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(self.settings.output_device.clone())
        };
        let exclusive = self.settings.exclusive_bit_perfect;
        let remember_pos = self.settings.remember_track_position;
        let auto_lyrics = self.settings.auto_lyrics_enabled;
        let gapless = self.settings.gapless_playback;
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
                    if gapless {
                        if let Some(nt) = next_trk {
                            if let Ok(ni) =
                                resolve_audio_input(&nt, &store, &acct_id_play, client.as_ref())
                                    .await
                            {
                                let _start_guard =
                                    start_lock.lock().unwrap_or_else(|e| e.into_inner());
                                if pgen.load(Ordering::SeqCst) == gen
                                    && agen_ref.load(Ordering::SeqCst) == agen
                                {
                                    audio.preload_next(ni);
                                }
                            }
                        }
                    }
                }
                Err(err) => {
                    if pgen.load(Ordering::SeqCst) == gen && agen_ref.load(Ordering::SeqCst) == agen
                    {
                        audio.stop();
                        let _ = tx.send(BgEvent::PlaybackError(err));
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
        self.shuffle_on = !self.shuffle_on;
        if self.shuffle_on && !self.queue.is_empty() {
            let cur = self.queue_index.unwrap_or(0);
            self.shuffle_order = build_shuffle_order(self.queue.len(), cur);
        } else {
            self.shuffle_order.clear();
        }
        self.persist_playback_session();
    }

    pub fn cycle_repeat_mode(&mut self) {
        self.repeat_mode = match self.repeat_mode.as_str() {
            "off" => "all".to_string(),
            "all" => "one".to_string(),
            _ => "off".to_string(),
        };
        self.persist_playback_session();
    }

    pub fn queue_move(&mut self, from: usize, to: usize) {
        if from >= self.queue.len() || to >= self.queue.len() || from == to {
            return;
        }
        let item = self.queue.remove(from);
        self.queue.insert(to, item);
        if let Some(cur) = self.queue_index {
            self.queue_index = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
        self.persist_playback_session();
    }

    pub fn queue_remove(&mut self, idx: usize) {
        if idx >= self.queue.len() {
            return;
        }
        let was_current = self.queue_index == Some(idx);
        self.queue.remove(idx);
        if self.queue.is_empty() {
            self.queue_index = None;
            self.audio.stop();
        } else if let Some(cur) = self.queue_index {
            if was_current {
                let next = idx.min(self.queue.len() - 1);
                self.queue_index = Some(next);
                self.play_current_track(0);
            } else if idx < cur {
                self.queue_index = Some(cur - 1);
            }
        }
        self.persist_playback_session();
    }

    pub fn queue_clear_upcoming(&mut self) {
        if let Some(cur) = self.queue_index {
            if cur < self.queue.len() {
                let keep = self.queue[cur].clone();
                self.queue = vec![keep];
                self.queue_index = Some(0);
                self.shuffle_order.clear();
                self.audio.clear_next();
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
        let tx = self.bg_tx.clone();
        let tid = track.id.clone();
        self.rt.spawn(async move {
            if let Err(e) = cli.set_favorite(&tid, next_active).await {
                let _ = tx.send(BgEvent::Toast(format!("Gagal mengubah favorit: {e}")));
            }
        });
    }

    pub fn open_playlist(&mut self, id: String, name: String) {
        self.selected_playlist_id = id.clone();
        self.selected_playlist_name = name.clone();
        self.playlist_tracks.clear();
        let Some(cli) = self.client.clone() else {
            return;
        };
        let tx = self.bg_tx.clone();
        let gen = self.account_gen.load(Ordering::SeqCst);
        let agen_ref = self.account_gen.clone();
        self.rt.spawn(async move {
            if let Ok(detail) = cli.get_playlist(&id).await {
                if agen_ref.load(Ordering::SeqCst) != gen {
                    return;
                }
                let _ = tx.send(BgEvent::PlaylistDetailLoaded {
                    gen,
                    id,
                    name,
                    tracks: detail.tracks,
                });
            }
        });
    }

    pub fn create_playlist(&mut self, name: String, tracks: Vec<String>) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let Some(cli) = self.client.clone() else {
            return;
        };
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            match cli.create_playlist(&trimmed, "").await {
                Ok(created) => {
                    for tid in tracks {
                        if !tid.starts_with("local::") {
                            let _ = cli.add_track_to_playlist(&created.id, &tid).await;
                        }
                    }
                    let _ = tx.send(BgEvent::VaultMutated(format!(
                        "Playlist \"{trimmed}\" dibuat."
                    )));
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::Toast(format!("Gagal membuat playlist: {e}")));
                }
            }
        });
    }

    pub fn delete_playlist(&mut self, id: String) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        self.playlists.retain(|p| p.id != id);
        if self.selected_playlist_id == id {
            self.selected_playlist_id.clear();
            self.playlist_tracks.clear();
        }
        let tx = self.bg_tx.clone();
        self.rt.spawn(async move {
            if let Err(e) = cli.delete_playlist(&id).await {
                let _ = tx.send(BgEvent::Toast(format!("Gagal menghapus playlist: {e}")));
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

    pub fn cancel_all_uploads_silent(&mut self) {
        self.upload_run_gen.fetch_add(1, Ordering::SeqCst);
        self.upload_cancel_all.store(true, Ordering::SeqCst);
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
        self.upload_progress = None;
    }

    pub fn cancel_all_uploads(&mut self) {
        let had = self.upload_progress.is_some();
        self.cancel_all_uploads_silent();
        if had {
            self.show_toast(if self.is_english() {
                "All uploads cancelled."
            } else {
                "Semua unggahan dibatalkan."
            });
        }
    }

    pub fn upload_vault_files(&mut self, paths: Vec<PathBuf>) {
        let Some(cli) = self.client.clone() else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let en = self.is_english();
        if self.upload_progress.is_some() {
            self.show_toast(if en {
                "An upload is already in progress. Cancel it first or wait."
            } else {
                "Unggahan sedang berlangsung. Batalkan dulu atau tunggu selesai."
            });
            return;
        }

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
        let first_name = paths[0]
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("audio.flac")
            .to_string();
        self.upload_progress = Some(UploadProgress {
            filename: format!("[1/{total_files}] {first_name}"),
            index: 1,
            total_files,
            sent_bytes: 0,
            total_bytes: std::fs::metadata(&paths[0]).map(|m| m.len()).unwrap_or(0),
            stage: "uploading".into(),
            pct: 0,
        });

        let tx = self.bg_tx.clone();
        let rt_inner = self.rt.clone();
        self.rt.spawn(async move {
            let mut ok_cnt = 0usize;
            let mut cancelled_cnt = 0usize;
            for (idx, p) in paths.into_iter().enumerate() {
                if run_gen_arc.load(Ordering::SeqCst) != run_gen
                    || cancel_all.load(Ordering::SeqCst)
                {
                    break;
                }
                cancel_file.store(false, Ordering::SeqCst);
                let fname = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("audio.flac")
                    .to_string();
                let cli_f = cli.clone();
                let tx_p = tx.clone();
                let fname_c = fname.clone();
                let cf = cancel_file.clone();
                let ca = cancel_all.clone();
                let rg_p = run_gen_arc.clone();
                let aid = active_id_slot.clone();

                let child = rt_inner.spawn(async move {
                    cli_f
                        .upload_vault_file_with_progress_cancellable(
                            &p,
                            &fname,
                            cf.clone(),
                            Some(aid),
                            move |sent, total, stage| {
                                if rg_p.load(Ordering::SeqCst) != run_gen
                                    || cf.load(Ordering::SeqCst)
                                    || ca.load(Ordering::SeqCst)
                                {
                                    return;
                                }
                                let pct = if total > 0 {
                                    ((sent * 100) / total).min(100) as u8
                                } else {
                                    0
                                };
                                let _ = tx_p.send(BgEvent::UploadUpdate {
                                    gen: run_gen,
                                    progress: Some(UploadProgress {
                                        filename: format!("[{}/{}] {}", idx + 1, total_files, fname_c),
                                        index: idx + 1,
                                        total_files,
                                        sent_bytes: sent,
                                        total_bytes: total,
                                        stage: stage.to_string(),
                                        pct,
                                    }),
                                });
                            },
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
                    Ok(Ok(())) => ok_cnt += 1,
                    _ if cancel_file.load(Ordering::SeqCst) => cancelled_cnt += 1,
                    _ => {}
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
                self.vault_edit_vis = "private".into();
            }
            [one] => {
                self.vault_edit_title = one.title.clone();
                self.vault_edit_artist = one.artist.clone();
                self.vault_edit_album = one.album.clone();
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

        if ids.len() == 1 {
            if title.is_empty() && artist.is_empty() && album.is_empty() {
                self.show_toast(if en {
                    "Enter at least one metadata field to save."
                } else {
                    "Isi minimal satu kolom metadata."
                });
                return;
            }
            let tid = ids[0].clone();
            if let Some(trk) = self.vault_tracks.iter().find(|t| t.id == tid).cloned() {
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

        // Bulk edit (2+ track, mis. satu album): ubah artis dan/atau album saja, judul TETAP milik masing-masing track.
        if artist.is_empty() && album.is_empty() {
            self.show_toast(if en {
                "Enter Artist and/or Album to apply to selected tracks."
            } else {
                "Isi Artis dan/atau Album untuk diterapkan ke track terpilih."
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
        // Terapkan langsung ke state memori agar Vault & Album Detail langsung berubah
        for list in [
            &mut self.vault_tracks,
            &mut self.library_tracks,
            &mut self.favorite_tracks,
            &mut self.detail_tracks,
            &mut self.queue,
        ] {
            for item in list.iter_mut() {
                if self.vault_selected.contains(&item.id) {
                    if !artist.is_empty() {
                        item.artist = artist.clone();
                    }
                    if !album.is_empty() {
                        item.album = album.clone();
                    }
                }
            }
        }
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
                let server_ok = match cli {
                    Some(ref c) => matches!(
                        c.update_vault_track_metadata(
                            &trk.id,
                            &next_title,
                            &next_artist,
                            &next_album,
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
                        track_no: trk.track_no,
                    });
                } else {
                    let _ = store.delete_track_meta_override(&trk.id);
                }
            }
            let msg = if local_count == 0 {
                if en {
                    format!("Updated artist/album for {total} tracks (titles preserved).")
                } else {
                    format!("Artis/album {total} lagu diperbarui (judul tetap).")
                }
            } else if en {
                format!("Saved artist/album locally for {local_count}/{total} tracks (titles preserved).")
            } else {
                format!("Artis/album disimpan lokal untuk {local_count}/{total} lagu (judul tetap).")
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
                Err(e) => StatsChartState::Error(e.to_string()),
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
        let agen_ref = self.account_gen.clone();
        let tx = self.bg_tx.clone();
        let code_opt = if needs_otp { Some(otp) } else { None };
        self.rt.spawn(async move {
            match cli
                .change_password_with_code(&cur, &next, code_opt.as_deref())
                .await
            {
                Ok(()) => {
                    if agen_ref.load(Ordering::SeqCst) == gen {
                        let _ = tx.send(BgEvent::Toast(if en {
                            "Password updated successfully.".into()
                        } else {
                            "Kata sandi berhasil diganti.".into()
                        }));
                    }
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
                        self.create_playlist(name, Vec::new());
                        self.active_input = None;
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
                    ActiveInput::AdminKeySearch => {
                        self.admin_keys_page = 1;
                        self.load_admin_keys();
                        self.active_input = None;
                    }
                    ActiveInput::AdminStorageUploadPath => {
                        self.admin_storage_upload();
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
            ActiveInput::CollectionsSearch => &self.collections_search,
            ActiveInput::QueuePlaylistName => &self.queue_playlist_name,
            ActiveInput::VaultEditTitle => &self.vault_edit_title,
            ActiveInput::VaultEditArtist => &self.vault_edit_artist,
            ActiveInput::VaultEditAlbum => &self.vault_edit_album,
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
            ActiveInput::AdminUnlockPassword => &self.admin_unlock_password,
            ActiveInput::AdminCreateUsername => &self.admin_create_username,
            ActiveInput::AdminCreateDisplay => &self.admin_create_display,
            ActiveInput::AdminCreatePassword => &self.admin_create_password,
            ActiveInput::AdminQuotaGb => &self.admin_quota_gb,
            ActiveInput::AdminResetPassword => &self.admin_reset_password,
            ActiveInput::AdminSetDurasi => &self.admin_set_durasi,
            ActiveInput::AdminSetKuotaIp => &self.admin_set_kuota_ip,
            ActiveInput::AdminSetKuotaKey => &self.admin_set_kuota_key,
            ActiveInput::AdminSetBudget => &self.admin_set_budget,
            ActiveInput::AdminSetConcurrent => &self.admin_set_concurrent,
            ActiveInput::AdminSetRate => &self.admin_set_rate,
            ActiveInput::AdminTplKeyDays => &self.admin_tpl_key_days,
            ActiveInput::AdminTplDailyTracks => &self.admin_tpl_daily_tracks,
            ActiveInput::AdminTplDailyMb => &self.admin_tpl_daily_mb,
            ActiveInput::AdminTplSlots => &self.admin_tpl_slots,
            ActiveInput::AdminTplVaultGb => &self.admin_tpl_vault_gb,
            ActiveInput::AdminTierSlug => &self.admin_tier_slug,
            ActiveInput::AdminTierName => &self.admin_tier_name,
            ActiveInput::AdminTierOrder => &self.admin_tier_order,
            ActiveInput::AdminTierKeyDays => &self.admin_tier_key_days,
            ActiveInput::AdminTierTracks => &self.admin_tier_tracks,
            ActiveInput::AdminTierMb => &self.admin_tier_mb,
            ActiveInput::AdminTierSlots => &self.admin_tier_slots,
            ActiveInput::AdminTierVaultGb => &self.admin_tier_vault_gb,
            ActiveInput::AdminKeySearch => &self.admin_keys_query,
            ActiveInput::AdminKeyCreateName => &self.admin_key_create_name,
            ActiveInput::AdminKeyCreateTracks => &self.admin_key_create_tracks,
            ActiveInput::AdminKeyCreateGb => &self.admin_key_create_gb,
            ActiveInput::AdminKeyCreateSlots => &self.admin_key_create_slots,
            ActiveInput::AdminKeyEditName => &self.admin_key_edit_name,
            ActiveInput::AdminKeyEditDays => &self.admin_key_edit_days,
            ActiveInput::AdminKeyEditTracks => &self.admin_key_edit_tracks,
            ActiveInput::AdminKeyEditGb => &self.admin_key_edit_gb,
            ActiveInput::AdminKeyEditSlots => &self.admin_key_edit_slots,
            ActiveInput::AdminStorageUploadPath => &self.admin_storage_upload_path,
            ActiveInput::AdminStorageSearch => &self.admin_storage_query,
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
            ActiveInput::CollectionsSearch => {
                self.collections_page = 0;
                &mut self.collections_search
            }
            ActiveInput::QueuePlaylistName => &mut self.queue_playlist_name,
            ActiveInput::VaultEditTitle => &mut self.vault_edit_title,
            ActiveInput::VaultEditArtist => &mut self.vault_edit_artist,
            ActiveInput::VaultEditAlbum => &mut self.vault_edit_album,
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
            ActiveInput::AdminUnlockPassword => &mut self.admin_unlock_password,
            ActiveInput::AdminCreateUsername => &mut self.admin_create_username,
            ActiveInput::AdminCreateDisplay => &mut self.admin_create_display,
            ActiveInput::AdminCreatePassword => &mut self.admin_create_password,
            ActiveInput::AdminQuotaGb => &mut self.admin_quota_gb,
            ActiveInput::AdminResetPassword => &mut self.admin_reset_password,
            ActiveInput::AdminSetDurasi => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_durasi
            }
            ActiveInput::AdminSetKuotaIp => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_kuota_ip
            }
            ActiveInput::AdminSetKuotaKey => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_kuota_key
            }
            ActiveInput::AdminSetBudget => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_budget
            }
            ActiveInput::AdminSetConcurrent => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_concurrent
            }
            ActiveInput::AdminSetRate => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_set_rate
            }
            ActiveInput::AdminTplKeyDays => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_tpl_key_days
            }
            ActiveInput::AdminTplDailyTracks => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_tpl_daily_tracks
            }
            ActiveInput::AdminTplDailyMb => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_tpl_daily_mb
            }
            ActiveInput::AdminTplSlots => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_tpl_slots
            }
            ActiveInput::AdminTplVaultGb => {
                self.admin_settings_dirty = true;
                self.admin_settings_save_req_id = self.admin_settings_save_req_id.wrapping_add(1);
                self.admin_settings_confirm_discard = false;
                &mut self.admin_tpl_vault_gb
            }
            ActiveInput::AdminTierSlug => &mut self.admin_tier_slug,
            ActiveInput::AdminTierName => &mut self.admin_tier_name,
            ActiveInput::AdminTierOrder => &mut self.admin_tier_order,
            ActiveInput::AdminTierKeyDays => &mut self.admin_tier_key_days,
            ActiveInput::AdminTierTracks => &mut self.admin_tier_tracks,
            ActiveInput::AdminTierMb => &mut self.admin_tier_mb,
            ActiveInput::AdminTierSlots => &mut self.admin_tier_slots,
            ActiveInput::AdminTierVaultGb => &mut self.admin_tier_vault_gb,
            ActiveInput::AdminKeySearch => &mut self.admin_keys_query,
            ActiveInput::AdminKeyCreateName => &mut self.admin_key_create_name,
            ActiveInput::AdminKeyCreateTracks => &mut self.admin_key_create_tracks,
            ActiveInput::AdminKeyCreateGb => &mut self.admin_key_create_gb,
            ActiveInput::AdminKeyCreateSlots => &mut self.admin_key_create_slots,
            ActiveInput::AdminKeyEditName => &mut self.admin_key_edit_name,
            ActiveInput::AdminKeyEditDays => &mut self.admin_key_edit_days,
            ActiveInput::AdminKeyEditTracks => &mut self.admin_key_edit_tracks,
            ActiveInput::AdminKeyEditGb => &mut self.admin_key_edit_gb,
            ActiveInput::AdminKeyEditSlots => &mut self.admin_key_edit_slots,
            ActiveInput::AdminStorageUploadPath => &mut self.admin_storage_upload_path,
            ActiveInput::AdminStorageSearch => &mut self.admin_storage_query,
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
        let text = format!("{} — {} ({})", track.title, track.artist, track.album);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.show_toast("Info lagu disalin ke papan klip.");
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

        // Poll job penyimpanan yang sedang berjalan (~500 ms), seperti web.
        if self.tick_counter % 15 == 0
            && self.admin_token.is_some()
            && self.admin_tab == "storage"
            && self
                .admin_storage_job
                .as_ref()
                .map(|j| j.status == "running")
                .unwrap_or(false)
        {
            self.load_admin_storage_job();
        }

        let mut dirty = false;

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
                    self.revoke_admin_token_sync_for_quit();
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

        // Transisi gapless
        let g_count = self.audio.gapless_transitions();
        if g_count > self.last_gapless_transitions {
            self.last_gapless_transitions = g_count;
            dirty = true;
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
                self.lyrics.clear();
                self.plain_lyrics.clear();
                self.lyrics_source.clear();
                self.smooth_pos_ms = 0.0;
                if let Some(new_trk) = self.current_track().cloned() {
                    self.lyric_offset_ms = self.store.get_lyric_offset_ms(&new_trk.id).unwrap_or(0);
                    self.persist_playback_session();
                    self.spawn_lyrics_fetch(new_trk, new_gen, self.settings.auto_lyrics_enabled);
                    if self.settings.gapless_playback {
                        if let Some(next_trk) = self.resolve_upcoming_track() {
                            let store = self.store.clone();
                            let audio = self.audio.clone();
                            let client = self.client.clone();
                            let pgen = self.playback_gen.clone();
                            let agen = self.account_gen.load(Ordering::SeqCst);
                            let agen_ref = self.account_gen.clone();
                            let start_lock = self.playback_start_lock.clone();
                            let acct_id = self.account_id.clone();
                            self.rt.spawn(async move {
                                if let Ok(ni) = resolve_audio_input(
                                    &next_trk,
                                    &store,
                                    &acct_id,
                                    client.as_ref(),
                                )
                                .await
                                {
                                    let _start_guard =
                                        start_lock.lock().unwrap_or_else(|e| e.into_inner());
                                    if pgen.load(Ordering::SeqCst) == new_gen
                                        && agen_ref.load(Ordering::SeqCst) == agen
                                    {
                                        audio.preload_next(ni);
                                    }
                                }
                            });
                        }
                    }
                }
            }
        }

        // Auto-advance saat lagu berakhir normal (+ sleep timer)
        if let Some(dl) = self.sleep_deadline {
            if now >= dl {
                self.sleep_deadline = None;
                self.sleep_label.clear();
                self.playback_gen.fetch_add(1, Ordering::SeqCst);
                self.audio.clear_next();
                self.audio.stop();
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

        // 5a. Animasi kilau slide pada lencana TIER (PRO/PREMIUM/OWNER) hanya saat terlihat
        if (self.route == Route::Profile || self.route == Route::Vault || self.account_popover_open)
            && crate::components::tier_sheen_phase().is_some()
        {
            dirty = true;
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
                        "04"
                    } else {
                        let threshold = vp_top + (vp_h * 0.28).min(180.0);
                        let mut chosen = "01";
                        for &(sec_id, child_ix) in
                            &[("01", 1usize), ("02", 3), ("03", 5), ("04", 7)]
                        {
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
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen || self.account_id != account_id {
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
                self.vault_quota = vault_quota;
                self.vault_tracks = vault_tracks;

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
                id,
                name,
                tracks,
            } => {
                if self.account_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if self.selected_playlist_id == id {
                    self.selected_playlist_name = name;
                    self.playlist_tracks = tracks;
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
            BgEvent::AdminUnlocked {
                gen,
                server_url,
                token,
                toast,
            } => {
                self.admin_unlock_handles.retain(|h| !h.is_finished());
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    self.revoke_token_async(&server_url, token);
                    return;
                }
                self.admin_mutating = false;
                self.admin_error.clear();
                self.admin_unlock_password.clear();
                self.revealed_inputs
                    .remove(&ActiveInput::AdminUnlockPassword);
                self.revealed_until
                    .remove(&ActiveInput::AdminUnlockPassword);
                self.admin_token = Some(token);
                self.show_toast(toast);
                self.load_admin_all();
            }
            BgEvent::AdminUnlockFailed { gen, error } => {
                self.admin_unlock_handles.retain(|h| !h.is_finished());
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_mutating = false;
                self.admin_error = error;
            }
            BgEvent::AdminStatsLoaded { gen, req_id, stats } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                if req_id != self.admin_stats_req_id {
                    return;
                }
                self.admin_stats = Some(stats);
            }
            BgEvent::AdminUsersLoaded { gen, req_id, users } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                if req_id != self.admin_users_req_id {
                    return;
                }
                let live_ids: HashSet<i64> = users.users.iter().map(|u| u.id).collect();
                self.admin_user_avatars.retain(|id, _| live_ids.contains(id));
                self.admin_user_avatar_versions
                    .retain(|id, _| live_ids.contains(id));
                if let Some(cli) = self.admin_client() {
                    let store = self.store.clone();
                    let tx = self.bg_tx.clone();
                    let server_url = self.server_url.clone();
                    let inflight = self.admin_user_avatar_inflight.clone();
                    let sem = self.admin_user_avatar_sem.clone();
                    for u in &users.users {
                        let avatar_url = u.avatar_url.trim().to_string();
                        if avatar_url.is_empty() {
                            self.admin_user_avatars.remove(&u.id);
                            self.admin_user_avatar_versions.remove(&u.id);
                            continue;
                        }
                        if self
                            .admin_user_avatar_versions
                            .get(&u.id)
                            .map(|prev| prev.as_str())
                            != Some(avatar_url.as_str())
                        {
                            self.admin_user_avatars.remove(&u.id);
                        }
                        self.admin_user_avatar_versions
                            .insert(u.id, avatar_url.clone());
                        let ver = avatar_url
                            .split("v=")
                            .nth(1)
                            .unwrap_or(&avatar_url)
                            .trim()
                            .to_string();
                        let cache_key = admin_avatar_cache_key(&server_url, u.id, &avatar_url);
                        if let Ok(Some(cached)) = store.read_or_write_cover(&cache_key, None) {
                            self.admin_user_avatars.insert(u.id, cached);
                            continue;
                        }
                        {
                            let mut set = inflight.lock().unwrap();
                            if !set.insert(cache_key.clone()) {
                                continue;
                            }
                        }
                        let uid = u.id;
                        let cli_c = cli.clone();
                        let store_c = store.clone();
                        let tx_c = tx.clone();
                        let inflight_c = inflight.clone();
                        let sem_c = sem.clone();
                        self.rt.spawn(async move {
                            let _guard = InflightKeyGuard {
                                set: inflight_c,
                                key: cache_key.clone(),
                            };
                            let Ok(_permit) = sem_c.acquire().await else {
                                return;
                            };
                            if let Ok(bytes) = cli_c.fetch_user_avatar_bytes(uid, &ver).await {
                                if let Ok(Some(path)) =
                                    store_c.read_or_write_cover(&cache_key, Some(&bytes))
                                {
                                    let _ = tx_c.send(BgEvent::AdminUserAvatarLoaded {
                                        gen,
                                        req_id,
                                        user_id: uid,
                                        avatar_url,
                                        path,
                                    });
                                }
                            }
                        });
                    }
                }
                self.admin_users = Some(users);
            }
            BgEvent::AdminUserAvatarLoaded {
                gen,
                req_id,
                user_id,
                avatar_url,
                path,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen
                    || req_id != self.admin_users_req_id
                {
                    return;
                }
                if self
                    .admin_user_avatar_versions
                    .get(&user_id)
                    .map(|v| v.as_str())
                    != Some(avatar_url.as_str())
                {
                    return;
                }
                self.admin_user_avatars.insert(user_id, path);
            }
            BgEvent::AdminSettingsLoaded {
                gen,
                req_id,
                settings,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if req_id != self.admin_settings_save_req_id {
                    self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                }
                if req_id != self.admin_settings_req_id {
                    return;
                }
                if !self.admin_settings_dirty {
                    let s = settings.settings.clone();
                    self.admin_set_durasi = s.durasi_maksimal_key.to_string();
                    self.admin_set_kuota_ip = s.kuota_per_ip.to_string();
                    self.admin_set_kuota_key = s.kuota_maks_per_key.to_string();
                    self.admin_set_budget = s.budget_harian.to_string();
                    self.admin_set_concurrent = s.stream_bersamaan.to_string();
                    self.admin_set_rate = s.buat_key_per_jam.to_string();
                    self.admin_settings_draft = s;
                    self.admin_tier_templates_draft = settings.tier_templates.clone();
                    let cur_tab = self.admin_tpl_tab.clone();
                    self.load_admin_tpl_inputs(&cur_tab);
                }
                self.admin_settings = Some(settings);
            }
            BgEvent::AdminKeysLoaded { gen, req_id, keys } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                if req_id != self.admin_keys_req_id {
                    return;
                }
                self.admin_keys_page = keys.page.max(1);
                self.admin_keys = Some(keys);
            }
            BgEvent::AdminKeyIssued {
                gen,
                req_id,
                name,
                plain,
            } => {
                let _ = req_id;
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_key_issued = Some((name, plain));
            }
            BgEvent::AdminStorageLoaded {
                gen,
                req_id,
                storage,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                if req_id != self.admin_storage_req_id {
                    return;
                }
                self.admin_storage_prefix = storage.prefix.clone();
                self.admin_storage = Some(storage);
            }
            BgEvent::AdminStorageJobLoaded { gen, req_id, job } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen
                    || req_id != self.admin_storage_job_req_id
                {
                    return;
                }
                let was_running = self
                    .admin_storage_job
                    .as_ref()
                    .map(|j| j.status == "running")
                    .unwrap_or(false);
                self.admin_storage_job_loading = false;
                let finished = job.as_ref().map(|j| j.status != "running").unwrap_or(true);
                self.admin_storage_job = job;
                if was_running && finished {
                    self.admin_storage_after.clear();
                    self.load_admin_storage();
                }
            }
            BgEvent::AdminOrganizePreviewLoaded {
                gen,
                req_id,
                preview,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen
                    || req_id != self.admin_modal_open_seq
                {
                    return;
                }
                self.admin_storage_organize = Some(preview);
            }
            BgEvent::AdminStorageUploadProgress {
                gen,
                req_id,
                sent,
                total,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen
                    || req_id != self.admin_storage_upload_req_id
                {
                    return;
                }
                let pct = if total > 0 {
                    (sent.saturating_mul(100) / total).min(100)
                } else {
                    0
                };
                self.admin_storage_progress = format!(
                    "{} / {} ({}%)",
                    format_bytes(sent as i64),
                    format_bytes(total as i64),
                    pct
                );
            }
            BgEvent::AdminActionDone {
                gen,
                req_id,
                target_user_id,
                toast,
                reload_users,
                close_modal,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if close_modal != "storage_upload" {
                    self.admin_mutating = false;
                }
                match close_modal {
                    "create" if req_id == self.admin_modal_open_seq => {
                        self.admin_create_open = false;
                        self.admin_create_password.clear();
                        self.revealed_inputs
                            .remove(&ActiveInput::AdminCreatePassword);
                        self.revealed_until
                            .remove(&ActiveInput::AdminCreatePassword);
                    }
                    "quota"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_quota_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_quota_user = None;
                        self.admin_quota_error.clear();
                    }
                    "reset"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_reset_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_reset_user = None;
                        self.admin_reset_password.clear();
                        self.revealed_inputs
                            .remove(&ActiveInput::AdminResetPassword);
                        self.revealed_until.remove(&ActiveInput::AdminResetPassword);
                    }
                    "disable"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_disable_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_disable_user = None;
                        self.admin_disable_error.clear();
                    }
                    "delete"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_delete_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_delete_user = None;
                        self.admin_delete_error.clear();
                    }
                    "settings" if req_id == self.admin_settings_save_req_id => {
                        self.admin_settings_dirty = false;
                        self.admin_settings_confirm_discard = false;
                    }
                    "key_create" if req_id == self.admin_modal_open_seq => {
                        self.admin_key_create_open = false;
                        self.admin_key_create_tier.clear();
                        self.admin_key_create_name.clear();
                        self.admin_key_create_tracks.clear();
                        self.admin_key_create_gb.clear();
                        self.admin_key_create_slots.clear();
                        self.admin_key_create_unlimited = false;
                        self.admin_key_create_error.clear();
                    }
                    "key_edit"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_key_edit.as_ref().map(|k| k.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_key_edit = None;
                        self.admin_key_edit_error.clear();
                    }
                    "key_confirm"
                        if req_id == self.admin_modal_open_seq
                            && (target_user_id == 0
                                || self.admin_key_confirm.as_ref().map(|k| k.id)
                                    == Some(target_user_id)) =>
                    {
                        self.admin_key_confirm = None;
                        self.admin_key_confirm_kind.clear();
                        self.admin_key_confirm_error.clear();
                    }
                    "storage_confirm" if req_id == self.admin_modal_open_seq => {
                        self.admin_storage_confirm.clear();
                        self.admin_storage_selected.clear();
                        self.admin_storage_organize = None;
                    }
                    "storage_upload" if req_id == self.admin_storage_upload_req_id => {
                        self.admin_storage_uploading = false;
                        self.admin_storage_progress.clear();
                        if let Some(active) = self.admin_storage_upload_active_path.take() {
                            if self.admin_storage_upload_path.trim().trim_matches('"') == active {
                                self.admin_storage_upload_path.clear();
                            }
                        }
                    }
                    "tier_modal" if req_id == self.admin_modal_open_seq => {
                        self.admin_tier_modal_open = false;
                        self.admin_tier_error.clear();
                    }
                    "tier_delete" if req_id == self.admin_modal_open_seq => {
                        self.admin_tier_delete_confirm = None;
                        self.admin_tier_delete_error.clear();
                    }
                    _ => {}
                }
                if !toast.is_empty() {
                    self.show_toast(toast);
                }
                if reload_users {
                    self.load_admin_users();
                    self.load_admin_stats();
                }
                match close_modal {
                    "tier_modal" | "tier_delete" => {
                        self.load_admin_settings();
                    }
                    "key_create" | "key_edit" | "key_confirm" => {
                        self.load_admin_keys();
                        self.load_admin_stats();
                    }
                    "storage_confirm" | "storage_upload" => {
                        self.load_admin_storage();
                        self.load_admin_storage_job();
                    }
                    "storage_job_cancel" => {
                        self.load_admin_storage_job();
                    }
                    _ => {}
                }
            }
            BgEvent::AdminActionFailed {
                gen,
                req_id,
                target_user_id,
                target,
                error,
                lock_if_unauth,
            } => {
                if self.admin_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                let is_load = matches!(
                    target,
                    "stats" | "users" | "settings_load" | "keys_load" | "storage_load"
                );
                if target == "storage_job_load" {
                    self.admin_storage_job_loading = false;
                } else if is_load {
                    self.admin_loading_count = self.admin_loading_count.saturating_sub(1);
                } else if target != "storage_upload" {
                    self.admin_mutating = false;
                }
                if lock_if_unauth {
                    self.revoke_admin_token_async();
                    self.admin_error = error;
                    return;
                }
                match target {
                    "create" if req_id == self.admin_modal_open_seq => {
                        self.admin_create_error = error;
                    }
                    "tier_modal" if req_id == self.admin_modal_open_seq => {
                        self.admin_tier_error = error;
                    }
                    "tier_delete" if req_id == self.admin_modal_open_seq => {
                        if self.admin_tier_delete_confirm.is_some() {
                            self.admin_tier_delete_error = error.clone();
                        } else {
                            self.admin_error = error.clone();
                        }
                        self.show_toast(error);
                    }
                    "quota"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_quota_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_quota_error = error;
                    }
                    "reset"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_reset_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_reset_error = error;
                    }
                    "disable"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_disable_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_disable_error = error;
                    }
                    "delete"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_delete_user.as_ref().map(|u| u.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_delete_error = error;
                    }
                    "stats" if req_id == self.admin_stats_req_id => {
                        self.admin_error = error;
                    }
                    "users" if req_id == self.admin_users_req_id => {
                        self.admin_error = error;
                    }
                    "settings_load" if req_id == self.admin_settings_req_id => {
                        self.admin_error = error;
                    }
                    "settings_save" if req_id == self.admin_settings_save_req_id => {
                        self.admin_error = error;
                    }
                    "keys_load" if req_id == self.admin_keys_req_id => {
                        self.admin_error = error;
                    }
                    "storage_load" if req_id == self.admin_storage_req_id => {
                        self.admin_error = error;
                    }
                    "key_create" if req_id == self.admin_modal_open_seq => {
                        self.admin_key_create_error = error;
                    }
                    "key_edit"
                        if req_id == self.admin_modal_open_seq
                            && self.admin_key_edit.as_ref().map(|k| k.id)
                                == Some(target_user_id) =>
                    {
                        self.admin_key_edit_error = error;
                    }
                    "key_confirm"
                        if req_id == self.admin_modal_open_seq
                            && (target_user_id == 0
                                || self.admin_key_confirm.as_ref().map(|k| k.id)
                                    == Some(target_user_id)) =>
                    {
                        self.admin_key_confirm_error = error;
                    }
                    "storage_job_load" if req_id == self.admin_storage_job_req_id => {
                        self.admin_storage_error = error;
                    }
                    "storage" | "storage_confirm" if req_id == self.admin_modal_open_seq => {
                        self.admin_storage_error = error;
                    }
                    "storage_upload" if req_id == self.admin_storage_upload_req_id => {
                        if target == "storage_upload" {
                            self.admin_storage_uploading = false;
                            self.admin_storage_upload_active_path = None;
                            self.admin_storage_progress.clear();
                        }
                        self.admin_storage_error = error;
                    }
                    _ => {}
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
                self.billing_sub = subscription;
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
        }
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
        let account_id = self.account_id.clone();
        let tx = self.bg_tx.clone();
        let en = self.is_english();
        self.billing_loading = true;
        self.billing_error.clear();
        self.billing_channels_error.clear();
        self.rt.spawn(async move {
            let plans = cli.billing_plans().await.map_err(|e| e.user_message(en));
            let channels = cli
                .billing_channels()
                .await
                .map(|r| r.channels)
                .map_err(|e| e.user_message(en));
            let subscription = cli.billing_subscription().await.ok();
            let orders = cli.billing_orders().await.unwrap_or_default();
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
        if !q.is_empty() {
            out.retain(|a| {
                a.album.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q)
            });
        }
        match self.browse_sort.as_str() {
            "title" => out.sort_by(|a, b| a.album.to_lowercase().cmp(&b.album.to_lowercase())),
            "artist" => out.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
            "quality" => {
                let mut rank_map: HashMap<(String, String), u8> = HashMap::new();
                for t in self.library_tracks.iter().chain(self.local_tracks.iter()) {
                    let r = if t.is_hi_res() {
                        2u8
                    } else if t.is_lossless() {
                        1u8
                    } else {
                        0u8
                    };
                    let alb_key = if t.album.trim().is_empty() {
                        "single / tanpa album".to_string()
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
        if self.browse_hi_res_only {
            out.retain(|t| t.is_hi_res());
        }
        if !q.is_empty() {
            out.retain(|t| {
                t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            });
        }
        match self.browse_sort.as_str() {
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

/// Mencocokkan track terhadap ringkasan album (mendukung album_artist kompilasi, beda kapitalisasi,
/// serta track tanpa tag album yang dikelompokkan sebagai `"Single / Tanpa Album"`).
pub fn track_matches_album(t: &PlayerTrack, album: &AlbumSummary) -> bool {
    let want_alb = album.album.trim();
    let alb_ok = if want_alb.eq_ignore_ascii_case("Single / Tanpa Album") {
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
) -> Result<AudioInput, String> {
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
            .map_err(|e| e.user_message(true))?;
        let url = cli.resolve_asset_url(&stream.url);
        let auth_header = cli.stream_auth_header(&stream);
        let bps = if trk.size_bytes > 0 && trk.duration_ms > 1000 {
            Some(((trk.size_bytes as u64) * 1000) / (trk.duration_ms as u64))
        } else {
            None
        };
        return Ok(AudioInput::HttpUrl {
            url,
            codec_hint,
            expected_bytes_per_sec: bps,
            auth_header,
        });
    }
    Err("Tidak terhubung ke server BANKSAL.".to_string())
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
}
