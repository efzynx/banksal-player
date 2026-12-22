<script lang="ts">
	interface Props {
		variant?: 'icon' | 'icon-amber' | 'mark';
		size?: number;
		color?: string;
		cutout?: string;
		class?: string;
	}

	let {
		variant = 'icon',
		size = 36,
		color = 'var(--accent, #F5A524)',
		cutout = '#1B1410',
		class: className = ''
	}: Props = $props();

	let markW = $derived(Math.round((size * 170) / 232));
</script>

{#if variant === 'mark'}
	<svg
		width={markW}
		height={size}
		viewBox="30 14 170 232"
		class={className}
		role="img"
		aria-label="BANKSAL"
	>
		<rect x="44" y="26" width="26" height="208" rx="13" fill={color} />
		<circle cx="57" cy="40" r="5" fill={cutout} />
		<circle cx="124" cy="82" r="46" fill={color} />
		<g fill="none" stroke={cutout} stroke-opacity="0.3" stroke-width="2">
			<circle cx="124" cy="82" r="37" />
			<circle cx="124" cy="82" r="28" />
		</g>
		<circle cx="124" cy="82" r="16" fill={cutout} />
		<circle cx="124" cy="82" r="3" fill={color} />
		<circle cx="132" cy="180" r="54" fill={color} />
		<g fill="none" stroke={cutout} stroke-opacity="0.3" stroke-width="2">
			<circle cx="132" cy="180" r="45" />
			<circle cx="132" cy="180" r="36" />
		</g>
		<circle cx="132" cy="180" r="20" fill={cutout} />
		<circle cx="132" cy="180" r="3" fill={color} />
	</svg>
{:else}
	{@const bg = variant === 'icon-amber' ? color : cutout}
	{@const fg = variant === 'icon-amber' ? cutout : color}
	<svg
		width={size}
		height={size}
		viewBox="0 0 200 200"
		class={className}
		role="img"
		aria-label="BANKSAL"
	>
		<rect width="200" height="200" rx="46" fill={bg} />
		<g transform="translate(17 5) scale(.72)">
			<rect x="44" y="26" width="26" height="208" rx="13" fill={fg} />
			<circle cx="57" cy="40" r="5" fill={bg} />
			<circle cx="124" cy="82" r="46" fill={fg} />
			<g fill="none" stroke={bg} stroke-opacity="0.3" stroke-width="2">
				<circle cx="124" cy="82" r="37" />
				<circle cx="124" cy="82" r="28" />
			</g>
			<circle cx="124" cy="82" r="16" fill={bg} />
			<circle cx="124" cy="82" r="3" fill={fg} />
			<circle cx="132" cy="180" r="54" fill={fg} />
			<g fill="none" stroke={bg} stroke-opacity="0.3" stroke-width="2">
				<circle cx="132" cy="180" r="45" />
				<circle cx="132" cy="180" r="36" />
			</g>
			<circle cx="132" cy="180" r="20" fill={bg} />
			<circle cx="132" cy="180" r="3" fill={fg} />
		</g>
	</svg>
{/if}
