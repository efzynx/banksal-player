# Fase 12 — Smart Offline Sync, Vault Manager Pro, Quick Tile & Android Auto (`v0.9.0`)

## Tujuan
Melengkapi siklus penggunaan harian *mobile* dan *in-car* melalui sinkronisasi offline playlist otomatis, pengelolaan penuh file Personal Vault dari HP, kontrol cepat via Quick Settings Tile Android, serta dukungan Android Auto.

## Ruang Lingkup Fitur

### 1. Auto-Sync Offline Playlist & Favorit (Wi-Fi Only)
- Sakelar **"Sinkronkan ke Offline Otomatis"** pada *Playlist* & daftar *Favorit* (opsi *Hanya Wi-Fi*).
- Background worker mendownload lagu baru yang masuk ke playlist/favorit tersinkron langsung ke `Music/banksal/` via `MediaStore`, serta opsional membersihkan track yang sudah dihapus dari playlist terkait.

### 2. Vault Manager Pro dari HP (`ProfileScreen`)
- Aksi pengelolaan langsung per lagu di **Personal Vault**:
  - **Hapus lagu dari Vault** melalui endpoint API server BANKSAL dengan pembaruan kuota instan.
  - **Edit metadata dasar** (Judul, Artis, Album, Nomor Track) dari dialog inspeksi untuk file Vault pribadi.
  - **Retry Upload Gagal** jika upload FLAC berukuran besar sempat terputus di tengah koneksi seluler.

### 3. Android Quick Settings Tile & Android Auto
- **Quick Settings Tile (`BanksalQuickTileService`):** Tile di panel notifikasi Android (`Play/Pause` + label singkat status *Bit-Perfect / DAC*) yang bekerja langsung dari layar mana pun.
- **Android Auto (`MediaBrowserServiceCompat`):** Menambahkan pohon konten untuk **Android Auto** (*Untuk Anda / Favorit / Playlist / Offline / Vault*) lengkap dengan kontrol suara & tampilan head-unit mobil.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core & Client | `crates/banksal-core/src/client.rs`, `crates/banksal-core/src/cache.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android Platform & UI | `android/.../service/BanksalQuickTileService.kt` (baru), `service/BanksalMediaBrowserService.kt` (baru), `ui/screens/ProfileScreen.kt`, `BrowseScreen.kt`, `AndroidManifest.xml` |

## Kriteria Selesai
- Playlist bertanda Auto-Sync otomatis terunduh ke penyimpanan offline saat ada koneksi Wi-Fi.
- Lagu di Personal Vault bisa diedit metadatanya atau dihapus langsung dari aplikasi mobile.
- Quick Settings Tile responsif di status bar Android dan daftar pustaka terbaca di emulator/head-unit Android Auto.
- Seluruh test Rust (`cargo test`) dan Android Gradle (`./gradlew testDebugUnitTest compileDebugKotlin`) lulus bersih.
