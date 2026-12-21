<script lang="ts">
	interface Props {
		checked: boolean;
		color?: 'vault' | 'accent';
		onchange: (next: boolean) => void;
	}
	let { checked, color = 'vault', onchange }: Props = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	class="switch"
	class:checked
	class:accent={color === 'accent'}
	onclick={() => onchange(!checked)}
>
	<span class="knob"></span>
</button>

<style>
	.switch {
		width: 46px;
		height: 26px;
		border-radius: 999px;
		background: var(--lowest);
		border: 1px solid var(--border);
		position: relative;
		flex-shrink: 0;
		transition: background 180ms var(--ease-out), border-color 180ms, box-shadow 180ms;
	}
	:global([data-neumorphism="true"]) .switch:not(.checked) {
		box-shadow:
			inset 3px 3px 6px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	:global([data-neumorphism="true"]) .switch.checked {
		box-shadow:
			inset 2px 2px 6px rgba(0, 0, 0, 0.28),
			0 2px 10px color-mix(in srgb, var(--vault) 30%, transparent);
	}
	:global([data-neumorphism="true"]) .switch.checked.accent {
		box-shadow:
			inset 2px 2px 6px rgba(0, 0, 0, 0.28),
			0 2px 10px color-mix(in srgb, var(--accent) 32%, transparent);
	}
	.switch.checked {
		background: var(--vault);
		border-color: transparent;
	}
	.switch.checked.accent {
		background: var(--accent);
	}
	.knob {
		position: absolute;
		top: 2px;
		left: 2px;
		width: 20px;
		height: 20px;
		border-radius: 50%;
		background: var(--soft);
		transition: transform 200ms var(--ease-spring), background 160ms;
	}
	:global([data-neumorphism="true"]) .knob {
		box-shadow:
			2px 2px 5px rgba(0, 0, 0, 0.45),
			inset 0 1px 0 rgba(255, 255, 255, 0.35);
	}
	.switch.checked .knob {
		transform: translateX(20px);
		background: var(--on-primary);
	}
</style>
