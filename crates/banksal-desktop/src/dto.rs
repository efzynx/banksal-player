use banksal_core::{AppSettings, DacDeviceInfo, LyricLine, PeqFilter, UserInfo};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDto {
    pub index: usize,
    pub album: String,
    pub artist: String,
    pub year: i32,
    pub spec: String,
    pub scope: String,
    pub track_count: i64,
    pub duration_ms: i64,
    pub cover_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackDto {
    pub index: usize,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub duration_str: String,
    pub spec: String,
    pub short_spec: String,
    pub is_hi_res: bool,
    pub scope: String,
    pub visibility: String,
    pub can_download: bool,
    pub is_stream_only: bool,
    pub favorite: bool,
    pub cached: bool,
    pub active: bool,
    pub credit: String,
    pub cover_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistDto {
    pub id: String,
    pub name: String,
    pub track_count: i64,
    pub count_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountDto {
    pub id: String,
    pub initials: String,
    pub username: String,
    pub server_url: String,
    pub tier: String,
    pub subtitle: String,
    pub active: bool,
    pub avatar_cache_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopArtistDto {
    pub rank_str: String,
    pub artist: String,
    pub stat_str: String,
    pub plays: i64,
    pub ratio: f32,
    pub is_first: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopSongDto {
    pub index: usize,
    pub rank_str: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub plays_str: String,
    pub plays: i64,
    pub is_first: bool,
    pub active: bool,
    pub cover_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupRowDto {
    pub kind: String,
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub badge_kind: String,
    pub expanded: bool,
    pub selected: bool,
    pub partial_selected: bool,
    pub active: bool,
    pub track_id: String,
    pub index: usize,
    pub duration_str: String,
    pub cover_hash: String,
    pub visibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultQuotaDto {
    pub used_bytes: i64,
    pub quota_bytes: i64,
    pub text: String,
    pub pct: String,
    pub ratio: f32,
    pub track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheInfoDto {
    pub cache_path: String,
    pub usage_text: String,
    pub offline_summary: String,
    pub ratio: f32,
    pub file_count: usize,
    pub stream_cache_usage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioPipelineDto {
    pub audio_pipeline_text: String,
    pub bp_reason_text: String,
    pub bit_perfect_active: bool,
    pub app_volume_enabled: bool,
    pub active_output_label: String,
    pub src_rate: String,
    pub src_bit_depth: u32,
    pub src_hz: u32,
    pub pcm_rate: String,
    pub pcm_kbps: u32,
    pub resampler: String,
    pub resampling: bool,
    pub out_format: String,
    pub out_rate: String,
    pub out_hz: u32,
    pub out_bit_depth: u32,
    pub out_channels: String,
    pub volume_mode: String,
    pub replay_gain: String,
    pub replay_gain_detail: String,
    pub eq_status: String,
    pub dsp_fx_status: String,
    pub gapless_ready: bool,
    pub buffer: String,
    pub buffer_ms: u32,
    pub buffer_frames: u32,
    pub buffer_fill_pct: u32,
    pub played_frames: u64,
    pub stream_buffered_ahead_ms: u64,
    pub stream_from_cache: bool,
    pub uac_hw_volume: bool,
    pub uac_hw_vol_cur_db: f32,
    pub live_peak_l_db: f32,
    pub live_peak_r_db: f32,
    pub live_rms_db: f32,
    pub live_peak_db: f32,
    pub live_bass_db: f32,
    pub api: String,
    pub os_mixer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentTrackDto {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_upper: String,
    pub album: String,
    pub album_line: String,
    pub quality_badge: String,
    pub short_spec: String,
    pub is_hi_res: bool,
    pub codec: String,
    pub sample_format: String,
    pub bitrate: String,
    pub channels: String,
    pub size_text: String,
    pub cover_hash: String,
    pub favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStateDto {
    pub current_track: Option<CurrentTrackDto>,
    pub track_pos_str: String,
    pub playing: bool,
    pub buffering: bool,
    pub progress: f32,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub time_elapsed: String,
    pub time_total: String,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat_on: bool,
    pub repeat_mode: String,
    pub sleep_timer_label: String,
    pub queue: Vec<TrackDto>,
    pub queue_index: Option<usize>,
    pub lyrics: Vec<LyricLine>,
    pub plain_lyrics: String,
    pub lyrics_source: String,
    pub active_lyric_index: i32,
    pub lyric_offset_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackTickDto {
    pub playing: bool,
    pub buffering: bool,
    pub progress: f32,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub time_elapsed: String,
    pub time_total: String,
    pub active_lyric_index: i32,
    pub bit_perfect_active: bool,
    pub sleep_timer_label: String,
    pub live_peak_l_db: f32,
    pub live_peak_r_db: f32,
    pub live_rms_db: f32,
    pub live_peak_db: f32,
    pub live_bass_db: f32,
    pub buffer_fill_pct: u32,
    pub played_frames: u64,
    pub stream_buffered_ahead_ms: u64,
    pub pcm_kbps: u32,
    pub buffer_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningStatsDto {
    pub total_plays: String,
    pub total_sub: String,
    pub listen_time: String,
    pub listen_sub: String,
    pub hires_pct: String,
    pub hires_sub: String,
    pub top_album: String,
    pub top_album_sub: String,
    pub history_capped: bool,
    pub top_artists: Vec<TopArtistDto>,
    pub top_songs: Vec<TopSongDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackInspectDto {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track_disc: String,
    pub year: String,
    pub duration: String,
    pub quality: String,
    pub codec: String,
    pub sample: String,
    pub bitrate: String,
    pub channels: String,
    pub size: String,
    pub source: String,
    pub lyrics: String,
    pub isrc: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeDataDto {
    pub albums: Vec<AlbumDto>,
    pub top_songs: Vec<TopSongDto>,
    pub hi_res_tracks: Vec<TrackDto>,
    pub favorite_count: usize,
    pub offline_count: usize,
    pub vault_count: usize,
    pub local_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetailDto {
    pub title: String,
    pub artist: String,
    pub meta: String,
    pub scope: String,
    pub cover_hash: String,
    pub tracks: Vec<TrackDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionsDataDto {
    pub playlists: Vec<PlaylistDto>,
    pub selected_playlist_id: String,
    pub selected_playlist_name: String,
    pub playlist_tracks: Vec<TrackDto>,
    pub favorite_tracks: Vec<TrackDto>,
    pub history_tracks: Vec<TrackDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultDataDto {
    pub quota: VaultQuotaDto,
    pub group_mode: String,
    pub search: String,
    pub group_rows: Vec<GroupRowDto>,
    pub selected_ids: Vec<String>,
    pub selected_count: usize,
    pub tier_label: String,
    pub is_owner: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfflineDataDto {
    pub cache_info: CacheInfoDto,
    pub group_mode: String,
    pub search: String,
    pub group_rows: Vec<GroupRowDto>,
    pub local_folder: String,
    pub local_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDataDto {
    pub user: Option<UserInfo>,
    pub username: String,
    pub subtitle: String,
    pub tier_label: String,
    pub tier_style: String,
    pub is_owner: bool,
    pub has_avatar: bool,
    pub avatar_cache_key: String,
    pub vault_quota: VaultQuotaDto,
    pub accounts: Vec<AccountDto>,
    pub stats: ListeningStatsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsDataDto {
    pub settings: AppSettings,
    pub devices: Vec<String>,
    pub selected_device: String,
    pub dac_devices: Vec<DacDeviceInfo>,
    pub selected_dac: String,
    pub cache_info: CacheInfoDto,
    pub pipeline: AudioPipelineDto,
    pub eq_preset_label: String,
    pub peq_filters: Vec<PeqFilter>,
    pub saved_profile_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapDto {
    pub logged_in: bool,
    pub server_url: String,
    pub active_account_id: String,
    pub active_username: String,
    pub active_display_name: String,
    pub active_avatar_key: String,
    pub is_english: bool,
    pub is_dark: bool,
    pub settings: AppSettings,
    pub playback: PlaybackStateDto,
    pub pipeline: AudioPipelineDto,
    pub vault_quota: VaultQuotaDto,
    pub cache_info: CacheInfoDto,
    pub saved_accounts: Vec<AccountDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadProgressDto {
    pub file_name: String,
    pub uploaded_bytes: u64,
    pub total_bytes: u64,
    pub ratio: f32,
    pub done: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadQueueItemDto {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub cover_hash: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub ratio: f32,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AudioSettingsPatch {
    pub exclusive_bit_perfect: Option<bool>,
    pub bit_perfect_app_volume: Option<bool>,
    pub gapless_playback: Option<bool>,
    pub replay_gain_mode: Option<String>,
    pub channel_mode: Option<String>,
    pub buffer_ms: Option<u32>,
    pub background_playback: Option<bool>,
    pub auto_lyrics_enabled: Option<bool>,
    pub remember_track_position: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DspSettingsPatch {
    pub eq_enabled: Option<bool>,
    pub eq_mode: Option<String>,
    pub eq_preset: Option<String>,
    pub eq_bands: Option<[f32; 10]>,
    pub crossfeed_enabled: Option<bool>,
    pub crossfeed_level: Option<f32>,
    pub balance_lr_db: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiSettingsPatch {
    pub theme: Option<String>,
    pub color_scheme: Option<String>,
    pub ui_style: Option<String>,
    pub language: Option<String>,
    pub ui_scale_pct: Option<u32>,
    pub spin_disc: Option<bool>,
    pub reduce_motion: Option<bool>,
    pub depth_aura: Option<bool>,
    pub browse_queue_inspector: Option<bool>,
}
