<script lang="ts">
	import { onMount } from 'svelte';
	import Icon from '$lib/components/Icon.svelte';
	import MeterBar from '$lib/components/MeterBar.svelte';
	import TierBadge from '$lib/components/TierBadge.svelte';
	import PaginationBar from '$lib/components/PaginationBar.svelte';
	import { coverUrl, invoke, listen, pickAudioFiles } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { VaultDataDto } from '$lib/types/ipc';

	const VAULT_PAGE_SIZE = 40;
	let vaultPage = $state(1);
	let uploadPath = $state('');
	let search = $state('');
	let metaTitle = $state('');
	let metaArtist = $state('');
	let metaAlbum = $state('');
	let visibility = $state<'private' | 'public_stream' | 'public_download'>('private');
	let isDragOver = $state(false);

	let data = $derived(app.vaultData);
	let allVaultRows = $derived(data?.group_rows ?? []);
	let pagedVaultRows = $derived(
		allVaultRows.slice((vaultPage - 1) * VAULT_PAGE_SIZE, vaultPage * VAULT_PAGE_SIZE)
	);

	$effect(() => {
		const maxP = Math.max(1, Math.ceil(allVaultRows.length / VAULT_PAGE_SIZE));
		if (vaultPage > maxP) vaultPage = 1;
	});

	onMount(() => {
		let unlistenDrop: (() => void) | undefined;
		let unlistenOver: (() => void) | undefined;
		let unlistenLeave: (() => void) | undefined;

		void (async () => {
			unlistenOver = await listen('tauri://drag-enter', () => {
				isDragOver = true;
			});
			unlistenLeave = await listen('tauri://drag-leave', () => {
				isDragOver = false;
			});
			unlistenDrop = await listen<{ paths: string[] }>('tauri://drag-drop', (payload) => {
				isDragOver = false;
				if (app.activeRoute === 'vault' && payload?.paths?.length) {
					void uploadPaths(payload.paths);
				}
			});
		})();

		return () => {
			unlistenDrop?.();
			unlistenOver?.();
			unlistenLeave?.();
		};
	});

	async function uploadPaths(paths: string[]) {
		if (!paths.length) return;
		try {
			app.vaultData = await invoke<VaultDataDto>('upload_vault_files', { paths });
			if (app.vaultData) app.vaultQuota = app.vaultData.quota;
			uploadPath = '';
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleBrowseFiles() {
		const files = await pickAudioFiles();
		if (files.length > 0) {
			await uploadPaths(files);
		}
	}

	async function setMode(mode: string) {
		app.vaultData = await invoke<VaultDataDto>('get_vault_data', {
			groupMode: mode,
			search
		});
	}

	async function handleSearch() {
		app.vaultData = await invoke<VaultDataDto>('get_vault_data', { search });
	}

	async function toggleGroup(kind: string, key: string) {
		app.vaultData = await invoke<VaultDataDto>('toggle_vault_group', { kind, key });
	}

	async function toggleSelect(trackId: string, rowTitle: string, rowSub: string, rowVis: string) {
		app.vaultData = await invoke<VaultDataDto>('toggle_vault_select', { trackId });
		if (app.vaultData?.selected_ids.includes(trackId)) {
			metaTitle = rowTitle;
			const parts = rowSub.split(' · ');
			metaArtist = parts[0] ?? '';
			metaAlbum = parts[1] ?? '';
			if (rowVis === 'public_stream' || rowVis === 'public_download') {
				visibility = rowVis;
			} else {
				visibility = 'private';
			}
		}
	}

	async function handleVisibility(vis: 'private' | 'public_stream' | 'public_download') {
		visibility = vis;
		if ((data?.selected_count ?? 0) > 0) {
			try {
				app.vaultData = await invoke<VaultDataDto>('set_vault_visibility', { visibility: vis });
			} catch (err) {
				app.showToast(String(err));
			}
		}
	}

	async function handleSaveMeta() {
		try {
			app.vaultData = await invoke<VaultDataDto>('save_vault_metadata', {
				title: metaTitle,
				artist: metaArtist,
				album: metaAlbum
			});
		} catch (err) {
			app.showToast(String(err));
		}
	}
</script>

<div class="page page-enter">
	<div class="header">
		<div>
			<h1>{t('vault_title', app.isEnglish)}</h1>
			<p class="subtitle">{t('vault_sub', app.isEnglish)}</p>
		</div>
		<div class="head-actions">
			{#if data?.is_owner}
				<TierBadge tier="OWNER" />
			{/if}
			<TierBadge tier={data?.tier_label ?? 'FREE'} />
			<button
				class="btn-secondary"
				onclick={async () => {
					app.vaultData = await invoke<VaultDataDto>('refresh_vault');
					if (app.vaultData) app.vaultQuota = app.vaultData.quota;
				}}
			>
				<Icon name="refresh" size={15} />
				{t('refresh', app.isEnglish)}
			</button>
		</div>
	</div>

	<!-- Quota & Upload Card -->
	<div class="surface-card quota-card">
		<div class="quota-head">
			<div class="quota-title">
				<Icon name="cloud" size={18} color="var(--vault)" />
				<strong>{t('storage_quota', app.isEnglish)}</strong>
				<TierBadge tier={data?.tier_label ?? 'FREE'} size="sm" />
			</div>
			<span class="quota-val">{data?.quota.text ?? app.vaultQuota.text}</span>
		</div>

		<MeterBar
			label={`${data?.quota.track_count ?? 0} ${t('tracks_stored', app.isEnglish)}`}
			valueText={data?.quota.pct ?? '0%'}
			ratio={data?.quota.ratio ?? 0}
			color="vault"
		/>

		{#if app.uploadProgress}
			<div class="upload-prog">
				<MeterBar
					label={`Uploading: ${app.uploadProgress.file_name}`}
					valueText={`${Math.round(app.uploadProgress.ratio * 100)}%`}
					ratio={app.uploadProgress.ratio}
					color="accent"
				/>
			</div>
		{/if}

		<div class="upload-grid">
			<button
				class="dropzone"
				class:drag-over={isDragOver}
				onclick={handleBrowseFiles}
			>
				<div class="dz-row">
					<Icon name="upload" size={18} color="var(--vault)" />
					<strong>{t('drop_files_here', app.isEnglish)}</strong>
				</div>
				<span>{t('drop_files_sub', app.isEnglish)}</span>
			</button>

			<div class="path-upload">
				<label for="v-up">{t('upload_local_path', app.isEnglish)}</label>
				<div class="path-row">
					<div class="input-box mono" style="flex: 1;">
						<Icon name="folder_open" size={15} color="var(--soft)" />
						<input
							id="v-up"
							type="text"
							bind:value={uploadPath}
							placeholder="/home/user/Music/track.flac"
							onkeydown={(e) => e.key === 'Enter' && uploadPaths([uploadPath])}
						/>
					</div>
					<button class="btn-secondary" onclick={handleBrowseFiles}>
						{t('browse_file', app.isEnglish)}
					</button>
					<button class="btn-primary" onclick={() => uploadPaths([uploadPath])}>
						<Icon name="upload" size={15} color="var(--on-primary)" />
						{t('upload', app.isEnglish)}
					</button>
				</div>
				<small>{t('upload_progress_hint', app.isEnglish)}</small>
			</div>
		</div>
	</div>

	<!-- Manage Vault Card -->
	<div class="surface-card manage-card">
		<div class="manage-head">
			<div class="quota-title">
				<strong>{t('manage_vault', app.isEnglish)}</strong>
				<span class="pill">{data?.quota.track_count ?? 0} {t('files', app.isEnglish)}</span>
			</div>
			<div class="head-actions">
				<button
					class="btn-secondary"
					onclick={async () => {
						app.vaultData = await invoke<VaultDataDto>('select_all_vault');
					}}
				>
					<Icon name="check_circle" size={15} />
					{t('select_all', app.isEnglish)}
				</button>
				<button
					class="btn-secondary destructive"
					onclick={async () => {
						try {
							app.vaultData = await invoke<VaultDataDto>('delete_vault_tracks', {});
						} catch (err) {
							app.showToast(String(err));
						}
					}}
				>
					<Icon name="delete" size={15} />
					{t('delete_selected', app.isEnglish)}
				</button>
			</div>
		</div>

		<div class="manage-grid">
			<!-- Left tree -->
			<div class="tree-col">
				<div class="tree-toolbar">
					<div class="view-chips">
						<span class="grp-label">{t('view', app.isEnglish)}</span>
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
							class:active={data?.group_mode === 'file'}
							onclick={() => setMode('file')}
						>
							File
						</button>
					</div>
					<div class="input-box" style="width: 230px; height: 34px;">
						<Icon name="search" size={14} color="var(--soft)" />
						<input
							type="text"
							bind:value={search}
							placeholder={t('search_artists_ph', app.isEnglish)}
							oninput={handleSearch}
						/>
					</div>
				</div>

				<div class="tree-list">
					{#if !data || data.group_rows.length === 0}
						<p class="empty">
							{app.isEnglish
								? 'No tracks in Personal Vault yet.'
								: 'Belum ada lagu di Vault Pribadi.'}
						</p>
					{:else}
						{#each pagedVaultRows as row}
							{#if row.kind === 'artist'}
								<div
									class="tree-row artist"
									class:expanded={row.expanded}
									class:selected={row.selected}
									role="button"
									tabindex="0"
									onclick={() => toggleGroup('artist', row.key)}
									onkeydown={(e) => {
										if (e.key === 'Enter' || e.key === ' ') {
											e.preventDefault();
											toggleGroup('artist', row.key);
										}
									}}
								>
									<button
										type="button"
										class="checkbox"
										class:checked={row.selected || row.partial_selected}
										title={app.isEnglish ? 'Select all tracks by artist' : 'Pilih semua lagu artis ini'}
										onclick={async (e) => {
											e.stopPropagation();
											app.vaultData = await invoke<VaultDataDto>('toggle_vault_group_select', {
												kind: 'artist',
												key: row.key
											});
										}}
										aria-label="Select artist"
									>
										{#if row.selected}
											<Icon name="check" size={11} color="var(--on-primary)" />
										{:else if row.partial_selected}
											<span class="chk-dash"></span>
										{/if}
									</button>
									<span class="t-icon"><Icon name="person" size={16} /></span>
									<span class="t-meta">
										<strong>{row.title}</strong>
										<small>{row.subtitle}</small>
									</span>
									<span class="t-toggle" class:expanded={row.expanded}>
										{row.expanded ? '−' : '+'}
									</span>
								</div>
							{:else if row.kind === 'album'}
								{@const img = coverUrl(row.cover_hash, 128)}
								<div
									class="tree-row album"
									class:expanded={row.expanded}
									class:selected={row.selected}
									role="button"
									tabindex="0"
									onclick={() => toggleGroup('album', row.key)}
									onkeydown={(e) => {
										if (e.key === 'Enter' || e.key === ' ') {
											e.preventDefault();
											toggleGroup('album', row.key);
										}
									}}
								>
									<button
										type="button"
										class="checkbox"
										class:checked={row.selected || row.partial_selected}
										title={app.isEnglish ? 'Select all tracks in album' : 'Pilih semua lagu dalam album ini'}
										onclick={async (e) => {
											e.stopPropagation();
											app.vaultData = await invoke<VaultDataDto>('toggle_vault_group_select', {
												kind: 'album',
												key: row.key
											});
										}}
										aria-label="Select album"
									>
										{#if row.selected}
											<Icon name="check" size={11} color="var(--on-primary)" />
										{:else if row.partial_selected}
											<span class="chk-dash"></span>
										{/if}
									</button>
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
									<span class="t-toggle" class:expanded={row.expanded}>
										{row.expanded ? '−' : '+'}
									</span>
								</div>
							{:else}
								<div
									class="tree-row track"
									class:selected={row.selected}
									role="button"
									tabindex="0"
									onclick={() => toggleSelect(row.track_id, row.title, row.subtitle, row.visibility)}
									onkeydown={(e) =>
										e.key === 'Enter' &&
										toggleSelect(row.track_id, row.title, row.subtitle, row.visibility)}
								>
									<span class="checkbox" class:checked={row.selected}>
										{#if row.selected}
											<Icon name="check" size={11} color="var(--on-primary)" />
										{/if}
									</span>
									<span class="t-meta">
										<strong>{row.title}</strong>
										<small>{row.subtitle}</small>
									</span>
									{#if row.badge}
										<span class="pill" class:vault={row.badge_kind === 'vault'} class:accent={row.badge_kind === 'accent'}>
											{row.badge}
										</span>
									{/if}
									<button
										class="tactile-round subtle"
										style="width: 26px; height: 26px;"
										onclick={async (e) => {
											e.stopPropagation();
											try {
												app.vaultData = await invoke<VaultDataDto>('delete_vault_tracks', {
													trackIds: [row.track_id]
												});
											} catch (err) {
												app.showToast(String(err));
											}
										}}
										aria-label="Delete track"
									>
										<Icon name="delete" size={14} />
									</button>
								</div>
							{/if}
						{/each}
					{/if}
				</div>
				<PaginationBar
					page={vaultPage}
					total={allVaultRows.length}
					pageSize={VAULT_PAGE_SIZE}
					onchange={(p) => (vaultPage = p)}
				/>
			</div>

			<!-- Right metadata editor -->
			<div class="meta-panel surface-card recessed">
				<div class="meta-head">
					<strong>{t('edit_metadata', app.isEnglish)}</strong>
					<span class="pill" class:vault={visibility !== 'private'}>
						{visibility === 'public_download'
							? t('public_download', app.isEnglish)
							: visibility === 'public_stream'
								? t('public_stream', app.isEnglish)
								: t('private', app.isEnglish)}
					</span>
				</div>

				<div class="field">
					<label for="m-title">{t('title', app.isEnglish)}</label>
					<div class="input-box">
						<input id="m-title" type="text" bind:value={metaTitle} placeholder="I Wanna Be Yours" />
					</div>
				</div>

				<div class="two-fields">
					<div class="field">
						<label for="m-artist">{t('artist', app.isEnglish)}</label>
						<div class="input-box">
							<input id="m-artist" type="text" bind:value={metaArtist} placeholder="Arctic Monkeys" />
						</div>
					</div>
					<div class="field">
						<label for="m-album">Album</label>
						<div class="input-box">
							<input id="m-album" type="text" bind:value={metaAlbum} placeholder="AM" />
						</div>
					</div>
				</div>

				<div class="field">
					<span>{t('visibility', app.isEnglish)}</span>
					<div class="vis-chips">
						<button
							class="chip"
							class:active={visibility === 'private'}
							onclick={() => handleVisibility('private')}
						>
							{t('private', app.isEnglish)}
						</button>
						<button
							class="chip"
							class:active={visibility === 'public_stream'}
							onclick={() => handleVisibility('public_stream')}
						>
							{t('public_stream', app.isEnglish)}
						</button>
						<button
							class="chip"
							class:active={visibility === 'public_download'}
							onclick={() => handleVisibility('public_download')}
						>
							{t('public_download', app.isEnglish)}
						</button>
					</div>
				</div>

				<div>
					<button class="btn-primary" onclick={handleSaveMeta}>
						<Icon name="check" size={15} color="var(--on-primary)" />
						{t('save_metadata', app.isEnglish)}
					</button>
				</div>

				<p class="hint">{t('metadata_local_hint', app.isEnglish)}</p>
			</div>
		</div>
	</div>
</div>

<style>
	.page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 28px 34px 104px;
		display: flex;
		flex-direction: column;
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
	.quota-card {
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.quota-head,
	.manage-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.quota-title {
		display: flex;
		align-items: center;
		gap: 10px;
		font-size: 15px;
	}
	.quota-val {
		font-size: 12px;
		font-weight: 600;
		color: var(--vault);
	}
	.upload-grid {
		display: grid;
		grid-template-columns: minmax(0, 1.45fr) minmax(0, 1fr);
		gap: 16px;
		align-items: center;
	}
	.dropzone {
		height: 88px;
		padding: 0 20px;
		border-radius: 16px;
		background: var(--lowest);
		border: 1.5px dashed var(--vault-border);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 4px;
		transition: all 160ms var(--ease-out);
	}
	.dropzone:hover,
	.dropzone.drag-over {
		background: var(--vault-soft);
		border-color: var(--vault);
	}
	.dz-row {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: 13px;
		color: var(--ink);
	}
	.dropzone span {
		font-size: 11.5px;
		color: var(--soft);
	}
	.path-upload {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.path-upload label {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
	}
	.path-row {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.path-upload small {
		font-size: 10.5px;
		color: var(--soft);
	}
	.manage-card {
		flex: 0 0 auto;
		min-height: 360px;
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		overflow: hidden;
	}
	.manage-grid {
		min-height: 0;
		display: grid;
		grid-template-columns: minmax(0, 1.55fr) minmax(320px, 1fr);
		gap: 20px;
		align-items: start;
	}
	.tree-col {
		display: flex;
		flex-direction: column;
		gap: 10px;
		min-width: 0;
		min-height: 0;
	}
	.tree-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
	}
	.view-chips {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.grp-label {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
	}
	.tree-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: 410px;
		overflow-y: auto;
		padding: 2px 6px 10px 2px;
	}
	.tree-row {
		min-height: 46px;
		padding: 6px 10px;
		border-radius: 13px;
		border: 1px solid var(--border-soft);
		display: flex;
		align-items: center;
		gap: 10px;
		text-align: left;
		transition: background 140ms, border-color 140ms;
	}
	.tree-row:hover {
		background: var(--low);
	}
	.tree-row.expanded,
	.tree-row.selected {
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
		cursor: pointer;
	}
	.tree-row.track.selected {
		border-color: var(--accent-border);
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
	.tree-row.expanded .t-icon {
		background: var(--accent-soft);
		border-color: var(--accent-border);
		color: var(--accent);
	}
	.t-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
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
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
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
		font-weight: 600;
		color: var(--soft);
	}
	.t-toggle.expanded {
		background: var(--base);
		border-color: var(--accent-border);
		color: var(--accent);
	}
	.checkbox {
		width: 18px;
		height: 18px;
		border-radius: 6px;
		background: var(--lowest);
		border: 1px solid var(--border-solid);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.checkbox.checked {
		background: var(--accent);
		border-color: var(--accent);
	}
	.chk-dash {
		width: 8px;
		height: 2px;
		border-radius: 1px;
		background: var(--on-primary);
	}
	.meta-panel {
		padding: 18px;
		border-radius: 18px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.meta-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		font-size: 14px;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.field label,
	.field span {
		font-size: 12px;
		font-weight: 600;
		color: var(--soft);
	}
	.two-fields {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px;
	}
	.vis-chips {
		display: flex;
		gap: 6px;
		flex-wrap: wrap;
	}
	.hint,
	.empty {
		font-size: 11.5px;
		color: var(--soft);
	}
</style>
