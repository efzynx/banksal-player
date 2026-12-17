# Fase 10 — Audiophile DSP Pro, Gapless Lintas Sample Rate & ReplayGain Asli (`v0.7.0`)

## Tujuan
Menyempurnakan mesin DSP `banksal-core` agar setara DAP audiophile modern: mendukung transisi pre-buffered lintas sample rate, normalisasi loudness berbasis tag ReplayGain asli, serta Parametric EQ (PEQ) dengan import profil AutoEQ untuk IEM/headphone.

## Ruang Lingkup Fitur

### 1. Pre-Buffer Gapless Lintas Sample Rate & Channel
- Di `crates/banksal-core/src/audio.rs`, dekoder `preloaded_next` tetap digunakan walau `src_rate` atau `src_channels` track berikutnya berbeda (mis. `44.1 kHz` → `96 kHz` pada album kompilasi atau playlist campuran).
- Saat EOF, mesin audio langsung melakukan re-lock clock UAC2 / re-open sink dari dekoder yang sudah selesai diunduh & di-probe, memangkas jeda transisi secara signifikan tanpa unduhan HTTP ulang.
- Opsional: **Crossfade (1–10 detik)** khusus saat mode *Shared Audio* aktif.

### 2. ReplayGain Asli dari Metadata File
- Membaca tag metadata standar (`REPLAYGAIN_TRACK_GAIN`, `REPLAYGAIN_ALBUM_GAIN`, `REPLAYGAIN_TRACK_PEAK`, `R128_TRACK_GAIN`) melalui `symphonia` untuk file lokal maupun stream server.
- Pelindung anti-clipping berbasis peak tag dan opsi tegas **Bypass ReplayGain saat Bit-Perfect 1:1** agar jalur bit-exact tetap murni ketika dikehendaki.

### 3. Parametric EQ (PEQ), Import AutoEQ, Crossfeed & Balance L/R
- Memperluas `crates/banksal-core/src/eq.rs` mendukung filter **Parametric EQ** (*Peaking, Low Shelf, High Shelf* dengan frekuensi & `Q` bebas hingga 10–12 filter).
- Fitur **Import Profil AutoEQ (`.txt`)** di `EqualizerScreen.kt` (kompatibel format hasil export *Squiglink / AutoEQ* untuk IEM/headphone populer).
- Tambahan kontrol **Balance L/R (`±6 dB`)** dan **Headphone Crossfeed** ringan (tetap 100% *auto-bypassed* setiap kali Exclusive Bit-Perfect 1:1 aktif).

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Audio & DSP | `crates/banksal-core/src/audio.rs`, `crates/banksal-core/src/eq.rs`, `crates/banksal-core/src/local_music.rs`, `crates/banksal-core/src/models.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android UI | `android/.../ui/screens/EqualizerScreen.kt`, `SettingsScreen.kt`, `ui/MainViewModel.kt` |

## Kriteria Selesai
- Antrean lagu campuran `44.1 kHz` & `96 kHz` berpindah cepat memakai dekoder pre-buffered tanpa unduh ulang.
- ReplayGain menggunakan nilai dB nyata dari metadata lagu dengan pelindung anti-clipping.
- File PEQ AutoEQ `.txt` dapat diimpor di Android, di-bypass otomatis saat Bit-Perfect aktif, dan teruji melalui unit test Rust.
