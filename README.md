<div align="center">

<img src="packaging/linux/banksal-player.png" alt="Ikon BANKSAL Player" width="88" />

# BANKSAL Player

Pemutar musik lossless & Hi-Res native untuk server [BANKSAL](https://github.com/efzynx/BANKSAL).  
Satu mesin audio Rust (`banksal-core`), dua antarmuka native: **GPUI** untuk desktop (Linux & Windows) dan **Kotlin Jetpack Compose** untuk Android (`arm64-v8a`).

[Tampilan](#preview-aplikasi) · [Desktop vs Android](#desktop-vs-android) · [Arsitektur](#cara-kerjanya) · [Build](#menjalankan--build) · [Kontribusi](#branch--kontribusi)

</div>

---

<!--
  Slot Gambar (Preview)
  Taruh file screenshot di folder docs/media/, lalu hapus tanda komentar HTML di bawah.
-->

## Preview aplikasi

> **Gambar 1 — Desktop Turntable Player & Lirik**  
> Simpan screenshot ke `docs/media/01-desktop-turntable.png`, lalu aktifkan tag `<img>`:
> <!-- <img src="docs/media/01-desktop-turntable.png" alt="Desktop Turntable Player" width="100%" /> -->

> **Gambar 2 — Desktop Plans / Vault Storage**  
> Simpan screenshot ke `docs/media/02-desktop-vault-plans.png`, lalu aktifkan tag `<img>`:
> <!-- <img src="docs/media/02-desktop-vault-plans.png" alt="Desktop Vault dan Plans" width="100%" /> -->

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>Gambar 3 — Android Now Playing & Lirik</strong><br/>
      Letakkan di <code>docs/media/03-android-now-playing.png</code>.<br/>
      <sub>Menampilkan pemutar utama, efek glow lirik, dan gestur geser.</sub>
      <!-- <img src="docs/media/03-android-now-playing.png" alt="Android Now Playing" width="100%" /> -->
    </td>
    <td width="50%" valign="top">
      <strong>Gambar 4 — Android Home / Vault / Pipeline</strong><br/>
      Letakkan di <code>docs/media/04-android-overview.png</code>.<br/>
      <sub>Menampilkan beranda, status USB DAC, atau halaman Vault mobile.</sub>
      <!-- <img src="docs/media/04-android-overview.png" alt="Android Home dan Vault" width="100%" /> -->
    </td>
  </tr>
</table>

---

## Cara kerjanya

Semua logika berat berada di `crates/banksal-core` agar perilaku desktop dan Android tetap seragam. Audio didekode langsung di perangkat (FLAC, ALAC, AAC/M4A, MP3, WAV, OGG lewat `symphonia`), lalu dikirim ke output OS (`cpal` / AAudio) atau jalur eksklusif USB-OTG UAC1/UAC2.

```mermaid
flowchart TB
    Server["Server BANKSAL (/api/v1/*)"] <--> Core["banksal-core (Rust)<br/>REST client · Audio engine · USB UAC1/UAC2 · DSP · SQLite"]
    Core --> Desktop["banksal-desktop<br/>GPUI 0.3 (Linux & Windows)"]
    Core --> FFI["banksal-mobile-ffi<br/>JNI (libbanksal_mobile_ffi.so)"]
    FFI --> Android["android/<br/>Kotlin + Jetpack Compose (arm64-v8a)"]
```

Kalau mode eksklusif bit-perfect diaktifkan ke USB DAC, semua pemrosesan DSP otomatis dilewati (bypass). Volume perangkat keras mengikuti deskriptor UAC2 Feature Unit bila DAC mendukungnya. Saat aplikasi ditutup dari Recents atau kehilangan audio focus di Android, DAC langsung dilepas dan di-reset supaya audio sistem kembali normal tanpa cabut-pasang dongle.

### Detail yang biasanya dicari

- **Klasifikasi Hi-Res ketat:** hanya format lossless asli dengan kedalaman di atas 16-bit atau sample rate di atas 48 kHz yang dilabeli Hi-Res. File lossy seperti AAC/MP4/MP3 tidak pernah dihitung Hi-Res.
- **Audio DSP (mode non-bit-perfect):** 10-band GEQ, Parametric EQ + impor profil AutoEQ `.txt`, ReplayGain (track/album + anti-clip), headphone crossfeed, dan balance L/R.
- **Vault Pribadi & multi-akun:** unggah berkas chunked dengan jeda/lanjut/batal per file maupun massal, pembersihan otomatis untuk item yang sudah selesai, serta isolasi penuh saat ganti akun atau logout.
- **Lirik sinkron:** mendukung timing per kata, slider intensitas cahaya `0–150%`, pilihan gaya glow (`per kata` / `per huruf`), dan animasi angkat (`mati` / `per kata` / `per huruf`). Teks dengan aksara sambung (Arab, Indic, Thai, dan sejenisnya) otomatis kembali ke mode kata agar bentuk huruf tidak rusak.
- **Cache streaming & offline:** prefetch dan batas ukuran LRU disk cache bisa diatur. Di Android, unduhan offline diekspor ke `Music/banksal/` lewat MediaStore dan folder tersebut dilewati secara default oleh pemindai musik lokal agar tidak dobel.

## Desktop vs Android

| Bagian | Desktop (`banksal-desktop`) | Android (`android/`) |
| --- | --- | --- |
| Tampilan | GPUI 0.3, turntable dengan skala `70–200%`, rail samping | Kotlin + Jetpack Compose, dock 4 tab, lanskap 2 kolom |
| Output audio | `cpal` / ALSA direct | AAudio + USB-OTG UAC1/UAC2 + hotplug profil per DAC |
| Integrasi sistem | System tray, tombol media OS, single-instance | MediaSession, Home Screen Widget, Quick Tile, Android Auto |
| Offline | Cache SQLite + stream cache LRU | MediaStore `Music/banksal/`, Auto-Sync (opsional Wi-Fi saja) |
| Tema & bahasa | Dark/Light/System, ID & EN | Dark/Light/System, skema warna, ambient glow, ID & EN |

## Struktur workspace

- [`crates/banksal-core`](crates/banksal-core) — klien REST `/api/v1/*`, decoder & output audio, deskriptor USB UAC1/UAC2, DSP, pencari lirik, scanner lokal, dan database SQLite.
- [`crates/banksal-desktop`](crates/banksal-desktop) — aplikasi desktop Linux & Windows berbasis GPUI 0.3.
- [`crates/banksal-mobile-ffi`](crates/banksal-mobile-ffi) — bridge JNI yang menghubungkan `banksal-core` ke Android.
- [`android/`](android) — aplikasi Android native (`arm64-v8a`).

## Menjalankan & build

### Desktop & Core

```bash
cargo test -p banksal-core -p banksal-mobile-ffi
cargo check -p banksal-desktop
cargo run -p banksal-desktop
```

### Android (`arm64-v8a` APK)

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked

ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/27.0.12077973 \
  cargo ndk -P 26 -t arm64-v8a -o android/app/src/main/jniLibs build --release -p banksal-mobile-ffi

./gradlew -p android testDebugUnitTest compileDebugKotlin
./gradlew -p android assembleRelease
```

APK rilis tersimpan di `android/app/build/outputs/apk/release/app-release.apk`.  
Untuk penandatanganan rilis, isi variabel env `BANKSAL_KEYSTORE_PATH`, `BANKSAL_KEYSTORE_PASSWORD`, `BANKSAL_KEY_ALIAS`, dan `BANKSAL_KEY_PASSWORD`. Jangan pernah menyimpan file keystore atau token di Git.

## Branch & kontribusi

Pengembangan rutin dan pull request diarahkan ke branch **`beta`**. Branch **`main`** khusus untuk rilis stabil setelah build beta diuji.

Aturan arsitektur, isolasi akun, sinkronisasi JNI, serta standar pesan commit ada di [`AGENTS.md`](AGENTS.md).

## Lisensi

GPL-3.0-or-later.
