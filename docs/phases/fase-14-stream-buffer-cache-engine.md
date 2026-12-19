# Fase 14 — Streaming Buffer Cache Engine (Prefetch 6 Detik + HTTP Range)

## Tujuan
Mengganti pembaca stream HTTP progresif saat ini dengan cache disk sementara berbasis chunk yang:
1. Menyediakan buffer minimal **6 detik ke depan** (dapat dikonfigurasi) dengan prioritas unduh cepat.
2. Memakai **HTTP Range** agar seek maju tidak perlu mengunduh seluruh awalan file.
3. Menyimpan chunk yang sudah terunduh di cache sementara sehingga seek mundur/maju ke bagian yang sudah pernah dibuffer tidak memanggil ulang jaringan (hemat kuota).

## Masalah Saat Ini (bukti kode)
- `crates/banksal-core/src/audio.rs:2480-2616` — `ProgressiveHttpSource` melakukan satu `GET` penuh secara sekuensial ke temp file `banksal-stream-<nanos>.tmp` (baris 2489-2492), tanpa header `Range`.
- `Seek::seek` (baris 2583-2605) **memblokir sampai `written >= target`** — seek maju menunggu unduhan sekuensial mencapai byte tujuan, padahal semua byte sebelumnya ikut terunduh.
- `Drop` (baris 2557-2561) **menghapus temp file** — pindah track, pause-and-release, atau kembali ke track sebelumnya memaksa unduhan ulang dari byte 0.
- `open_preloaded_decoder` (baris 1437-1440) membuka `ProgressiveHttpSource` baru untuk gapless preload; tidak berbagi cache dengan track aktif.
- Temp dir diisi FFI lewat `init_core` (`data_dir/tmp`, `crates/banksal-mobile-ffi/src/lib.rs:184,204`).
- Sudah ada preseden `Range` di `client.rs:download_stream_bytes_with_progress` untuk unduhan offline, jadi pola header/206/416 sudah dikenal.

## Desain Teknis

### 1. Modul Baru `crates/banksal-core/src/stream_cache.rs`
- Struktur direktori cache:
  ```
  <temp_dir>/stream-cache/<account_or_anon>/<sha256(key)>/
    meta.json      # total_bytes, supports_range, content_type, etag, chunk_size,
                   # bitmap chunk terisi, completed, last_access, duration_ms, bytes_per_sec
    data.bin       # sparse file, diisi per chunk (pwrite / seek+write)
  ```
- `key = "<account_id>:<track_id>"` (fallback: path URL tanpa query string bila hanya ada URL presigned; jangan pakai URL presigned penuh agar tanda tangan yang berubah tidak membuat entri baru).
- Chunk size dasar **256 KiB**; region awal (mis. 512 KiB pertama) diunduh segera saat track dibuka agar probe Symphonia cepat selesai dan lagu mulai berbunyi.

### 2. Alur Buka Track
1. Cek cache: ada `meta.json` + `data.bin`? Baca langsung dari disk (seek instan, 0 request).
2. Bila belum ada: kirim `GET` dengan `Range: bytes=0-65535`.
   - Balasan **206** → `supports_range = true`, total dari `Content-Range`; alokasikan berkas sparse `set_len(total)`; tulis chunk 0 lalu lanjut prefetch.
   - Balasan **200** (server mengabaikan Range) → mode fallback: unduh sekuensial append-only seperti perilaku sekarang, tandai `supports_range = false`; seek maju dalam mode ini masih menunggu isi sekuensial (perilaku terdegradasi, bukan crash). Tandai di halaman debug pipeline.
3. Header request: `Accept-Encoding: identity`, `Authorization: Bearer ...` hanya untuk stream non-`direct` (presigned S3 tidak butuh), timeout dan retry dengan backoff (pola `client.rs`).

### 3. Prefetch 6 Detik
- Target buffer: `target_bytes = ceil(bytes_per_sec * prefetch_secs)`, clamp minimal 2 chunk. Default `prefetch_secs = 6`, range setelan 2–30 detik.
- `bytes_per_sec = total_bytes / (duration_ms / 1000)` bila durasi diketahui; fallback estimasi bitrate (mis. 1000 kbps) bila durasi/Content-Length tidak tersedia.
- Worker prefetch berjalan satu thread per source: mengunduh chunk berurutan dari posisi baca saat ini sampai `pos + target_bytes`.
- Tiap kali pembaca maju melewati satu chunk, jendela prefetch ikut maju.
- Foreground read (chunk yang sedang dibutuhkan dekoder) diprioritaskan: worker membatalkan prefetch jauh dan mengunduh chunk yang diminta lebih dulu bila seek terjadi.

### 4. Seek Tanpa Unduh Ulang
- `Seek` hanya mengubah posisi baca + meminta chunk target:
  - Chunk target sudah ada di bitmap → baca `data.bin` langsung, **tanpa request HTTP**.
  - Belum ada → satu request `Range: bytes=chunk_start-chunk_end` (plus beberapa chunk berikutnya sesuai target prefetch), lalu lanjut normal.
- Bitmap/`meta.json` ditulis atomik (temp + rename) setiap chunk selesai agar cache tetap valid walau proses mati mendadak.
- Seek mundur ke bagian yang pernah dibuffer = instan (tidak ada pemblokiran seperti `seek()` lama).

### 5. Kebijakan Cache & Eviksi
- Batas default **512 MiB** (`stream_cache_max_mb`, dapat dikonfigurasi 128/256/512/1024).
- Eviksi LRU berdasarkan `last_access`; entri track yang sedang aktif dan track hasil preload gapless tidak boleh dieviksi. Entri > 7 hari juga dibersihkan saat startup.
- Akun logout/ganti akun: hapus direktori cache milik akun lama (sejalan dengan isolasi akun).
- Cache **hanya** untuk streaming sementara di `cacheDir`/`tmp`; tidak mengubah berkas offline di `Music/banksal/` dan tidak tercampur dengan `OfflineMusicStorage`.

### 6. Integrasi Gapless & Status Buffer
- `preload_next`/`open_preloaded_decoder` memakai `StreamCache` yang sama dengan key track berikutnya, sehingga saat transisi gapless source sudah siap dan track sebelumnya tetap tersimpan di cache.
- Tambah field snapshot FFI: `buffered_ahead_ms` (dihitung dari chunk kontigu di depan posisi baca ÷ `bytes_per_sec`) dan `stream_from_cache` (bool), untuk indikator buffer di UI/debug pipeline.
- Hapus file hanya lewat mekanisme cache (eviksi/clear/cleanup), bukan `Drop`.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core | `crates/banksal-core/src/stream_cache.rs` (baru), `audio.rs`, `models.rs`, `lib.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs`, `android/.../core/BanksalNativeBridge.kt` |

## Rencana Pengujian
- Server HTTP uji (in-process, mis. `tiny_http`/`hyper` di test) dengan tiga mode: mendukung Range 206, mengabaikan Range 200, dan gagal sekali lalu pulih (retry).
- Test: seek mundur ke area cached tidak menghasilkan request tambahan; seek maju hanya mengambil chunk target (bukan seluruh awalan); prefetch mencapai target 6 detik; chunk parsial/retry; eviksi menghormati batas dan tidak mengevakuasi track aktif; reopen cache setelah "crash" memakai data yang sudah ada; file belum lengkap di cleanup.
- Test integrasi audio: buka FLAC via URL uji, putar 10 detik, seek mundur 5 detik, seek maju 20 detik, pastikan posisi dan output benar tanpa blocking lama.

## Kriteria Selesai
- Start playback lebih cepat karena probe tidak menunggu unduhan penuh.
- Seek maju ekstensif memakai Range (tidak mengunduh awalan yang tidak diperlukan); seek mundur ke area ter-buffer tidak memicu HTTP request baru.
- Track yang pernah diputar tetap dapat diputar ulang dari cache selama belum dieviksi atau dihapus.
- Cache dibatasi ukuran dan dibersihkan pada logout/ganti akun; berkas offline tidak tersentuh.
- `cargo test -p banksal-core -p banksal-mobile-ffi` lulus.
