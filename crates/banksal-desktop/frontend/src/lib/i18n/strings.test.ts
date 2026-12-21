import { describe, expect, it } from 'vitest';
import { t } from './strings';
import { avatarUrl, coverUrl } from '$lib/api/tauri';

describe('i18n strings', () => {
	it('returns Indonesian and English labels consistently', () => {
		expect(t('nav_home', false)).toBe('Beranda');
		expect(t('nav_home', true)).toBe('Home');
		expect(t('vault_title', false)).toBe('Vault Pribadi');
		expect(t('vault_title', true)).toBe('Personal Vault');
		expect(t('settings_title', false)).toBe('Setelan');
		expect(t('settings_title', true)).toBe('Settings');
	});
});

describe('tauri asset protocol urls', () => {
	it('builds banksal-cover urls for covers and avatars', () => {
		expect(coverUrl('')).toBeNull();
		expect(coverUrl('abc123')).toContain('/cover/abc123');
		expect(avatarUrl('av-1')).toContain('/avatar/av-1');
	});
});
