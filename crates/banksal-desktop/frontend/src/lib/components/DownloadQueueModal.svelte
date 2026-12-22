<script lang="ts">
	import Icon from './Icon.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import type { DownloadQueueItemDto } from '$lib/types/ipc';

	let panelEl: HTMLDivElement | undefined = $state();
	let popupStyle = $state('');

	function updatePopupPosition() {
		if (typeof document === 'undefined' || typeof window === 'undefined') return;
		const trigger = document.querySelector('[data-download-trigger]') as HTMLElement | null;
		if (!trigger) {
			const fallbackLeft = app.sidebarExpanded ? 240 : 84;
			popupStyle = `left:${fallbackLeft}px; bottom:180px;`;
			return;
		}
		const rect = trigger.getBoundingClientRect();
		const left = Math.round(rect.right + 12);
		const maxH = Math.min(520, window.innerHeight - 96);
		// Align popup bottom edge with the download trigger's bottom edge (and clamp inside viewport)
		const rawBottom = Math.round(window.innerHeight - rect.bottom);
		const clampedBottom = Math.max(16, Math.min(rawBottom, window.innerHeight - 54 - 160));
		const availAbove = Math.max(160, Math.min(maxH, window.innerHeight - clampedBottom - 54));
		popupStyle = `left:${left}px; bottom:${clampedBottom}px; max-height:${availAbove}px;`;
	}

	$effect(() => {
		if (app.downloadPopupOpen) {
			void app.sidebarExpanded;
			void app.downloadQueue.length;
			updatePopupPosition();
			const timer = setTimeout(updatePopupPosition, 230);
			return () => clearTimeout(timer);
		}
	});

	let activeCount = $derived(
		app.downloadQueue.filter((j) => j.status === 'downloading' || j.status === 'queued').length
	);
	let finishedCount = $derived(
		app.downloadQueue.filter(
			(j) => j.status === 'done' || j.status === 'failed' || j.status === 'cancelled'
		).length
	);

	function fmtMb(bytes: number): string {
		if (bytes <= 0) return '0.0 MB';
		return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
	}

	async function handleCancel(trackId: string) {
		const jobs = await invoke<DownloadQueueItemDto[]>('cancel_download', { trackId });
		app.applyDownloadQueue(jobs);
	}

	async function handleCancelAll() {
		const jobs = await invoke<DownloadQueueItemDto[]>('cancel_all_downloads');
		app.applyDownloadQueue(jobs);
	}

	async function handleRetry(trackId: string) {
		try {
			const jobs = await invoke<DownloadQueueItemDto[]>('retry_download', { trackId });
			app.applyDownloadQueue(jobs);
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleRemove(trackId: string) {
		const jobs = await invoke<DownloadQueueItemDto[]>('remove_download_item', { trackId });
		app.applyDownloadQueue(jobs);
	}

	async function handleClearFinished() {
		const jobs = await invoke<DownloadQueueItemDto[]>('clear_finished_downloads');
		app.applyDownloadQueue(jobs);
	}

	function handleWindowPointerDown(e: PointerEvent) {
		if (!app.downloadPopupOpen) return;
		const target = e.target as HTMLElement | null;
		if (!target) return;
		if (panelEl?.contains(target)) return;
		if (target.closest('[data-download-trigger]')) return;
		app.downloadPopupOpen = false;
	}

	function handleWindowKeydown(e: KeyboardEvent) {
		if (app.downloadPopupOpen && e.key === 'Escape') {
			app.downloadPopupOpen = false;
		}
	}
</script>

<svelte:window
	onpointerdown={handleWindowPointerDown}
	onkeydown={handleWindowKeydown}
	onresize={() => app.downloadPopupOpen && updatePopupPosition()}
/>

{#if app.downloadPopupOpen}
	<div
		bind:this={panelEl}
		class="dl-popup surface-card"
		style={popupStyle}
		role="dialog"
		aria-label={app.isEnglish ? 'Download queue' : 'Antrean unduhan'}
	>
		<div class="pop-head">
			<div class="pop-title">
				<Icon name="download" size={16} color="var(--vault)" />
				<strong>{app.isEnglish ? 'Downloads' : 'Antrean Unduhan'}</strong>
				<span class="pill vault">{app.downloadQueue.length}</span>
			</div>
			<div class="pop-actions">
				{#if activeCount > 0}
					<button class="mini-btn destructive" onclick={handleCancelAll}>
						{app.isEnglish ? 'Cancel all' : 'Batal semua'}
					</button>
				{/if}
				{#if finishedCount > 0}
					<button class="mini-btn" onclick={handleClearFinished}>
						{app.isEnglish ? 'Clear' : 'Bersihkan'}
					</button>
				{/if}
				<button
					class="tactile-round subtle"
					style="width: 28px; height: 28px;"
					onclick={() => (app.downloadPopupOpen = false)}
					aria-label="Close"
				>
					<Icon name="close" size={14} />
				</button>
			</div>
		</div>

		<div class="divider"></div>

		<div class="pop-list">
			{#if app.downloadQueue.length === 0}
				<p class="empty">
					{app.isEnglish ? 'No active downloads.' : 'Tidak ada antrean unduhan.'}
				</p>
			{:else}
				{#each app.downloadQueue as job (job.track_id)}
					{@const img = coverUrl(job.cover_hash, 128)}
					{@const pct = Math.round(job.ratio * 100)}
					<div
						class="job-row"
						class:active={job.status === 'downloading'}
						class:failed={job.status === 'failed'}
					>
						<div class="job-top">
							<span class="job-art">
								{#if img}
									<img src={img} alt={job.title} loading="lazy" />
								{:else}
									<Icon name="album" size={15} color="var(--vault)" />
								{/if}
							</span>
							<div class="job-meta">
								<strong>{job.title}</strong>
								<small class:err={job.status === 'failed'}>
									{#if job.status === 'downloading'}
										{fmtMb(job.downloaded_bytes)} / {job.total_bytes > 0 ? fmtMb(job.total_bytes) : '—'} · {pct}%
									{:else if job.status === 'queued'}
										{job.artist} · {app.isEnglish ? 'Queued' : 'Menunggu'}
									{:else if job.status === 'done'}
										{job.artist} · {app.isEnglish ? 'Saved offline' : 'Tersimpan offline'}
									{:else if job.status === 'cancelled'}
										{job.artist} · {app.isEnglish ? 'Cancelled' : 'Dibatalkan'}
									{:else}
										{job.error || (app.isEnglish ? 'Download failed' : 'Unduhan gagal')}
									{/if}
								</small>
							</div>
							<div class="job-btns">
								{#if job.status === 'downloading' || job.status === 'queued'}
									<button
										class="icon-act danger"
										onclick={() => handleCancel(job.track_id)}
										title={app.isEnglish ? 'Cancel download' : 'Batalkan unduhan'}
										aria-label="Cancel download"
									>
										<Icon name="close" size={14} />
									</button>
								{:else if job.status === 'failed' || job.status === 'cancelled'}
									<button
										class="icon-act retry"
										onclick={() => handleRetry(job.track_id)}
										title={app.isEnglish ? 'Retry download' : 'Coba lagi'}
										aria-label="Retry download"
									>
										<Icon name="refresh" size={14} />
									</button>
									<button
										class="icon-act"
										onclick={() => handleRemove(job.track_id)}
										title={app.isEnglish ? 'Remove from list' : 'Hapus dari daftar'}
										aria-label="Remove item"
									>
										<Icon name="delete" size={14} />
									</button>
								{:else}
									<span class="done-ico">
										<Icon name="check_circle" size={15} color="var(--vault)" />
									</span>
									<button
										class="icon-act"
										onclick={() => handleRemove(job.track_id)}
										title={app.isEnglish ? 'Remove from list' : 'Hapus dari daftar'}
										aria-label="Remove item"
									>
										<Icon name="close" size={13} />
									</button>
								{/if}
							</div>
						</div>

						{#if job.status === 'downloading' || job.status === 'queued'}
							<div class="job-bar">
								{#if job.status === 'downloading' && pct > 0}
									<div class="job-fill" style="width: {pct}%;"></div>
								{/if}
							</div>
						{/if}
					</div>
				{/each}
			{/if}
		</div>
	</div>
{/if}

<style>
	.dl-popup {
		position: fixed;
		width: min(400px, calc(100vw - 108px));
		padding: 14px;
		border-radius: 18px;
		background: var(--glass-strong);
		backdrop-filter: blur(22px);
		-webkit-backdrop-filter: blur(22px);
		border: 1px solid var(--border-solid);
		display: flex;
		flex-direction: column;
		gap: 10px;
		z-index: 130;
		transition: left 220ms var(--ease-out), bottom 160ms var(--ease-out);
		animation: popIn 160ms var(--ease-out) both;
	}
	.pop-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.pop-title {
		display: flex;
		align-items: center;
		gap: 7px;
		font-size: 13.5px;
	}
	.pop-actions {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.mini-btn {
		height: 26px;
		padding: 0 9px;
		border-radius: 8px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--ink);
		font-size: 11px;
		font-weight: 600;
		transition: all 130ms;
	}
	.mini-btn:hover {
		background: var(--high);
	}
	.mini-btn.destructive {
		background: linear-gradient(135deg, #d93f52 0%, #b4283a 100%);
		border-color: rgba(255, 130, 145, 0.35);
		color: #ffffff;
	}
	.mini-btn.destructive:hover {
		filter: brightness(1.08);
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.pop-list {
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding-right: 2px;
	}
	.empty {
		font-size: 12px;
		color: var(--soft);
		padding: 16px 4px;
		text-align: center;
	}
	.job-row {
		padding: 9px 10px;
		border-radius: 12px;
		background: var(--low);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 7px;
	}
	.job-row.active {
		border-color: var(--vault-border);
	}
	.job-row.failed {
		border-color: rgba(248, 113, 113, 0.45);
	}
	.job-top {
		display: flex;
		align-items: center;
		gap: 9px;
	}
	.job-art {
		width: 34px;
		height: 34px;
		border-radius: 9px;
		background: var(--base);
		border: 1px solid var(--border);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.job-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.job-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 1px;
	}
	.job-meta strong {
		font-size: 12.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.job-meta small {
		font-size: 10.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.job-meta small.err {
		color: var(--error);
	}
	.job-btns {
		display: flex;
		align-items: center;
		gap: 4px;
		flex-shrink: 0;
	}
	.done-ico {
		display: inline-flex;
		padding: 0 2px;
	}
	.icon-act {
		width: 26px;
		height: 26px;
		border-radius: 8px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		transition: all 130ms;
	}
	.icon-act:hover {
		background: var(--high);
		color: var(--ink);
	}
	.icon-act.danger:hover {
		background: #d93f52;
		border-color: #d93f52;
		color: #ffffff;
	}
	.icon-act.retry {
		color: var(--accent);
		border-color: var(--accent-border);
	}
	.icon-act.retry:hover {
		background: var(--accent-soft);
	}
	.job-bar {
		height: 4px;
		border-radius: 999px;
		background: var(--lowest);
		overflow: hidden;
	}
	.job-fill {
		height: 100%;
		border-radius: 999px;
		background: var(--vault);
		transition: width 120ms linear;
	}

	@keyframes popIn {
		from {
			opacity: 0;
			transform: translateX(-8px) scale(0.98);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}
</style>
