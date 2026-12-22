import { invoke, isTauriRuntime, listen } from '$lib/api/tauri';
import type {
	AlbumDetailDto,
	AlbumDto,
	AppSettings,
	AudioPipelineDto,
	BootstrapDto,
	CacheInfoDto,
	CollectionsDataDto,
	DownloadQueueItemDto,
	HomeDataDto,
	OfflineDataDto,
	PlaybackStateDto,
	PlaybackTickDto,
	ProfileDataDto,
	SettingsDataDto,
	TrackDto,
	TrackInspectDto,
	UploadProgressDto,
	VaultDataDto,
	VaultQuotaDto
} from '$lib/types/ipc';

export type RouteId = 'home' | 'browse' | 'collections' | 'vault' | 'offline' | 'settings' | 'profile';

const DEFAULT_PIPELINE: AudioPipelineDto = {
	audio_pipeline_text: 'Siap · Menunggu aliran audio',
	bp_reason_text: 'Nonaktif — menggunakan mixer audio OS',
	bit_perfect_active: false,
	app_volume_enabled: false,
	active_output_label: 'Shared · Default Output',
	src_rate: '—',
	src_bit_depth: 0,
	src_hz: 0,
	pcm_rate: '—',
	pcm_kbps: 0,
	resampler: 'Passthrough',
	resampling: false,
	out_format: '—',
	out_rate: '—',
	out_hz: 0,
	out_bit_depth: 0,
	out_channels: '2 ch',
	volume_mode: 'Software Mixer',
	replay_gain: 'Album',
	replay_gain_detail: '',
	eq_status: 'Flat',
	dsp_fx_status: '',
	gapless_ready: false,
	buffer: '64 ms',
	buffer_ms: 64,
	buffer_frames: 0,
	buffer_fill_pct: 0,
	played_frames: 0,
	stream_buffered_ahead_ms: 0,
	stream_from_cache: false,
	uac_hw_volume: false,
	uac_hw_vol_cur_db: 0,
	live_peak_l_db: -96,
	live_peak_r_db: -96,
	live_rms_db: -96,
	live_peak_db: -96,
	live_bass_db: -96,
	api: 'CPAL Shared',
	os_mixer: 'Aktif (PipeWire / Mixer OS)'
};

const DEFAULT_PLAYBACK: PlaybackStateDto = {
	current_track: null,
	track_pos_str: '01.',
	playing: false,
	buffering: false,
	progress: 0,
	position_ms: 0,
	duration_ms: 0,
	time_elapsed: '00:00',
	time_total: '00:00',
	volume: 0.85,
	muted: false,
	shuffle: false,
	repeat_on: false,
	repeat_mode: 'off',
	sleep_timer_label: '',
	queue: [],
	queue_index: null,
	lyrics: [],
	plain_lyrics: '',
	lyrics_source: '',
	active_lyric_index: -1,
	lyric_offset_ms: 0
};

class AppStore {
	ready = $state(false);
	loggedIn = $state(false);
	showAddAccount = $state(false);
	serverUrl = $state('https://api.banksal.my.id');
	activeRoute = $state<RouteId>('home');
	nowOpen = $state(false);

	// Sub-tabs
	settingsTab = $state<'overview' | 'dsp' | 'playback'>('overview');
	profileTab = $state<'overview' | 'edit'>('overview');
	collectionsTab = $state<'playlists' | 'favorites' | 'history'>('playlists');
	libraryTab = $state<'albums' | 'tracks'>('albums');
	browseScope = $state<string>('all');
	browseQuery = $state<string>('');
	browseSort = $state<'default' | 'title' | 'artist' | 'quality'>('default');
	browseHiResOnly = $state<boolean>(false);
	browseSearchSeed = $state('');
	private browseReqSeq = 0;

	// Theme & i18n
	isDark = $state(true);
	isEnglish = $state(false);
	colorScheme = $state('amber');
	uiScalePct = $state(100);
	reduceMotion = $state(false);
	spinDisc = $state(true);
	depthAura = $state(true);
	showInspector = $state(true);
	uiStyle = $state<string>(
		typeof window !== 'undefined'
			? window.localStorage.getItem('banksal.uiStyle') ||
					(window.localStorage.getItem('banksal.neumorphism') === 'false'
						? 'default'
						: 'neumorphism')
			: 'neumorphism'
	);
	get neumorphism(): boolean {
		return this.uiStyle === 'neumorphism';
	}
	sidebarExpanded = $state(
		typeof window !== 'undefined' ? window.localStorage.getItem('banksal.sidebarExpanded') === 'true' : false
	);
	turntableScale = $state(
		typeof window !== 'undefined'
			? Number(window.localStorage.getItem('banksal.turntableScale') || 100) || 100
			: 100
	);
	playerTextScale = $state(
		typeof window !== 'undefined'
			? Number(window.localStorage.getItem('banksal.playerTextScale') || 100) || 100
			: 100
	);

	// Active profile summary (for sidebar & header across all routes)
	activeUsername = $state('');
	activeDisplayName = $state('');
	activeAvatarKey = $state('');
	savedAccounts = $state<import('$lib/types/ipc').AccountDto[]>([]);
	refreshing = $state(false);
	private lastBgSyncAt = 0;

	// Data snapshots
	settings = $state<AppSettings | null>(null);
	playback = $state<PlaybackStateDto>(DEFAULT_PLAYBACK);
	pipeline = $state<AudioPipelineDto>(DEFAULT_PIPELINE);
	vaultQuota = $state<VaultQuotaDto>({
		used_bytes: 0,
		quota_bytes: 0,
		text: '0 / 1 GB · 0%',
		pct: '0%',
		ratio: 0,
		track_count: 0
	});
	cacheInfo = $state<CacheInfoDto>({
		cache_path: '',
		usage_text: '0 berkas · 0.0 MB',
		offline_summary: '0 berkas · 0.0 MB',
		ratio: 0,
		file_count: 0,
		stream_cache_usage: '0 MB'
	});

	homeData = $state<HomeDataDto | null>(null);
	albums = $state<AlbumDto[]>([]);
	libraryTracks = $state<TrackDto[]>([]);
	albumDetail = $state<AlbumDetailDto | null>(null);
	collectionsData = $state<CollectionsDataDto | null>(null);
	vaultData = $state<VaultDataDto | null>(null);
	offlineData = $state<OfflineDataDto | null>(null);
	settingsData = $state<SettingsDataDto | null>(null);
	profileData = $state<ProfileDataDto | null>(null);

	// Modals & notifications
	albumReturnRoute = $state<'home' | 'browse'>('browse');
	playerReturnRoute = $state<RouteId>('home');
	inspectModal = $state<TrackInspectDto | null>(null);
	pipelineModalOpen = $state(false);
	livePipelineOpen = $state(false);
	downloadPopupOpen = $state(false);
	toastText = $state('');
	uploadProgress = $state<UploadProgressDto | null>(null);
	downloadQueue = $state<DownloadQueueItemDto[]>([]);
	downloadingTracks = $state<Record<string, number>>({});
	private toastTimer: ReturnType<typeof setTimeout> | null = null;

	applyDocumentTheme() {
		if (typeof document === 'undefined') return;
		const root = document.documentElement;
		root.dataset.theme = this.isDark ? 'dark' : 'light';
		root.dataset.scheme = this.colorScheme || 'amber';
		root.dataset.reduceMotion = this.reduceMotion ? 'true' : 'false';
		root.dataset.uiStyle = this.uiStyle || 'default';
		root.dataset.neumorphism = this.uiStyle === 'neumorphism' ? 'true' : 'false';
		root.style.setProperty('--ui-scale', String((this.uiScalePct || 100) / 100));
	}

	setUiStyle(style: string) {
		const norm = (style || 'default').trim().toLowerCase();
		this.uiStyle = norm;
		if (typeof window !== 'undefined') {
			window.localStorage.setItem('banksal.uiStyle', norm);
			window.localStorage.setItem('banksal.neumorphism', norm === 'neumorphism' ? 'true' : 'false');
		}
		this.applyDocumentTheme();
	}

	setNeumorphism(enabled: boolean) {
		this.setUiStyle(enabled ? 'neumorphism' : 'default');
	}

	toggleSidebar() {
		this.sidebarExpanded = !this.sidebarExpanded;
		if (typeof window !== 'undefined') {
			window.localStorage.setItem('banksal.sidebarExpanded', this.sidebarExpanded ? 'true' : 'false');
		}
	}

	openNowPlaying() {
		this.playerReturnRoute = this.activeRoute;
		this.nowOpen = true;
	}

	closeNowPlaying() {
		this.nowOpen = false;
		this.activeRoute = this.playerReturnRoute;
	}

	async setColorScheme(scheme: string) {
		this.colorScheme = scheme;
		this.applyDocumentTheme();
		if (isTauriRuntime()) {
			try {
				this.settingsData = await invoke<SettingsDataDto>('update_ui_settings', {
					patch: { color_scheme: scheme }
				});
				this.settings = this.settingsData.settings;
			} catch (err) {
				this.showToast(String(err));
			}
		}
	}

	setTurntableScale(pct: number) {
		const clamped = Math.max(70, Math.min(160, Math.round(pct)));
		this.turntableScale = clamped;
		if (typeof window !== 'undefined') {
			window.localStorage.setItem('banksal.turntableScale', String(clamped));
		}
	}

	setPlayerTextScale(pct: number) {
		const clamped = Math.max(75, Math.min(150, Math.round(pct)));
		this.playerTextScale = clamped;
		if (typeof window !== 'undefined') {
			window.localStorage.setItem('banksal.playerTextScale', String(clamped));
		}
	}

	isCurrentTrack(trackId: string): boolean {
		return !!trackId && this.playback.current_track?.id === trackId;
	}

	isCurrentAlbum(albumName: string, artistName: string): boolean {
		const cur = this.playback.current_track;
		if (!cur || !albumName) return false;
		const sameAlbum = cur.album.trim().toLowerCase() === albumName.trim().toLowerCase();
		if (!sameAlbum) return false;
		if (!artistName) return true;
		return cur.artist.trim().toLowerCase() === artistName.trim().toLowerCase();
	}

	async loadBrowseLibrary() {
		if (!this.loggedIn || !isTauriRuntime()) return;
		const reqId = ++this.browseReqSeq;
		const scope = this.browseScope;
		const query = this.browseQuery;
		const sortMode = this.browseSort;
		const hiResOnly = this.browseHiResOnly;
		try {
			const [al, tr] = await invoke<[AlbumDto[], TrackDto[]]>('load_library', {
				scope,
				query,
				sortMode,
				hiResOnly
			});
			if (reqId !== this.browseReqSeq) return;
			this.albums = al;
			this.libraryTracks = tr;
		} catch (err) {
			if (reqId === this.browseReqSeq) {
				this.showToast(String(err));
			}
		}
	}

	async openArtistInBrowse(artist: string) {
		this.nowOpen = false;
		this.albumDetail = null;
		this.libraryTab = 'tracks';
		this.browseScope = 'all';
		this.browseQuery = artist.trim();
		this.browseSort = 'default';
		this.browseHiResOnly = false;
		this.activeRoute = 'browse';
		await this.loadBrowseLibrary();
	}

	syncProfileMeta(data: ProfileDataDto | null) {
		if (!data) return;
		this.activeUsername = data.user?.username || data.username || this.activeUsername;
		this.activeDisplayName = data.username || data.user?.display || this.activeDisplayName;
		this.activeAvatarKey = data.has_avatar ? data.avatar_cache_key : '';
		if (data.accounts) {
			this.savedAccounts = data.accounts;
		}
	}

	applyBootstrap(boot: BootstrapDto) {
		this.loggedIn = boot.logged_in;
		this.serverUrl = boot.server_url;
		this.activeUsername = boot.active_username || '';
		this.activeDisplayName = boot.active_display_name || boot.active_username || '';
		this.activeAvatarKey = boot.active_avatar_key || '';
		this.savedAccounts = boot.saved_accounts ?? [];
		this.isEnglish = boot.is_english;
		this.isDark = boot.is_dark;
		this.settings = boot.settings;
		this.colorScheme = boot.settings.color_scheme || 'amber';
		if (boot.settings.ui_style) {
			this.setUiStyle(boot.settings.ui_style);
		}
		this.uiScalePct = boot.settings.ui_scale_pct || 100;
		this.reduceMotion = boot.settings.reduce_motion;
		this.spinDisc = boot.settings.spin_disc;
		this.depthAura = boot.settings.depth_aura;
		this.showInspector = boot.settings.browse_queue_inspector;
		this.playback = boot.playback;
		this.pipeline = boot.pipeline;
		this.vaultQuota = boot.vault_quota;
		this.cacheInfo = boot.cache_info;
		this.applyDocumentTheme();
		this.ready = true;
	}

	showToast(msg: string) {
		this.toastText = msg;
		if (this.toastTimer) clearTimeout(this.toastTimer);
		this.toastTimer = setTimeout(() => {
			this.toastText = '';
		}, 4200);
	}

	dismissToast() {
		this.toastText = '';
		if (this.toastTimer) clearTimeout(this.toastTimer);
	}

	async init() {
		this.applyDocumentTheme();
		if (!isTauriRuntime()) {
			this.ready = true;
			return;
		}
		try {
			const boot = await invoke<BootstrapDto>('get_bootstrap');
			this.applyBootstrap(boot);
			try {
				const existingDownloads = await invoke<DownloadQueueItemDto[]>('get_download_queue');
				this.applyDownloadQueue(existingDownloads);
			} catch {
				// Ignore if download queue is unavailable
			}
			if (boot.logged_in) {
				await this.refreshActiveRoute();
			}
		} catch (err) {
			this.ready = true;
			this.showToast(String(err));
		}

		await listen<PlaybackTickDto>('playback:tick', (tick) => {
			if (this.playback.playing !== tick.playing) this.playback.playing = tick.playing;
			if (this.playback.buffering !== tick.buffering) this.playback.buffering = tick.buffering;
			if (this.playback.time_elapsed !== tick.time_elapsed) {
				this.playback.time_elapsed = tick.time_elapsed;
			}
			if (this.playback.time_total !== tick.time_total) {
				this.playback.time_total = tick.time_total;
			}
			if (this.playback.active_lyric_index !== tick.active_lyric_index) {
				this.playback.active_lyric_index = tick.active_lyric_index;
			}
			if (this.playback.sleep_timer_label !== tick.sleep_timer_label) {
				this.playback.sleep_timer_label = tick.sleep_timer_label;
			}
			if (this.pipeline.bit_perfect_active !== tick.bit_perfect_active) {
				this.pipeline.bit_perfect_active = tick.bit_perfect_active;
			}

			// Hanya perbarui progress/posisi 13Hz bila tampilan yang memakainya sedang aktif
			if (this.nowOpen || this.activeRoute === 'home') {
				this.playback.progress = tick.progress;
				this.playback.position_ms = tick.position_ms;
				if (this.playback.duration_ms !== tick.duration_ms) {
					this.playback.duration_ms = tick.duration_ms;
				}
			} else if (Math.abs(this.playback.position_ms - tick.position_ms) >= 900) {
				this.playback.progress = tick.progress;
				this.playback.position_ms = tick.position_ms;
				this.playback.duration_ms = tick.duration_ms;
			}

			// Hindari 100+ mutasi reaktif/detik untuk meter DSP saat tidak membuka Settings / Live Pipeline
			const needsLiveMeters =
				this.livePipelineOpen || (this.activeRoute === 'settings' && !this.nowOpen);
			if (needsLiveMeters) {
				this.pipeline.live_peak_l_db = tick.live_peak_l_db;
				this.pipeline.live_peak_r_db = tick.live_peak_r_db;
				this.pipeline.live_rms_db = tick.live_rms_db;
				this.pipeline.live_peak_db = tick.live_peak_db;
				this.pipeline.live_bass_db = tick.live_bass_db;
				this.pipeline.buffer_fill_pct = tick.buffer_fill_pct;
				this.pipeline.played_frames = tick.played_frames;
				this.pipeline.stream_buffered_ahead_ms = tick.stream_buffered_ahead_ms;
				if (tick.pcm_kbps > 0 && this.pipeline.pcm_kbps !== tick.pcm_kbps) {
					this.pipeline.pcm_kbps = tick.pcm_kbps;
					this.pipeline.pcm_rate = `${tick.pcm_kbps} kbps`;
				}
				if (tick.buffer_ms > 0 && this.pipeline.buffer_ms !== tick.buffer_ms) {
					this.pipeline.buffer_ms = tick.buffer_ms;
				}
			}
		});

		await listen<PlaybackStateDto>('playback:state', (pb) => {
			this.playback = pb;
		});

		await listen<AudioPipelineDto>('pipeline:update', (pipe) => {
			this.pipeline = pipe;
		});

		await listen<string>('status:toast', (msg) => {
			this.showToast(msg);
		});

		await listen<UploadProgressDto>('vault:upload-progress', (prog) => {
			this.uploadProgress = prog;
			if (prog.done) {
				setTimeout(() => {
					if (this.uploadProgress?.file_name === prog.file_name && this.uploadProgress?.done) {
						this.uploadProgress = null;
					}
				}, 2500);
			}
		});

		await listen<DownloadQueueItemDto[]>('offline:download-queue', (jobs) => {
			this.applyDownloadQueue(jobs);
		});

		await listen('data:refreshed', () => {
			void this.refreshActiveRoute();
		});
	}

	async softRefresh(showSpinner = true) {
		if (!this.loggedIn || !isTauriRuntime() || this.refreshing) return;
		this.lastBgSyncAt = Date.now();
		if (showSpinner) this.refreshing = true;
		try {
			await invoke('refresh_account_data');
			await this.refreshActiveRoute();
		} catch (err) {
			if (showSpinner) this.showToast(String(err));
		} finally {
			if (showSpinner) this.refreshing = false;
		}
	}

	async navigate(route: RouteId) {
		this.activeRoute = route;
		this.nowOpen = false;
		this.albumDetail = null;
		await this.refreshActiveRoute();
		if (this.loggedIn && Date.now() - this.lastBgSyncAt > 15_000) {
			void this.softRefresh(false);
		}
	}

	async openAlbumDirect(al: AlbumDto, fromRoute: 'home' | 'browse', fallbackScope = 'all') {
		this.albumReturnRoute = fromRoute;
		this.nowOpen = false;
		this.albumDetail = {
			title: al.album,
			artist: al.artist,
			meta: '',
			scope: al.scope || fallbackScope,
			cover_hash: al.cover_hash,
			tracks: []
		};
		this.activeRoute = 'browse';
		try {
			const detail = await invoke<AlbumDetailDto>('open_album_detail', {
				albumName: al.album,
				artistName: al.artist,
				scope: al.scope || fallbackScope,
				coverHash: al.cover_hash
			});
			if (this.albumDetail?.title === al.album && this.albumDetail?.artist === al.artist) {
				this.albumDetail = detail;
			}
		} catch (err) {
			this.showToast(String(err));
		}
	}

	async closeAlbumDetail() {
		this.albumDetail = null;
		if (this.albumReturnRoute === 'home') {
			this.activeRoute = 'home';
		} else if (this.albums.length === 0 && this.libraryTracks.length === 0) {
			await this.refreshActiveRoute();
		}
	}

	async refreshActiveRoute() {
		if (!this.loggedIn || !isTauriRuntime()) return;
		try {
			switch (this.activeRoute) {
				case 'home':
					this.homeData = await invoke<HomeDataDto>('get_home_data');
					break;
				case 'browse':
					await this.loadBrowseLibrary();
					break;
				case 'collections':
					this.collectionsData = await invoke<CollectionsDataDto>('get_collections_data');
					break;
				case 'vault':
					this.vaultData = await invoke<VaultDataDto>('get_vault_data', {});
					if (this.vaultData) this.vaultQuota = this.vaultData.quota;
					break;
				case 'offline':
					this.offlineData = await invoke<OfflineDataDto>('get_offline_data', {});
					if (this.offlineData) this.cacheInfo = this.offlineData.cache_info;
					break;
				case 'settings':
					this.settingsData = await invoke<SettingsDataDto>('get_settings_data');
					break;
				case 'profile':
					this.profileData = await invoke<ProfileDataDto>('get_profile_data');
					if (this.profileData) {
						this.vaultQuota = this.profileData.vault_quota;
						this.syncProfileMeta(this.profileData);
					}
					break;
			}
		} catch (err) {
			this.showToast(String(err));
		}
	}

	async toggleTheme() {
		const next = this.isDark ? 'light' : 'dark';
		this.isDark = next === 'dark';
		this.applyDocumentTheme();
		if (isTauriRuntime()) {
			this.settingsData = await invoke<SettingsDataDto>('update_ui_settings', {
				patch: { theme: next }
			});
			this.settings = this.settingsData.settings;
		}
	}

	applyDownloadQueue(jobs: DownloadQueueItemDto[]) {
		this.downloadQueue = jobs;
		const map: Record<string, number> = {};
		for (const j of jobs) {
			if (j.status === 'downloading' || j.status === 'queued') {
				map[j.track_id] = j.ratio;
			}
		}
		this.downloadingTracks = map;
		if (jobs.length === 0) {
			this.downloadPopupOpen = false;
		}
	}

	async openTrackInspector(trackId?: string) {
		if (!isTauriRuntime()) return;
		try {
			this.inspectModal = await invoke<TrackInspectDto>('inspect_track', {
				trackId: trackId ?? null
			});
		} catch (err) {
			this.showToast(String(err));
		}
	}
}

export const app = new AppStore();
