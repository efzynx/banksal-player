# Fase 17 — Pengujian & Pemecahan ViewModel

## Tujuan
Menaikkan kepercayaan pada perubahan dengan cakupan tes yang memadai dan memecah `MainViewModel` monolitik menjadi controller per fitur yang dapat diuji, tanpa mengubah perilaku pengguna.

## Masalah Saat Ini (bukti kode)
- Total Kotlin ±18.462 baris (27 file) tetapi tes JVM hanya 3 file / 222 baris: `AutoSyncPlanTest`, `ModelsTest`, `BrowseSortingTest`. Tidak ada folder `androidTest`.
- `ui/MainViewModel.kt` 2.709 baris; `ui/screens/NowPlayingSheet.kt` 2.607 baris; `ui/screens/SettingsScreen.kt` 1.853 baris; `MainActivity.kt` 1.320 baris.
- Semua state dan aksi memanggil singleton `BanksalNativeBridge` langsung, sehingga sulit di-unit-test tanpa perangkat.

## Ruang Lingkup

### 1. Abstraksi Bridge (`PlayerBridge`)
- Definisikan interface Kotlin `BanksalBridge` yang mencerminkan semua metode `BanksalNativeBridge` (play, queue, settings, account, offline, vault, lyric, stream cache).
- Implementasi produksi `NativeBanksalBridge` mendelegasikan ke `BanksalNativeBridge` (JNI tetap sama).
- `MainViewModel` menerima `BanksalBridge` via constructor/DI sederhana (viewModel factory), memungkinkan `FakeBanksalBridge` di tes JVM.
- Pastikan signature JNI di `BanksalNativeBridge.kt` tetap sinkron dengan `crates/banksal-mobile-ffi` (sesuai AGENTS.md).

### 2. Unit Test ViewModel (JVM)
Cakupan minimum:
- Antrean: play, next/prev, enqueue next, dedup, shuffle/repeat, habis antrean.
- Persistensi Fase 13: simpan/restore sesi tanpa autoplay, resume posisi per track, reset saat selesai.
- Isolasi akun: ganti akun/logout menghentikan playback dan membersihkan state.
- Offline: rencana Auto-Sync, Wi-Fi-only gate, cleanup `managedTrackIds`, anti-duplikasi.
- Stream cache: setelan prefetch/cache diteruskan ke bridge; stats & clear.
- Error handling: track 404/stream gagal, library kosong, network error saat offline.

### 3. Tes Sistem Android (Robolectric / Instrumented)
- `BanksalPlaybackService`: notifikasi MediaStyle, aksi prev/play/next/stop, `onTaskRemoved` memanggil stop + release, audio focus loss/duck, update metadata/state.
- `BanksalMediaBrowserService`: `onGetRoot`, `onLoadChildren`, root menu, search (Fase 18).
- `BanksalQuickTileService` dan `BanksalPlayerWidget` (update state).
- Compose UI test: swipe Now Playing, double-tap favorit, Filter & Sort Browse, dialog Vault, setelan buffer.
- Bila lingkungan CI tidak memadai untuk emulator, minimal jalankan Robolectric untuk service dan Compose UI test dengan Robolectric; instrumented test opsional untuk rilis.

### 4. Pemecahan `MainViewModel`
Pecah bertahap tanpa mengubah API ke `MainActivity` (delegasi dulu, pindah bertahap):
- `PlayerController` — antrean, transport, posisi, snapshot, gapless preload.
- `LibraryController` — browse, filter/sort, pencarian, detail album/artis, riwayat pencarian.
- `OfflineController` — unduhan offline, Auto-Sync, storage, Vault upload.
- `AccountController` — login/logout, multi-akun, session restore.
- `SettingsController` — AppSettings, DSP/EQ, output profile, stream cache settings.
- `MainViewModel` menjadi fasad untuk `MainUiState` dan lifecycle.
Target: tidak ada file Kotlin > ±800 baris tanpa alasan kuat; perubahan ini murni refactor dengan tes sebagai jaring pengaman.

### 5. CI
- Tambah langkah `./gradlew -p android testDebugUnitTest lintDebug` pada PR (Android job sudah berjalan di `ci.yml`, tanpa gate `include_mobile`).
- Publikasikan ringkasan hasil tes; pertahankan `cargo test -p banksal-core -p banksal-mobile-ffi`.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Bridge & DI | `android/.../core/BanksalBridge.kt` (baru), `core/BanksalNativeBridge.kt`, `ui/MainViewModel.kt` |
| Controller | `android/.../ui/controller/PlayerController.kt`, `LibraryController.kt`, `OfflineController.kt`, `AccountController.kt`, `SettingsController.kt` (baru) |
| Tes | `android/app/src/test/java/id/banksal/player/**` (baru), `android/app/src/androidTest/**` (opsional) |
| CI | `.github/workflows/ci.yml` |

## Kriteria Selesai
- `FakeBanksalBridge` tersedia; tes ViewModel JVM mencakup antrean, persistensi, isolasi akun, offline, dan stream cache.
- Service media, Android Auto, widget, dan tile memiliki minimal smoke test.
- `MainViewModel` terpecah menjadi controller dengan perilaku identik (diverifikasi tes dan uji manual Now Playing/Browse/Offline/Settings).
- `./gradlew -p android testDebugUnitTest lintDebug` lulus di CI PR.
