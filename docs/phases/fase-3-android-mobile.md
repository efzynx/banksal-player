# Fase 3 — Aplikasi Android Mobile (`N05`–`N08`, Pure Rust)

## Tujuan
Mengompilasi `banksal-core` bersama UI Mobile Slint (`crates/banksal-android`) menjadi pustaka `.so` (`arm64-v8a`) dan merakitnya menjadi `.apk` **100% lewat Rust (`cargo-apk2` + `NativeActivity`)** tanpa Gradle maupun Java.

## Daftar Layar Target
- **`N05` Login & Setup Server**: Koneksi server HTTPS + login akun (kata sandi → token `bks_pat_` diterbitkan otomatis) atau tempel token langsung.
- **`N06` Jelajah & Banner Cache Offline**: Grid 2 kolom, filter scope Global/Vault, pencarian ber-debounce, ringkasan cache FLAC, *floating mini capsule*, dan navigasi *Keycap Dock* bawah.
- **`N07` Main Player Click-Wheel**: Layar penuh tanpa scroll dengan sampul *squircle*, pill kualitas **`Lossless` / `Hi-Res Lossless`** klikable (menampilkan spek audio & output `AAudio` nyata), slider progres, *Click-Wheel* 2-mode bersih (**Transport**: Play/Pause, Next, Previous, Shuffle ↔ **Utilitas**: Repeat, Favorite, Download Offline, Lirik, Antrean), serta overlay **Lirik tersinkronisasi** & **Antrean** di dalam Main Player.
- **`N08` Setelan Mobile**: Akun aktif, Exclusive Bit-Perfect / Gapless, tema & animasi, kuota Vault, ringkasan cache offline, dan kontrol hentikan pemutaran.

## Struktur Implementasi Pure Rust

| Bagian | Berkas | Isi |
| :--- | :--- | :--- |
| UI Mobile `N05`–`N08` | `crates/banksal-android/ui/mobile.slint` | Login (sandi/token), Jelajah + album sheet, Offline, Setelan, mini capsule, Keycap Dock, Main Player Click-Wheel bersih + overlay Lirik & Antrean + pill spek audio. Memakai ulang `theme/icons/components/types.slint` milik desktop. |
| Logika aplikasi | `crates/banksal-android/src/lib.rs` | Sesi & akun tersimpan (token di SQLite lokal), pustaka album/track, antrean + shuffle/repeat, lirik tersinkronisasi, favorit, cache offline FLAC, kuota Vault, pengaturan persisten, timer progres 400 ms, auto-advance saat `Ended`. |
| Konfigurasi APK Pure Rust | `crates/banksal-android/Cargo.toml` | `[package.metadata.android]` untuk `cargo-apk2` (`id.banksal.player`, `arm64-v8a`, `has_code = false`, `NativeActivity`). |
| Aset & Tema Android | `crates/banksal-android/android/res/` | `ic_banksal` (launcher), warna & tema `BanksalTheme` (`@android:style/Theme.Material.NoActionBar`). |
| Penyimpanan lokal | `LocalStore::open_in(internal_data_path)` | SQLite `player.db` + `cache/audio` di direktori internal aplikasi Android. |

## Prasyarat Toolchain Android (`cargo-apk2`)
1. Pasang target Rust `aarch64-linux-android` & CLI `cargo-apk2`:
   ```bash
   rustup target add aarch64-linux-android
   cargo install cargo-apk2 --locked
   ```
2. Pastikan Android SDK, Build-Tools, dan NDK 27+ terpasang (`ANDROID_HOME` & `ANDROID_NDK_ROOT`).
3. Build APK debug / release Pure Rust (`arm64-v8a`):
   ```bash
   export ANDROID_HOME=$HOME/Android/Sdk
   export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/27.0.12077973
   cargo apk2 build -p banksal-android
   ```
   Untuk build `--release`, sediakan keystore lewat env `CARGO_APK_RELEASE_KEYSTORE` dan `CARGO_APK_RELEASE_KEYSTORE_PASSWORD`.

## Verifikasi
- `cargo test -p banksal-android` — unit test antrean & format (host).
- `cargo ndk -t arm64-v8a check -p banksal-android` — cross-check Android di CI.
- `cargo apk2 build -p banksal-android` — merakit APK `arm64-v8a` tanpa Gradle/Java.
- **Belum**: uji di perangkat fisik (playback AAudio, USB DAC eksternal). Jika nanti dibutuhkan playback latar belakang dengan notifikasi lockscreen (`ForegroundService` + `MediaSession`), modul tersebut dapat ditambahkan terpisah kemudian.
