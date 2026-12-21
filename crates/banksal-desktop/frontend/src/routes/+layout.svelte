<script lang="ts">
	import '$lib/styles/tokens.css';
	import { onMount } from 'svelte';
	import { app } from '$lib/stores/app.svelte';

	let { children } = $props();

	onMount(() => {
		void app.init();

		// Matikan context menu bawaan browser (Back/Forward/Stop/Reload) di luar input teks
		const onContextMenu = (e: MouseEvent) => {
			const target = e.target as HTMLElement | null;
			if (
				target &&
				(target.tagName === 'INPUT' ||
					target.tagName === 'TEXTAREA' ||
					target.isContentEditable)
			) {
				return;
			}
			e.preventDefault();
		};

		// Ganti shortcut reload browser (F5 / Ctrl+R / Cmd+R) dengan soft-refresh data tanpa memutus audio
		const onKeyDown = (e: KeyboardEvent) => {
			if (
				e.key === 'F5' ||
				((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r')
			) {
				e.preventDefault();
				void app.softRefresh(true);
			}
		};

		window.addEventListener('contextmenu', onContextMenu);
		window.addEventListener('keydown', onKeyDown);
		return () => {
			window.removeEventListener('contextmenu', onContextMenu);
			window.removeEventListener('keydown', onKeyDown);
		};
	});
</script>

{@render children()}
