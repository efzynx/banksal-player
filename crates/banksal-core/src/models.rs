use serde::{Deserialize, Serialize};

/// Informasi sesi autentikasi dari `GET/POST /api/v1/session`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct SessionResponse {
    pub authenticated: bool,
    #[serde(default)]
    pub csrf: Option<String>,
    #[serde(default)]
    pub user: Option<UserInfo>,
    #[serde(default)]
    pub server: ApiServer,
}

fn default_true() -> bool {
    true
}

/// Menyeragamkan nama tier server: alias lama `vvip` dipetakan ke `premium`.
pub fn normalize_tier(raw: &str) -> String {
    let norm = raw.trim().to_ascii_lowercase();
    match norm.as_str() {
        "" => "free".to_string(),
        "vvip" => "premium".to_string(),
        _ => norm,
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct UserInfo {
    pub id: i64,
    pub username: String,
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub email_verified: bool,
    #[serde(default)]
    pub pending_email: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub tier_name: String,
    #[serde(default)]
    pub tier_color: String,
    #[serde(default = "default_true")]
    pub can_stream: bool,
    #[serde(default = "default_true")]
    pub can_download: bool,
    #[serde(default)]
    pub storage_quota_bytes: i64,
    #[serde(default)]
    pub storage_used_bytes: i64,
    #[serde(default)]
    pub byo_storage_enabled: bool,
    #[serde(default)]
    pub byo_active: bool,
}

/// Respons endpoint profil (`GET/PATCH /api/v1/me/profile`, avatar, dll.).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ProfileResponse {
    #[serde(default)]
    pub user: UserInfo,
}

/// Respons `GET /api/v1/me/username/check`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct UsernameCheckResponse {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub valid: bool,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub unchanged: bool,
    #[serde(default)]
    pub reason: String,
}

/// Respons `PATCH /api/v1/me/profile` termasuk penanda verifikasi email tertunda.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ProfileUpdateResponse {
    #[serde(default)]
    pub user: UserInfo,
    #[serde(default)]
    pub verification_sent: bool,
    #[serde(default)]
    pub pending_email: String,
    #[serde(default)]
    pub expires_at: i64,
}

/// Respons `POST /api/v1/me/email/request`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct EmailRequestResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub pending_email: String,
    #[serde(default)]
    pub expires_at: i64,
    #[serde(default)]
    pub user: UserInfo,
}

/// Respons `POST /api/v1/me/password/code`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct PasswordCodeResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub expires_at: i64,
    #[serde(default)]
    pub email_masked: String,
}

/// Respons `POST /api/v1/password-reset/request`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct PasswordResetRequestResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub message: String,
}

/// Hasil pembaruan visibilitas banyak track Vault (`PATCH /api/v1/me/vault/visibility`).
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct VaultVisibilityUpdateResponse {
    #[serde(default)]
    pub updated: i64,
    #[serde(default)]
    pub visibility: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ApiServer {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub library_mode: String,
    #[serde(default)]
    pub storage: String,
    #[serde(default)]
    pub dashboard: Option<String>,
    #[serde(default)]
    pub email_configured: bool,
}

/// Respons error standar JSON dari API BANKSAL.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ApiErrorBody {
    pub error: String,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

/// Ringkasan album terkelola (`GET /api/v1/library/albums`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AlbumSummary {
    pub album: String,
    pub artist: String,
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub cover_hash: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub added_at: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AlbumsPage {
    #[serde(default)]
    pub albums: Vec<AlbumSummary>,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
}

/// Ringkasan artis (`GET /api/v1/library/artists`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ArtistSummary {
    pub artist: String,
    #[serde(default)]
    pub album_count: i64,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub cover_hash: String,
    #[serde(default)]
    pub cover_url: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ArtistsPage {
    #[serde(default)]
    pub artists: Vec<ArtistSummary>,
    #[serde(default)]
    pub total: i64,
}

/// Track audio lengkap (`GET /api/v1/library/tracks` dan antrean lokal).
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct PlayerTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub album_artist: String,
    #[serde(default)]
    pub track_no: i32,
    #[serde(default)]
    pub disc_no: i32,
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(default)]
    pub duration: i64,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub container: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub sample_rate: i32,
    #[serde(default)]
    pub bit_depth: i32,
    #[serde(default)]
    pub channels: i32,
    #[serde(default)]
    pub bitrate: i64,
    #[serde(default)]
    pub size_bytes: i64,
    #[serde(default)]
    pub isrc: String,
    #[serde(default)]
    pub cover_hash: String,
    #[serde(default)]
    pub cover_url: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub visibility: String,
    #[serde(default = "default_true")]
    pub download_allowed: bool,
    #[serde(default)]
    pub download_deny_reason: String,
    #[serde(default)]
    pub owner_user_id: i64,
    #[serde(default)]
    pub owner_username: String,
    #[serde(default)]
    pub owner_display: String,
    #[serde(default)]
    pub storage_id: Option<String>,
    #[serde(default)]
    pub has_lyrics: bool,
    #[serde(default)]
    pub lyrics_synced: bool,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub replay_gain_track_db: Option<f32>,
    #[serde(default)]
    pub replay_gain_album_db: Option<f32>,
}

/// Snapshot sesi pemutaran yang disimpan agar antrean & posisi bertahan lintas restart proses.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct PlaybackSessionSnapshot {
    pub queue: Vec<PlayerTrack>,
    pub current_index: usize,
    pub position_ms: u64,
    pub shuffle_on: bool,
    pub repeat_on: bool,
    pub repeat_mode: String,
    pub updated_at: i64,
}

/// Posisi terakhir yang ditempuh untuk satu track (resume per lagu).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct TrackProgress {
    pub track_key: String,
    pub position_ms: u64,
    pub duration_ms: i64,
    pub updated_at: i64,
}

impl PlayerTrack {
    /// Format teknis Hi-Res ringkas (`24/96`, `16/44`, dll.) untuk lencana kartu & status DAC.
    pub fn short_spec(&self) -> String {
        if self.bit_depth > 0 && self.sample_rate > 0 {
            let khz = (self.sample_rate as f64) / 1000.0;
            if (khz - khz.round()).abs() < 0.05 {
                return format!("{}/{}", self.bit_depth, khz.round() as i32);
            }
            return format!("{}/{:.1}", self.bit_depth, khz);
        }
        if self.codec.is_empty() {
            "FLAC".to_string()
        } else {
            self.codec.to_uppercase()
        }
    }

    /// Format teknis lengkap untuk tampilan Main Player Turntable (`N02`).
    pub fn full_spec_line(&self) -> String {
        let mut parts = Vec::new();
        if !self.album.is_empty() {
            parts.push(self.album.to_uppercase());
        }
        if self.bit_depth > 0 && self.sample_rate > 0 {
            let khz = self.sample_rate as f64 / 1000.0;
            let khz_str = if (khz - khz.round()).abs() < 0.05 {
                format!("{} KHZ", khz.round() as i32)
            } else {
                format!("{:.1} KHZ", khz)
            };
            parts.push(format!("{}-BIT / {}", self.bit_depth, khz_str));
        }
        if !self.codec.is_empty() {
            parts.push(self.codec.to_uppercase());
        }
        parts.join(" · ")
    }

    /// `true` bila track berasal dari Vault Pribadi yang dibagikan ke katalog publik.
    pub fn is_public_vault(&self) -> bool {
        self.scope == "personal"
            && matches!(
                self.visibility.trim().to_ascii_lowercase().as_str(),
                "public_stream" | "public_download"
            )
    }

    /// Kredit pemilik untuk track Vault publik (mis. `"ADMIN (@owner)"` atau `"@owner"`).
    pub fn public_vault_credit(&self) -> String {
        if !self.is_public_vault() {
            return String::new();
        }
        let display = self.owner_display.trim();
        let username = self.owner_username.trim();
        if !display.is_empty() && !username.is_empty() && !display.eq_ignore_ascii_case(username) {
            format!("{display} (@{username})")
        } else if !username.is_empty() {
            format!("@{username}")
        } else if !display.is_empty() {
            display.to_string()
        } else {
            String::new()
        }
    }

    /// Mengembalikan `true` hanya untuk codec lossless terverifikasi.
    /// Jika `codec` kosong pada kontainer `m4a`/`mp4` (yang bisa berisi AAC lossy maupun ALAC
    /// lossless), hanya anggap lossless bila metadata `quality` secara eksplisit menyatakan
    /// lossless — jangan pernah cocokkan `"HIGH"` atau substring `"hi"`.
    pub fn is_lossless(&self) -> bool {
        let c = self.codec.trim().to_ascii_lowercase();
        if c.is_empty() {
            let ct = self.container.trim().to_ascii_lowercase();
            if matches!(ct.as_str(), "m4a" | "mp4") {
                let q = self.quality.trim().to_ascii_lowercase();
                return matches!(
                    q.as_str(),
                    "lossless" | "hi-res" | "hi_res" | "hi-res lossless" | "hi_res_lossless"
                );
            }
            return !matches!(
                ct.as_str(),
                "mp3" | "aac" | "opus" | "ogg" | "vorbis" | "wma" | "webm"
            );
        }
        matches!(
            c.as_str(),
            "flac" | "alac" | "wav" | "aiff" | "aif" | "dsd" | "dsf" | "dff" | "pcm"
        )
    }

    /// Hi-Res Lossless bila bit depth > 16 atau sample rate > 48 kHz pada codec lossless.
    pub fn is_hi_res(&self) -> bool {
        self.is_lossless() && (self.bit_depth > 16 || self.sample_rate > 48_000)
    }

    /// Label kualitas ramah pengguna: `Hi-Res Lossless`, `Lossless`, atau nama codec lossy.
    pub fn quality_label(&self) -> String {
        if self.is_hi_res() {
            "Hi-Res Lossless".to_string()
        } else if self.is_lossless() {
            "Lossless".to_string()
        } else if !self.codec.trim().is_empty() {
            self.codec.trim().to_uppercase()
        } else if !self.container.trim().is_empty() {
            self.container.trim().to_uppercase()
        } else {
            "Audio".to_string()
        }
    }

    pub fn sample_format_text(&self) -> String {
        let sr = if self.sample_rate > 0 {
            let khz = self.sample_rate as f64 / 1000.0;
            if (khz - khz.round()).abs() < 0.05 {
                format!("{} kHz", khz.round() as i32)
            } else {
                format!("{:.1} kHz", khz)
            }
        } else {
            "—".to_string()
        };
        if self.bit_depth > 0 {
            format!("{}-bit / {}", self.bit_depth, sr)
        } else {
            sr
        }
    }

    pub fn bitrate_text(&self) -> String {
        let bps = if self.bitrate > 0 {
            self.bitrate
        } else if self.size_bytes > 0 && self.duration_ms > 0 {
            (self.size_bytes * 8 * 1000) / self.duration_ms
        } else {
            0
        };
        if bps <= 0 {
            "—".to_string()
        } else {
            format!("{} kbps", (bps + 500) / 1000)
        }
    }

    pub fn channels_text(&self) -> String {
        match self.channels {
            1 => "1 ch (Mono)".to_string(),
            2 => "2 ch (Stereo)".to_string(),
            n if n > 2 => format!("{n} ch"),
            _ => "2 ch (Stereo)".to_string(),
        }
    }

    pub fn size_text(&self) -> String {
        if self.size_bytes <= 0 {
            "—".to_string()
        } else {
            let mb = (self.size_bytes as f64) / (1024.0 * 1024.0);
            format!("{mb:.1} MB")
        }
    }

    pub fn codec_container_text(&self) -> String {
        let codec = if self.codec.is_empty() {
            "FLAC".to_string()
        } else {
            self.codec.to_uppercase()
        };
        let cont = self.container.trim().to_uppercase();
        if cont.is_empty() || cont == codec {
            codec
        } else {
            format!("{codec} ({cont})")
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TracksPage {
    #[serde(default)]
    pub tracks: Vec<PlayerTrack>,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AlbumDetailResponse {
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub tracks: Vec<PlayerTrack>,
    #[serde(default)]
    pub total: i64,
}

/// Respons stream presigned atau endpoint `/media` (`GET /api/v1/library/tracks/{id}/stream`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct StreamResponse {
    pub track_id: String,
    pub url: String,
    #[serde(default)]
    pub direct: bool,
    #[serde(default)]
    pub expires_in: i64,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub container: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub mime_type: String,
    #[serde(default)]
    pub sample_rate: i32,
    #[serde(default)]
    pub bit_depth: i32,
    #[serde(default)]
    pub channels: i32,
    #[serde(default)]
    pub bitrate: i64,
    #[serde(default)]
    pub size_bytes: i64,
    #[serde(default)]
    pub scope: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct LyricWord {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<LyricWord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LyricsResponse {
    pub track_id: String,
    #[serde(default)]
    pub synced: bool,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlaylistsResponse {
    #[serde(default)]
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PlaylistCreatedResponse {
    pub playlist: PlaylistSummary,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct PlaylistDetailResponse {
    pub playlist: PlaylistSummary,
    #[serde(default)]
    pub tracks: Vec<PlayerTrack>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FavoritesResponse {
    #[serde(default)]
    pub tracks: Vec<PlayerTrack>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct HistoryItem {
    pub id: i64,
    pub played_at: i64,
    #[serde(default)]
    pub duration_played_ms: i64,
    #[serde(default)]
    pub source_client: String,
    pub track: PlayerTrack,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct HistoryResponse {
    #[serde(default)]
    pub history: Vec<HistoryItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct VaultQuota {
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub tier_name: String,
    #[serde(default)]
    pub tier_color: String,
    #[serde(default)]
    pub quota_bytes: i64,
    #[serde(default)]
    pub quota_unlimited: bool,
    #[serde(default)]
    pub used_bytes: i64,
    #[serde(default)]
    pub remaining_bytes: i64,
    #[serde(default)]
    pub byo_enabled: bool,
    #[serde(default)]
    pub byo_active: bool,
    #[serde(default)]
    pub byo_expires_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TokenMeta {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub scopes: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TokenCreatedResponse {
    #[serde(default)]
    pub token: TokenMeta,
    #[serde(default)]
    pub plain: String,
}

fn default_ui_style() -> String {
    if cfg!(target_os = "android") {
        "default".to_string()
    } else {
        "neumorphism".to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    #[default]
    Dark,
    Light,
}

/// Setelan lokal player sesuai spesifikasi `N03` (Audio, Animasi, Tema & Cache).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub output_device: String,
    pub direct_dac_device: String,
    pub exclusive_bit_perfect: bool,
    pub bit_perfect_app_volume: bool,
    pub bit_perfect_volume_mode: String,
    pub channel_mode: String,
    pub gapless_playback: bool,
    pub replay_gain_mode: String,
    pub buffer_ms: u32,
    pub spin_disc: bool,
    pub reduce_motion: bool,
    pub depth_aura: bool,
    pub browse_queue_inspector: bool,
    pub theme: ThemeMode,
    pub ui_scale_pct: u32,
    pub main_player_mode: String,
    pub background_playback: bool,
    pub volume: f32,
    pub muted: bool,
    pub android_pcm_format: String,
    pub android_perf_mode: String,
    pub local_music_enabled: bool,
    pub local_music_mode: String,
    pub local_music_folder: String,
    pub local_skip_short_enabled: bool,
    pub local_min_duration_secs: u32,
    pub local_skip_banksal_folder: bool,
    pub language: String,
    pub auto_lyrics_enabled: bool,
    pub color_scheme: String,
    #[serde(default = "default_ui_style")]
    pub ui_style: String,
    pub cover_glow_enabled: bool,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_preamp_db: f32,
    pub eq_bands: [f32; 10],
    pub usb_hotplug_auto_switch: bool,
    pub usb_detach_auto_pause: bool,
    pub auto_eject_dac_on_close: bool,
    pub output_profiles_enabled: bool,
    pub active_output_profile_key: String,
    pub crossfade_secs: u32,
    pub replay_gain_bypass_bit_perfect: bool,
    pub eq_mode: String,
    pub peq_profile_name: String,
    pub peq_filters: Vec<PeqFilter>,
    pub balance_lr_db: f32,
    pub crossfeed_enabled: bool,
    pub crossfeed_level: f32,
    /// Ingat posisi terakhir tiap lagu dan lanjutkan dari titik tersebut saat diputar ulang.
    pub remember_track_position: bool,
    /// Target prefetch streaming ke depan (detik, default 6).
    pub stream_prefetch_secs: u32,
    /// Batas ukuran cache streaming sementara (MB, default 512).
    pub stream_cache_max_mb: u32,
    /// Aktifkan cache streaming sementara berbasis chunk.
    pub stream_cache_enabled: bool,
    /// Skala ukuran piringan turntable di Main Player (70–160%).
    #[serde(default = "default_turntable_scale_pct")]
    pub turntable_scale_pct: u32,
    /// Skala ukuran teks judul/artis di Main Player (75–150%).
    #[serde(default = "default_player_text_scale_pct")]
    pub player_text_scale_pct: u32,
    /// Intensitas glow pada lirik aktif (0–150%).
    #[serde(default = "default_lyric_glow_pct")]
    pub lyric_glow_pct: u32,
    /// Intensitas blur pada lirik tidak aktif (0–100%).
    #[serde(default = "default_lyric_blur_pct")]
    pub lyric_blur_pct: u32,
}

fn default_turntable_scale_pct() -> u32 {
    100
}

fn default_player_text_scale_pct() -> u32 {
    100
}

fn default_lyric_glow_pct() -> u32 {
    100
}

fn default_lyric_blur_pct() -> u32 {
    55
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            output_device: String::new(),
            direct_dac_device: "auto".to_string(),
            exclusive_bit_perfect: false,
            bit_perfect_app_volume: cfg!(target_os = "android"),
            bit_perfect_volume_mode: "auto".to_string(),
            channel_mode: "auto".to_string(),
            gapless_playback: true,
            replay_gain_mode: "album".to_string(),
            buffer_ms: 64,
            spin_disc: true,
            reduce_motion: false,
            depth_aura: true,
            browse_queue_inspector: true,
            theme: ThemeMode::System,
            ui_scale_pct: 100,
            main_player_mode: "turntable".to_string(),
            background_playback: true,
            volume: 0.85,
            muted: false,
            android_pcm_format: "auto".to_string(),
            android_perf_mode: "low_latency".to_string(),
            local_music_enabled: true,
            local_music_mode: "auto".to_string(),
            local_music_folder: "/storage/emulated/0/Music".to_string(),
            local_skip_short_enabled: true,
            local_min_duration_secs: 45,
            local_skip_banksal_folder: true,
            language: "en".to_string(),
            auto_lyrics_enabled: true,
            color_scheme: "amber".to_string(),
            ui_style: default_ui_style(),
            cover_glow_enabled: true,
            eq_enabled: false,
            eq_preset: "flat".to_string(),
            eq_preamp_db: 0.0,
            eq_bands: [0.0; 10],
            usb_hotplug_auto_switch: true,
            usb_detach_auto_pause: true,
            auto_eject_dac_on_close: true,
            output_profiles_enabled: true,
            active_output_profile_key: String::new(),
            crossfade_secs: 0,
            replay_gain_bypass_bit_perfect: true,
            eq_mode: "geq".to_string(),
            peq_profile_name: String::new(),
            peq_filters: Vec::new(),
            balance_lr_db: 0.0,
            crossfeed_enabled: false,
            crossfeed_level: 0.35,
            remember_track_position: true,
            stream_prefetch_secs: 6,
            stream_cache_max_mb: 512,
            stream_cache_enabled: true,
            turntable_scale_pct: default_turntable_scale_pct(),
            player_text_scale_pct: default_player_text_scale_pct(),
            lyric_glow_pct: default_lyric_glow_pct(),
            lyric_blur_pct: default_lyric_blur_pct(),
        }
    }
}

/// Jenis filter Parametric EQ untuk IEM/Headphone (kompatibel AutoEQ / Squiglink).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PeqFilterType {
    #[default]
    Peaking,
    LowShelf,
    HighShelf,
}

/// Satu filter biquad Parametric EQ.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PeqFilter {
    pub enabled: bool,
    pub filter_type: PeqFilterType,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl Default for PeqFilter {
    fn default() -> Self {
        Self {
            enabled: true,
            filter_type: PeqFilterType::Peaking,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 1.41,
        }
    }
}

/// Hasil parsing teks profil AutoEQ `.txt`.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct AutoEqParseResult {
    pub name: String,
    pub preamp_db: f32,
    pub filters: Vec<PeqFilter>,
}

/// Tag ReplayGain standar (ID3/Vorbis/MP4/R128) yang dibaca langsung dari metadata file.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct ReplayGainInfo {
    pub track_gain_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain_db: Option<f32>,
    pub album_peak: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingPlan {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub badge_color: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub price_monthly_idr: i64,
    #[serde(default)]
    pub price_yearly_idr: i64,
    #[serde(default)]
    pub can_stream: bool,
    #[serde(default)]
    pub can_download: bool,
    #[serde(default)]
    pub exempt_stream_quota: bool,
    #[serde(default)]
    pub byo_enabled: bool,
    #[serde(default)]
    pub vault_quota_gb: i32,
    #[serde(default)]
    pub vault_unlimited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingPlansResponse {
    #[serde(default)]
    pub billing_enabled: bool,
    #[serde(default)]
    pub donation_min_idr: i64,
    #[serde(default)]
    pub donation_max_idr: i64,
    #[serde(default)]
    pub plans: Vec<BillingPlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingChannel {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub channel_type: String,
    #[serde(default)]
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingChannelsResponse {
    #[serde(default)]
    pub billing_enabled: bool,
    #[serde(default)]
    pub channels: Vec<BillingChannel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingInstrument {
    pub kind: String,
    #[serde(default)]
    pub channel_code: String,
    #[serde(default)]
    pub qr_string: String,
    #[serde(default)]
    pub qr_image_url: String,
    #[serde(default)]
    pub merchant_name: String,
    #[serde(default)]
    pub merchant_city: String,
    #[serde(default)]
    pub bank_code: String,
    #[serde(default)]
    pub va_number: String,
    #[serde(default)]
    pub payment_code: String,
    #[serde(default)]
    pub action_url: String,
    #[serde(default)]
    pub expires_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingOrder {
    pub id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub tier_slug: String,
    #[serde(default)]
    pub billing_period: String,
    #[serde(default)]
    pub base_amount_idr: i64,
    #[serde(default)]
    pub unique_code: i32,
    #[serde(default)]
    pub amount_idr: i64,
    #[serde(default)]
    pub channel_code: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub mayar_transaction_id: String,
    #[serde(default)]
    pub payment_link: String,
    #[serde(default)]
    pub instrument: Option<BillingInstrument>,
    #[serde(default)]
    pub instrument_expires_at: i64,
    #[serde(default)]
    pub invoice_expires_at: i64,
    #[serde(default)]
    pub period_start: i64,
    #[serde(default)]
    pub period_end: i64,
    #[serde(default)]
    pub payer_note: String,
    #[serde(default)]
    pub reviewed_at: i64,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub reused: bool,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingCheckoutInput {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier_slug: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_period: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_idr: Option<i64>,
    pub channel_code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cashtag: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingConfirmInput {
    pub payer_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingOrderResponse {
    pub order: BillingOrder,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingOrdersResponse {
    #[serde(default)]
    pub orders: Vec<BillingOrder>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingSubscription {
    pub user_id: i64,
    #[serde(default)]
    pub tier_slug: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub billing_period: String,
    #[serde(default)]
    pub current_period_start: i64,
    #[serde(default)]
    pub current_period_end: i64,
    #[serde(default)]
    pub grace_until: i64,
    #[serde(default)]
    pub last_transaction_id: String,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BillingSubscriptionResponse {
    #[serde(default)]
    pub billing_enabled: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub tier_name: String,
    #[serde(default)]
    pub tier_color: String,
    #[serde(default)]
    pub tier_sort_order: i32,
    #[serde(default)]
    pub tier_price_monthly_idr: i64,
    #[serde(default)]
    pub tier_source: String,
    #[serde(default)]
    pub access_active: bool,
    #[serde(default)]
    pub in_grace: bool,
    #[serde(default)]
    pub subscription: Option<BillingSubscription>,
}

/// Akun tersimpan untuk fitur Switch Akun di Profil (`N04` & `N05`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedAccount {
    pub id: String,
    pub server_url: String,
    pub username: String,
    #[serde(default)]
    pub server_user_id: i64,
    pub tier: String,
    pub token: String,
    pub token_hint: String,
    pub active: bool,
}

/// Ringkasan artis teratas dari `GET /api/v1/me/stats`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct TopArtistStat {
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub plays: i64,
    #[serde(default)]
    pub ratio: f32,
}

/// Ringkasan lagu teratas dari `GET /api/v1/me/stats`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct TopSongStat {
    #[serde(default)]
    pub track: PlayerTrack,
    #[serde(default)]
    pub plays: i64,
}

/// Satu titik/batang grafik aktivitas mendengarkan per periode (harian/mingguan/bulanan/tahunan).
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq, Eq)]
pub struct ListeningChartPoint {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub plays: i64,
    #[serde(default)]
    pub listen_ms: i64,
    #[serde(default)]
    pub hires_plays: i64,
    #[serde(default)]
    pub hires_listen_ms: i64,
}

/// Statistik mendengar sepanjang waktu / per periode dari `GET /api/v1/me/stats`.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ProfileStatsResponse {
    #[serde(default)]
    pub period: String,
    #[serde(default)]
    pub total_plays: i64,
    #[serde(default)]
    pub unique_tracks: i64,
    #[serde(default)]
    pub total_listen_ms: i64,
    #[serde(default)]
    pub unique_artists: i64,
    #[serde(default)]
    pub hires_pct: i32,
    #[serde(default)]
    pub top_album: String,
    #[serde(default)]
    pub top_album_artist: String,
    #[serde(default)]
    pub top_album_plays: i64,
    #[serde(default)]
    pub top_artists: Vec<TopArtistStat>,
    #[serde(default)]
    pub top_songs: Vec<TopSongStat>,
    #[serde(default)]
    pub series: Vec<ListeningChartPoint>,
    #[serde(default)]
    pub history_capped: bool,
}

/// Hasil penghapusan track Personal Vault (`POST /api/v1/me/vault/delete`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct VaultDeleteResponse {
    #[serde(default)]
    pub deleted: i64,
    #[serde(default)]
    pub used_bytes: i64,
}

/// Override metadata track lokal (dipakai saat server belum mendukung `PATCH /api/v1/me/vault/tracks/{id}`).
#[derive(Debug, Clone, Deserialize, Serialize, Default, PartialEq)]
pub struct TrackMetaOverride {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub track_no: i32,
}

/// Entri file audio tersimpan lokal di cache SQLite + disk (`N06`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTrackEntry {
    pub track: PlayerTrack,
    pub local_path: String,
    pub size_bytes: i64,
    pub cached_at: i64,
}

/// Informasi perangkat audio keluaran dari `cpal`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

/// Informasi perangkat DAC hardware fisik untuk pemutaran Direct / Bit-Perfect.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DacDeviceInfo {
    pub hw_id: String,
    pub name: String,
    pub subtitle: String,
    pub rates_label: String,
    pub is_usb: bool,
    #[serde(default)]
    pub profile_key: String,
}

/// Profil otomatis per perangkat output (USB DAC, Bluetooth TWS, Kabel Audio, Speaker HP).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct OutputDeviceProfile {
    pub profile_key: String,
    pub display_name: String,
    pub output_kind: String,
    pub exclusive_bit_perfect: bool,
    pub bit_perfect_app_volume: bool,
    pub bit_perfect_volume_mode: String,
    pub safe_volume: f32,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub updated_at: i64,
}

impl OutputDeviceProfile {
    /// Membuat profil bawaan yang aman sesuai jenis perangkat output.
    pub fn default_for(profile_key: &str, display_name: &str, output_kind: &str) -> Self {
        let kind = output_kind.trim().to_ascii_lowercase();
        let is_usb = kind == "usb_dac";
        Self {
            profile_key: profile_key.trim().to_string(),
            display_name: display_name.trim().to_string(),
            output_kind: if kind.is_empty() {
                "speaker".to_string()
            } else {
                kind.clone()
            },
            exclusive_bit_perfect: is_usb,
            bit_perfect_app_volume: true,
            bit_perfect_volume_mode: "auto".to_string(),
            safe_volume: match kind.as_str() {
                "usb_dac" => 0.40,
                "bluetooth" => 0.70,
                "wired" => 0.55,
                _ => 0.70,
            },
            eq_enabled: kind == "bluetooth",
            eq_preset: if kind == "bluetooth" {
                "harman".to_string()
            } else {
                "flat".to_string()
            },
            updated_at: 0,
        }
    }
}

/// Ringkasan akun pada endpoint owner (`GET /api/v1/users`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminUserDetail {
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub role_text: String,
    #[serde(default)]
    pub avatar_url: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub tier_name: String,
    #[serde(default)]
    pub tier_color: String,
    #[serde(default)]
    pub quota_unlimited: bool,
    #[serde(default)]
    pub storage_quota_bytes: i64,
    #[serde(default)]
    pub storage_used_bytes: i64,
    #[serde(default)]
    pub byo_storage_enabled: bool,
    #[serde(default)]
    pub byo_active: bool,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub last_login: String,
    #[serde(default)]
    pub is_self: bool,
    #[serde(default)]
    pub key_count: i64,
    #[serde(default)]
    pub active_keys: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminUsersSummary {
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub active: i64,
    #[serde(default)]
    pub owners: i64,
    #[serde(default)]
    pub members: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminUsersResponse {
    #[serde(default)]
    pub users: Vec<AdminUserDetail>,
    #[serde(default)]
    pub summary: AdminUsersSummary,
    #[serde(default)]
    pub self_id: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminUserEnvelope {
    pub user: AdminUserDetail,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminSettingsValues {
    pub durasi_maksimal_key: i32,
    pub kuota_per_ip: i32,
    pub kuota_maks_per_key: i32,
    pub budget_harian: i32,
    pub stream_bersamaan: i32,
    pub buat_key_per_jam: i32,
    pub stream_free: i32,
    pub stream_pro: i32,
    pub stream_premium: i32,
    pub download_free: i32,
    pub download_pro: i32,
    pub download_premium: i32,
    pub allow_registration: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTierTemplate {
    #[serde(default)]
    pub key_days: i32,
    #[serde(default)]
    pub daily_tracks: i32,
    #[serde(default)]
    pub daily_mb: i32,
    #[serde(default)]
    pub slots: i32,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub vault_quota_gb: i32,
    #[serde(default)]
    pub byo_enabled: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTierTemplates {
    #[serde(default)]
    pub free: AdminTierTemplate,
    #[serde(default)]
    pub pro: AdminTierTemplate,
    #[serde(default)]
    pub premium: AdminTierTemplate,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminSettingsPutRequest {
    pub durasi_maksimal_key: i32,
    pub kuota_per_ip: i32,
    pub kuota_maks_per_key: i32,
    pub budget_harian: i32,
    pub stream_bersamaan: i32,
    pub buat_key_per_jam: i32,
    pub allow_registration: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_free: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_pro: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_premium: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_free: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_pro: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_premium: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier_templates: Option<AdminTierTemplates>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTierDef {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub badge_color: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub can_stream: bool,
    #[serde(default)]
    pub can_download: bool,
    #[serde(default)]
    pub exempt_stream_quota: bool,
    #[serde(default)]
    pub byo_enabled: bool,
    #[serde(default)]
    pub vault_quota_gb: i32,
    #[serde(default)]
    pub vault_unlimited: bool,
    #[serde(default)]
    pub key_days: i32,
    #[serde(default)]
    pub daily_tracks: i32,
    #[serde(default)]
    pub daily_tracks_unlimited: bool,
    #[serde(default)]
    pub daily_mb: i32,
    #[serde(default)]
    pub daily_mb_unlimited: bool,
    #[serde(default)]
    pub slots: i32,
    #[serde(default)]
    pub slots_unlimited: bool,
    #[serde(default)]
    pub key_unlimited: bool,
    #[serde(default)]
    pub user_count: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTiersListResponse {
    #[serde(default)]
    pub tiers: Vec<AdminTierDef>,
    #[serde(default)]
    pub default_slug: String,
    #[serde(default)]
    pub colors: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminSettingsResponse {
    #[serde(default)]
    pub settings: AdminSettingsValues,
    #[serde(default)]
    pub tier_templates: AdminTierTemplates,
    #[serde(default)]
    pub tiers: Vec<AdminTierDef>,
    #[serde(default)]
    pub budget_used: i64,
    #[serde(default)]
    pub budget_total: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminKeysSummary {
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub active: i64,
    #[serde(default)]
    pub revoked: i64,
    #[serde(default)]
    pub expired: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTodayStats {
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub tracks: i64,
    #[serde(default)]
    pub unique_ips: i64,
    #[serde(default)]
    pub budget_used: i64,
    #[serde(default)]
    pub budget_total: i64,
    #[serde(default)]
    pub budget_pct: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminChartPoint {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub value: i64,
    #[serde(default)]
    pub bar: i64,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub today: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminTopIp {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub full: String,
    #[serde(default)]
    pub tracks: i64,
    #[serde(default)]
    pub cap: i64,
    #[serde(default)]
    pub pct: i64,
    #[serde(default)]
    pub tone: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStatsResponse {
    #[serde(default)]
    pub keys: AdminKeysSummary,
    #[serde(default)]
    pub today: AdminTodayStats,
    #[serde(default)]
    pub series: Vec<AdminChartPoint>,
    #[serde(default)]
    pub peak: i64,
    #[serde(default)]
    pub has_traffic: bool,
    #[serde(default)]
    pub top_ips: Vec<AdminTopIp>,
    #[serde(default)]
    pub uptime: String,
}

/// Batas global key addon (`limits` pada `GET /api/v1/keys`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminKeyLimits {
    #[serde(default)]
    pub days: i64,
    #[serde(default)]
    pub tracks_per_ip: i64,
    #[serde(default)]
    pub max_per_key: i64,
    #[serde(default)]
    pub budget_gb: i64,
    #[serde(default)]
    pub budget_bytes: i64,
    #[serde(default)]
    pub slots: i64,
    #[serde(default)]
    pub keys_per_hour: i64,
}

/// Satu key addon pada konsol admin (`GET /api/v1/keys`). `copy_value` hanya
/// identifier ter-mask (prefix + hint), bukan nilai key sebenarnya.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminApiKey {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub masked: String,
    #[serde(default)]
    pub copy_value: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub status_label: String,
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub expires_at: i64,
    #[serde(default)]
    pub expires_label: String,
    #[serde(default)]
    pub days_left: i64,
    #[serde(default)]
    pub days_total: i64,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub revoked: bool,
    #[serde(default)]
    pub quota_text: String,
    #[serde(default)]
    pub daily_tracks: Option<i64>,
    #[serde(default)]
    pub daily_mb: Option<i64>,
    #[serde(default)]
    pub daily_gb: String,
    #[serde(default)]
    pub slots: Option<i64>,
    #[serde(default)]
    pub user_id: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminKeysResponse {
    #[serde(default)]
    pub keys: Vec<AdminApiKey>,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub page: i64,
    #[serde(default)]
    pub pages: i64,
    #[serde(default)]
    pub limit: i64,
    #[serde(default)]
    pub limits: AdminKeyLimits,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminKeyEnvelope {
    pub key: AdminApiKey,
    /// Nilai key polos; hanya terisi pada respons pembuatan key.
    #[serde(default)]
    pub plain: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminRevokeAllResponse {
    #[serde(default)]
    pub revoked: i64,
}

/// Payload buat/edit key addon. Field `None` tidak dikirim agar server
/// memakai batas global (buat) atau mempertahankan nilai lama (edit),
/// kecuali pemanggil mengisi `Some(0)` untuk mengosongkan kuota per key.
#[derive(Debug, Clone, Serialize, Default)]
pub struct AdminKeyInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlimited: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_tracks: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_gb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageCrumb {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageFolder {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageObject {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub size_bytes: i64,
    #[serde(default)]
    pub modified: String,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub sample_rate: Option<i64>,
    #[serde(default)]
    pub bit_depth: Option<i64>,
    #[serde(default)]
    pub duration: Option<i64>,
}

/// Penjelajah penyimpanan global (`GET /api/v1/storage`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageResponse {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub bucket: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub next: String,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub count_sudah: i64,
    #[serde(default)]
    pub count_belum: i64,
    #[serde(default)]
    pub segments: Vec<AdminStorageCrumb>,
    #[serde(default)]
    pub folders: Vec<AdminStorageFolder>,
    #[serde(default)]
    pub objects: Vec<AdminStorageObject>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminIndexJobItem {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub target_key: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub percent: Option<i64>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Job indeks/organize penyimpanan (`/api/v1/storage/jobs`).
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminIndexJob {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub percent: Option<i64>,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub done: i64,
    #[serde(default)]
    pub ok: i64,
    #[serde(default)]
    pub failed: i64,
    #[serde(default)]
    pub canceled: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub finished_at: Option<i64>,
    #[serde(default)]
    pub items: Vec<AdminIndexJobItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminCurrentJobResponse {
    #[serde(default)]
    pub job: Option<AdminIndexJob>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminJobStartResponse {
    #[serde(default)]
    pub job_id: String,
    #[serde(default)]
    pub job: Option<AdminIndexJob>,
    #[serde(default)]
    pub already_organized: Option<bool>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminOrganizeItem {
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminOrganizePreviewResponse {
    #[serde(default)]
    pub total_tracks: i64,
    #[serde(default)]
    pub already_organized: i64,
    #[serde(default)]
    pub pending_count: i64,
    #[serde(default)]
    pub pending: Vec<AdminOrganizeItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageDeleteFailure {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub error: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AdminStorageDeleteResponse {
    #[serde(default)]
    pub deleted: Vec<String>,
    #[serde(default)]
    pub failed: Vec<AdminStorageDeleteFailure>,
    #[serde(default)]
    pub deleted_count: i64,
    #[serde(default)]
    pub failed_count: i64,
    #[serde(default)]
    pub pruned_covers: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_track_quality_labels_and_specs() {
        let cd = PlayerTrack {
            codec: "flac".into(),
            bit_depth: 16,
            sample_rate: 44_100,
            bitrate: 985_000,
            channels: 2,
            size_bytes: 28_000_000,
            ..Default::default()
        };
        assert!(!cd.is_hi_res());
        assert_eq!(cd.quality_label(), "Lossless");
        assert_eq!(cd.sample_format_text(), "16-bit / 44.1 kHz");
        assert_eq!(cd.bitrate_text(), "985 kbps");

        let hires = PlayerTrack {
            codec: "flac".into(),
            bit_depth: 24,
            sample_rate: 96_000,
            duration_ms: 200_000,
            size_bytes: 50_000_000,
            ..Default::default()
        };
        assert!(hires.is_hi_res());
        assert_eq!(hires.quality_label(), "Hi-Res Lossless");
        assert_eq!(hires.sample_format_text(), "24-bit / 96 kHz");
        assert_eq!(hires.bitrate_text(), "2000 kbps");

        for lossy_codec in ["mp3", "aac", "mp4", "m4a", "opus", "ogg"] {
            let lossy = PlayerTrack {
                codec: lossy_codec.into(),
                quality: "HIGH".into(),
                bit_depth: 24,
                sample_rate: 96_000,
                ..Default::default()
            };
            assert!(!lossy.is_lossless(), "{lossy_codec} must not be lossless");
            assert!(!lossy.is_hi_res(), "{lossy_codec} must not be hi-res");
            assert_eq!(lossy.quality_label(), lossy_codec.to_uppercase());
        }

        let empty_lossy_container = PlayerTrack {
            codec: String::new(),
            container: "mp3".into(),
            bit_depth: 24,
            sample_rate: 96_000,
            ..Default::default()
        };
        assert!(!empty_lossy_container.is_lossless());
        assert!(!empty_lossy_container.is_hi_res());
        assert_eq!(empty_lossy_container.quality_label(), "MP3");

        // Kontainer M4A dengan codec ALAC terdeteksi -> Lossless / Hi-Res Lossless.
        let alac_m4a = PlayerTrack {
            codec: "alac".into(),
            container: "m4a".into(),
            bit_depth: 24,
            sample_rate: 96_000,
            ..Default::default()
        };
        assert!(alac_m4a.is_lossless());
        assert!(alac_m4a.is_hi_res());
        assert_eq!(alac_m4a.quality_label(), "Hi-Res Lossless");

        // Kontainer M4A tanpa codec tapi metadata kualitas eksplisit LOSSLESS (mis. ALAC server).
        let missing_codec_alac = PlayerTrack {
            codec: String::new(),
            container: "m4a".into(),
            quality: "LOSSLESS".into(),
            bit_depth: 16,
            sample_rate: 44_100,
            ..Default::default()
        };
        assert!(missing_codec_alac.is_lossless());
        assert!(!missing_codec_alac.is_hi_res());
        assert_eq!(missing_codec_alac.quality_label(), "Lossless");

        let missing_codec_alac_hires = PlayerTrack {
            codec: String::new(),
            container: "m4a".into(),
            quality: "LOSSLESS".into(),
            bit_depth: 24,
            sample_rate: 96_000,
            ..Default::default()
        };
        assert!(missing_codec_alac_hires.is_lossless());
        assert!(missing_codec_alac_hires.is_hi_res());
        assert_eq!(missing_codec_alac_hires.quality_label(), "Hi-Res Lossless");

        // Kontainer M4A tanpa codec dengan quality HIGH atau kosong tetap TIDAK dianggap lossless.
        for q in ["", "HIGH", "standard"] {
            let ambiguous_m4a = PlayerTrack {
                codec: String::new(),
                container: "m4a".into(),
                quality: q.into(),
                bit_depth: 24,
                sample_rate: 96_000,
                ..Default::default()
            };
            assert!(
                !ambiguous_m4a.is_lossless(),
                "m4a with quality={q:?} must not be lossless"
            );
            assert!(!ambiguous_m4a.is_hi_res());
            assert_eq!(ambiguous_m4a.quality_label(), "M4A");
        }

        // Codec lossy eksplisit (aac) tetap lossy meskipun quality tertulis LOSSLESS.
        let explicit_aac = PlayerTrack {
            codec: "aac".into(),
            container: "m4a".into(),
            quality: "LOSSLESS".into(),
            bit_depth: 24,
            sample_rate: 96_000,
            ..Default::default()
        };
        assert!(!explicit_aac.is_lossless());
        assert!(!explicit_aac.is_hi_res());
        assert_eq!(explicit_aac.quality_label(), "AAC");

        // Klasifikasi dan kredit Vault Publik.
        let pub_vault = PlayerTrack {
            scope: "personal".into(),
            visibility: "public_stream".into(),
            owner_display: "ADMIN".into(),
            owner_username: "owner".into(),
            ..Default::default()
        };
        assert!(pub_vault.is_public_vault());
        assert_eq!(pub_vault.public_vault_credit(), "ADMIN (@owner)");

        let priv_vault = PlayerTrack {
            scope: "personal".into(),
            visibility: "private".into(),
            owner_username: "owner".into(),
            ..Default::default()
        };
        assert!(!priv_vault.is_public_vault());
        assert!(priv_vault.public_vault_credit().is_empty());
    }
}
