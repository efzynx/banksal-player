<script lang="ts">
	import Icon from './Icon.svelte';
	import BrandLogo from './BrandLogo.svelte';
	import { windowClose, windowMinimize, windowToggleMaximize } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let rightText = $derived(
		app.loggedIn && !app.showAddAccount
			? `${app.playback.current_track?.quality_badge ?? 'Lossless'} · ${app.pipeline.active_output_label}`
			: t('not_connected', app.isEnglish)
	);
</script>

<header class="titlebar" data-tauri-drag-region>
	<div class="lights">
		<button class="dot red" aria-label="Close" onclick={() => windowClose()}></button>
		<button class="dot yellow" aria-label="Minimize" onclick={() => windowMinimize()}></button>
		<button class="dot green" aria-label="Maximize" onclick={() => windowToggleMaximize()}></button>
	</div>

	<div class="center" data-tauri-drag-region>
		<BrandLogo variant="icon" size={18} />
		<span class="brand">BANKSAL</span>
	</div>

	<div class="right" data-tauri-drag-region>
		<span class="status-txt">{rightText}</span>
		{#if app.loggedIn && !app.showAddAccount}
			<button
				type="button"
				class="refresh-btn"
				class:spinning={app.refreshing}
				onclick={() => void app.softRefresh(true)}
				title={app.isEnglish ? 'Refresh data (Ctrl+R)' : 'Segarkan data (Ctrl+R)'}
				aria-label={t('refresh', app.isEnglish)}
			>
				<Icon name="refresh" size={14} />
			</button>
		{/if}
	</div>
</header>

<style>
	.titlebar {
		height: 38px;
		flex-shrink: 0;
		background: var(--surface);
		border-bottom: 1px solid var(--border);
		display: grid;
		grid-template-columns: 1fr auto 1fr;
		align-items: center;
		padding: 0 14px 0 16px;
		gap: 12px;
	}
	.lights {
		display: flex;
		align-items: center;
		gap: 7px;
	}
	.dot {
		width: 11px;
		height: 11px;
		border-radius: 50%;
		transition: transform 120ms, filter 120ms;
	}
	.dot:hover {
		transform: scale(1.12);
		filter: brightness(1.15);
	}
	.dot.red {
		background: #f87171;
	}
	.dot.yellow {
		background: #f5b942;
	}
	.dot.green {
		background: #4ade80;
	}
	.center {
		display: flex;
		align-items: center;
		gap: 7px;
		font-size: 11.5px;
	}
	.brand {
		font-weight: 700;
		letter-spacing: 0.06em;
		color: var(--ink);
	}
	.right {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 10px;
		min-width: 0;
	}
	.status-txt {
		color: var(--soft);
		font-size: 11px;
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.refresh-btn {
		width: 24px;
		height: 24px;
		border-radius: 7px;
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		transition: background 140ms, color 140ms;
	}
	.refresh-btn:hover {
		background: var(--high);
		color: var(--accent);
	}
	.refresh-btn.spinning :global(svg) {
		animation: spinSlow 0.85s linear infinite;
		color: var(--accent);
	}
</style>
