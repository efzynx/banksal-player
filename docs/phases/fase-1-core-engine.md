# Fase 1 — `banksal-core`: REST API, Audio Engine & Offline Cache

## Tujuan
Membangun satu shared Rust crate (`crates/banksal-core`) yang dipakai identik oleh target Desktop maupun Android Mobile.

## Komponen Inti
1. **API Client (`src/client.rs`)**:
   - Login username + kata sandi (`POST /api/v1/session`) sekaligus penerbitan token `bks_pat_` (`POST /api/v1/me/tokens`).
   - Masuk langsung dengan Bearer token `bks_pat_*`.
   - Katalog Hybrid `scope=all|global|personal`: `/api/v1/library/albums`, `/artists`, `/tracks`, `/albums/{artist}/{album}`, `/stream`, `/lyrics`, `/covers/{hash}`.
   - Personal: `/api/v1/playlists`, `/favorites`, `/history`, `/me/vault/quota`.
2. **Audio Engine Lossless (`src/audio.rs`)**:
   - Decoder `symphonia` (`FLAC`, `ALAC`, `MP3`, `AAC`, `WAV`, `Opus`).
   - Output low-level `cpal` (`ALSA`/`PipeWire` Linux, `WASAPI` Windows, `CoreAudio` macOS, `AAudio` Android).
   - Mendukung pemutaran file lokal offline maupun *progressive buffered HTTP stream* untuk presigned URL R2, pilihan perangkat output, mode bit-perfect, seek akurat, serta kontrol volume & mute.
3. **Cache Offline & Akun SQLite (`src/cache.rs`)**:
   - SQLite `rusqlite` (`bundled`) menyimpan daftar akun tersimpan (switch akun tanpa simpan password mentah), setelan audio/animasi/tema, indeks lagu offline, dan cache sampul.

## Verifikasi
- `cargo test -p banksal-core`
