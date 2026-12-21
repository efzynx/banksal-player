<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import BrandLogo from '$lib/components/BrandLogo.svelte';
	import { invoke } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { BootstrapDto } from '$lib/types/ipc';

	let serverUrl = $state(app.serverUrl || 'https://api.banksal.my.id');
	let showCustomServer = $state(false);
	let username = $state('');
	let password = $state('');
	let tokenInput = $state('');
	let useTokenMode = $state(false);
	let showPassword = $state(false);
	let busy = $state(false);
	let errorMsg = $state('');

	async function handleSubmit(e?: SubmitEvent) {
		e?.preventDefault();
		if (busy) return;
		busy = true;
		errorMsg = '';
		try {
			const boot = useTokenMode
				? await invoke<BootstrapDto>('login_token', {
						serverUrl,
						token: tokenInput
					})
				: await invoke<BootstrapDto>('login_credentials', {
						serverUrl,
						username,
						password
					});
			app.showAddAccount = false;
			app.applyBootstrap(boot);
			await app.refreshActiveRoute();
		} catch (err) {
			errorMsg = String(err);
		} finally {
			busy = false;
		}
	}
</script>

<div class="login-stage page-enter">
	<form class="login-card surface-card" onsubmit={handleSubmit}>
		<div class="card-head">
			<div class="brand-wrap">
				<div class="logo">
					<BrandLogo variant="icon" size={44} />
				</div>
				<div>
					<div class="brand-name">BANKSAL</div>
					<div class="brand-sub">Private Music Library · Desktop</div>
				</div>
			</div>
			{#if app.loggedIn && app.showAddAccount}
				<button
					type="button"
					class="btn-secondary"
					onclick={() => (app.showAddAccount = false)}
				>
					{t('close', app.isEnglish)}
				</button>
			{/if}
		</div>

		<div class="divider"></div>

		<div class="intro">
			<h1>{t('login_title', app.isEnglish)}</h1>
			<p>{t('login_sub', app.isEnglish)}</p>
		</div>

		{#if errorMsg}
			<div class="error-box">{errorMsg}</div>
		{/if}

		{#if showCustomServer}
			<div class="field">
				<label for="srv">{app.isEnglish ? 'Custom server URL' : 'URL server kustom'}</label>
				<div class="input-box mono">
					<Icon name="public" size={15} color="var(--soft)" />
					<input
						id="srv"
						type="text"
						bind:value={serverUrl}
						placeholder="https://music.example.com"
					/>
				</div>
			</div>
		{/if}

		{#if !useTokenMode}
			<div class="field">
				<label for="usr">Username</label>
				<div class="input-box">
					<Icon name="person" size={15} color="var(--soft)" />
					<input id="usr" type="text" bind:value={username} placeholder="owner" />
				</div>
			</div>

			<div class="field">
				<label for="pwd">{t('password', app.isEnglish)}</label>
				<div class="input-box">
					<Icon name="lock" size={15} color="var(--soft)" />
					<input
						id="pwd"
						type={showPassword ? 'text' : 'password'}
						bind:value={password}
						placeholder="••••••••••••"
					/>
					<button
						type="button"
						class="eye"
						onclick={() => (showPassword = !showPassword)}
						aria-label="Toggle password"
					>
						<Icon
							name="visibility"
							size={15}
							color={showPassword ? 'var(--accent)' : 'var(--soft)'}
						/>
					</button>
				</div>
			</div>
		{:else}
			<div class="field">
				<label for="tok">Native API Token (bks_pat_...)</label>
				<div class="input-box mono">
					<Icon name="key" size={15} color="var(--soft)" />
					<input
						id="tok"
						type={showPassword ? 'text' : 'password'}
						bind:value={tokenInput}
						placeholder="bks_pat_..."
					/>
					<button
						type="button"
						class="eye"
						onclick={() => (showPassword = !showPassword)}
						aria-label="Toggle token"
					>
						<Icon
							name="visibility"
							size={15}
							color={showPassword ? 'var(--accent)' : 'var(--soft)'}
						/>
					</button>
				</div>
			</div>
		{/if}

		<button type="submit" class="btn-primary full" disabled={busy}>
			{busy ? t('connecting', app.isEnglish) : t('sign_in', app.isEnglish)}
		</button>

		<div class="sep">
			<span></span>
			<em>{t('or', app.isEnglish)}</em>
			<span></span>
		</div>

		<button
			type="button"
			class="btn-secondary full"
			onclick={() => {
				useTokenMode = !useTokenMode;
				errorMsg = '';
			}}
		>
			<Icon name="key" size={15} />
			{useTokenMode ? t('sign_in_password', app.isEnglish) : t('sign_in_token', app.isEnglish)}
		</button>

		<p class="hint">{t('token_hint', app.isEnglish)}</p>
		<button
			type="button"
			class="custom-srv-toggle"
			onclick={() => (showCustomServer = !showCustomServer)}
		>
			{showCustomServer
				? app.isEnglish
					? 'Hide custom server'
					: 'Sembunyikan server kustom'
				: app.isEnglish
					? 'Use custom self-hosted server'
					: 'Gunakan server kustom (self-hosted)'}
		</button>
	</form>
</div>

<style>
	.login-stage {
		flex: 1;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		overflow-y: auto;
	}
	.login-card {
		width: min(468px, 100%);
		padding: 28px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.card-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.brand-wrap {
		display: flex;
		align-items: center;
		gap: 11px;
	}
	.logo {
		width: 44px;
		height: 44px;
		border-radius: 12px;
		display: flex;
		align-items: center;
		justify-content: center;
		box-shadow: 0 6px 16px rgba(0, 0, 0, 0.32);
	}
	.brand-name {
		font-size: 15px;
		font-weight: 700;
	}
	.brand-sub {
		font-size: 11px;
		color: var(--soft);
	}
	.divider {
		height: 1px;
		background: var(--border);
	}
	.intro h1 {
		font-size: 24px;
		font-weight: 500;
	}
	.intro p {
		font-size: 13px;
		color: var(--soft);
		margin-top: 3px;
	}
	.error-box {
		padding: 10px 12px;
		border-radius: 12px;
		background: var(--error-bg);
		border: 1px solid var(--error);
		color: var(--on-error);
		font-size: 12px;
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
	.eye {
		display: inline-flex;
		padding: 4px;
	}
	.full {
		width: 100%;
	}
	.sep {
		display: flex;
		align-items: center;
		gap: 10px;
		color: var(--soft);
		font-size: 11px;
	}
	.sep span {
		flex: 1;
		height: 1px;
		background: var(--border);
	}
	.sep em {
		font-style: normal;
	}
	.hint {
		font-size: 11px;
		color: var(--soft);
	}
	.custom-srv-toggle {
		font-size: 11px;
		font-weight: 600;
		color: var(--placeholder);
		text-align: center;
		transition: color 140ms;
	}
	.custom-srv-toggle:hover {
		color: var(--accent);
	}
</style>
