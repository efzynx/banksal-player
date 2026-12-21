<script lang="ts">
	import Icon from './Icon.svelte';
	import { windowClose, windowMinimize, windowToggleMaximize } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let rightText = $derived(
		app.loggedIn && !app.showAddAccount
			? `${app.playback.current_track?.quality_badge ?? 'Lossless'} · ${app.pipeline.active_output_label}`
			: t('not_connected', app.isEnglish)
	);
	let cleanServer = $derived(app.serverUrl.replace(/^https?:\/\//, ''));
</script>

<header class="titlebar" data-tauri-drag-region>
	<div class="lights">
		<button class="dot red" aria-label="Close" onclick={() => windowClose()}></button>
		<button class="dot yellow" aria-label="Minimize" onclick={() => windowMinimize()}></button>
		<button class="dot green" aria-label="Maximize" onclick={() => windowToggleMaximize()}></button>
	</div>

	<div class="center" data-tauri-drag-region>
		<Icon name="graphic_eq" size={13} color="var(--accent)" />
		<span class="brand">BANKSAL</span>
		<span class="srv">{cleanServer}</span>
	</div>

	<div class="right" data-tauri-drag-region>
		<span>{rightText}</span>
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
		padding: 0 16px;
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
		letter-spacing: 0.04em;
		color: var(--ink);
	}
	.srv {
		color: var(--soft);
		font-size: 11px;
		font-family: var(--font-mono);
	}
	.right {
		text-align: right;
		color: var(--soft);
		font-size: 11px;
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
