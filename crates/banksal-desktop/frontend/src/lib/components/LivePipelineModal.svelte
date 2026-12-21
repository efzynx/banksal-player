<script lang="ts">
	import Icon from './Icon.svelte';
	import { app } from '$lib/stores/app.svelte';

	let p = $derived(app.pipeline);
	let cur = $derived(app.playback.current_track);
	let playing = $derived(app.playback.playing);

	function dbToPct(db: number): number {
		if (!playing || !Number.isFinite(db) || db <= -60) return 0;
		return Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
	}

	function fmtDb(db: number): string {
		if (!playing || !Number.isFinite(db) || db <= -90) return '−∞ dB';
		return `${db.toFixed(1)} dB`;
	}

	function fmtFrames(n: number): string {
		if (!n) return '0';
		if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
		if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
		return String(n);
	}

	let peakLPct = $derived(dbToPct(p.live_peak_l_db));
	let peakRPct = $derived(dbToPct(p.live_peak_r_db));
	let rmsPct = $derived(dbToPct(p.live_rms_db));
	let lookaheadSec = $derived(
		p.stream_buffered_ahead_ms > 0 ? `${(p.stream_buffered_ahead_ms / 1000).toFixed(1)} s` : '—'
	);
	let srcSpec = $derived(
		p.src_hz > 0
			? `${p.src_bit_depth || 16}-bit · ${(p.src_hz / 1000).toFixed(p.src_hz % 1000 === 0 ? 0 : 1)} kHz`
			: '—'
	);
	let outSpec = $derived(
		p.out_hz > 0
			? `${p.out_format || 'PCM'} · ${(p.out_hz / 1000).toFixed(p.out_hz % 1000 === 0 ? 0 : 1)} kHz`
			: '—'
	);
</script>

{#if app.livePipelineOpen}
	<div
		class="backdrop"
		role="dialog"
		aria-modal="true"
		aria-label="Live Audio Pipeline"
		tabindex="-1"
		onclick={() => (app.livePipelineOpen = false)}
		onkeydown={(e) => e.key === 'Escape' && (app.livePipelineOpen = false)}
	>
		<div
			class="modal surface-card"
			role="document"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.stopPropagation()}
		>
			<div class="head">
				<div class="head-titles">
					<h3>{app.isEnglish ? 'Live Audio Pipeline' : 'Audio Pipeline Live'}</h3>
					<p class="trk">
						{cur ? `${cur.title} · ${cur.artist}` : app.isEnglish ? 'Idle' : 'Siap'}
					</p>
				</div>
				<div class="head-actions">
					<span class="mode-tag" class:bp={p.bit_perfect_active}>
						{p.bit_perfect_active ? 'BIT-PERFECT' : 'SHARED OS'}
					</span>
					<button
						class="tactile-round"
						style="width: 30px; height: 30px;"
						onclick={() => (app.livePipelineOpen = false)}
						aria-label="Close"
					>
						<Icon name="close" size={15} />
					</button>
				</div>
			</div>

			<!-- Live Stereo Level Meter (dBFS) -->
			<section class="meter-card neu-recessed">
				<div class="meter-head">
					<span class="k-title">LEVEL METER (dBFS)</span>
					<div class="meter-readouts">
						<span>PEAK <strong>{fmtDb(p.live_peak_db)}</strong></span>
						<span>RMS <strong>{fmtDb(p.live_rms_db)}</strong></span>
					</div>
				</div>

				<div class="vu-rows">
					<div class="vu-row">
						<span class="ch">L</span>
						<div class="vu-track">
							<div
								class="vu-fill"
								class:hot={p.live_peak_l_db > -3}
								style="width: {peakLPct}%;"
							></div>
						</div>
						<span class="db">{fmtDb(p.live_peak_l_db)}</span>
					</div>
					<div class="vu-row">
						<span class="ch">R</span>
						<div class="vu-track">
							<div
								class="vu-fill"
								class:hot={p.live_peak_r_db > -3}
								style="width: {peakRPct}%;"
							></div>
						</div>
						<span class="db">{fmtDb(p.live_peak_r_db)}</span>
					</div>
					<div class="vu-row rms">
						<span class="ch">RMS</span>
						<div class="vu-track">
							<div class="vu-fill vault" style="width: {rmsPct}%;"></div>
						</div>
						<span class="db">{fmtDb(p.live_rms_db)}</span>
					</div>
				</div>

				<div class="vu-scale">
					<span>−60</span>
					<span>−40</span>
					<span>−24</span>
					<span>−12</span>
					<span>−6</span>
					<span>0 dB</span>
				</div>
			</section>

			<!-- Live Signal Chain Grid -->
			<div class="live-grid">
				<section class="box neu-recessed">
					<span class="k-title">01 · SOURCE</span>
					<div class="kv"><span>Codec</span><strong>{cur?.codec ?? '—'}</strong></div>
					<div class="kv"><span>Format</span><strong>{srcSpec}</strong></div>
					<div class="kv"><span>Bitrate</span><strong>{cur?.bitrate ?? '—'}</strong></div>
					<div class="kv"><span>PCM Rate</span><strong>{p.pcm_rate}</strong></div>
				</section>

				<section class="box neu-recessed">
					<span class="k-title">02 · CLOCK & DSP</span>
					<div class="kv">
						<span>Resampler</span>
						<strong class:bp={!p.resampling && p.out_hz > 0}>{p.resampler}</strong>
					</div>
					<div class="kv"><span>Equalizer</span><strong>{p.eq_status || 'Bypass'}</strong></div>
					<div class="kv">
						<span>ReplayGain</span>
						<strong>{p.replay_gain_detail || p.replay_gain}</strong>
					</div>
					<div class="kv"><span>Volume</span><strong>{p.volume_mode}</strong></div>
				</section>

				<section class="box neu-recessed">
					<span class="k-title">03 · BUFFER & STREAM</span>
					<div class="kv">
						<span>PCM Fill</span>
						<strong>{p.buffer_fill_pct}% · {p.buffer}</strong>
					</div>
					<div class="kv"><span>Frames</span><strong>{p.buffer_frames || '—'}</strong></div>
					<div class="kv"><span>Stream Ahead</span><strong>{lookaheadSec}</strong></div>
					<div class="kv">
						<span>Gapless</span>
						<strong class:bp={p.gapless_ready}>{p.gapless_ready ? 'Pre-Buffered' : 'Standby'}</strong>
					</div>
				</section>

				<section class="box neu-recessed">
					<span class="k-title">04 · OUTPUT HAL</span>
					<div class="kv"><span>API</span><strong>{p.api}</strong></div>
					<div class="kv">
						<span>Output</span>
						<strong class:bp={p.bit_perfect_active}>{outSpec}</strong>
					</div>
					<div class="kv">
						<span>OS Mixer</span>
						<strong class:bp={p.bit_perfect_active}>{p.os_mixer}</strong>
					</div>
					<div class="kv">
						<span>Played</span>
						<strong>{fmtFrames(p.played_frames)} fr</strong>
					</div>
				</section>
			</div>

			<div class="foot-row">
				<span class="dev-lbl" title={p.active_output_label}>{p.active_output_label}</span>
				<span class="cache-lbl">
					{p.stream_from_cache
						? app.isEnglish
							? 'Cache hit'
							: 'Dari cache'
						: app.isEnglish
							? 'Live stream'
							: 'Aliran langsung'}
				</span>
			</div>
		</div>
	</div>
{/if}

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.58);
		display: flex;
		align-items: center;
		justify-content: center;
		z-index: 98;
	}
	.modal {
		width: min(580px, calc(100vw - 40px));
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
		gap: 12px;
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
		margin-top: 2px;
	}
	.head-actions {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-shrink: 0;
	}
	.mode-tag {
		padding: 4px 9px;
		border-radius: 7px;
		background: var(--lowest);
		border: 1px solid var(--border);
		font-family: var(--font-mono);
		font-size: 10px;
		font-weight: 800;
		letter-spacing: 0.06em;
		color: var(--soft);
	}
	.mode-tag.bp {
		color: var(--vault);
		border-color: var(--vault-border);
	}

	.meter-card {
		padding: 13px 14px;
		border-radius: 14px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.meter-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.k-title {
		font-family: var(--font-mono);
		font-size: 9.5px;
		font-weight: 700;
		letter-spacing: 0.09em;
		color: var(--placeholder);
	}
	.meter-readouts {
		display: flex;
		align-items: center;
		gap: 12px;
		font-family: var(--font-mono);
		font-size: 10.5px;
		color: var(--soft);
	}
	.meter-readouts strong {
		color: var(--ink);
		font-weight: 700;
	}
	.vu-rows {
		display: flex;
		flex-direction: column;
		gap: 7px;
	}
	.vu-row {
		display: grid;
		grid-template-columns: 28px 1fr 56px;
		align-items: center;
		gap: 8px;
		font-family: var(--font-mono);
		font-size: 10.5px;
	}
	.ch {
		color: var(--soft);
		font-weight: 700;
	}
	.db {
		text-align: right;
		color: var(--ink);
		font-variant-numeric: tabular-nums;
	}
	.vu-track {
		height: 7px;
		border-radius: 999px;
		background: var(--base);
		overflow: hidden;
	}
	.vu-fill {
		height: 100%;
		border-radius: 999px;
		background: linear-gradient(90deg, var(--vault) 0%, var(--accent) 82%, #f87171 100%);
		transition: width 120ms linear;
	}
	.vu-fill.vault {
		background: var(--vault);
		opacity: 0.85;
	}
	.vu-fill.hot {
		background: linear-gradient(90deg, var(--accent) 0%, #f87171 100%);
	}
	.vu-scale {
		display: flex;
		justify-content: space-between;
		padding-left: 36px;
		padding-right: 64px;
		font-family: var(--font-mono);
		font-size: 9.5px;
		color: var(--placeholder);
	}

	.live-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 10px;
	}
	.box {
		padding: 12px;
		border-radius: 14px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 6px;
		min-width: 0;
	}
	.kv {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 8px;
		font-size: 11.5px;
		min-width: 0;
	}
	.kv span {
		color: var(--soft);
		flex-shrink: 0;
	}
	.kv strong {
		color: var(--ink);
		font-family: var(--font-mono);
		font-size: 11px;
		font-weight: 600;
		text-align: right;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.kv strong.bp {
		color: var(--vault);
	}
	.foot-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
		padding-top: 2px;
	}
	.dev-lbl {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.cache-lbl {
		color: var(--placeholder);
		flex-shrink: 0;
	}
</style>
