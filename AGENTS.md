# AGENTS.md

Guidelines, architecture notes, and workflow constraints for contributors and automated agents working on **banksal-player** (`efzynx/banksal-player`), a public open-source native lossless music player built with a shared Rust core, GPUI native desktop UI, and Kotlin Jetpack Compose Android UI.

## Public Repository Standards

- **Professional communication only:** This repository is public. Branch names, commit messages, pull request titles/descriptions, code comments, and documentation must be written in a neutral, objective engineering tone. Never write conversational replies or reference private chats.
- **Branch names:** Do not use template prefixes with slashes such as `feat/`, `fix/`, `chore/`, `docs/`, or `improve/`. Use short, natural lowercase hyphenated English names describing the change directly (e.g., `fix-cover-audio`, `update-stream-cache`).
- **Commit messages:** Do not use template prefixes such as `feat:`, `fix:`, `improve:`, `chore:`, or `docs:`. Write short, technical, natural human English messages describing what changed (e.g., `Clear upload queue on account switch`, `Guard stale upload progress updates`).
- **Code comments:** Keep comments minimal, brief, and limited to important or non-obvious logic (invariants, race conditions, hardware constraints). Do not add redundant comments that restate the code.
- **No secrets or signing artifacts in Git:** Never commit keystores (`.jks`, `.keystore`), base64 keystore dumps, API tokens, or credentials. Release signing is handled via GitHub Actions secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`).
- **Versioning discipline:** Do **not** bump `Cargo.toml`, `android/app/build.gradle.kts` (`appVersionName` / `appVersionCode`), `InitPayload.version`, or `.github/workflows/beta-preview.yml` defaults automatically per phase or PR. Version bumps must only happen when explicitly requested by a maintainer.

## Repository Architecture

- `crates/banksal-core/`: Shared Rust library containing:
  - Async REST API client (`client.rs`) for `efzynx/BANKSAL` (`/api/v1/*`)
  - Audio engine (`audio.rs`, `uac_descriptors.rs`, `linux_alsa.rs`): `symphonia` decoding (FLAC/ALAC/AAC/M4A/MP3/WAV/OGG), `cpal`/OS audio, USB-OTG Direct UAC1/UAC2 bit-perfect output, cross-rate gapless pre-buffering, UAC2 Feature Unit hardware volume control
  - Audiophile DSP (`eq.rs`): 10-band GEQ, Parametric EQ + AutoEQ `.txt` import, ReplayGain (track/album + anti-clip), headphone crossfeed, L/R balance — auto-bypassed in bit-perfect mode
  - Local SQLite store (`cache.rs`): settings, multi-account sessions, offline track index, lyrics cache, per-track lyric timing offsets, per-device output profiles, and local track metadata overrides (`track_meta_overrides`)
  - Multi-source lyrics fetcher (`lyrics.rs`) and local music scanner (`local_music.rs`)
- `crates/banksal-desktop/`: Native GPU-accelerated desktop client (GPUI 0.3, Linux & Windows targets; no macOS CI targets unless explicitly requested) with system tray and OS media controls (`media.rs`, `tray.rs`).
- `crates/banksal-mobile-ffi/`: JNI bridge (`libbanksal_mobile_ffi.so`) exposing `banksal-core` operations to Android.
- `android/`: Native Android application (Kotlin, Jetpack Compose, `arm64-v8a` primary ABI) with:
  - Foreground playback service (`BanksalPlaybackService`), MediaSession, Home Screen Widget (`BanksalPlayerWidget`), Quick Settings Tile (`BanksalQuickTileService`), and Android Auto (`BanksalMediaBrowserService`)
  - USB DAC hotplug detection (`UsbDacHotplugManager`) and `MediaStore` offline export (`OfflineMusicStorage` -> `Music/banksal/`)
  - Compose UI (`ui/screens/`, `ui/components/`, `ui/theme/`)

## Key Invariants

Preserve these invariants when modifying the codebase:

### Audio, USB DAC & Account Isolation
- **Exclusive USB DAC release on exit:** Clearing the app from Recents (`onTaskRemoved`) or receiving `AUDIOFOCUS_LOSS` must stop playback and synchronously release/reset the USB DAC (`USBDEVFS_CONNECT` + `USBDEVFS_RESET`) so shared OS audio recovers without unplugging the dongle.
- **Bit-perfect DSP bypass:** Active EQ/DSP must automatically bypass when exclusive bit-perfect mode is engaged. Hardware volume uses UAC2 Feature Unit descriptors when supported, with perceptual dB mapping and safe volume limits per device profile.
- **Account isolation:** Switching accounts or signing out must stop active playback immediately and clear account-scoped playback state so tracks from one account's Personal Vault never continue playing under another account.
- **M4A / ALAC handling:** Preserve codec normalization for `.m4a` / `.alac` / `.aac` streams across core and mobile FFI.

### Metadata & Quality Classification
- **Strict lossless / Hi-Res rule:** `isLossless` must allow only lossless codecs (`""`, `flac`, `alac`, `wav`, `aiff`, `aif`, `dsd`, `dsf`, `dff`, `pcm`). `isHiRes` requires `isLossless && (bitDepth > 16 || sampleRate > 48000)`. Never match substrings like `"hi"` in `quality` (the server sends `"HIGH"` for lossy AAC/MP4).
- **Real listening statistics:** Prefer `GET /api/v1/me/stats` (uncapped SQL aggregation). Fall back to `GET /api/v1/history` only when older servers return HTTP `404`/`405`, and mark `history_capped = true` when the 200-item backend cap is hit. Never display fabricated/dummy metrics.

### Offline Storage & Auto-Sync
- Export offline tracks directly into `Music/banksal/` via `MediaStore` on Android (avoid hidden cache-only storage). Keep `local_skip_banksal_folder` enabled by default so local scanning does not duplicate offline downloads.
- Auto-Sync (`AutoSyncPrefs.kt`) supports Favorites and per-Playlist sync, Wi-Fi-only gating, and optional cleanup. Auto-Clean must remove only track IDs recorded in `managedTrackIds`, never manually saved offline files.

### Vault Management
- Vault deletion calls `POST /api/v1/me/vault/delete` and refreshes quota immediately.
- Vault metadata editing calls `PATCH /api/v1/me/vault/tracks/{id}` (including `album_artist`); on HTTP `404`/`405` (older servers), save locally in `track_meta_overrides` and inform the user clearly that the change is device-local.
- Failed vault uploads retain their temporary file until dismissed or successfully retried.

### UI/UX & Localization
- **4-tab floating bottom dock:** `Home` · `Browse` · `Offline` · `Settings`.
  - `HomeScreen` displays real data only (active audio/DAC pill, Continue Listening, 2x2 Quick Access grid, Recently Added Albums, Frequently Played, true Hi-Res Lossless picks) and hides empty sections.
  - `BrowseScreen` uses a compact 2-row header (Search + popup **Filter & Sort** button containing `Source`: `All | Local | Global | Vault | Collections`, Sort, Lossless, and Hi-Res; Row 2: segmented `[Tracks | Artists | Albums]` + Shuffle/Play, or `[Playlists | Favorites]` when `Collections` is selected, with `Shuffle`/`Play` shown on `Favorites` and `Manage` shown on both subtabs).
  - `CollectionsManagerScreen` provides dedicated management for Playlists, Auto-Sync, and Favorites (including multi-select bulk removal using persisted `playlist_position`), accessible from Profile (`Manage Collections`) and Browse Collections.
  - `ProfileScreen` uses a centered hero profile card + grouped menu rows leading to **Listening Statistics**, **Vault Storage** (no duplicate full Vault track list), **Manage Collections**, and **Saved Accounts**.
- **Now Playing ergonomics:** Swipe-down on header/cover closes to Mini Player; horizontal cover swipe skips tracks; double-tap cover toggles Favorite with haptic feedback; landscape/wide screens (`>= 600dp`) use a 2-column split layout.
- **Compatibility & i18n:** Keep Apple Music-style lyrics effects working on Android 11+ (avoid OS-restricted Liquid Glass APIs). Keep all user-visible labels updated in both Indonesian and English (`ui/theme/Strings.kt`).
- **Themes:** Maintain Dark, Light, and System themes, multiple color schemes, and toggleable ambient cover glow.

## Git & CI Workflow

1. **Base all new work on `origin/beta`.** Sync `beta` first:
   `git fetch origin beta && git checkout beta && git pull --ff-only origin beta`
   (or create the focused branch directly from `origin/beta`).
2. Create a focused branch with a short, natural hyphenated name and no slash prefix (e.g., `fix-cover-audio`, `update-stream-cache`). Do not use `feat/`, `fix/`, `docs/`, or `chore/`.
3. Keep repository documentation (`README.md`, `AGENTS.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`) accurate; internal development process notes (`ROADMAP.md`, `docs/phases/`) are excluded from version control via `.gitignore`.
4. Keep `.github/workflows/ci.yml` triggered for both `main` and `beta` pull requests and pushes.
5. Keep Android CI and beta preview artifacts APK-only; do not add `bundleRelease`/AAB to workflows.
6. Keep `.github/workflows/beta-preview.yml` OS/artifact selection explicit and do not re-enable macOS build targets unless requested.
7. Open focused pull requests against `beta` after passing verification. Do **not** target `main` for routine work.
8. Treat `main` as the stable release branch. Promote `beta` to `main` only after the user explicitly confirms that `beta` is safe and ready for a stable release.

## Verification Commands

```bash
# Rust core and mobile FFI tests
cargo test -p banksal-core -p banksal-mobile-ffi

# Desktop crate compile check
cargo check -p banksal-desktop

# Android Kotlin compilation and JVM unit tests
cd android && ./gradlew testDebugUnitTest compileDebugKotlin
```

When modifying Rust/JNI signatures (`crates/banksal-mobile-ffi`), keep `android/app/src/main/java/id/banksal/player/core/BanksalNativeBridge.kt` in exact sync and test on a physical `arm64-v8a` device before shipping audio/USB DAC changes.
