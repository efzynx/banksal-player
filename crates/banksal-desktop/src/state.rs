use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use banksal_core::{
    audio::format_hz_khz, eq::EqConfig, normalize_tier, AlbumSummary, AppSettings, AudioEngine,
    AudioSnapshot, BanksalClient, DacDeviceInfo, HistoryItem, LocalStore, LyricLine,
    PlaybackSessionSnapshot, PlaybackStatus, PlayerTrack, PlaylistSummary, ProfileStatsResponse,
    SavedAccount, ThemeMode, UserInfo, VaultQuota,
};
use tokio::runtime::Runtime;

use crate::dto::{
    AccountDto, AlbumDto, AudioPipelineDto, CacheInfoDto, CurrentTrackDto, DownloadQueueItemDto,
    GroupRowDto, ListeningStatsDto, PlaybackStateDto, PlaylistDto, TopArtistDto, TopSongDto,
    TrackDto, TrackInspectDto, VaultQuotaDto,
};
use crate::media::OsMediaController;
use crate::tray::TrayController;

pub const EQ_PRESETS: &[(&str, &str, [f32; 10])] = &[
    ("flat", "FLAT", [0.0; 10]),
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
        "Harman Target",
        [3.0, 2.5, 1.0, 0.0, -0.5, 0.5, 2.0, 2.5, 1.5, 0.5],
    ),
    (
        "treble",
        "Air & Detail",
        [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 2.0, 3.0, 3.5, 3.0],
    ),
];

pub struct AppState {
    pub rt: Arc<Runtime>,
    pub store: Arc<LocalStore>,
    pub audio: Arc<AudioEngine>,
    pub client: Option<BanksalClient>,
    pub settings: AppSettings,
    pub profile: Option<UserInfo>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub avatar_cache_key: String,
    pub account_avatars: HashMap<String, Vec<u8>>,
    pub account_avatar_keys: HashMap<String, String>,
    pub vault_tracks: Vec<PlayerTrack>,
    pub vault_quota: VaultQuota,
    pub vault_selected: HashSet<String>,
    pub user_can_download: bool,
    pub account_id: String,
    pub server_url: String,
    pub lyric_offset_ms: i64,
    pub sleep_deadline: Option<Instant>,
    pub sleep_end_of_track: bool,
    pub sleep_label: String,

    pub albums: Vec<AlbumSummary>,
    pub library_tracks: Vec<PlayerTrack>,
    pub displayed_library_tracks: Vec<PlayerTrack>,
    pub local_tracks: Vec<PlayerTrack>,
    pub local_albums: Vec<AlbumSummary>,
    pub local_folder: String,
    pub sort_mode: String,
    pub hi_res_only: bool,
    pub detail_tracks: Vec<PlayerTrack>,
    pub collection_tracks: Vec<PlayerTrack>,
    pub favorite_tracks: Vec<PlayerTrack>,
    pub history_tracks: Vec<PlayerTrack>,
    pub history_items: Vec<HistoryItem>,
    pub home_hires_tracks: Vec<PlayerTrack>,
    pub playlists: Vec<PlaylistSummary>,
    pub selected_playlist_id: String,
    pub selected_playlist_name: String,
    pub offline_tracks: Vec<PlayerTrack>,
    pub vault_group_mode: String,
    pub vault_search: String,
    pub vault_expanded_artists: HashSet<String>,
    pub vault_expanded_albums: HashSet<String>,
    pub offline_group_mode: String,
    pub offline_search: String,
    pub offline_expanded_artists: HashSet<String>,
    pub offline_expanded_albums: HashSet<String>,
    pub profile_stats: Option<ProfileStatsResponse>,
    pub stats_from_history_fallback: bool,
    pub stats_capped: bool,
    pub top_song_tracks: Vec<PlayerTrack>,
    pub top_song_counts: Vec<usize>,
    pub queue: Vec<PlayerTrack>,
    pub queue_index: Option<usize>,

    pub lyrics: Vec<LyricLine>,
    pub plain_lyrics: String,
    pub lyrics_source: String,
    pub last_active_lyric_idx: i32,
    pub cached_ids: HashSet<String>,
    pub dac_devices: Vec<DacDeviceInfo>,
    pub audio_devices: Vec<String>,
    pub active_scope: String,
    pub search_query: String,
    pub repeat_on: bool,
    pub repeat_mode: String,
    pub shuffle_on: bool,
    pub shuffle_order: Vec<usize>,
    pub playback_gen: Arc<AtomicU64>,
    pub account_gen: Arc<AtomicU64>,
    pub local_scan_gen: Arc<AtomicU64>,
    pub last_ended_gen: Option<u64>,
    pub tray: Option<TrayController>,
    pub media: Option<OsMediaController>,
    pub window_visible: bool,
    pub last_tray_playing: bool,
    pub last_tray_track_id: String,
    pub last_media_status: PlaybackStatus,
    pub last_media_track_id: String,
    pub media_pos_ticks: u8,
    pub last_gapless_transitions: u64,
    pub download_jobs: Vec<DownloadQueueItemDto>,
    pub download_tracks: HashMap<String, PlayerTrack>,
    pub download_cancels: HashMap<String, Arc<AtomicBool>>,
    pub download_handles: HashMap<String, tokio::task::AbortHandle>,
    pub download_worker_running: bool,
}

impl AppState {
    pub fn new(rt: Arc<Runtime>, store: Arc<LocalStore>, settings: AppSettings) -> Self {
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

        let cached_entries = store.list_cached_tracks().unwrap_or_default();
        let cached_ids: HashSet<String> = cached_entries
            .iter()
            .map(|c| c.track.id.clone())
            .collect();
        let offline_tracks: Vec<PlayerTrack> =
            cached_entries.into_iter().map(|c| c.track).collect();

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

        let mut account_avatars: HashMap<String, Vec<u8>> = HashMap::new();
        let mut account_avatar_keys: HashMap<String, String> = HashMap::new();
        if let Ok(saved) = store.list_accounts() {
            for a in saved {
                let dkey = avatar_disk_key(&a.id);
                if let Ok(Some(path)) = store.read_or_write_cover(&dkey, None) {
                    if let Ok(bytes) = std::fs::read(&path) {
                        if !bytes.is_empty() {
                            account_avatars.insert(a.id.clone(), bytes);
                            account_avatar_keys.insert(a.id.clone(), dkey);
                        }
                    }
                }
            }
        }

        Self {
            rt,
            store,
            audio,
            client: None,
            settings,
            profile: None,
            avatar_bytes: None,
            avatar_cache_key: String::new(),
            account_avatars,
            account_avatar_keys,
            vault_tracks: Vec::new(),
            vault_quota: VaultQuota::default(),
            vault_selected: HashSet::new(),
            user_can_download: true,
            account_id: String::new(),
            server_url: "https://api.banksal.my.id".to_string(),
            lyric_offset_ms: 0,
            sleep_deadline: None,
            sleep_end_of_track: false,
            sleep_label: String::new(),
            albums: Vec::new(),
            library_tracks: Vec::new(),
            displayed_library_tracks: Vec::new(),
            local_tracks: Vec::new(),
            local_albums: Vec::new(),
            local_folder: default_local,
            sort_mode: "default".to_string(),
            hi_res_only: false,
            detail_tracks: Vec::new(),
            collection_tracks: Vec::new(),
            favorite_tracks: Vec::new(),
            history_tracks: Vec::new(),
            history_items: Vec::new(),
            home_hires_tracks: Vec::new(),
            playlists: Vec::new(),
            selected_playlist_id: String::new(),
            selected_playlist_name: String::new(),
            offline_tracks,
            vault_group_mode: "artist".to_string(),
            vault_search: String::new(),
            vault_expanded_artists: HashSet::new(),
            vault_expanded_albums: HashSet::new(),
            offline_group_mode: "artist".to_string(),
            offline_search: String::new(),
            offline_expanded_artists: HashSet::new(),
            offline_expanded_albums: HashSet::new(),
            profile_stats: None,
            stats_from_history_fallback: false,
            stats_capped: false,
            top_song_tracks: Vec::new(),
            top_song_counts: Vec::new(),
            queue: Vec::new(),
            queue_index: None,
            lyrics: Vec::new(),
            plain_lyrics: String::new(),
            lyrics_source: String::new(),
            last_active_lyric_idx: -1,
            cached_ids,
            dac_devices,
            audio_devices,
            active_scope: "all".to_string(),
            search_query: String::new(),
            repeat_on: false,
            repeat_mode: "off".to_string(),
            shuffle_on: false,
            shuffle_order: Vec::new(),
            playback_gen: Arc::new(AtomicU64::new(0)),
            account_gen: Arc::new(AtomicU64::new(0)),
            local_scan_gen: Arc::new(AtomicU64::new(0)),
            last_ended_gen: None,
            tray: None,
            media: None,
            window_visible: true,
            last_tray_playing: false,
            last_tray_track_id: String::new(),
            last_media_status: PlaybackStatus::Stopped,
            last_media_track_id: String::new(),
            media_pos_ticks: 0,
            last_gapless_transitions: 0,
            download_jobs: Vec::new(),
            download_tracks: HashMap::new(),
            download_cancels: HashMap::new(),
            download_handles: HashMap::new(),
            download_worker_running: false,
        }
    }

    pub fn is_english(&self) -> bool {
        resolve_is_english(&self.settings.language)
    }

    pub fn is_dark(&self) -> bool {
        match self.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => true,
        }
    }

    pub fn current_track(&self) -> Option<&PlayerTrack> {
        self.queue_index.and_then(|i| self.queue.get(i))
    }

    pub fn save_playback_session(&self) {
        if self.account_id.is_empty() || self.queue.is_empty() {
            return;
        }
        let snap = self.audio.snapshot();
        let now_s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let session = PlaybackSessionSnapshot {
            queue: self.queue.clone(),
            current_index: self.queue_index.unwrap_or(0),
            position_ms: snap.position_ms,
            shuffle_on: self.shuffle_on,
            repeat_on: self.repeat_on,
            repeat_mode: self.repeat_mode.clone(),
            updated_at: now_s,
        };
        let _ = self.store.save_playback_session(&self.account_id, &session);
    }

    pub fn reset_playback_state(&mut self) {
        self.playback_gen
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.last_ended_gen = None;
        self.audio.clear_next();
        self.audio.stop_and_release_sync();
        self.queue.clear();
        self.queue_index = None;
        self.shuffle_order.clear();
        self.lyrics.clear();
        self.plain_lyrics.clear();
        self.lyrics_source.clear();
        self.last_active_lyric_idx = -1;
        self.lyric_offset_ms = 0;
        self.sleep_deadline = None;
        self.sleep_end_of_track = false;
        self.sleep_label.clear();
        if let Some(ref mut media) = self.media {
            media.set_playback(PlaybackStatus::Stopped, 0);
        }
    }

    pub fn clear_account_data(&mut self) {
        self.profile = None;
        self.avatar_bytes = None;
        self.avatar_cache_key.clear();
        self.user_can_download = true;
        self.vault_tracks.clear();
        self.vault_quota = VaultQuota::default();
        self.vault_selected.clear();
        self.albums.clear();
        self.library_tracks.clear();
        self.displayed_library_tracks.clear();
        self.detail_tracks.clear();
        self.collection_tracks.clear();
        self.favorite_tracks.clear();
        self.history_tracks.clear();
        self.history_items.clear();
        self.home_hires_tracks.clear();
        self.playlists.clear();
        self.selected_playlist_id.clear();
        self.selected_playlist_name.clear();
        self.profile_stats = None;
        self.stats_from_history_fallback = false;
        self.stats_capped = false;
        self.top_song_tracks.clear();
        self.top_song_counts.clear();
    }

    pub fn recompute_home_hires(&mut self) {
        let mut seen = HashSet::new();
        let mut picks = Vec::new();
        for trk in self
            .library_tracks
            .iter()
            .chain(self.vault_tracks.iter())
            .chain(self.local_tracks.iter())
        {
            if trk.is_hi_res() && seen.insert(trk.id.clone()) {
                picks.push(trk.clone());
                if picks.len() >= 4 {
                    break;
                }
            }
        }
        self.home_hires_tracks = picks;
    }

    pub fn build_vault_quota_dto(&self) -> VaultQuotaDto {
        let used = self.vault_quota.used_bytes.max(0);
        let quota = self.vault_quota.quota_bytes.max(0);
        let ratio = if quota > 0 {
            (used as f64 / quota as f64).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let pct_int = (ratio * 100.0).round() as i32;
        let text = if quota > 0 {
            format!(
                "{:.2} / {:.2} GB · {}%",
                bytes_gb(used),
                bytes_gb(quota),
                pct_int
            )
        } else {
            format!("{:.2} GB", bytes_gb(used))
        };
        VaultQuotaDto {
            used_bytes: used,
            quota_bytes: quota,
            text,
            pct: format!("{pct_int}%"),
            ratio,
            track_count: self.vault_tracks.len(),
        }
    }

    pub fn build_cache_info_dto(&self) -> CacheInfoDto {
        let is_en = self.is_english();
        let (count, bytes) = self.store.cache_total_bytes().unwrap_or((0, 0));
        let mb = (bytes as f64) / (1024.0 * 1024.0);
        let limit_bytes = 50.0 * 1024.0 * 1024.0 * 1024.0;
        let ratio = ((bytes as f64) / limit_bytes).clamp(0.0, 1.0) as f32;
        let unit = if is_en { "files" } else { "berkas" };
        let usage_text = if mb >= 1024.0 {
            format!("{count} {unit} · {:.2} GB", mb / 1024.0)
        } else {
            format!("{count} {unit} · {mb:.1} MB")
        };
        let stream_stats = self.audio.stream_cache_stats();
        let stream_mb = (stream_stats.bytes_used as f64) / (1024.0 * 1024.0);
        let stream_cache_usage = format!("{stream_mb:.1} MB / {} MB", self.settings.stream_cache_max_mb);

        CacheInfoDto {
            cache_path: self.store.cache_dir_display(),
            usage_text: usage_text.clone(),
            offline_summary: usage_text,
            ratio,
            file_count: count,
            stream_cache_usage,
        }
    }

    pub fn build_pipeline_dto(&self) -> AudioPipelineDto {
        let snap = self.audio.snapshot();
        build_audio_pipeline_dto(&snap, &self.settings, self.is_english())
    }

    pub fn build_playback_state_dto(&self) -> PlaybackStateDto {
        let snap = self.audio.snapshot();
        let cur = self.current_track();
        let cur_id = cur.map(|t| t.id.as_str()).unwrap_or("");
        let fav_ids: HashSet<&str> = self.favorite_tracks.iter().map(|t| t.id.as_str()).collect();

        let current_track = cur.map(|t| CurrentTrackDto {
            id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            artist_upper: t.artist.to_uppercase(),
            album: t.album.clone(),
            album_line: t.full_spec_line(),
            quality_badge: t.quality_label(),
            short_spec: t.short_spec(),
            is_hi_res: t.is_hi_res(),
            codec: if t.codec.is_empty() {
                "FLAC".to_string()
            } else {
                t.codec.to_uppercase()
            },
            sample_format: t.sample_format_text(),
            bitrate: t.bitrate_text(),
            channels: t.channels_text(),
            size_text: t.size_text(),
            cover_hash: t.cover_hash.clone(),
            favorite: t.favorite || fav_ids.contains(t.id.as_str()),
        });

        let duration_ms = if snap.duration_ms > 0 {
            snap.duration_ms
        } else {
            cur.map(|t| t.duration_ms.max(0) as u64).unwrap_or(0)
        };
        let pos_ms = snap.position_ms.min(duration_ms.max(snap.position_ms));
        let progress = if duration_ms > 0 {
            (pos_ms as f32 / duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let track_pos_str = match self.queue_index {
            Some(i) => format!("{:02}.", i + 1),
            None => "01.".to_string(),
        };
        let active_lyric = find_active_lyric_index(
            &self.lyrics,
            pos_ms as i64 + self.lyric_offset_ms,
        );

        PlaybackStateDto {
            current_track,
            track_pos_str,
            playing: snap.status == PlaybackStatus::Playing,
            buffering: is_snapshot_buffering(&snap),
            progress,
            position_ms: pos_ms,
            duration_ms,
            time_elapsed: format_ms(pos_ms),
            time_total: format_ms(duration_ms),
            volume: self.settings.volume,
            muted: self.settings.muted,
            shuffle: self.shuffle_on,
            repeat_on: self.repeat_on,
            repeat_mode: self.repeat_mode.clone(),
            sleep_timer_label: self.sleep_label.clone(),
            queue: self.build_track_dtos(&self.queue, cur_id),
            queue_index: self.queue_index,
            lyrics: self.lyrics.clone(),
            plain_lyrics: self.plain_lyrics.clone(),
            lyrics_source: self.lyrics_source.clone(),
            active_lyric_index: active_lyric,
            lyric_offset_ms: self.lyric_offset_ms,
        }
    }

    pub fn build_album_dtos(&self, list: &[AlbumSummary]) -> Vec<AlbumDto> {
        list.iter()
            .enumerate()
            .map(|(i, a)| AlbumDto {
                index: i,
                album: a.album.clone(),
                artist: a.artist.clone(),
                year: a.year,
                spec: if a.scope == "personal" {
                    "Vault".to_string()
                } else if a.scope == "local" {
                    if self.is_english() {
                        "Local".to_string()
                    } else {
                        "Lokal".to_string()
                    }
                } else if a.year > 0 {
                    format!("{}", a.year)
                } else {
                    "FLAC".to_string()
                },
                scope: a.scope.clone(),
                track_count: a.track_count,
                duration_ms: a.duration_ms,
                cover_hash: a.cover_hash.clone(),
            })
            .collect()
    }

    pub fn build_track_dtos(&self, list: &[PlayerTrack], active_id: &str) -> Vec<TrackDto> {
        let is_en = self.is_english();
        let fav_ids: HashSet<&str> = self.favorite_tracks.iter().map(|t| t.id.as_str()).collect();
        list.iter()
            .enumerate()
            .map(|(i, t)| TrackDto {
                index: i,
                id: t.id.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                album: t.album.clone(),
                duration_ms: t.duration_ms,
                duration_str: format_ms(t.duration_ms.max(0) as u64),
                spec: t.quality_label(),
                short_spec: t.short_spec(),
                is_hi_res: t.is_hi_res(),
                scope: t.scope.clone(),
                visibility: t.visibility.clone(),
                can_download: download_permitted(t, self.user_can_download),
                is_stream_only: t.scope == "personal" && t.visibility == "public_stream",
                favorite: t.favorite || fav_ids.contains(t.id.as_str()),
                cached: self.cached_ids.contains(&t.id),
                active: !active_id.is_empty() && t.id == active_id,
                credit: public_vault_credit(t, is_en),
                cover_hash: t.cover_hash.clone(),
            })
            .collect()
    }

    pub fn build_account_dtos(&self) -> Vec<AccountDto> {
        let accounts = self.store.list_accounts().unwrap_or_default();
        accounts
            .into_iter()
            .map(|a: SavedAccount| {
                let initials: String = a
                    .username
                    .chars()
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                let tier = normalize_tier(&a.tier).to_uppercase();
                let subtitle = tier.clone();
                let avatar_cache_key = self
                    .account_avatar_keys
                    .get(&a.id)
                    .cloned()
                    .or_else(|| {
                        if a.active && self.avatar_bytes.is_some() {
                            Some(self.avatar_cache_key.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                AccountDto {
                    id: a.id.clone(),
                    initials: if initials.is_empty() {
                        "BK".to_string()
                    } else {
                        initials
                    },
                    username: a.username,
                    server_url: a.server_url,
                    tier,
                    subtitle,
                    active: a.active,
                    avatar_cache_key,
                }
            })
            .collect()
    }

    pub fn build_playlist_dtos(&self) -> Vec<PlaylistDto> {
        self.playlists
            .iter()
            .map(|p| PlaylistDto {
                id: p.id.clone(),
                name: p.name.clone(),
                track_count: p.track_count,
                count_text: format!("{}", p.track_count),
            })
            .collect()
    }

    pub fn build_listening_stats_dto(&self) -> ListeningStatsDto {
        let is_en = self.is_english();
        let cur_id = self
            .current_track()
            .map(|t| t.id.as_str())
            .unwrap_or_default();

        if let Some(ref st) = self.profile_stats {
            let total_plays = format!("{}x", st.total_plays);
            let total_sub = if is_en {
                format!("{} unique tracks", st.unique_tracks)
            } else {
                format!("{} lagu unik", st.unique_tracks)
            };
            let listen_time = format_listen_duration(st.total_listen_ms);
            let listen_sub = if is_en {
                format!("{} unique artists", st.unique_artists)
            } else {
                format!("{} artis unik", st.unique_artists)
            };
            let hires_pct = format!("{}%", st.hires_pct);
            let hires_sub = if st.hires_pct > 0 {
                "Hi-Res Lossless".to_string()
            } else {
                "Lossless".to_string()
            };
            let top_album = if st.top_album.is_empty() {
                "—".to_string()
            } else {
                st.top_album.clone()
            };
            let top_album_sub = if st.top_album_plays > 0 {
                format!("{} · {}x", st.top_album_artist, st.top_album_plays)
            } else if is_en {
                "No data yet".to_string()
            } else {
                "Belum ada data".to_string()
            };

            let top_artists: Vec<TopArtistDto> = st
                .top_artists
                .iter()
                .take(5)
                .enumerate()
                .map(|(i, a)| TopArtistDto {
                    rank_str: format!("{:02}.", i + 1),
                    artist: a.artist.clone(),
                    stat_str: format!("{}x", a.plays),
                    plays: a.plays,
                    ratio: a.ratio.clamp(0.04, 1.0),
                    is_first: i == 0,
                })
                .collect();

            let top_songs: Vec<TopSongDto> = st
                .top_songs
                .iter()
                .take(5)
                .enumerate()
                .map(|(i, s)| TopSongDto {
                    index: i,
                    rank_str: format!("{:02}.", i + 1),
                    id: s.track.id.clone(),
                    title: s.track.title.clone(),
                    subtitle: format!("{} · {}", s.track.artist, s.track.quality_label()),
                    plays_str: format!("{}x", s.plays),
                    plays: s.plays,
                    is_first: i == 0,
                    active: !cur_id.is_empty() && s.track.id == cur_id,
                    cover_hash: s.track.cover_hash.clone(),
                })
                .collect();

            return ListeningStatsDto {
                total_plays,
                total_sub,
                listen_time,
                listen_sub,
                hires_pct,
                hires_sub,
                top_album,
                top_album_sub,
                history_capped: st.history_capped || self.stats_capped,
                top_artists,
                top_songs,
            };
        }

        // Fallback dari history lokal HANYA jika server mengembalikan HTTP 404/405 untuk /api/v1/me/stats
        if !self.stats_from_history_fallback {
            return ListeningStatsDto {
                total_plays: "0x".to_string(),
                total_sub: if is_en {
                    "0 unique tracks".to_string()
                } else {
                    "0 lagu unik".to_string()
                },
                listen_time: "0m".to_string(),
                listen_sub: if is_en {
                    "0 unique artists".to_string()
                } else {
                    "0 artis unik".to_string()
                },
                hires_pct: "0%".to_string(),
                hires_sub: "Lossless".to_string(),
                top_album: "—".to_string(),
                top_album_sub: if is_en {
                    "No data yet".to_string()
                } else {
                    "Belum ada data".to_string()
                },
                history_capped: false,
                top_artists: Vec::new(),
                top_songs: Vec::new(),
            };
        }

        let computed = compute_listening_stats(&self.history_items);
        let max_artist_plays = computed
            .top_artists
            .first()
            .map(|a| a.1)
            .unwrap_or(1)
            .max(1);
        let top_artists = computed
            .top_artists
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, (artist, plays))| TopArtistDto {
                rank_str: format!("{:02}.", i + 1),
                artist: artist.clone(),
                stat_str: format!("{plays}x"),
                plays: *plays as i64,
                ratio: (*plays as f32 / max_artist_plays as f32).clamp(0.04, 1.0),
                is_first: i == 0,
            })
            .collect();

        let top_songs = computed
            .top_songs
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, (trk, plays))| TopSongDto {
                index: i,
                rank_str: format!("{:02}.", i + 1),
                id: trk.id.clone(),
                title: trk.title.clone(),
                subtitle: format!("{} · {}", trk.artist, trk.quality_label()),
                plays_str: format!("{plays}x"),
                plays: *plays as i64,
                is_first: i == 0,
                active: !cur_id.is_empty() && trk.id == cur_id,
                cover_hash: trk.cover_hash.clone(),
            })
            .collect();

        ListeningStatsDto {
            total_plays: format!("{}x", computed.total_plays),
            total_sub: if is_en {
                format!("{} unique tracks", computed.unique_tracks)
            } else {
                format!("{} lagu unik", computed.unique_tracks)
            },
            listen_time: format_listen_duration(computed.total_listen_ms),
            listen_sub: if is_en {
                format!("{} unique artists", computed.unique_artists)
            } else {
                format!("{} artis unik", computed.unique_artists)
            },
            hires_pct: format!("{}%", computed.hires_pct),
            hires_sub: if computed.hires_pct > 0 {
                "Hi-Res Lossless".to_string()
            } else {
                "Lossless".to_string()
            },
            top_album: if computed.top_album.is_empty() {
                "—".to_string()
            } else {
                computed.top_album
            },
            top_album_sub: if computed.top_album_plays > 0 {
                format!("{} · {}x", computed.top_album_artist, computed.top_album_plays)
            } else if is_en {
                "No data yet".to_string()
            } else {
                "Belum ada data".to_string()
            },
            history_capped: self.stats_capped,
            top_artists,
            top_songs,
        }
    }

    pub fn build_vault_group_rows(&self) -> Vec<GroupRowDto> {
        let is_en = self.is_english();
        let q = self.vault_search.trim().to_ascii_lowercase();
        let filtered: Vec<&PlayerTrack> = self
            .vault_tracks
            .iter()
            .filter(|t| {
                q.is_empty()
                    || t.title.to_ascii_lowercase().contains(&q)
                    || t.artist.to_ascii_lowercase().contains(&q)
                    || t.album.to_ascii_lowercase().contains(&q)
            })
            .collect();

        let vis_badge = |vis: &str| -> (String, String) {
            match vis.trim().to_ascii_lowercase().as_str() {
                "public_download" => (
                    if is_en {
                        "Public download".to_string()
                    } else {
                        "Publik unduh".to_string()
                    },
                    "vault".to_string(),
                ),
                "public_stream" => (
                    if is_en {
                        "Public stream".to_string()
                    } else {
                        "Publik stream".to_string()
                    },
                    "accent".to_string(),
                ),
                _ => (
                    if is_en {
                        "Private".to_string()
                    } else {
                        "Privat".to_string()
                    },
                    "neutral".to_string(),
                ),
            }
        };

        let mut rows = Vec::new();
        match self.vault_group_mode.as_str() {
            "file" => {
                for (idx, t) in filtered.iter().enumerate() {
                    let (badge, bkind) = vis_badge(&t.visibility);
                    rows.push(GroupRowDto {
                        kind: "track".to_string(),
                        key: t.id.clone(),
                        title: t.title.clone(),
                        subtitle: format!(
                            "{} · {} · {}",
                            t.artist,
                            t.album,
                            fmt_size_bytes(t.size_bytes)
                        ),
                        badge,
                        badge_kind: bkind,
                        expanded: false,
                        selected: self.vault_selected.contains(&t.id),
                        partial_selected: false,
                        active: false,
                        track_id: t.id.clone(),
                        index: idx,
                        duration_str: format_ms(t.duration_ms.max(0) as u64),
                        cover_hash: t.cover_hash.clone(),
                        visibility: t.visibility.clone(),
                    });
                }
            }
            "album" => {
                let mut by_album: BTreeMap<(String, String), Vec<&PlayerTrack>> = BTreeMap::new();
                for t in filtered {
                    let album = if t.album.trim().is_empty() {
                        "Singles".to_string()
                    } else {
                        t.album.clone()
                    };
                    let artist = if t.artist.trim().is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        t.artist.clone()
                    };
                    by_album.entry((album, artist)).or_default().push(t);
                }
                for ((album, artist), tracks) in by_album {
                    let key = format!("{}::{}", artist, album);
                    let expanded = self.vault_expanded_albums.contains(&key);
                    let total_bytes: i64 = tracks.iter().map(|t| t.size_bytes.max(0)).sum();
                    let cover_hash = tracks
                        .iter()
                        .find(|t| !t.cover_hash.is_empty())
                        .map(|t| t.cover_hash.clone())
                        .unwrap_or_default();
                    let spec = tracks
                        .first()
                        .map(|t| t.short_spec())
                        .unwrap_or_else(|| "FLAC".to_string());
                    let sel_count = tracks
                        .iter()
                        .filter(|t| self.vault_selected.contains(&t.id))
                        .count();
                    let all_sel = !tracks.is_empty() && sel_count == tracks.len();
                    let part_sel = sel_count > 0 && sel_count < tracks.len();
                    rows.push(GroupRowDto {
                        kind: "album".to_string(),
                        key: key.clone(),
                        title: album,
                        subtitle: format!(
                            "{} · {} {} · {}",
                            artist,
                            tracks.len(),
                            if is_en { "tracks" } else { "lagu" },
                            fmt_size_bytes(total_bytes)
                        ),
                        badge: spec,
                        badge_kind: "vault".to_string(),
                        expanded,
                        selected: all_sel,
                        partial_selected: part_sel,
                        active: false,
                        track_id: String::new(),
                        index: 0,
                        duration_str: String::new(),
                        cover_hash,
                        visibility: String::new(),
                    });
                    if expanded {
                        for (idx, t) in tracks.iter().enumerate() {
                            let (badge, bkind) = vis_badge(&t.visibility);
                            rows.push(GroupRowDto {
                                kind: "track".to_string(),
                                key: t.id.clone(),
                                title: t.title.clone(),
                                subtitle: format!(
                                    "{} · {}",
                                    t.artist,
                                    fmt_size_bytes(t.size_bytes)
                                ),
                                badge,
                                badge_kind: bkind,
                                expanded: false,
                                selected: self.vault_selected.contains(&t.id),
                                partial_selected: false,
                                active: false,
                                track_id: t.id.clone(),
                                index: idx,
                                duration_str: format_ms(t.duration_ms.max(0) as u64),
                                cover_hash: t.cover_hash.clone(),
                                visibility: t.visibility.clone(),
                            });
                        }
                    }
                }
            }
            _ => {
                // artist -> album -> track
                let mut by_artist: BTreeMap<String, BTreeMap<String, Vec<&PlayerTrack>>> =
                    BTreeMap::new();
                for t in filtered {
                    let artist = if t.artist.trim().is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        t.artist.clone()
                    };
                    let album = if t.album.trim().is_empty() {
                        "Singles".to_string()
                    } else {
                        t.album.clone()
                    };
                    by_artist
                        .entry(artist)
                        .or_default()
                        .entry(album)
                        .or_default()
                        .push(t);
                }
                for (artist, albums) in by_artist {
                    let expanded_a = self.vault_expanded_artists.contains(&artist);
                    let track_count: usize = albums.values().map(|v| v.len()).sum();
                    let total_bytes: i64 = albums
                        .values()
                        .flat_map(|v| v.iter())
                        .map(|t| t.size_bytes.max(0))
                        .sum();
                    let sel_count = albums
                        .values()
                        .flat_map(|v| v.iter())
                        .filter(|t| self.vault_selected.contains(&t.id))
                        .count();
                    let all_sel = track_count > 0 && sel_count == track_count;
                    let part_sel = sel_count > 0 && sel_count < track_count;
                    rows.push(GroupRowDto {
                        kind: "artist".to_string(),
                        key: artist.clone(),
                        title: artist.clone(),
                        subtitle: format!(
                            "{} {} · {} {} · {}",
                            albums.len(),
                            if is_en { "albums" } else { "album" },
                            track_count,
                            if is_en { "tracks" } else { "lagu" },
                            fmt_size_bytes(total_bytes)
                        ),
                        badge: String::new(),
                        badge_kind: "neutral".to_string(),
                        expanded: expanded_a,
                        selected: all_sel,
                        partial_selected: part_sel,
                        active: false,
                        track_id: String::new(),
                        index: 0,
                        duration_str: String::new(),
                        cover_hash: String::new(),
                        visibility: String::new(),
                    });
                    if expanded_a {
                        for (album, tracks) in albums {
                            let al_key = format!("{}::{}", artist, album);
                            let expanded_al = self.vault_expanded_albums.contains(&al_key);
                            let al_bytes: i64 = tracks.iter().map(|t| t.size_bytes.max(0)).sum();
                            let cover_hash = tracks
                                .iter()
                                .find(|t| !t.cover_hash.is_empty())
                                .map(|t| t.cover_hash.clone())
                                .unwrap_or_default();
                            let spec = tracks
                                .first()
                                .map(|t| t.short_spec())
                                .unwrap_or_else(|| "FLAC".to_string());
                            let al_sel_count = tracks
                                .iter()
                                .filter(|t| self.vault_selected.contains(&t.id))
                                .count();
                            let al_all_sel = !tracks.is_empty() && al_sel_count == tracks.len();
                            let al_part_sel = al_sel_count > 0 && al_sel_count < tracks.len();
                            rows.push(GroupRowDto {
                                kind: "album".to_string(),
                                key: al_key,
                                title: album,
                                subtitle: format!(
                                    "{} {} · {} · {}",
                                    tracks.len(),
                                    if is_en { "tracks" } else { "lagu" },
                                    spec,
                                    fmt_size_bytes(al_bytes)
                                ),
                                badge: String::new(),
                                badge_kind: "neutral".to_string(),
                                expanded: expanded_al,
                                selected: al_all_sel,
                                partial_selected: al_part_sel,
                                active: false,
                                track_id: String::new(),
                                index: 0,
                                duration_str: String::new(),
                                cover_hash,
                                visibility: String::new(),
                            });
                            if expanded_al {
                                for (idx, t) in tracks.iter().enumerate() {
                                    let (badge, bkind) = vis_badge(&t.visibility);
                                    rows.push(GroupRowDto {
                                        kind: "track".to_string(),
                                        key: t.id.clone(),
                                        title: t.title.clone(),
                                        subtitle: format!(
                                            "{} · {} · {}",
                                            t.artist,
                                            t.album,
                                            fmt_size_bytes(t.size_bytes)
                                        ),
                                        badge,
                                        badge_kind: bkind,
                                        expanded: false,
                                        selected: self.vault_selected.contains(&t.id),
                                        partial_selected: false,
                                        active: false,
                                        track_id: t.id.clone(),
                                        index: idx,
                                        duration_str: format_ms(t.duration_ms.max(0) as u64),
                                        cover_hash: t.cover_hash.clone(),
                                        visibility: t.visibility.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    pub fn build_offline_group_rows(&self) -> Vec<GroupRowDto> {
        let is_en = self.is_english();
        let cur_id = self
            .current_track()
            .map(|t| t.id.as_str())
            .unwrap_or_default();
        let q = self.offline_search.trim().to_ascii_lowercase();
        let all: Vec<(usize, &PlayerTrack)> = self
            .offline_tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                q.is_empty()
                    || t.title.to_ascii_lowercase().contains(&q)
                    || t.artist.to_ascii_lowercase().contains(&q)
                    || t.album.to_ascii_lowercase().contains(&q)
            })
            .collect();

        let mut rows = Vec::new();
        match self.offline_group_mode.as_str() {
            "tracks" => {
                let mut sorted = all;
                sorted.sort_by(|a, b| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase()));
                for (orig_idx, t) in sorted {
                    rows.push(GroupRowDto {
                        kind: "track".to_string(),
                        key: t.id.clone(),
                        title: t.title.clone(),
                        subtitle: format!("{} · {}", t.artist, t.album),
                        badge: t.short_spec(),
                        badge_kind: "vault".to_string(),
                        expanded: false,
                        selected: false,
                        partial_selected: false,
                        active: !cur_id.is_empty() && t.id == cur_id,
                        track_id: t.id.clone(),
                        index: orig_idx,
                        duration_str: format_ms(t.duration_ms.max(0) as u64),
                        cover_hash: t.cover_hash.clone(),
                        visibility: String::new(),
                    });
                }
            }
            "recent" => {
                for (orig_idx, t) in all {
                    rows.push(GroupRowDto {
                        kind: "track".to_string(),
                        key: t.id.clone(),
                        title: t.title.clone(),
                        subtitle: format!("{} · {}", t.artist, t.album),
                        badge: t.short_spec(),
                        badge_kind: "vault".to_string(),
                        expanded: false,
                        selected: false,
                        partial_selected: false,
                        active: !cur_id.is_empty() && t.id == cur_id,
                        track_id: t.id.clone(),
                        index: orig_idx,
                        duration_str: format_ms(t.duration_ms.max(0) as u64),
                        cover_hash: t.cover_hash.clone(),
                        visibility: String::new(),
                    });
                }
            }
            "album" => {
                let mut by_album: BTreeMap<(String, String), Vec<(usize, &PlayerTrack)>> =
                    BTreeMap::new();
                for (idx, t) in all {
                    let album = if t.album.trim().is_empty() {
                        "Singles".to_string()
                    } else {
                        t.album.clone()
                    };
                    let artist = if t.artist.trim().is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        t.artist.clone()
                    };
                    by_album.entry((album, artist)).or_default().push((idx, t));
                }
                for ((album, artist), tracks) in by_album {
                    let key = format!("{}::{}", artist, album);
                    let expanded = self.offline_expanded_albums.contains(&key);
                    let total_bytes: i64 = tracks.iter().map(|(_, t)| t.size_bytes.max(0)).sum();
                    let cover_hash = tracks
                        .iter()
                        .find(|(_, t)| !t.cover_hash.is_empty())
                        .map(|(_, t)| t.cover_hash.clone())
                        .unwrap_or_default();
                    let spec = tracks
                        .first()
                        .map(|(_, t)| t.short_spec())
                        .unwrap_or_else(|| "FLAC".to_string());
                    rows.push(GroupRowDto {
                        kind: "album".to_string(),
                        key,
                        title: album,
                        subtitle: format!(
                            "{} · {} {} · {}",
                            artist,
                            tracks.len(),
                            if is_en { "tracks" } else { "lagu" },
                            fmt_size_bytes(total_bytes)
                        ),
                        badge: spec,
                        badge_kind: "vault".to_string(),
                        expanded,
                        selected: false,
                        partial_selected: false,
                        active: false,
                        track_id: String::new(),
                        index: 0,
                        duration_str: String::new(),
                        cover_hash,
                        visibility: String::new(),
                    });
                    if expanded {
                        for (orig_idx, t) in tracks {
                            rows.push(GroupRowDto {
                                kind: "track".to_string(),
                                key: t.id.clone(),
                                title: t.title.clone(),
                                subtitle: format!("{} · {}", t.artist, t.album),
                                badge: t.short_spec(),
                                badge_kind: "vault".to_string(),
                                expanded: false,
                                selected: false,
                                partial_selected: false,
                                active: !cur_id.is_empty() && t.id == cur_id,
                                track_id: t.id.clone(),
                                index: orig_idx,
                                duration_str: format_ms(t.duration_ms.max(0) as u64),
                                cover_hash: t.cover_hash.clone(),
                                visibility: String::new(),
                            });
                        }
                    }
                }
            }
            _ => {
                let mut by_artist: BTreeMap<String, BTreeMap<String, Vec<(usize, &PlayerTrack)>>> =
                    BTreeMap::new();
                for (idx, t) in all {
                    let artist = if t.artist.trim().is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        t.artist.clone()
                    };
                    let album = if t.album.trim().is_empty() {
                        "Singles".to_string()
                    } else {
                        t.album.clone()
                    };
                    by_artist
                        .entry(artist)
                        .or_default()
                        .entry(album)
                        .or_default()
                        .push((idx, t));
                }
                for (artist, albums) in by_artist {
                    let expanded_a = self.offline_expanded_artists.contains(&artist);
                    let track_count: usize = albums.values().map(|v| v.len()).sum();
                    let total_bytes: i64 = albums
                        .values()
                        .flat_map(|v| v.iter())
                        .map(|(_, t)| t.size_bytes.max(0))
                        .sum();
                    rows.push(GroupRowDto {
                        kind: "artist".to_string(),
                        key: artist.clone(),
                        title: artist.clone(),
                        subtitle: format!(
                            "{} {} · {} {} · {}",
                            albums.len(),
                            if is_en { "albums" } else { "album" },
                            track_count,
                            if is_en { "tracks" } else { "lagu" },
                            fmt_size_bytes(total_bytes)
                        ),
                        badge: String::new(),
                        badge_kind: "neutral".to_string(),
                        expanded: expanded_a,
                        selected: false,
                        partial_selected: false,
                        active: false,
                        track_id: String::new(),
                        index: 0,
                        duration_str: String::new(),
                        cover_hash: String::new(),
                        visibility: String::new(),
                    });
                    if expanded_a {
                        for (album, tracks) in albums {
                            let al_key = format!("{}::{}", artist, album);
                            let expanded_al = self.offline_expanded_albums.contains(&al_key);
                            let al_bytes: i64 =
                                tracks.iter().map(|(_, t)| t.size_bytes.max(0)).sum();
                            let cover_hash = tracks
                                .iter()
                                .find(|(_, t)| !t.cover_hash.is_empty())
                                .map(|(_, t)| t.cover_hash.clone())
                                .unwrap_or_default();
                            let spec = tracks
                                .first()
                                .map(|(_, t)| t.short_spec())
                                .unwrap_or_else(|| "FLAC".to_string());
                            rows.push(GroupRowDto {
                                kind: "album".to_string(),
                                key: al_key,
                                title: album,
                                subtitle: format!(
                                    "{} {} · {} · {}",
                                    tracks.len(),
                                    if is_en { "tracks" } else { "lagu" },
                                    spec,
                                    fmt_size_bytes(al_bytes)
                                ),
                                badge: spec,
                                badge_kind: "vault".to_string(),
                                expanded: expanded_al,
                                selected: false,
                                partial_selected: false,
                                active: false,
                                track_id: String::new(),
                                index: 0,
                                duration_str: String::new(),
                                cover_hash,
                                visibility: String::new(),
                            });
                            if expanded_al {
                                for (orig_idx, t) in tracks {
                                    rows.push(GroupRowDto {
                                        kind: "track".to_string(),
                                        key: t.id.clone(),
                                        title: t.title.clone(),
                                        subtitle: format!("{} · {}", t.artist, t.album),
                                        badge: String::new(),
                                        badge_kind: "neutral".to_string(),
                                        expanded: false,
                                        selected: false,
                                        partial_selected: false,
                                        active: !cur_id.is_empty() && t.id == cur_id,
                                        track_id: t.id.clone(),
                                        index: orig_idx,
                                        duration_str: format_ms(t.duration_ms.max(0) as u64),
                                        cover_hash: t.cover_hash.clone(),
                                        visibility: String::new(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    pub fn find_track_by_id(&self, track_id: &str) -> Option<PlayerTrack> {
        self.queue
            .iter()
            .chain(self.detail_tracks.iter())
            .chain(self.library_tracks.iter())
            .chain(self.collection_tracks.iter())
            .chain(self.favorite_tracks.iter())
            .chain(self.history_tracks.iter())
            .chain(self.vault_tracks.iter())
            .chain(self.offline_tracks.iter())
            .chain(self.local_tracks.iter())
            .chain(self.home_hires_tracks.iter())
            .chain(self.top_song_tracks.iter())
            .find(|t| t.id == track_id)
            .cloned()
    }

    pub fn inspect_track_dto(&self, trk: &PlayerTrack) -> TrackInspectDto {
        let is_en = self.is_english();
        let cached_path = self
            .store
            .get_cached_track_path(&trk.id)
            .ok()
            .flatten()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".to_string());
        let source = match trk.scope.as_str() {
            "personal" => {
                if is_en {
                    "Personal Vault".to_string()
                } else {
                    "Vault Pribadi".to_string()
                }
            }
            "local" => {
                if is_en {
                    "Local device".to_string()
                } else {
                    "Perangkat lokal".to_string()
                }
            }
            _ => {
                if is_en {
                    "Global catalog".to_string()
                } else {
                    "Katalog Global".to_string()
                }
            }
        };
        let lyrics = if trk.lyrics_synced {
            if is_en {
                "Synced LRC"
            } else {
                "Lirik tersinkron (LRC)"
            }
        } else if trk.has_lyrics {
            if is_en {
                "Plain lyrics"
            } else {
                "Lirik teks"
            }
        } else if is_en {
            "Not embedded"
        } else {
            "Belum tersedia"
        };

        TrackInspectDto {
            id: trk.id.clone(),
            title: trk.title.clone(),
            artist: trk.artist.clone(),
            album: trk.album.clone(),
            album_artist: if trk.album_artist.is_empty() {
                trk.artist.clone()
            } else {
                trk.album_artist.clone()
            },
            track_disc: format!(
                "{} / {}",
                if trk.track_no > 0 {
                    trk.track_no.to_string()
                } else {
                    "—".to_string()
                },
                if trk.disc_no > 0 {
                    trk.disc_no.to_string()
                } else {
                    "1".to_string()
                }
            ),
            year: if trk.year > 0 {
                trk.year.to_string()
            } else {
                "—".to_string()
            },
            duration: format_ms(trk.duration_ms.max(0) as u64),
            quality: trk.quality_label(),
            codec: if trk.codec.is_empty() {
                "FLAC".to_string()
            } else {
                trk.codec.to_uppercase()
            },
            sample: trk.sample_format_text(),
            bitrate: trk.bitrate_text(),
            channels: trk.channels_text(),
            size: trk.size_text(),
            source,
            lyrics: lyrics.to_string(),
            isrc: if trk.isrc.is_empty() {
                "—".to_string()
            } else {
                trk.isrc.clone()
            },
            path: cached_path,
        }
    }
}

pub fn eq_config_from_settings(s: &AppSettings) -> EqConfig {
    let mut cfg = EqConfig::default();
    cfg.enabled = s.eq_enabled;
    cfg.mode = s.eq_mode.clone();
    cfg.preamp_db = s.eq_preamp_db;
    cfg.bands = s.eq_bands;
    cfg.peq_filters = s.peq_filters.clone();
    cfg.balance_lr_db = s.balance_lr_db;
    cfg.crossfeed_enabled = s.crossfeed_enabled;
    cfg.crossfeed_level = s.crossfeed_level;
    cfg
}

pub fn eq_preset_label_for(code: &str) -> String {
    EQ_PRESETS
        .iter()
        .find(|(k, _, _)| k.eq_ignore_ascii_case(code))
        .map(|(_, label, _)| (*label).to_string())
        .unwrap_or_else(|| {
            if code.trim().is_empty() {
                "FLAT".to_string()
            } else {
                code.to_uppercase()
            }
        })
}

pub fn avatar_disk_key(account_id: &str) -> String {
    let safe: String = account_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("av_{safe}")
}

pub fn is_snapshot_buffering(snap: &AudioSnapshot) -> bool {
    snap.status == PlaybackStatus::Loading
}

pub fn build_audio_pipeline_dto(
    snap: &AudioSnapshot,
    settings: &AppSettings,
    is_en: bool,
) -> AudioPipelineDto {
    let active_output_label = if !snap.output_device.trim().is_empty() {
        snap.short_output_label()
    } else if !settings.output_device.trim().is_empty() {
        format!("Shared · {}", settings.output_device)
    } else {
        "Shared · Default Output".to_string()
    };

    let src_rate = if snap.sample_rate > 0 {
        format_hz_khz(snap.sample_rate)
    } else {
        "—".to_string()
    };
    let out_rate = if snap.output_sample_rate > 0 {
        format_hz_khz(snap.output_sample_rate)
    } else {
        "—".to_string()
    };
    let out_format = if !snap.output_format.is_empty() {
        snap.output_format.clone()
    } else {
        "—".to_string()
    };
    let pcm_rate = if snap.pcm_data_rate_kbps > 0 {
        format!("{} kbps", snap.pcm_data_rate_kbps)
    } else if snap.output_sample_rate > 0 && snap.output_channels > 0 {
        let kbps = (snap.output_sample_rate as u64 * snap.output_channels as u64 * 24) / 1000;
        format!("{kbps} kbps")
    } else {
        "—".to_string()
    };
    let resampler = if snap.bit_perfect_active {
        "Bypass (1:1)".to_string()
    } else if snap.sample_rate > 0
        && snap.output_sample_rate > 0
        && snap.sample_rate != snap.output_sample_rate
    {
        format!(
            "Sinc ({} → {})",
            format_hz_khz(snap.sample_rate),
            format_hz_khz(snap.output_sample_rate)
        )
    } else {
        "Passthrough".to_string()
    };
    let out_channels = format!("{} ch", snap.output_channels.max(2));
    let volume_mode = if snap.bit_perfect_active && !settings.bit_perfect_app_volume {
        "Fixed 100% (0 dB)"
    } else if snap.bit_perfect_active {
        if is_en { "Perceptual dB" } else { "Perseptual dB" }
    } else {
        "Software"
    };
    let replay_gain = if snap.bit_perfect_active && settings.replay_gain_bypass_bit_perfect {
        "Bypass".to_string()
    } else if settings.replay_gain_mode == "off" {
        if is_en { "Off" } else { "Mati" }.to_string()
    } else {
        settings.replay_gain_mode.to_uppercase()
    };
    let api = if !snap.output_api.is_empty() {
        snap.output_api.clone()
    } else if snap.bit_perfect_active {
        "ALSA Direct".to_string()
    } else {
        "CPAL Shared".to_string()
    };
    let os_mixer = if snap.bit_perfect_active {
        if is_en { "Bypassed" } else { "Di-bypass" }
    } else if is_en {
        "Active"
    } else {
        "Aktif"
    };
    let bp_reason = if snap.bit_perfect_active {
        if is_en {
            "Direct hardware · OS mixer & DSP bypassed".to_string()
        } else {
            "Langsung ke DAC · Mixer OS & DSP di-bypass".to_string()
        }
    } else if is_en {
        "Shared OS mixer active".to_string()
    } else {
        "Mixer audio OS aktif".to_string()
    };

    let audio_pipeline_text = if snap.sample_rate > 0 {
        format!("{src_rate} → {out_rate} · {out_format} · {api}")
    } else if is_en {
        "Ready · Waiting for audio stream".to_string()
    } else {
        "Siap · Menunggu aliran audio".to_string()
    };

    AudioPipelineDto {
        audio_pipeline_text,
        bp_reason_text: bp_reason,
        bit_perfect_active: snap.bit_perfect_active,
        app_volume_enabled: settings.bit_perfect_app_volume,
        active_output_label,
        src_rate,
        src_bit_depth: snap.source_bit_depth,
        src_hz: snap.sample_rate,
        pcm_rate,
        pcm_kbps: snap.pcm_data_rate_kbps,
        resampler,
        resampling: snap.resampling,
        out_format,
        out_rate,
        out_hz: snap.output_sample_rate,
        out_bit_depth: snap.output_bit_depth,
        out_channels,
        volume_mode: volume_mode.to_string(),
        replay_gain,
        replay_gain_detail: snap.replay_gain_status.clone(),
        eq_status: snap.eq_status.clone(),
        dsp_fx_status: snap.dsp_fx_status.clone(),
        gapless_ready: snap.gapless_ready,
        buffer: format!("{} ms", snap.buffer_ms.max(settings.buffer_ms)),
        buffer_ms: snap.buffer_ms.max(settings.buffer_ms),
        buffer_frames: snap.buffer_frames,
        buffer_fill_pct: snap.buffer_fill_pct,
        played_frames: snap.played_frames,
        stream_buffered_ahead_ms: snap.stream_buffered_ahead_ms,
        stream_from_cache: snap.stream_from_cache,
        uac_hw_volume: snap.uac_hw_volume,
        uac_hw_vol_cur_db: snap.uac_hw_vol_cur_db,
        live_peak_l_db: snap.live_peak_l_db,
        live_peak_r_db: snap.live_peak_r_db,
        live_rms_db: snap.live_rms_db,
        live_peak_db: snap.live_peak_db,
        live_bass_db: snap.live_bass_db,
        api,
        os_mixer: os_mixer.to_string(),
    }
}

pub fn resolve_is_english(lang: &str) -> bool {
    match lang.trim().to_ascii_lowercase().as_str() {
        "en" | "en-us" | "en-gb" | "english" => true,
        "id" | "id-id" | "indonesian" | "bahasa" => false,
        _ => {
            let env = std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LC_MESSAGES"))
                .or_else(|_| std::env::var("LANG"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            !env.starts_with("id")
        }
    }
}

pub fn dedup_queue_with_target(tracks: Vec<PlayerTrack>, idx: usize) -> (Vec<PlayerTrack>, usize) {
    let target_id = tracks.get(idx).map(|t| t.id.clone());
    let mut seen = HashSet::new();
    let mut deduped = Vec::with_capacity(tracks.len());
    for trk in tracks {
        if seen.insert(trk.id.clone()) {
            deduped.push(trk);
        }
    }
    let mapped = target_id
        .and_then(|id| deduped.iter().position(|t| t.id == id))
        .unwrap_or(0);
    (deduped, mapped)
}

pub fn build_shuffle_order(len: usize, anchor_idx: usize) -> Vec<usize> {
    if len == 0 {
        return Vec::new();
    }
    let anchor = anchor_idx.min(len - 1);
    let mut rest: Vec<usize> = (0..len).filter(|&i| i != anchor).collect();
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15)
        ^ ((len as u64) << 17)
        ^ (anchor as u64);
    for i in (1..rest.len()).rev() {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((seed >> 33) as usize) % (i + 1);
        rest.swap(i, j);
    }
    let mut out = Vec::with_capacity(len);
    out.push(anchor);
    out.extend(rest);
    out
}

pub fn resolve_next_queue_index(
    len: usize,
    cur: usize,
    delta: isize,
    repeat_on: bool,
    shuffle_on: bool,
    shuffle_order: &[usize],
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    if shuffle_on && shuffle_order.len() == len {
        let pos = shuffle_order.iter().position(|&i| i == cur)?;
        let next_pos = pos as isize + delta;
        if next_pos < 0 {
            return if repeat_on {
                Some(shuffle_order[len - 1])
            } else {
                Some(shuffle_order[0])
            };
        }
        if next_pos as usize >= len {
            return if repeat_on {
                Some(shuffle_order[0])
            } else {
                None
            };
        }
        return Some(shuffle_order[next_pos as usize]);
    }
    let next = cur as isize + delta;
    if next < 0 {
        return if repeat_on { Some(len - 1) } else { Some(0) };
    }
    if next as usize >= len {
        return if repeat_on { Some(0) } else { None };
    }
    Some(next as usize)
}

pub fn download_permitted(track: &PlayerTrack, user_can_download: bool) -> bool {
    if track.id.starts_with("local::") || track.scope == "local" {
        return true;
    }
    let is_stream_only = track.scope == "personal" && track.visibility == "public_stream";
    if !track.download_allowed || is_stream_only {
        return false;
    }
    user_can_download
}

pub fn download_blocked_message(track: &PlayerTrack, is_en: bool) -> String {
    let is_stream_only = track.scope == "personal" && track.visibility == "public_stream";
    if !track.download_allowed || is_stream_only {
        if is_en {
            "This track is stream-only (downloads are not allowed).".to_string()
        } else {
            "Lagu ini khusus stream-only (unduhan tidak diizinkan).".to_string()
        }
    } else if is_en {
        "Your account does not have offline download permission.".to_string()
    } else {
        "Akun Anda tidak memiliki izin unduhan offline.".to_string()
    }
}

pub fn public_vault_credit(t: &PlayerTrack, is_en: bool) -> String {
    if matches!(
        t.visibility.as_str(),
        "public_stream" | "public_download"
    ) {
        let owner = if !t.owner_display.trim().is_empty() {
            t.owner_display.trim()
        } else if !t.owner_username.trim().is_empty() {
            t.owner_username.trim()
        } else {
            ""
        };
        if !owner.is_empty() {
            return if is_en {
                format!("Shared by {owner}")
            } else {
                format!("Dibagikan oleh {owner}")
            };
        }
    }
    String::new()
}

pub fn build_local_albums(tracks: &[PlayerTrack]) -> Vec<AlbumSummary> {
    let mut grouped: BTreeMap<(String, String), Vec<&PlayerTrack>> = BTreeMap::new();
    for t in tracks {
        let artist = if t.artist.trim().is_empty() {
            "Unknown Artist".to_string()
        } else {
            t.artist.clone()
        };
        let album = if t.album.trim().is_empty() {
            "Local Singles".to_string()
        } else {
            t.album.clone()
        };
        grouped.entry((artist, album)).or_default().push(t);
    }
    grouped
        .into_iter()
        .map(|((artist, album), items)| {
            let duration_ms: i64 = items.iter().map(|t| t.duration_ms.max(0)).sum();
            let year = items.iter().map(|t| t.year).find(|&y| y > 0).unwrap_or(0);
            let cover_hash = items
                .iter()
                .find(|t| !t.cover_hash.is_empty())
                .map(|t| t.cover_hash.clone())
                .unwrap_or_default();
            AlbumSummary {
                album,
                artist,
                year,
                cover_hash,
                cover_url: String::new(),
                track_count: items.len() as i64,
                duration_ms,
                scope: "local".to_string(),
                added_at: 0,
            }
        })
        .collect()
}

pub fn find_active_lyric_index(lines: &[LyricLine], pos_ms: i64) -> i32 {
    if lines.is_empty() {
        return -1;
    }
    let mut active = -1i32;
    for (idx, line) in lines.iter().enumerate() {
        if line.time_ms <= pos_ms {
            active = idx as i32;
        } else {
            break;
        }
    }
    active
}

pub fn format_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

pub fn bytes_gb(b: i64) -> f64 {
    (b.max(0) as f64) / (1024.0 * 1024.0 * 1024.0)
}

pub fn fmt_size_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_listen_duration(total_ms: i64) -> String {
    let mins = (total_ms.max(0) / 60_000) as u64;
    if mins >= 60 {
        format!("{}j {}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

pub struct ListeningStats {
    pub total_plays: usize,
    pub unique_tracks: usize,
    pub total_listen_ms: i64,
    pub unique_artists: usize,
    pub hires_pct: i32,
    pub top_album: String,
    pub top_album_artist: String,
    pub top_album_plays: usize,
    pub top_artists: Vec<(String, usize)>,
    pub top_songs: Vec<(PlayerTrack, usize)>,
}

pub fn compute_listening_stats(items: &[HistoryItem]) -> ListeningStats {
    let total_plays = items.len();
    let mut track_ids = HashSet::new();
    let mut artist_counts: HashMap<String, usize> = HashMap::new();
    let mut album_counts: HashMap<(String, String), usize> = HashMap::new();
    let mut song_counts: HashMap<String, (PlayerTrack, usize)> = HashMap::new();
    let mut total_listen_ms: i64 = 0;
    let mut hires_count: usize = 0;

    for it in items {
        let t = &it.track;
        track_ids.insert(t.id.clone());
        total_listen_ms += t.duration_ms.max(0);
        if t.is_hi_res() {
            hires_count += 1;
        }
        let artist = if t.artist.trim().is_empty() {
            "Unknown Artist".to_string()
        } else {
            t.artist.clone()
        };
        *artist_counts.entry(artist.clone()).or_insert(0) += 1;
        if !t.album.trim().is_empty() {
            *album_counts.entry((t.album.clone(), artist)).or_insert(0) += 1;
        }
        song_counts
            .entry(t.id.clone())
            .and_modify(|e| e.1 += 1)
            .or_insert_with(|| (t.clone(), 1));
    }

    let unique_artists = artist_counts.len();
    let hires_pct = if total_plays > 0 {
        ((hires_count * 100) / total_plays) as i32
    } else {
        0
    };

    let mut top_artists: Vec<(String, usize)> = artist_counts.into_iter().collect();
    top_artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut top_songs: Vec<(PlayerTrack, usize)> = song_counts.into_values().collect();
    top_songs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title)));

    let ((top_album, top_album_artist), top_album_plays) = album_counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1))
        .unwrap_or(((String::new(), String::new()), 0));

    ListeningStats {
        total_plays,
        unique_tracks: track_ids.len(),
        total_listen_ms,
        unique_artists,
        hires_pct,
        top_album,
        top_album_artist,
        top_album_plays,
        top_artists,
        top_songs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(id: &str, title: &str, artist: &str, album: &str) -> PlayerTrack {
        PlayerTrack {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_ms: 180_000,
            codec: "flac".into(),
            bit_depth: 16,
            sample_rate: 44_100,
            ..Default::default()
        }
    }

    #[test]
    fn dedup_queue_removes_duplicates_and_maps_target() {
        let tracks = vec![
            mk_track("a", "A", "Art", "Alb"),
            mk_track("b", "B", "Art", "Alb"),
            mk_track("a", "A dup", "Art", "Alb"),
            mk_track("c", "C", "Art", "Alb"),
        ];
        let (deduped, mapped) = dedup_queue_with_target(tracks, 3);
        assert_eq!(deduped.len(), 3);
        assert_eq!(mapped, 2);
        assert_eq!(deduped[mapped].id, "c");
    }

    #[test]
    fn compute_listening_stats_aggregates_top_artists_songs_and_hires() {
        let mut t1 = mk_track("1", "HiRes", "Arctic Monkeys", "AM");
        t1.bit_depth = 24;
        t1.sample_rate = 96_000;
        let t2 = mk_track("2", "Lossless", "Billie Eilish", "HTE");
        let items = vec![
            HistoryItem {
                track: t1.clone(),
                played_at: 1,
                ..Default::default()
            },
            HistoryItem {
                track: t1.clone(),
                played_at: 2,
                ..Default::default()
            },
            HistoryItem {
                track: t2,
                played_at: 3,
                ..Default::default()
            },
        ];
        let stats = compute_listening_stats(&items);
        assert_eq!(stats.total_plays, 3);
        assert_eq!(stats.unique_tracks, 2);
        assert_eq!(stats.unique_artists, 2);
        assert_eq!(stats.hires_pct, 66);
        assert_eq!(stats.top_album, "AM");
        assert_eq!(stats.top_artists[0].0, "Arctic Monkeys");
        assert_eq!(stats.top_songs[0].0.id, "1");
    }

    #[test]
    fn queue_advances_sequentially_and_respects_repeat() {
        assert_eq!(resolve_next_queue_index(3, 0, 1, false, false, &[]), Some(1));
        assert_eq!(resolve_next_queue_index(3, 2, 1, false, false, &[]), None);
        assert_eq!(resolve_next_queue_index(3, 2, 1, true, false, &[]), Some(0));
        assert_eq!(resolve_next_queue_index(3, 0, -1, true, false, &[]), Some(2));
    }

    #[test]
    fn shuffle_order_visits_all_tracks_once_starting_at_anchor() {
        let order = build_shuffle_order(8, 3);
        assert_eq!(order.len(), 8);
        assert_eq!(order[0], 3);
        let uniq: HashSet<usize> = order.into_iter().collect();
        assert_eq!(uniq.len(), 8);
    }

    #[test]
    fn language_resolution_handles_explicit_codes() {
        assert!(resolve_is_english("en"));
        assert!(resolve_is_english("en-US"));
        assert!(!resolve_is_english("id"));
        assert!(!resolve_is_english("id-ID"));
    }

    #[test]
    fn download_gate_respects_permission_and_visibility() {
        let mut global_ok = mk_track("1", "T", "A", "Al");
        global_ok.scope = "global".into();
        global_ok.download_allowed = true;
        assert!(download_permitted(&global_ok, true));
        assert!(!download_permitted(&global_ok, false));

        let mut global_no = global_ok.clone();
        global_no.download_allowed = false;
        assert!(!download_permitted(&global_no, true));

        let mut vault = global_no.clone();
        vault.scope = "personal".into();
        assert!(download_permitted(&vault, false));
    }

    #[test]
    fn public_vault_credit_is_only_exposed_for_published_vault_tracks() {
        let mut trk = mk_track("1", "T", "A", "Al");
        trk.scope = "global".into();
        trk.visibility = "public_stream".into();
        trk.owner_display = "Efzyn".into();
        assert_eq!(public_vault_credit(&trk, true), "Shared by Efzyn");
        assert_eq!(public_vault_credit(&trk, false), "Dibagikan oleh Efzyn");

        trk.visibility = "private".into();
        assert_eq!(public_vault_credit(&trk, true), "");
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
