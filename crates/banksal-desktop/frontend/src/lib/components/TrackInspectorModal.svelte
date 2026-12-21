<script lang="ts">
	import Icon from './Icon.svelte';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	let info = $derived(app.inspectModal);
	let rows = $derived(
		info
			? [
					[app.isEnglish ? 'Title' : 'Judul', info.title],
					[app.isEnglish ? 'Artist' : 'Artis', info.artist],
					['Album', info.album],
					[app.isEnglish ? 'Album Artist' : 'Artis Album', info.album_artist],
					[app.isEnglish ? 'Track / Disc' : 'Nomor Trek / Disk', info.track_disc],
					[app.isEnglish ? 'Year' : 'Tahun', info.year],
					[app.isEnglish ? 'Duration' : 'Durasi', info.duration],
					[app.isEnglish ? 'Quality' : 'Kualitas', info.quality],
					['Codec / Format', info.codec],
					[app.isEnglish ? 'Sample Rate & Depth' : 'Sample Rate & Bit Depth', info.sample],
					['Bitrate', info.bitrate],
					[app.isEnglish ? 'Channels' : 'Kanal', info.channels],
					[app.isEnglish ? 'File Size' : 'Ukuran Berkas', info.size],
					[app.isEnglish ? 'Source / Scope' : 'Sumber / Cakupan', info.source],
					[app.isEnglish ? 'Lyrics' : 'Lirik', info.lyrics],
					['ISRC', info.isrc],
					[app.isEnglish ? 'Offline / Local Path' : 'Lokasi Berkas Offline', info.path],
					['Track ID', info.id]
				]
			: []
	);
</script>

{#if info}
	<div
		class="backdrop"
		role="dialog"
		aria-modal="true"
		onclick={() => (app.inspectModal = null)}
	>
		<div class="modal surface-card" onclick={(e) => e.stopPropagation()}>
			<div class="head">
				<div>
					<div class="eyebrow">{t('track_inspector', app.isEnglish)}</div>
					<h3>{info.title}</h3>
					<p>{info.artist}{info.album ? ` · ${info.album}` : ''}</p>
				</div>
				<button
					class="tactile-round subtle"
					style="width: 32px; height: 32px;"
					onclick={() => (app.inspectModal = null)}
					aria-label="Close"
				>
					<Icon name="close" size={16} />
				</button>
			</div>

			<div class="divider"></div>

			<div class="body">
				{#each rows as [k, v]}
					<div class="row">
						<span class="k">{k}</span>
						<span class="v">{v || '—'}</span>
					</div>
				{/each}
			</div>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.56);
		backdrop-filter: blur(6px);
		display: flex;
		align-items: center;
		justify-content: center;
		z-index: 90;
		animation: pageFadeIn 160ms var(--ease-out);
	}
	.modal {
		width: min(560px, calc(100vw - 48px));
		max-height: calc(100vh - 64px);
		padding: 22px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
	}
	.eyebrow {
		font-size: 11px;
		font-weight: 800;
		color: var(--accent);
		text-transform: uppercase;
		letter-spacing: 0.05em;
	}
	h3 {
		font-size: 18px;
		font-weight: 700;
		color: var(--ink);
		margin-top: 2px;
	}
	p {
		font-size: 12.5px;
		color: var(--soft);
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.body {
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding-right: 4px;
	}
	.row {
		display: grid;
		grid-template-columns: 170px 1fr;
		gap: 12px;
		font-size: 12px;
		padding: 2px 0;
	}
	.k {
		color: var(--soft);
		font-weight: 600;
	}
	.v {
		color: var(--ink);
		font-weight: 600;
		word-break: break-word;
	}
</style>
