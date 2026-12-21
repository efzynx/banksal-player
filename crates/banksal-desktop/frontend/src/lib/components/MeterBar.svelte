<script lang="ts">
	interface Props {
		label: string;
		valueText: string;
		ratio: number;
		color?: 'vault' | 'accent';
	}
	let { label, valueText, ratio, color = 'vault' }: Props = $props();
	let pct = $derived(Math.max(0, Math.min(100, ratio * 100)));
</script>

<div class="meter">
	<div class="meter-head">
		<span class="label">{label}</span>
		<span class="val">{valueText}</span>
	</div>
	<div class="track">
		<div
			class="fill"
			class:accent={color === 'accent'}
			style="width: {pct}%;"
		></div>
	</div>
</div>

<style>
	.meter {
		display: flex;
		flex-direction: column;
		gap: 6px;
		width: 100%;
	}
	.meter-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.label {
		font-size: 12px;
		font-weight: 600;
		color: var(--soft);
	}
	.val {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--ink);
		font-variant-numeric: tabular-nums;
	}
	.track {
		height: 8px;
		border-radius: 999px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		overflow: hidden;
	}
	:global([data-neumorphism="true"]) .track {
		box-shadow:
			inset 3px 3px 6px var(--neu-recess-shadow),
			inset -2px -2px 4px var(--neu-recess-hi);
	}
	.fill {
		height: 100%;
		border-radius: 999px;
		background: var(--vault);
		transition: width 300ms var(--ease-out);
	}
	.fill.accent {
		background: var(--accent);
	}
</style>
