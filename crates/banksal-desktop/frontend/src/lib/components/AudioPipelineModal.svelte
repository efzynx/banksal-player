<script lang="ts">
	import Icon from './Icon.svelte';
	import { app } from '$lib/stores/app.svelte';

	let p = $derived(app.pipeline);
	let cur = $derived(app.playback.current_track);
</script>

{#if app.pipelineModalOpen}
	<div
		class="backdrop"
		role="dialog"
		aria-modal="true"
		onclick={() => (app.pipelineModalOpen = false)}
	>
		<div class="modal surface-card" onclick={(e) => e.stopPropagation()}>
			<div class="head">
				<div class="badges">
					<span class="pill" class:vault={p.bit_perfect_active}>
						{p.bit_perfect_active
							? app.isEnglish
								? '● BIT-PERFECT ACTIVE'
								: '● BIT-PERFECT AKTIF'
							: app.isEnglish
								? 'SHARED OS MIXER'
								: 'SHARED MIXER OS'}
					</span>
					<span class="pill" class:accent={cur?.is_hi_res}>
						{cur?.quality_badge ?? 'Lossless'}
					</span>
				</div>
				<button
					class="tactile-round subtle"
					style="width: 30px; height: 30px;"
					onclick={() => (app.pipelineModalOpen = false)}
					aria-label="Close"
				>
					<Icon name="close" size={16} />
				</button>
			</div>

			<div class="intro">
				<h3>{app.isEnglish ? 'Live Audio Pipeline' : 'Audio Pipeline Langsung'}</h3>
				<p class="trk">{cur ? `${cur.title} — ${cur.artist}` : 'BANKSAL Native Engine'}</p>
				<p class="reason" class:bp={p.bit_perfect_active}>{p.bp_reason_text}</p>
			</div>

			<div class="divider"></div>

			<div class="stages">
				<section>
					<h4>{app.isEnglish ? '1 · SOURCE & DECODER' : '1 · SUMBER & DECODER'}</h4>
					<div class="kv"><span>Format / Codec</span><strong>{cur?.codec ?? 'FLAC'}</strong></div>
					<div class="kv">
						<span>{app.isEnglish ? 'Source Rate' : 'Frekuensi Sumber'}</span>
						<strong>{p.src_rate}</strong>
					</div>
					<div class="kv">
						<span>Bitrate / PCM</span>
						<strong>{cur?.bitrate ?? '—'} · PCM {p.pcm_rate}</strong>
					</div>
				</section>

				<div class="divider"></div>

				<section>
					<h4>{app.isEnglish ? '2 · RESAMPLER & CHANNELS' : '2 · RESAMPLER & KANAL'}</h4>
					<div class="kv">
						<span>{app.isEnglish ? 'Sample Rate (I/O)' : 'Laju Sampel (I/O)'}</span>
						<strong>{p.src_rate} → {p.out_rate}</strong>
					</div>
					<div class="kv">
						<span>Resampler</span>
						<strong class:bp={p.bit_perfect_active}>{p.resampler}</strong>
					</div>
					<div class="kv">
						<span>{app.isEnglish ? 'Output Channels' : 'Kanal Output'}</span>
						<strong>{p.out_channels}</strong>
					</div>
				</section>

				<div class="divider"></div>

				<section>
					<h4>3 · DSP & VOLUME</h4>
					<div class="kv"><span>PCM Format</span><strong>{p.out_format}</strong></div>
					<div class="kv"><span>Volume</span><strong>{p.volume_mode}</strong></div>
					<div class="kv">
						<span>ReplayGain & Buffer</span>
						<strong>{p.replay_gain} · {p.buffer}</strong>
					</div>
				</section>

				<div class="divider"></div>

				<section>
					<h4>{app.isEnglish ? '4 · OUTPUT DEVICE & DAC' : '4 · PERANGKAT OUTPUT & DAC'}</h4>
					<div class="kv">
						<span>{app.isEnglish ? 'Device' : 'Perangkat'}</span>
						<strong class:bp={p.bit_perfect_active}>{p.active_output_label}</strong>
					</div>
					<div class="kv"><span>Transport / API</span><strong>{p.api}</strong></div>
					<div class="kv">
						<span>{app.isEnglish ? 'OS Mixer' : 'Mixer OS'}</span>
						<strong class:bp={p.bit_perfect_active}>{p.os_mixer}</strong>
					</div>
				</section>
			</div>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.58);
		backdrop-filter: blur(6px);
		display: flex;
		align-items: center;
		justify-content: center;
		z-index: 95;
		animation: pageFadeIn 160ms var(--ease-out);
	}
	.modal {
		width: min(470px, calc(100vw - 48px));
		max-height: calc(100vh - 56px);
		padding: 22px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		overflow-y: auto;
	}
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.badges {
		display: flex;
		align-items: center;
		gap: 8px;
	}
	.intro h3 {
		font-size: 17px;
		font-weight: 700;
	}
	.trk {
		font-size: 12px;
		color: var(--soft);
	}
	.reason {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--soft);
		margin-top: 3px;
	}
	.bp {
		color: var(--vault) !important;
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.stages {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	section {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	h4 {
		font-size: 10.5px;
		font-weight: 800;
		color: var(--accent);
		letter-spacing: 0.04em;
	}
	.kv {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		font-size: 12px;
	}
	.kv span {
		color: var(--soft);
	}
	.kv strong {
		color: var(--ink);
		font-weight: 600;
		text-align: right;
	}
</style>
