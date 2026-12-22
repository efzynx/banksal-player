<script lang="ts">
	import NativeTitleBar from '$lib/components/NativeTitleBar.svelte';
	import SpatialRail from '$lib/components/SpatialRail.svelte';
	import CapsuleBar from '$lib/components/CapsuleBar.svelte';
	import QueueDrawer from '$lib/components/QueueDrawer.svelte';
	import TrackInspectorModal from '$lib/components/TrackInspectorModal.svelte';
	import AudioPipelineModal from '$lib/components/AudioPipelineModal.svelte';
	import LivePipelineModal from '$lib/components/LivePipelineModal.svelte';
	import DownloadQueueModal from '$lib/components/DownloadQueueModal.svelte';
	import Icon from '$lib/components/Icon.svelte';

	import LoginView from '$lib/views/LoginView.svelte';
	import HomeView from '$lib/views/HomeView.svelte';
	import BrowseView from '$lib/views/BrowseView.svelte';
	import CollectionsView from '$lib/views/CollectionsView.svelte';
	import VaultView from '$lib/views/VaultView.svelte';
	import OfflineView from '$lib/views/OfflineView.svelte';
	import SettingsView from '$lib/views/SettingsView.svelte';
	import ProfileView from '$lib/views/ProfileView.svelte';
	import TurntableView from '$lib/views/TurntableView.svelte';

	import { app } from '$lib/stores/app.svelte';
</script>

<div class="app-root">
	<NativeTitleBar />

	{#if !app.loggedIn || app.showAddAccount}
		<LoginView />
	{:else}
		<div class="workspace">
			<SpatialRail />

			<main class="content">
				{#if app.activeRoute === 'home'}
					<HomeView />
				{:else if app.activeRoute === 'browse'}
					<BrowseView />
				{:else if app.activeRoute === 'collections'}
					<CollectionsView />
				{:else if app.activeRoute === 'vault'}
					<VaultView />
				{:else if app.activeRoute === 'offline'}
					<OfflineView />
				{:else if app.activeRoute === 'settings'}
					<SettingsView />
				{:else if app.activeRoute === 'profile'}
					<ProfileView />
				{/if}
			</main>

			<QueueDrawer />
		</div>

		{#if !app.nowOpen}
			<CapsuleBar />
		{:else}
			<TurntableView />
		{/if}
	{/if}

	<TrackInspectorModal />
	<AudioPipelineModal />
	<LivePipelineModal />
	<DownloadQueueModal />

	{#if app.toastText}
		<div class="toast" role="status">
			<span>{app.toastText}</span>
			<button
				class="tactile-round subtle"
				style="width: 26px; height: 26px;"
				onclick={() => app.dismissToast()}
				aria-label="Dismiss notification"
			>
				<Icon name="close" size={14} />
			</button>
		</div>
	{/if}
</div>

<style>
	.app-root {
		width: 100vw;
		height: 100vh;
		display: flex;
		flex-direction: column;
		background: var(--canvas);
		color: var(--ink);
		overflow: hidden;
		position: relative;
	}
	.workspace {
		flex: 1;
		min-height: 0;
		display: flex;
		overflow: hidden;
	}
	.content {
		flex: 1;
		min-width: 0;
		height: 100%;
		display: flex;
		overflow: hidden;
		contain: layout style;
	}
	.toast {
		position: fixed;
		top: 52px;
		left: 50%;
		transform: translateX(-50%);
		max-width: min(760px, calc(100vw - 40px));
		padding: 10px 12px 10px 16px;
		border-radius: 14px;
		background: var(--high);
		border: 1px solid var(--accent-border);
		box-shadow: var(--shadow-float);
		display: flex;
		align-items: center;
		gap: 12px;
		font-size: 12.5px;
		z-index: 120;
	}
</style>
