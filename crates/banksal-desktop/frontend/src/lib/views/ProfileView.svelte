<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import EqualizerBars from '$lib/components/EqualizerBars.svelte';
	import TierBadge from '$lib/components/TierBadge.svelte';
	import { avatarUrl, invoke, pickImageFile } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { BootstrapDto, ProfileDataDto } from '$lib/types/ipc';

	let displayName = $state('');
	let email = $state('');
	let bio = $state('');
	let avatarPath = $state('');
	let currentPassword = $state('');
	let newPassword = $state('');
	let syncedUserKey = $state('');

	let data = $derived(app.profileData);
	let avSrc = $derived(data?.has_avatar ? avatarUrl(data.avatar_cache_key) : null);
	let brokenAcctAvatars = $state<Record<string, boolean>>({});

	let vaultRatio = $derived(
		Math.max(0, Math.min(1, data?.vault_quota.ratio ?? app.vaultQuota.ratio ?? 0))
	);
	let vaultPct = $derived(data?.vault_quota.pct ?? app.vaultQuota.pct ?? '0%');

	$effect(() => {
		const u = data?.user;
		const key = u ? `${u.id}:${u.username}` : '';
		if (key !== syncedUserKey) {
			syncedUserKey = key;
			displayName = u ? u.display || u.username : '';
			email = u?.email || '';
			bio = u?.bio || '';
			avatarPath = '';
			currentPassword = '';
			newPassword = '';
		}
	});

	async function handleRefresh() {
		try {
			const next = await invoke<ProfileDataDto>('refresh_stats');
			app.profileData = next;
			app.syncProfileMeta(next);
			brokenAcctAvatars = {};
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleSwitchAccount(id: string) {
		try {
			const boot = await invoke<BootstrapDto>('switch_account', { accountId: id });
			app.applyBootstrap(boot);
			await app.refreshActiveRoute();
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleLogout() {
		const boot = await invoke<BootstrapDto>('logout');
		app.applyBootstrap(boot);
	}

	async function handleBrowseAvatar() {
		const file = await pickImageFile();
		if (file) {
			avatarPath = file;
			await handleUploadAvatar();
		}
	}

	async function handleUploadAvatar() {
		if (!avatarPath.trim()) return;
		try {
			const next = await invoke<ProfileDataDto>('upload_avatar', { path: avatarPath });
			app.profileData = next;
			app.syncProfileMeta(next);
			brokenAcctAvatars = {};
			avatarPath = '';
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleSaveProfile() {
		try {
			const next = await invoke<ProfileDataDto>('save_profile', {
				displayName,
				bio,
				email
			});
			app.profileData = next;
			app.syncProfileMeta(next);
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleChangePassword() {
		try {
			await invoke('change_password', { currentPassword, newPassword });
			currentPassword = '';
			newPassword = '';
		} catch (err) {
			app.showToast(String(err));
		}
	}
</script>

<div class="profile-page page-enter">
	<div class="liner-grid">
		<!-- Left Column: Member Vinyl Sleeve (P01 / P02) -->
		<aside class="member-sleeve surface-card">
			<div class="sleeve-top">
				<div class="profile-record">
					<span class="rec-groove g1" aria-hidden="true"></span>
					<span class="rec-groove g2" aria-hidden="true"></span>
					<span class="rec-groove g3" aria-hidden="true"></span>

					<button
						type="button"
						class="rec-label"
						onclick={handleBrowseAvatar}
						title={app.isEnglish ? 'Change profile photo' : 'Ubah foto profil'}
					>
						{#if avSrc}
							<img src={avSrc} alt={data?.username ?? ''} />
						{:else}
							<Icon name="person" size={50} color="var(--accent)" />
						{/if}
						<span class="rec-spindle" class:subtle={!!avSrc} aria-hidden="true"></span>
					</button>
				</div>

				<div class="member-name">{data?.username ?? 'owner'}</div>

				<div class="member-badges">
					<TierBadge tier={data?.tier_label ?? 'FREE'} />
					{#if data?.is_owner}
						<TierBadge tier="OWNER" />
					{/if}
				</div>
			</div>

			<div class="sleeve-quota">
				<div class="sq-head">
					<span class="sq-lbl">Vault</span>
					<span class="sq-pct">{vaultPct}</span>
				</div>
				<div class="sq-track">
					<div class="sq-fill" style="width: {Math.max(vaultRatio > 0 ? 4 : 0, vaultRatio * 100)}%;"></div>
				</div>
				<small class="sq-sub">{data?.vault_quota.text ?? app.vaultQuota.text}</small>
			</div>

			<div class="sleeve-actions">
				<button
					type="button"
					class="text-action"
					class:active={app.profileTab === 'edit'}
					onclick={() => (app.profileTab = app.profileTab === 'edit' ? 'overview' : 'edit')}
				>
					<span>
						{app.profileTab === 'edit'
							? t('overview', app.isEnglish)
							: 'Edit'}
					</span>
					<span class="ta-rule"></span>
				</button>

				<button type="button" class="text-action danger" onclick={handleLogout}>
					<span>{t('sign_out', app.isEnglish)}</span>
					<span class="ta-rule"></span>
				</button>
			</div>
		</aside>

		<!-- Right Column: Editorial Liner Notes (Overview or Edit) -->
		<section class="liner-notes">
			{#if app.profileTab === 'overview'}
				<div class="liner-head">
					<h1>{app.isEnglish ? 'PROFILE' : 'PROFIL'}</h1>
					<button
						class="tactile-round"
						style="width: 34px; height: 34px;"
						onclick={handleRefresh}
						title={t('refresh', app.isEnglish)}
						aria-label="Refresh stats"
					>
						<Icon name="refresh" size={16} />
					</button>
				</div>

				<!-- Typographic Stats Ledger -->
				<div class="stats-block">
					<div class="hairline"></div>
					<div class="metrics-row">
						<div class="metric">
							<strong class="m-val">{data?.stats.total_plays ?? '0x'}</strong>
							<span class="m-lbl">{t('total_plays', app.isEnglish)}</span>
						</div>
						<span class="v-rule" aria-hidden="true"></span>
						<div class="metric">
							<strong class="m-val accent">{data?.stats.listen_time ?? '0m'}</strong>
							<span class="m-lbl">{t('listen_time', app.isEnglish)}</span>
						</div>
						<span class="v-rule" aria-hidden="true"></span>
						<div class="metric">
							<strong class="m-val vault">{data?.stats.hires_pct ?? '0%'}</strong>
							<span class="m-lbl">Hi-Res</span>
						</div>
						<span class="v-rule" aria-hidden="true"></span>
						<div class="metric">
							<strong class="m-val" title={data?.stats.top_album ?? ''}>
								{data?.stats.top_album ?? '—'}
							</strong>
							<span class="m-lbl">{t('top_album', app.isEnglish)}</span>
						</div>
					</div>
					<div class="hairline"></div>
				</div>

				<!-- 2-Column Editorial Charts (Sering Diputar & Top Artis) -->
				<div class="charts-grid">
					<div class="chart-col">
						<div class="chart-head">
							<h2>{t('frequently_played', app.isEnglish)}</h2>
							<button
								class="mono-link"
								onclick={() => invoke('play_track_in_list', { kind: 'top-songs', index: 0 })}
							>
								▶ {t('play_top', app.isEnglish)}
							</button>
						</div>

						<div class="ledger-list">
							{#each data?.stats.top_songs ?? [] as song, idx}
								{@const isCur = song.active || app.isCurrentTrack(song.id)}
								{#if idx > 0}
									<div class="hairline"></div>
								{/if}
								<button
									class="song-ledger-row"
									class:active={isCur}
									onclick={() =>
										invoke('play_track_in_list', { kind: 'top-songs', index: song.index })}
								>
									<span class="s-rank" class:first={song.is_first || isCur}>
										{#if isCur}
											<EqualizerBars playing={app.playback.playing} size={13} />
										{:else}
											{song.rank_str.replace('.', '')}
										{/if}
									</span>
									<strong class="s-title">{song.title}</strong>
									<span class="s-artist">{song.subtitle.split('·')[0].trim()}</span>
									<span class="s-plays" class:first={song.is_first || isCur}>
										{song.plays_str}
									</span>
								</button>
							{/each}
						</div>
					</div>

					<div class="chart-col">
						<div class="chart-head">
							<h2>{t('top_artists', app.isEnglish)}</h2>
						</div>

						<div class="ledger-list">
							{#each data?.stats.top_artists ?? [] as art, idx}
								<div class="artist-ledger-row">
									<span class="s-rank" class:first={idx === 0}>
										{art.rank_str.replace('.', '')}
									</span>
									<strong class="s-title">{art.artist}</strong>
									<div class="a-bar">
										<div
											class="a-fill"
											class:first={idx === 0}
											class:mid={idx === 1 || idx === 2}
											style="width: {Math.max(8, art.ratio * 100)}%;"
										></div>
									</div>
									<span class="s-plays">{art.stat_str}</span>
								</div>
							{/each}
						</div>
					</div>
				</div>

				<!-- Horizontal Account Tickets -->
				<div class="accounts-block">
					<div class="chart-head">
						<h2>{app.isEnglish ? 'Accounts' : 'Akun'}</h2>
						<button class="btn-secondary" style="height: 30px; padding: 0 12px; font-size: 11.5px;" onclick={() => (app.showAddAccount = true)}>
							<Icon name="add" size={14} />
							{app.isEnglish ? 'Add account' : 'Tambah akun'}
						</button>
					</div>

					<div class="tickets-grid">
						{#each data?.accounts ?? [] as acct}
							{@const acctAv = acct.avatar_cache_key ? avatarUrl(acct.avatar_cache_key) : null}
							<div class="ticket" class:active={acct.active}>
								<div class="ticket-left">
									<span class="t-av" class:active={acct.active}>
										{#if acctAv && !brokenAcctAvatars[acct.avatar_cache_key]}
											<img
												src={acctAv}
												alt={acct.username}
												onerror={() =>
													(brokenAcctAvatars = {
														...brokenAcctAvatars,
														[acct.avatar_cache_key]: true
													})}
											/>
										{:else}
											{acct.initials}
										{/if}
									</span>
									<div class="t-meta">
										<strong>{acct.username}</strong>
										<TierBadge tier={acct.tier} size="sm" />
									</div>
								</div>

								<div class="ticket-right">
									{#if acct.active}
										<span class="active-lamp" title="Active"></span>
									{:else}
										<button
											class="mono-link"
											onclick={() => handleSwitchAccount(acct.id)}
										>
											{t('use_account', app.isEnglish)}
										</button>
										<button
											class="rm-acct"
											onclick={async () => {
												await invoke('remove_account', { accountId: acct.id });
												await handleRefresh();
											}}
											aria-label="Remove account"
										>
											<Icon name="delete" size={13} />
										</button>
									{/if}
								</div>
							</div>
						{/each}
					</div>
				</div>
			{:else}
				<!-- Edit Profile & Security Liner View -->
				<div class="liner-head">
					<h1>{t('profile_account_title', app.isEnglish)}</h1>
					<button class="btn-secondary" onclick={() => (app.profileTab = 'overview')}>
						<Icon name="chevron_left" size={15} />
						{t('overview', app.isEnglish)}
					</button>
				</div>

				<div class="hairline"></div>

				<div class="edit-sections">
					<div class="edit-block">
						<h2>{t('profile_details', app.isEnglish)}</h2>
						<div class="edit-2col">
							<div class="field">
								<label for="p-dn">{t('display_name', app.isEnglish)}</label>
								<div class="input-box">
									<Icon name="person" size={15} color="var(--soft)" />
									<input id="p-dn" type="text" bind:value={displayName} />
								</div>
							</div>
							<div class="field">
								<label for="p-em">Email</label>
								<div class="input-box">
									<Icon name="public" size={15} color="var(--soft)" />
									<input id="p-em" type="email" bind:value={email} placeholder="owner@banksal.my.id" />
								</div>
							</div>
						</div>
						<div class="field">
							<label for="p-bio">Bio</label>
							<div class="input-box">
								<input id="p-bio" type="text" bind:value={bio} placeholder="FLAC enthusiast" />
							</div>
						</div>
						<div class="edit-actions">
							<button class="btn-primary" onclick={handleSaveProfile}>
								<Icon name="check" size={15} color="var(--on-primary)" />
								{t('save_profile', app.isEnglish)}
							</button>
							<span class="muted">{t('changes_sync', app.isEnglish)}</span>
						</div>
					</div>

					<div class="hairline"></div>

					<div class="edit-2col">
						<div class="edit-block">
							<h2>{t('profile_photo', app.isEnglish)}</h2>
							<div class="field">
								<label for="p-av">{t('avatar_path', app.isEnglish)}</label>
								<div class="input-box mono">
									<Icon name="folder_open" size={14} color="var(--soft)" />
									<input
										id="p-av"
										type="text"
										bind:value={avatarPath}
										placeholder="PNG/JPG · maks. 2 MB"
									/>
								</div>
							</div>
							<div class="edit-actions">
								<button class="btn-primary" onclick={handleBrowseAvatar}>
									<Icon name="upload" size={15} color="var(--on-primary)" />
									{t('upload', app.isEnglish)}
								</button>
								{#if data?.has_avatar}
									<button
										class="btn-secondary destructive"
										onclick={async () => {
											const next = await invoke<ProfileDataDto>('delete_avatar');
											app.profileData = next;
											app.syncProfileMeta(next);
										}}
									>
										<Icon name="delete" size={14} />
										{t('delete', app.isEnglish)}
									</button>
								{/if}
							</div>
						</div>

						<div class="edit-block">
							<h2>{t('change_password', app.isEnglish)}</h2>
							<div class="field">
								<label for="p-cur">{t('current_password', app.isEnglish)}</label>
								<div class="input-box">
									<Icon name="lock" size={15} color="var(--soft)" />
									<input id="p-cur" type="password" bind:value={currentPassword} placeholder="••••••••••••" />
								</div>
							</div>
							<div class="field">
								<label for="p-new">{t('new_password', app.isEnglish)}</label>
								<div class="input-box">
									<Icon name="lock" size={15} color="var(--soft)" />
									<input
										id="p-new"
										type="password"
										bind:value={newPassword}
										placeholder={t('min_8_chars', app.isEnglish)}
									/>
								</div>
							</div>
							<button class="btn-primary" onclick={handleChangePassword}>
								<Icon name="lock" size={15} color="var(--on-primary)" />
								{t('change_password', app.isEnglish)}
							</button>
						</div>
					</div>
				</div>
			{/if}
		</section>
	</div>
</div>

<style>
	.profile-page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 36px 36px 112px;
	}
	.liner-grid {
		display: grid;
		grid-template-columns: 356px minmax(0, 1fr);
		gap: 28px;
		align-items: start;
		max-width: 1480px;
	}
	@media (max-width: 1180px) {
		.liner-grid {
			grid-template-columns: 300px minmax(0, 1fr);
			gap: 22px;
		}
	}

	/* Left Member Vinyl Sleeve */
	.member-sleeve {
		border-radius: 24px;
		padding: 28px;
		min-height: 620px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: space-between;
		gap: 24px;
	}
	.sleeve-top {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 12px;
		width: 100%;
	}
	.profile-record {
		position: relative;
		width: 268px;
		height: 268px;
		border-radius: 50%;
		background: var(--lowest);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	:global([data-neumorphism="true"]) .profile-record {
		box-shadow:
			inset 5px 5px 14px var(--neu-recess-shadow),
			inset -3px -3px 10px var(--neu-recess-hi);
	}
	.rec-groove {
		position: absolute;
		border-radius: 50%;
		border: 1px solid var(--border-solid);
		pointer-events: none;
		opacity: 0.7;
	}
	.rec-groove.g1 { width: 220px; height: 220px; }
	.rec-groove.g2 { width: 178px; height: 178px; }
	.rec-groove.g3 { width: 140px; height: 140px; }

	.rec-label {
		position: relative;
		width: 132px;
		height: 132px;
		border-radius: 50%;
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		transition: transform 180ms var(--ease-spring);
	}
	.rec-label:hover {
		transform: scale(1.03);
	}
	.rec-label img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}
	.rec-spindle {
		position: absolute;
		width: 10px;
		height: 10px;
		border-radius: 50%;
		background: var(--accent);
		box-shadow: 0 0 0 2px var(--lowest);
		pointer-events: none;
	}
	.rec-spindle.subtle {
		opacity: 0.28;
		background: var(--lowest);
		box-shadow: 0 0 0 1.5px rgba(255, 255, 255, 0.35);
	}

	.member-name {
		font-size: 30px;
		font-weight: 500;
		color: var(--ink);
		text-align: center;
		line-height: 1.15;
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.member-badges {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.sleeve-quota {
		width: 100%;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.sq-head {
		display: flex;
		justify-content: space-between;
		align-items: center;
		font-family: var(--font-mono);
		font-size: 11px;
	}
	.sq-lbl {
		color: var(--soft);
	}
	.sq-pct {
		color: var(--vault);
		font-weight: 700;
	}
	.sq-track {
		width: 100%;
		height: 6px;
		border-radius: 3px;
		background: var(--lowest);
		overflow: hidden;
	}
	:global([data-neumorphism="true"]) .sq-track {
		box-shadow:
			inset 2px 2px 5px var(--neu-recess-shadow),
			inset -1px -1px 3px var(--neu-recess-hi);
	}
	.sq-fill {
		height: 100%;
		border-radius: 3px;
		background: var(--vault);
		transition: width 300ms var(--ease-out);
	}
	.sq-sub {
		font-family: var(--font-mono);
		font-size: 10px;
		color: var(--placeholder);
	}

	.sleeve-actions {
		width: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 36px;
		padding-top: 4px;
	}
	.text-action {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 4px;
		font-size: 12.5px;
		font-weight: 600;
		color: var(--ink);
		transition: opacity 140ms;
	}
	.text-action:hover {
		opacity: 0.78;
	}
	.text-action.active {
		color: var(--accent);
	}
	.text-action.danger {
		color: var(--error);
	}
	.ta-rule {
		width: 100%;
		min-width: 32px;
		height: 1.5px;
		background: currentColor;
	}

	/* Right Column: Liner Notes */
	.liner-notes {
		display: flex;
		flex-direction: column;
		gap: 22px;
		min-width: 0;
	}
	.liner-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	h1 {
		font-size: 32px;
		font-weight: 500;
		letter-spacing: 0.04em;
	}
	h2 {
		font-size: 20px;
		font-weight: 500;
	}
	.hairline {
		height: 1px;
		background: var(--border);
		width: 100%;
	}

	/* Stats Block */
	.stats-block {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.metrics-row {
		display: grid;
		grid-template-columns: 1fr 1px 1fr 1px 1fr 1px 1.2fr;
		align-items: center;
		gap: 16px;
		padding: 4px 0;
	}
	.v-rule {
		width: 1px;
		height: 44px;
		background: var(--border);
	}
	.metric {
		display: flex;
		flex-direction: column;
		gap: 3px;
		min-width: 0;
	}
	.m-val {
		font-size: clamp(22px, 2.3vw, 32px);
		font-weight: 500;
		line-height: 1.1;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.m-val.accent {
		color: var(--accent);
	}
	.m-val.vault {
		color: var(--vault);
	}
	.m-lbl {
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
	}

	/* Charts Grid */
	.charts-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
		gap: 28px;
		align-items: start;
	}
	.chart-col {
		display: flex;
		flex-direction: column;
		gap: 10px;
		min-width: 0;
	}
	.chart-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}
	.mono-link {
		font-family: var(--font-mono);
		font-size: 11.5px;
		font-weight: 600;
		color: var(--accent);
		transition: opacity 140ms;
	}
	.mono-link:hover {
		opacity: 0.8;
	}

	.ledger-list {
		display: flex;
		flex-direction: column;
	}
	.song-ledger-row,
	.artist-ledger-row {
		height: 42px;
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 0 6px;
		border-radius: 8px;
		text-align: left;
		transition: background 130ms;
	}
	.song-ledger-row:hover {
		background: var(--low);
	}
	.song-ledger-row.active .s-title {
		color: var(--accent);
	}
	.s-rank {
		width: 22px;
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--placeholder);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.s-rank.first {
		color: var(--accent);
	}
	.s-title {
		flex: 1;
		min-width: 0;
		font-size: 13.5px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.s-artist {
		max-width: 140px;
		font-size: 12px;
		color: var(--soft);
		text-align: right;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.s-plays {
		width: 38px;
		text-align: right;
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
		flex-shrink: 0;
	}
	.s-plays.first {
		color: var(--accent);
	}

	.a-bar {
		width: 112px;
		height: 6px;
		border-radius: 3px;
		background: var(--low);
		overflow: hidden;
		flex-shrink: 0;
	}
	:global([data-neumorphism="true"]) .a-bar {
		box-shadow:
			inset 2px 2px 4px var(--neu-recess-shadow),
			inset -1px -1px 3px var(--neu-recess-hi);
	}
	.a-fill {
		height: 100%;
		border-radius: 3px;
		background: var(--soft);
		transition: width 360ms var(--ease-out);
	}
	.a-fill.first {
		background: var(--accent);
	}
	.a-fill.mid {
		background: var(--vault);
	}

	/* Horizontal Account Tickets */
	.accounts-block {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.tickets-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(248px, 1fr));
		gap: 12px;
	}
	.ticket {
		height: 84px;
		padding: 12px 14px;
		border-radius: 12px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		transition: border-color 140ms, background 140ms;
	}
	.ticket.active {
		background: var(--low);
		border-color: var(--accent-border);
	}
	:global([data-neumorphism="true"]) .ticket {
		box-shadow:
			4px 4px 10px var(--neu-raise-shadow),
			-2px -2px 6px var(--neu-raise-hi);
	}
	:global([data-neumorphism="true"]) .ticket.active {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 6px var(--neu-recess-hi);
	}
	.ticket-left {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}
	.t-av {
		width: 38px;
		height: 38px;
		border-radius: 10px;
		background: var(--base);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
		font-family: var(--font-mono);
		font-size: 11px;
		font-weight: 700;
		color: var(--soft);
		overflow: hidden;
		flex-shrink: 0;
	}
	.t-av.active {
		background: var(--accent-soft);
		border-color: var(--accent-border);
		color: var(--accent);
	}
	.t-av img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}
	.t-meta {
		display: flex;
		flex-direction: column;
		gap: 3px;
		min-width: 0;
	}
	.t-meta strong {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--ink);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.ticket-right {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}
	.active-lamp {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--vault);
		box-shadow: 0 0 8px var(--vault);
	}
	.rm-acct {
		width: 24px;
		height: 24px;
		border-radius: 6px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		color: var(--soft);
		opacity: 0.65;
		transition: all 130ms;
	}
	.rm-acct:hover {
		opacity: 1;
		background: #d93f52;
		color: #ffffff;
	}

	/* Edit Sub-View */
	.edit-sections {
		display: flex;
		flex-direction: column;
		gap: 20px;
	}
	.edit-block {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.edit-2col {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 18px;
		align-items: start;
	}
	.field {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.field label {
		font-size: 12px;
		font-weight: 600;
		color: var(--soft);
	}
	.edit-actions {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	.muted {
		font-size: 12px;
		color: var(--soft);
	}
</style>
