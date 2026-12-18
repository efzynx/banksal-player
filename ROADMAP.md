# Roadmap Build `banksal-player` (Desktop Native & Android Mobile)

Dokumen induk pelaksanaan roadmap **BANKSAL v2 (`banksal-player`)** untuk membangun dan mengembangkan aplikasi pemutar audio lossless lintas platform menggunakan **Rust Core (`banksal-core`)**, **Slint (Desktop)**, dan **Kotlin Jetpack Compose (Android Native)**.

| Fase | Lingkup | Target Platform | Berkas Rincian | Status |
|---|---|---|---|---|
| **Fase 0** | Inisiasi Repo Cargo, Kontrak OpenAPI & Aset Ikon | Semua OS | [docs/phases/fase-0-workspace.md](docs/phases/fase-0-workspace.md) | Selesai |
| **Fase 1** | `banksal-core`: REST API Client, Audio Engine (`symphonia`+`cpal`+USB-OTG UAC1/UAC2) & Offline Cache SQLite | Desktop & Android | [docs/phases/fase-1-core-engine.md](docs/phases/fase-1-core-engine.md) | Selesai |
| **Fase 2** | Aplikasi Desktop Native Slint (`N01` Jelajah, `N02` Turntable, `N03` Setelan, `N04` Profil) | Linux, Windows | [docs/phases/fase-2-desktop-ui.md](docs/phases/fase-2-desktop-ui.md) | Selesai |
| **Fase 3** | Aplikasi Android Mobile Native (`banksal-mobile-ffi` + `android/` Kotlin Jetpack Compose, Click-Wheel, USB-OTG Bit-Perfect, MediaSession, SAF Local Music) | Android (`arm64-v8a`) | [docs/phases/fase-3-android-mobile.md](docs/phases/fase-3-android-mobile.md) | Selesai (`v0.2.1`) |
| **Fase 4** | CI/CD Lintas Platform, Release Keystore Permanen & Rilis Installer / APK | GitHub Actions | [docs/phases/fase-4-packaging-ci.md](docs/phases/fase-4-packaging-ci.md) | Selesai |
| **Fase 5** | Mobile Koleksi (Favorit & Playlist), Progres Offline Nyata (`%`/MB), Batch Unduh Album & Anti-Duplikasi `Music/banksal/` | Android (`v0.2.2`) | [docs/phases/fase-5-mobile-koleksi-offline-pro.md](docs/phases/fase-5-mobile-koleksi-offline-pro.md) | Selesai (`v0.2.2`) |
| **Fase 6** | Mobile Profil, Statistik Mendengar Nyata, Multi-Akun & Upload Personal Vault dari HP | Android (`v0.3.0`) | [docs/phases/fase-6-mobile-profil-vault-upload.md](docs/phases/fase-6-mobile-profil-vault-upload.md) | Selesai (`v0.3.0`) |
| **Fase 7** | Mobile Audiophile Engine: True Gapless Pre-Buffering, Sleep Timer, 10-Band EQ (Auto-Bypass Bit-Perfect) & UAC2 Hardware Volume | Android & Core (`v0.4.0`) | [docs/phases/fase-7-mobile-audiophile-engine.md](docs/phases/fase-7-mobile-audiophile-engine.md) | Selesai (`v0.4.0`) |
| **Fase 8** | Mobile UX Polish: Editor Antrean Interaktif, Lirik Timing Offset (`±0.2s`) & Android Home Screen Widget | Android (`v0.5.0`) | [docs/phases/fase-8-mobile-ux-polish-widget.md](docs/phases/fase-8-mobile-ux-polish-widget.md) | Selesai (`v0.5.0`) |
| **Fase 9** | USB DAC Hotplug Otomatis (`ATTACHED`/`DETACHED`) & Profil Otomatis Per-Perangkat Output | Android & Core (`v0.6.0`) | [docs/phases/fase-9-usb-hotplug-device-profiles.md](docs/phases/fase-9-usb-hotplug-device-profiles.md) | Selesai (`v0.6.0`) |
| **Fase 10** | Audiophile DSP Pro: Gapless Lintas Sample Rate, ReplayGain Asli, Parametric EQ + Import AutoEQ, Crossfeed & Balance L/R | Android & Core (`v0.7.0`) | [docs/phases/fase-10-audiophile-dsp-peq-replaygain.md](docs/phases/fase-10-audiophile-dsp-peq-replaygain.md) | Selesai (`v0.7.0`) |
| **Fase 11** | Mobile Ergonomics: Gestur Now Playing (Swipe/Double-Tap), Sorting & Filter Hi-Res Pustaka serta Mode Lanskap 2-Kolom | Android (`v0.8.0`) | [docs/phases/fase-11-gestures-sorting-landscape.md](docs/phases/fase-11-gestures-sorting-landscape.md) | Selesai (`v0.8.0`) |
| **Fase 12** | Smart Offline Sync (Wi-Fi Only), Vault Manager Pro dari HP, Quick Settings Tile & Android Auto | Android & Core (`v0.8.0`) | [docs/phases/fase-12-smart-sync-vault-auto.md](docs/phases/fase-12-smart-sync-vault-auto.md) | Selesai (`v0.8.0`) |
