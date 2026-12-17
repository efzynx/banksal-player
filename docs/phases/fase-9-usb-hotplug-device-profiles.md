# Fase 9 — USB DAC Hotplug Otomatis & Profil Per-Perangkat (`v0.6.0`)

## Tujuan
Menghilangkan langkah manual saat mencolok atau mencabut USB DAC (seperti dongle UAC2 tanpa knob volume fisik) serta memastikan setiap perangkat output (USB DAC, Bluetooth TWS, Speaker HP) langsung memakai setelan audio & batas volume yang aman secara otomatis.

## Ruang Lingkup Fitur

### 1. Deteksi Hotplug USB DAC Real-Time
- Mendaftarkan `BroadcastReceiver` & `intent-filter` untuk `UsbManager.ACTION_USB_DEVICE_ATTACHED` dan `UsbManager.ACTION_USB_DEVICE_DETACHED` di `AndroidManifest.xml`, `BanksalPlaybackService.kt`, dan `MainActivity.kt`.
- **Saat USB DAC Dicolok:**
  - Otomatis mendeteksi kelas USB Audio (`UAC1`/`UAC2`), meminta izin USB bila belum diberikan, memperbarui daftar DAC, dan melakukan *live switch* pemutaran ke **USB Direct Bit-Perfect** tanpa harus tekan Pindai di Setelan.
- **Saat USB DAC Dicabut:**
  - Otomatis menjeda pemutaran secara aman (*pause on unplug*) dan melepaskan state `USB Direct` agar suara tidak mendadak keluar keras melalui speaker internal HP.

### 2. Profil Otomatis Per-Output (`output_profiles`)
- Tabel SQLite baru di `banksal-core/src/cache.rs` untuk menyimpan preferensi berdasarkan identitas perangkat output (`hw_id` / VID:PID+nama atau tipe Bluetooth/Speaker):
  - Mode Bit-Perfect on/off & Mode Volume (*Auto / Software 32-bit / Hardware DAC*).
  - Level volume aman awal (mis. JadeAudio JA11 → `35%–45%`, mencegah kaget `100%`).
  - Preset Equalizer terkait per output (mis. TWS Bluetooth → *Harman Target*; USB DAC → *Bypassed 1:1*).
- Ringkasan profil aktif tampil ringkas di halaman `Setelan → Audio & DAC`.

## Target Berkas Utama
| Komponen | Berkas |
| :--- | :--- |
| Rust Core & Cache | `crates/banksal-core/src/cache.rs`, `crates/banksal-core/src/models.rs`, `crates/banksal-core/src/audio.rs` |
| Mobile FFI | `crates/banksal-mobile-ffi/src/lib.rs` |
| Android Service & UI | `android/.../AndroidManifest.xml`, `service/BanksalPlaybackService.kt`, `MainActivity.kt`, `ui/MainViewModel.kt`, `ui/screens/SettingsScreen.kt` |

## Kriteria Selesai
- Mencolok USB DAC saat lagu sedang diputar otomatis memicu izin USB dan berpindah ke mode USB Direct Bit-Perfect.
- Mencabut kabel USB DAC saat lagu berjalan langsung menjeda lagu dan mereset status output dengan aman.
- Perpindahan antar perangkat output menerapkan profil volume & EQ tersimpan tanpa menimpa pengaturan perangkat lain.
- Unit test SQLite profil output lulus di `cargo test -p banksal-core` dan kompilasi Android Gradle bersih.
