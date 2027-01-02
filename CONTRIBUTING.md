# Contributing to BANKSAL Player

BANKSAL Player is in beta. Development happens on the `beta` branch;
`main` is the stable release branch and only receives promotions from
`beta` after maintainer verification.

## Before You Start

- Read [`AGENTS.md`](AGENTS.md). It is the authoritative reference for
  architecture, key invariants (audio/USB DAC behavior, account isolation,
  lossless/Hi-Res classification, offline storage, Vault management,
  localization), and verification commands.
- Documentation, code comments, branch names, commit messages, and pull
  request text are written in English, in a neutral engineering tone.

## Branch and Pull Request Workflow

1. Base all work on the latest `origin/beta`:

   ```bash
   git fetch origin beta && git checkout beta && git pull --ff-only origin beta
   ```

2. Create a focused branch with a short, natural lowercase hyphenated name
   describing the change, for example `fix-cover-audio` or
   `update-stream-cache`. Do not use template prefixes with slashes such
   as `feat/`, `fix/`, `chore/`, or `docs/`.
3. Keep each change scoped to one concern; do not mix unrelated refactors.
4. Run the verification commands below before pushing.
5. Open the pull request against **`beta`**, not `main`.

## Commit Messages

Write short, technical, natural English messages describing what changed,
for example `Clear upload queue on account switch`. Do not use template
prefixes such as `feat:`, `fix:`, `improve:`, `chore:`, or `docs:`.

## Verification

```bash
# Rust core and mobile FFI tests
cargo test -p banksal-core -p banksal-mobile-ffi

# Desktop crate compile check
cargo check -p banksal-desktop

# Android Kotlin compilation and JVM unit tests
cd android && ./gradlew testDebugUnitTest compileDebugKotlin
```

Building the Android app additionally requires JDK 17, Android SDK
platform 35, Android NDK 27, and `cargo-ndk`; see the build section of
[`README.md`](README.md#building--running).

Changes to audio output, USB DAC handling, or Rust/JNI signatures
(`crates/banksal-mobile-ffi`) must keep
`android/app/src/main/java/id/banksal/player/core/BanksalNativeBridge.kt`
in exact sync and be tested on a physical `arm64-v8a` Android device
before they ship.

## Rules That Apply to Every Change

- **APK-only Android distribution.** Do not add `bundleRelease`/AAB builds
  to CI or the beta preview workflow.
- **Version bumps are maintainer-only.** Do not change version fields in
  `Cargo.toml`, `android/app/build.gradle.kts`, or the beta preview
  workflow defaults unless a maintainer explicitly requests it.
- **No secrets or signing artifacts in Git.** Never commit keystores
  (`.jks`, `.keystore`), base64 keystore dumps, API tokens, or
  credentials. Release signing is handled through GitHub Actions secrets.
- **Keep user-visible text bilingual.** New or changed UI labels must be
  added in both English and Indonesian.
- **Keep documentation accurate.** If a change alters behavior described
  in `README.md`, `AGENTS.md`, or `CHANGELOG.md`, update the documentation
  in the same pull request. Internal development notes (`ROADMAP.md`,
  `docs/phases/`) are intentionally excluded from version control.

## Reporting Bugs and Security Issues

Open a GitHub issue for bugs, including your platform, app build, server
type (hosted or self-hosted), and steps to reproduce. For security
vulnerabilities, follow [`SECURITY.md`](SECURITY.md) instead of filing a
public issue with sensitive details.
