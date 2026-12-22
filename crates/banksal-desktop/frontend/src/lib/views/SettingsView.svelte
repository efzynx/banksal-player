<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import ConsoleToggle from '$lib/components/ConsoleToggle.svelte';
	import DropdownSelect, { type DropdownOption } from '$lib/components/DropdownSelect.svelte';
	import { invoke, pickAutoEqFile } from '$lib/api/tauri';
	import { app } from '$lib/stores/app.svelte';
	import { t } from '$lib/i18n/strings';
	import type { BootstrapDto, SettingsDataDto } from '$lib/types/ipc';

	type ConsoleSection = '01' | '02' | '03' | '04';

	let activeSec = $state<ConsoleSection>('01');
	let autoeqPath = $state('');
	let scrollEl = $state<HTMLDivElement | null>(null);
	let sec01El = $state<HTMLDivElement | null>(null);
	let sec02El = $state<HTMLDivElement | null>(null);
	let sec03El = $state<HTMLDivElement | null>(null);
	let sec04El = $state<HTMLDivElement | null>(null);
	let lockSpyUntil = 0;

	const EQ_LABELS = ['32', '64', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];

	let sd = $derived(app.settingsData);
	let s = $derived(sd?.settings ?? app.settings);
	let bands = $derived(s?.eq_bands?.length === 10 ? s.eq_bands : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

	const navSections = $derived<{ id: ConsoleSection; label: string; angle: number }[]>([
		{ id: '01', label: 'Audio', angle: 0 },
		{ id: '02', label: app.isEnglish ? 'Display' : 'Tampilan', angle: 90 },
		{ id: '03', label: app.isEnglish ? 'Playback & DSP' : 'Pemutaran', angle: 180 },
		{ id: '04', label: app.isEnglish ? 'Storage' : 'Penyimpanan', angle: 270 }
	]);

	let dialAngle = $derived(navSections.find((n) => n.id === activeSec)?.angle ?? 0);

	// 12 perimeter tick dots around 96x96 rotary dial
	const dialTicks = Array.from({ length: 12 }, (_, i) => {
		const ang = ((i * 30 - 90) * Math.PI) / 180;
		return {
			i,
			x: 48 + 41 * Math.cos(ang),
			y: 48 + 41 * Math.sin(ang)
		};
	});

	// 11 calibration ticks for Vault analog gauge
	const gaugeTicks = Array.from({ length: 11 }, (_, i) => ({
		i,
		major: i % 5 === 0,
		pct: i * 10
	}));

	// Analog Hi-Fi Power / Bass Volt Meter Watcher (driven by real DSP bass + RMS dBFS)
	let powerDrawNorm = $derived.by(() => {
		if (!app.playback.playing) return 0;
		const bassDb = Number.isFinite(app.pipeline.live_bass_db) ? app.pipeline.live_bass_db : -96;
		const rmsDb = Number.isFinite(app.pipeline.live_rms_db) ? app.pipeline.live_rms_db : -96;
		// Bass carries most amplifier current draw (72% low-pass bass + 28% full-band RMS)
		const bassNorm = Math.max(0, Math.min(1, (bassDb + 46) / 44));
		const rmsNorm = Math.max(0, Math.min(1, (rmsDb + 48) / 46));
		return Math.max(0, Math.min(1, Math.pow(bassNorm * 0.72 + rmsNorm * 0.28, 1.15)));
	});
	// Needle swings from -52deg (0 W) to +52deg (250 W peak)
	let powerNeedleDeg = $derived(-52 + powerDrawNorm * 104);
	// Exponential wattage curve like real Class-AB / Class-A Hi-Fi amp power meters (0.0 W .. 250 W)
	let powerWatts = $derived(
		app.playback.playing ? Math.max(0.2, Math.pow(powerDrawNorm, 2.35) * 250) : 0
	);
	let powerVolts = $derived(
		app.playback.playing ? Math.sqrt(powerWatts * 8) : 0 // V = sqrt(P * 8 Ohm)
	);
	let bassDbText = $derived(
		!app.playback.playing || app.pipeline.live_bass_db <= -90
			? '−∞ dB'
			: `${app.pipeline.live_bass_db.toFixed(1)} dB`
	);
	const powerArcTicks = [
		{ deg: -52, label: '0', hot: false, major: true },
		{ deg: -36, label: '1', hot: false, major: false },
		{ deg: -20, label: '5', hot: false, major: true },
		{ deg: -2, label: '25', hot: false, major: true },
		{ deg: 18, label: '80', hot: false, major: true },
		{ deg: 36, label: '160', hot: true, major: true },
		{ deg: 52, label: '250', hot: true, major: true }
	];

	let vaultRatio = $derived(Math.max(0, Math.min(1, app.vaultQuota.ratio || 0)));
	let vaultPct = $derived(Math.round(vaultRatio * 100));

	let uiStyleOptions = $derived<DropdownOption[]>([
		{
			value: 'default',
			label: t('style_default', app.isEnglish),
			subtitle: t('style_default_sub', app.isEnglish)
		},
		{
			value: 'neumorphism',
			label: t('style_neumorphism', app.isEnglish),
			subtitle: t('style_neumorphism_sub', app.isEnglish),
			badge: 'HI-FI'
		}
	]);

	let outputOptions = $derived.by<DropdownOption[]>(() => {
		const opts: DropdownOption[] = [
			{
				value: 'dac:auto',
				label: app.isEnglish ? 'Auto (USB DAC priority)' : 'Auto (Prioritas USB DAC)',
				subtitle: sd?.selected_device ? `Shared: ${sd.selected_device}` : 'Default Output',
				group: app.isEnglish ? 'Direct Hardware DAC' : 'DAC Hardware Langsung',
				badge: 'AUTO'
			}
		];
		for (const dac of sd?.dac_devices ?? []) {
			opts.push({
				value: `dac:${dac.hw_id}`,
				label: dac.name,
				subtitle: dac.subtitle,
				group: app.isEnglish ? 'Direct Hardware DAC' : 'DAC Hardware Langsung',
				badge: dac.is_usb ? 'USB' : 'HW'
			});
		}
		for (const dev of sd?.devices ?? []) {
			opts.push({
				value: `dev:${dev}`,
				label: dev,
				subtitle: app.isEnglish ? 'OS Shared Audio Endpoint' : 'Output Audio Shared OS',
				group: app.isEnglish ? 'OS Audio Outputs' : 'Perangkat Audio OS'
			});
		}
		return opts;
	});

	let activeOutputValue = $derived.by(() => {
		if (s?.direct_dac_device && s.direct_dac_device !== 'auto') {
			return `dac:${s.direct_dac_device}`;
		}
		if (sd?.selected_device && sd.selected_device !== 'Default Output') {
			return `dev:${sd.selected_device}`;
		}
		return 'dac:auto';
	});

	let activeOutputLabel = $derived.by(() => {
		if (!s) return 'Default Output';
		if (s.direct_dac_device && s.direct_dac_device !== 'auto') {
			const matched = sd?.dac_devices?.find((d) => d.hw_id === s.direct_dac_device);
			return matched ? matched.name : s.direct_dac_device;
		}
		return sd?.selected_device || 'Default Output';
	});

	let replayGainOptions = $derived<DropdownOption[]>([
		{
			value: 'off',
			label: t('off', app.isEnglish),
			subtitle: app.isEnglish ? 'No loudness adjustment' : 'Tanpa penyesuaian volume otomatis'
		},
		{
			value: 'track',
			label: 'Track',
			subtitle: app.isEnglish ? 'Normalize loudness per track' : 'Samakan kenyaringan setiap lagu'
		},
		{
			value: 'album',
			label: 'Album',
			subtitle: app.isEnglish ? 'Preserve album dynamic range' : 'Jaga dinamika antar-lagu album'
		}
	]);

	let bufferOptions = $derived<DropdownOption[]>([
		{ value: '32', label: '32 ms', subtitle: app.isEnglish ? 'Ultra-low latency' : 'Latensi sangat rendah' },
		{ value: '64', label: '64 ms', subtitle: app.isEnglish ? 'Balanced (Recommended)' : 'Seimbang (Disarankan)' },
		{ value: '128', label: '128 ms', subtitle: app.isEnglish ? 'Stable for Hi-Res' : 'Stabil untuk Hi-Res' },
		{ value: '256', label: '256 ms', subtitle: app.isEnglish ? 'Max dropout protection' : 'Perlindungan maksimal' }
	]);

	let channelOptions = $derived<DropdownOption[]>([
		{ value: 'auto', label: 'Auto', subtitle: app.isEnglish ? 'Match source channels' : 'Ikuti kanal sumber' },
		{ value: 'stereo', label: 'Stereo', subtitle: app.isEnglish ? '2-channel stereo output' : 'Output stereo 2 kanal' },
		{ value: 'mono', label: 'Mono', subtitle: app.isEnglish ? 'Sum L+R to mono' : 'Gabungkan L+R ke mono' }
	]);

	const eqPresetOptions: DropdownOption[] = [
		{ value: 'flat', label: 'FLAT', subtitle: '0 dB · Reference neutral' },
		{ value: 'warm', label: 'Hi-Fi Warm', subtitle: 'Rich low-mid warmth & smooth highs' },
		{ value: 'bass', label: 'Bass Boost', subtitle: 'Enhanced sub-bass & mid-bass punch' },
		{ value: 'vocal', label: 'Vocal Clarity', subtitle: 'Forward 1–4 kHz presence' },
		{ value: 'harman', label: 'Harman Target', subtitle: 'Harman target curve' },
		{ value: 'treble', label: 'Air & Detail', subtitle: 'Extended upper treble sparkle' }
	];

	// Detent step indices (0..4) for visual authenticity
	let rgDetentIdx = $derived(
		s?.replay_gain_mode === 'album' ? 2 : s?.replay_gain_mode === 'track' ? 1 : 0
	);
	let bufDetentIdx = $derived(
		s?.buffer_ms === 32 ? 0 : s?.buffer_ms === 64 ? 1 : s?.buffer_ms === 128 ? 2 : 3
	);
	let chDetentIdx = $derived(
		s?.channel_mode === 'mono' ? 2 : s?.channel_mode === 'stereo' ? 1 : 0
	);

	function getSectionElement(id: ConsoleSection): HTMLDivElement | null {
		if (id === '01') return sec01El;
		if (id === '02') return sec02El;
		if (id === '03') return sec03El;
		return sec04El;
	}

	function scrollToSection(id: ConsoleSection) {
		activeSec = id;
		app.settingsTab = 'overview';
		const target = getSectionElement(id);
		if (!scrollEl || !target) return;
		lockSpyUntil = Date.now() + 520;
		const containerTop = scrollEl.getBoundingClientRect().top;
		const targetTop = target.getBoundingClientRect().top;
		const nextTop = Math.max(0, scrollEl.scrollTop + (targetTop - containerTop) - 24);
		scrollEl.scrollTo({ top: nextTop, behavior: app.reduceMotion ? 'auto' : 'smooth' });
	}

	function handleScroll() {
		if (!scrollEl || Date.now() < lockSpyUntil) return;
		const { scrollTop, scrollHeight, clientHeight } = scrollEl;
		// Snap to last section when near the bottom
		if (scrollTop + clientHeight >= scrollHeight - 36) {
			activeSec = '04';
			return;
		}
		const containerTop = scrollEl.getBoundingClientRect().top;
		const threshold = containerTop + Math.min(180, clientHeight * 0.28);
		const pairs: [ConsoleSection, HTMLDivElement | null][] = [
			['01', sec01El],
			['02', sec02El],
			['03', sec03El],
			['04', sec04El]
		];
		let best: ConsoleSection = '01';
		for (const [id, el] of pairs) {
			if (!el) continue;
			if (el.getBoundingClientRect().top <= threshold) {
				best = id;
			}
		}
		if (best !== activeSec) {
			activeSec = best;
		}
	}

	// Auto-scroll when deep-linked from Pipeline/DSP shortcut
	$effect(() => {
		if (app.settingsTab === 'dsp' || app.settingsTab === 'playback') {
			requestAnimationFrame(() => scrollToSection('03'));
		}
	});

	function applySettingsDto(next: SettingsDataDto) {
		app.settingsData = next;
		app.settings = next.settings;
		app.pipeline = next.pipeline;
		app.cacheInfo = next.cache_info;
		app.colorScheme = next.settings.color_scheme || 'amber';
		if (next.settings.ui_style) {
			app.setUiStyle(next.settings.ui_style);
		}
		app.uiScalePct = next.settings.ui_scale_pct || 100;
		app.reduceMotion = next.settings.reduce_motion;
		app.spinDisc = next.settings.spin_disc;
		app.depthAura = next.settings.depth_aura;
		app.showInspector = next.settings.browse_queue_inspector;
		if (next.settings.theme === 'dark') app.isDark = true;
		else if (next.settings.theme === 'light') app.isDark = false;
		if (next.settings.language === 'en') app.isEnglish = true;
		else if (next.settings.language === 'id') app.isEnglish = false;
		app.applyDocumentTheme();
	}

	async function handleSelectOutput(val: string) {
		if (val.startsWith('dac:')) {
			applySettingsDto(await invoke<SettingsDataDto>('select_dac', { hwId: val.slice(4) }));
		} else if (val.startsWith('dev:')) {
			applySettingsDto(await invoke<SettingsDataDto>('select_device', { device: val.slice(4) }));
		}
	}

	async function handleSelectUiStyle(style: string) {
		app.setUiStyle(style);
		await patchUi({ ui_style: style });
	}

	async function patchAudio(patch: Record<string, unknown>) {
		applySettingsDto(await invoke<SettingsDataDto>('update_audio_settings', { patch }));
	}

	async function patchDsp(patch: Record<string, unknown>) {
		applySettingsDto(await invoke<SettingsDataDto>('update_dsp_settings', { patch }));
	}

	async function patchUi(patch: Record<string, unknown>) {
		applySettingsDto(await invoke<SettingsDataDto>('update_ui_settings', { patch }));
	}

	async function handleBandChange(idx: number, val: number) {
		const next = [...bands];
		next[idx] = Math.max(-12, Math.min(12, val));
		await patchDsp({ eq_bands: next, eq_enabled: true, eq_mode: 'geq' });
	}

	async function handleBrowseAutoEq() {
		const file = await pickAutoEqFile();
		if (file) {
			autoeqPath = file;
			await handleImportAutoEq();
		}
	}

	async function handleImportAutoEq() {
		if (!autoeqPath.trim()) return;
		try {
			applySettingsDto(await invoke<SettingsDataDto>('import_autoeq', { path: autoeqPath }));
		} catch (err) {
			app.showToast(String(err));
		}
	}

	async function handleLogout() {
		const boot = await invoke<BootstrapDto>('logout');
		app.applyBootstrap(boot);
	}

	function cycleDial() {
		const order: ConsoleSection[] = ['01', '02', '03', '04'];
		const next = order[(order.indexOf(activeSec) + 1) % order.length];
		scrollToSection(next);
	}
</script>

<div class="console-page page-enter" bind:this={scrollEl} onscroll={handleScroll}>
	<!-- Top Console Header (L01 / L02) -->
	<header class="console-header">
		<div class="title-group">
			<div class="index-plate">{activeSec}</div>
			<h1>{app.isEnglish ? 'SETTINGS' : 'SETELAN'}</h1>
		</div>

		<button class="status-lamp-btn" onclick={() => (app.pipelineModalOpen = true)}>
			<span class="lamp" class:active={app.pipeline.bit_perfect_active}></span>
			<span class="lamp-label" class:active={app.pipeline.bit_perfect_active}>
				{app.pipeline.bit_perfect_active ? 'Bit-Perfect' : 'Shared OS'}
			</span>
		</button>
	</header>

	{#if s}
		<!-- 3-Column Old-School Hi-Fi Console Body with Sticky Floating Overlay Sub-Sidebar -->
		<div class="console-grid">
			<!-- Left Column: Fixed-Size Adaptive Overlay Rotary Selector -->
			<aside class="selector-panel surface-card" aria-label="Settings sections">
				<span class="screw tl" aria-hidden="true"></span>
				<span class="screw tr" aria-hidden="true"></span>
				<span class="screw bl" aria-hidden="true"></span>
				<span class="screw br" aria-hidden="true"></span>

				<button
					type="button"
					class="rotary-dial"
					onclick={cycleDial}
					title={app.isEnglish ? 'Cycle section' : 'Pindah bagian'}
					aria-label="Rotary section selector"
				>
					{#each dialTicks as tk}
						<span
							class="dial-dot"
							class:lit={tk.i * 30 === dialAngle}
							style="left: {tk.x}px; top: {tk.y}px;"
						></span>
					{/each}
					<span class="dial-rim">
						<span class="dial-face">
							<span class="dial-pointer-wrap" style="transform: rotate({dialAngle}deg);">
								<span class="dial-pointer"></span>
							</span>
							<span class="dial-num">{activeSec}</span>
						</span>
					</span>
				</button>

				<nav class="index-list">
					{#each navSections as sec, idx}
						{@const isAct = activeSec === sec.id}
						{#if idx > 0}
							<div class="hairline nav-sep"></div>
						{/if}
						<button
							class="index-row"
							class:active={isAct}
							onclick={() => scrollToSection(sec.id)}
						>
							<span class="idx-left">
								<span class="idx-num">{sec.id}</span>
								<span class="idx-lbl">{sec.label}</span>
							</span>
							<span class="idx-bar" class:active={isAct}></span>
						</button>
					{/each}
				</nav>
			</aside>

			<!-- Center Column: Unified Continuous Scrollable Tactile Ledger -->
			<section class="ledger-col">
				<!-- 01 · AUDIO & NADA -->
				<div class="sec-anchor" id="settings-sec-01" bind:this={sec01El}>
					<div class="sec-block">
						<div class="sec-head-between">
							<div class="sec-head">
								<span class="sec-num">01</span>
								<h2>Audio</h2>
							</div>
							<button class="hard-key" onclick={() => (app.livePipelineOpen = true)}>
								<Icon name="graphic_eq" size={13} color="var(--vault)" />
								{app.isEnglish ? 'Live Pipeline' : 'Audio Pipeline Live'}
							</button>
						</div>

						<div class="device-wrap">
							<DropdownSelect
								options={outputOptions}
								value={activeOutputValue}
								displayLabel={`${activeOutputLabel}${app.pipeline.out_rate && app.pipeline.out_rate !== '—' ? `  ·  ${app.pipeline.out_rate}` : ''}`}
								leadingIcon="volume_up"
								minMenuWidth={340}
								actionLabel={t('scan_dac', app.isEnglish)}
								actionIcon="refresh"
								onAction={async () =>
									applySettingsDto(await invoke<SettingsDataDto>('scan_dacs'))}
								onchange={(v) => void handleSelectOutput(v)}
								ariaLabel={t('output_device', app.isEnglish)}
							/>
						</div>

						<div class="ledger-row">
							<span class="row-lbl">Bit-Perfect</span>
							<ConsoleToggle
								checked={s.exclusive_bit_perfect}
								color="vault"
								ariaLabel="Bit-Perfect"
								onchange={(v) => patchAudio({ exclusive_bit_perfect: v })}
							/>
						</div>
						<div class="hairline"></div>
						<div class="ledger-row">
							<span class="row-lbl">Gapless</span>
							<ConsoleToggle
								checked={s.gapless_playback}
								color="accent"
								ariaLabel="Gapless"
								onchange={(v) => patchAudio({ gapless_playback: v })}
							/>
						</div>
						<div class="hairline"></div>
						<div class="ledger-row">
							<span class="row-lbl">{app.isEnglish ? 'App volume' : 'Volume aplikasi'}</span>
							<ConsoleToggle
								checked={s.bit_perfect_app_volume}
								color="accent"
								ariaLabel="App volume"
								onchange={(v) => patchAudio({ bit_perfect_app_volume: v })}
							/>
						</div>

						<div class="detents-grid">
							<div class="detent-box">
								<div class="detent-top">
									<span class="detent-lbl">ReplayGain</span>
									<div class="detent-dd">
										<DropdownSelect
											variant="pill"
											align="right"
											options={replayGainOptions}
											value={s.replay_gain_mode || 'album'}
											minMenuWidth={220}
											onchange={(v) => void patchAudio({ replay_gain_mode: v })}
											ariaLabel="ReplayGain"
										/>
									</div>
								</div>
								<div class="detent-steps">
									{#each replayGainOptions as _, step}
										<span class="d-step" class:lit={step === rgDetentIdx}></span>
									{/each}
								</div>
							</div>

							<div class="detent-box">
								<div class="detent-top">
									<span class="detent-lbl">Buffer</span>
									<div class="detent-dd">
										<DropdownSelect
											variant="pill"
											align="right"
											options={bufferOptions}
											value={String(s.buffer_ms || 64)}
											minMenuWidth={210}
											onchange={(v) => void patchAudio({ buffer_ms: Number(v) })}
											ariaLabel="Buffer"
										/>
									</div>
								</div>
								<div class="detent-steps">
									{#each bufferOptions as _, step}
										<span class="d-step" class:lit={step === bufDetentIdx}></span>
									{/each}
								</div>
							</div>

							<div class="detent-box">
								<div class="detent-top">
									<span class="detent-lbl">Channel</span>
									<div class="detent-dd vault">
										<DropdownSelect
											variant="pill"
											align="right"
											options={channelOptions}
											value={(s.channel_mode || 'auto').toLowerCase()}
											minMenuWidth={210}
											onchange={(v) => void patchAudio({ channel_mode: v })}
											ariaLabel="Channel"
										/>
									</div>
								</div>
								<div class="detent-steps">
									{#each channelOptions as _, step}
										<span class="d-step vault" class:lit={step === chDetentIdx}></span>
									{/each}
								</div>
							</div>
						</div>
					</div>
				</div>

				<div class="hairline strong"></div>

				<!-- 02 · TAMPILAN, UI STYLE & MAIN PLAYER SIZING -->
				<div class="sec-anchor" id="settings-sec-02" bind:this={sec02El}>
					<div class="sec-block">
						<div class="sec-head">
							<span class="sec-num">02</span>
							<h2>{app.isEnglish ? 'Display' : 'Tampilan'}</h2>
						</div>

						<div class="ledger-row">
							<div class="row-stack">
								<span class="row-lbl">{t('ui_style', app.isEnglish)}</span>
								<span class="mono-lbl">{t('ui_style_sub', app.isEnglish)}</span>
							</div>
							<div class="style-dd-wrap">
								<DropdownSelect
									options={uiStyleOptions}
									value={app.uiStyle}
									leadingIcon="tune"
									align="right"
									minMenuWidth={260}
									onchange={(v) => void handleSelectUiStyle(v)}
									ariaLabel={t('ui_style', app.isEnglish)}
								/>
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('theme', app.isEnglish)}</span>
							<div class="hard-keys">
								<button
									class="hard-key"
									class:active={s.theme === 'system'}
									onclick={() => patchUi({ theme: 'system' })}
								>
									{t('system', app.isEnglish)}
								</button>
								<button
									class="hard-key"
									class:active={s.theme === 'dark'}
									onclick={() => patchUi({ theme: 'dark' })}
								>
									Hi-Fi Dark
								</button>
								<button
									class="hard-key"
									class:active={s.theme === 'light'}
									onclick={() => patchUi({ theme: 'light' })}
								>
									Retro Sage
								</button>
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('color_scheme', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [['amber', 'Amber'], ['emerald', 'Emerald'], ['cobalt', 'Cobalt'], ['rose', 'Rose'], ['monochrome', 'Mono']] as [code, lbl]}
									<button
										class="hard-key"
										class:active={s.color_scheme === code}
										onclick={() => patchUi({ color_scheme: code })}
									>
										{lbl}
									</button>
								{/each}
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('ui_scale', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [90, 100, 110] as sc}
									<button
										class="hard-key"
										class:active={s.ui_scale_pct === sc}
										onclick={() => patchUi({ ui_scale_pct: sc })}
									>
										{sc}%
									</button>
								{/each}
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('language', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [['system', t('system', app.isEnglish)], ['id', 'ID'], ['en', 'EN']] as [code, lbl]}
									<button
										class="hard-key"
										class:active={s.language === code || (!s.language && code === 'system')}
										onclick={() => patchUi({ language: code })}
									>
										{lbl}
									</button>
								{/each}
							</div>
						</div>
						<div class="hairline"></div>

						<div class="toggle-2col">
							<div class="toggle-col">
								<div class="ledger-row">
									<span class="row-lbl">{t('vinyl_rotation', app.isEnglish)}</span>
									<ConsoleToggle
										checked={s.spin_disc}
										color="accent"
										ariaLabel="Vinyl rotation"
										onchange={(v) => patchUi({ spin_disc: v })}
									/>
								</div>
								<div class="hairline"></div>
								<div class="ledger-row">
									<span class="row-lbl">{app.isEnglish ? 'Reduce motion' : 'Kurangi gerak'}</span>
									<ConsoleToggle
										checked={s.reduce_motion}
										color="accent"
										ariaLabel="Reduce motion"
										onchange={(v) => patchUi({ reduce_motion: v })}
									/>
								</div>
							</div>
							<div class="toggle-col">
								<div class="ledger-row">
									<span class="row-lbl">{t('cover_aura', app.isEnglish)}</span>
									<ConsoleToggle
										checked={s.depth_aura}
										color="vault"
										ariaLabel="Cover aura"
										onchange={(v) => patchUi({ depth_aura: v })}
									/>
								</div>
								<div class="hairline"></div>
								<div class="ledger-row">
									<span class="row-lbl">{t('queue_beside_browse', app.isEnglish)}</span>
									<ConsoleToggle
										checked={s.browse_queue_inspector}
										color="accent"
										ariaLabel="Queue inspector"
										onchange={(v) => patchUi({ browse_queue_inspector: v })}
									/>
								</div>
							</div>
						</div>

						<!-- Main Player Custom Sizing -->
						<div class="scale-box">
							<div class="scale-top">
								<span class="row-lbl">{t('turntable_size', app.isEnglish)}</span>
								<div class="hard-keys">
									{#each [85, 100, 115, 130] as pct}
										<button
											class="hard-key"
											class:active={app.turntableScale === pct}
											onclick={() => app.setTurntableScale(pct)}
										>
											{pct}%
										</button>
									{/each}
								</div>
							</div>
							<div class="custom-scale-row">
								<input
									type="range"
									min="70"
									max="160"
									step="5"
									value={app.turntableScale}
									class="range-full"
									oninput={(e) => app.setTurntableScale(Number(e.currentTarget.value))}
									aria-label={t('turntable_size', app.isEnglish)}
								/>
								<div class="num-input-wrap">
									<input
										type="text"
										inputmode="numeric"
										maxlength="3"
										value={app.turntableScale}
										onchange={(e) => {
											const parsed = parseInt(e.currentTarget.value.replace(/\D+/g, ''), 10);
											app.setTurntableScale(Number.isFinite(parsed) ? parsed : 100);
											e.currentTarget.value = String(app.turntableScale);
										}}
										onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										aria-label="Custom turntable percent"
									/>
									<span>%</span>
								</div>
							</div>
						</div>

						<div class="scale-box">
							<div class="scale-top">
								<span class="row-lbl">{t('player_text_size', app.isEnglish)}</span>
								<div class="hard-keys">
									{#each [85, 100, 115, 130] as pct}
										<button
											class="hard-key"
											class:active={app.playerTextScale === pct}
											onclick={() => app.setPlayerTextScale(pct)}
										>
											{pct}%
										</button>
									{/each}
								</div>
							</div>
							<div class="custom-scale-row">
								<input
									type="range"
									min="75"
									max="150"
									step="5"
									value={app.playerTextScale}
									class="range-full"
									oninput={(e) => app.setPlayerTextScale(Number(e.currentTarget.value))}
									aria-label={t('player_text_size', app.isEnglish)}
								/>
								<div class="num-input-wrap">
									<input
										type="text"
										inputmode="numeric"
										maxlength="3"
										value={app.playerTextScale}
										onchange={(e) => {
											const parsed = parseInt(e.currentTarget.value.replace(/\D+/g, ''), 10);
											app.setPlayerTextScale(Number.isFinite(parsed) ? parsed : 100);
											e.currentTarget.value = String(app.playerTextScale);
										}}
										onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
										aria-label="Custom player text percent"
									/>
									<span>%</span>
								</div>
							</div>
						</div>
					</div>
				</div>

				<div class="hairline strong"></div>

				<!-- 03 · PEMUTARAN, SLEEP TIMER & EQUALIZER / DSP -->
				<div class="sec-anchor" id="settings-sec-03" bind:this={sec03El}>
					<div class="sec-block">
						<div class="sec-head-between">
							<div class="sec-head">
								<span class="sec-num">03</span>
								<h2>{app.isEnglish ? 'Playback & DSP' : 'Pemutaran & DSP'}</h2>
							</div>
							<div class="hard-keys">
								<button
									class="hard-key"
									class:active={s.eq_mode === 'geq'}
									onclick={() => patchDsp({ eq_mode: 'geq' })}
								>
									GEQ
								</button>
								<button
									class="hard-key"
									class:active={s.eq_mode === 'peq'}
									onclick={() => patchDsp({ eq_mode: 'peq' })}
								>
									PEQ
								</button>
								<ConsoleToggle
									checked={s.eq_enabled}
									color="accent"
									ariaLabel="Equalizer enabled"
									onchange={(v) => patchDsp({ eq_enabled: v })}
								/>
							</div>
						</div>

						<div class="toggle-2col">
							<div class="toggle-col">
								<div class="ledger-row">
									<span class="row-lbl">{app.isEnglish ? 'Auto lyrics' : 'Lirik otomatis'}</span>
									<ConsoleToggle
										checked={s.auto_lyrics_enabled}
										color="accent"
										ariaLabel="Auto lyrics"
										onchange={(v) => patchAudio({ auto_lyrics_enabled: v })}
									/>
								</div>
								<div class="hairline"></div>
								<div class="ledger-row">
									<span class="row-lbl">Background</span>
									<ConsoleToggle
										checked={s.background_playback}
										color="vault"
										ariaLabel="Background playback"
										onchange={(v) => patchAudio({ background_playback: v })}
									/>
								</div>
							</div>

							<div class="toggle-col">
								<div class="ledger-row">
									<span class="row-lbl">Crossfeed</span>
									<ConsoleToggle
										checked={s.crossfeed_enabled}
										color="accent"
										ariaLabel="Crossfeed"
										onchange={(v) => patchDsp({ crossfeed_enabled: v })}
									/>
								</div>
								<div class="hairline"></div>
								<div class="ledger-row">
									<span class="row-lbl">{t('resume_pos', app.isEnglish)}</span>
									<ConsoleToggle
										checked={s.remember_track_position}
										color="accent"
										ariaLabel="Resume position"
										onchange={(v) => patchAudio({ remember_track_position: v })}
									/>
								</div>
							</div>
						</div>

						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">Sleep timer</span>
							<div class="hard-keys">
								<button
									class="hard-key"
									class:active={app.playback.sleep_timer_label.includes('15')}
									onclick={() => invoke('set_sleep_timer', { minutes: 15, endOfTrack: false })}
								>
									15
								</button>
								<button
									class="hard-key"
									class:active={app.playback.sleep_timer_label.includes('30')}
									onclick={() => invoke('set_sleep_timer', { minutes: 30, endOfTrack: false })}
								>
									30
								</button>
								<button
									class="hard-key"
									class:active={app.playback.sleep_timer_label.toLowerCase().includes('akhir') ||
										app.playback.sleep_timer_label.toLowerCase().includes('end')}
									onclick={() => invoke('set_sleep_timer', { minutes: null, endOfTrack: true })}
								>
									{app.isEnglish ? 'End' : 'Akhir'}
								</button>
								<button
									class="hard-key"
									class:active={!app.playback.sleep_timer_label}
									onclick={() => invoke('set_sleep_timer', { minutes: 0, endOfTrack: false })}
								>
									{t('off', app.isEnglish)}
								</button>
							</div>
						</div>

						<div class="eq-chart">
							<div class="eq-zero"></div>
							{#each bands as db, idx}
								{@const pct = ((db + 12) / 24) * 100}
								<div class="eq-col">
									<span class="eq-db">{db > 0 ? `+${db.toFixed(1)}` : db.toFixed(1)}</span>
									<div class="eq-bar-wrap">
										<div
											class="eq-bar"
											class:mid={idx === 5}
											class:dim={!s.eq_enabled}
											style="height: {Math.max(12, pct)}%;"
										></div>
										<input
											type="range"
											min="-12"
											max="12"
											step="0.5"
											value={db}
											class="eq-slider"
											oninput={(e) => handleBandChange(idx, parseFloat(e.currentTarget.value))}
											aria-label={`${EQ_LABELS[idx]} Hz`}
										/>
									</div>
									<span class="eq-freq">{EQ_LABELS[idx]}</span>
								</div>
							{/each}
						</div>

						<div class="ledger-row">
							<span class="mono-lbl">{t('geq_preset', app.isEnglish)}</span>
							<div style="flex: 1; max-width: 340px;">
								<DropdownSelect
									options={eqPresetOptions}
									value={s.eq_preset || 'flat'}
									displayLabel={s.eq_mode === 'peq'
										? `PEQ: ${s.peq_profile_name || 'AutoEQ'}`
										: sd?.eq_preset_label ?? 'FLAT'}
									leadingIcon="graphic_eq"
									minMenuWidth={250}
									onchange={(code) =>
										void patchDsp({
											eq_preset: code,
											eq_mode: 'geq',
											eq_enabled: code !== 'flat'
										})}
									ariaLabel={t('geq_preset', app.isEnglish)}
								/>
							</div>
							<button
								class="hard-key"
								onclick={() => patchDsp({ eq_preset: 'flat', eq_mode: 'geq', eq_enabled: false })}
							>
								Reset
							</button>
						</div>

						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">Balance L/R</span>
							<span class="mono-accent">
								{s.balance_lr_db > 0 ? `+${s.balance_lr_db.toFixed(1)}` : s.balance_lr_db.toFixed(1)} dB
							</span>
						</div>
						<div class="custom-scale-row">
							<button
								class="hard-key"
								onclick={() => patchDsp({ balance_lr_db: s.balance_lr_db - 0.5 })}
							>
								L −0.5
							</button>
							<input
								type="range"
								min="-6"
								max="6"
								step="0.5"
								value={s.balance_lr_db}
								class="range-full"
								oninput={(e) => patchDsp({ balance_lr_db: parseFloat(e.currentTarget.value) })}
							/>
							<button
								class="hard-key"
								class:active={Math.abs(s.balance_lr_db) < 0.05}
								onclick={() => patchDsp({ balance_lr_db: 0 })}
							>
								0 dB
							</button>
							<button
								class="hard-key"
								onclick={() => patchDsp({ balance_lr_db: s.balance_lr_db + 0.5 })}
							>
								R +0.5
							</button>
						</div>

						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('crossfeed_title', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [['Low', 0.2], ['Med', 0.35], ['High', 0.6]] as [lbl, lvl]}
									<button
										class="hard-key"
										class:active={s.crossfeed_enabled && Math.abs(s.crossfeed_level - Number(lvl)) < 0.1}
										onclick={() => patchDsp({ crossfeed_enabled: true, crossfeed_level: Number(lvl) })}
									>
										{lbl}
									</button>
								{/each}
							</div>
						</div>

						<div class="hairline"></div>

						<div class="ledger-row">
							<div class="input-box mono" style="flex: 1; height: 34px;">
								<Icon name="folder_open" size={14} color="var(--soft)" />
								<input
									type="text"
									bind:value={autoeqPath}
									placeholder="AutoEQ (.txt)"
								/>
							</div>
							<button class="hard-key" onclick={handleBrowseAutoEq}>
								{t('browse_file', app.isEnglish)}
							</button>
							<button class="hard-key" onclick={handleImportAutoEq}>
								AutoEQ
							</button>
							<button
								class="hard-key"
								onclick={async () =>
									applySettingsDto(await invoke<SettingsDataDto>('save_output_profile'))}
							>
								{t('save_profile', app.isEnglish)}
							</button>
						</div>
					</div>
				</div>

				<div class="hairline strong"></div>

				<!-- 04 · PENYIMPANAN, STREAM CACHE & PIPELINE -->
				<div class="sec-anchor" id="settings-sec-04" bind:this={sec04El}>
					<div class="sec-block">
						<div class="sec-head">
							<span class="sec-num">04</span>
							<h2>{app.isEnglish ? 'Storage' : 'Penyimpanan'}</h2>
						</div>

						<div class="ledger-row">
							<span class="row-lbl">{t('stream_cache_title', app.isEnglish)}</span>
							<ConsoleToggle
								checked={s.stream_cache_enabled}
								color="vault"
								ariaLabel="Stream cache"
								onchange={async (v) =>
									applySettingsDto(
										await invoke<SettingsDataDto>('update_stream_cache', {
											enabled: v,
											prefetchSecs: s.stream_prefetch_secs,
											maxMb: s.stream_cache_max_mb
										})
									)}
							/>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('prefetch_window', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [6, 10, 15] as sec}
									<button
										class="hard-key"
										class:active={s.stream_prefetch_secs === sec}
										onclick={async () =>
											applySettingsDto(
												await invoke<SettingsDataDto>('update_stream_cache', {
													enabled: s.stream_cache_enabled,
													prefetchSecs: sec,
													maxMb: s.stream_cache_max_mb
												})
											)}
									>
										{sec}s
									</button>
								{/each}
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<span class="row-lbl">{t('cache_limit', app.isEnglish)}</span>
							<div class="hard-keys">
								{#each [[256, '256 MB'], [512, '512 MB'], [1024, '1 GB']] as [mb, lbl]}
									<button
										class="hard-key"
										class:active={s.stream_cache_max_mb === Number(mb)}
										onclick={async () =>
											applySettingsDto(
												await invoke<SettingsDataDto>('update_stream_cache', {
													enabled: s.stream_cache_enabled,
													prefetchSecs: s.stream_prefetch_secs,
													maxMb: Number(mb)
												})
											)}
									>
										{lbl}
									</button>
								{/each}
							</div>
						</div>
						<div class="hairline"></div>

						<div class="ledger-row">
							<div class="storage-meta">
								<span class="row-lbl">Stream cache</span>
								<span class="mono-val">{app.cacheInfo.stream_cache_usage}</span>
							</div>
							<button
								class="hard-key destructive"
								onclick={async () =>
									applySettingsDto(await invoke<SettingsDataDto>('clear_stream_cache'))}
							>
								{t('clear_stream_cache', app.isEnglish)}
							</button>
						</div>

						<div class="hairline"></div>

						<div class="input-box mono" style="height: 36px;">
							<Icon name="folder_open" size={14} color="var(--soft)" />
							<input type="text" readonly value={app.cacheInfo.cache_path} />
						</div>

						<div class="ledger-row">
							<div class="storage-meta">
								<span class="row-lbl">{t('local_cache', app.isEnglish)}</span>
								<span class="mono-val">{app.cacheInfo.usage_text}</span>
							</div>
							<div class="hard-keys">
								<button
									class="hard-key destructive"
									onclick={async () => {
										await invoke('clear_offline_cache');
										applySettingsDto(await invoke<SettingsDataDto>('get_settings_data'));
									}}
								>
									{app.isEnglish ? 'Clear' : 'Hapus'}
								</button>
								<button class="hard-key" onclick={handleLogout}>
									{t('sign_out', app.isEnglish)}
								</button>
							</div>
						</div>

						<div class="hairline"></div>

						<div class="ledger-row">
							<div class="storage-meta">
								<span class="row-lbl">{t('live_pipeline', app.isEnglish)}</span>
								<span class="mono-val">{app.pipeline.api} · {app.pipeline.out_format}</span>
							</div>
							<button class="hard-key" onclick={() => (app.pipelineModalOpen = true)}>
								Detail
							</button>
						</div>
					</div>
				</div>
			</section>

			<!-- Right Column: Sticky Analog Vault Instrument Panel + Perforated Speaker Grille -->
			<aside class="right-col">
				<div class="instrument-panel surface-card">
					<div class="inst-head">
						<h2>Vault</h2>
						<span class="lamp active"></span>
					</div>

					<div class="vault-gauge">
						<div class="gauge-ticks">
							{#each gaugeTicks as tk}
								<span class="g-tick" class:major={tk.major} style="left: {tk.pct}%;"></span>
							{/each}
						</div>

						<div class="gauge-track-area">
							<div class="gauge-track">
								<div class="gauge-fill" style="width: {vaultPct}%;"></div>
							</div>
							<div class="gauge-needle" style="left: {vaultPct}%;">
								<span class="needle-stem"></span>
								<span class="needle-cap"></span>
							</div>
						</div>

						<div class="gauge-scale">
							<span>0</span>
							<span>100</span>
						</div>
					</div>

					<div class="inst-readout">{app.vaultQuota.text}</div>
				</div>

				<button
					type="button"
					class="power-meter-card surface-card"
					onclick={() => (app.livePipelineOpen = true)}
					title={app.isEnglish ? 'Open Live Audio Pipeline' : 'Buka Audio Pipeline Live'}
				>
					<div class="pm-head">
						<span class="pm-title">POWER · BASS</span>
						<span class="pm-watts" class:hot={powerWatts > 120}>
							{powerWatts.toFixed(powerWatts >= 10 ? 0 : 1)} W
						</span>
					</div>

					<div class="pm-dial neu-recessed">
						<svg class="pm-svg" viewBox="0 0 240 122" aria-hidden="true">
							<!-- Base scale arc (exact center 120,122, radius 88, -52deg..+52deg) -->
							<path
								d="M 50.65 67.82 A 88 88 0 0 1 189.35 67.82"
								fill="none"
								stroke="var(--border-solid)"
								stroke-width="2"
								stroke-linecap="round"
							/>
							<!-- Hot peak zone arc (exact center 120,122, radius 88, +18deg..+52deg) -->
							<path
								d="M 147.19 38.31 A 88 88 0 0 1 189.35 67.82"
								fill="none"
								stroke="var(--error)"
								stroke-opacity="0.82"
								stroke-width="2.6"
								stroke-linecap="round"
							/>
							<!-- Active illuminated power arc -->
							{#each powerArcTicks as tk}
								{@const rad = ((tk.deg - 90) * Math.PI) / 180}
								{@const x1 = 120 + 88 * Math.cos(rad)}
								{@const y1 = 122 + 88 * Math.sin(rad)}
								{@const x2 = 120 + (tk.major ? 97 : 93) * Math.cos(rad)}
								{@const y2 = 122 + (tk.major ? 97 : 93) * Math.sin(rad)}
								{@const lx = 120 + 75 * Math.cos(rad)}
								{@const ly = 122 + 75 * Math.sin(rad)}
								<line
									{x1}
									{y1}
									{x2}
									{y2}
									stroke={tk.hot ? 'var(--error)' : 'var(--soft)'}
									stroke-width={tk.major ? 1.6 : 1}
									stroke-opacity={tk.major ? 0.85 : 0.45}
								/>
								{#if tk.major}
									<text
										x={lx}
										y={ly + 3}
										text-anchor="middle"
										font-size="8.5"
										font-family="var(--font-mono)"
										fill={tk.hot ? 'var(--error)' : 'var(--placeholder)'}
									>
										{tk.label}
									</text>
								{/if}
							{/each}

							<!-- Pivoting analog needle -->
							<g
								class="pm-needle-g"
								style="transform: rotate({powerNeedleDeg}deg); transform-origin: 120px 122px;"
							>
								<line
									x1="120"
									y1="122"
									x2="120"
									y2="30"
									stroke={powerWatts > 120 ? 'var(--error)' : 'var(--accent)'}
									stroke-width="2.2"
									stroke-linecap="round"
								/>
							</g>
							<circle cx="120" cy="122" r="8" fill="var(--high)" stroke="var(--border-solid)" stroke-width="1.5" />
							<circle cx="120" cy="122" r="3" fill="var(--accent)" />
						</svg>
						<div class="pm-unit">WATTS · 8Ω</div>
					</div>

					<div class="pm-foot">
						<span>{powerVolts.toFixed(1)} Vrms</span>
						<span>BASS {bassDbText}</span>
					</div>
				</button>
			</aside>
		</div>
	{/if}
</div>

<style>
	.console-page {
		flex: 1;
		height: 100%;
		overflow-y: auto;
		padding: 24px 36px 128px;
		display: flex;
		flex-direction: column;
		gap: 20px;
	}

	.console-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.title-group {
		display: flex;
		align-items: center;
		gap: 12px;
	}
	.index-plate {
		width: 44px;
		height: 44px;
		border-radius: 8px;
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
		color: var(--accent);
		font-family: var(--font-mono);
		font-size: 13px;
		font-weight: 600;
		display: flex;
		align-items: center;
		justify-content: center;
		transition: color 180ms, border-color 180ms;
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

	.status-lamp-btn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		padding: 6px 10px;
		border-radius: 999px;
		transition: background 140ms;
	}
	.status-lamp-btn:hover {
		background: var(--low);
	}
	.lamp {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--soft);
	}
	.lamp.active {
		background: var(--vault);
		box-shadow: 0 0 8px var(--vault);
	}
	.lamp-label {
		font-family: var(--font-mono);
		font-size: 11px;
		font-weight: 600;
		color: var(--soft);
	}
	.lamp-label.active {
		color: var(--vault);
	}

	/* 3-Column Console Layout — Sticky fixed-height overlay sidebar & gauge */
	.console-grid {
		display: grid;
		grid-template-columns: 224px minmax(0, 1fr) 276px;
		gap: 24px;
		align-items: start;
	}
	@media (max-width: 1220px) {
		.console-grid {
			grid-template-columns: 204px minmax(0, 1fr) 236px;
			gap: 18px;
		}
	}

	/* Left Floating Sticky Overlay Rotary Selector (fixed adaptive height) */
	.selector-panel {
		position: sticky;
		top: 16px;
		align-self: start;
		z-index: 25;
		border-radius: 20px;
		padding: 26px 16px 18px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: flex-start;
		gap: 20px;
		height: auto;
		backdrop-filter: blur(18px);
		box-shadow: var(--shadow-float);
	}
	.screw {
		position: absolute;
		width: 4px;
		height: 4px;
		border-radius: 50%;
		background: var(--border-solid);
	}
	.screw.tl { top: 10px; left: 10px; }
	.screw.tr { top: 10px; right: 10px; }
	.screw.bl { bottom: 10px; left: 10px; }
	.screw.br { bottom: 10px; right: 10px; }

	.rotary-dial {
		position: relative;
		width: 96px;
		height: 96px;
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.dial-dot {
		position: absolute;
		width: 4px;
		height: 4px;
		border-radius: 50%;
		background: var(--border-solid);
		transform: translate(-50%, -50%);
		transition: background 180ms;
	}
	.dial-dot.lit {
		background: var(--accent);
		box-shadow: 0 0 6px var(--accent);
	}
	.dial-rim {
		width: 80px;
		height: 80px;
		border-radius: 50%;
		background: var(--lowest);
		border: 1px solid var(--border);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	:global([data-neumorphism="true"]) .dial-rim {
		box-shadow:
			inset 4px 4px 10px var(--neu-recess-shadow),
			inset -2px -2px 6px var(--neu-recess-hi);
	}
	.dial-face {
		position: relative;
		width: 64px;
		height: 64px;
		border-radius: 50%;
		background: var(--surface);
		border: 1px solid var(--border-solid);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.dial-pointer-wrap {
		position: absolute;
		inset: -6px;
		transition: transform 280ms var(--ease-spring);
		pointer-events: none;
	}
	.dial-pointer {
		position: absolute;
		top: 0;
		left: 50%;
		width: 3px;
		height: 14px;
		transform: translateX(-50%);
		border-radius: 2px;
		background: var(--accent);
	}
	.dial-num {
		font-family: var(--font-mono);
		font-size: 12px;
		font-weight: 600;
		color: var(--accent);
	}

	.index-list {
		width: 100%;
		display: flex;
		flex-direction: column;
	}
	.index-row {
		width: 100%;
		height: 54px;
		padding: 0 10px;
		border-radius: 10px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		color: var(--soft);
		transition: background 150ms, color 150ms;
	}
	.index-row:hover {
		color: var(--ink);
	}
	.index-row.active {
		background: var(--low);
		color: var(--ink);
	}
	:global([data-neumorphism="true"]) .index-row.active {
		box-shadow:
			inset 3px 3px 7px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	.idx-left {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}
	.idx-num {
		font-family: var(--font-mono);
		font-size: 11px;
		width: 20px;
		text-align: left;
		color: var(--placeholder);
	}
	.index-row.active .idx-num {
		color: var(--accent);
	}
	.idx-lbl {
		font-size: 13.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.idx-bar {
		width: 4px;
		height: 20px;
		border-radius: 2px;
		background: transparent;
		transition: background 160ms;
	}
	.idx-bar.active {
		background: var(--accent);
	}

	/* Adaptive compact overlay bar on narrower desktop windows */
	@media (max-width: 980px) {
		.console-grid {
			grid-template-columns: minmax(0, 1fr);
			gap: 18px;
		}
		.selector-panel {
			top: 8px;
			padding: 10px 14px;
			flex-direction: row;
			justify-content: space-between;
			gap: 12px;
			border-radius: 16px;
			background: var(--glass-strong);
		}
		.screw,
		.rotary-dial,
		.nav-sep {
			display: none;
		}
		.index-list {
			flex-direction: row;
			gap: 6px;
		}
		.index-row {
			height: 38px;
			justify-content: center;
			padding: 0 12px;
		}
		.idx-bar {
			display: none;
		}
		.right-col {
			position: static;
		}
	}

	/* Center Unified Continuous Scroll Ledger */
	.ledger-col {
		display: flex;
		flex-direction: column;
		gap: 22px;
		min-width: 0;
	}
	.sec-anchor {
		scroll-margin-top: 24px;
	}
	.sec-block {
		display: flex;
		flex-direction: column;
		gap: 11px;
	}
	.sec-head {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.sec-head-between {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.sec-num {
		font-family: var(--font-mono);
		font-size: 12px;
		font-weight: 600;
		color: var(--accent);
		min-width: 24px;
	}
	.device-wrap :global(.dd-trigger.box) {
		height: 48px;
		border-radius: 10px;
		background: var(--low);
		font-size: 14px;
		font-weight: 600;
	}
	.style-dd-wrap {
		width: 230px;
		flex-shrink: 0;
	}
	.ledger-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		min-height: 38px;
	}
	.row-stack {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}
	.row-lbl {
		font-size: 14px;
		font-weight: 600;
		color: var(--ink);
	}
	.mono-lbl {
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
	}
	.mono-val {
		font-family: var(--font-mono);
		font-size: 11.5px;
		color: var(--soft);
	}
	.mono-accent {
		font-family: var(--font-mono);
		font-size: 12.5px;
		font-weight: 700;
		color: var(--accent);
	}
	.storage-meta {
		display: flex;
		align-items: baseline;
		gap: 10px;
		min-width: 0;
	}
	.hairline {
		height: 1px;
		background: var(--border);
		width: 100%;
	}
	.hairline.strong {
		background: var(--border-solid);
		opacity: 0.7;
	}

	/* Detent Boxes (ReplayGain, Buffer, Channel) */
	.detents-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 10px;
		margin-top: 4px;
	}
	.detent-box {
		padding: 10px 12px;
		border-radius: 10px;
		background: var(--low);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 9px;
	}
	:global([data-neumorphism="true"]) .detent-box {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	.detent-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.detent-lbl {
		font-family: var(--font-mono);
		font-size: 11px;
		color: var(--soft);
	}
	.detent-dd :global(.dd-trigger.pill-var) {
		background: transparent;
		border-color: transparent;
		color: var(--accent);
		font-family: var(--font-mono);
		font-size: 12.5px;
		padding: 0 2px;
	}
	.detent-dd.vault :global(.dd-trigger.pill-var) {
		color: var(--vault);
	}
	.detent-steps {
		display: flex;
		align-items: center;
		gap: 6px;
		width: 100%;
	}
	.d-step {
		flex: 1;
		height: 5px;
		border-radius: 3px;
		background: var(--border-solid);
		transition: background 150ms;
	}
	.d-step.lit {
		background: var(--accent);
	}
	.d-step.vault.lit {
		background: var(--vault);
	}

	/* 2-Col Toggle Grid */
	.toggle-2col {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 18px;
	}
	.toggle-col {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	/* Hard Keys */
	.hard-keys {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-wrap: wrap;
	}
	.hard-key {
		height: 30px;
		padding: 0 11px;
		border-radius: 6px;
		background: var(--base);
		border: 1px solid var(--border);
		color: var(--ink);
		font-family: var(--font-mono);
		font-size: 11px;
		font-weight: 600;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		transition: all 130ms var(--ease-out);
	}
	:global([data-neumorphism="true"]) .hard-key {
		background: linear-gradient(155deg, var(--high) 0%, var(--base) 100%);
		box-shadow:
			4px 4px 10px var(--neu-raise-shadow),
			-2px -2px 6px var(--neu-raise-hi),
			inset 0 1px 0 var(--neu-rim);
	}
	.hard-key:hover {
		background: var(--high);
		border-color: var(--border-solid);
	}
	.hard-key.active {
		background: var(--high);
		border-color: var(--accent-border);
		color: var(--accent);
	}
	:global([data-neumorphism="true"]) .hard-key.active {
		background: var(--low);
		box-shadow:
			inset 2px 2px 6px var(--neu-recess-shadow),
			inset -1px -1px 4px var(--neu-recess-hi);
	}
	.hard-key.destructive {
		background: linear-gradient(135deg, #d93f52 0%, #b4283a 100%);
		border-color: rgba(255, 130, 145, 0.4);
		color: #ffffff;
	}
	.hard-key.destructive:hover {
		filter: brightness(1.08);
	}

	/* Right Column: Sticky Instrument Gauge + Grille (constant compact size) */
	.right-col {
		position: sticky;
		top: 16px;
		align-self: start;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.instrument-panel {
		border-radius: 20px;
		padding: 18px 18px;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		gap: 14px;
	}
	.inst-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.vault-gauge {
		height: 146px;
		border-radius: 12px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		padding: 16px 16px 14px;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
	}
	:global([data-neumorphism="true"]) .vault-gauge {
		box-shadow:
			inset 4px 4px 10px var(--neu-recess-shadow),
			inset -2px -2px 6px var(--neu-recess-hi);
	}
	.gauge-ticks {
		position: relative;
		height: 16px;
	}
	.g-tick {
		position: absolute;
		top: 0;
		width: 1.5px;
		height: 10px;
		background: var(--border-solid);
	}
	.g-tick.major {
		height: 16px;
	}
	.gauge-track-area {
		position: relative;
		height: 50px;
		display: flex;
		align-items: flex-end;
	}
	.gauge-track {
		width: 100%;
		height: 12px;
		border-radius: 6px;
		background: var(--base);
		border: 1px solid var(--border);
		overflow: hidden;
	}
	.gauge-fill {
		height: 100%;
		border-radius: 6px;
		background: var(--vault);
		transition: width 320ms var(--ease-out);
	}
	.gauge-needle {
		position: absolute;
		bottom: 1px;
		transform: translateX(-50%);
		display: flex;
		flex-direction: column;
		align-items: center;
		pointer-events: none;
		transition: left 320ms var(--ease-out);
	}
	.needle-stem {
		width: 2px;
		height: 42px;
		background: var(--accent);
		border-radius: 1px;
	}
	.needle-cap {
		width: 10px;
		height: 10px;
		border-radius: 50%;
		background: var(--accent);
		margin-top: -4px;
		box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 55%, transparent);
	}
	.gauge-scale {
		display: flex;
		justify-content: space-between;
		font-family: var(--font-mono);
		font-size: 10.5px;
		color: var(--placeholder);
	}
	.inst-readout {
		font-family: var(--font-mono);
		font-size: 12px;
		color: var(--ink);
	}

	.power-meter-card {
		padding: 16px;
		border-radius: 20px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		text-align: left;
		transition: border-color 160ms, transform 160ms var(--ease-out);
	}
	.power-meter-card:hover {
		border-color: var(--accent-border);
	}
	.pm-head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 8px;
	}
	.pm-title {
		font-family: var(--font-mono);
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.1em;
		color: var(--soft);
	}
	.pm-watts {
		font-family: var(--font-mono);
		font-size: 13px;
		font-weight: 700;
		color: var(--accent);
		font-variant-numeric: tabular-nums;
	}
	.pm-watts.hot {
		color: var(--error);
	}
	.pm-dial {
		position: relative;
		height: 118px;
		border-radius: 14px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		overflow: hidden;
		display: flex;
		align-items: flex-end;
		justify-content: center;
	}
	.pm-svg {
		width: 100%;
		height: 100%;
		display: block;
	}
	.pm-needle-g {
		transition: transform 95ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	.pm-unit {
		position: absolute;
		bottom: 8px;
		left: 50%;
		transform: translateX(-50%);
		font-family: var(--font-mono);
		font-size: 8.5px;
		letter-spacing: 0.1em;
		color: var(--placeholder);
		pointer-events: none;
	}
	.pm-foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-family: var(--font-mono);
		font-size: 10.5px;
		color: var(--soft);
		font-variant-numeric: tabular-nums;
	}

	/* Scale & EQ sub-panels */
	.scale-box {
		padding: 12px 14px;
		border-radius: 12px;
		background: var(--low);
		border: 1px solid var(--border-soft);
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	:global([data-neumorphism="true"]) .scale-box {
		box-shadow:
			inset 3px 3px 8px var(--neu-recess-shadow),
			inset -2px -2px 5px var(--neu-recess-hi);
	}
	.scale-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.custom-scale-row {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.range-full {
		flex: 1;
		accent-color: var(--accent);
	}
	.num-input-wrap {
		display: inline-flex;
		align-items: center;
		gap: 2px;
		height: 30px;
		padding: 0 8px;
		border-radius: 8px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		font-family: var(--font-mono);
		font-size: 11.5px;
		font-weight: 700;
	}
	.num-input-wrap input {
		width: 36px;
		background: transparent;
		border: none;
		outline: none;
		color: var(--accent);
		font-family: var(--font-mono);
		font-size: 11.5px;
		font-weight: 700;
		text-align: right;
		-webkit-appearance: none;
		-moz-appearance: textfield;
		appearance: textfield;
	}
	.num-input-wrap input::-webkit-inner-spin-button,
	.num-input-wrap input::-webkit-outer-spin-button {
		-webkit-appearance: none;
		margin: 0;
	}

	.eq-chart {
		position: relative;
		height: 176px;
		padding: 14px 12px 10px;
		border-radius: 12px;
		background: var(--lowest);
		border: 1px solid var(--border-soft);
		display: grid;
		grid-template-columns: repeat(10, 1fr);
		gap: 6px;
	}
	:global([data-neumorphism="true"]) .eq-chart {
		box-shadow:
			inset 4px 4px 10px var(--neu-recess-shadow),
			inset -2px -2px 6px var(--neu-recess-hi);
	}
	.eq-zero {
		position: absolute;
		left: 12px;
		right: 12px;
		top: 50%;
		height: 1px;
		background: var(--border);
		pointer-events: none;
	}
	.eq-col {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 4px;
		z-index: 1;
	}
	.eq-db {
		font-family: var(--font-mono);
		font-size: 9.5px;
		color: var(--soft);
	}
	.eq-bar-wrap {
		position: relative;
		flex: 1;
		width: 24px;
		display: flex;
		align-items: flex-end;
		justify-content: center;
	}
	.eq-bar {
		width: 12px;
		border-radius: 4px;
		background: var(--vault);
		transition: height 120ms var(--ease-out);
	}
	.eq-bar.mid {
		background: var(--accent);
	}
	.eq-bar.dim {
		opacity: 0.32;
	}
	.eq-slider {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		opacity: 0;
		cursor: ns-resize;
		writing-mode: vertical-lr;
		direction: rtl;
	}
	.eq-freq {
		font-family: var(--font-mono);
		font-size: 9.5px;
		color: var(--soft);
	}
</style>
