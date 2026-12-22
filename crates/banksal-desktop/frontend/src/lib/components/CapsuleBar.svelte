<script lang="ts">
	import Icon from './Icon.svelte';
	import { coverUrl, invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let cur = $derived(app.playback.current_track);
	let imgSrc = $derived(coverUrl(cur?.cover_hash, 128));
	let title = $derived(cur?.title || t('select_track', app.isEnglish));
	let subtitle = $derived(
		cur
			? `${cur.artist}${cur.album ? ' · ' + cur.album : ''}`
			: t('queue_ready', app.isEnglish)
	);
	let inspectorOpen = $derived(app.showInspector && !app.nowOpen);
</script>

<div
	class="capsule-wrap"
	class:with-inspector={inspectorOpen}
	class:sidebar-expanded={app.sidebarExpanded}
>
	<div class="capsule">
		<button class="track-info" onclick={() => app.openNowPlaying()}>
			<div class="art">
				{#if imgSrc}
					<img src={imgSrc} alt={title} loading="lazy" decoding="async" />
				{:else}
					<Icon name="album" size={20} color="var(--accent)" />
				{/if}
			</div>
			<div class="meta">
				<div class="title">{title}</div>
				<div class="sub">{subtitle}</div>
			</div>
		</button>

		<div class="controls">
			<button
				class="tactile-round"
				style="width: 34px; height: 34px;"
				onclick={() => invoke('prev_track')}
				aria-label="Previous"
			>
				<Icon name="skip_previous" size={17} />
			</button>
			<button
				class="tactile-round primary"
				style="width: 42px; height: 42px;"
				onclick={() => invoke('toggle_play')}
				aria-label="Play or Pause"
			>
				{#if app.playback.buffering}
					<svg class="btn-spinner" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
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
						size={20}
						color="var(--on-primary)"
					/>
				{/if}
			</button>
			<button
				class="tactile-round"
				style="width: 34px; height: 34px;"
				onclick={() => invoke('next_track')}
				aria-label="Next"
			>
				<Icon name="skip_next" size={17} />
			</button>
		</div>

		<div class="right">
			<span class="time">{app.playback.time_elapsed} / {app.playback.time_total}</span>
			<button
				class="tactile-round"
				class:active={app.showInspector}
				style="width: 34px; height: 34px;"
				onclick={() => (app.showInspector = !app.showInspector)}
				title={t('queue', app.isEnglish)}
				aria-label="Toggle Queue"
			>
				<Icon name="queue_music" size={16} />
			</button>
		</div>
	</div>
</div>

<style>
	.capsule-wrap {
		position: fixed;
		left: 72px;
		right: 0;
		bottom: 16px;
		display: flex;
		justify-content: center;
		padding: 0 32px;
		pointer-events: none;
		z-index: 40;
		transition: left 220ms var(--ease-out), right 220ms var(--ease-out);
	}
	.capsule-wrap.sidebar-expanded {
		left: 228px;
	}
	.capsule-wrap.with-inspector {
		right: 320px;
	}
	.capsule {
		pointer-events: auto;
		width: min(860px, 100%);
		height: 68px;
		border-radius: 22px;
		background: var(--glass-strong);
		backdrop-filter: blur(10px);
		-webkit-backdrop-filter: blur(10px);
		border: 1px solid var(--border-solid);
		box-shadow: var(--shadow-float);
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 0 14px 0 12px;
	}
	:global([data-neumorphism="true"]) .capsule {
		background: linear-gradient(155deg, var(--surface), var(--low));
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
		box-shadow:
			0 4px 12px rgba(0, 0, 0, 0.2),
			8px 12px 32px var(--neu-raise-shadow),
			-4px -4px 16px var(--neu-raise-hi),
			inset 0 1px 0 var(--neu-rim);
	}
	.track-info {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 12px;
		text-align: left;
		height: 100%;
	}
	.art {
		width: 44px;
		height: 44px;
		border-radius: 11px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
		flex-shrink: 0;
	}
	.art img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.meta {
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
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
		font-size: 11px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.controls {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}
	.right {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-shrink: 0;
	}
	.time {
		font-size: 11px;
		font-weight: 500;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}
	.btn-spinner {
		animation: spinSlow 0.85s linear infinite;
		display: block;
	}
</style>
