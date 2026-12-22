<script lang="ts">
	import Icon from './Icon.svelte';
	import BrandLogo from './BrandLogo.svelte';
	import TierBadge from './TierBadge.svelte';
	import { avatarUrl, invoke } from '$lib/api/tauri';
	import { app, type RouteId } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { BootstrapDto } from '$lib/types/ipc';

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
	let acctMenuOpen = $state(false);
	let schemeMenuOpen = $state(false);
	let brokenMenuAvatars = $state<Record<string, boolean>>({});

	const colorSchemes: { code: string; label: string; swatch: string }[] = [
		{ code: 'amber', label: 'Amber', swatch: '#E0A75E' },
		{ code: 'emerald', label: 'Emerald', swatch: '#34D399' },
		{ code: 'cobalt', label: 'Cobalt', swatch: '#60A5FA' },
		{ code: 'rose', label: 'Rose', swatch: '#FB7185' },
		{ code: 'monochrome', label: 'Mono', swatch: '#D4D4DC' }
	];

	function handleThemeContextMenu(e: MouseEvent) {
		e.preventDefault();
		e.stopPropagation();
		acctMenuOpen = false;
		schemeMenuOpen = !schemeMenuOpen;
	}

	async function handlePickScheme(code: string) {
		schemeMenuOpen = false;
		await app.setColorScheme(code);
	}

	async function handleQuickSwitch(accountId: string) {
		acctMenuOpen = false;
		try {
			const boot = await invoke<BootstrapDto>('switch_account', { accountId });
			app.applyBootstrap(boot);
			await app.refreshActiveRoute();
		} catch (err) {
			app.showToast(String(err));
		}
	}

	function handleOpenAddAccount() {
		acctMenuOpen = false;
		app.showAddAccount = true;
	}

	function portal(node: HTMLElement) {
		document.body.appendChild(node);
		return {
			destroy() {
				node.remove();
			}
		};
	}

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
					<BrandLogo variant="icon" size={42} />
				</span>
				{#if app.sidebarExpanded}
					<span class="brand-text">
						<strong>BANKSAL</strong>
						<small>Private Music Library</small>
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
				oncontextmenu={handleThemeContextMenu}
				title={app.isEnglish
					? 'Click: toggle theme · Right-click: color scheme'
					: 'Klik: ganti tema · Klik kanan: pilih skema warna'}
				aria-label="Toggle theme"
			>
				<span class="footer-icon">
					<Icon name={app.isDark ? 'light_mode' : 'dark_mode'} size={16} />
				</span>
				<span class="footer-label">{app.isDark ? 'Hi-Fi Dark' : 'Retro Sage'}</span>
				<span class="scheme-dot-mini" style="background: var(--accent);"></span>
			</button>

			<button
				class="profile-row"
				class:active={acctMenuOpen || app.activeRoute === 'profile'}
				class:neu-raised={!acctMenuOpen && app.activeRoute !== 'profile'}
				class:neu-recessed={acctMenuOpen || app.activeRoute === 'profile'}
				onclick={() => (acctMenuOpen = !acctMenuOpen)}
				title={app.isEnglish ? 'Accounts & Profile' : 'Akun & Profil'}
				aria-label={app.isEnglish ? 'Accounts & Profile' : 'Akun & Profil'}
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
				<span class="profile-chev">
					<Icon name={acctMenuOpen ? 'expand_more' : 'chevron_right'} size={15} />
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
				class:active={schemeMenuOpen}
				onclick={() => app.toggleTheme()}
				oncontextmenu={handleThemeContextMenu}
				title={app.isEnglish
					? 'Click: toggle theme · Right-click: color scheme'
					: 'Klik: ganti tema · Klik kanan: pilih skema warna'}
				aria-label="Toggle theme"
			>
				<Icon name={app.isDark ? 'light_mode' : 'dark_mode'} size={17} />
			</button>

			<button
				class="tactile-round avatar-btn"
				class:active={acctMenuOpen || app.activeRoute === 'profile'}
				onclick={() => (acctMenuOpen = !acctMenuOpen)}
				title={`${displayName} (@${handle}) · ${app.isEnglish ? 'Switch or open profile' : 'Ganti akun atau buka profil'}`}
				aria-label={app.isEnglish ? 'Accounts & Profile' : 'Akun & Profil'}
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

{#if acctMenuOpen}
	<div
		use:portal
		class="acct-backdrop"
		role="presentation"
		onclick={() => (acctMenuOpen = false)}
	>
		<div
			class="acct-popover surface-card"
			style="left: {app.sidebarExpanded ? 236 : 80}px;"
			role="dialog"
			aria-label={app.isEnglish ? 'Accounts' : 'Akun'}
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.key === 'Escape' && (acctMenuOpen = false)}
		>
			<div class="acct-pop-head">
				<strong>{app.isEnglish ? 'Accounts' : 'Kelola Akun'}</strong>
				<button
					type="button"
					class="tactile-round subtle"
					style="width: 24px; height: 24px;"
					onclick={() => (acctMenuOpen = false)}
					aria-label="Close"
				>
					<Icon name="close" size={13} />
				</button>
			</div>

			<div class="acct-pop-list">
				{#each app.savedAccounts as acct}
					{@const acctAv = acct.avatar_cache_key ? avatarUrl(acct.avatar_cache_key) : null}
					<button
						type="button"
						class="acct-pop-row"
						class:active={acct.active}
						onclick={() => {
							if (acct.active) {
								acctMenuOpen = false;
								void app.navigate('profile');
							} else {
								void handleQuickSwitch(acct.id);
							}
						}}
					>
						<span class="acct-pop-av">
							{#if acctAv && !brokenMenuAvatars[acct.avatar_cache_key]}
								<img
									src={acctAv}
									alt={acct.username}
									onerror={() =>
										(brokenMenuAvatars = {
											...brokenMenuAvatars,
											[acct.avatar_cache_key]: true
										})}
								/>
							{:else}
								{acct.initials}
							{/if}
						</span>
						<span class="acct-pop-meta">
							<strong>{acct.username}</strong>
							<TierBadge tier={acct.tier} size="sm" />
						</span>
						{#if acct.active}
							<span class="acct-active-dot"></span>
						{/if}
					</button>
				{/each}
			</div>

			<div class="acct-pop-actions">
				<button type="button" class="btn-primary acct-add-btn" onclick={handleOpenAddAccount}>
					<Icon name="add" size={15} color="var(--on-primary)" />
					{app.isEnglish ? 'Add account' : 'Tambah akun baru'}
				</button>
				<button
					type="button"
					class="btn-secondary acct-prof-btn"
					onclick={() => {
						acctMenuOpen = false;
						void app.navigate('profile');
					}}
				>
					<Icon name="person" size={14} />
					{app.isEnglish ? 'Open profile' : 'Buka profil'}
				</button>
			</div>
		</div>
	</div>
{/if}

{#if schemeMenuOpen}
	<div
		use:portal
		class="acct-backdrop"
		role="presentation"
		onclick={() => (schemeMenuOpen = false)}
		oncontextmenu={(e) => {
			e.preventDefault();
			schemeMenuOpen = false;
		}}
	>
		<div
			class="scheme-popover surface-card"
			style="left: {app.sidebarExpanded ? 236 : 80}px;"
			role="dialog"
			aria-label={t('color_scheme', app.isEnglish)}
			tabindex="-1"
			onclick={(e) => e.stopPropagation()}
			onkeydown={(e) => e.key === 'Escape' && (schemeMenuOpen = false)}
		>
			<div class="acct-pop-head">
				<strong>{t('color_scheme', app.isEnglish)}</strong>
				<button
					type="button"
					class="tactile-round subtle"
					style="width: 24px; height: 24px;"
					onclick={() => (schemeMenuOpen = false)}
					aria-label="Close"
				>
					<Icon name="close" size={13} />
				</button>
			</div>
			<div class="scheme-list">
				{#each colorSchemes as sc}
					{@const active = app.colorScheme === sc.code}
					<button
						type="button"
						class="scheme-row"
						class:active
						onclick={() => void handlePickScheme(sc.code)}
					>
						<span class="scheme-swatch" style="background: {sc.swatch};"></span>
						<span class="scheme-name">{sc.label}</span>
						{#if active}
							<Icon name="check" size={14} color="var(--accent)" />
						{/if}
					</button>
				{/each}
			</div>
		</div>
	</div>
{/if}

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
		border-radius: 11px;
		display: flex;
		align-items: center;
		justify-content: center;
		box-shadow: 0 4px 12px rgba(0, 0, 0, 0.28);
		transition: transform 150ms var(--ease-spring);
		flex-shrink: 0;
	}
	:global([data-neumorphism="true"]) .brand-mark {
		box-shadow:
			0 4px 14px rgba(0, 0, 0, 0.34),
			-2px -2px 8px var(--neu-raise-hi);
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
		flex: 1;
		text-align: left;
	}
	.scheme-dot-mini {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		flex-shrink: 0;
	}
	:global(.scheme-popover) {
		position: fixed;
		bottom: 64px;
		width: 214px;
		padding: 12px;
		border-radius: 16px;
		display: flex;
		flex-direction: column;
		gap: 8px;
		z-index: 106;
	}
	:global(.scheme-list) {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	:global(.scheme-row) {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 7px 10px;
		border-radius: 10px;
		border: 1px solid transparent;
		background: var(--low);
		color: var(--ink);
		font-size: 12.5px;
		font-weight: 600;
		text-align: left;
		transition: border-color 140ms, background 140ms;
	}
	:global(.scheme-row:hover) {
		background: var(--high);
		border-color: var(--border-solid);
	}
	:global(.scheme-row.active) {
		border-color: var(--accent-border);
		background: var(--lowest);
		color: var(--accent);
	}
	:global(.scheme-swatch) {
		width: 14px;
		height: 14px;
		border-radius: 50%;
		flex-shrink: 0;
		border: 1px solid rgba(255, 255, 255, 0.2);
	}
	:global(.scheme-name) {
		flex: 1;
	}

	.profile-row {
		width: 100%;
		min-width: 0;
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
	.profile-chev {
		color: var(--soft);
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
	}
	:global(.acct-backdrop) {
		position: fixed;
		inset: 0;
		z-index: 105;
	}
	:global(.acct-popover) {
		position: fixed;
		bottom: 16px;
		width: 272px;
		padding: 14px;
		border-radius: 18px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		z-index: 106;
	}
	:global(.acct-pop-head) {
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-size: 13px;
		color: var(--ink);
	}
	:global(.acct-pop-list) {
		display: flex;
		flex-direction: column;
		gap: 6px;
		max-height: 210px;
		overflow-y: auto;
	}
	:global(.acct-pop-row) {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 8px 10px;
		border-radius: 12px;
		background: var(--low);
		border: 1px solid var(--border-soft);
		text-align: left;
		transition: border-color 140ms, background 140ms;
	}
	:global(.acct-pop-row:hover) {
		border-color: var(--accent-border);
	}
	:global(.acct-pop-row.active) {
		border-color: var(--accent-border);
		background: var(--lowest);
	}
	:global(.acct-pop-av) {
		width: 34px;
		height: 34px;
		border-radius: 10px;
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
		color: var(--accent);
		font-size: 11px;
		font-weight: 700;
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	:global(.acct-pop-av img) {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	:global(.acct-pop-meta) {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 3px;
	}
	:global(.acct-pop-meta strong) {
		font-size: 12.5px;
		font-weight: 700;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		max-width: 100%;
	}
	:global(.acct-active-dot) {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--vault);
		box-shadow: 0 0 8px var(--vault);
		flex-shrink: 0;
	}
	:global(.acct-pop-actions) {
		display: flex;
		flex-direction: column;
		gap: 6px;
		padding-top: 4px;
		border-top: 1px solid var(--border);
	}
	:global(.acct-add-btn),
	:global(.acct-prof-btn) {
		width: 100%;
		height: 36px;
		font-size: 12px;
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
