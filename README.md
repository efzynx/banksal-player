# BANKSAL Player (Desktop Rust + GPUI & Android Kotlin Compose + Rust Core)

Klien pemutar audio Hi-Res Lossless resmi untuk server [BANKSAL v2](https://github.com/efzynx/BANKSAL), ditenagai mesin audio lossless Rust (`banksal-core`: `symphonia` + `cpal` + USB-OTG Direct UAC1/UAC2 + `oboe`/AAudio + `rusqlite`) dengan UI Desktop native **GPUI** dan UI Android Native **Kotlin Jetpack Compose (Material 3)**.

## Struktur Workspace

- [`crates/banksal-core`](crates/banksal-core) — Pustaka inti lintas platform: klien REST OpenAPI (`/api/v1/*`), mesin pemutar lossless `symphonia` + `cpal` / Pure Rust USB-OTG UAC1/UAC2 Bit-Perfect + `oboe` AAudio, pemindai musik lokal, serta cache offline FLAC + multi-akun SQLite.
- [`crates/banksal-desktop`](crates/banksal-desktop) — Aplikasi Desktop Native (`Linux`, `Windows`) dengan UI GPUI *Tactile Retro-Modern Hi-Fi* (*Spatial Rail*, *Turntable Main Player*, *Setelan Audio & Tema*, *Profil & Switch Akun*).
- [`crates/banksal-mobile-ffi`](crates/banksal-mobile-ffi) — Bridge JNI (`libbanksal_mobile_ffi.so`) yang mengekspor seluruh mesin `banksal-core` ke Android secara langsung.
- [`android/`](android) — Aplikasi Android Native (`Kotlin` + `Jetpack Compose` + `MediaSessionCompat` + `Coil`, `arm64-v8a`) dengan UI *Click-Wheel*, Apple Music-style lirik tersinkron, Audio Pipeline overlay, pemilih folder SAF, dan dukungan background service + notifikasi media.
- [`docs/phases/`](docs/phases) — Panduan dan checklist per fase build Desktop & Android Mobile.

## Pengembangan Lokal (Desktop Linux)

```bash
cargo test -p banksal-core
cargo run -p banksal-desktop
```

## Build Android (APK — `arm64-v8a`)

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked

ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/27.0.12077973 \
  cargo ndk -P 26 -t arm64-v8a -o android/app/src/main/jniLibs build --release -p banksal-mobile-ffi

cd android
ANDROID_HOME=$HOME/Android/Sdk ./gradlew testDebugUnitTest assembleRelease
```

APK hasil build berada di `android/app/build/outputs/apk/release/app-release.apk`.
Rilis resmi memakai keystore lewat env `BANKSAL_KEYSTORE_PATH`, `BANKSAL_KEYSTORE_PASSWORD`, `BANKSAL_KEY_ALIAS`, dan `BANKSAL_KEY_PASSWORD`.

Lihat [ROADMAP.md](ROADMAP.md) untuk daftar lengkap fase build Desktop dan Android Mobile.
