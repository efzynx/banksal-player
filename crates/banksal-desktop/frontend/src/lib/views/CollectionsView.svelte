<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import PaginationBar from '$lib/components/PaginationBar.svelte';
	import { invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { CollectionsDataDto } from '$lib/types/ipc';

	const PAGE_SIZE = 25;
	let search = $state('');
	let newName = $state('');
	let newNote = $state('');
	let plPage = $state(1);
	let favPage = $state(1);
	let histPage = $state(1);

	let data = $derived(app.collectionsData);
	let filteredPlaylists = $derived(
		(data?.playlists ?? []).filter(
			(p) => !search.trim() || p.name.toLowerCase().includes(search.trim().toLowerCase())
		)
	);
	let recentFavs = $derived((data?.favorite_tracks ?? []).slice(0, 4));
	let plTracks = $derived(data?.playlist_tracks ?? []);
	let favTracks = $derived(data?.favorite_tracks ?? []);
	let histTracks = $derived(data?.history_tracks ?? []);
	let pagedPlTracks = $derived(plTracks.slice((plPage - 1) * PAGE_SIZE, plPage * PAGE_SIZE));
	let pagedFavTracks = $derived(favTracks.slice((favPage - 1) * PAGE_SIZE, favPage * PAGE_SIZE));
	let pagedHistTracks = $derived(histTracks.slice((histPage - 1) * PAGE_SIZE, histPage * PAGE_SIZE));

	$effect(() => {
		void data?.selected_playlist_id;
		plPage = 1;
	});
	$effect(() => {
		if (favPage > Math.max(1, Math.ceil(favTracks.length / PAGE_SIZE))) favPage = 1;
	});
	$effect(() => {
		if (histPage > Math.max(1, Math.ceil(histTracks.length / PAGE_SIZE))) histPage = 1;
	});

	async function handleSelectPlaylist(id: string) {
		try {
			app.collectionsData = await invoke<CollectionsDataDto>('select_playlist', {
				playlistId: id
			});
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleCreatePlaylist() {
		if (!newName.trim()) return;
		try {
			app.collectionsData = await invoke<CollectionsDataDto>('create_playlist', {
				name: newName,
				note: newNote
			});
			newName = '';
			newNote = '';
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleDeletePlaylist(id: string) {
		try {
			app.collectionsData = await invoke<CollectionsDataDto>('delete_playlist', {
				playlistId: id
			});
		} catch (err) {
			app.showToast(String(err));
		}
	}

	function playActiveCollection() {
		if (app.collectionsTab === 'favorites') {
			void invoke('play_track_in_list', { kind: 'favorites', index: 0 });
		} else if (app.collectionsTab === 'history') {
			void invoke('play_track_in_list', { kind: 'history', index: 0 });
		} else {
			void invoke('play_track_in_list', { kind: 'collections', index: 0 });
		}
	}
</script>

<div class="page page-enter">
	<div class="header">
		<div>
			<h1>{t('collections_title', app.isEnglish)}</h1>
			<p class="subtitle">{t('collections_sub', app.isEnglish)}</p>
		</div>
		<div class="head-actions">
			<div class="input-box" style="width: 240px;">
				<Icon name="search" size={15} color="var(--soft)" />
				<input
					type="text"
					bind:value={search}
					placeholder={t('search_playlists_ph', app.isEnglish)}
				/>
			</div>
			<button class="btn-primary" onclick={playActiveCollection}>
				<Icon name="play" size={15} color="var(--on-primary)" />
				{t('play_collection', app.isEnglish)}
			</button>
		</div>
	</div>

	<div class="tab-chips">
		<button
			class="chip"
			class:active={app.collectionsTab === 'playlists'}
			onclick={() => (app.collectionsTab = 'playlists')}
		>
			<Icon name="queue_music" size={13} />
			{t('playlists', app.isEnglish)} ({data?.playlists.length ?? 0})
		</button>
		<button
			class="chip"
			class:active={app.collectionsTab === 'favorites'}
			onclick={() => (app.collectionsTab = 'favorites')}
		>
			<Icon name="favorite" size={13} />
			{t('favorites', app.isEnglish)} ({data?.favorite_tracks.length ?? 0})
		</button>
		<button
			class="chip"
			class:active={app.collectionsTab === 'history'}
			onclick={() => (app.collectionsTab = 'history')}
		>
			<Icon name="history" size={13} />
			{t('history', app.isEnglish)} ({data?.history_tracks.length ?? 0})
		</button>
	</div>

	<div class="two-col" class:single={app.collectionsTab !== 'playlists'}>
		<!-- Left column (65%) -->
		<div class="left-col">
			{#if app.collectionsTab === 'playlists'}
				{#if filteredPlaylists.length === 0}
					<div class="surface-card empty-card">
						<h3>{t('no_playlists', app.isEnglish)}</h3>
						<p>{t('no_playlists_sub', app.isEnglish)}</p>
					</div>
				{:else}
					{#each filteredPlaylists as pl}
						{@const selected = pl.id === data?.selected_playlist_id}
						<div
							class="pl-card surface-card"
							class:accent={selected}
							role="button"
							tabindex="0"
							onclick={() => handleSelectPlaylist(pl.id)}
							onkeydown={(e) => e.key === 'Enter' && handleSelectPlaylist(pl.id)}
						>
							<div class="pl-art">
								<Icon
									name="queue_music"
									size={22}
									color={selected ? 'var(--accent)' : 'var(--soft)'}
								/>
							</div>
							<div class="pl-meta">
								<div class="pl-name">{pl.name}</div>
								<div class="pl-sub">
									{pl.count_text} {t('tracks', app.isEnglish)} · Global & Vault
								</div>
							</div>
							<span class="pill">{pl.count_text}</span>
							<button
								class={selected ? 'btn-primary' : 'btn-secondary'}
								onclick={async (e) => {
									e.stopPropagation();
									await handleSelectPlaylist(pl.id);
									void invoke('play_track_in_list', { kind: 'collections', index: 0 });
								}}
							>
								<Icon name="play" size={14} color={selected ? 'var(--on-primary)' : 'currentColor'} />
								{t('play', app.isEnglish)}
							</button>
						</div>
					{/each}
				{/if}

				{#if data?.selected_playlist_name}
					<div class="surface-card list-card">
						<div class="list-head">
							<div>
								<h3>{t('tracks_in', app.isEnglish)} {data.selected_playlist_name}</h3>
								<small>{data.playlist_tracks.length} {t('tracks', app.isEnglish)}</small>
							</div>
							<div class="list-btns">
								{#if data.playlist_tracks.length > 0}
									<button
										class="chip"
										onclick={() => invoke('play_track_in_list', { kind: 'collections', index: 0 })}
									>
										<Icon name="play" size={12} />
										{t('play', app.isEnglish)}
									</button>
								{/if}
								<button
									class="chip"
									onclick={() => handleDeletePlaylist(data.selected_playlist_id)}
								>
									<Icon name="delete" size={12} />
									{t('delete', app.isEnglish)}
								</button>
							</div>
						</div>
						<div class="divider"></div>
						{#each pagedPlTracks as trk, idx}
							{@const realIdx = (plPage - 1) * PAGE_SIZE + idx}
							<TrackRow
								item={trk}
								showCover={true}
								onPlay={() => invoke('play_track_in_list', { kind: 'collections', index: realIdx })}
								onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
								onCache={() => invoke('toggle_cache', { trackId: trk.id })}
								onInspect={() => app.openTrackInspector(trk.id)}
							/>
						{/each}
						<PaginationBar
							page={plPage}
							total={plTracks.length}
							pageSize={PAGE_SIZE}
							onchange={(p) => (plPage = p)}
						/>
					</div>
				{/if}
			{:else if app.collectionsTab === 'favorites'}
				<div class="surface-card list-card">
					<div class="list-head">
						<h3>{t('favorite_tracks', app.isEnglish)}</h3>
						<small>{favTracks.length} {t('tracks', app.isEnglish)}</small>
					</div>
					<div class="divider"></div>
					{#if favTracks.length > 0}
						{#each pagedFavTracks as trk, idx}
							{@const realIdx = (favPage - 1) * PAGE_SIZE + idx}
							<TrackRow
								item={trk}
								showCover={true}
								onPlay={() => invoke('play_track_in_list', { kind: 'favorites', index: realIdx })}
								onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
								onCache={() => invoke('toggle_cache', { trackId: trk.id })}
								onInspect={() => app.openTrackInspector(trk.id)}
							/>
						{/each}
						<PaginationBar
							page={favPage}
							total={favTracks.length}
							pageSize={PAGE_SIZE}
							onchange={(p) => (favPage = p)}
						/>
					{:else}
						<p class="empty">{t('no_history', app.isEnglish)}</p>
					{/if}
				</div>
			{:else}
				<div class="surface-card list-card">
					<div class="list-head">
						<h3>{t('listening_history', app.isEnglish)}</h3>
						<small>{histTracks.length}</small>
					</div>
					<div class="divider"></div>
					{#if histTracks.length > 0}
						{#each pagedHistTracks as trk, idx}
							{@const realIdx = (histPage - 1) * PAGE_SIZE + idx}
							<TrackRow
								item={trk}
								showCover={true}
								onPlay={() => invoke('play_track_in_list', { kind: 'history', index: realIdx })}
								onFav={() => invoke('toggle_favorite', { trackId: trk.id })}
								onCache={() => invoke('toggle_cache', { trackId: trk.id })}
								onInspect={() => app.openTrackInspector(trk.id)}
							/>
						{/each}
						<PaginationBar
							page={histPage}
							total={histTracks.length}
							pageSize={PAGE_SIZE}
							onchange={(p) => (histPage = p)}
						/>
					{:else}
						<p class="empty">{t('no_history', app.isEnglish)}</p>
					{/if}
				</div>
			{/if}
		</div>

		<!-- Right column (only on Playlists tab) -->
		{#if app.collectionsTab === 'playlists'}
			<div class="right-col">
				<div class="surface-card side-card">
					<h2>{t('new_playlist', app.isEnglish)}</h2>
					<div class="field">
						<label for="pl-name">{t('name', app.isEnglish)}</label>
						<div class="input-box">
							<input
								id="pl-name"
								type="text"
								bind:value={newName}
								placeholder={app.isEnglish ? 'e.g. Late Night' : 'Mis. Late Night'}
								onkeydown={(e) => e.key === 'Enter' && handleCreatePlaylist()}
							/>
						</div>
					</div>
					<div class="field">
						<label for="pl-note">{t('note', app.isEnglish)}</label>
						<div class="input-box">
							<input
								id="pl-note"
								type="text"
								bind:value={newNote}
								placeholder={t('optional', app.isEnglish)}
							/>
						</div>
					</div>
					<button class="btn-primary full" onclick={handleCreatePlaylist}>
						<Icon name="add" size={16} color="var(--on-primary)" />
						{t('create_playlist', app.isEnglish)}
					</button>
				</div>

				<div class="surface-card side-card">
					<div class="side-head">
						<h2>{t('recent_favorites', app.isEnglish)}</h2>
						<button
							class="btn-secondary"
							onclick={() => invoke('play_track_in_list', { kind: 'favorites', index: 0 })}
						>
							<Icon name="play" size={14} />
							{t('play', app.isEnglish)}
						</button>
					</div>
					<div class="divider"></div>
					{#each recentFavs as row, idx}
						<button
							class="fav-row"
							onclick={() => invoke('play_track_in_list', { kind: 'favorites', index: idx })}
						>
							<span class="fav-num">{idx + 1}.</span>
							<span class="fav-meta">
								<strong>{row.title}</strong>
								<small>{row.artist} · {row.spec}</small>
							</span>
							<span class="fav-dur">{row.duration_str}</span>
						</button>
					{/each}
					<p class="fav-foot">
						{data?.favorite_tracks.length ?? 0}
						{app.isEnglish
							? 'favorite tracks saved to this account.'
							: 'lagu favorit tersimpan di koleksi akun ini.'}
					</p>
				</div>
			</div>
		{/if}
	</div>
</div>

<style>
	.page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 28px 36px 112px;
		display: flex;
		flex-direction: column;
		gap: 18px;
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
	}
	.subtitle {
		font-size: 12px;
		color: var(--soft);
	}
	.head-actions {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.tab-chips {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.two-col {
		display: grid;
		grid-template-columns: minmax(0, 1.85fr) minmax(320px, 1fr);
		gap: 20px;
		align-items: start;
	}
	.two-col.single {
		grid-template-columns: minmax(0, 1fr);
	}
	.left-col,
	.right-col {
		display: flex;
		flex-direction: column;
		gap: 14px;
		min-width: 0;
	}
	.pl-card {
		height: 82px;
		padding: 0 16px;
		border-radius: 20px;
		display: flex;
		align-items: center;
		gap: 12px;
		cursor: pointer;
	}
	.pl-card:hover {
		background: var(--high);
	}
	.pl-art {
		width: 50px;
		height: 50px;
		border-radius: 12px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.pl-meta {
		flex: 1;
		min-width: 0;
	}
	.pl-name {
		font-size: 15px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.pl-sub {
		font-size: 12px;
		color: var(--soft);
	}
	.empty-card {
		padding: 24px;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.empty-card h3 {
		font-size: 16px;
		font-weight: 600;
	}
	.empty-card p {
		font-size: 12.5px;
		color: var(--soft);
	}
	.list-card {
		padding: 16px 18px;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.list-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.list-head h3 {
		font-size: 15px;
		font-weight: 600;
	}
	.list-head small {
		font-size: 11px;
		color: var(--soft);
		font-weight: 600;
	}
	.list-btns {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.side-card {
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.side-card h2 {
		font-size: 20px;
		font-weight: 500;
	}
	.side-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.field label {
		font-size: 12px;
		font-weight: 600;
		color: var(--soft);
	}
	.full {
		width: 100%;
	}
	.fav-row {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 8px;
		border-radius: 12px;
		text-align: left;
		transition: background 140ms;
	}
	.fav-row:hover {
		background: var(--low);
	}
	.fav-num {
		width: 18px;
		font-size: 11px;
		font-weight: 600;
		color: var(--soft);
	}
	.fav-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.fav-meta strong {
		font-size: 12.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.fav-meta small {
		font-size: 11px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.fav-dur {
		font-size: 11px;
		color: var(--soft);
		font-weight: 600;
	}
	.fav-foot,
	.empty {
		font-size: 11.5px;
		color: var(--soft);
	}
</style>
