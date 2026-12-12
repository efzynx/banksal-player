# Fase 0 — Inisiasi Workspace Cargo & Kontrak Server

## Tujuan
Menyiapkan fondasi monorepo Rust terpisah (`https://github.com/efzynx/banksal-player.git`) agar siklus rilis installer desktop dan APK Android tidak membebani repositori server Go `BANKSAL`.

## Deliverables
- `Cargo.toml` workspace resolver v2 (`crates/banksal-core`, `crates/banksal-desktop`, plus kerangka `crates/banksal-android`).
- Sinkronisasi model data & endpoint dari `BANKSAL/docs/openapi.yaml` (autentikasi cookie sesi + CSRF maupun `Bearer bks_pat_*`).
- Konversi palet tema ganda **Hi-Fi Dark** & **Retro Sage Light** serta ikon vektor SVG dari `BANKSAL/design/v2_native.py`.

## Verifikasi
- `cargo metadata --format-version 1 > /dev/null`
