<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import EqualizerBars from '$lib/components/EqualizerBars.svelte';
	import MeterBar from '$lib/components/MeterBar.svelte';
	import PaginationBar from '$lib/components/PaginationBar.svelte';
	import { coverUrl, invoke, pickFolder } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { OfflineDataDto } from '$lib/types/ipc';

	const OFFLINE_PAGE_SIZE = 40;
	let offlinePage = $state(1);
	let search = $state('');
	let localFolder = $state(app.offlineData?.local_folder || '~/Music');
	let localFolderEdited = $state(false);
	let data = $derived(app.offlineData);
	let allOfflineRows = $derived(data?.group_rows ?? []);
	let pagedOfflineRows = $derived(
		allOfflineRows.slice((offlinePage - 1) * OFFLINE_PAGE_SIZE, offlinePage * OFFLINE_PAGE_SIZE)
	);

	$effect(() => {
		const maxP = Math.max(1, Math.ceil(allOfflineRows.length / OFFLINE_PAGE_SIZE));
		if (offlinePage > maxP) offlinePage = 1;
	});

	$effect(() => {
		if (app.offlineData?.local_folder && !localFolderEdited) {
			localFolder = app.offlineData.local_folder;
		}
	});

	async function setMode(mode: string) {
		app.offlineData = await invoke<OfflineDataDto>('get_offline_data', {
			groupMode: mode,
			search
		});
	}

	async function handleSearch() {
		app.offlineData = await invoke<OfflineDataDto>('get_offline_data', { search });
	}

	async function toggleGroup(kind: string, key: string) {
		app.offlineData = await invoke<OfflineDataDto>('toggle_offline_group', { kind, key });
	}

	async function removeOffline(kind: 'artist' | 'album' | 'track', key: string) {
		try {
			app.offlineData = await invoke<OfflineDataDto>('remove_offline_target', { kind, key });
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleBrowseFolder() {
		const dir = await pickFolder();
		if (dir) {
			localFolder = dir;
			localFolderEdited = true;
			await handleScan();
		}
	}

	async function handleScan() {
		try {
			app.offlineData = await invoke<OfflineDataDto>('scan_local_music', {
				folder: localFolder
			});
			localFolderEdited = false;
		} catch (err) {
			app.showToast(String(err));
		}
	}
</script>

<div class="page page-enter">
	<div class="header">
		<div>
			<h1>Offline</h1>
			<p class="subtitle">{t('offline_sub', app.isEnglish)}</p>
		</div>
		<div class="head-actions">
			<span class="pill vault">{data?.cache_info.offline_summary ?? app.cacheInfo.offline_summary}</span>
			<button
				class="btn-primary"
				onclick={() => invoke('play_track_in_list', { kind: 'offline', index: 0 })}
			>
				<Icon name="play" size={15} color="var(--on-primary)" />
				{t('play_offline', app.isEnglish)}
			</button>
			<button
				class="btn-secondary destructive"
				onclick={async () => {
					app.offlineData = await invoke<OfflineDataDto>('clear_offline_cache');
				}}
			>
				<Icon name="delete" size={15} />
				{app.isEnglish ? 'Delete all' : 'Hapus semua'}
			</button>
		</div>
	</div>

	<div class="top-cards">
		<div class="surface-card info-card">
			<div class="card-head">
				<strong>{t('offline_storage', app.isEnglish)}</strong>
				<span class="pill">FLAC</span>
			</div>
			<MeterBar
				label={t('offline_cache', app.isEnglish)}
				valueText={data?.cache_info.usage_text ?? app.cacheInfo.usage_text}
				ratio={data?.cache_info.ratio ?? 0}
				color="vault"
			/>
			<div class="card-foot">
				<span class="path">{data?.cache_info.cache_path ?? app.cacheInfo.cache_path}</span>
				<span>{data?.cache_info.offline_summary ?? ''}</span>
			</div>
		</div>

		<div class="surface-card info-card">
			<strong>{t('local_import', app.isEnglish)}</strong>
			<div class="folder-field">
				<label for="loc-dir">{t('local_folder', app.isEnglish)}</label>
				<div class="folder-row">
					<div class="input-box mono" style="flex: 1;">
						<Icon name="folder_open" size={15} color="var(--soft)" />
						<input
							id="loc-dir"
							type="text"
							bind:value={localFolder}
							oninput={() => (localFolderEdited = true)}
							placeholder="~/Music"
							onkeydown={(e) => e.key === 'Enter' && handleScan()}
						/>
					</div>
					<button class="btn-secondary" onclick={handleBrowseFolder}>
						{t('browse_folder', app.isEnglish)}
					</button>
					<button class="btn-secondary" onclick={handleScan}>
						<Icon name="search" size={14} />
						{t('scan_folder', app.isEnglish)}
					</button>
				</div>
			</div>
			<small class="hint">
				{(data?.local_count ?? 0) > 0
					? `${data?.local_count} ${t('tracks', app.isEnglish)} · `
					: ''}
				{t('skip_banksal_hint', app.isEnglish)}
			</small>
		</div>
	</div>

	<div class="surface-card lib-card">
		<div class="lib-head">
			<div class="lib-chips">
				<strong>{t('offline_library', app.isEnglish)}</strong>
				<button
					class="chip"
					class:active={(data?.group_mode ?? 'artist') === 'artist'}
					onclick={() => setMode('artist')}
				>
					{t('artists', app.isEnglish)}
				</button>
				<button
					class="chip"
					class:active={data?.group_mode === 'album'}
					onclick={() => setMode('album')}
				>
					{t('albums_tab', app.isEnglish)}
				</button>
				<button
					class="chip"
					class:active={data?.group_mode === 'tracks'}
					onclick={() => setMode('tracks')}
				>
					{t('tracks_tab', app.isEnglish)}
				</button>
				<button
					class="chip"
					class:active={data?.group_mode === 'recent'}
					onclick={() => setMode('recent')}
				>
					{t('recent', app.isEnglish)}
				</button>
			</div>
			<div class="input-box" style="width: 240px; height: 36px;">
				<Icon name="search" size={14} color="var(--soft)" />
				<input
					type="text"
					bind:value={search}
					placeholder={t('search_artists_ph', app.isEnglish)}
					oninput={handleSearch}
				/>
			</div>
		</div>

		<div class="divider"></div>

		<div class="tree-list">
			{#if !data || data.group_rows.length === 0}
				<p class="empty">{t('no_offline', app.isEnglish)}</p>
			{:else}
				{#each pagedOfflineRows as row, pageIdx}
					{@const rowIdx = (offlinePage - 1) * OFFLINE_PAGE_SIZE + pageIdx}
					{#if row.kind === 'artist'}
						<div
							class="tree-row artist"
							class:expanded={row.expanded}
							role="button"
							tabindex="0"
							onclick={() => toggleGroup('artist', row.key)}
							onkeydown={(e) => e.key === 'Enter' && toggleGroup('artist', row.key)}
						>
							<span class="t-icon"><Icon name="person" size={16} /></span>
							<span class="t-meta">
								<strong>{row.title}</strong>
								<small>{row.subtitle}</small>
							</span>
							<button
								type="button"
								class="del-btn"
								title={app.isEnglish ? 'Delete artist offline tracks' : 'Hapus semua lagu artis ini'}
								aria-label="Delete artist"
								onclick={(e) => {
									e.stopPropagation();
									void removeOffline('artist', row.key);
								}}
							>
								<Icon name="delete" size={14} />
							</button>
							<span class="t-toggle" class:expanded={row.expanded}>
								{row.expanded ? '−' : '+'}
							</span>
						</div>
					{:else if row.kind === 'album'}
						{@const img = coverUrl(row.cover_hash, 128)}
						<div
							class="tree-row album"
							class:expanded={row.expanded}
							role="button"
							tabindex="0"
							onclick={() => toggleGroup('album', row.key)}
							onkeydown={(e) => e.key === 'Enter' && toggleGroup('album', row.key)}
						>
							<span class="t-art">
								{#if img}
									<img src={img} alt={row.title} loading="lazy" />
								{:else}
									<Icon name="album" size={15} color="var(--accent)" />
								{/if}
							</span>
							<span class="t-meta">
								<strong>{row.title}</strong>
								<small>{row.subtitle}</small>
							</span>
							{#if row.badge}
								<span class="pill vault">{row.badge}</span>
							{/if}
							<button
								type="button"
								class="del-btn"
								title={app.isEnglish ? 'Delete album offline tracks' : 'Hapus semua lagu album ini'}
								aria-label="Delete album"
								onclick={(e) => {
									e.stopPropagation();
									void removeOffline('album', row.key);
								}}
							>
								<Icon name="delete" size={14} />
							</button>
							<span class="t-toggle" class:expanded={row.expanded}>
								{row.expanded ? '−' : '+'}
							</span>
						</div>
					{:else}
						{@const isFlat = data.group_mode === 'tracks' || data.group_mode === 'recent'}
						{@const tImg = isFlat ? coverUrl(row.cover_hash, 128) : null}
						{@const isPlayingTrack = row.active || app.isCurrentTrack(row.track_id)}
						<div
							class="tree-row track"
							class:flat={isFlat}
							class:active={isPlayingTrack}
							role="button"
							tabindex="0"
							onclick={() => invoke('play_track_in_list', { kind: 'offline', index: row.index })}
							onkeydown={(e) =>
								e.key === 'Enter' && invoke('play_track_in_list', { kind: 'offline', index: row.index })}
						>
							<span class="t-num">
								{#if isPlayingTrack}
									<EqualizerBars playing={app.playback.playing} size={13} />
								{:else}
									{(isFlat ? rowIdx : row.index) + 1}.
								{/if}
							</span>
							{#if isFlat}
								<span class="t-art">
									{#if tImg}
										<img src={tImg} alt={row.title} loading="lazy" />
									{:else}
										<Icon name="album" size={15} color="var(--vault)" />
									{/if}
								</span>
							{/if}
							<span class="t-meta">
								<strong>{row.title}</strong>
								<small>{row.subtitle}</small>
							</span>
							{#if row.badge}
								<span class="spec">{row.badge}</span>
							{/if}
							<span class="dur">{row.duration_str}</span>
							<button
								type="button"
								class="del-btn"
								title={app.isEnglish ? 'Delete track from offline' : 'Hapus lagu dari offline'}
								aria-label="Delete track"
								onclick={(e) => {
									e.stopPropagation();
									void removeOffline('track', row.track_id);
								}}
							>
								<Icon name="delete" size={14} />
							</button>
						</div>
					{/if}
				{/each}
			{/if}
		</div>
		<PaginationBar
			page={offlinePage}
			total={allOfflineRows.length}
			pageSize={OFFLINE_PAGE_SIZE}
			onchange={(p) => (offlinePage = p)}
		/>
	</div>
</div>

<style>
	.page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 28px 36px 104px;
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
		gap: 8px;
	}
	.top-cards {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 18px;
	}
	.info-card {
		padding: 18px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		font-size: 15px;
	}
	.card-head,
	.card-foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.card-foot {
		font-size: 11px;
		color: var(--soft);
	}
	.path {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.folder-field {
		display: flex;
		flex-direction: column;
		gap: 5px;
	}
	.folder-field label {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
	}
	.folder-row {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.hint {
		font-size: 10.5px;
		color: var(--soft);
	}
	.lib-card {
		flex: 1;
		min-height: 300px;
		padding: 18px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.lib-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.lib-chips {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: 15px;
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.tree-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		overflow-y: auto;
	}
	.tree-row {
		min-height: 44px;
		padding: 6px 10px;
		border-radius: 13px;
		border: 1px solid var(--border-soft);
		display: flex;
		align-items: center;
		gap: 10px;
		text-align: left;
		cursor: pointer;
		transition: background 140ms;
	}
	.del-btn {
		width: 28px;
		height: 28px;
		border-radius: 8px;
		background: transparent;
		border: 1px solid transparent;
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		opacity: 0.72;
		transition: all 130ms;
	}
	.tree-row:hover .del-btn {
		opacity: 1;
	}
	.del-btn:hover {
		background: linear-gradient(135deg, #d93f52 0%, #b4283a 100%);
		border-color: rgba(255, 130, 145, 0.35);
		color: #ffffff;
	}
	.tree-row:hover {
		background: var(--low);
	}
	.tree-row.expanded,
	.tree-row.active {
		background: var(--low);
		border-color: var(--accent-border);
	}
	.tree-row.album {
		margin-left: 16px;
		background: var(--lowest);
	}
	.tree-row.track {
		margin-left: 32px;
		border-color: transparent;
	}
	.tree-row.track.flat {
		margin-left: 0;
		padding: 7px 12px;
	}
	.tree-row.track.active strong,
	.tree-row.track.active .t-num,
	.tree-row.track.active .dur {
		color: var(--accent);
	}
	.t-icon,
	.t-art {
		width: 32px;
		height: 32px;
		border-radius: 10px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
		flex-shrink: 0;
		color: var(--soft);
	}
	.t-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.t-num {
		width: 22px;
		font-size: 11px;
		font-weight: 600;
		color: var(--soft);
	}
	.t-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.t-meta strong {
		font-size: 13px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.t-meta small {
		font-size: 10.5px;
		color: var(--soft);
	}
	.t-toggle {
		width: 24px;
		height: 24px;
		border-radius: 8px;
		background: var(--lowest);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--soft);
	}
	.t-toggle.expanded {
		color: var(--accent);
		border-color: var(--accent-border);
	}
	.spec {
		font-size: 10.5px;
		font-weight: 700;
		color: var(--vault);
	}
	.dur {
		font-size: 11px;
		color: var(--soft);
		font-weight: 600;
	}
	.empty {
		font-size: 12.5px;
		color: var(--soft);
	}
</style>
