<script lang="ts">
	interface Props {
		playing?: boolean;
		size?: number;
		color?: string;
	}
	let { playing = true, size = 14, color = 'var(--accent)' }: Props = $props();
</script>

<span
	class="eq-bars"
	class:playing
	style="--eq-size: {size}px; --eq-color: {color};"
	aria-hidden="true"
>
	<span class="b b1"></span>
	<span class="b b2"></span>
	<span class="b b3"></span>
</span>

<style>
	.eq-bars {
		display: inline-flex;
		align-items: flex-end;
		justify-content: center;
		gap: 2px;
		width: var(--eq-size);
		height: var(--eq-size);
		flex-shrink: 0;
	}
	.b {
		width: max(2px, calc(var(--eq-size) * 0.2));
		border-radius: 999px;
		background: var(--eq-color);
		transform-origin: bottom center;
	}
	.b1 {
		height: 45%;
	}
	.b2 {
		height: 85%;
	}
	.b3 {
		height: 60%;
	}
	.eq-bars.playing .b1 {
		animation: eqBounce1 760ms ease-in-out infinite alternate;
	}
	.eq-bars.playing .b2 {
		animation: eqBounce2 620ms ease-in-out infinite alternate;
	}
	.eq-bars.playing .b3 {
		animation: eqBounce3 840ms ease-in-out infinite alternate;
	}
	@keyframes eqBounce1 {
		0% {
			height: 26%;
		}
		100% {
			height: 92%;
		}
	}
	@keyframes eqBounce2 {
		0% {
			height: 95%;
		}
		100% {
			height: 30%;
		}
	}
	@keyframes eqBounce3 {
		0% {
			height: 38%;
		}
		100% {
			height: 84%;
		}
	}
</style>
