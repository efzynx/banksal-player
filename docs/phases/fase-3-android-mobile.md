# Fase 3 — Aplikasi Android Mobile (`N05`–`N08`)

## Tujuan
Mengompilasi `banksal-core` bersama UI Mobile Slint (`crates/banksal-android`) menjadi pustaka `.so` (`cdylib`) yang dijalankan oleh *Android NativeActivity / Slint Android backend* dengan target audio AAudio/USB DAC, plus lapisan `ForegroundService` + `MediaSession` agar pemutaran tetap hidup saat aplikasi di latar belakang.

## Daftar Layar Target
- **`N05` Login & Setup Server**: Koneksi server HTTPS + login akun (kata sandi → token `bks_pat_` diterbitkan otomatis) atau tempel token langsung.
- **`N06` Jelajah & Banner Cache Offline**: Grid 2 kolom, filter scope Global/Vault, pencarian ber-debounce, ringkasan cache FLAC, *floating mini capsule*, dan navigasi *Keycap Dock* bawah.
- **`N07` Main Player Click-Wheel**: Kartu sasis penuh dengan sampul *squircle*, lencana output DAC, slider progres, serta *Click-Wheel* 2-mode (`Transport` ↔ `Utilitas`).
- **`N08` Setelan Mobile**: Akun aktif, Exclusive Bit-Perfect / Gapless, tema & animasi, kuota Vault, ringkasan cache offline, dan tombol hentikan pemutaran.

## Status Implementasi

| Bagian | Berkas | Isi |
| :--- | :--- | :--- |
| UI Mobile `N05`–`N08` | `crates/banksal-android/ui/mobile.slint` | Login (sandi/token), Jelajah + album sheet, Offline, Setelan, mini capsule, Keycap Dock, Main Player Click-Wheel. Memakai ulang `theme/icons/components/types.slint` milik desktop (tanpa duplikasi). |
| Logika aplikasi | `crates/banksal-android/src/lib.rs` | Sesi & akun tersimpan (token di SQLite lokal), pustaka album/track, antrean + shuffle/repeat, favorit, cache offline FLAC, kuota Vault, pengaturan persisten, timer progres 400 ms, auto-advance saat `Ended`. |
| Latar belakang & MediaSession | `src/service.rs` + `app/src/main/java/id/banksal/player/PlayerService.java` | `startForegroundService` tipe `mediaPlayback`, `MediaSession` (metadata + putar/jeda/sebelumnya/berikutnya/stop), notifikasi media tanpa androidx, izin `POST_NOTIFICATIONS` (Android 13+) diminta saat start. |
| Ikon & tema Android | `app/src/main/res/` | `ic_banksal` (launcher), `ic_stat_banksal` (notifikasi), warna & tema `BanksalTheme` (status bar gelap matte). |
| Penyimpanan lokal | `LocalStore::open_in(internal_data_path)` | SQLite `player.db` + `cache/audio` di direktori internal aplikasi (bukan `dirs` OS yang tidak tersedia di Android). |

Perintah Java → Rust memakai `nativeCommand(int)` (`1` toggle, `2` prev, `3` next, `4` stop, `5` play, `6` pause) yang diteruskan ke event loop Slint lewat antrean `MediaCommand`. Arah sebaliknya memakai `PlayerService.updateState(...)` untuk memperbarui metadata/PlaybackState/notifikasi. Rust mematikan service dengan aksi `HALT` agar tidak memicu balik perintah stop.

## Prasyarat Toolchain Android (Lokal / CI)
1. Pasang target Rust Android via `rustup`:
   ```bash
   rustup target add aarch64-linux-android armv7-linux-androideabi
   ```
2. Pastikan Android SDK & NDK r26+ terpasang (`ANDROID_HOME` & `ANDROID_NDK_HOME`).
3. Build `.so` manual tanpa `cargo-ndk` (yang dipakai CI):
   ```bash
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
   ```
   Alternatif satu perintah: `cargo ndk -t arm64-v8a -o crates/banksal-android/app/src/main/jniLibs build -p banksal-android --release`.
4. Kemas APK/AAB lewat Gradle (`crates/banksal-android/app`):
   ```bash
   ANDROID_HOME=$HOME/Android/Sdk gradle -p crates/banksal-android assembleRelease
   ```
   Rilis resmi memakai keystore permanen lewat env
   `BANKSAL_ANDROID_KEYSTORE`, `BANKSAL_ANDROID_STORE_PASSWORD`,
   `BANKSAL_ANDROID_KEY_ALIAS`, `BANKSAL_ANDROID_KEY_PASSWORD`. Tanpa env itu
   Gradle memakai keystore debug (hanya untuk uji lokal / CI beta).

## Verifikasi
- `cargo test -p banksal-android` — unit test antrean & format lulus (host).
- `cargo build --target aarch64-linux-android -p banksal-android --release` — `.so` `arm64-v8a`.
- `gradle assembleRelease` — APK berisi Java service, manifest, ikon, dan `jniLibs`.
- **Belum**: uji di perangkat fisik (playback latar belakang saat layar mati, USB DAC eksternal, notifikasi media di lockscreen).
