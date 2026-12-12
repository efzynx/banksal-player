# BANKSAL Player (Native Rust + Slint)

Klien pemutar audio Hi-Res Lossless resmi untuk server [BANKSAL v2](https://github.com/efzynx/BANKSAL), dibangun penuh dengan Rust (`symphonia` + `cpal` + `rusqlite`) dan UI deklaratif **Slint** bergaya *Tactile Retro-Modern Hi-Fi* (`N01`–`N08`).

## Struktur Workspace

- [`crates/banksal-core`](crates/banksal-core) — Pustaka inti lintas platform: klien REST OpenAPI (`/api/v1/*`), mesin pemutar lossless `symphonia` + `cpal`, serta cache offline FLAC + multi-akun SQLite.
- [`crates/banksal-desktop`](crates/banksal-desktop) — Aplikasi Desktop Native (`Linux`, `Windows`, `macOS`) dengan tata letak *Spatial Rail*, *Turntable Main Player* (`W02`/`N02`), *Setelan Audio & Tema* (`N03`), dan *Profil & Switch Akun* (`N04`).
- [`crates/banksal-android`](crates/banksal-android) — Target Android Mobile (`arm64-v8a` / `armeabi-v7a`) memakai `android-activity` + `cpal` AAudio + UI Mobile *Click-Wheel* (`N05`–`N08`), dengan `ForegroundService` + `MediaSession` (`PlayerService.java`) agar audio tetap jalan di latar belakang.
- [`docs/phases/`](docs/phases) — Panduan dan checklist per fase build Desktop & Android Mobile.

## Pengembangan Lokal (Desktop Linux)

```bash
cargo test
cargo run -p banksal-desktop
```

## Build Android (APK)

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi

export NDK=$HOME/Android/Sdk/ndk/27.0.12077973
export TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64
export CC_aarch64_linux_android=$TC/bin/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$TC/bin/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$TC/bin/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/bin/aarch64-linux-android26-clang

cargo build --target aarch64-linux-android -p banksal-android --release
mkdir -p crates/banksal-android/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/libbanksal_android.so \
   crates/banksal-android/app/src/main/jniLibs/arm64-v8a/

ANDROID_HOME=$HOME/Android/Sdk gradle -p crates/banksal-android assembleRelease
```

Rilis resmi memakai keystore permanen lewat env `BANKSAL_ANDROID_KEYSTORE`,
`BANKSAL_ANDROID_STORE_PASSWORD`, `BANKSAL_ANDROID_KEY_ALIAS`, dan
`BANKSAL_ANDROID_KEY_PASSWORD`. Detail lengkap ada di
[docs/phases/fase-3-android-mobile.md](docs/phases/fase-3-android-mobile.md).

Lihat [ROADMAP.md](ROADMAP.md) untuk daftar lengkap fase build Desktop dan Android Mobile.
