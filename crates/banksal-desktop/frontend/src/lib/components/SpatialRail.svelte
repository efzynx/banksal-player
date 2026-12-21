<script lang="ts">
	import Icon from './Icon.svelte';
	import { avatarUrl } from '$lib/api/tauri';
	import { app, type RouteId } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';

	const navItems: { id: RouteId; icon: string; key: string }[] = [
		{ id: 'home', icon: 'home', key: 'nav_home' },
		{ id: 'browse', icon: 'library_music', key: 'nav_browse' },
		{ id: 'collections', icon: 'favorite', key: 'nav_collections' },
		{ id: 'vault', icon: 'cloud', key: 'nav_vault' },
		{ id: 'offline', icon: 'offline_pin', key: 'nav_offline' },
		{ id: 'settings', icon: 'tune', key: 'nav_settings' }
	];

	const radius = 17;
	const circumference = 2 * Math.PI * radius;
	let dashOffset = $derived(
		circumference * (1 - Math.max(0, Math.min(1, app.vaultQuota.ratio)))
	);

	let avatarFailed = $state(false);
	let avSrc = $derived(app.activeAvatarKey ? avatarUrl(app.activeAvatarKey) : null);

	$effect(() => {
		// Reset fallback state whenever avatar key changes
		void app.activeAvatarKey;
		avatarFailed = false;
	});

	let displayName = $derived(
		app.activeDisplayName || app.profileData?.username || app.activeUsername || 'BANKSAL'
	);
	let handle = $derived(
		app.activeUsername || app.profileData?.user?.username || 'owner'
	);
	let initials = $derived(handle.slice(0, 2).toUpperCase() || 'BK');

	// Download queue summary for sidebar indicator
	let dlJobs = $derived(app.downloadQueue);
	let dlActive = $derived(
		dlJobs.filter((j) => j.status === 'downloading' || j.status === 'queued')
	);
	let dlFailed = $derived(dlJobs.filter((j) => j.status === 'failed').length);
	let dlCurrent = $derived(
		dlJobs.find((j) => j.status === 'downloading') ?? dlJobs.find((j) => j.status === 'queued') ?? dlJobs[0]
	);
	let dlRatio = $derived.by(() => {
		if (dlJobs.length === 0) return 0;
		const sum = dlJobs.reduce((acc, j) => acc + (j.status === 'done' ? 1 : j.ratio), 0);
		return Math.max(0, Math.min(1, sum / dlJobs.length));
	});
	let dlDashOffset = $derived(circumference * (1 - dlRatio));
	let dlPct = $derived(Math.round(dlRatio * 100));
</script>

<aside class="rail" class:expanded={app.sidebarExpanded}>
	<div class="top">
		<div class="brand-row">
			<button class="brand-btn" onclick={() => app.navigate('home')} aria-label="BANKSAL Home">
				<span class="brand-mark">
					<Icon name="graphic_eq" size={20} color="var(--on-primary)" />
				</span>
				{#if app.sidebarExpanded}
					<span class="brand-text">
						<strong>BANKSAL</strong>
						<small>Native Lossless</small>
					</span>
				{/if}
			</button>

			{#if app.sidebarExpanded}
				<button
					class="tactile-round collapse-btn"
					onclick={() => app.toggleSidebar()}
					title={t('collapse_sidebar', app.isEnglish)}
					aria-label={t('collapse_sidebar', app.isEnglish)}
				>
					<Icon name="chevron_left" size={16} />
				</button>
			{/if}
		</div>

		{#if !app.sidebarExpanded}
			<button
				class="expand-pill neu-raised"
				onclick={() => app.toggleSidebar()}
				title={t('expand_sidebar', app.isEnglish)}
				aria-label={t('expand_sidebar', app.isEnglish)}
			>
				<Icon name="chevron_right" size={15} />
			</button>
		{/if}

		<nav class="nav">
			{#each navItems as item}
				{@const active = app.activeRoute === item.id}
				<button
					class="rail-item"
					class:active
					onclick={() => app.navigate(item.id)}
					title={app.sidebarExpanded ? undefined : t(item.key, app.isEnglish)}
				>
					<span class="rail-box" class:neu-raised={!active} class:neu-recessed={active}>
						<Icon
							name={item.icon}
							size={19}
							color={active ? 'var(--accent)' : 'currentColor'}
						/>
					</span>
					<span class="rail-caption">{t(item.key, app.isEnglish)}</span>
				</button>
			{/each}
		</nav>
	</div>

	<div class="bottom">
		{#if app.sidebarExpanded}
			{#if dlJobs.length > 0}
				<button
					data-download-trigger
					class="dl-card"
					class:active={app.downloadPopupOpen}
					class:has-err={dlFailed > 0 && dlActive.length === 0}
					class:neu-raised={!app.downloadPopupOpen}
					class:neu-recessed={app.downloadPopupOpen}
					onclick={() => (app.downloadPopupOpen = !app.downloadPopupOpen)}
				>
					<div class="vault-card-head">
						<span class="dl-card-lbl">
							<Icon
								name={dlFailed > 0 && dlActive.length === 0 ? 'close' : 'download'}
								size={13}
								color={dlFailed > 0 && dlActive.length === 0 ? 'var(--error)' : 'var(--accent)'}
							/>
							{app.isEnglish ? 'Downloads' : 'Unduhan'} ({dlActive.length > 0
								? dlActive.length
								: dlJobs.length})
						</span>
						<span class="dl-card-pct" class:err={dlFailed > 0 && dlActive.length === 0}>
							{dlActive.length > 0
								? `${dlPct}%`
								: dlFailed > 0
									? `${dlFailed} !`
									: '100%'}
						</span>
					</div>
					<div class="vault-bar">
						<div
							class="dl-bar-fill"
							class:err={dlFailed > 0 && dlActive.length === 0}
							style="width: {Math.max(4, dlPct)}%;"
						></div>
					</div>
					<span class="vault-card-sub">
						{dlCurrent?.title || (app.isEnglish ? 'View queue' : 'Lihat antrean')}
					</span>
				</button>
			{/if}

			<button
				class="vault-card neu-recessed"
				onclick={() => app.navigate('vault')}
				title={app.vaultQuota.text}
			>
				<div class="vault-card-head">
					<span class="vault-card-lbl">Vault</span>
					<span class="vault-card-pct">{app.vaultQuota.pct}</span>
				</div>
				<div class="vault-bar">
					<div
						class="vault-bar-fill"
						style="width: {Math.max(app.vaultQuota.ratio > 0 ? 4 : 0, Math.min(100, app.vaultQuota.ratio * 100))}%;"
					></div>
				</div>
				<span class="vault-card-sub">{app.vaultQuota.text}</span>
			</button>

			<button
				class="footer-row neu-raised"
				onclick={() => app.toggleTheme()}
				aria-label="Toggle theme"
			>
				<span class="footer-icon">
					<Icon name={app.isDark ? 'light_mode' : 'dark_mode'} size={16} />
				</span>
				<span class="footer-label">{app.isDark ? 'Hi-Fi Dark' : 'Retro Sage'}</span>
			</button>

			<button
				class="profile-row"
				class:active={app.activeRoute === 'profile'}
				class:neu-raised={app.activeRoute !== 'profile'}
				class:neu-recessed={app.activeRoute === 'profile'}
				onclick={() => app.navigate('profile')}
				aria-label={t('nav_profile', app.isEnglish)}
			>
				<span class="avatar-circle">
					{#if avSrc && !avatarFailed}
						<img src={avSrc} alt={displayName} onerror={() => (avatarFailed = true)} />
					{:else}
						<span class="avatar-init">{initials}</span>
					{/if}
				</span>
				<span class="profile-meta">
					<strong>{displayName}</strong>
					<small>@{handle}</small>
				</span>
			</button>
		{:else}
			{#if dlJobs.length > 0}
				<button
					data-download-trigger
					class="quota-ring dl-ring"
					class:active={app.downloadPopupOpen}
					onclick={() => (app.downloadPopupOpen = !app.downloadPopupOpen)}
					title={app.isEnglish
						? `Download queue (${dlActive.length} active · ${dlPct}%)`
						: `Antrean unduhan (${dlActive.length} aktif · ${dlPct}%)`}
				>
					<svg width="42" height="42" viewBox="0 0 42 42">
						<circle
							cx="21"
							cy="21"
							r={radius}
							fill="none"
							stroke="var(--border-solid)"
							stroke-width="3"
						/>
						<circle
							cx="21"
							cy="21"
							r={radius}
							fill="none"
							stroke={dlFailed > 0 && dlActive.length === 0 ? 'var(--error)' : 'var(--accent)'}
							stroke-width="3"
							stroke-linecap="round"
							stroke-dasharray={circumference}
							stroke-dashoffset={dlDashOffset}
							transform="rotate(-90 21 21)"
						/>
					</svg>
					<span class="dl-ring-pct" class:err={dlFailed > 0 && dlActive.length === 0}>
						{#if dlActive.length > 0}
							{dlPct}%
						{:else if dlFailed > 0}
							!
						{:else}
							✓
						{/if}
					</span>
				</button>
			{/if}

			<button
				class="quota-ring"
				onclick={() => app.navigate('vault')}
				title={app.vaultQuota.text}
			>
				<svg width="42" height="42" viewBox="0 0 42 42">
					<circle
						cx="21"
						cy="21"
						r={radius}
						fill="none"
						stroke="var(--border-solid)"
						stroke-width="3"
					/>
					{#if app.vaultQuota.ratio > 0.005}
						<circle
							cx="21"
							cy="21"
							r={radius}
							fill="none"
							stroke="var(--vault)"
							stroke-width="3"
							stroke-linecap="round"
							stroke-dasharray={circumference}
							stroke-dashoffset={dashOffset}
							transform="rotate(-90 21 21)"
						/>
					{/if}
				</svg>
				<span class="quota-pct">{app.vaultQuota.pct}</span>
			</button>

			<button
				class="tactile-round"
				style="width: 38px; height: 38px;"
				onclick={() => app.toggleTheme()}
				aria-label="Toggle theme"
			>
				<Icon name={app.isDark ? 'light_mode' : 'dark_mode'} size={17} />
			</button>

			<button
				class="tactile-round avatar-btn"
				class:active={app.activeRoute === 'profile'}
				onclick={() => app.navigate('profile')}
				title={`${displayName} (@${handle})`}
				aria-label={t('nav_profile', app.isEnglish)}
			>
				{#if avSrc && !avatarFailed}
					<img src={avSrc} alt={displayName} onerror={() => (avatarFailed = true)} />
				{:else}
					<span class="avatar-init">{initials}</span>
				{/if}
			</button>
		{/if}
	</div>
</aside>

<style>
	.rail {
		width: 72px;
		flex-shrink: 0;
		background: var(--surface);
		border-right: 1px solid var(--border);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: space-between;
		padding: 12px 8px 16px;
		transition: width 220ms var(--ease-out), padding 220ms var(--ease-out);
		overflow: hidden;
		z-index: 10;
	}
	:global([data-neumorphism="true"]) .rail {
		box-shadow: 6px 0 22px var(--neu-raise-shadow);
	}
	.rail.expanded {
		width: 228px;
		align-items: stretch;
		padding: 14px 12px 16px;
	}

	.top,
	.nav,
	.bottom {
		display: flex;
		flex-direction: column;
		align-items: center;
		width: 100%;
	}
	.rail.expanded .top,
	.rail.expanded .nav,
	.rail.expanded .bottom {
		align-items: stretch;
	}
	.top {
		gap: 10px;
	}
	.nav {
		gap: 5px;
		margin-top: 2px;
	}
	.bottom {
		gap: 10px;
	}

	.brand-row {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		width: 100%;
	}
	.rail.expanded .brand-row {
		justify-content: space-between;
	}
	.brand-btn {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
		text-align: left;
	}
	.brand-mark {
		width: 42px;
		height: 42px;
		border-radius: 13px;
		background: linear-gradient(135deg, var(--accent) 0%, var(--primary) 100%);
		display: flex;
		align-items: center;
		justify-content: center;
		box-shadow: 0 6px 16px rgba(0, 0, 0, 0.35);
		transition: transform 150ms var(--ease-spring);
		flex-shrink: 0;
	}
	:global([data-neumorphism="true"]) .brand-mark {
		box-shadow:
			0 6px 18px color-mix(in srgb, var(--accent) 34%, transparent),
			4px 4px 10px var(--neu-raise-shadow),
			inset 0 1px 0 rgba(255, 255, 255, 0.32);
	}
	.brand-btn:hover .brand-mark {
		transform: scale(1.04);
	}
	.brand-text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}
	.brand-text strong {
		font-size: 14px;
		font-weight: 700;
		letter-spacing: 0.6px;
		color: var(--ink);
		white-space: nowrap;
	}
	.brand-text small {
		font-size: 10px;
		color: var(--soft);
		white-space: nowrap;
	}

	.collapse-btn {
		width: 30px;
		height: 30px;
	}
	.expand-pill {
		width: 36px;
		height: 22px;
		border-radius: 8px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--soft);
		display: flex;
		align-items: center;
		justify-content: center;
		transition: all 140ms var(--ease-out);
	}
	.expand-pill:hover {
		color: var(--ink);
		border-color: var(--accent-border);
	}

	.rail-item {
		width: 56px;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 4px;
		padding: 2px 0;
		color: var(--soft);
		transition: all 150ms var(--ease-out);
		border-radius: 14px;
	}
	.rail-item:hover {
		color: var(--ink);
	}
	.rail-item.active {
		color: var(--ink);
	}
	.rail-box {
		width: 44px;
		height: 44px;
		border-radius: 14px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		transition: all 160ms var(--ease-out);
	}
	.rail-item:hover .rail-box {
		background: var(--high);
	}
	.rail-item.active .rail-box {
		background: var(--high);
		border-color: var(--accent-border);
	}
	.rail-caption {
		font-size: 10px;
		font-weight: 600;
		max-width: 56px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	/* Expanded nav items */
	.rail.expanded .rail-item {
		width: 100%;
		flex-direction: row;
		align-items: center;
		gap: 11px;
		padding: 6px 10px 6px 6px;
		border: 1px solid transparent;
	}
	.rail.expanded .rail-item:hover {
		background: var(--low);
		border-color: var(--border-soft);
	}
	.rail.expanded .rail-item.active {
		background: var(--low);
		border-color: var(--accent-border);
	}
	:global([data-neumorphism="true"]) .rail.expanded .rail-item.active {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 6px var(--neu-recess-hi);
	}
	.rail.expanded .rail-box {
		width: 34px;
		height: 34px;
		border-radius: 10px;
	}
	.rail.expanded .rail-caption {
		font-size: 13px;
		font-weight: 600;
		max-width: none;
		flex: 1;
		text-align: left;
	}
	.rail.expanded .rail-item.active .rail-caption {
		color: var(--accent);
	}

	/* Bottom — collapsed */
	.quota-ring {
		position: relative;
		width: 42px;
		height: 42px;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.quota-pct {
		position: absolute;
		font-size: 9px;
		font-weight: 700;
		color: var(--vault);
	}
	.dl-ring {
		border-radius: 999px;
		transition: transform 140ms var(--ease-out);
	}
	.dl-ring:hover {
		transform: scale(1.06);
	}
	.dl-ring.active {
		box-shadow: 0 0 0 2px var(--accent-soft);
	}
	.dl-ring-pct {
		position: absolute;
		font-size: 9px;
		font-weight: 700;
		color: var(--accent);
	}
	.dl-ring-pct.err {
		color: var(--error);
		font-size: 12px;
	}
	.dl-card {
		padding: 9px 11px;
		border-radius: 14px;
		background: var(--base);
		border: 1px solid var(--accent-border);
		display: flex;
		flex-direction: column;
		gap: 5px;
		text-align: left;
		transition: border-color 150ms, background 150ms;
	}
	.dl-card.has-err {
		border-color: rgba(248, 113, 113, 0.55);
	}
	.dl-card-lbl {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		color: var(--ink);
		font-size: 11px;
		font-weight: 700;
	}
	.dl-card-pct {
		color: var(--accent);
		font-size: 11px;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}
	.dl-card-pct.err {
		color: var(--error);
	}
	.dl-bar-fill {
		height: 100%;
		border-radius: 999px;
		background: var(--accent);
		transition: width 160ms linear;
	}
	.dl-bar-fill.err {
		background: var(--error);
	}
	.avatar-btn {
		width: 40px;
		height: 40px;
		padding: 0;
		overflow: hidden;
		border-radius: 13px;
	}
	.avatar-btn.active {
		border-color: var(--accent-border);
		box-shadow: 0 0 0 2px var(--accent-soft);
	}
	.avatar-btn img,
	.avatar-circle img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}
	.avatar-init {
		font-size: 12px;
		font-weight: 700;
		color: var(--accent);
	}

	/* Bottom — expanded */
	.vault-card {
		padding: 10px 12px;
		border-radius: 14px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 6px;
		text-align: left;
		transition: border-color 150ms;
	}
	.vault-card:hover {
		border-color: var(--vault-border);
	}
	.vault-card-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-size: 11px;
		font-weight: 700;
	}
	.vault-card-lbl {
		color: var(--soft);
	}
	.vault-card-pct {
		color: var(--vault);
	}
	.vault-bar {
		height: 5px;
		border-radius: 999px;
		background: var(--base);
		overflow: hidden;
	}
	.vault-bar-fill {
		height: 100%;
		border-radius: 999px;
		background: var(--vault);
		transition: width 260ms var(--ease-out);
	}
	.vault-card-sub {
		font-size: 10px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.footer-row {
		height: 38px;
		padding: 0 11px;
		border-radius: 12px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		gap: 9px;
		color: var(--soft);
		font-size: 12.5px;
		font-weight: 600;
		transition: color 140ms, border-color 140ms;
	}
	.footer-row:hover {
		color: var(--ink);
		border-color: var(--border-solid);
	}
	.footer-icon {
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.footer-label {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.profile-row {
		padding: 7px 9px;
		border-radius: 14px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		gap: 10px;
		text-align: left;
		transition: border-color 150ms, background 150ms;
	}
	.profile-row:hover {
		border-color: var(--border-solid);
	}
	.profile-row.active {
		border-color: var(--accent-border);
	}
	.avatar-circle {
		width: 34px;
		height: 34px;
		border-radius: 11px;
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.profile-meta {
		display: flex;
		flex-direction: column;
		min-width: 0;
		flex: 1;
	}
	.profile-meta strong {
		font-size: 12.5px;
		font-weight: 700;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.profile-meta small {
		font-size: 10.5px;
		color: var(--soft);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
</style>
