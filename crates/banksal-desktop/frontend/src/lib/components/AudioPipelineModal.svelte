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
		tabindex="-1"
		onclick={() => (app.pipelineModalOpen = false)}
		onkeydown={(e) => e.key === 'Escape' && (app.pipelineModalOpen = false)}
	>
		<div class="modal surface-card" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()}>
			<div class="head">
				<div class="head-left">
					<div class="head-titles">
						<h3>Audio Pipeline</h3>
						<p class="trk">
							{cur ? `${cur.title} · ${cur.artist}` : 'BANKSAL Audio Engine'}
						</p>
					</div>
				</div>
				<div class="head-right">
					<button
						class="chip"
						onclick={() => {
							app.pipelineModalOpen = false;
							app.livePipelineOpen = true;
						}}
					>
						<Icon name="graphic_eq" size={13} color="var(--vault)" />
						Live
					</button>
					<button
						class="tactile-round"
						style="width: 30px; height: 30px;"
						onclick={() => (app.pipelineModalOpen = false)}
						aria-label="Close"
					>
						<Icon name="close" size={15} />
					</button>
				</div>
			</div>

			<div class="signal-strip neu-recessed">
				<span class="sig-pill" class:bp={p.bit_perfect_active}>
					{p.bit_perfect_active ? 'BIT-PERFECT 1:1' : 'SHARED OS'}
				</span>
				<span class="sig-flow">
					{p.src_rate} → {p.out_rate}
				</span>
				<span class="sig-fmt">{p.out_format}</span>
			</div>

			<div class="grid-2x2">
				<section class="stage-box neu-recessed">
					<span class="stage-k">01 · {app.isEnglish ? 'SOURCE' : 'SUMBER'}</span>
					<div class="kv"><span>Codec</span><strong>{cur?.codec ?? 'FLAC'}</strong></div>
					<div class="kv"><span>Rate</span><strong>{p.src_rate}</strong></div>
					<div class="kv"><span>Bitrate</span><strong>{cur?.bitrate ?? '—'}</strong></div>
				</section>

				<section class="stage-box neu-recessed">
					<span class="stage-k">02 · {app.isEnglish ? 'CLOCK' : 'RESAMPLER'}</span>
					<div class="kv"><span>Resampler</span><strong class:bp={p.bit_perfect_active}>{p.resampler}</strong></div>
					<div class="kv"><span>PCM</span><strong>{p.pcm_rate}</strong></div>
					<div class="kv"><span>{app.isEnglish ? 'Channels' : 'Kanal'}</span><strong>{p.out_channels}</strong></div>
				</section>

				<section class="stage-box neu-recessed">
					<span class="stage-k">03 · DSP & GAIN</span>
					<div class="kv"><span>Volume</span><strong>{p.volume_mode}</strong></div>
					<div class="kv"><span>ReplayGain</span><strong>{p.replay_gain}</strong></div>
					<div class="kv"><span>Buffer</span><strong>{p.buffer}</strong></div>
				</section>

				<section class="stage-box neu-recessed">
					<span class="stage-k">04 · OUTPUT</span>
					<div class="kv"><span>API</span><strong>{p.api}</strong></div>
					<div class="kv"><span>Mixer OS</span><strong class:bp={p.bit_perfect_active}>{p.os_mixer}</strong></div>
					<div class="kv"><span>Device</span><strong class="truncate" title={p.active_output_label}>{p.active_output_label}</strong></div>
				</section>
			</div>

			<p class="foot-note" class:bp={p.bit_perfect_active}>{p.bp_reason_text}</p>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.56);
		display: flex;
		align-items: center;
		justify-content: center;
		z-index: 95;
	}
	.modal {
		width: min(500px, calc(100vw - 40px));
		max-height: calc(100vh - 56px);
		padding: 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		overflow-y: auto;
	}
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.head-left {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}
	.head-right {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}
	.head-titles {
		min-width: 0;
	}
	.head-titles h3 {
		font-size: 16px;
		font-weight: 700;
		line-height: 1.2;
	}
	.trk {
		font-size: 11.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.signal-strip {
		padding: 10px 14px;
		border-radius: 12px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		font-family: var(--font-mono);
		font-size: 11px;
	}
	.sig-pill {
		font-weight: 800;
		letter-spacing: 0.05em;
		color: var(--soft);
	}
	.sig-pill.bp {
		color: var(--vault);
	}
	.sig-flow {
		color: var(--ink);
		font-weight: 600;
	}
	.sig-fmt {
		color: var(--accent);
		font-weight: 700;
	}

	.grid-2x2 {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 10px;
	}
	.stage-box {
		padding: 12px;
		border-radius: 14px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 7px;
		min-width: 0;
	}
	.stage-k {
		font-family: var(--font-mono);
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.06em;
		color: var(--accent);
	}
	.kv {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		font-size: 11.5px;
	}
	.kv span {
		color: var(--soft);
		flex-shrink: 0;
	}
	.kv strong {
		color: var(--ink);
		font-weight: 600;
		font-family: var(--font-mono);
		font-size: 11px;
		text-align: right;
	}
	.kv strong.truncate {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		min-width: 0;
	}
	.bp {
		color: var(--vault) !important;
	}
	.foot-note {
		font-family: var(--font-mono);
		font-size: 10.5px;
		color: var(--soft);
		text-align: center;
	}
</style>
