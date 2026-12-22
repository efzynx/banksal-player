<script lang="ts">
	import Icon from './Icon.svelte';
	import EqualizerBars from './EqualizerBars.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let queuePlaylistName = $state('');
	let dragFromIdx = $state<number | null>(null);
	let dragOverIdx = $state<number | null>(null);
	let listEl: HTMLDivElement | undefined = $state();

	// Auto-center active playing track whenever drawer opens or active queue item changes
	$effect(() => {
		const open = app.showInspector && !app.nowOpen;
		const qIdx = app.playback.queue_index;
		const curId = app.playback.current_track?.id;
		void qIdx;
		void curId;
		if (!open || !listEl) return;
		requestAnimationFrame(() => {
			const activeEl = listEl?.querySelector('[data-queue-active="true"]') as HTMLElement | null;
			activeEl?.scrollIntoView({
				behavior: app.reduceMotion ? 'auto' : 'smooth',
				block: 'center'
			});
		});
	});

	async function saveQueueAsPlaylist() {
		if (!queuePlaylistName.trim()) return;
		try {
			await invoke('save_queue_playlist', { name: queuePlaylistName });
			queuePlaylistName = '';
		} catch (err) {
			app.showToast(String(err));
		}
	}

	function handleQueueDrop(toIdx: number) {
		if (dragFromIdx !== null && dragFromIdx !== toIdx) {
			void invoke('queue_move', { from: dragFromIdx, to: toIdx });
		}
		dragFromIdx = null;
		dragOverIdx = null;
	}
</script>

{#if app.showInspector && !app.nowOpen}
	<aside class="inspector">
		<div class="insp-head">
			<div class="insp-title">
				<strong>{t('queue', app.isEnglish)}</strong>
				<span class="pill">{app.playback.queue.length}</span>
			</div>
			<button
				class="tactile-round"
				style="width: 28px; height: 28px;"
				onclick={() => (app.showInspector = false)}
				aria-label="Close queue"
			>
				<Icon name="close" size={14} />
			</button>
		</div>

		<div class="divider"></div>

		<div bind:this={listEl} class="insp-list">
			{#if app.playback.queue.length === 0}
				<p class="empty">{t('queue_empty', app.isEnglish)}</p>
			{:else}
				{#each app.playback.queue as trk, idx}
					{@const qImg = coverUrl(trk.cover_hash, 128)}
					<div
						data-queue-active={trk.active ? 'true' : undefined}
						class="q-row"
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
						<span class="q-num">
							{#if trk.active}
								<EqualizerBars playing={app.playback.playing} size={13} />
							{:else}
								{idx + 1}.
							{/if}
						</span>
						<div class="q-art">
							{#if qImg}
								<img src={qImg} alt={trk.title} loading="lazy" decoding="async" />
							{:else}
								<Icon name="album" size={15} color="var(--accent)" />
							{/if}
						</div>
						<div class="q-meta">
							<div class="q-title">{trk.title}</div>
							<div class="q-artist">{trk.artist}</div>
						</div>
						<span class="q-dur">{trk.duration_str}</span>
						{#if !trk.active}
							<div class="q-hover-actions">
								<button
									class="tactile-round subtle"
									style="width: 22px; height: 22px;"
									disabled={idx === 0}
									onclick={(e) => {
										e.stopPropagation();
										if (idx > 0) void invoke('queue_move', { from: idx, to: idx - 1 });
									}}
									title={app.isEnglish ? 'Move up' : 'Naikkan'}
									aria-label="Move up"
								>
									<Icon name="expand_less" size={15} />
								</button>
								<button
									class="tactile-round subtle"
									style="width: 22px; height: 22px;"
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
									<Icon name="expand_more" size={15} />
								</button>
								<button
									class="tactile-round subtle"
									style="width: 22px; height: 22px;"
									onclick={(e) => {
										e.stopPropagation();
										void invoke('queue_remove', { index: idx });
									}}
									title={app.isEnglish ? 'Remove from queue' : 'Hapus dari antrean'}
									aria-label="Remove"
								>
									<Icon name="close" size={13} />
								</button>
							</div>
						{/if}
					</div>
				{/each}
			{/if}
		</div>

		<div class="divider"></div>

		<div class="insp-footer">
			<div class="save-row">
				<div class="input-box" style="height: 32px; flex: 1;">
					<input
						type="text"
						bind:value={queuePlaylistName}
						placeholder={t('save_queue_ph', app.isEnglish)}
						onkeydown={(e) => e.key === 'Enter' && saveQueueAsPlaylist()}
					/>
				</div>
				<button class="chip" onclick={saveQueueAsPlaylist}>
					{t('save', app.isEnglish)}
				</button>
				<button
					class="tactile-round"
					style="width: 28px; height: 28px;"
					onclick={() => invoke('queue_clear_upcoming')}
					title={app.isEnglish ? 'Clear upcoming' : 'Bersihkan antrean berikutnya'}
					aria-label="Clear upcoming"
				>
					<Icon name="delete" size={14} />
				</button>
			</div>
			<div class="dac-foot">Output · {app.pipeline.active_output_label}</div>
		</div>
	</aside>
{/if}

<style>
	.inspector {
		width: 320px;
		flex-shrink: 0;
		height: 100%;
		background: var(--surface);
		border-left: 1px solid var(--border);
		padding: 18px 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		z-index: 20;
		animation: slideInRight 180ms var(--ease-out);
	}
	:global([data-neumorphism="true"]) .inspector {
		box-shadow: -6px 0 22px var(--neu-raise-shadow);
	}
	.insp-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.insp-title {
		display: flex;
		align-items: center;
		gap: 8px;
		font-size: 16px;
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.insp-list {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.q-row {
		padding: 6px 8px;
		border-radius: 12px;
		border: 1px solid transparent;
		display: flex;
		align-items: center;
		gap: 8px;
		cursor: pointer;
		position: relative;
		transition: background 140ms, border-color 140ms;
	}
	.q-row:hover {
		background: var(--low);
	}
	.q-row.active {
		background: var(--base);
		border-color: var(--accent-border);
	}
	.q-row.drag-over {
		border-top-color: var(--accent);
		background: var(--high);
	}
	.q-num {
		width: 20px;
		font-size: 11px;
		font-weight: 600;
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.q-art {
		width: 34px;
		height: 34px;
		border-radius: 8px;
		background: var(--high);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.q-art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.q-meta {
		flex: 1;
		min-width: 0;
	}
	.q-title {
		font-size: 12.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.q-row.active .q-title {
		color: var(--accent);
	}
	.q-artist {
		font-size: 10.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.q-dur {
		font-size: 10.5px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}
	.q-hover-actions {
		display: none;
		align-items: center;
		gap: 2px;
	}
	.q-row:hover .q-dur {
		display: none;
	}
	.q-row:hover .q-hover-actions {
		display: flex;
	}
	.insp-footer {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.save-row {
		display: flex;
		align-items: center;
		gap: 6px;
	}
	.dac-foot {
		font-size: 10.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.empty {
		font-size: 12.5px;
		color: var(--soft);
		padding: 12px 4px;
	}

	@keyframes slideInRight {
		from {
			opacity: 0;
			transform: translateX(18px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}
</style>
