# Fase 6 — Mobile Profil, Statistik Mendengar, Multi-Akun & Upload Vault (`v0.3.0`)

## Tujuan
Menghadirkan halaman **Profil & Statistik Nyata**, dukungan **Multi-Akun** tanpa logout ulang, serta fitur **Upload Personal Vault** langsung dari penyimpanan HP (FLAC/M4A/WAV) dengan indikator progres live seperti versi Web.

## Ruang Lingkup Fitur

### 1. Halaman Profil & Statistik Mendengar Nyata
- Dapat diakses ringkas dari ikon profil di header atas atau sub-menu Setelan:
  - **Ringkasan Statistik Real (dari `/api/v1/history`):** Total pemutaran, total durasi mendengar, persentase lagu **Hi-Res Lossless**, dan album terfavorit.
  - **Top Artists & Top Songs:** Daftar peringkat artis dan lagu paling sering diputar, lengkap dengan tombol **Putar Semua Top Songs**.
  - **Visualisasi Kuota Personal Vault:** Meter pemakaian penyimpanan Vault (`terpakai / kuota GB`) beserta tier akun (`free` / `pro` / `vvip`).

### 2. Multi-Akun (Simpan & Ganti Akun Seketika)
- Menyimpan lebih dari satu akun/server di SQLite lokal (`accounts` di `banksal-core` — sudah ada di core!).
- Aksi **Tambah Akun**, **Ganti Akun Aktif** (otomatis menghentikan pemutaran sebelumnya, membersihkan state pustaka, lalu memuat pustaka akun baru), dan **Hapus Akun**.
- **FFI Rust (`banksal-mobile-ffi`):**
  - Expose `op_list_accounts`, `op_switch_account`, `op_remove_account`, `op_list_history_stats`.

### 3. Upload Personal Vault Langsung dari Android
- Pemilih berkas audio native (`ActivityResultContracts.OpenMultipleDocuments` untuk `audio/flac`, `audio/mp4`, `audio/x-m4a`, `audio/wav`, `audio/mpeg`).
- Upload multipart streaming ke `/api/v1/me/vault/upload` (melalui `BanksalClient::upload_vault_track` dengan progress bar persentase + ukuran MB real-time).
- Setelah upload selesai, pustaka Vault otomatis disegarkan dan kuota Vault langsung diperbarui.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core | `crates/banksal-core/src/client.rs` (tambah multipart upload + progress) |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android UI | `android/.../ui/screens/ProfileScreen.kt` (baru), `VaultUploadSheet.kt` (baru), `MainViewModel.kt`, `MainActivity.kt` |

## Kriteria Selesai
- Statistik profil 100% real dari riwayat server (tanpa angka dummy).
- Ganti akun langsung menghentikan lagu yang sedang berjalan dan memuat data akun target dengan bersih.
- Upload file FLAC/M4A dari HP masuk ke Personal Vault dan bisa langsung diputar di Mobile maupun Desktop.
- `cargo test -p banksal-core` dan `./gradlew testDebugUnitTest compileDebugKotlin` lulus bersih.
