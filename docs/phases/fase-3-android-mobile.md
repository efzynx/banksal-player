# Fase 3 — Aplikasi Android Mobile (`N05`–`N08`)

## Tujuan
Mengompilasi `banksal-core` bersama UI Mobile Slint (`crates/banksal-android`) menjadi pustaka `.so` (`cdylib`) yang dijalankan oleh *Android NativeActivity / Slint Android backend* dengan target audio AAudio/USB DAC.

## Daftar Layar Target
- **`N05` Login & Setup Server**: Koneksi server HTTPS + login akun atau tempel token `bks_pat_*`.
- **`N06` Jelajah & Banner Cache Offline**: Grid 2 kolom, banner pemakaian cache FLAC, *floating mini capsule*, dan navigasi *Keycap Dock* bawah.
- **`N07` Main Player Click-Wheel**: Kartu sasis penuh dengan sampul *squircle*, lencana `USB DAC · 24/96`, slider progres, serta *Click-Wheel* 2-mode (`Transport` ↔ `Utilitas`).
- **`N08` Setelan Mobile**: Akun aktif, Exclusive Bit-Perfect / USB DAC, tema & animasi, dan kuota cache lokal.

## Prasyarat Toolchain Android (Lokal / CI)
1. Pasang target Rust Android via `rustup`:
   ```bash
   rustup target add aarch64-linux-android armv7-linux-androideabi
   cargo install cargo-ndk
   ```
2. Pastikan Android SDK & NDK r26+ terpasang (`ANDROID_HOME` & `ANDROID_NDK_HOME`).
3. Tambahkan `oboe` / `cpal` feature Android bila memakai output AAudio langsung:
   ```bash
   cargo ndk -t arm64-v8a -o crates/banksal-android/app/src/main/jniLibs build -p banksal-android --release
   ```
4. Kemas APK/AAB lewat Gradle (`crates/banksal-android/app`):
   ```bash
   ./gradlew assembleRelease
   ```
