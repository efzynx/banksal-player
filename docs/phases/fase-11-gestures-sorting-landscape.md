# Fase 11 — Gestur Now Playing, Sorting Pustaka & Mode Lanskap (`v0.8.0`)

## Tujuan
Meningkatkan kenyamanan navigasi satu tangan di Android serta fleksibilitas eksplorasi pustaka besar melalui gestur alami di layar pemutar, opsi pengurutan/filter pustaka lengkap, dan tata letak dua kolom saat HP digunakan dalam orientasi lanskap.

## Ruang Lingkup Fitur

### 1. Gestur Intuitif di `NowPlayingSheet`
- **Swipe-Down** pada header atau area sampul untuk menutup `NowPlayingSheet` ke Mini Player secara mulus.
- **Swipe Kiri / Kanan** pada sampul album untuk berpindah lagu *Next / Previous* dengan animasi geser halus.
- **Double-Tap** pada sampul album untuk toggle **Favorit** dengan umpan balik animasi ikon hati & haptik ringan.

### 2. Sorting, Filter Kualitas & Riwayat Pencarian di `BrowseScreen`
- Dropdown **Urutkan** di tab *Lagu* & *Album*: *Terbaru Ditambahkan, Judul (A–Z), Artis (A–Z), Tahun Rilis, Sample Rate / Bit-Depth Tertinggi*.
- Chip filter cepat **Hi-Res 24-bit** di bar filter untuk langsung menyaring koleksi resolusi tinggi saja.
- Penyimpanan **Riwayat Pencarian** terakhir (maksimal 8 query) sebagai chip tap cepat saat kolom cari difokuskan.

### 3. Tata Letak Adaptif Mode Lanskap / Layar Besar
- Penyesuaian `NowPlayingSheet.kt` dan `MainActivity.kt` untuk orientasi **Landscape / Tablet**:
  - Kolom kiri menampilkan sampul album + kontrol slider seek & volume.
  - Kolom kanan menampilkan *Click-Wheel*, panel *Lirik Apple Music*, atau *Antrean* secara berdampingan sehingga nyaman dijadikan *desk display* saat terhubung ke DAC di meja kerja.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Android UI | `android/.../ui/screens/NowPlayingSheet.kt`, `BrowseScreen.kt`, `MainActivity.kt` |
| State & Theme | `android/.../ui/MainViewModel.kt`, `ui/theme/Strings.kt` |

## Kriteria Selesai
- Gestur swipe-down, swipe sampul kiri/kanan, dan double-tap favorit berjalan mulus tanpa bentrok dengan slider seek maupun scroll lirik.
- Sorting dan filter Hi-Res berlaku konsisten pada daftar lagu, album, dan antrean *Putar Semua*.
- Mode Lanskap menampilkan dua kolom proporsional tanpa elemen terpotong pada rasio layar HP maupun tablet.
