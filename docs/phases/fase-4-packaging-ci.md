# Fase 4 — Packaging Lintas OS & GitHub Actions CI/CD

## Tujuan
Otomatisasi pengujian unit dan pembuatan artefak binary rilis setiap ada push/tag ke repositori `banksal-player`.

## Pipeline GitHub Actions (`.github/workflows/ci.yml`)
- **`core-test`**: Menjalankan `cargo test -p banksal-core` dan `cargo check -p banksal-desktop`.
- **`desktop-build`**: Matrix build `ubuntu-latest` (binary Linux), `windows-latest` (`banksal-player.exe`), dan `macos-latest` (Universal / Apple Silicon binary).
- **`android-ndk-check`**: Setup JDK 17 + Android NDK + `cargo-ndk`, kompilasi `libbanksal_android.so` untuk `aarch64-linux-android` (`arm64-v8a`), siap dikemas ke APK/AAB saat Gradle wrapper diaktifkan.
