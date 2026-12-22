export interface PeqFilter {
	enabled: boolean;
	filter_type: 'peaking' | 'low_shelf' | 'high_shelf';
	freq_hz: number;
	gain_db: number;
	q: number;
}

export interface AppSettings {
	output_device: string;
	direct_dac_device: string;
	exclusive_bit_perfect: boolean;
	bit_perfect_app_volume: boolean;
	bit_perfect_volume_mode: string;
	channel_mode: string;
	gapless_playback: boolean;
	replay_gain_mode: string;
	buffer_ms: number;
	spin_disc: boolean;
	reduce_motion: boolean;
	depth_aura: boolean;
	browse_queue_inspector: boolean;
	theme: 'system' | 'dark' | 'light';
	ui_scale_pct: number;
	main_player_mode: string;
	background_playback: boolean;
	volume: number;
	muted: boolean;
	local_music_folder: string;
	language: string;
	auto_lyrics_enabled: boolean;
	color_scheme: 'amber' | 'emerald' | 'cobalt' | 'rose' | 'monochrome' | string;
	ui_style?: 'default' | 'neumorphism' | string;
	eq_enabled: boolean;
	eq_preset: string;
	eq_preamp_db: number;
	eq_bands: number[];
	eq_mode: 'geq' | 'peq' | string;
	peq_profile_name: string;
	peq_filters: PeqFilter[];
	balance_lr_db: number;
	crossfeed_enabled: boolean;
	crossfeed_level: number;
	remember_track_position: boolean;
	stream_prefetch_secs: number;
	stream_cache_max_mb: number;
	stream_cache_enabled: boolean;
}

export interface UserInfo {
	id: number;
	username: string;
	display: string;
	bio: string;
	email: string;
	avatar_url: string;
	role: string;
	tier: string;
	can_stream: boolean;
	can_download: boolean;
}

export interface DacDeviceInfo {
	hw_id: string;
	name: string;
	subtitle: string;
	rates_label: string;
	is_usb: boolean;
	profile_key: string;
}

export interface AlbumDto {
	index: number;
	album: string;
	artist: string;
	year: number;
	spec: string;
	scope: string;
	track_count: number;
	duration_ms: number;
	cover_hash: string;
}

export interface TrackDto {
	index: number;
	id: string;
	title: string;
	artist: string;
	album: string;
	duration_ms: number;
	duration_str: string;
	spec: string;
	short_spec: string;
	is_hi_res: boolean;
	scope: string;
	visibility: string;
	can_download?: boolean;
	is_stream_only?: boolean;
	favorite: boolean;
	cached: boolean;
	active: boolean;
	credit: string;
	cover_hash: string;
}

export interface LyricWord {
	start_ms: number;
	end_ms: number;
	text: string;
}

export interface LyricLine {
	time_ms: number;
	text: string;
	words?: LyricWord[];
	end_ms?: number | null;
}

export interface PlaylistDto {
	id: string;
	name: string;
	track_count: number;
	count_text: string;
}

export interface AccountDto {
	id: string;
	initials: string;
	username: string;
	server_url: string;
	tier: string;
	subtitle: string;
	active: boolean;
	avatar_cache_key: string;
}

export interface TopArtistDto {
	rank_str: string;
	artist: string;
	stat_str: string;
	plays: number;
	ratio: number;
	is_first: boolean;
}

export interface TopSongDto {
	index: number;
	rank_str: string;
	id: string;
	title: string;
	subtitle: string;
	plays_str: string;
	plays: number;
	is_first: boolean;
	active: boolean;
	cover_hash: string;
}

export interface GroupRowDto {
	kind: 'artist' | 'album' | 'track' | string;
	key: string;
	title: string;
	subtitle: string;
	badge: string;
	badge_kind: string;
	expanded: boolean;
	selected: boolean;
	partial_selected?: boolean;
	active: boolean;
	track_id: string;
	index: number;
	duration_str: string;
	cover_hash: string;
	visibility: string;
}

export interface VaultQuotaDto {
	used_bytes: number;
	quota_bytes: number;
	text: string;
	pct: string;
	ratio: number;
	track_count: number;
}

export interface CacheInfoDto {
	cache_path: string;
	usage_text: string;
	offline_summary: string;
	ratio: number;
	file_count: number;
	stream_cache_usage: string;
}

export interface AudioPipelineDto {
	audio_pipeline_text: string;
	bp_reason_text: string;
	bit_perfect_active: boolean;
	app_volume_enabled: boolean;
	active_output_label: string;
	src_rate: string;
	src_bit_depth: number;
	src_hz: number;
	pcm_rate: string;
	pcm_kbps: number;
	resampler: string;
	resampling: boolean;
	out_format: string;
	out_rate: string;
	out_hz: number;
	out_bit_depth: number;
	out_channels: string;
	volume_mode: string;
	replay_gain: string;
	replay_gain_detail: string;
	eq_status: string;
	dsp_fx_status: string;
	gapless_ready: boolean;
	buffer: string;
	buffer_ms: number;
	buffer_frames: number;
	buffer_fill_pct: number;
	played_frames: number;
	stream_buffered_ahead_ms: number;
	stream_from_cache: boolean;
	uac_hw_volume: boolean;
	uac_hw_vol_cur_db: number;
	live_peak_l_db: number;
	live_peak_r_db: number;
	live_rms_db: number;
	live_peak_db: number;
	live_bass_db: number;
	api: string;
	os_mixer: string;
}

export interface CurrentTrackDto {
	id: string;
	title: string;
	artist: string;
	artist_upper: string;
	album: string;
	album_line: string;
	quality_badge: string;
	short_spec: string;
	is_hi_res: boolean;
	codec: string;
	sample_format: string;
	bitrate: string;
	channels: string;
	size_text: string;
	cover_hash: string;
	favorite: boolean;
}

export interface PlaybackStateDto {
	current_track: CurrentTrackDto | null;
	track_pos_str: string;
	playing: boolean;
	buffering: boolean;
	progress: number;
	position_ms: number;
	duration_ms: number;
	time_elapsed: string;
	time_total: string;
	volume: number;
	muted: boolean;
	shuffle: boolean;
	repeat_on: boolean;
	repeat_mode: 'off' | 'all' | 'one' | string;
	sleep_timer_label: string;
	queue: TrackDto[];
	queue_index: number | null;
	lyrics: LyricLine[];
	plain_lyrics: string;
	lyrics_source: string;
	active_lyric_index: number;
	lyric_offset_ms: number;
}

export interface PlaybackTickDto {
	playing: boolean;
	buffering: boolean;
	progress: number;
	position_ms: number;
	duration_ms: number;
	time_elapsed: string;
	time_total: string;
	active_lyric_index: number;
	bit_perfect_active: boolean;
	sleep_timer_label: string;
	live_peak_l_db: number;
	live_peak_r_db: number;
	live_rms_db: number;
	live_peak_db: number;
	live_bass_db: number;
	buffer_fill_pct: number;
	played_frames: number;
	stream_buffered_ahead_ms: number;
	pcm_kbps: number;
	buffer_ms: number;
}

export interface ListeningStatsDto {
	total_plays: string;
	total_sub: string;
	listen_time: string;
	listen_sub: string;
	hires_pct: string;
	hires_sub: string;
	top_album: string;
	top_album_sub: string;
	history_capped: boolean;
	top_artists: TopArtistDto[];
	top_songs: TopSongDto[];
}

export interface TrackInspectDto {
	id: string;
	title: string;
	artist: string;
	album: string;
	album_artist: string;
	track_disc: string;
	year: string;
	duration: string;
	quality: string;
	codec: string;
	sample: string;
	bitrate: string;
	channels: string;
	size: string;
	source: string;
	lyrics: string;
	isrc: string;
	path: string;
}

export interface HomeDataDto {
	albums: AlbumDto[];
	top_songs: TopSongDto[];
	hi_res_tracks: TrackDto[];
	favorite_count: number;
	offline_count: number;
	vault_count: number;
	local_count: number;
}

export interface AlbumDetailDto {
	title: string;
	artist: string;
	meta: string;
	scope: string;
	cover_hash: string;
	tracks: TrackDto[];
}

export interface CollectionsDataDto {
	playlists: PlaylistDto[];
	selected_playlist_id: string;
	selected_playlist_name: string;
	playlist_tracks: TrackDto[];
	favorite_tracks: TrackDto[];
	history_tracks: TrackDto[];
}

export interface VaultDataDto {
	quota: VaultQuotaDto;
	group_mode: string;
	search: string;
	group_rows: GroupRowDto[];
	selected_ids: string[];
	selected_count: number;
	tier_label: string;
	is_owner: boolean;
}

export interface OfflineDataDto {
	cache_info: CacheInfoDto;
	group_mode: string;
	search: string;
	group_rows: GroupRowDto[];
	local_folder: string;
	local_count: number;
}

export interface ProfileDataDto {
	user: UserInfo | null;
	username: string;
	subtitle: string;
	tier_label: string;
	tier_style: string;
	is_owner: boolean;
	has_avatar: boolean;
	avatar_cache_key: string;
	vault_quota: VaultQuotaDto;
	accounts: AccountDto[];
	stats: ListeningStatsDto;
}

export interface SettingsDataDto {
	settings: AppSettings;
	devices: string[];
	selected_device: string;
	dac_devices: DacDeviceInfo[];
	selected_dac: string;
	cache_info: CacheInfoDto;
	pipeline: AudioPipelineDto;
	eq_preset_label: string;
	peq_filters: PeqFilter[];
	saved_profile_count: number;
}

export interface BootstrapDto {
	logged_in: boolean;
	server_url: string;
	active_account_id: string;
	active_username: string;
	active_display_name: string;
	active_avatar_key: string;
	is_english: boolean;
	is_dark: boolean;
	settings: AppSettings;
	playback: PlaybackStateDto;
	pipeline: AudioPipelineDto;
	vault_quota: VaultQuotaDto;
	cache_info: CacheInfoDto;
	saved_accounts: AccountDto[];
}

export interface UploadProgressDto {
	file_name: string;
	uploaded_bytes: number;
	total_bytes: number;
	ratio: number;
	done: boolean;
	error: string | null;
}

export interface DownloadQueueItemDto {
	track_id: string;
	title: string;
	artist: string;
	cover_hash: string;
	downloaded_bytes: number;
	total_bytes: number;
	ratio: number;
	status: 'queued' | 'downloading' | 'done' | 'failed' | 'cancelled' | string;
	error: string | null;
}
