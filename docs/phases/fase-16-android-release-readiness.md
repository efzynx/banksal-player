# Fase 16 — Kesiapan Rilis & Distribusi Android

## Tujuan
Menutup celah distribusi dan keamanan agar aplikasi siap diunggah ke Play Store / didistribusikan stabil tanpa mengorbankan alur beta APK yang sudah berjalan.

## Masalah Saat Ini (bukti kode)
- CI dan beta-preview hanya menghasilkan APK (`assembleRelease`); artefak `.aab` sengaja tidak disertakan di workflow.
- Manifest memakai `android:icon="@drawable/ic_banksal"` dan `roundIcon` yang sama (`AndroidManifest.xml:25-27`), tidak ada `mipmap-anydpi-v26`/adaptive icon/monochrome layer untuk themed icon Android 13+.
- `android:allowBackup="true"` (`AndroidManifest.xml:24`) tanpa `dataExtractionRules`/`fullBackupContent`; DB SQLite berisi tabel `accounts` (sesi multi-akun).
- `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` ada di manifest tanpa penjelasan alur — berisiko ditinjau kebijakan Play.
- Tidak ada crash reporting / pelacak error lapangan; tidak ada baseline profile atau pengukuran startup.
- Signing rilis memakai secrets (`ANDROID_KEYSTORE_BASE64` dkk) di `beta-preview.yml`, dengan fallback keystore sekali pakai — perlu dipastikan jalur rilis memakai keystore permanen.

## Ruang Lingkup

### 1. Bundel Play Store (AAB) & Jalur Rilis
- Jangan menambahkan `bundleRelease` atau artefak `.aab` ke `.github/workflows/ci.yml` maupun `.github/workflows/beta-preview.yml`; CI dan beta preview hanya menerbitkan APK. Jika AAB Play Store dibutuhkan, hasilkan secara manual/lokal di luar workflow CI.
- Pastikan signing memakai keystore permanen dari secrets; gagalkan job rilis (bukan fallback keystore acak) bila secret tidak tersedia.
- Pertahankan APK untuk distribusi beta/sideload.
- Jangan mengubah versi (`appVersionName`/`appVersionCode`) pada fase ini; bump hanya saat diminta maintainer (AGENTS.md).

### 2. Ikon Adaptive & Themed
- Buat `res/mipmap-anydpi-v26/ic_launcher.xml` + `ic_launcher_round.xml` dengan `background` + `foreground` layer vektor.
- Sediakan layer `monochrome` untuk themed icon Android 13+.
- Arahkan `android:icon` dan `android:roundIcon` ke `@mipmap/ic_launcher`; pertahankan `ic_banksal` untuk notifikasi/wear/tile.

### 3. Aturan Backup & Privasi
- Tambah `android:dataExtractionRules` (Android 12+) dan `android:fullBackupContent` (Android 11-) yang mengecualikan database (`databases/`, file SQLite cache), file sesi/token, dan cache streaming.
- Putuskan apakah `allowBackup` tetap `true` (dengan aturan di atas) atau `false` untuk kejelasan.
- Siapkan materi Data Safety Play (data yang dikumpulkan, opsional crash report, tidak ada iklan).
- Tinjau `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`: ganti dengan panduan membuka setelan baterai perangkat, atau batasi dan dokumentasikan alasannya untuk policy review.

### 4. Crash Reporting Opsional
- Integrasi crash reporter yang opt-in (persetujuan eksplisit pengguna di onboarding/setelan), tanpa data pribadi lagu/akun.
- Minimal catat native crash dari lapisan Rust/JNI (`banksal-mobile-ffi`) bila memungkinkan, atau log lokal yang bisa diekspor pengguna dari Setelan → Tentang.
- Jangan menyertakan secret/DSN sensitif di repo; konfigurasi lewat build config/CI.

### 5. Performa Startup
- Tambah baseline profile module (`androidx.baselineprofile`) + macrobenchmark untuk cold start dan scroll Browse/Home.
- Target terukur: cold start ke siap interaksi turun dibanding baseline yang diambil sebelum perubahan; tidak ada ANR baru.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| CI/CD | `.github/workflows/beta-preview.yml`, `.github/workflows/ci.yml` |
| Android Manifest & Res | `android/app/src/main/AndroidManifest.xml`, `res/mipmap-anydpi-v26/*`, `res/xml/*`, `res/drawable/*` |
| Gradle | `android/app/build.gradle.kts` |
| UI | `ui/screens/SettingsScreen.kt` (Tentang/Privasi), `ui/theme/Strings.kt` |

## Kriteria Selesai
- CI dan beta preview hanya menerbitkan `.apk` beta bertanda tangan; `.aab` tidak disertakan dalam workflow, dan job rilis gagal jelas bila keystore tidak tersedia.
- Launcher menampilkan icon adaptive dan themed icon di Android 13+ tanpa clipping.
- Backup tidak menyertakan database sesi/token; aturan backup terverifikasi lewat `adb backup`/inspeksi.
- Crash report opt-in berfungsi (uji dengan crash sengaja di build internal) dan dapat dimatikan pengguna.
- Baseline profile terpasang dan benchmark startup terlapor.

## Catatan
Fase ini tidak menyentuh logika pemutar; dapat dikerjakan paralel dengan Fase 13–15 setelah Fase 14 stabil.
