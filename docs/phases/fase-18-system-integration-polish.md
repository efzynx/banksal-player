# Fase 18 — Integrasi Sistem, Android Auto, Lokalisasi & Polish

## Tujuan
Melengkapi integrasi dengan sistem operasi dan pengalaman sekunder: antrean MediaSession, pencarian Android Auto, lokalisasi notifikasi, aksesibilitas, dan pemeriksaan kualitas codec.

## Masalah Saat Ini (bukti kode)
- Tidak ada `setQueue` pada `MediaSession` (`grep setQueue` di `android/app/src/main/java` nol hasil): daftar "Next up" di layar media Android 13+ dan Android Auto kosong.
- `BanksalMediaBrowserService.kt` belum mengimplementasikan `onSearch` — pencarian suara/ketik di Android Auto tidak tersedia.
- Label aksi notifikasi masih hardcoded bahasa Indonesia ("Sebelumnya", "Berikutnya", "Hentikan" di `service/BanksalPlaybackService.kt:564-571`) meski bahasa UI English.
- `crates/banksal-core/src/models.rs:214` mengklasifikasikan `dsd`/`dsf`/`dff` sebagai lossless, tetapi `audio.rs` hanya memiliki jalur decode FLAC/ALAC/AAC/M4A/MP3/WAV/OGG (`normalize_container_hint` di `audio.rs:1405-1414`) — file DSD berpotensi tampil "Lossless" tapi gagal diputar.
- Belum ada berbagi lagu/playlist, ekspor M3U, atau tag editor untuk musik lokal.

## Ruang Lingkup

### 1. Antrean MediaSession & Kontrol Sistem
- Panggil `mediaSession.setQueue(...)` dengan `MediaSessionCompat.QueueItem` yang mencerminkan antrean aktif (id, judul, artis, durasi), perbarui saat antrean berubah (add/remove/reorder/shuffle/repeat).
- Tambahkan dukungan aksi sistem: `ACTION_SKIP_TO_QUEUE_ITEM`, `setRepeatMode`/`setShuffleMode` bila didukung remote client.
- Pastikan metadata lengkap (cover dari URL/bitmap yang tersedia) dan state `PlaybackStateCompat` sinkron dengan FFI snapshot.

### 2. Android Auto `onSearch`
- Implementasi `MediaBrowserServiceCompat.onSearch(query, extras, result)`:
  - Telusuri pustaka yang sudah dimuat (tracks/artists/albums/playlists) dan/atau panggil `op_load_library` dengan query.
  - Kembalikan daftar item yang bisa diklik untuk memutar atau menambah ke antrean.
- Verifikasi dengan `adb` / emulator Android Auto (atau media browser CLI) untuk pencarian teks; voice search mengikuti bila intent `Search` sudah terdaftar.

### 3. Lokalisasi & Aksesibilitas
- Pindahkan seluruh string notifikasi, channel name/description, dan label action ke `Strings.kt`/resource string agar mengikuti bahasa aplikasi (Indonesia/English).
- Audit aksesibilitas: `contentDescription` untuk semua ikon tanpa label teks, target sentuh ≥ 48dp, kontras teks tema Light/Dark, urutan fokus TalkBack pada Now Playing dan Browse.
- Tambah tes/CI lint aksesibilitas bila memungkinkan (Compose semantics test untuk tombol utama).

### 4. Berbagi & Ekspor (ringan)
- Share track/playlist via `Intent.ACTION_SEND` (teks judul/artis/album; URL bila tersedia dari API) tanpa menambah dependensi besar.
- Ekspor playlist ke file M3U di penyimpanan yang dipilih pengguna (SAF) untuk digunakan di pemutar lain.
- (Opsional, tunggu diskusi) Scrobble Last.fm dan tag editor file lokal — jangan dikerjakan sebelum disepakati.

### 5. Verifikasi Codec & Klasifikasi
- Verifikasi perilaku nyata untuk `dsd`/`dsf`/`dff` dan `opus`:
  - Bila server tidak pernah menyajikan DSD, keluarkan dari daftar lossless yang dapat diputar (tampilkan status "tidak didukung" yang jelas alih-alih diam-diam gagal).
  - Bila perlu dukungan DSD, rencanakan decoder terpisah (di luar fase ini kecuali diminta).
- Pastikan `opus` benar-benar ter-decode oleh Symphonia di kontainer Ogg; tambah tes sesuai hasil.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Android Service | `android/.../service/BanksalPlaybackService.kt`, `service/BanksalMediaBrowserService.kt` |
| UI & Strings | `ui/theme/Strings.kt`, `ui/screens/BrowseScreen.kt`, `ui/screens/ProfileScreen.kt`, `ui/screens/NowPlayingSheet.kt`, `res/values/strings.xml` |
| Rust Core | `crates/banksal-core/src/models.rs`, `audio.rs` |
| FFI | `crates/banksal-mobile-ffi/src/lib.rs`, `BanksalNativeBridge.kt` |

## Rencana Pengujian
- JVM/Robolectric: `setQueue` mengikuti perubahan antrean, `onSearch` mengembalikan hasil terfilter, aksi notifikasi memakai string sesuai bahasa.
- Uji manual Android Auto/head-unit atau emulator: daftar antrean muncul, pencarian mengembalikan track, pemutaran dari hasil pencarian berhasil.
- TalkBack/Task: navigasi Now Playing, Browse, Settings tanpa elemen tanpa label.
- Rust: tes klasifikasi codec dan normalize hint (DSD/opus).

## Kriteria Selesai
- "Next up" menampilkan antrean di Android Auto dan kontrol media sistem.
- Pencarian di Android Auto berfungsi dan hasilnya dapat diputar.
- Notifikasi mengikuti bahasa aktif (ID/EN) tanpa string hardcoded.
- Audit aksesibilitas selesai dengan temuan diperbaiki.
- Klasifikasi lossless tidak lagi menjanjikan codec yang tidak dapat didecode; tes Rust/Gradle lulus.
