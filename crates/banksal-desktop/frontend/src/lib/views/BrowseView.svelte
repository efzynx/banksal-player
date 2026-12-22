<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import EqualizerBars from '$lib/components/EqualizerBars.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import PaginationBar from '$lib/components/PaginationBar.svelte';
	import DropdownSelect, { type DropdownOption } from '$lib/components/DropdownSelect.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { AlbumDto, TrackDto } from '$lib/types/ipc';

	const ALBUMS_PAGE_SIZE = 24;
	const TRACKS_PAGE_SIZE = 30;
	let albumsPage = $state(1);
	let tracksPage = $state(1);
	let pagedAlbums = $derived(
		app.albums.slice((albumsPage - 1) * ALBUMS_PAGE_SIZE, albumsPage * ALBUMS_PAGE_SIZE)
	);
	let pagedLibraryTracks = $derived(
		app.libraryTracks.slice((tracksPage - 1) * TRACKS_PAGE_SIZE, tracksPage * TRACKS_PAGE_SIZE)
	);
	let searchTimer: ReturnType<typeof setTimeout> | null = null;

	$effect(() => {
		const maxA = Math.max(1, Math.ceil(app.albums.length / ALBUMS_PAGE_SIZE));
		if (albumsPage > maxA) albumsPage = 1;
	});

	$effect(() => {
		const maxP = Math.max(1, Math.ceil(app.libraryTracks.length / TRACKS_PAGE_SIZE));
		if (tracksPage > maxP) tracksPage = 1;
	});

	$effect(() => {
		if (app.browseSearchSeed) {
			app.browseQuery = app.browseSearchSeed;
			app.browseSearchSeed = '';
			void app.loadBrowseLibrary();
		}
	});

	let sortOptions = $derived<DropdownOption[]>([
		{ value: 'default', label: 'Default' },
		{ value: 'title', label: app.isEnglish ? 'Title (A–Z)' : 'Judul (A–Z)' },
		{ value: 'artist', label: app.isEnglish ? 'Artist (A–Z)' : 'Artis (A–Z)' },
		{ value: 'quality', label: app.isEnglish ? 'Audio Quality (Hi-Res first)' : 'Kualitas Audio (Hi-Res dulu)' }
	]);

	let activeSortLabel = $derived(
		`${t('sort', app.isEnglish)}: ${sortOptions.find((o) => o.value === app.browseSort)?.label ?? app.browseSort}`
	);

	function reloadLibraryImmediate() {
		if (searchTimer) {
			clearTimeout(searchTimer);
			searchTimer = null;
		}
		void app.loadBrowseLibrary();
	}

	function scheduleSearchReload() {
		if (searchTimer) clearTimeout(searchTimer);
		searchTimer = setTimeout(() => {
			searchTimer = null;
			void app.loadBrowseLibrary();
		}, 160);
	}

	function openAlbum(al: AlbumDto) {
		void app.openAlbumDirect(al, 'browse', app.browseScope);
	}

	function selectSort(next: string) {
		app.browseSort = next as 'default' | 'title' | 'artist' | 'quality';
		reloadLibraryImmediate();
	}
</script>

<div class="browse-shell">
	<div class="main-col page-enter">
		{#if !app.albumDetail}
			<!-- Header -->
			<div class="header">
				<h1>{t('library_title', app.isEnglish)}</h1>
				<div class="head-actions">
					<div class="input-box" style="width: 260px;">
						<Icon name="search" size={15} color="var(--soft)" />
						<input
							type="text"
							bind:value={app.browseQuery}
							placeholder={t('search_tracks_ph', app.isEnglish)}
							onkeydown={(e) => e.key === 'Enter' && reloadLibraryImmediate()}
							oninput={scheduleSearchReload}
						/>
					</div>
					<button class="btn-secondary" onclick={() => app.navigate('offline')}>
						<Icon name="offline_pin" size={15} />
						Offline
					</button>
					<button
						class="btn-primary"
						onclick={() => invoke('play_track_in_list', { kind: 'library', index: 0 })}
					>
						<Icon name="play" size={15} color="var(--on-primary)" />
						{t('play', app.isEnglish)}
					</button>
				</div>
			</div>

			<!-- Filter Toolbar -->
			<div class="filter-bar surface-card">
				<div class="group">
					<span class="grp-label">{t('source', app.isEnglish)}</span>
					{#each [['all', t('all', app.isEnglish)], ['local', t('local', app.isEnglish)], ['global', 'Global'], ['personal', 'Vault']] as [sc, lbl]}
						<button
							class="chip"
							class:active={app.browseScope === sc}
							onclick={() => {
								app.browseScope = sc;
								reloadLibraryImmediate();
							}}
						>
							{lbl}
						</button>
					{/each}
				</div>

				<div class="group">
					<button
						class="chip"
						class:active={app.libraryTab === 'albums'}
						onclick={() => (app.libraryTab = 'albums')}
					>
						<Icon name="album" size={13} />
						{t('albums_tab', app.isEnglish)}
					</button>
					<button
						class="chip"
						class:active={app.libraryTab === 'tracks'}
						onclick={() => (app.libraryTab = 'tracks')}
					>
						<Icon name="library_music" size={13} />
						{t('tracks_tab', app.isEnglish)}
					</button>
					<span class="vsep"></span>
					<DropdownSelect
						variant="chip"
						align="right"
						options={sortOptions}
						value={app.browseSort}
						displayLabel={activeSortLabel}
						minMenuWidth={210}
						onchange={selectSort}
						ariaLabel={t('sort', app.isEnglish)}
					/>
					<button
						class="chip"
						class:active={app.browseHiResOnly}
						onclick={() => {
							app.browseHiResOnly = !app.browseHiResOnly;
							reloadLibraryImmediate();
						}}
					>
						<Icon name="graphic_eq" size={13} />
						Hi-Res Lossless
					</button>
					<button
						class="chip"
						class:active={app.showInspector}
						onclick={() => (app.showInspector = !app.showInspector)}
					>
						<Icon name="queue_music" size={13} />
						{t('queue', app.isEnglish)}
					</button>
				</div>
			</div>

			<!-- Content -->
			<div class="scroll-body">
				{#if app.libraryTab === 'albums'}
					{#if app.albums.length > 0}
						<div class="album-grid">
							{#each pagedAlbums as al (`${al.scope}:${al.artist}:${al.album}`)}
								{@const src = coverUrl(al.cover_hash, 320)}
								{@const playingAlbum = app.isCurrentAlbum(al.album, al.artist)}
								<button class="album-card" class:playing={playingAlbum} onclick={() => openAlbum(al)}>
									<div class="album-art">
										{#if src}
											<img src={src} alt={al.album} loading="lazy" decoding="async" />
										{:else}
											<Icon
												name="album"
												size={48}
												color={al.scope === 'personal' ? 'var(--vault)' : 'var(--accent)'}
											/>
										{/if}
										{#if playingAlbum}
											<span class="album-now-badge">
												<EqualizerBars playing={app.playback.playing} size={14} color="var(--on-primary)" />
											</span>
										{/if}
									</div>
									<div class="album-title">{al.album}</div>
									<div
										class="album-sub"
										class:vault={al.scope === 'personal'}
										class:local={al.scope === 'local'}
									>
										{al.artist} · {al.spec}
									</div>
								</button>
							{/each}
						</div>
						<PaginationBar
							page={albumsPage}
							total={app.albums.length}
							pageSize={ALBUMS_PAGE_SIZE}
							onchange={(p) => (albumsPage = p)}
						/>
					{:else}
						<p class="empty">{t('no_albums', app.isEnglish)}</p>
					{/if}
				{:else}
					<div class="surface-card tracks-card">
						<div class="tracks-head">
							<span>{t('all_tracks', app.isEnglish)}</span>
							<small>{app.libraryTracks.length} {t('tracks', app.isEnglish)}</small>
						</div>
						<div class="divider"></div>
						{#each pagedLibraryTracks as trk, idx}
							{@const realIdx = (tracksPage - 1) * TRACKS_PAGE_SIZE + idx}
							<TrackRow
								item={trk}
								showCover={true}
								onPlay={() => invoke('play_track_in_list', { kind: 'library', index: realIdx })}
								onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
								onCache={() => invoke('toggle_cache', { trackId: trk.id })}
								onInspect={() => app.openTrackInspector(trk.id)}
							/>
						{/each}
						<PaginationBar
							page={tracksPage}
							total={app.libraryTracks.length}
							pageSize={TRACKS_PAGE_SIZE}
							onchange={(p) => (tracksPage = p)}
						/>
					</div>
				{/if}
			</div>
		{:else}
			<!-- Album Detail (N09) -->
			{@const detail = app.albumDetail}
			{@const cover = coverUrl(detail.cover_hash, 640)}
			{@const albumAllBlocked =
				detail.tracks.length > 0 &&
				detail.tracks.every((t) => t.can_download === false && !t.cached)}
			<div class="scroll-body detail-view page-enter">
				<div class="detail-topbar">
					<button class="back-btn" onclick={() => app.closeAlbumDetail()}>
						<span class="tactile-round" style="width: 34px; height: 34px;">
							<Icon name="chevron_left" size={18} />
						</span>
						<span>
							{app.albumReturnRoute === 'home'
								? t('home_title', app.isEnglish)
								: t('library_title', app.isEnglish)}
						</span>
					</button>
					{#if detail.meta}
						<span class="pill vault">{detail.meta}</span>
					{/if}
				</div>

				<div class="detail-hero">
					<div class="hero-art" class:playing={app.isCurrentAlbum(detail.title, detail.artist)}>
						{#if cover}
							<img src={cover} alt={detail.title} />
						{:else}
							<Icon name="album" size={56} color="var(--accent)" />
						{/if}
						{#if app.isCurrentAlbum(detail.title, detail.artist)}
							<span class="album-now-badge lg">
								<EqualizerBars playing={app.playback.playing} size={15} color="var(--on-primary)" />
							</span>
						{/if}
					</div>
					<div class="hero-meta">
						<h1>{detail.title}</h1>
						<p class="hero-sub">{detail.artist}{detail.meta ? ` · ${detail.meta}` : ''}</p>
						<div class="badge-row">
							<span class="pill accent">
								{detail.scope === 'personal'
									? t('personal_vault', app.isEnglish)
									: app.isEnglish
										? 'Global catalog'
										: 'Katalog Global'}
							</span>
							<span class="pill">Lossless</span>
						</div>
						<div class="action-row">
							<button
								class="btn-primary"
								onclick={() => invoke('play_album', { shuffled: false })}
							>
								<Icon name="play" size={15} color="var(--on-primary)" />
								{t('play', app.isEnglish)}
							</button>
							<button
								class="btn-secondary"
								onclick={() => invoke('play_album', { shuffled: true })}
							>
								<Icon name="shuffle" size={15} />
								{t('shuffle', app.isEnglish)}
							</button>
							<button
								class="btn-secondary"
								disabled={albumAllBlocked}
								title={albumAllBlocked
									? app.isEnglish
										? 'Stream-only album — downloads are not permitted'
										: 'Album khusus stream — unduhan tidak diizinkan'
									: undefined}
								onclick={() => invoke('cache_album')}
							>
								<Icon name={albumAllBlocked ? 'lock' : 'download'} size={15} />
								{albumAllBlocked ? 'Stream only' : 'Offline'}
							</button>
						</div>
					</div>
				</div>

				<div class="surface-card tracks-card">
					<div class="tracks-head">
						<span>{t('track_list', app.isEnglish)}</span>
						<small>{detail.tracks.length} {t('tracks', app.isEnglish)}</small>
					</div>
					<div class="divider"></div>
					{#each detail.tracks as trk, idx}
						<TrackRow
							item={trk}
							showCover={false}
							onPlay={() => invoke('play_track_in_list', { kind: 'detail', index: idx })}
							onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
							onCache={() => invoke('toggle_cache', { trackId: trk.id })}
							onInspect={() => app.openTrackInspector(trk.id)}
						/>
					{/each}
				</div>
			</div>
		{/if}
	</div>
</div>

<style>
	.browse-shell {
		flex: 1;
		height: 100%;
		display: flex;
		min-width: 0;
		overflow: hidden;
	}
	.main-col {
		flex: 1;
		min-width: 0;
		height: 100%;
		display: flex;
		flex-direction: column;
		padding: 24px 30px 0;
		gap: 16px;
	}
	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	h1 {
		font-size: 32px;
		font-weight: 500;
		letter-spacing: -0.02em;
	}
	.head-actions {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.filter-bar {
		min-height: 48px;
		padding: 8px 12px;
		border-radius: 16px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
	}
	.group {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}
	.grp-label {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
		margin-right: 2px;
	}
	.vsep {
		width: 1px;
		height: 20px;
		background: var(--border);
		margin: 0 2px;
	}
	.scroll-body {
		flex: 1;
		overflow-y: auto;
		padding-bottom: 112px;
	}
	.album-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(205px, 1fr));
		gap: 18px;
		padding: 6px 4px 14px;
	}
	.album-card {
		display: flex;
		flex-direction: column;
		gap: 9px;
		padding: 11px 11px 13px;
		border-radius: 22px;
		background: transparent;
		border: 1px solid transparent;
		text-align: left;
		min-width: 0;
		content-visibility: auto;
		contain-intrinsic-size: 205px 258px;
		transition:
			transform 200ms var(--ease-out),
			background 180ms var(--ease-out),
			border-color 180ms var(--ease-out),
			box-shadow 200ms var(--ease-out);
	}
	.album-card:hover {
		transform: translateY(-2px);
	}
	.album-art {
		position: relative;
		aspect-ratio: 1;
		width: 100%;
		border-radius: 15px;
		background: linear-gradient(135deg, var(--lowest) 0%, var(--base) 100%);
		border: 1px solid var(--border-soft);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		transition: transform 200ms var(--ease-out), border-color 180ms;
	}
	.album-card.playing .album-art,
	.hero-art.playing {
		border-color: var(--accent-border);
		box-shadow: 0 0 0 2px var(--accent-soft), var(--shadow-card);
	}
	.album-card.playing .album-title {
		color: var(--accent);
	}
	.album-now-badge {
		position: absolute;
		right: 9px;
		bottom: 9px;
		width: 30px;
		height: 30px;
		border-radius: 999px;
		background: linear-gradient(135deg, var(--accent) 0%, var(--primary) 100%);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.45);
	}
	.album-now-badge.lg {
		width: 34px;
		height: 34px;
		right: 12px;
		bottom: 12px;
	}
	.album-card:hover .album-art {
		border-color: var(--accent-border);
	}
	.album-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.album-title {
		font-size: 14px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.album-card:hover .album-title {
		color: var(--accent);
	}
	.album-sub {
		font-size: 12px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.album-sub.vault {
		color: var(--vault);
	}
	.album-sub.local {
		color: var(--accent);
	}
	.tracks-card {
		padding: 16px 18px;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.tracks-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding-bottom: 4px;
	}
	.tracks-head span {
		font-size: 15px;
		font-weight: 600;
	}
	.tracks-head small {
		font-size: 11px;
		color: var(--soft);
		font-weight: 600;
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.detail-view {
		display: flex;
		flex-direction: column;
		gap: 20px;
	}
	.detail-topbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.back-btn {
		display: inline-flex;
		align-items: center;
		gap: 10px;
		font-size: 12.5px;
		font-weight: 600;
		color: var(--soft);
	}
	.back-btn:hover {
		color: var(--ink);
	}
	.detail-hero {
		display: flex;
		align-items: center;
		gap: 26px;
	}
	.hero-art {
		position: relative;
		width: 208px;
		height: 208px;
		border-radius: 26px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.hero-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.hero-meta {
		display: flex;
		flex-direction: column;
		gap: 10px;
		min-width: 0;
	}
	.hero-sub {
		font-size: 13.5px;
		color: var(--soft);
	}
	.badge-row,
	.action-row {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-wrap: wrap;
	}
	.empty {
		font-size: 12.5px;
		color: var(--soft);
	}
</style>
