import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as dialogOpen } from '@tauri-apps/plugin-dialog';

export function isTauriRuntime(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
	if (!isTauriRuntime()) {
		throw new Error(`Tauri runtime tidak tersedia untuk perintah: ${cmd}`);
	}
	return tauriInvoke<T>(cmd, args);
}

export async function listen<T>(
	event: string,
	handler: (payload: T) => void
): Promise<UnlistenFn> {
	if (!isTauriRuntime()) {
		return () => {};
	}
	return tauriListen<T>(event, (ev) => handler(ev.payload));
}

export function coverUrl(hash: string | null | undefined, size = 320): string | null {
	if (!hash || !hash.trim()) return null;
	const clean = encodeURIComponent(hash.trim());
	const qs = size > 0 ? `?w=${size}` : '';
	if (typeof navigator !== 'undefined' && /windows/i.test(navigator.userAgent)) {
		return `http://banksal-cover.localhost/cover/${clean}${qs}`;
	}
	return `banksal-cover://localhost/cover/${clean}${qs}`;
}

export function avatarUrl(cacheKey: string | null | undefined, size = 128): string | null {
	if (!cacheKey || !cacheKey.trim()) return null;
	const clean = encodeURIComponent(cacheKey.trim());
	const qs = size > 0 ? `?w=${size}` : '';
	if (typeof navigator !== 'undefined' && /windows/i.test(navigator.userAgent)) {
		return `http://banksal-cover.localhost/avatar/${clean}${qs}`;
	}
	return `banksal-cover://localhost/avatar/${clean}${qs}`;
}

export async function pickAudioFiles(): Promise<string[]> {
	if (!isTauriRuntime()) return [];
	const selected = await dialogOpen({
		multiple: true,
		filters: [
			{
				name: 'Audio & Lyrics',
				extensions: ['flac', 'alac', 'm4a', 'wav', 'aiff', 'mp3', 'ogg', 'opus', 'lrc']
			}
		]
	});
	if (!selected) return [];
	return Array.isArray(selected) ? selected : [selected];
}

export async function pickFolder(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const selected = await dialogOpen({ directory: true, multiple: false });
	return typeof selected === 'string' ? selected : null;
}

export async function pickAutoEqFile(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const selected = await dialogOpen({
		multiple: false,
		filters: [{ name: 'AutoEQ Profile', extensions: ['txt'] }]
	});
	return typeof selected === 'string' ? selected : null;
}

export async function pickImageFile(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const selected = await dialogOpen({
		multiple: false,
		filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'webp'] }]
	});
	return typeof selected === 'string' ? selected : null;
}

export async function windowMinimize() {
	if (isTauriRuntime()) await getCurrentWindow().minimize();
}
export async function windowToggleMaximize() {
	if (isTauriRuntime()) await getCurrentWindow().toggleMaximize();
}
export async function windowClose() {
	if (isTauriRuntime()) await getCurrentWindow().close();
}
