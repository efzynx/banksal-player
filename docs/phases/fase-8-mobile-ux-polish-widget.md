# Fase 8 — Mobile UX Polish: Editor Antrean, Lirik Offset & Android Home Widget (`v0.5.0`)

## Tujuan
Menyempurnakan interaksi harian dan integrasi sistem Android agar pengalaman menggunakan BANKSAL Player terasa setara aplikasi musik native kelas atas: manajemen antrean interaktif, lirik dengan penyesuaian timing, serta kontrol langsung dari layar utama (Home Screen Widget).

## Ruang Lingkup Fitur

### 1. Editor Antrean Interaktif di Now Playing
- **Hapus Lagu dari Antrean:** Gestur geser kiri atau tombol hapus ringkas pada baris lagu di panel Antrean (`NowPlayingSheet.kt`).
- **Urutkan Ulang (Reorder):** Tombol naik/turun atau drag handle untuk memindahkan urutan lagu yang akan diputar berikutnya.
- **Aksi Cepat Antrean:** Tombol **Kosongkan Antrean** (selain lagu yang sedang diputar) dan **Simpan Antrean sebagai Playlist**.
- **FFI Rust (`banksal-mobile-ffi`):**
  - Expose `op_remove_queue_index`, `op_move_queue_item`, `op_clear_upcoming_queue`.

### 2. Pengalaman Lirik Gaya Apple Music + Penyesuaian Offset (`±0.2s`)
- **Kontrol Offset Lirik Cepat:** Tombol `-0.2s` / `Reset` / `+0.2s` di bar sumber lirik untuk menggeser sinkronisasi lirik online (LRCLIB / KuGou / LyricsPlus) bila sedikit lebih cepat atau lambat dari master FLAC, dan otomatis tersimpan per-lagu di cache SQLite lokal.
- **Efek Fokus Visual:** Baris lirik non-aktif memakai gradasi opasitas lembut (dan blur halus pada Android 12+ saat `reduce_motion` mati) dengan animasi scroll spring menuju posisi aktif.

### 3. Android Home Screen Widget (Jetpack Glance / RemoteViews)
- Widget ukuran **4×1 (Kompak)** dan **4×2 (Cover + Kontrol)** yang menampilkan:
  - Sampul album, judul lagu, artis, badge **Bit-Perfect / Hi-Res**, serta tombol **Prev / Play-Pause / Next**.
  - Mengetuk cover/judul langsung membuka aplikasi ke layar Now Playing.
  - Terhubung langsung ke `BanksalPlaybackService` sehingga status widget otomatis tersinkron saat lagu berganti atau dijeda dari lock-screen.
- Opsional: **Quick Settings Tile** untuk Play/Pause cepat dari panel notifikasi Android.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core & FFI | `crates/banksal-core/src/cache.rs` (simpan `lyric_offset_ms`), `crates/banksal-mobile-ffi/src/lib.rs` |
| Android UI | `android/.../ui/screens/NowPlayingSheet.kt`, `MainViewModel.kt` |
| Android Widget | `android/.../widget/BanksalPlayerWidget.kt` (baru), `res/xml/banksal_widget_info.xml`, `AndroidManifest.xml` |

## Kriteria Selesai
- Antrean bisa diedit (hapus, pindah urutan, kosongkan) tanpa mengganggu lagu yang sedang berputar.
- Offset lirik tersimpan permanen per lagu dan langsung memengaruhi posisi highlight lirik.
- Widget Home Screen tampil rapi di tema Gelap & Terang serta tombol kontrolnya bekerja walau aplikasi sedang di latar belakang.
- Seluruh unit test Rust & Android Gradle lulus bersih.
