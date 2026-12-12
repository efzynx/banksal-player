# BANKSAL Player (Native Rust + Slint)

Klien pemutar audio Hi-Res Lossless resmi untuk server [BANKSAL v2](https://github.com/efzynx/BANKSAL), dibangun penuh dengan Rust (`symphonia` + `cpal` + `rusqlite`) dan UI deklaratif **Slint** bergaya *Tactile Retro-Modern Hi-Fi* (`N01`–`N08`).

## Struktur Workspace

- [`crates/banksal-core`](crates/banksal-core) — Pustaka inti lintas platform: klien REST OpenAPI (`/api/v1/*`), mesin pemutar lossless `symphonia` + `cpal`, serta cache offline FLAC + multi-akun SQLite.
- [`crates/banksal-desktop`](crates/banksal-desktop) — Aplikasi Desktop Native (`Linux`, `Windows`, `macOS`) dengan tata letak *Spatial Rail*, *Turntable Main Player* (`W02`/`N02`), *Setelan Audio & Tema* (`N03`), dan *Profil & Switch Akun* (`N04`).
- [`crates/banksal-android`](crates/banksal-android) — Target Android Mobile (`arm64-v8a` / `armeabi-v7a`) memakai `android-activity` + `cpal` AAudio + UI Mobile *Click-Wheel* (`N05`–`N08`).
- [`docs/phases/`](docs/phases) — Panduan dan checklist per fase build Desktop & Android Mobile.

## Pengembangan Lokal (Desktop Linux)

```bash
cargo test
cargo run -p banksal-desktop
```

Lihat [ROADMAP.md](ROADMAP.md) untuk daftar lengkap fase build Desktop dan Android Mobile.
