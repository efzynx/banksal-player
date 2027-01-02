<div align="center">

<img src="packaging/linux/banksal-player.png" alt="BANKSAL Player Icon" width="88" />

# BANKSAL Player

Native lossless and Hi-Res music player for [BANKSAL](https://github.com/efzynx/BANKSAL).<br/>
One shared Rust audio engine (`banksal-core`), two native clients: **GPUI 0.3** for desktop (Linux & Windows) and **Kotlin Jetpack Compose** for Android (`arm64-v8a`).

[Status](#status) · [Install](#install--download) · [Getting Started](#getting-started) · [Screenshots](#screenshots) · [Architecture](#architecture) · [Features](#features) · [Desktop vs Android](#desktop-vs-android) · [Build](#building--running) · [Limitations](#known-limitations) · [Contributing](#branching--contributing)

</div>

---

## Status

BANKSAL Player is in **beta**. Development happens on the `beta` branch; stable releases are promoted to `main` after verification, so `main` may lag behind the current beta feature set. Beta builds can change behavior between previews, and there is no stable release yet.

## Install / Download

There are no stable release binaries yet. Two options are available:

- **Beta preview builds** from the repository's GitHub Actions **Beta Build Preview** workflow artifacts and any pre-releases published from it: Linux x86_64 (`.AppImage`, and optionally `.deb`, `.rpm`, or `.tar.gz`), Windows x86_64 (`.exe`, optionally `.zip`), and Android `arm64-v8a` (`.apk`). Preview artifacts are only available while the workflow run or pre-release that produced them is retained, and desktop preview binaries are not code-signed or notarized, so Windows may show an unknown-publisher warning. When a pre-release includes `SHA256SUMS.txt`, verify your download against it.
- **Build from source** — see [Building & Running](#building--running).

### System Requirements

| Platform | Requirement |
| --- | --- |
| Android | Android 8.0 (API 26) or newer, `arm64-v8a` device only; no 32-bit ARM or x86 build |
| Linux | x86_64 with Wayland or X11; ALSA audio output |
| Windows | x86_64 |
| macOS | No supported build; macOS is not a release target |

A reachable [BANKSAL](https://github.com/efzynx/BANKSAL) server is required for streaming; the player does not bundle a server.

## Getting Started

1. Start the app. The login screen defaults to the hosted BANKSAL server at `https://api.banksal.my.id`.
2. To use your own server instead, enable the custom/self-hosted server option and enter your BANKSAL server's base URL (for example `https://api.example.com`, without a trailing path).
3. Sign in with your BANKSAL username and password, or switch to API-token sign-in and paste a native API token (tokens start with `bks_pat_`). Tokens are stored on the device.
4. If you forgot your password, use the forgot-password flow on the login screen; it sends a 6-digit reset code to your verified email address, when the server has email delivery configured.

Multiple accounts can be saved on the device. Switching accounts or signing out stops playback immediately and clears account-scoped playback state, so one account's Personal Vault tracks never continue playing under another account.

---

## Screenshots

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/main-player.webp" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/main-player.webp" />
    <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/main-player.webp" alt="BANKSAL Player — Main Player and Queue" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/browse.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/browse.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/browse.webp" alt="BANKSAL Player — Browse Library" width="100%" />
      </picture>
      <sub><strong>Browse</strong> — Filter by source, collections, lossless, and Hi-Res quality.</sub>
    </td>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/settings.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/settings.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/settings.webp" alt="BANKSAL Player — Audio and Settings" width="100%" />
      </picture>
      <sub><strong>Audio &amp; Appearance</strong> — Direct output, bit-perfect mode, DSP, themes, and scaling.</sub>
    </td>
  </tr>
</table>

<table>
  <tr>
    <td width="33%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/home.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/light/home.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/home.webp" alt="BANKSAL Player Android — Home" width="100%" />
      </picture>
      <sub><strong>Android Home</strong></sub>
    </td>
    <td width="33%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/mainplayer.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/light/mainplayer.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/mainplayer.webp" alt="BANKSAL Player Android — Now Playing" width="100%" />
      </picture>
      <sub><strong>Android Now Playing</strong></sub>
    </td>
    <td width="33%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/statistik.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/light/statistik.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/mobile/dark/statistik.webp" alt="BANKSAL Player Android — Listening Statistics" width="100%" />
      </picture>
      <sub><strong>Android Listening Statistics</strong></sub>
    </td>
  </tr>
</table>

---

## Architecture

Core playback, networking, USB audio, DSP, and local caching live in `crates/banksal-core` so desktop and Android stay consistent in behavior. Audio is decoded locally via `symphonia` (FLAC, ALAC, AAC/M4A, MP3, WAV, OGG) and routed to OS output (`cpal` / ALSA / AAudio) or Android USB-OTG Direct UAC1/UAC2.

```mermaid
flowchart TB
    Server["BANKSAL Server (/api/v1/*)"] <--> Core["banksal-core (Rust)<br/>REST client · Audio engine · Multi-TCP cache · USB UAC1/UAC2 · DSP · SQLite"]
    Core --> Desktop["banksal-desktop<br/>GPUI 0.3 (Linux & Windows)"]
    Core --> FFI["banksal-mobile-ffi<br/>JNI (libbanksal_mobile_ffi.so)"]
    FFI --> Android["android/<br/>Kotlin + Jetpack Compose (arm64-v8a)"]
```

When exclusive bit-perfect USB DAC mode is active, all DSP stages are bypassed automatically. Hardware volume follows UAC2 Feature Unit descriptors when supported, with perceptual dB mapping and per-DAC limits. Removing the app from Android Recents or losing audio focus immediately stops playback and releases the USB DAC so system audio recovers without replugging the dongle.

## Features

- **Resilient Hi-Res Streaming:** multi-TCP parallel HTTP Range fetcher with hedged straggler rescue, PCM startup pre-fill, cross-rate gapless pre-buffering, instant stream cancellation on track switch, configurable LRU disk cache, and rolling diagnostic logs (`playback.log` with URL scrubbing).
- **Strict Lossless & Hi-Res Classification:** only lossless codecs (FLAC, ALAC, WAV, AIFF, DSD, PCM) above 16-bit or above 48 kHz display the Hi-Res badge; lossy codecs (AAC, MP4, MP3, Opus, OGG) are never counted as Hi-Res.
- **Audiophile DSP (non-bit-perfect mode):** 10-band graphic EQ, Parametric EQ with AutoEQ `.txt` import, ReplayGain (track/album + anti-clip), headphone crossfeed, and L/R balance.
- **Browse & Collections Manager:** filter your library by `All`, `Local`, `Global`, `Vault`, and `Collections` (`Playlists` and `Favorites`) directly in Browse, plus a dedicated Collections Manager with playlist editing and multi-select bulk track removal.
- **Personal Vault & Multi-Account Isolation:** 16 MiB chunked uploads with pause/resume/cancel, server-backed metadata editing (including `album_artist`), track visibility controls, one-time lifetime BYO R2 unlock support, and immediate playback stop + state reset on account switch or sign-out.
- **Synchronized Lyrics:** word-level timing with configurable glow intensity (`0–150%`), glow style (`word` / `letter`), and lift animation (`off` / `word` / `letter`), automatically falling back to word mode for complex/cursive scripts.
- **Offline & Auto-Sync:** Android exports offline downloads to `Music/banksal/` via `MediaStore` (excluded from local library scans by default to avoid duplicates) with optional Wi-Fi-only Auto-Sync and managed cleanup.
- **Bilingual UI:** complete English and Indonesian localization synced with backend responses via `Accept-Language`.

## Desktop vs Android

| Area | Desktop (`banksal-desktop`) | Android (`android/`) |
| --- | --- | --- |
| Interface | GPUI 0.3, resizable turntable (`70–200%`), sidebar rail | Kotlin + Jetpack Compose, 4-tab floating dock, 2-column landscape |
| Audio output | `cpal` shared / ALSA direct | AAudio + USB-OTG UAC1/UAC2 bit-perfect + per-DAC hotplug profiles |
| OS integration | System tray, OS media keys, single-instance | Foreground service, MediaSession, Home Widget, Quick Tile, Android Auto |
| Offline | Local SQLite index + LRU stream cache | `MediaStore` `Music/banksal/`, Auto-Sync (Favorites & Playlists) |
| Themes & language | Dark / Light / System, color schemes, EN & ID | Dark / Light / System, color schemes, ambient glow, EN & ID |

## Workspace Layout

- [`crates/banksal-core`](crates/banksal-core) — REST client (`/api/v1/*`), audio decoder/output, parallel range cache, USB UAC1/UAC2 driver, DSP, lyrics fetcher, local music scanner, and SQLite store.
- [`crates/banksal-desktop`](crates/banksal-desktop) — native Linux & Windows desktop client built with GPUI 0.3.
- [`crates/banksal-mobile-ffi`](crates/banksal-mobile-ffi) — JNI bridge exposing `banksal-core` to Android.
- [`android/`](android) — native Android app (`arm64-v8a`).

## Building & Running

### Prerequisites

- **Desktop & core:** the stable Rust toolchain (`rustup default stable`). CI builds with Rust stable on Linux and Windows.
- **Linux** additionally needs the native audio/GPUI libraries used by CI (Debian/Ubuntu package names):

  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libasound2-dev libdbus-1-dev libfontconfig1-dev libfreetype-dev pkg-config \
    libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev \
    libwayland-dev libx11-dev libvulkan-dev
  ```

- **Android:** JDK 17, Android SDK platform 35, Android NDK 27, and `cargo-ndk`. Set `ANDROID_HOME` and `ANDROID_NDK_HOME` to your SDK and NDK 27 directories (CI uses NDK `27.2.12479018`).

### Desktop & Core (Linux / Windows)

```bash
cargo test -p banksal-core -p banksal-mobile-ffi
cargo check -p banksal-desktop
cargo run -p banksal-desktop
```

Linux packaging metadata for `.deb` (cargo-deb) and `.rpm` (cargo-generate-rpm) lives in `crates/banksal-desktop/Cargo.toml`; the desktop entry and icon are in [`packaging/linux/`](packaging/linux). The Beta Build Preview workflow uses these to produce `.AppImage`, `.deb`, `.rpm`, and `.tar.gz` packages.

### Android (`arm64-v8a` APK)

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked

# ANDROID_NDK_HOME must point to an NDK 27 installation
cargo ndk -P 26 -t arm64-v8a -o android/app/src/main/jniLibs build --release -p banksal-mobile-ffi

cd android
./gradlew testDebugUnitTest compileDebugKotlin
./gradlew assembleRelease
```

The release APK is written to `android/app/build/outputs/apk/release/app-release.apk`. For signed releases, provide `BANKSAL_KEYSTORE_PATH`, `BANKSAL_KEYSTORE_PASSWORD`, `BANKSAL_KEY_ALIAS`, and `BANKSAL_KEY_PASSWORD` via environment variables. Never commit keystores or tokens to Git.


## Known Limitations

- **Beta software:** features and behavior may change between preview builds; there is no stable release yet.
- **Android is `arm64-v8a` only** (Android 8.0+). There is no 32-bit ARM, x86, or AAB build; distribution is APK-only.
- **No macOS build.** Desktop targets are Linux and Windows x86_64.
- **Unsigned desktop previews:** beta desktop binaries are not code-signed or notarized, so operating-system warnings on first launch are expected.
- **A BANKSAL server is required** for account, library, and streaming features; the hosted server is the default, or you can point the app at a self-hosted BANKSAL server.
- **USB DAC bit-perfect mode (Android)** depends on the DAC exposing UAC1/UAC2 interfaces the app can claim exclusively; while exclusive mode is active, all DSP (EQ, ReplayGain, crossfeed) is bypassed by design. Removing the app from Recents or losing audio focus stops playback and releases the DAC.

## Branching & Contributing

Routine development and pull requests target **`beta`**. **`main`** is reserved for stable releases promoted from `beta` after verification.

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for how to contribute, [`AGENTS.md`](AGENTS.md) for architecture invariants, JNI sync rules, and verification commands, [`CHANGELOG.md`](CHANGELOG.md) for release notes, and [`SECURITY.md`](SECURITY.md) for reporting security issues.

## License

Copyright (C) 2026–2027 Ahmad Fauzan Adiman.

Licensed under the [GNU General Public License v3.0 or later](LICENSE) (`GPL-3.0-or-later`).
