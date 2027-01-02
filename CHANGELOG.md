# Changelog

All notable changes to BANKSAL Player are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Version numbers and release dates are assigned by the maintainer when a
release is tagged; beta preview builds may use pre-release version labels
that do not appear here until the corresponding release is published.

## [Unreleased]

Current beta state, developed on the `beta` branch. No stable release has
been published yet; stable releases will be promoted to `main` after
verification.

### Added

- Shared Rust audio engine (`crates/banksal-core`): BANKSAL REST client,
  local decoding (FLAC, ALAC, AAC/M4A, MP3, WAV, OGG), multi-TCP parallel
  HTTP Range streaming cache, DSP (10-band EQ, parametric EQ with AutoEQ
  import, ReplayGain, crossfeed, L/R balance), synchronized lyrics, local
  music scanning, and SQLite storage for accounts, settings, and offline
  index.
- Desktop client (`crates/banksal-desktop`) for Linux and Windows built
  with GPUI 0.3, replacing the previous Slint interface: browse and
  collections management, turntable Now Playing, queue, themes, bilingual
  English/Indonesian UI, system tray, and OS media keys.
- Android client (`android/`, Kotlin + Jetpack Compose, `arm64-v8a`,
  Android 8.0+) sharing the Rust core through the JNI bridge
  (`crates/banksal-mobile-ffi`): foreground playback service, MediaSession,
  home-screen widget, Quick Settings tile, Android Auto, offline downloads
  with Auto-Sync, and USB-OTG UAC1/UAC2 bit-perfect DAC output with
  per-device profiles.
- Personal Vault support on both clients: chunked uploads with
  pause/resume/cancel, metadata editing, track visibility controls, and
  multi-account isolation that stops playback on account switch or
  sign-out.
- Sign-in against the hosted BANKSAL server by default, or a custom
  self-hosted BANKSAL server URL, using username/password or a native API
  token (`bks_pat_*`), with an email-code password reset flow.
- Beta Build Preview workflow producing Linux x86_64 packages
  (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`), Windows x86_64 `.exe`/`.zip`,
  and Android `arm64-v8a` APK artifacts, with optional GitHub pre-release
  publishing and SHA256 checksums.

### Known limitations

- Beta software: behavior may change between preview builds.
- Android is `arm64-v8a` only and distributed as APK; no AAB build.
- No macOS build; desktop targets are Linux and Windows x86_64.
- Desktop preview binaries are not code-signed or notarized.
