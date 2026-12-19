# Fase 15 — Integrasi Buffer & Cache Streaming ke Pemutar dan Setelan

## Tujuan
Menghubungkan engine cache streaming Fase 14 ke pengaturan audio, indikator UI, siklus hidup layanan, dan gapless sehingga perilaku "prefetch 6 detik + cache sementara" dapat dikontrol dan diverifikasi pengguna.

## Ruang Lingkup

### 1. Setelan Core & FFI
Tambah field `AppSettings` + kolom/tabel `settings` (`banksal-core`):
- `stream_prefetch_secs: u32` default **6** (rentang 2–30).
- `stream_cache_max_mb: u32` default **512** (pilihan 128/256/512/1024).
- `stream_cache_enabled: bool` default `true` (bila dimatikan, kembali ke unduhan penuh non-cache sementara perilaku tetap benar).

Op FFI baru + binding JNI:
- `op_set_stream_cache_settings(prefetch_secs, max_mb, enabled)`
- `op_stream_cache_stats()` → `{entries, bytes_used, max_bytes, hits, misses}`
- `op_clear_stream_cache()`

Snapshot pemutar menambahkan `buffered_ahead_ms` dan `stream_from_cache` dari Fase 14.

### 2. UI Setelan (`SettingsScreen` → halaman Audio/Pemutaran)
Bagian baru **"Buffer & Cache Streaming"**:
- Slider **Buffer ke depan: 6 detik** (2–30 detik) dengan penjelasan singkat bahwa buffer lebih besar mengurangi risiko putus tapi memakai kuota lebih awal.
- Pilihan **Batas cache: 512 MB** (128/256/512/1024 MB).
- Info **"Cache terpakai: xx MB • n lagu"** + tombol **Bersihkan cache streaming** (konfirmasi).
- Toggle **Cache streaming aktif**.
- Semua label baru di `ui/theme/Strings.kt` (Indonesia + English).

### 3. Indikator di Pemutar
- Di Now Playing / halaman pipeline debug: chip kecil **"Buffer 6s"** (berubah sesuai `buffered_ahead_ms`) dan penanda **"dari cache"** saat `stream_from_cache = true`, plus peringatan bila server tidak mendukung Range.
- Saat seek ke area yang belum ter-buffer, tampilkan status buffering halus (bukan spinner layar penuh) dan posisi tetap di target.

### 4. Siklus Hidup Layanan
- `BanksalPlaybackService` tidak menghapus cache saat stop/idle-release/pause; cache hanya dibersihkan lewat aksi pengguna, eviksi LRU, atau logout/ganti akun.
- Saat `onTaskRemoved` (clear from Recents) atau `AUDIOFOCUS_LOSS`: simpan state sesi (Fase 13) dan biarkan cache sementara tetap ada agar buka berikutnya langsung dari buffer.
- File offline (`Music/banksal/` dan staging) tidak pernah masuk atau terhapus oleh cache streaming.

### 5. Ketahanan
- Tangani kondisi `cacheDir` dibersihkan OS saat aplikasi tidak berjalan: entry cache yang hilang dianggap miss dan diunduh ulang.
- Tangani `data.bin`/`meta.json` korup atau tidak konsisten (checksum/ukuran) dengan menghapus entri dan mengambil ulang.
- Pastikan total pemakaian disk tidak melebihi `stream_cache_max_mb` setelah startup, saat track baru dibuka, dan saat periode cleanup.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core | `crates/banksal-core/src/cache.rs`, `models.rs`, `stream_cache.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs`, `android/.../core/BanksalNativeBridge.kt` |
| Android | `android/.../ui/screens/SettingsScreen.kt`, `ui/screens/NowPlayingSheet.kt`, `ui/MainViewModel.kt`, `service/BanksalPlaybackService.kt`, `ui/theme/Strings.kt` |

## Rencana Pengujian
- Rust: roundtrip setelan, stats cache, clear cache, eviksi setelah perubahan batas.
- JVM/Compose: setelan tersimpan dan terbaca ulang, tombol clear memanggil bridge, label dwibahasa ada di `Strings.kt`.
- Uji perangkat/proxy: putar 10 detik → pause → seek mundur 5 detik → pastikan tidak ada request HTTP baru untuk byte yang sudah ada di cache; cek ukuran direktori cache bertambah dan menyusut setelah clear/eviksi.

## Kriteria Selesai
- Pengguna dapat mengatur target buffer (default 6 detik), batas cache, dan membersihkan cache dari Setelan.
- Indikator buffer/status cache tampil akurat di Now Playing atau pipeline debug.
- Cache bertahan lintas pause/stop/idle-release/swipe-from-recents sesuai kebijakan, dan tidak menyentuh berkas offline.
- Seluruh label baru tersedia dalam Bahasa Indonesia dan English; tes Rust dan Gradle lulus.
