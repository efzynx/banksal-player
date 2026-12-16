# Fase 5 — Mobile Koleksi (Favorit & Playlist) & Offline Pro (`v0.2.2`)

## Tujuan
Menghadirkan paritas fitur harian penting antara Desktop dan Android Mobile: pengelolaan **Favorit & Playlist**, progres unduhan offline dengan persentase/MB nyata, unduh satu album sekaligus, serta pencegahan duplikasi file `Music/banksal/` saat pemindaian musik lokal.

## Ruang Lingkup Fitur

### 1. Koleksi: Favorit & Manajemen Playlist
- **Tab / Sub-halaman Koleksi** yang terintegrasi rapi di Android (tanpa membuat *bottom dock* sesak — bisa diakses lewat tab cepat di Jelajah atau sub-tab di Offline/Koleksi):
  - **Daftar Favorit:** Menampilkan semua lagu favorit akun aktif, lengkap dengan tombol **Putar Semua**, **Acak**, dan gestur geser kanan-kiri.
  - **Playlist:** Daftar playlist pengguna dari server BANKSAL (`/api/v1/playlists`), buat playlist baru, hapus playlist, lihat daftar lagu di dalam playlist, dan putar seluruh playlist.
  - **Tambah ke Playlist:** Aksi cepat menambah lagu ke playlist pilihan dari dialog Inspeksi Metadata, detail album/artis, maupun menu utilitas Now Playing.
- **FFI Rust (`banksal-mobile-ffi`):**
  - Expose operasi: `op_list_favorites`, `op_list_playlists`, `op_get_playlist`, `op_create_playlist`, `op_delete_playlist`, `op_add_track_to_playlist`, `op_remove_track_from_playlist`.

### 2. Progres Unduhan Offline Nyata (`%` & MB) + Batch Unduh Album
- **Progress Byte Real-Time:**
  - `BanksalClient::download_stream_bytes_with_progress` di `banksal-core` melaporkan `(downloaded_bytes, total_bytes)` lewat callback/atomic state di `banksal-mobile-ffi`.
  - Kartu antrean unduhan di `OfflineScreen.kt` menampilkan progres deterministik nyata: **`45% · 28.4 / 62.8 MB`** dengan animasi bar progres halus serta estimasi kecepatan (`MB/s`).
- **Unduh Seluruh Album / Playlist:**
  - Tombol **Simpan Album Offline** di detail sheet album & playlist yang memasukkan seluruh track ke antrean unduhan berurutan (dengan tombol **Batalkan** per item atau semua).

### 3. Anti-Duplikasi `Music/banksal/` di Pemindaian Lokal
- `local_music.rs` secara default mengecualikan subfolder `Music/banksal/` (atau menautkannya ke entri offline) saat scan musik lokal otomatis aktif di `/storage/emulated/0/Music`, sehingga lagu yang sudah disimpan offline tidak muncul ganda pada filter **Semua**.
- Opsi kecil di **Setelan → Musik Lokal** bila pengguna tetap ingin memindai `Music/banksal/` secara manual.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core | `crates/banksal-core/src/client.rs`, `crates/banksal-core/src/local_music.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android UI | `android/.../core/BanksalNativeBridge.kt`, `MainViewModel.kt`, `BrowseScreen.kt`, `OfflineScreen.kt`, `CollectionsSheet.kt` (baru) |

## Kriteria Selesai
- Semua operasi Favorit & Playlist sinkron real-time dengan server BANKSAL.
- Unduhan offline Hi-Res FLAC menampilkan persentase & ukuran MB nyata hingga ekspor ke `Music/banksal/` selesai.
- Lagu offline tidak muncul ganda di filter **Semua** saat scan lokal aktif.
- `cargo test -p banksal-core` dan `./gradlew testDebugUnitTest compileDebugKotlin` lulus bersih.
