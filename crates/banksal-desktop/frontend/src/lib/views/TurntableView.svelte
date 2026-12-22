<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import EqualizerBars from '$lib/components/EqualizerBars.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app, type RouteId } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let rightTab = $state<'queue' | 'lyrics'>('queue');
	let draggingSeek = $state(false);
	let draggingVol = $state(false);
	let actionsOpen = $state(false);
	let lyricMenuOpen = $state(false);
	let savePlOpen = $state(false);
	let savePlName = $state('');
	let dragFromIdx = $state<number | null>(null);
	let dragOverIdx = $state<number | null>(null);
	let actionMenuEl: HTMLDivElement | undefined = $state();
	let actionBtnEl: HTMLButtonElement | undefined = $state();
	let lyricMenuEl: HTMLDivElement | undefined = $state();
	let lyricBtnEl: HTMLButtonElement | undefined = $state();
	let seekSvgEl: SVGSVGElement | undefined = $state();
	let volTrackEl: HTMLDivElement | undefined = $state();
	let lyricsBoxEl: HTMLDivElement | undefined = $state();
	let queueBoxEl: HTMLDivElement | undefined = $state();

	const ROUTE_LABEL_KEYS: Record<RouteId, string> = {
		home: 'nav_home',
		browse: 'library_title',
		collections: 'nav_collections',
		vault: 'nav_vault',
		offline: 'nav_offline',
		settings: 'nav_settings',
		profile: 'nav_profile'
	};

	let backLabel = $derived(t(ROUTE_LABEL_KEYS[app.playerReturnRoute] ?? 'nav_home', app.isEnglish));

	// Smooth monotonic 60fps playhead for glitch-free word-by-word lyric glow
	let smoothPosMs = $state(app.playback.position_ms);
	let lastAnchorTrackId = app.playback.current_track?.id ?? '';
	let wasLyricsActive = false;

	$effect(() => {
		const basePos = app.playback.position_ms;
		const playing = app.playback.playing;
		const trackId = app.playback.current_track?.id ?? '';
		const lyricsActive = app.nowOpen && rightTab === 'lyrics';
		const wantSmooth = lyricsActive && playing && !app.reduceMotion;

		// Snap immediately when entering lyrics view, changing track, seeking (>450ms), or paused
		if (
			!wasLyricsActive && lyricsActive ||
			trackId !== lastAnchorTrackId ||
			Math.abs(basePos - smoothPosMs) > 450 ||
			!playing
		) {
			smoothPosMs = basePos;
			lastAnchorTrackId = trackId;
		} else if (basePos > smoothPosMs) {
			smoothPosMs = smoothPosMs + (basePos - smoothPosMs) * 0.5;
		}
		wasLyricsActive = lyricsActive;

		if (!wantSmooth) return;

		const startSmooth = smoothPosMs;
		const anchorPerf = performance.now();
		let rafId = 0;
		const tick = () => {
			smoothPosMs = startSmooth + (performance.now() - anchorPerf);
			rafId = requestAnimationFrame(tick);
		};
		rafId = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(rafId);
	});

	const lyricSourceOptions: { value: string; label: string; subtitle: string }[] = [
		{ value: 'auto', label: 'Auto', subtitle: 'Word-sync priority' },
		{ value: 'betterlyrics', label: 'BetterLyrics', subtitle: 'Apple Music TTML' },
		{ value: 'lyricsplus', label: 'LyricsPlus', subtitle: 'Syllable-synced' },
		{ value: 'server', label: 'Server', subtitle: 'Embedded / server' },
		{ value: 'lrclib', label: 'LRCLIB', subtitle: 'Line-synced LRC' },
		{ value: 'kugou', label: 'KuGou', subtitle: 'Asian & global' },
		{ value: 'lyricsovh', label: 'Lyrics.ovh', subtitle: 'Plain fallback' }
	];

	function handleQueueDrop(toIdx: number) {
		if (dragFromIdx !== null && dragFromIdx !== toIdx) {
			void invoke('queue_move', { from: dragFromIdx, to: toIdx });
		}
		dragFromIdx = null;
		dragOverIdx = null;
	}

	async function handleSaveQueuePlaylist() {
		if (!savePlName.trim()) return;
		try {
			await invoke('save_queue_playlist', { name: savePlName });
			savePlName = '';
			savePlOpen = false;
		} catch (err) {
			app.showToast(String(err));
		}
	}

	function resetLyricOffset() {
		const steps = Math.round(-app.playback.lyric_offset_ms / 100);
		if (steps !== 0) {
			void invoke('step_lyric_offset', { deltaSteps: steps });
		}
	}

	let cur = $derived(app.playback.current_track);
	let curQueueTrack = $derived(
		cur ? app.playback.queue.find((q) => q.id === cur.id) ?? null : null
	);
	let curCached = $derived(curQueueTrack?.cached ?? false);
	let curDlRatio = $derived(cur ? app.downloadingTracks[cur.id] : undefined);
	let curDownloading = $derived(curDlRatio !== undefined);

	let imgSrc = $derived(coverUrl(cur?.cover_hash, 640));
	let bpFixed = $derived(app.pipeline.bit_perfect_active && !app.pipeline.app_volume_enabled);
	let effVol = $derived(bpFixed ? 1 : app.playback.muted ? 0 : app.playback.volume);

	// Radial seek arc math (degrees -78..+78 on circle radius 328 centered at 340,340)
	let seekAngleDeg = $derived(-78 + 156 * Math.max(0.002, Math.min(0.998, app.playback.progress)));
	let seekAngleRad = $derived((seekAngleDeg * Math.PI) / 180);
	let knobX = $derived(340 + 328 * Math.cos(seekAngleRad));
	let knobY = $derived(340 + 328 * Math.sin(seekAngleRad));
	let arcStartX = 340 + 328 * Math.cos((-78 * Math.PI) / 180);
	let arcStartY = 340 + 328 * Math.sin((-78 * Math.PI) / 180);
	let arcEndX = 340 + 328 * Math.cos((78 * Math.PI) / 180);
	let arcEndY = 340 + 328 * Math.sin((78 * Math.PI) / 180);

	// Auto-scroll active lyric smoothly; when starting (idx < 0), keep line 0 ready at bottom-center
	$effect(() => {
		const idx = app.playback.active_lyric_index;
		const trackId = app.playback.current_track?.id;
		void trackId;
		if (rightTab !== 'lyrics' || !lyricsBoxEl) return;
		if (idx >= 0) {
			const el = lyricsBoxEl.querySelector(`[data-lyric="${idx}"]`) as HTMLElement | null;
			el?.scrollIntoView({ behavior: app.reduceMotion ? 'auto' : 'smooth', block: 'center' });
		} else {
			// Line 0 sits ready at lower reading area thanks to generous top padding
			lyricsBoxEl.parentElement?.scrollTo({ top: 0, behavior: 'auto' });
		}
	});

	// Auto-center active playing track in Main Player Queue tab
	$effect(() => {
		const qIdx = app.playback.queue_index;
		const curId = app.playback.current_track?.id;
		void qIdx;
		void curId;
		if (!app.nowOpen || rightTab !== 'queue' || !queueBoxEl) return;
		requestAnimationFrame(() => {
			const activeEl = queueBoxEl?.querySelector('[data-queue-active="true"]') as HTMLElement | null;
			activeEl?.scrollIntoView({
				behavior: app.reduceMotion ? 'auto' : 'smooth',
				block: 'center'
			});
		});
	});

	function computeRealWordGlow(startMs: number, endMs: number) {
		const latencyComp = Math.min(app.pipeline.buffer_ms || 64, 120) / 2;
		const effectivePos = smoothPosMs - latencyComp + app.playback.lyric_offset_ms;
		const span = Math.max(80, endMs - startMs);
		const prog = Math.max(0, Math.min(1, (effectivePos - startMs) / span));
		const alpha = 0.36 + 0.64 * prog;
		return { alpha, glow: prog > 0.25 };
	}

	async function handleShare() {
		if (!cur) {
			void invoke('open_web_player');
			return;
		}
		const shareText = `${cur.title} — ${cur.artist}${cur.album ? ` (${cur.album})` : ''} · https://banksal.my.id`;
		try {
			await navigator.clipboard.writeText(shareText);
			app.showToast(
				app.isEnglish
					? `Copied share info for "${cur.title}"`
					: `Info berbagi "${cur.title}" disalin ke clipboard`
			);
		} catch {
			void invoke('open_web_player');
		}
	}

	function handleGoToAlbum() {
		actionsOpen = false;
		if (!cur || !cur.album) return;
		void app.openAlbumDirect(
			{
				index: 0,
				album: cur.album,
				artist: cur.artist,
				year: 0,
				spec: cur.short_spec,
				scope: curQueueTrack?.scope || 'all',
				track_count: 0,
				duration_ms: 0,
				cover_hash: cur.cover_hash
			},
			'browse',
			'all'
		);
	}

	function handleGoToArtist() {
		actionsOpen = false;
		if (!cur?.artist) return;
		void app.openArtistInBrowse(cur.artist);
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!app.nowOpen) return;
		if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
		if (e.key === 'Escape') {
			if (lyricMenuOpen) lyricMenuOpen = false;
			else if (actionsOpen) actionsOpen = false;
			else if (app.livePipelineOpen) app.livePipelineOpen = false;
			else if (app.pipelineModalOpen) app.pipelineModalOpen = false;
			else app.closeNowPlaying();
		} else if (e.key === ' ') {
			e.preventDefault();
			void invoke('toggle_play');
		} else if (e.key === 'ArrowLeft') {
			void invoke('prev_track');
		} else if (e.key === 'ArrowRight') {
			void invoke('next_track');
		}
	}

	function handleWindowPointerDown(e: PointerEvent) {
		const target = e.target as Node | null;
		if (actionsOpen && !actionMenuEl?.contains(target) && !actionBtnEl?.contains(target)) {
			actionsOpen = false;
		}
		if (lyricMenuOpen && !lyricMenuEl?.contains(target) && !lyricBtnEl?.contains(target)) {
			lyricMenuOpen = false;
		}
	}

	function updateSeekFromPointer(clientY: number) {
		if (!seekSvgEl) return;
		const rect = seekSvgEl.getBoundingClientRect();
		const ratio = Math.max(0, Math.min(1, (clientY - rect.top) / rect.height));
		void invoke('seek_ratio', { ratio });
	}

	function updateVolFromPointer(clientY: number) {
		if (bpFixed || !volTrackEl) return;
		const rect = volTrackEl.getBoundingClientRect();
		const v = Math.max(0, Math.min(1, 1 - (clientY - rect.top) / rect.height));
		void invoke('set_volume', { volume: v });
	}
</script>

<svelte:window
	onkeydown={handleKeydown}
	onpointerdown={handleWindowPointerDown}
	onpointermove={(e) => {
		if (draggingSeek) updateSeekFromPointer(e.clientY);
		if (draggingVol) updateVolFromPointer(e.clientY);
	}}
	onpointerup={() => {
		draggingSeek = false;
		draggingVol = false;
	}}
/>

<div
	class="turntable-overlay"
	style="--tt-scale: {app.turntableScale / 100}; --tt-text-scale: {app.playerTextScale / 100};"
>
	{#if app.depthAura}
		<div class="ambient-aura"></div>
	{/if}

	<div class="stage">
		<!-- Left Half-Bleed Turntable Platter -->
		<div class="left-stage">
			<div class="platter-wrap">
				<div class="platter">
					<div
						class="vinyl"
						class:spinning={app.spinDisc && !app.reduceMotion}
						class:paused={!app.playback.playing}
					>
						<div class="groove g1"></div>
						<div class="groove g2"></div>
						<div class="groove g3"></div>
						<div class="groove g4"></div>
						<div class="label-art">
							{#if imgSrc}
								<img src={imgSrc} alt={cur?.title ?? ''} />
							{:else}
								<Icon name="album" size={44} color="var(--accent)" />
							{/if}
						</div>
						<div class="spindle"><span></span></div>
					</div>
				</div>

				<!-- Interactive Radial Seek Arc -->
				<svg
					bind:this={seekSvgEl}
					class="seek-arc"
					viewBox="0 0 680 680"
					onpointerdown={(e) => {
						draggingSeek = true;
						updateSeekFromPointer(e.clientY);
					}}
				>
					<path
						d="M {arcStartX} {arcStartY} A 328 328 0 0 1 {arcEndX} {arcEndY}"
						fill="none"
						stroke="var(--border-solid)"
						stroke-width="3.5"
						stroke-linecap="round"
					/>
					<path
						d="M {arcStartX} {arcStartY} A 328 328 0 0 1 {knobX} {knobY}"
						fill="none"
						stroke="var(--accent)"
						stroke-width="4.5"
						stroke-linecap="round"
					/>
					<circle
						cx={knobX}
						cy={knobY}
						r="7.5"
						fill="var(--surface)"
						stroke="var(--ink)"
						stroke-width="2.5"
					/>
				</svg>

				<!-- Metallic Tonearm -->
				<div class="tonearm" class:playing={app.playback.playing}>
					<svg viewBox="0 0 96 280">
						<path
							d="M 28 28 L 38 184 L 64 242"
							fill="none"
							stroke="var(--arm-metal)"
							stroke-width="5"
							stroke-linecap="round"
							stroke-linejoin="round"
						/>
						<circle
							cx="28"
							cy="28"
							r="20"
							fill="var(--base)"
							stroke="var(--border-solid)"
							stroke-width="2"
						/>
						<circle cx="28" cy="28" r="7" fill="var(--soft)" />
						<rect
							x="52"
							y="222"
							width="18"
							height="34"
							rx="5"
							fill="var(--arm-dark)"
							stroke="var(--arm-metal)"
							stroke-width="1.2"
							transform="rotate(-24 61 239)"
						/>
					</svg>
				</div>
			</div>

			<!-- Vertical Hairline Volume Rail -->
			<div class="vol-rail">
				<div
					bind:this={volTrackEl}
					class="vol-track"
					onpointerdown={(e) => {
						draggingVol = true;
						updateVolFromPointer(e.clientY);
					}}
				>
					<div class="vol-bg"></div>
					<div
						class="vol-fill"
						class:bp={bpFixed}
						style="height: {effVol * 100}%;"
					></div>
					<div
						class="vol-thumb"
						class:bp={bpFixed}
						style="bottom: calc({effVol * 100}% - 10px);"
					></div>
				</div>
				<button
					class="tactile-round"
					style="width: 34px; height: 34px;"
					onclick={() => !bpFixed && invoke('toggle_mute')}
					aria-label="Mute"
				>
					<Icon
						name={app.playback.muted ? 'volume_off' : 'volume_up'}
						size={16}
						color={bpFixed ? 'var(--vault)' : 'currentColor'}
					/>
				</button>
			</div>
		</div>

		<!-- Right Column: Headline, Queue / Lyrics -->
		<div class="right-stage">
			<div class="stage-topbar">
				<button class="back-btn" onclick={() => app.closeNowPlaying()}>
					<span class="tactile-round" style="width: 36px; height: 36px;">
						<Icon name="chevron_left" size={18} />
					</span>
					<span>{backLabel}</span>
				</button>

				<div class="topbar-right">
					<button
						class="btn-secondary"
						class:active={app.pipelineModalOpen}
						onclick={() => (app.pipelineModalOpen = true)}
					>
						<Icon name="volume_up" size={15} />
						{app.pipeline.active_output_label}
					</button>
					<button
						class="tactile-round"
						style="width: 36px; height: 36px;"
						onclick={handleShare}
						title={app.isEnglish ? 'Share track' : 'Bagikan lagu'}
						aria-label="Share track"
					>
						<Icon name="share" size={16} />
					</button>
					<button
						class="tactile-round"
						style="width: 36px; height: 36px;"
						onclick={() => app.openTrackInspector()}
						title={t('track_inspector', app.isEnglish)}
						aria-label="Inspect track"
					>
						<Icon name="info" size={17} />
					</button>
					<button
						class="tactile-round"
						style="width: 36px; height: 36px;"
						onclick={() => app.toggleTheme()}
						aria-label="Toggle theme"
					>
						<Icon name={app.isDark ? 'light_mode' : 'dark_mode'} size={17} />
					</button>
				</div>
			</div>

			<div class="artist-block">
				<h1 class="artist-headline">{cur?.artist_upper || 'BANKSAL'}</h1>
				<div class="spec-row">
					{#if cur?.album_line}
						<span class="spec-line">{cur.album_line}</span>
					{/if}
					<button
						class="pill"
						class:vault={app.pipeline.bit_perfect_active}
						class:accent={!app.pipeline.bit_perfect_active && cur?.is_hi_res}
						onclick={() => (app.pipelineModalOpen = true)}
					>
						{cur?.quality_badge ?? 'Lossless'}
					</button>
				</div>
			</div>

			<div class="tabs-bar">
				<button
					class="tab"
					class:active={rightTab === 'queue'}
					onclick={() => (rightTab = 'queue')}
				>
					{t('queue_upper', app.isEnglish)} ({app.playback.queue.length})
				</button>
				<button
					class="tab"
					class:active={rightTab === 'lyrics'}
					onclick={() => (rightTab = 'lyrics')}
				>
					{t('lyrics', app.isEnglish)}
				</button>

				{#if rightTab === 'queue' && app.playback.queue.length > 0}
					<div class="tab-tools">
						<button
							class="chip"
							class:active={savePlOpen}
							onclick={() => (savePlOpen = !savePlOpen)}
							title={app.isEnglish ? 'Save queue as playlist' : 'Simpan antrean jadi playlist'}
						>
							<Icon name="add" size={13} />
							{t('save', app.isEnglish)}
						</button>
						<button
							class="chip"
							onclick={() => invoke('queue_clear_upcoming')}
							title={app.isEnglish ? 'Clear upcoming queue' : 'Bersihkan antrean berikutnya'}
						>
							<Icon name="delete" size={13} />
							{app.isEnglish ? 'Clear' : 'Bersihkan'}
						</button>
					</div>
				{:else if rightTab === 'lyrics'}
					<div class="tab-tools lyric-pop-wrap">
						<button
							bind:this={lyricBtnEl}
							class="chip"
							class:active={lyricMenuOpen || app.playback.lyric_offset_ms !== 0}
							onclick={() => (lyricMenuOpen = !lyricMenuOpen)}
							title={app.isEnglish ? 'Lyrics source & timing' : 'Sumber & timing lirik'}
						>
							<Icon name="tune" size={13} />
							<span>
								{app.playback.lyrics_source || 'Auto'}
								{#if app.playback.lyric_offset_ms !== 0}
									· {app.playback.lyric_offset_ms > 0 ? '+' : ''}{(
										app.playback.lyric_offset_ms / 1000
									).toFixed(1)}s
								{/if}
							</span>
						</button>

						{#if lyricMenuOpen}
							<div bind:this={lyricMenuEl} class="lyric-popover surface-card">
								<div class="lp-sec">
									<span class="lp-k">
										{app.isEnglish ? 'TIMING OFFSET' : 'PENYESUAIAN TIMING'}
									</span>
									<div class="lp-offset-row">
										<button
											class="chip"
											onclick={() => invoke('step_lyric_offset', { deltaSteps: -5 })}
										>
											−0.5s
										</button>
										<button
											class="chip"
											onclick={() => invoke('step_lyric_offset', { deltaSteps: -1 })}
										>
											−0.1s
										</button>
										<button
											class="lp-offset-val"
											onclick={resetLyricOffset}
											title={app.isEnglish ? 'Reset to 0.0s' : 'Reset ke 0.0s'}
										>
											{app.playback.lyric_offset_ms > 0 ? '+' : ''}{(
												app.playback.lyric_offset_ms / 1000
											).toFixed(1)}s
										</button>
										<button
											class="chip"
											onclick={() => invoke('step_lyric_offset', { deltaSteps: 1 })}
										>
											+0.1s
										</button>
										<button
											class="chip"
											onclick={() => invoke('step_lyric_offset', { deltaSteps: 5 })}
										>
											+0.5s
										</button>
									</div>
								</div>

								<div class="lp-sep"></div>

								<div class="lp-sec">
									<span class="lp-k">
										{app.isEnglish ? 'LYRICS SOURCE' : 'SUMBER LIRIK'}
									</span>
									<div class="lp-src-list">
										{#each lyricSourceOptions as opt}
											{@const isCurSrc =
												(app.playback.lyrics_source || 'auto').toLowerCase() === opt.value}
											<button
												class="lp-src-row"
												class:active={isCurSrc}
												onclick={() => {
													lyricMenuOpen = false;
													void invoke('switch_lyrics_source', { source: opt.value });
												}}
											>
												<span class="lp-src-name">{opt.label}</span>
												<small class="lp-src-sub">{opt.subtitle}</small>
											</button>
										{/each}
									</div>
								</div>
							</div>
						{/if}
					</div>
				{/if}
				{#if app.playback.sleep_timer_label}
					<span class="pill vault">⏱ {app.playback.sleep_timer_label}</span>
				{/if}
			</div>

			{#if rightTab === 'queue' && savePlOpen}
				<div class="save-pl-bar">
					<div class="input-box" style="height: 34px; flex: 1;">
						<input
							type="text"
							bind:value={savePlName}
							placeholder={t('save_queue_ph', app.isEnglish)}
							onkeydown={(e) => e.key === 'Enter' && handleSaveQueuePlaylist()}
						/>
					</div>
					<button class="btn-primary" style="height: 34px;" onclick={handleSaveQueuePlaylist}>
						{t('save', app.isEnglish)}
					</button>
					<button
						class="tactile-round subtle"
						style="width: 30px; height: 30px;"
						onclick={() => (savePlOpen = false)}
						aria-label="Close"
					>
						<Icon name="close" size={14} />
					</button>
				</div>
			{/if}

			<div class="list-viewport">
				{#if rightTab === 'queue'}
					<div bind:this={queueBoxEl} class="queue-list">
						{#if app.playback.queue.length === 0}
							<p class="empty">{t('queue_empty', app.isEnglish)}</p>
						{:else}
							{#each app.playback.queue as trk, idx}
								{@const qCover = coverUrl(trk.cover_hash, 128)}
								<div
									data-queue-active={trk.active ? 'true' : undefined}
									class="mp-q-row"
									class:active={trk.active}
									class:drag-over={dragOverIdx === idx && dragFromIdx !== idx}
									draggable={!trk.active}
									ondragstart={() => (dragFromIdx = idx)}
									ondragover={(e) => {
										e.preventDefault();
										dragOverIdx = idx;
									}}
									ondragleave={() => {
										if (dragOverIdx === idx) dragOverIdx = null;
									}}
									ondrop={(e) => {
										e.preventDefault();
										handleQueueDrop(idx);
									}}
									ondragend={() => {
										dragFromIdx = null;
										dragOverIdx = null;
									}}
									role="button"
									tabindex="0"
									onclick={() => invoke('play_queue_index', { index: idx })}
									onkeydown={(e) => e.key === 'Enter' && invoke('play_queue_index', { index: idx })}
								>
									<span class="mp-q-num">
										{#if trk.active}
											<EqualizerBars playing={app.playback.playing} size={14} />
										{:else}
											{idx + 1}.
										{/if}
									</span>
									<div class="mp-q-art">
										{#if qCover}
											<img src={qCover} alt={trk.title} loading="lazy" />
										{:else}
											<Icon name="album" size={16} color="var(--accent)" />
										{/if}
									</div>
									<div class="mp-q-meta">
										<div class="mp-q-title">{trk.title}</div>
										<div class="mp-q-sub">
											{trk.artist}{trk.short_spec ? ` · ${trk.short_spec}` : ''}
										</div>
									</div>
									<span class="mp-q-dur">{trk.duration_str}</span>
									{#if !trk.active}
										<div class="mp-q-actions">
											<button
												class="tactile-round subtle"
												style="width: 26px; height: 26px;"
												disabled={idx === 0}
												onclick={(e) => {
													e.stopPropagation();
													if (idx > 0) void invoke('queue_move', { from: idx, to: idx - 1 });
												}}
												title={app.isEnglish ? 'Move up' : 'Naikkan'}
												aria-label="Move up"
											>
												<Icon name="expand_less" size={16} />
											</button>
											<button
												class="tactile-round subtle"
												style="width: 26px; height: 26px;"
												disabled={idx + 1 >= app.playback.queue.length}
												onclick={(e) => {
													e.stopPropagation();
													if (idx + 1 < app.playback.queue.length) {
														void invoke('queue_move', { from: idx, to: idx + 1 });
													}
												}}
												title={app.isEnglish ? 'Move down' : 'Turunkan'}
												aria-label="Move down"
											>
												<Icon name="expand_more" size={16} />
											</button>
											<button
												class="tactile-round subtle"
												style="width: 26px; height: 26px;"
												onclick={(e) => {
													e.stopPropagation();
													void invoke('queue_remove', { index: idx });
												}}
												title={app.isEnglish ? 'Remove from queue' : 'Hapus dari antrean'}
												aria-label="Remove from queue"
											>
												<Icon name="close" size={14} />
											</button>
										</div>
									{/if}
								</div>
							{/each}
						{/if}
					</div>
				{:else}
					<div bind:this={lyricsBoxEl} class="lyrics-list">
						{#if app.playback.lyrics.length > 0}
							{#each app.playback.lyrics as line, idx}
								{@const activeIdx = app.playback.active_lyric_index}
								{@const isAct = idx === activeIdx}
								{@const dist = activeIdx >= 0 ? Math.abs(idx - activeIdx) : 0}
								{@const timedWords = line.words && line.words.length > 0 ? line.words : null}
								<button
									data-lyric={idx}
									class="lyric-line"
									class:active={isAct}
									class:line-glow={isAct && !timedWords}
									class:far={!isAct && dist >= 2 && !app.reduceMotion}
									class:past={!isAct && activeIdx >= 0 && idx < activeIdx}
									onclick={() =>
										invoke('seek_ms', {
											ms: Math.max(0, line.time_ms - app.playback.lyric_offset_ms)
										})}
								>
									{#if isAct && timedWords}
										{#each timedWords as tw, wi}
											{@const wg = computeRealWordGlow(tw.start_ms, tw.end_ms)}
											<span
												class="l-word"
												class:lit={wg.glow}
												style="opacity: {wg.alpha};"
											>
												{tw.text}{wi < timedWords.length - 1 ? ' ' : ''}
											</span>
										{/each}
									{:else}
										{line.text || '♪'}
									{/if}
								</button>
							{/each}
						{:else if app.playback.plain_lyrics}
							<pre class="plain-lyrics">{app.playback.plain_lyrics}</pre>
						{:else}
							<p class="empty">{t('no_lyrics', app.isEnglish)}</p>
						{/if}
					</div>
				{/if}
			</div>
		</div>
	</div>

	<!-- Bottom 82px Transport Deck -->
	<footer class="deck">
		<div class="deck-left">
			<span class="pos">{app.playback.track_pos_str}</span>
			<div class="deck-art">
				{#if imgSrc}
					<img src={imgSrc} alt={cur?.title ?? ''} />
				{:else}
					<Icon name="album" size={20} color="var(--accent)" />
				{/if}
			</div>
			<div class="deck-meta">
				<div class="deck-title">{cur?.title || t('select_track', app.isEnglish)}</div>
				<div class="deck-artist">{cur?.artist || 'BANKSAL'}</div>
			</div>
		</div>

		<div class="deck-center">
			<button
				class="tactile-round"
				class:active={cur?.favorite}
				style="width: 38px; height: 38px;"
				onclick={() => cur && invoke('toggle_favorite', { trackId: cur.id })}
				title={t('favorites', app.isEnglish)}
				aria-label="Favorite"
			>
				<Icon name={cur?.favorite ? 'favorite' : 'favorite_border'} size={17} />
			</button>
			<button
				class="tactile-round"
				class:active={app.playback.shuffle}
				style="width: 38px; height: 38px;"
				onclick={() => invoke('toggle_shuffle')}
				title={t('shuffle', app.isEnglish)}
				aria-label="Shuffle"
			>
				<Icon name="shuffle" size={17} />
			</button>
			<button
				class="tactile-round"
				style="width: 42px; height: 42px;"
				onclick={() => invoke('prev_track')}
				aria-label="Previous"
			>
				<Icon name="skip_previous" size={20} />
			</button>
			<button
				class="tactile-round primary"
				style="width: 54px; height: 54px;"
				onclick={() => invoke('toggle_play')}
				aria-label="Play or Pause"
			>
				{#if app.playback.buffering}
					<svg class="btn-spinner" viewBox="0 0 24 24" width="24" height="24" aria-hidden="true">
						<circle
							cx="12"
							cy="12"
							r="8.5"
							fill="none"
							stroke="var(--on-primary)"
							stroke-width="2.6"
							stroke-linecap="round"
							stroke-dasharray="36 24"
						/>
					</svg>
				{:else}
					<Icon
						name={app.playback.playing ? 'pause' : 'play'}
						size={24}
						color="var(--on-primary)"
					/>
				{/if}
			</button>
			<button
				class="tactile-round"
				style="width: 42px; height: 42px;"
				onclick={() => invoke('next_track')}
				aria-label="Next"
			>
				<Icon name="skip_next" size={20} />
			</button>
			<button
				class="tactile-round"
				class:active={app.playback.repeat_mode !== 'off' && (app.playback.repeat_mode === 'all' || app.playback.repeat_mode === 'one' || app.playback.repeat_on)}
				style="width: 38px; height: 38px;"
				onclick={() => invoke('cycle_repeat')}
				title={app.playback.repeat_mode === 'one'
					? app.isEnglish
						? 'Repeat One (loop current track)'
						: 'Ulangi 1 lagu terus-menerus'
					: app.playback.repeat_mode === 'all' || app.playback.repeat_on
						? app.isEnglish
							? 'Repeat All (loop queue)'
							: 'Ulangi semua antrean'
						: app.isEnglish
							? 'Repeat Off'
							: 'Ulangi: Mati'}
				aria-label="Repeat"
			>
				<Icon name={app.playback.repeat_mode === 'one' ? 'repeat_one' : 'repeat'} size={17} />
			</button>

			<div class="action-wrap">
				<button
					bind:this={actionBtnEl}
					class="tactile-round"
					class:active={actionsOpen}
					style="width: 38px; height: 38px;"
					onclick={() => (actionsOpen = !actionsOpen)}
					title={app.isEnglish ? 'Track actions' : 'Aksi lagu'}
					aria-label="Track actions"
				>
					<Icon name="more_horiz" size={18} />
				</button>

				{#if actionsOpen}
					<div bind:this={actionMenuEl} class="action-menu surface-card" role="menu">
						{#if cur}
							<button
								class="act-item"
								role="menuitem"
								onclick={() => {
									actionsOpen = false;
									void invoke('toggle_cache', { trackId: cur.id });
								}}
							>
								<Icon
									name={curCached ? 'offline_pin' : 'download'}
									size={15}
									color={curCached || curDownloading ? 'var(--vault)' : 'currentColor'}
								/>
								<span>
									{#if curDownloading}
										{app.isEnglish ? 'Cancel download' : 'Batalkan unduhan'} ({Math.round((curDlRatio ?? 0) * 100)}%)
									{:else if curCached}
										{app.isEnglish ? 'Remove offline copy' : 'Hapus dari offline'}
									{:else}
										{app.isEnglish ? 'Download for offline' : 'Unduh untuk offline'}
									{/if}
								</span>
							</button>

							<button
								class="act-item"
								role="menuitem"
								onclick={() => {
									actionsOpen = false;
									void app.openTrackInspector(cur.id);
								}}
							>
								<Icon name="info" size={15} />
								<span>{app.isEnglish ? 'Song info & metadata' : 'Info & metadata lagu'}</span>
							</button>

							{#if cur.album}
								<button class="act-item" role="menuitem" onclick={handleGoToAlbum}>
									<Icon name="album" size={15} />
									<span>{app.isEnglish ? 'Go to album' : 'Buka album'}</span>
								</button>
							{/if}

							{#if cur.artist}
								<button class="act-item" role="menuitem" onclick={handleGoToArtist}>
									<Icon name="person" size={15} />
									<span>{app.isEnglish ? 'Go to artist' : 'Lihat artis'}</span>
								</button>
							{/if}

							<div class="act-sep"></div>
						{/if}

						<button
							class="act-item"
							role="menuitem"
							onclick={() => {
								actionsOpen = false;
								app.pipelineModalOpen = true;
							}}
						>
							<Icon name="graphic_eq" size={15} color="var(--vault)" />
							<span>{app.isEnglish ? 'Audio pipeline & DAC' : 'Audio pipeline & DAC'}</span>
						</button>

						<button
							class="act-item"
							role="menuitem"
							onclick={() => {
								actionsOpen = false;
								void handleShare();
							}}
						>
							<Icon name="share" size={15} />
							<span>{app.isEnglish ? 'Share track' : 'Bagikan lagu'}</span>
						</button>

						<button
							class="act-item"
							role="menuitem"
							onclick={() => {
								actionsOpen = false;
								void invoke('open_web_player');
							}}
						>
							<Icon name="public" size={15} />
							<span>{app.isEnglish ? 'Open web console' : 'Buka web konsol'}</span>
						</button>
					</div>
				{/if}
			</div>
		</div>

		<div class="deck-right">
			<span class="elapsed">{app.playback.time_elapsed}</span>
			<span class="total">/ {app.playback.time_total}</span>
		</div>
	</footer>
</div>

<style>
	.turntable-overlay {
		--stage-h: calc(100vh - 120px);
		--platter-size: clamp(
			280px,
			min(
				calc(min(620px, var(--stage-h) * 0.78, 42vw) * var(--tt-scale, 1)),
				calc(var(--stage-h) - 48px),
				54vw
			),
			860px
		);
		position: fixed;
		inset: 38px 0 0 0;
		background: var(--canvas);
		z-index: 60;
		display: flex;
		flex-direction: column;
		animation: pageFadeIn 240ms var(--ease-out);
	}
	.ambient-aura {
		position: absolute;
		top: 0;
		left: 0;
		width: 48%;
		bottom: 82px;
		background: radial-gradient(circle at 18% 50%, var(--accent-soft) 0%, transparent 70%);
		pointer-events: none;
	}
	.stage {
		flex: 1;
		min-height: 0;
		display: flex;
		position: relative;
	}
	.left-stage {
		width: min(calc(var(--platter-size) * 0.56 + clamp(68px, 6.5vw, 112px)), 48vw);
		flex-shrink: 0;
		position: relative;
		display: flex;
		align-items: center;
		overflow: hidden;
		transition: width 220ms var(--ease-out);
	}
	.platter-wrap {
		position: relative;
		width: var(--platter-size);
		height: var(--platter-size);
		margin-left: calc(var(--platter-size) * -0.44);
		flex-shrink: 0;
		transition: width 220ms var(--ease-out), height 220ms var(--ease-out), margin-left 220ms var(--ease-out);
	}
	.platter {
		width: 100%;
		height: 100%;
		border-radius: 50%;
		background: var(--low);
		border: 1px solid var(--border);
		padding: 20px;
		box-shadow: var(--shadow-float);
	}
	.vinyl {
		width: 100%;
		height: 100%;
		border-radius: 50%;
		background: var(--vinyl-disc);
		border: 1px solid var(--vinyl-rim);
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.vinyl.spinning {
		animation: spinSlow 16s linear infinite;
		animation-play-state: running;
	}
	.vinyl.spinning.paused,
	.vinyl.paused {
		animation-play-state: paused;
	}
	.groove {
		position: absolute;
		border-radius: 50%;
		border: 1px solid var(--vinyl-groove);
		pointer-events: none;
	}
	.g1 {
		inset: 8%;
	}
	.g2 {
		inset: 16%;
	}
	.g3 {
		inset: 24%;
	}
	.g4 {
		inset: 31%;
	}
	.label-art {
		width: 34%;
		height: 34%;
		border-radius: 50%;
		background: var(--base);
		border: 2px solid var(--border-solid);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.label-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.spindle {
		position: absolute;
		width: 28px;
		height: 28px;
		border-radius: 50%;
		background: var(--surface);
		border: 2px solid var(--border-solid);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.spindle span {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--canvas);
	}
	.seek-arc {
		position: absolute;
		inset: -16px;
		width: calc(100% + 32px);
		height: calc(100% + 32px);
		cursor: pointer;
	}
	.tonearm {
		position: absolute;
		top: calc(var(--platter-size) * -0.02);
		left: 55%;
		width: calc(var(--platter-size) * 0.145);
		height: calc(var(--platter-size) * 0.425);
		transform-origin: 29% 10%;
		transform: rotate(-13deg);
		transition: transform 520ms var(--ease-out), width 220ms var(--ease-out), height 220ms var(--ease-out);
		pointer-events: none;
	}
	.tonearm svg {
		width: 100%;
		height: 100%;
		display: block;
	}
	.tonearm.playing {
		transform: rotate(4deg);
	}
	.vol-rail {
		margin-left: clamp(14px, 2.5vw, 38px);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 12px;
		z-index: 2;
		flex-shrink: 0;
	}
	.vol-track {
		width: 26px;
		height: clamp(130px, calc(var(--stage-h) * 0.32), 230px);
		position: relative;
		cursor: pointer;
		display: flex;
		justify-content: center;
	}
	.vol-bg {
		width: 3px;
		height: 100%;
		border-radius: 999px;
		background: var(--border-solid);
	}
	.vol-fill {
		position: absolute;
		bottom: 0;
		width: 3px;
		border-radius: 999px;
		background: var(--accent);
	}
	.vol-fill.bp,
	.vol-thumb.bp {
		background: var(--vault);
	}
	.vol-thumb {
		position: absolute;
		width: 8px;
		height: 20px;
		border-radius: 4px;
		background: var(--accent);
	}
	.right-stage {
		flex: 1;
		min-width: 0;
		padding: 26px 46px 18px 28px;
		display: flex;
		flex-direction: column;
		gap: 18px;
	}
	.stage-topbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.back-btn {
		display: inline-flex;
		align-items: center;
		gap: 10px;
		font-size: 13px;
		font-weight: 600;
		color: var(--soft);
	}
	.back-btn:hover {
		color: var(--ink);
	}
	.topbar-right {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.artist-headline {
		font-size: clamp(
			26px,
			min(calc(4.1vw * var(--tt-text-scale, 1)), calc(6.8vh * var(--tt-text-scale, 1))),
			calc(68px * var(--tt-text-scale, 1))
		);
		font-weight: 800;
		line-height: 1.04;
		letter-spacing: -0.025em;
		color: var(--ink);
		overflow-wrap: anywhere;
	}
	.spec-row {
		display: flex;
		align-items: center;
		gap: 10px;
		margin-top: 8px;
		flex-wrap: wrap;
	}
	.spec-line {
		font-size: clamp(11px, calc(12px * var(--tt-text-scale, 1)), min(16.5px, 2.1vh));
		font-weight: 600;
		color: var(--soft);
		letter-spacing: 0.04em;
	}
	.tabs-bar {
		display: flex;
		align-items: center;
		gap: 22px;
		flex-wrap: wrap;
	}
	.tab {
		font-size: clamp(11px, calc(12px * var(--tt-text-scale, 1)), min(16px, 2vh));
		font-weight: 700;
		letter-spacing: 0.04em;
		color: var(--soft);
		padding-bottom: 6px;
		border-bottom: 2px solid transparent;
		transition: color 140ms, border-color 140ms;
	}
	.tab.active {
		color: var(--accent);
		border-bottom-color: var(--accent);
	}
	.lyric-tools {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.offset-val {
		font-size: 11px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}
	.list-viewport {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
	}
	.queue-list {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.queue-list :global(.title) {
		font-size: clamp(12px, min(calc(13.5px * var(--tt-text-scale, 1)), 2.1vh), 18px);
	}
	.queue-list :global(.sub) {
		font-size: clamp(10.5px, min(calc(11.5px * var(--tt-text-scale, 1)), 1.8vh), 15px);
	}

	/* Apple Music Word-by-Word Glow Lyrics — starts ready near bottom so line 0 rises naturally */
	.lyrics-list {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 36vh 8px 40vh 4px;
		width: 100%;
	}
	.lyric-line {
		width: 100%;
		text-align: left;
		padding: 8px 6px;
		border-radius: 12px;
		font-size: clamp(16px, min(calc(20px * var(--tt-text-scale, 1)), 2.9vh), 28px);
		line-height: 1.38;
		font-weight: 700;
		color: var(--ink);
		opacity: 0.4;
		white-space: normal;
		overflow-wrap: break-word;
		transition: opacity 280ms var(--ease-out), filter 280ms var(--ease-out), font-size 220ms var(--ease-out);
	}
	.lyric-line.past {
		opacity: 0.28;
	}
	.lyric-line.far {
		opacity: 0.24;
		filter: blur(0.9px);
	}
	.lyric-line:hover {
		opacity: 0.85;
		filter: none;
	}
	.lyric-line.active {
		opacity: 1;
		filter: none;
		font-size: clamp(20px, min(calc(25px * var(--tt-text-scale, 1)), 3.6vh), 34px);
		font-weight: 800;
	}
	.l-word {
		display: inline;
		color: var(--ink);
		transition: text-shadow 140ms ease-out;
	}
	.l-word.lit {
		text-shadow:
			0 0 18px color-mix(in srgb, var(--accent) 55%, transparent),
			0 0 8px color-mix(in srgb, var(--ink) 32%, transparent);
	}
	.lyric-line.line-glow {
		color: var(--ink);
		text-shadow:
			0 0 16px color-mix(in srgb, var(--accent) 36%, transparent),
			0 0 6px color-mix(in srgb, var(--ink) 22%, transparent);
	}
	.tab-tools {
		margin-left: auto;
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.lyric-pop-wrap {
		position: relative;
	}
	.lyric-popover {
		position: absolute;
		top: calc(100% + 8px);
		right: 0;
		width: 292px;
		padding: 12px;
		border-radius: 16px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		z-index: 80;
	}
	.lp-sec {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}
	.lp-k {
		font-family: var(--font-mono);
		font-size: 9.5px;
		font-weight: 700;
		letter-spacing: 0.08em;
		color: var(--placeholder);
	}
	.lp-offset-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 5px;
	}
	.lp-offset-row .chip {
		height: 28px;
		padding: 0 8px;
		font-size: 11px;
		font-family: var(--font-mono);
	}
	.lp-offset-val {
		min-width: 48px;
		height: 28px;
		padding: 0 6px;
		border-radius: 8px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		color: var(--accent);
		font-family: var(--font-mono);
		font-size: 11.5px;
		font-weight: 700;
		text-align: center;
	}
	.lp-sep {
		height: 1px;
		background: var(--border);
	}
	.lp-src-list {
		display: flex;
		flex-direction: column;
		gap: 3px;
		max-height: 210px;
		overflow-y: auto;
	}
	.lp-src-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		padding: 7px 9px;
		border-radius: 10px;
		border: 1px solid transparent;
		background: var(--low);
		text-align: left;
		transition: background 120ms, border-color 120ms;
	}
	.lp-src-row:hover {
		background: var(--high);
	}
	.lp-src-row.active {
		background: var(--lowest);
		border-color: var(--accent-border);
	}
	.lp-src-name {
		font-size: 12px;
		font-weight: 700;
		color: var(--ink);
	}
	.lp-src-row.active .lp-src-name {
		color: var(--accent);
	}
	.lp-src-sub {
		font-size: 10.5px;
		color: var(--soft);
	}
	.save-pl-bar {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 4px 0 6px;
	}
	.mp-q-row {
		padding: 8px 10px;
		border-radius: 13px;
		border: 1px solid transparent;
		display: flex;
		align-items: center;
		gap: 10px;
		cursor: pointer;
		transition: background 130ms, border-color 130ms;
	}
	.mp-q-row:hover {
		background: var(--low);
	}
	.mp-q-row.active {
		background: var(--base);
		border-color: var(--accent-border);
	}
	.mp-q-row.drag-over {
		border-top-color: var(--accent);
		background: var(--high);
	}
	.mp-q-num {
		width: 24px;
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.mp-q-art {
		width: 40px;
		height: 40px;
		border-radius: 9px;
		background: var(--high);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.mp-q-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.mp-q-meta {
		flex: 1;
		min-width: 0;
	}
	.mp-q-title {
		font-size: 13px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.mp-q-row.active .mp-q-title {
		color: var(--accent);
	}
	.mp-q-sub {
		font-size: 11px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.mp-q-dur {
		font-size: 11px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
		flex-shrink: 0;
	}
	.mp-q-actions {
		display: flex;
		align-items: center;
		gap: 2px;
		opacity: 0.72;
		transition: opacity 130ms;
	}
	.mp-q-row:hover .mp-q-actions {
		opacity: 1;
	}
	.plain-lyrics {
		white-space: pre-wrap;
		word-break: break-word;
		font-family: inherit;
		font-size: clamp(14px, min(calc(16px * var(--tt-text-scale, 1)), 2.4vh), 22px);
		line-height: 1.75;
		color: var(--soft);
	}

	.deck {
		height: 82px;
		flex-shrink: 0;
		background: var(--surface);
		border-top: 1px solid var(--border);
		padding: 0 32px;
		display: grid;
		grid-template-columns: 1fr auto 1fr;
		align-items: center;
		gap: 16px;
		position: relative;
		z-index: 5;
	}
	.deck-left {
		display: flex;
		align-items: center;
		gap: 12px;
		min-width: 0;
	}
	.pos {
		font-size: 12px;
		color: var(--soft);
		font-weight: 600;
	}
	.deck-art {
		width: 44px;
		height: 44px;
		border-radius: 10px;
		background: var(--base);
		border: 1px solid var(--border);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.deck-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.deck-meta {
		min-width: 0;
	}
	.deck-title {
		font-size: clamp(12px, min(calc(13.5px * var(--tt-text-scale, 1)), 2.1vh), 18px);
		font-weight: 700;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.deck-artist {
		font-size: clamp(10.5px, min(calc(11.5px * var(--tt-text-scale, 1)), 1.8vh), 15px);
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.deck-center {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	.btn-spinner {
		animation: spinSlow 0.85s linear infinite;
		display: block;
	}

	.action-wrap {
		position: relative;
	}
	.action-menu {
		position: absolute;
		right: 0;
		bottom: calc(100% + 12px);
		width: 236px;
		padding: 6px;
		border-radius: 15px;
		background: var(--glass-strong);
		backdrop-filter: blur(22px);
		-webkit-backdrop-filter: blur(22px);
		border: 1px solid var(--border-solid);
		display: flex;
		flex-direction: column;
		gap: 2px;
		z-index: 90;
		animation: menuUp 140ms var(--ease-out) both;
	}
	.act-item {
		width: 100%;
		padding: 9px 11px;
		border-radius: 10px;
		display: flex;
		align-items: center;
		gap: 10px;
		text-align: left;
		font-size: 12.5px;
		font-weight: 600;
		color: var(--ink);
		transition: background 120ms, color 120ms;
	}
	.act-item:hover {
		background: var(--high);
		color: var(--accent);
	}
	.act-sep {
		height: 1px;
		background: var(--border);
		margin: 4px 6px;
	}

	.deck-right {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 6px;
		font-size: clamp(12px, min(calc(14px * var(--tt-text-scale, 1)), 2.2vh), 18px);
		font-variant-numeric: tabular-nums;
	}
	.elapsed {
		color: var(--accent);
		font-weight: 700;
	}
	.total {
		color: var(--soft);
	}
	.empty {
		color: var(--soft);
		font-size: 13.5px;
	}

	@keyframes menuUp {
		from {
			opacity: 0;
			transform: translateY(6px) scale(0.97);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}
</style>
