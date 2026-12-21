<script lang="ts">
	interface Props {
		checked: boolean;
		color?: 'vault' | 'accent';
		onchange: (next: boolean) => void;
		ariaLabel?: string;
	}
	let { checked, color = 'accent', onchange, ariaLabel }: Props = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={ariaLabel}
	class="console-toggle"
	class:on={checked}
	class:vault={color === 'vault'}
	onclick={() => onchange(!checked)}
>
	<span class="groove" aria-hidden="true"></span>
	<span class="knob" aria-hidden="true">
		<span class="ridge"></span>
		<span class="ridge"></span>
	</span>
</button>

<style>
	.console-toggle {
		position: relative;
		width: 62px;
		height: 28px;
		border-radius: 8px;
		background: var(--lowest);
		border: 1px solid var(--border);
		flex-shrink: 0;
		cursor: pointer;
		transition: border-color 160ms var(--ease-out);
	}
	:global([data-neumorphism="true"]) .console-toggle {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	.console-toggle:hover {
		border-color: var(--border-solid);
	}
	.groove {
		position: absolute;
		left: 8px;
		right: 8px;
		top: 50%;
		height: 2px;
		transform: translateY(-50%);
		border-radius: 1px;
		background: var(--border-solid);
	}
	.knob {
		position: absolute;
		top: 3px;
		left: 4px;
		width: 22px;
		height: 20px;
		border-radius: 5px;
		background: var(--soft);
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 4px;
		transition: transform 200ms var(--ease-spring), background 160ms var(--ease-out);
		box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35), inset 0 1px 0 rgba(255, 255, 255, 0.25);
	}
	.console-toggle.on .knob {
		transform: translateX(30px);
		background: var(--accent);
	}
	.console-toggle.on.vault .knob {
		background: var(--vault);
	}
	.ridge {
		width: 2px;
		height: 11px;
		border-radius: 1px;
		background: var(--lowest);
		opacity: 0.42;
	}
</style>
