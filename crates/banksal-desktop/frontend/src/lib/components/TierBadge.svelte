<script lang="ts">
	interface Props {
		tier: string;
		size?: 'sm' | 'md';
	}
	let { tier, size = 'md' }: Props = $props();

	let norm = $derived((tier || 'FREE').trim().toUpperCase());
	let kind = $derived.by<'owner' | 'premium' | 'pro' | 'free'>(() => {
		if (norm === 'OWNER' || norm === 'ADMIN') return 'owner';
		if (norm === 'PREMIUM' || norm === 'VVIP' || norm === 'ULTRA' || norm === 'AUDIOPHILE')
			return 'premium';
		if (norm === 'PRO' || norm === 'PLUS' || norm === 'VIP') return 'pro';
		return 'free';
	});
</script>

<span class="tier-badge {kind} {size}" title={norm}>
	<span class="emblem" aria-hidden="true">
		{#if kind === 'premium'}
			<!-- Crown emblem -->
			<svg viewBox="0 0 24 24" width={size === 'sm' ? 11 : 13} height={size === 'sm' ? 11 : 13} fill="currentColor">
				<path d="M3 17l1.6-9.2 4.6 4.1L12 5.5l2.8 6.4 4.6-4.1L21 17H3zm1 2h16v2H4v-2z" />
			</svg>
		{:else if kind === 'pro'}
			<!-- Faceted diamond emblem -->
			<svg viewBox="0 0 24 24" width={size === 'sm' ? 11 : 13} height={size === 'sm' ? 11 : 13} fill="currentColor">
				<path d="M6 3h12l4 6-10 12L2 9l4-6zm2.3 2L5.6 9h12.8l-2.7-4H8.3zM12 17.4L17.4 11H6.6L12 17.4z" />
			</svg>
		{:else if kind === 'owner'}
			<!-- Royal shield-star emblem -->
			<svg viewBox="0 0 24 24" width={size === 'sm' ? 11 : 13} height={size === 'sm' ? 11 : 13} fill="currentColor">
				<path d="M12 2L4 5v6.09c0 5.05 3.41 9.76 8 10.91 4.59-1.15 8-5.86 8-10.91V5l-8-3zm0 5.2l1.28 2.6 2.87.42-2.08 2.02.49 2.86L12 13.75l-2.56 1.35.49-2.86-2.08-2.02 2.87-.42L12 7.2z" />
			</svg>
		{:else}
			<!-- Refined vinyl-ring emblem -->
			<svg viewBox="0 0 24 24" width={size === 'sm' ? 10 : 12} height={size === 'sm' ? 10 : 12} fill="currentColor">
				<path d="M12 2a10 10 0 100 20 10 10 0 000-20zm0 14.2a4.2 4.2 0 110-8.4 4.2 4.2 0 010 8.4zm0-5.7a1.5 1.5 0 100 3 1.5 1.5 0 000-3z" />
			</svg>
		{/if}
	</span>
	<span class="label">{norm}</span>
</span>

<style>
	.tier-badge {
		position: relative;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 24px;
		padding: 0 10px 0 8px;
		border-radius: 999px;
		font-size: 10px;
		font-weight: 800;
		letter-spacing: 0.08em;
		text-transform: uppercase;
		white-space: nowrap;
		overflow: hidden;
		flex-shrink: 0;
		vertical-align: middle;
		user-select: none;
	}
	.tier-badge.sm {
		height: 20px;
		padding: 0 7px 0 6px;
		font-size: 9px;
		gap: 4px;
		letter-spacing: 0.06em;
	}
	.emblem {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.label {
		line-height: 1;
	}

	/* FREE — Brushed Satin Platinum / Silver */
	.tier-badge.free {
		background: linear-gradient(145deg, rgba(164, 174, 186, 0.2) 0%, rgba(112, 120, 132, 0.14) 100%);
		border: 1px solid rgba(188, 198, 210, 0.32);
		color: var(--soft);
		box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16);
	}
	:global([data-theme="light"]) .tier-badge.free {
		background: linear-gradient(145deg, #edf2f0 0%, #d8e1dd 100%);
		border-color: rgba(79, 90, 86, 0.28);
		color: #42504c;
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.85),
			0 2px 6px rgba(96, 110, 105, 0.16);
	}

	/* PRO — Royal Sapphire / Crystal Indigo */
	.tier-badge.pro {
		background: linear-gradient(135deg, #2b5be8 0%, #4b3fe0 52%, #1d3fb8 100%);
		border: 1px solid rgba(147, 197, 253, 0.55);
		color: #eff6ff;
		box-shadow:
			0 4px 14px rgba(59, 130, 246, 0.34),
			inset 0 1px 0 rgba(255, 255, 255, 0.38);
	}
	.tier-badge.pro::after,
	.tier-badge.premium::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(
			112deg,
			transparent 25%,
			rgba(255, 255, 255, 0.28) 48%,
			transparent 70%
		);
		transform: translateX(-120%);
		animation: tierSheen 5.5s ease-in-out infinite;
		pointer-events: none;
	}

	/* PREMIUM / VVIP — Brushed Champagne Gold Foil */
	.tier-badge.premium {
		background: linear-gradient(135deg, #f7d996 0%, #dfa145 48%, #ad6f1e 100%);
		border: 1px solid rgba(255, 236, 179, 0.72);
		color: #1c1205;
		text-shadow: 0 1px 0 rgba(255, 245, 215, 0.35);
		box-shadow:
			0 4px 16px rgba(224, 167, 94, 0.38),
			inset 0 1px 0 rgba(255, 250, 232, 0.65);
	}

	/* OWNER — Obsidian Emerald-Jade Royal Seal */
	.tier-badge.owner {
		background: linear-gradient(135deg, #165e4a 0%, #1e8165 50%, #104537 100%);
		border: 1px solid rgba(134, 239, 202, 0.52);
		color: #d4fce9;
		box-shadow:
			0 4px 14px rgba(29, 145, 112, 0.32),
			inset 0 1px 0 rgba(195, 255, 232, 0.34);
	}

	@keyframes tierSheen {
		0%,
		68% {
			transform: translateX(-130%);
		}
		100% {
			transform: translateX(150%);
		}
	}
</style>
