<div align="center">

<img src="packaging/linux/banksal-player.png" alt="BANKSAL Player Icon" width="88" />

# BANKSAL Player

Native lossless and Hi-Res music player for [BANKSAL](https://github.com/efzynx/BANKSAL).<br/>
One shared Rust audio engine (`banksal-core`), two native clients: **GPUI 0.3** for desktop (Linux & Windows) and **Kotlin Jetpack Compose** for Android (`arm64-v8a`).

[Screenshots](#screenshots) · [Architecture](#architecture) · [Features](#features) · [Desktop vs Android](#desktop-vs-android) · [Build](#building--running) · [Contributing](#branching--contributing)

</div>

---

## Screenshots

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/main-player.webp" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/main-player.webp" />
    <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/main-player.webp" alt="BANKSAL Player Desktop — Turntable and Queue" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/browse.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/browse.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/browse.webp" alt="BANKSAL Player Desktop — Browse Library" width="100%" />
      </picture>
      <sub><strong>Desktop Browse</strong> — Filter by source, collections, lossless, and Hi-Res quality.</sub>
    </td>
    <td width="50%" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/settings.webp" />
        <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/light/settings.webp" />
        <img src="https://raw.githubusercontent.com/efzynx/BANKSAL/media/desktop/dark/settings.webp" alt="BANKSAL Player Desktop — Audio and Settings" width="100%" />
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
      <sub><strong>Listening Statistics</strong></sub>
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

### Desktop & Core (Linux / Windows)

```bash
cargo test -p banksal-core -p banksal-mobile-ffi
cargo check -p banksal-desktop
cargo run -p banksal-desktop
```

### Android (`arm64-v8a` APK)

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked

ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/27.0.12077973 \
  cargo ndk -P 26 -t arm64-v8a -o android/app/src/main/jniLibs build --release -p banksal-mobile-ffi

./gradlew -p android testDebugUnitTest compileDebugKotlin
./gradlew -p android assembleRelease
```

The release APK is written to `android/app/build/outputs/apk/release/app-release.apk`. For signed releases, provide `BANKSAL_KEYSTORE_PATH`, `BANKSAL_KEYSTORE_PASSWORD`, `BANKSAL_KEY_ALIAS`, and `BANKSAL_KEY_PASSWORD` via environment variables. Never commit keystores or tokens to Git.

## Branching & Contributing

Routine development and pull requests target **`beta`**. **`main`** is reserved for stable releases promoted from `beta` after verification.

See [`AGENTS.md`](AGENTS.md) for architecture invariants, JNI sync rules, and verification commands.

## License

Copyright (C) 2026–2027 Ahmad Fauzan Adiman.

Licensed under the [GNU General Public License v3.0 or later](LICENSE) (`GPL-3.0-or-later`).
