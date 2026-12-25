# BANKSAL Player

Native lossless & Hi-Res music player for [BANKSAL](https://github.com/efzynx/BANKSAL), powered by a shared Rust core (`banksal-core`) with a GPU-accelerated **GPUI** desktop app (Linux & Windows) and a native **Kotlin Jetpack Compose** Android app (`arm64-v8a`).

## Features

- **Bit-perfect playback & audio engine:** FLAC, ALAC, AAC/M4A, MP3, WAV, and OGG decoding via `symphonia`, OS output (`cpal` / AAudio), pure-Rust USB-OTG Direct UAC1/UAC2 output, gapless pre-buffering, and UAC2 hardware volume control.
- **Audiophile DSP:** 10-band GEQ, Parametric EQ with AutoEQ `.txt` import, ReplayGain (track/album + anti-clip), headphone crossfeed, and L/R balance — automatically bypassed in exclusive bit-perfect mode.
- **Personal Vault & multi-account isolation:** Multi-account session switching with strict playback/offline/upload isolation, chunked Vault uploads with per-file and bulk pause/resume/cancel, auto-dismiss for completed items, and metadata/visibility management.
- **Synced lyrics & themes:** Word-synced lyrics with configurable glow intensity (`0–150%`), glow mode (word/letter), and popup lift wave (off/word/letter) with automatic shaping fallback for joined scripts, plus Dark/Light/System themes and bilingual Indonesian/English UI.
- **Streaming cache & offline sync:** Configurable stream prefetch/LRU disk cache, MediaStore offline export to `Music/banksal/` on Android, Auto-Sync (Wi-Fi only option), and local music library scanning.
- **Platform integration:** System tray, OS media controls, and single-instance activation on Desktop; foreground MediaSession service, Home Screen Widget, Quick Settings Tile, USB DAC hotplug profiles, and Android Auto on Android.

## Workspace Layout

| Path | Description |
| --- | --- |
| [`crates/banksal-core`](crates/banksal-core) | Shared Rust library: `/api/v1/*` REST client, audio engine, USB UAC1/UAC2 descriptors, DSP, lyrics fetcher, local scanner, and SQLite store. |
| [`crates/banksal-desktop`](crates/banksal-desktop) | Native desktop client built with GPUI 0.3 for Linux and Windows (turntable player, spatial rail, Vault, billing/plans, settings, profile). |
| [`crates/banksal-mobile-ffi`](crates/banksal-mobile-ffi) | JNI bridge (`libbanksal_mobile_ffi.so`) exposing `banksal-core` to Android. |
| [`android/`](android) | Native Android client (Kotlin, Jetpack Compose, Material 3, `arm64-v8a`). |

## Development & Verification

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

Release APK output: `android/app/build/outputs/apk/release/app-release.apk`.
Release signing reads `BANKSAL_KEYSTORE_PATH`, `BANKSAL_KEYSTORE_PASSWORD`, `BANKSAL_KEY_ALIAS`, and `BANKSAL_KEY_PASSWORD` from the environment (never commit keystores or credentials).

## Contributing & Branches

- Active integration branch: **`beta`** — base feature branches and pull requests on `beta`.
- Stable release branch: **`main`** — promoted from `beta` only after verification.
- See [AGENTS.md](AGENTS.md) for architecture invariants and CI constraints.

## License

Licensed under **GPL-3.0-or-later**.
