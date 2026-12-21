<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import DropdownSelect, { type DropdownOption } from '$lib/components/DropdownSelect.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let rightTab = $state<'queue' | 'lyrics'>('queue');
	let draggingSeek = $state(false);
	let draggingVol = $state(false);
	let actionsOpen = $state(false);
	let actionMenuEl: HTMLDivElement | undefined = $state();
	let actionBtnEl: HTMLButtonElement | undefined = $state();
	let seekSvgEl: SVGSVGElement | undefined = $state();
	let volTrackEl: HTMLDivElement | undefined = $state();
	let lyricsBoxEl: HTMLDivElement | undefined = $state();

	// Smooth 60fps interpolated position for Apple Music word-by-word lyric glow
	let smoothPosMs = $state(0);

	$effect(() => {
		const basePos = app.playback.position_ms;
		const playing = app.playback.playing;
		const wantSmooth = app.nowOpen && rightTab === 'lyrics' && playing && !app.reduceMotion;
		smoothPosMs = basePos;
		if (!wantSmooth) return;

		const anchorPerf = performance.now();
		let rafId = 0;
		const tick = () => {
			smoothPosMs = basePos + (performance.now() - anchorPerf);
			rafId = requestAnimationFrame(tick);
		};
		rafId = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(rafId);
	});

	const lyricSourceOptions: DropdownOption[] = [
		{ value: 'auto', label: 'Auto', subtitle: 'Best synced lyrics match' },
		{ value: 'server', label: 'Server', subtitle: 'Embedded / BANKSAL server' },
		{ value: 'lrclib', label: 'LRCLIB', subtitle: 'Community synced LRC' },
		{ value: 'lyricsplus', label: 'LyricsPlus', subtitle: 'Word/line timed lyrics' },
		{ value: 'betterlyrics', label: 'BetterLyrics', subtitle: 'Synced lyrics database' },
		{ value: 'kugou', label: 'KuGou', subtitle: 'Asian & global catalog' },
		{ value: 'lyricsovh', label: 'Lyrics.ovh', subtitle: 'Plain text fallback' }
	];

	let cur = $derived(app.playback.current_track);
	let curQueueTrack = $derived(
		cur ? app.playback.queue.find((q) => q.id === cur.id) ?? null : null
	);
	let curCached = $derived(curQueueTrack?.cached ?? false);
	let curDlRatio = $derived(cur ? app.downloadingTracks[cur.id] : undefined);
	let curDownloading = $derived(curDlRatio !== undefined);

	let imgSrc = $derived(coverUrl(cur?.cover_hash));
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

	// Auto-scroll active lyric smoothly
	$effect(() => {
		const idx = app.playback.active_lyric_index;
		if (rightTab === 'lyrics' && idx >= 0 && lyricsBoxEl) {
			const el = lyricsBoxEl.querySelector(`[data-lyric="${idx}"]`) as HTMLElement | null;
			el?.scrollIntoView({ behavior: app.reduceMotion ? 'auto' : 'smooth', block: 'center' });
		}
	});

	function computeWordGlow(lineIdx: number, wordIdx: number, totalWords: number) {
		const lines = app.playback.lyrics;
		const line = lines[lineIdx];
		if (!line) return { alpha: 1, glow: false };
		const nextStart = lines[lineIdx + 1]?.time_ms ?? line.time_ms + 4500;
		const lineDur = Math.max(1000, Math.min(9000, nextStart - line.time_ms));
		const effectivePos = smoothPosMs + app.playback.lyric_offset_ms;
		const sweep = Math.max(0, Math.min(1, (effectivePos - line.time_ms) / lineDur));
		const startFrac = wordIdx / Math.max(1, totalWords);
		const endFrac = (wordIdx + 1) / Math.max(1, totalWords);
		const wordProg = Math.max(0, Math.min(1, (sweep - startFrac) / (endFrac - startFrac)));
		const alpha = 0.36 + 0.64 * wordProg;
		return { alpha, glow: wordProg > 0.35 };
	}

	async function handleShare() {
		if (!cur) {
			void invoke('open_web_player');
			return;
		}
		const shareText = `${cur.title} — ${cur.artist}${cur.album ? ` (${cur.album})` : ''} · ${app.serverUrl}`;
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
			if (actionsOpen) actionsOpen = false;
			else if (app.pipelineModalOpen) app.pipelineModalOpen = false;
			else app.nowOpen = false;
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
		if (!actionsOpen) return;
		const target = e.target as Node | null;
		if (actionMenuEl?.contains(target) || actionBtnEl?.contains(target)) return;
		actionsOpen = false;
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
				<button class="back-btn" onclick={() => (app.nowOpen = false)}>
					<span class="tactile-round" style="width: 36px; height: 36px;">
						<Icon name="chevron_left" size={18} />
					</span>
					<span>{t('library_title', app.isEnglish)}</span>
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

				{#if rightTab === 'lyrics'}
					<div class="lyric-tools">
						<button class="chip" onclick={() => invoke('step_lyric_offset', { deltaSteps: -1 })}>
							−0.1s
						</button>
						<button class="chip" onclick={() => invoke('step_lyric_offset', { deltaSteps: 1 })}>
							+0.1s
						</button>
						<span class="offset-val">{(app.playback.lyric_offset_ms / 1000).toFixed(1)}s</span>
						<DropdownSelect
							variant="pill"
							align="right"
							options={lyricSourceOptions}
							value={(app.playback.lyrics_source || 'auto').toLowerCase()}
							displayLabel={app.playback.lyrics_source || (app.isEnglish ? 'Source' : 'Sumber')}
							minMenuWidth={210}
							onchange={(src) => void invoke('switch_lyrics_source', { source: src })}
							ariaLabel="Lyrics source"
						/>
					</div>
				{/if}
				{#if app.playback.sleep_timer_label}
					<span class="pill vault">⏱ {app.playback.sleep_timer_label}</span>
				{/if}
			</div>

			<div class="list-viewport">
				{#if rightTab === 'queue'}
					<div class="queue-list">
						{#each app.playback.queue as trk, idx}
							<TrackRow
								item={trk}
								showCover={true}
								onPlay={() => invoke('play_queue_index', { index: idx })}
								onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
								onCache={() => invoke('toggle_cache', { trackId: trk.id })}
								onInspect={() => app.openTrackInspector(trk.id)}
							/>
						{/each}
					</div>
				{:else}
					<div bind:this={lyricsBoxEl} class="lyrics-list">
						{#if app.playback.lyrics.length > 0}
							{#each app.playback.lyrics as line, idx}
								{@const activeIdx = app.playback.active_lyric_index}
								{@const isAct = idx === activeIdx}
								{@const dist = activeIdx >= 0 ? Math.abs(idx - activeIdx) : 0}
								{@const words = (line.text || '♪').split(/\s+/)}
								<button
									data-lyric={idx}
									class="lyric-line"
									class:active={isAct}
									class:far={!isAct && dist >= 2 && !app.reduceMotion}
									class:past={!isAct && activeIdx >= 0 && idx < activeIdx}
									onclick={() =>
										invoke('seek_ms', {
											ms: Math.max(0, line.time_ms - app.playback.lyric_offset_ms)
										})}
								>
									{#if isAct}
										{#each words as word, wi}
											{@const wg = computeWordGlow(idx, wi, words.length)}
											<span
												class="l-word"
												class:lit={wg.glow}
												style="opacity: {wg.alpha};"
											>
												{word}{wi < words.length - 1 ? ' ' : ''}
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
				class:active={app.playback.repeat_on}
				style="width: 38px; height: 38px;"
				onclick={() => invoke('cycle_repeat')}
				title="Repeat"
				aria-label="Repeat"
			>
				<Icon name="repeat" size={17} />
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

	/* Apple Music Word-by-Word Glow Lyrics */
	.lyrics-list {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 16px 8px 104px 4px;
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
