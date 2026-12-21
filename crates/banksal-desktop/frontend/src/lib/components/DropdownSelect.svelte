<script lang="ts">
	import Icon from './Icon.svelte';

	export interface DropdownOption {
		value: string;
		label: string;
		subtitle?: string;
		group?: string;
		badge?: string;
	}

	interface Props {
		options: DropdownOption[];
		value: string;
		onchange: (value: string) => void;
		displayLabel?: string;
		leadingIcon?: string;
		variant?: 'box' | 'chip' | 'pill';
		align?: 'left' | 'right';
		minMenuWidth?: number;
		actionLabel?: string;
		actionIcon?: string;
		onAction?: () => void;
		ariaLabel?: string;
	}

	let {
		options,
		value,
		onchange,
		displayLabel,
		leadingIcon,
		variant = 'box',
		align = 'left',
		minMenuWidth = 180,
		actionLabel,
		actionIcon = 'refresh',
		onAction,
		ariaLabel
	}: Props = $props();

	let open = $state(false);
	let triggerEl: HTMLButtonElement | undefined = $state();
	let menuEl: HTMLDivElement | undefined = $state();
	let menuStyle = $state('');
	let openUpward = $state(false);

	let activeOption = $derived(options.find((o) => o.value === value));
	let shownText = $derived(displayLabel ?? activeOption?.label ?? value);

	// Group options while preserving order
	let grouped = $derived.by(() => {
		const sections: { group: string; items: DropdownOption[] }[] = [];
		for (const opt of options) {
			const g = opt.group ?? '';
			let sec = sections.find((s) => s.group === g);
			if (!sec) {
				sec = { group: g, items: [] };
				sections.push(sec);
			}
			sec.items.push(opt);
		}
		return sections;
	});

	function portal(node: HTMLElement) {
		if (typeof document !== 'undefined') {
			document.body.appendChild(node);
		}
		return {
			destroy() {
				if (node.parentNode) {
					node.parentNode.removeChild(node);
				}
			}
		};
	}

	function positionMenu() {
		if (!triggerEl || typeof window === 'undefined') return;
		const rect = triggerEl.getBoundingClientRect();
		const width = Math.max(rect.width, minMenuWidth);
		const estHeight = Math.min(340, options.length * 42 + (actionLabel ? 46 : 16));
		const spaceBelow = window.innerHeight - rect.bottom - 12;
		const spaceAbove = rect.top - 12;
		openUpward = spaceBelow < Math.min(estHeight, 220) && spaceAbove > spaceBelow;

		let left = align === 'right' ? rect.right - width : rect.left;
		left = Math.max(12, Math.min(left, window.innerWidth - width - 12));

		if (openUpward) {
			const bottom = window.innerHeight - rect.top + 6;
			const maxH = Math.max(120, Math.min(340, spaceAbove - 10));
			menuStyle = `left:${left}px; bottom:${bottom}px; width:${width}px; max-height:${maxH}px;`;
		} else {
			const top = rect.bottom + 6;
			const maxH = Math.max(120, Math.min(340, spaceBelow - 10));
			menuStyle = `left:${left}px; top:${top}px; width:${width}px; max-height:${maxH}px;`;
		}
	}

	function toggle() {
		if (open) {
			open = false;
			return;
		}
		positionMenu();
		open = true;
	}

	function pick(val: string) {
		open = false;
		onchange(val);
	}

	function handleWindowPointerDown(e: PointerEvent) {
		if (!open) return;
		const target = e.target as Node | null;
		if (triggerEl?.contains(target) || menuEl?.contains(target)) return;
		open = false;
	}

	function handleWindowKeydown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.stopPropagation();
			open = false;
			triggerEl?.focus();
		}
	}

	function handleWindowReposition() {
		if (open) positionMenu();
	}
</script>

<svelte:window
	onpointerdown={handleWindowPointerDown}
	onkeydown={handleWindowKeydown}
	onresize={handleWindowReposition}
	onscrollcapture={(e) => {
		if (!open) return;
		const target = e.target as Node | null;
		if (menuEl && target && menuEl.contains(target)) return;
		positionMenu();
	}}
/>

<button
	bind:this={triggerEl}
	type="button"
	class="dd-trigger"
	class:box={variant === 'box'}
	class:chip-var={variant === 'chip'}
	class:pill-var={variant === 'pill'}
	class:open
	aria-haspopup="listbox"
	aria-expanded={open}
	aria-label={ariaLabel}
	onclick={toggle}
>
	{#if leadingIcon}
		<Icon name={leadingIcon} size={variant === 'box' ? 14 : 13} color="var(--soft)" />
	{/if}
	<span class="dd-text">{shownText}</span>
	<span class="dd-chev" class:flipped={open}>
		<Icon name="expand_more" size={14} color="currentColor" />
	</span>
</button>

{#if open}
	<div
		use:portal
		bind:this={menuEl}
		class="dd-menu"
		class:upward={openUpward}
		style={menuStyle}
		role="listbox"
	>
		{#if actionLabel && onAction}
			<div class="dd-action-row">
				<button
					type="button"
					class="dd-action-btn"
					onclick={() => {
						onAction?.();
					}}
				>
					<Icon name={actionIcon} size={13} />
					<span>{actionLabel}</span>
				</button>
			</div>
		{/if}

		<div class="dd-scroll">
			{#each grouped as sec}
				{#if sec.group}
					<div class="dd-group-hdr">{sec.group}</div>
				{/if}
				{#each sec.items as opt}
					{@const active = opt.value === value}
					<button
						type="button"
						role="option"
						aria-selected={active}
						class="dd-item"
						class:active
						onclick={() => pick(opt.value)}
					>
						<span class="dd-item-main">
							<span class="dd-item-label">{opt.label}</span>
							{#if opt.subtitle}
								<small class="dd-item-sub">{opt.subtitle}</small>
							{/if}
						</span>
						{#if opt.badge}
							<span class="dd-item-badge">{opt.badge}</span>
						{/if}
						{#if active}
							<Icon name="check" size={15} color="var(--accent)" />
						{/if}
					</button>
				{/each}
			{/each}
		</div>
	</div>
{/if}

<style>
	.dd-trigger {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		text-align: left;
		transition: all 140ms var(--ease-out);
		min-width: 0;
	}

	/* Box variant (Settings forms) */
	.dd-trigger.box {
		width: 100%;
		height: 38px;
		padding: 0 12px;
		border-radius: 10px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		color: var(--ink);
		font-size: 12px;
		font-weight: 500;
	}
	:global([data-neumorphism="true"]) .dd-trigger.box {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	.dd-trigger.box:hover,
	.dd-trigger.box.open {
		border-color: var(--accent-border);
	}

	/* Chip variant (Filter bar) */
	.dd-trigger.chip-var {
		height: 30px;
		padding: 0 10px 0 11px;
		border-radius: 10px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--soft);
		font-size: 12px;
		font-weight: 600;
	}
	:global([data-neumorphism="true"]) .dd-trigger.chip-var {
		background: linear-gradient(150deg, var(--high) 0%, var(--base) 100%);
		box-shadow:
			4px 4px 10px var(--neu-raise-shadow),
			-2px -2px 7px var(--neu-raise-hi),
			inset 0 1px 0 var(--neu-rim);
	}
	.dd-trigger.chip-var:hover,
	.dd-trigger.chip-var.open {
		color: var(--ink);
		border-color: var(--accent-border);
	}
	.dd-trigger.chip-var.open {
		color: var(--accent);
	}

	/* Pill variant (Turntable lyrics source) */
	.dd-trigger.pill-var {
		height: 24px;
		padding: 0 8px 0 9px;
		border-radius: 7px;
		background: var(--vault-soft);
		border: 1px solid var(--vault-border);
		color: var(--vault);
		font-size: 10.5px;
		font-weight: 700;
	}
	.dd-trigger.pill-var:hover,
	.dd-trigger.pill-var.open {
		filter: brightness(1.08);
	}

	.dd-text {
		flex: 1;
		min-width: 0;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.dd-chev {
		display: inline-flex;
		align-items: center;
		color: var(--soft);
		transition: transform 160ms var(--ease-out);
		flex-shrink: 0;
	}
	.dd-trigger.pill-var .dd-chev {
		color: var(--vault);
	}
	.dd-chev.flipped {
		transform: rotate(180deg);
		color: var(--accent);
	}

	/* Floating Overlay Menu */
	.dd-menu {
		position: fixed;
		z-index: 999;
		background: var(--surface);
		border: 1px solid var(--border-solid);
		border-radius: 14px;
		box-shadow: var(--shadow-float);
		display: flex;
		flex-direction: column;
		overflow: hidden;
		animation: ddDropIn 140ms var(--ease-out) both;
	}
	.dd-menu.upward {
		animation: ddDropUp 140ms var(--ease-out) both;
	}
	:global([data-neumorphism="true"]) .dd-menu {
		background: linear-gradient(160deg, var(--low) 0%, var(--surface) 100%);
		box-shadow:
			0 4px 12px rgba(0, 0, 0, 0.2),
			8px 12px 30px var(--neu-raise-shadow),
			-3px -3px 14px var(--neu-raise-hi),
			inset 0 1px 0 var(--neu-rim);
	}

	.dd-action-row {
		padding: 7px 8px;
		border-bottom: 1px solid var(--border);
		background: var(--low);
	}
	.dd-action-btn {
		width: 100%;
		height: 30px;
		padding: 0 10px;
		border-radius: 8px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--ink);
		font-size: 11.5px;
		font-weight: 600;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		transition: all 130ms;
	}
	.dd-action-btn:hover {
		background: var(--high);
		border-color: var(--accent-border);
		color: var(--accent);
	}

	.dd-scroll {
		padding: 6px;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.dd-group-hdr {
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.6px;
		text-transform: uppercase;
		color: var(--placeholder);
		padding: 6px 8px 3px;
	}

	.dd-item {
		width: 100%;
		padding: 8px 10px;
		border-radius: 9px;
		border: 1px solid transparent;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		text-align: left;
		color: var(--ink);
		transition: background 120ms, border-color 120ms;
	}
	.dd-item:hover {
		background: var(--high);
	}
	.dd-item.active {
		background: var(--accent-soft);
		border-color: var(--accent-border);
		color: var(--accent);
	}

	.dd-item-main {
		display: flex;
		flex-direction: column;
		min-width: 0;
		flex: 1;
		gap: 1px;
	}
	.dd-item-label {
		font-size: 12.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.dd-item-sub {
		font-size: 10.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.dd-item-badge {
		font-size: 9.5px;
		font-weight: 700;
		padding: 2px 6px;
		border-radius: 5px;
		background: var(--vault-soft);
		color: var(--vault);
		flex-shrink: 0;
	}

	@keyframes ddDropIn {
		from {
			opacity: 0;
			transform: translateY(-4px) scale(0.985);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}
	@keyframes ddDropUp {
		from {
			opacity: 0;
			transform: translateY(4px) scale(0.985);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}
</style>
