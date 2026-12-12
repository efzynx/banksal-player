# Roadmap Build `banksal-player` (Desktop Native & Android Mobile)

Dokumen induk pelaksanaan **Fase 7** BANKSAL v2 untuk membangun aplikasi pemutar audio lossless lintas platform menggunakan **Rust + Slint**.

| Fase | Lingkup | Target Platform | Berkas Rincian | Status |
|---|---|---|---|---|
| **Fase 0** | Inisiasi Repo Cargo, Kontrak OpenAPI & Aset Ikon | Semua OS | [docs/phases/fase-0-workspace.md](docs/phases/fase-0-workspace.md) | Selesai |
| **Fase 1** | `banksal-core`: REST API Client, Audio Engine (`symphonia`+`cpal`) & Offline Cache SQLite | Desktop & Android | [docs/phases/fase-1-core-engine.md](docs/phases/fase-1-core-engine.md) | Selesai |
| **Fase 2** | Aplikasi Desktop Native Slint (`N01` Jelajah, `N02` Turntable, `N03` Setelan, `N04` Profil) | Linux, Windows, macOS | [docs/phases/fase-2-desktop-ui.md](docs/phases/fase-2-desktop-ui.md) | Selesai |
| **Fase 3** | Aplikasi Android Mobile (`banksal-android`, `N05`–`N08` Click-Wheel, AAudio/Oboe, APK/AAB) | Android (`arm64-v8a`) | [docs/phases/fase-3-android-mobile.md](docs/phases/fase-3-android-mobile.md) | Kerangka Siap |
| **Fase 4** | CI/CD Lintas Platform, Signing & Rilis Installer / APK | GitHub Actions | [docs/phases/fase-4-packaging-ci.md](docs/phases/fase-4-packaging-ci.md) | Kerangka Siap |
