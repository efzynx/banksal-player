<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import EqualizerBars from '$lib/components/EqualizerBars.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { AlbumDto } from '$lib/types/ipc';

	let home = $derived(app.homeData);
	let cur = $derived(app.playback.current_track);
	let curCover = $derived(coverUrl(cur?.cover_hash, 320));

	function openHomeAlbum(al: AlbumDto) {
		void app.openAlbumDirect(al, 'home', 'all');
	}

	function openPipeline() {
		app.settingsTab = 'playback';
		void app.navigate('settings');
	}
</script>

<div class="page page-enter">
	<div class="header">
		<div>
			<h1>{t('home_title', app.isEnglish)}</h1>
			<p class="subtitle">{t('home_sub', app.isEnglish)}</p>
		</div>

		<div class="head-right">
			<button
				class="tactile-round"
				class:spinning={app.refreshing}
				style="width: 34px; height: 34px;"
				onclick={() => void app.softRefresh(true)}
				title={t('refresh', app.isEnglish)}
				aria-label={t('refresh', app.isEnglish)}
			>
				<Icon name="refresh" size={16} />
			</button>
			<button
				class="pipeline-pill"
				class:bp={app.pipeline.bit_perfect_active}
				onclick={openPipeline}
			>
				<Icon
					name="graphic_eq"
					size={15}
					color={app.pipeline.bit_perfect_active ? 'var(--vault)' : 'var(--soft)'}
				/>
				<span class="pipe-label">
					{app.pipeline.bit_perfect_active ? 'Bit-Perfect · ' : 'Output · '}
					{app.pipeline.active_output_label}
				</span>
				<span class="pipe-tag">Pipeline</span>
			</button>
		</div>
	</div>

	<!-- Top row: Continue Listening + 2x2 Quick Access -->
	<div class="top-grid">
		<div class="continue surface-card" class:vault={app.pipeline.bit_perfect_active} class:accent={!app.pipeline.bit_perfect_active}>
			<button class="continue-art" onclick={() => app.openNowPlaying()}>
				{#if curCover}
					<img src={curCover} alt={cur?.title ?? ''} />
				{:else}
					<Icon name="album" size={34} color="var(--accent)" />
				{/if}
			</button>

			<div class="continue-meta">
				<div class="eyebrow" class:bp={app.pipeline.bit_perfect_active}>
					{t('continue_listening', app.isEnglish)}
				</div>
				<div class="cur-title">{cur?.title || t('select_track', app.isEnglish)}</div>
				<div class="cur-sub">
					{cur
						? `${cur.artist} · ${cur.quality_badge}`
						: t('queue_ready', app.isEnglish)}
				</div>
				<div class="prog-row">
					<div class="prog-track">
						<div
							class="prog-fill"
							style="width: {Math.max(0, Math.min(100, app.playback.progress * 100))}%;"
						></div>
					</div>
					<span class="prog-time">{app.playback.time_elapsed} / {app.playback.time_total}</span>
				</div>
			</div>

			<div class="continue-actions">
				<button
					class="tactile-round subtle"
					class:active={cur?.favorite}
					style="width: 34px; height: 34px;"
					onclick={() => cur && invoke('toggle_favorite', { trackId: cur.id })}
					aria-label="Favorite"
				>
					<Icon name={cur?.favorite ? 'favorite' : 'favorite_border'} size={16} />
				</button>
				<button
					class="tactile-round subtle"
					style="width: 34px; height: 34px;"
					onclick={() => invoke('prev_track')}
					aria-label="Previous"
				>
					<Icon name="skip_previous" size={18} />
				</button>
				<button
					class="tactile-round primary"
					style="width: 48px; height: 48px;"
					onclick={() => invoke('toggle_play')}
					aria-label="Play or Pause"
				>
					<Icon
						name={app.playback.playing ? 'pause' : 'play'}
						size={22}
						color="var(--on-primary)"
					/>
				</button>
				<button
					class="tactile-round subtle"
					style="width: 34px; height: 34px;"
					onclick={() => invoke('next_track')}
					aria-label="Next"
				>
					<Icon name="skip_next" size={18} />
				</button>
			</div>
		</div>

		<div class="quick-grid">
			<button
				class="quick-tile surface-card"
				onclick={() => {
					app.collectionsTab = 'favorites';
					void app.navigate('collections');
				}}
			>
				<span class="q-icon accent"><Icon name="favorite" size={16} color="var(--accent)" /></span>
				<span class="q-meta">
					<strong>{t('favorites', app.isEnglish)}</strong>
					<small>{home?.favorite_count ?? 0} {t('tracks', app.isEnglish)}</small>
				</span>
			</button>

			<button class="quick-tile surface-card" onclick={() => app.navigate('offline')}>
				<span class="q-icon vault"><Icon name="offline_pin" size={16} color="var(--vault)" /></span>
				<span class="q-meta">
					<strong>Offline</strong>
					<small>{home?.offline_count ?? 0} {t('tracks', app.isEnglish)}</small>
				</span>
			</button>

			<button class="quick-tile surface-card" onclick={() => app.navigate('vault')}>
				<span class="q-icon vault"><Icon name="cloud" size={16} color="var(--vault)" /></span>
				<span class="q-meta">
					<strong>{t('personal_vault', app.isEnglish)}</strong>
					<small>{home?.vault_count ?? 0} {t('tracks', app.isEnglish)}</small>
				</span>
			</button>

			<button class="quick-tile surface-card" onclick={() => app.navigate('offline')}>
				<span class="q-icon accent"><Icon name="folder_open" size={16} color="var(--accent)" /></span>
				<span class="q-meta">
					<strong>{t('local_music', app.isEnglish)}</strong>
					<small>{home?.local_count ?? 0} {t('tracks', app.isEnglish)}</small>
				</span>
			</button>
		</div>
	</div>

	<!-- Recently Added Albums -->
	<div class="section-head">
		<div class="section-title">
			<h2>{t('recently_added', app.isEnglish)}</h2>
			<span class="pill">{home?.albums.length ?? 0} {t('albums', app.isEnglish)}</span>
		</div>
		<button
			class="btn-secondary"
			onclick={() => {
				app.libraryTab = 'albums';
				void app.navigate('browse');
			}}
		>
			{t('see_all', app.isEnglish)}
		</button>
	</div>

	{#if home && home.albums.length > 0}
		<div class="album-shelf">
			{#each home.albums as al}
				{@const src = coverUrl(al.cover_hash, 320)}
				{@const playingAlbum = app.isCurrentAlbum(al.album, al.artist)}
				<button class="shelf-card" class:playing={playingAlbum} onclick={() => openHomeAlbum(al)}>
					<div class="shelf-cover">
						{#if src}
							<img src={src} alt={al.album} loading="lazy" decoding="async" />
						{:else}
							<Icon
								name="album"
								size={38}
								color={al.scope === 'personal' ? 'var(--vault)' : 'var(--accent)'}
							/>
						{/if}
						{#if playingAlbum}
							<span class="now-badge">
								<EqualizerBars playing={app.playback.playing} size={13} color="var(--on-primary)" />
							</span>
						{/if}
					</div>
					<div class="shelf-title">{al.album}</div>
					<div class="shelf-artist">{al.artist}</div>
				</button>
			{/each}
		</div>
	{:else}
		<p class="empty">{t('no_albums', app.isEnglish)}</p>
	{/if}

	<!-- Bottom Row: Frequently Played + Hi-Res Lossless Picks -->
	<div class="bottom-grid">
		<div class="surface-card panel">
			<div class="panel-head">
				<div class="section-title">
					<h2>{t('frequently_played', app.isEnglish)}</h2>
					<span class="muted">{t('real_listening_data', app.isEnglish)}</span>
				</div>
				<button
					class="tactile-round primary"
					style="width: 32px; height: 32px;"
					onclick={() => invoke('play_track_in_list', { kind: 'top-songs', index: 0 })}
					aria-label="Play top songs"
				>
					<Icon name="play" size={15} color="var(--on-primary)" />
				</button>
			</div>

			{#if home && home.top_songs.length > 0}
				<div class="top-list">
					{#each home.top_songs as song}
						{@const src = coverUrl(song.cover_hash, 128)}
						{@const isCur = song.active || app.isCurrentTrack(song.id)}
						<button
							class="top-row"
							class:active={isCur}
							onclick={() => invoke('play_track_in_list', { kind: 'top-songs', index: song.index })}
						>
							<div class="mini-art">
								{#if src}
									<img src={src} alt={song.title} loading="lazy" decoding="async" />
								{:else}
									<Icon name="album" size={16} color="var(--accent)" />
								{/if}
								{#if isCur}
									<span class="mini-eq-overlay">
										<EqualizerBars playing={app.playback.playing} size={13} color="#fff" />
									</span>
								{/if}
							</div>
							<div class="mini-meta">
								<div class="mini-title">{song.title}</div>
								<div class="mini-sub">{song.subtitle}</div>
							</div>
							<span class="plays">{song.plays_str}</span>
						</button>
					{/each}
				</div>
			{:else}
				<p class="empty">{t('no_history', app.isEnglish)}</p>
			{/if}
		</div>

		<div class="surface-card panel">
			<div class="panel-head">
				<div class="section-title">
					<Icon name="graphic_eq" size={18} color="var(--vault)" />
					<h2>{t('hires_picks', app.isEnglish)}</h2>
				</div>
				<span class="pill vault">{t('true_hires', app.isEnglish)}</span>
			</div>

			{#if home && home.hi_res_tracks.length > 0}
				<div class="hires-grid">
					{#each home.hi_res_tracks as trk, idx}
						{@const src = coverUrl(trk.cover_hash, 128)}
						{@const isCur = trk.active || app.isCurrentTrack(trk.id)}
						<button
							class="hires-card"
							class:active={isCur}
							onclick={() => invoke('play_track_in_list', { kind: 'home-hires', index: idx })}
						>
							<div class="hires-art">
								{#if src}
									<img src={src} alt={trk.title} loading="lazy" decoding="async" />
								{:else}
									<Icon name="graphic_eq" size={17} color="var(--vault)" />
								{/if}
								{#if isCur}
									<span class="mini-eq-overlay">
										<EqualizerBars playing={app.playback.playing} size={14} color="#fff" />
									</span>
								{/if}
							</div>
							<div class="mini-meta">
								<div class="mini-title">{trk.title}</div>
								<div class="mini-sub">{trk.artist}</div>
								<div class="hires-spec">{trk.short_spec} · {trk.duration_str}</div>
							</div>
						</button>
					{/each}
				</div>
			{:else}
				<p class="empty">{t('no_hires', app.isEnglish)}</p>
			{/if}
		</div>
	</div>
</div>

<style>
	.page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 24px 36px 112px;
		display: flex;
		flex-direction: column;
		gap: 18px;
	}
	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
	}
	.head-right {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.head-right .spinning :global(svg) {
		animation: spinSlow 0.85s linear infinite;
		color: var(--accent);
	}
	h1 {
		font-size: 32px;
		font-weight: 500;
		letter-spacing: -0.02em;
	}
	.subtitle {
		font-size: 12px;
		color: var(--soft);
		margin-top: 2px;
	}
	.pipeline-pill {
		height: 36px;
		padding: 0 14px;
		border-radius: 14px;
		background: var(--base);
		border: 1px solid var(--border);
		display: inline-flex;
		align-items: center;
		gap: 8px;
		font-size: 11.5px;
		font-weight: 600;
		transition: all 140ms var(--ease-out);
	}
	.pipeline-pill:hover {
		background: var(--high);
	}
	.pipeline-pill.bp {
		background: var(--vault-soft);
		border-color: var(--vault-border);
	}
	.pipe-label {
		color: var(--ink);
	}
	.pipeline-pill.bp .pipe-label {
		color: var(--vault);
	}
	.pipe-tag {
		color: var(--vault);
		font-weight: 700;
		font-size: 10.5px;
	}
	.top-grid {
		display: grid;
		grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
		gap: 20px;
	}
	.continue {
		height: 128px;
		padding: 0 18px;
		display: flex;
		align-items: center;
		gap: 16px;
	}
	.continue-art {
		width: 84px;
		height: 84px;
		border-radius: 18px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		transition: transform 180ms var(--ease-out);
	}
	.continue-art:hover {
		transform: scale(1.03);
	}
	.continue-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.continue-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}
	.eyebrow {
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.06em;
		color: var(--accent);
	}
	.eyebrow.bp {
		color: var(--vault);
	}
	.cur-title {
		font-size: 20px;
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.cur-sub {
		font-size: 12px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.prog-row {
		display: flex;
		align-items: center;
		gap: 10px;
		margin-top: 4px;
	}
	.prog-track {
		flex: 1;
		height: 5px;
		border-radius: 999px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		overflow: hidden;
	}
	.prog-fill {
		height: 100%;
		background: var(--accent);
		border-radius: 999px;
		transition: width 150ms linear;
	}
	.prog-time {
		font-size: 10.5px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}
	.continue-actions {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-shrink: 0;
	}
	.quick-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px 12px;
	}
	.quick-tile {
		height: 59px;
		padding: 0 14px;
		border-radius: 16px;
		display: flex;
		align-items: center;
		gap: 11px;
		text-align: left;
		transition: transform 140ms var(--ease-out), background 140ms;
	}
	.quick-tile:hover {
		background: var(--high);
		transform: translateY(-1px);
	}
	.q-icon {
		width: 34px;
		height: 34px;
		border-radius: 11px;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.q-icon.accent {
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
	}
	.q-icon.vault {
		background: var(--vault-soft);
		border: 1px solid var(--vault-border);
	}
	.q-meta {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}
	.q-meta strong {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--ink);
	}
	.q-meta small {
		font-size: 11px;
		color: var(--soft);
	}
	.section-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.section-title {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	h2 {
		font-size: 20px;
		font-weight: 500;
	}
	.muted {
		font-size: 11.5px;
		color: var(--soft);
	}
	.album-shelf {
		display: grid;
		grid-template-columns: repeat(7, minmax(0, 1fr));
		gap: 14px;
		padding: 4px 2px 10px;
	}
	@media (max-width: 1320px) {
		.album-shelf {
			grid-template-columns: repeat(5, minmax(0, 1fr));
		}
	}
	.shelf-card {
		display: flex;
		flex-direction: column;
		text-align: left;
		gap: 7px;
		padding: 9px 9px 11px;
		border-radius: 20px;
		background: transparent;
		border: 1px solid transparent;
		min-width: 0;
		transition:
			transform 200ms var(--ease-out),
			background 180ms var(--ease-out),
			border-color 180ms var(--ease-out),
			box-shadow 200ms var(--ease-out);
	}
	.shelf-card:hover {
		transform: translateY(-2px);
	}
	.shelf-cover {
		position: relative;
		aspect-ratio: 1;
		width: 100%;
		border-radius: 14px;
		background: linear-gradient(135deg, var(--lowest) 0%, var(--base) 100%);
		border: 1px solid var(--border-soft);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		transition: transform 200ms var(--ease-out), border-color 180ms;
	}
	.shelf-card.playing .shelf-cover {
		border-color: var(--accent-border);
		box-shadow: 0 0 0 2px var(--accent-soft), var(--shadow-card);
	}
	.shelf-card.playing .shelf-title {
		color: var(--accent);
	}
	.now-badge {
		position: absolute;
		right: 8px;
		bottom: 8px;
		width: 28px;
		height: 28px;
		border-radius: 999px;
		background: linear-gradient(135deg, var(--accent) 0%, var(--primary) 100%);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.45);
	}
	.mini-art,
	.hires-art {
		position: relative;
	}
	.mini-eq-overlay {
		position: absolute;
		inset: 0;
		background: rgba(12, 12, 14, 0.56);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.hires-card.active {
		border-color: var(--accent-border);
		background: var(--base);
	}
	.hires-card.active .mini-title {
		color: var(--accent);
	}
	.shelf-card:hover .shelf-cover {
		border-color: var(--accent-border);
	}
	.shelf-cover img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.shelf-title {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.shelf-card:hover .shelf-title {
		color: var(--accent);
	}
	.shelf-artist {
		font-size: 11px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.bottom-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 20px;
	}
	.panel {
		padding: 18px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.panel-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.top-list {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.top-row {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 6px 8px;
		border-radius: 12px;
		border: 1px solid transparent;
		text-align: left;
		transition: background 140ms;
	}
	.top-row:hover,
	.top-row.active {
		background: var(--low);
	}
	.top-row.active {
		border-color: var(--accent-border);
	}
	.mini-art,
	.hires-art {
		width: 36px;
		height: 36px;
		border-radius: 9px;
		background: var(--base);
		border: 1px solid var(--border);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.hires-art {
		width: 40px;
		height: 40px;
		border-radius: 10px;
	}
	.mini-art img,
	.hires-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.mini-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 1px;
	}
	.mini-title {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.mini-sub {
		font-size: 11px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.plays {
		font-size: 11.5px;
		font-weight: 700;
		color: var(--accent);
	}
	.hires-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px;
	}
	.hires-card {
		height: 72px;
		padding: 0 12px;
		border-radius: 14px;
		background: var(--low);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		gap: 10px;
		text-align: left;
		transition: border-color 140ms, background 140ms;
	}
	.hires-card:hover {
		background: var(--base);
		border-color: var(--vault-border);
	}
	.hires-spec {
		font-size: 10px;
		font-weight: 700;
		color: var(--vault);
	}
	.empty {
		font-size: 12.5px;
		color: var(--soft);
	}
</style>
