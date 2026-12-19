# Fase 13 — Persistensi Sesi & Resume Posisi

## Tujuan
Memastikan antrean, lagu aktif, posisi pemutaran, serta mode shuffle/repeat tidak hilang saat proses aplikasi dimatikan OS atau perangkat di-restart, dan menambahkan resume posisi per lagu (terutama untuk mix, DJ set, dan lagu panjang).

## Masalah Saat Ini
- `crates/banksal-core/src/cache.rs` hanya memiliki tabel `settings`, `accounts`, `cached_tracks`, `cached_lyrics`, `lyric_offsets`, `output_profiles`, `track_meta_overrides` — tidak ada penyimpanan state pemutar.
- `MainViewModel.kt` tidak memiliki jalur restore saat cold start; antrean hanya hidup di memori proses.
- Tidak ada pencatatan posisi terakhir per track (`grep` pada `cache.rs` dan `MainViewModel.kt` tidak menemukan `position`/`resume` state).
- Setelah `onTaskRemoved` (clear from Recents) playback sengaja dihentikan dan DAC dilepas; tanpa persistensi, pengguna kehilangan posisi dan harus memilih lagu dari awal.

## Ruang Lingkup

### 1. Skema SQLite Baru (di `banksal-core/src/cache.rs`)
```sql
CREATE TABLE IF NOT EXISTS playback_session (
  account_id TEXT PRIMARY KEY,
  queue_json TEXT NOT NULL,
  current_index INTEGER NOT NULL,
  position_ms INTEGER NOT NULL,
  shuffle_on INTEGER NOT NULL DEFAULT 0,
  repeat_on INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS track_progress (
  account_id TEXT NOT NULL,
  track_key TEXT NOT NULL,
  position_ms INTEGER NOT NULL,
  duration_ms INTEGER,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (account_id, track_key)
);
```
- `queue_json` adalah snapshot minimal `PlayerTrack` (id, title, artist, album, cover, durasi, codec, flag lossless/hi-res, `local::` path untuk file lokal) — jangan menyimpan URL presigned karena kedaluwarsa.
- Migrasi otomatis saat `LocalStore::open` (pola yang sama dengan tabel fase 6–12).

### 2. API Core & FFI
Tambah method `LocalStore`:
- `save_playback_session(account_id, &PlaybackSessionSnapshot)`
- `load_playback_session(account_id) -> Option<PlaybackSessionSnapshot>`
- `clear_playback_session(account_id)`
- `set_track_progress(account_id, track_key, position_ms, duration_ms)` / `get_track_progress(...)` / `clear_track_progress(...)`

Op FFI (`banksal-mobile-ffi`) dan binding JNI di `BanksalNativeBridge.kt`:
- `op_save_playback_session(json)`
- `op_load_playback_session()` → `{queue, index, position_ms, shuffle_on, repeat_on, updated_at}`
- `op_clear_playback_session()`
- `op_save_track_progress(track_key, position_ms, duration_ms)`
- `op_get_track_progress(track_key)`

### 3. Aturan Simpan
- Debounce 2 detik untuk perubahan antrean/mode + snapshot periodik setiap 5 detik saat playing.
- Simpan sinkron saat: pause, track change, seek selesai, `StopAndRelease` (swipe-from-recents), dan `onStop` Activity.
- Posisi akhir lagu (sisa ≤ 3 detik atau status `Ended`) mereset `track_progress` ke 0 agar lagu yang sudah selesai tidak di-resume di ujung.

### 4. Resume Positif & Negatif
- **Saat app dibuka lagi:** pulihkan antrean, index, posisi, shuffle/repeat dalam keadaan **paused** (tidak autoplay). Mini player dan Now Playing menampilkan posisi terakhir.
- **Resume per track:** saat track dimulai dengan `start_pos_ms = 0`, jika ada `track_progress` dengan `5_000 < pos < duration - 10_000` dan setting *Ingat posisi terakhir* aktif (default aktif), lanjutkan dari posisi tersebut. Berlaku juga untuk file lokal dan track offline (key = id track atau `local::<path>`).
- **Ilustrasi posisi:** tampilkan toast/chip kecil "Dilanjutkan dari 01:23" dan tombol reset ke awal di menu track/Now Playing.

### 5. Isolasi Akun (wajib sesuai AGENTS.md)
- `playback_session` dan `track_progress` di-key `account_id`; hanya dipulihkan bila akun aktif sama.
- Logout menghapus massal kedua tabel untuk akun tersebut; ganti akun tidak pernah memulihkan atau memutar track antrean akun sebelumnya.
- `reset_playback_for_account_change` di FFI diperluas untuk membersihkan sesi tersimpan milik akun lama.

### 6. Pembersihan Data
- `track_progress` dibatasi 500 baris terbaru per akun (prune saat insert).
- Track yang sudah tidak ada di server/vault saat restore: lewati saat diputar dan tampilkan error normal, jangan crash; validasi antrean secara malas (saat track diputar, bukan saat restore).

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core | `crates/banksal-core/src/cache.rs`, `models.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs`, `android/.../core/BanksalNativeBridge.kt` |
| Android | `android/.../ui/MainViewModel.kt`, `MainActivity.kt`, `service/BanksalPlaybackService.kt`, `ui/screens/NowPlayingSheet.kt`, `ui/screens/SettingsScreen.kt`, `ui/theme/Strings.kt` |

## Rencana Pengujian
- Rust unit test: roundtrip simpan/muat, migrasi dari DB lama, isolasi akun, pruning > 500 baris, clamping posisi.
- JVM/Android: fake bridge menguji restore tanpa autoplay, resume per track (batas 5 detik/10 detik), reset saat lagu selesai, dan pembersihan saat logout/ganti akun.
- Uji manual: putar lagu → maju ke menit 2 → matikan proses via Recents → buka lagi → posisi dan antrean tetap ada, status paused.

## Kriteria Selesai
- Antrean, index, posisi, shuffle/repeat bertahan setelah proses dibunuh OS dan setelah restart perangkat.
- Membuka track yang belum selesai melanjutkan dari posisi terakhir; track yang sudah selesai mulai dari 0.
- Logout/ganti akun menghapus state sesi akun lama dan tidak pernah memutar antrean lintas akun.
- `cargo test -p banksal-core -p banksal-mobile-ffi` dan `./gradlew -p android testDebugUnitTest compileDebugKotlin` lulus.
