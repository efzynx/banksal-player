# Fase 7 — Mobile Audiophile Engine: Gapless, Sleep Timer, EQ & UAC2 Hardware Volume (`v0.4.0`)

## Tujuan
Meningkatkan mesin audio `banksal-core` dan kontrol audiophile di Android ke kelas pemutar Hi-Res flagship: transisi **True Gapless 0 ms**, **Sleep Timer**, **Equalizer 10-Band / Parametric** yang otomatis bypass saat Bit-Perfect, serta **Hardware Volume Control** langsung pada chip USB DAC (UAC2 Feature Unit).

## Ruang Lingkup Fitur

### 1. True Gapless Pre-Buffering
- Ketika pemutaran lagu aktif memasuki **15 detik terakhir** (dan lagu berikutnya ada di antrean), `banksal-core` mulai melakukan prefetch & decode awal (*pre-buffer*) track berikutnya di thread latar.
- Jika sample rate & channel sama dengan track saat ini, PCM lagu berikutnya langsung disambung ke ring buffer output tanpa menutup/membuka ulang stream AAudio maupun USB DAC (**transisi 0 ms tanpa klik/jeda**).
- Jika sample rate berubah (mis. `44.1 kHz` → `96 kHz` saat Bit-Perfect aktif), rekonfigurasi sample rate DAC dilakukan tepat pada batas frame terakhir.

### 2. Sleep Timer (Pengatur Waktu Tidur)
- Preset cepat: **15 mnt**, **30 mnt**, **45 mnt**, **60 mnt**, **Akhir Lagu Ini**, atau **Custom**.
- Hitung mundur tampil halus di *Now Playing* (chip kecil di header/utilitas) dengan opsi **fade-out 5 detik** sebelum jeda otomatis dan pelepasan eksklusif USB DAC.

### 3. Equalizer 10-Band / Parametric EQ (Auto-Bypass Bit-Perfect)
- Implementasi DSP Biquad IIR 10-band (`31Hz`, `62Hz`, `125Hz`, `250Hz`, `500Hz`, `1kHz`, `2kHz`, `4kHz`, `8kHz`, `16kHz`) + **Preamp Gain** di `banksal-core/src/audio.rs` (ringan, float32/64, tanpa dependensi berat).
- Preset bawaan (*Flat*, *Harman Target*, *Warm Vocal*, *Bass Boost*, *Acoustic*, *Custom*) yang tersimpan di `AppSettings`.
- **Aturan Emas Bit-Perfect:** Saat mode **Exclusive Bit-Perfect** aktif, EQ otomatis di-bypass penuh dan UI menampilkan badge **"EQ Bypassed (Bit-Perfect 1:1)"** agar jalur sinyal tetap murni.

### 4. Kontrol Volume Hardware USB DAC (UAC2 Feature Unit)
- Memperluas parser deskriptor `uac_descriptors.rs` di `banksal-core` untuk mendeteksi **UAC2 Feature Unit (`bDescriptorSubtype = 0x06`)** beserta kemampuan `VOLUME` dan `MUTE`.
- Bila USB DAC mendukung kontrol volume hardware, slider volume di aplikasi mengirim USB Control Transfer (`SET_CUR` / `GET_RANGE` pada `FU_VOLUME_CONTROL`) langsung ke chip DAC — mengatur keras-lembut suara **tanpa menurunkan bit depth PCM** (tetap bit-exact 24-bit/32-bit!).
- Fallback otomatis ke mode software volume in-app jika DAC tidak mengekspos Feature Unit volume.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Audio & DSP | `crates/banksal-core/src/audio.rs`, `crates/banksal-core/src/eq.rs` (baru), `crates/banksal-core/src/uac_descriptors.rs`, `crates/banksal-core/src/android_usb_dac.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android UI | `android/.../ui/screens/EqualizerScreen.kt` (baru), `NowPlayingSheet.kt`, `SettingsScreen.kt` |

## Kriteria Selesai
- Transisi antar-lagu pada album live/konsep dengan sample rate identik berjalan mulus tanpa jeda.
- Sleep timer menghentikan pemutaran tepat waktu & melepas USB DAC dengan aman.
- EQ 10-band berfungsi responsif di Shared mode dan 100% bypassed saat Exclusive Bit-Perfect aktif.
- Unit test DSP biquad, UAC2 Feature Unit parser, dan pre-buffer lulus di `cargo test -p banksal-core`.
