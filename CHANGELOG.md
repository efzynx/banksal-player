# Changelog

All notable changes to BANKSAL Player are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Version numbers and release dates are assigned by the maintainer when a
release is tagged; beta preview builds use pre-release version labels on the
`beta` branch ahead of stable releases on `main`.

## [Unreleased]

## [1.0.0] - 2027-01-02

First stable release of BANKSAL Player across Linux, Windows, and Android (`arm64-v8a`), aligned with BANKSAL `1.0.0`.

### Added

- **Shared Rust audio engine (`crates/banksal-core`):** BANKSAL REST client (`/api/v1/*`), local lossless/lossy decoding (FLAC, ALAC, AAC/M4A, MP3, WAV, OGG), multi-TCP parallel HTTP Range streaming cache with hedged straggler rescue, PCM startup pre-fill, cross-rate gapless pre-buffering, instant stream cancellation on track switch, rolling diagnostic logs (`playback.log` with URL scrubbing), audiophile DSP (10-band GEQ, Parametric EQ with AutoEQ import, ReplayGain, crossfeed, L/R balance), synchronized word-level lyrics, local music scanner, and SQLite persistence for accounts, settings, and offline index.
- **Desktop client (`crates/banksal-desktop`):** native GPUI 0.3 application for Linux (`x86_64`) and Windows (`x86_64`) with resizable turntable Now Playing, Browse & dedicated Collections Manager (playlist editing and multi-select bulk track removal), Personal Vault manager, offline cache, bilingual English/Indonesian UI, Dark/Light/System themes, system tray, and OS media controls.
- **Android client (`android/`, Kotlin + Jetpack Compose, `arm64-v8a`, Android 8.0+):** JNI bridge (`crates/banksal-mobile-ffi`), foreground playback service, MediaSession, home-screen widget, Quick Settings tile, Android Auto, offline export to `Music/banksal/` via `MediaStore` with Wi-Fi Auto-Sync, Browse & Collections Manager, Personal Vault upload/metadata management, and USB-OTG Direct UAC1/UAC2 bit-perfect DAC output with hardware volume, per-device hotplug profiles, and immediate DAC release on Recents swipe or audio focus loss.
- **Personal Vault, BYO R2 & Multi-Account Isolation:** 16 MiB chunked uploads with pause/resume/cancel, metadata editing (`album_artist` included), track visibility controls, standalone lifetime BYO R2 unlock display, and immediate playback stop + state reset on account switch or sign-out.
- **Automated Release Pipelines:** stable release workflow (`.github/workflows/release.yml`) for `vX.Y.Z` tags on `main` producing verified Linux (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`), Windows (`.exe`, `.zip`), and permanently signed Android `arm64-v8a` `.apk` assets with `SHA256SUMS.txt`, alongside `.github/workflows/beta-preview.yml` for preview builds on `beta`.

### Known limitations

- Android is `arm64-v8a` only and distributed as APK; no AAB build.
- No macOS build; desktop targets are Linux and Windows `x86_64`.
- Desktop binaries are not code-signed or notarized.
