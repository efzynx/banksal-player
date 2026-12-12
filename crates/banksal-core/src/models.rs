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

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct UserInfo {
    pub id: i64,
    pub username: String,
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub storage_quota_bytes: i64,
    #[serde(default)]
    pub storage_used_bytes: i64,
    #[serde(default)]
    pub byo_storage_enabled: bool,
    #[serde(default)]
    pub byo_active: bool,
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
    pub storage_id: Option<String>,
    #[serde(default)]
    pub has_lyrics: bool,
    #[serde(default)]
    pub lyrics_synced: bool,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub added_at: i64,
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
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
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

#[derive(Debug, Clone, Deserialize, Default)]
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
    pub quota_bytes: i64,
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
    pub exclusive_bit_perfect: bool,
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
    pub volume: f32,
    pub muted: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            output_device: String::new(),
            exclusive_bit_perfect: false,
            gapless_playback: true,
            replay_gain_mode: "album".to_string(),
            buffer_ms: 64,
            spin_disc: true,
            reduce_motion: false,
            depth_aura: true,
            browse_queue_inspector: true,
            theme: ThemeMode::Dark,
            ui_scale_pct: 100,
            main_player_mode: "turntable".to_string(),
            volume: 0.85,
            muted: false,
        }
    }
}

/// Akun tersimpan untuk fitur Switch Akun di Profil (`N04` & `N05`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedAccount {
    pub id: String,
    pub server_url: String,
    pub username: String,
    pub tier: String,
    pub token: String,
    pub token_hint: String,
    pub active: bool,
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
