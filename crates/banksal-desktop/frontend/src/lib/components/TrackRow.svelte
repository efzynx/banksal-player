<script lang="ts">
	import Icon from './Icon.svelte';
	import EqualizerBars from './EqualizerBars.svelte';
	import { coverUrl } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import type { TrackDto } from '$lib/types/ipc';

	interface Props {
		item: TrackDto;
		showCover?: boolean;
		showActions?: boolean;
		onPlay: () => void;
		onFav?: () => void;
		onCache?: () => void;
		onInspect?: () => void;
	}
	let {
		item,
		showCover = true,
		showActions = true,
		onPlay,
		onFav,
		onCache,
		onInspect
	}: Props = $props();

	let imgSrc = $derived(showCover ? coverUrl(item.cover_hash, 128) : null);
	let numStr = $derived(`${item.index < 9 ? '0' : ''}${item.index + 1}.`);
	let isActive = $derived(item.active || app.isCurrentTrack(item.id));
	let dlRatio = $derived(app.downloadingTracks[item.id]);
	let isDownloading = $derived(dlRatio !== undefined);
	let downloadBlocked = $derived(item.can_download === false && !item.cached && !isDownloading);
</script>

<div
	class="track-row"
	class:active={isActive}
	role="button"
	tabindex="0"
	onclick={onPlay}
	onkeydown={(e) => e.key === 'Enter' && onPlay()}
>
	<span class="num">
		{#if isActive}
			<EqualizerBars playing={app.playback.playing} size={14} />
		{:else}
			{numStr}
		{/if}
	</span>

	{#if showCover}
		<div class="thumb">
			{#if imgSrc}
				<img src={imgSrc} alt={item.title} loading="lazy" decoding="async" />
			{:else}
				<Icon
					name="album"
					size={17}
					color={item.scope === 'personal' ? 'var(--vault)' : 'var(--accent)'}
				/>
			{/if}
		</div>
	{/if}

	<div class="meta">
		<div class="title">{item.title}</div>
		<div class="sub">
			{item.artist}{item.album ? ` · ${item.album}` : ''}
		</div>
		{#if item.credit}
			<div class="credit">{item.credit}</div>
		{/if}
	</div>

	{#if item.spec}
		<span
			class="spec"
			class:hires={item.is_hi_res}
			class:vault={item.scope === 'personal'}
		>
			{item.spec}
		</span>
	{/if}

	{#if showActions}
		<div class="actions">
			{#if onFav}
				<button
					class="tactile-round subtle"
					class:active={item.favorite}
					style="width: 30px; height: 30px;"
					onclick={(e) => {
						e.stopPropagation();
						onFav?.();
					}}
					aria-label="Favorite"
				>
					<Icon name={item.favorite ? 'favorite' : 'favorite_border'} size={15} />
				</button>
			{/if}
			{#if onCache}
				<button
					class="tactile-round subtle"
					class:active={item.cached || isDownloading}
					class:dl-blocked={downloadBlocked}
					disabled={downloadBlocked}
					style="width: {isDownloading ? '44px' : '30px'}; height: 30px;"
					title={downloadBlocked
						? item.is_stream_only
							? app.isEnglish
								? 'Stream-only track — download disabled'
								: 'Lagu khusus stream — unduhan tidak diizinkan'
							: app.isEnglish
								? 'Downloads not permitted for this track'
								: 'Unduhan tidak diizinkan untuk lagu ini'
						: isDownloading
							? app.isEnglish
								? 'Click to cancel download'
								: 'Klik untuk membatalkan unduhan'
							: item.cached
								? app.isEnglish
									? 'Remove offline copy'
									: 'Hapus salinan offline'
								: app.isEnglish
									? 'Download for offline'
									: 'Unduh untuk offline'}
					onclick={(e) => {
						e.stopPropagation();
						if (!downloadBlocked) onCache?.();
					}}
					aria-label="Offline cache"
				>
					{#if isDownloading}
						<span class="dl-mini-pct">{Math.round((dlRatio ?? 0) * 100)}%</span>
					{:else if downloadBlocked}
						<Icon name="lock" size={13} color="var(--placeholder)" />
					{:else}
						<Icon name={item.cached ? 'offline_pin' : 'download'} size={15} />
					{/if}
				</button>
			{/if}
			{#if onInspect}
				<button
					class="tactile-round subtle"
					style="width: 30px; height: 30px;"
					onclick={(e) => {
						e.stopPropagation();
						onInspect?.();
					}}
					aria-label="Inspect metadata"
				>
					<Icon name="info" size={15} />
				</button>
			{/if}
		</div>
	{/if}

	<span class="dur">{item.duration_str}</span>
</div>

<style>
	.track-row {
		min-height: 56px;
		padding: 7px 14px;
		border-radius: 14px;
		border: 1px solid transparent;
		display: flex;
		align-items: center;
		gap: 12px;
		cursor: pointer;
		transition: background 140ms var(--ease-out), border-color 140ms var(--ease-out);
	}
	.track-row:hover {
		background: var(--low);
	}
	.track-row.active {
		background: var(--base);
		border-color: var(--accent-border);
	}
	.num {
		width: 26px;
		flex-shrink: 0;
		font-size: 12px;
		font-weight: 600;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.track-row.active .thumb {
		border-color: var(--accent-border);
		box-shadow: 0 0 0 2px var(--accent-soft);
	}
	.track-row.active .num,
	.track-row.active .title,
	.track-row.active .dur {
		color: var(--accent);
	}
	.thumb {
		width: 38px;
		height: 38px;
		border-radius: 10px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
		flex-shrink: 0;
	}
	.thumb img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
		text-align: left;
	}
	.title {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.sub {
		font-size: 11.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.credit {
		font-size: 10px;
		font-weight: 700;
		color: var(--vault);
	}
	.spec {
		font-size: 11px;
		font-weight: 600;
		color: var(--soft);
		white-space: nowrap;
		flex-shrink: 0;
	}
	.spec.hires {
		color: var(--accent);
	}
	.spec.vault {
		color: var(--vault);
	}
	.actions {
		display: flex;
		align-items: center;
		gap: 3px;
		flex-shrink: 0;
	}
	.dl-mini-pct {
		font-size: 10px;
		font-weight: 700;
		color: var(--vault);
		font-variant-numeric: tabular-nums;
	}
	.dl-blocked {
		opacity: 0.42;
		cursor: not-allowed;
	}
	.dur {
		width: 44px;
		text-align: right;
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
		flex-shrink: 0;
	}
</style>
