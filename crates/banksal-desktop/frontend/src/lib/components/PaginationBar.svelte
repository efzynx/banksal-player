<script lang="ts">
	import Icon from './Icon.svelte';
	import { app } from '$lib/stores/app.svelte';

	interface Props {
		page: number;
		total: number;
		pageSize?: number;
		onchange: (nextPage: number) => void;
	}

	let { page, total, pageSize = 25, onchange }: Props = $props();

	let totalPages = $derived(Math.max(1, Math.ceil(total / pageSize)));
	let safePage = $derived(Math.max(1, Math.min(page, totalPages)));
	let startNum = $derived(total === 0 ? 0 : (safePage - 1) * pageSize + 1);
	let endNum = $derived(Math.min(total, safePage * pageSize));

	let visiblePages = $derived.by(() => {
		const pages: (number | 'dots')[] = [];
		if (totalPages <= 7) {
			for (let i = 1; i <= totalPages; i++) pages.push(i);
			return pages;
		}
		pages.push(1);
		if (safePage > 3) pages.push('dots');
		const lo = Math.max(2, safePage - 1);
		const hi = Math.min(totalPages - 1, safePage + 1);
		for (let i = lo; i <= hi; i++) pages.push(i);
		if (safePage < totalPages - 2) pages.push('dots');
		pages.push(totalPages);
		return pages;
	});

	function go(p: number) {
		const clamped = Math.max(1, Math.min(p, totalPages));
		if (clamped !== safePage) onchange(clamped);
	}
</script>

{#if total > pageSize}
	<div class="pager">
		<span class="pager-info">
			{startNum}–{endNum} {app.isEnglish ? 'of' : 'dari'} {total}
		</span>

		<div class="pager-btns">
			<button
				type="button"
				class="chip pager-nav"
				disabled={safePage <= 1}
				onclick={() => go(safePage - 1)}
				aria-label={app.isEnglish ? 'Previous page' : 'Halaman sebelumnya'}
			>
				<Icon name="chevron_left" size={14} />
				{app.isEnglish ? 'Prev' : 'Sebelumnya'}
			</button>

			{#each visiblePages as item}
				{#if item === 'dots'}
					<span class="pager-dots">…</span>
				{:else}
					<button
						type="button"
						class="chip pager-num"
						class:active={item === safePage}
						onclick={() => go(item)}
					>
						{item}
					</button>
				{/if}
			{/each}

			<button
				type="button"
				class="chip pager-nav"
				disabled={safePage >= totalPages}
				onclick={() => go(safePage + 1)}
				aria-label={app.isEnglish ? 'Next page' : 'Halaman berikutnya'}
			>
				{app.isEnglish ? 'Next' : 'Berikutnya'}
				<Icon name="chevron_right" size={14} />
			</button>
		</div>
	</div>
{/if}

<style>
	.pager {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding-top: 10px;
		margin-top: 4px;
		border-top: 1px solid var(--border);
		flex-wrap: wrap;
	}
	.pager-info {
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}
	.pager-btns {
		display: flex;
		align-items: center;
		gap: 5px;
		flex-wrap: wrap;
	}
	.pager-nav {
		height: 28px;
		padding: 0 9px;
		font-size: 11.5px;
	}
	.pager-nav:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}
	.pager-num {
		min-width: 28px;
		height: 28px;
		padding: 0 7px;
		font-family: var(--font-mono);
		font-size: 11px;
	}
	.pager-dots {
		font-size: 12px;
		color: var(--placeholder);
		padding: 0 3px;
	}
</style>
