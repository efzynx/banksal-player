# Fase 2 — Aplikasi Desktop Native Slint (`N01`–`N04`)

## Tujuan
Membangun antarmuka desktop native (`crates/banksal-desktop`) yang mengacu langsung pada desain FigCraft v2 `N01`–`N04`.

## Daftar Layar & Fitur
- **Login / Hubung Server (`N05`)**: Input URL server, username + kata sandi atau masuk langsung memakai token `bks_pat_*`.
- **Spatial Icon Rail (74px)**: Tombol *Jelajah*, *Koleksi*, *Offline*, *Setelan*, *Profil*, serta toggle tema cepat dan status koneksi.
- **`N01` Jelajah Pustaka + Inspector Antrean**: Grid kartu album ber-lencana resolusi (`24/96`, `16/44`) dan scope (`Global` / `Vault`), pencarian, panel antrean samping & daftar track detail album.
- **`N02` Main Player Turntable**: Vinyl half-bleed berputar halus dengan alur piringan, spindle tengah, tonearm, busur seek di tepi luar vinyl, slider volume vertikal + tombol mute di sisi kanan piringan, judul artis monumental, tab `ANTREAN` | `LIRIK` sinkron, serta transport bar bawah.
- **`N03` Setelan Player**: Pilihan perangkat output `cpal`, toggle Exclusive Bit-Perfect & Gapless, toggle rotasi piringan / reduce motion / depth aura / inspector antrean, pemilih tema (`Dark` / `Retro Sage`), serta statistik & tombol hapus cache offline.
- **`N04` Profil, Switch Akun & Riwayat**: Kartu akun aktif, daftar switch akun tersimpan + tambah akun, serta riwayat pemutaran terbaru.

## Prasyarat Sistem
- **Linux**: `pkg-config`, `alsa-lib`, `fontconfig`, `freetype2`, compiler C (`clang`/`gcc`).
- **Windows / macOS**: MSVC / Xcode Command Line Tools standar.

## Verifikasi
- `cargo check -p banksal-desktop`
- `cargo build --release -p banksal-desktop`
