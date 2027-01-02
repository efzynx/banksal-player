use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64_STD;
use base64::Engine as _;
use futures_util::StreamExt;
use reqwest::header::{ETAG, IF_NONE_MATCH, USER_AGENT};
use reqwest::redirect::Policy as RedirectPolicy;
use reqwest::{Client, StatusCode};
use ring::digest::{Context as DigestContext, SHA256};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::cache::LocalStore;

pub const GITHUB_REPO: &str = "efzynx/banksal-player";
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/efzynx/banksal-player/releases?per_page=100";
pub const UPDATE_CACHE_TTL_SECS: i64 = 6 * 60 * 60;
pub const MANUAL_CHECK_MIN_INTERVAL_SECS: i64 = 15;
pub const MAX_CHECKSUM_BYTES: u64 = 1024 * 1024;
pub const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;
pub const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;
pub const CHECKSUMS_FILENAME: &str = "SHA256SUMS.txt";
pub const CHECKSUMS_SIG_FILENAME: &str = "SHA256SUMS.txt.minisig";

/// Minisign public key embedded for release verification (key ID 238DCB981EE7D730).
/// Empty key fails closed.
pub const RELEASE_MINISIGN_PUBLIC_KEY: &str =
    "RWQw1+cemMuNI1WtLXNfg8On8odE2tiu9cKEZvFGpcibuJ5CdGMLXRYp";

const ALLOWED_DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

const ALLOWED_PRERELEASE_PREFIXES: &[&str] = &["alpha", "beta", "rc", "preview"];

#[derive(Debug, Error)]
pub enum UpdaterError {
    #[error("Release signing public key is not configured in this build")]
    SigningKeyNotConfigured,
    #[error("Invalid release URL: {0}")]
    InvalidUrl(String),
    #[error("Invalid checksum manifest: {0}")]
    InvalidChecksums(String),
    #[error("Signature verification failed: {0}")]
    InvalidSignature(String),
    #[error("SHA-256 verification failed for {filename}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        filename: String,
        expected: String,
        actual: String,
    },
    #[error("Download exceeded size limit ({0} bytes)")]
    FileTooLarge(u64),
    #[error("Download cancelled")]
    Cancelled,
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Store error: {0}")]
    Store(String),
    #[error("Unexpected HTTP status {0}")]
    HttpStatus(StatusCode),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn parse(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("beta") {
            Self::Beta
        } else {
            Self::Stable
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }

    pub fn cache_key(self) -> &'static str {
        match self {
            Self::Stable => "update_cache_stable",
            Self::Beta => "update_cache_beta",
        }
    }

    pub fn etag_key(self) -> &'static str {
        match self {
            Self::Stable => "update_etag_stable",
            Self::Beta => "update_etag_beta",
        }
    }

    pub fn last_attempt_key(self) -> &'static str {
        match self {
            Self::Stable => "update_last_attempt_stable",
            Self::Beta => "update_last_attempt_beta",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformTarget {
    AndroidArm64Apk,
    LinuxAppImage,
    LinuxTarGz,
    LinuxDeb,
    LinuxRpm,
    WindowsExe,
    WindowsZip,
}

impl PlatformTarget {
    pub fn asset_filename(self, version: &str) -> String {
        match self {
            Self::AndroidArm64Apk => format!("banksal-player-{version}-android-arm64-v8a.apk"),
            Self::LinuxAppImage => format!("banksal-player-{version}-linux-x86_64.AppImage"),
            Self::LinuxTarGz => format!("banksal-player-{version}-linux-x86_64.tar.gz"),
            Self::LinuxDeb => format!("banksal-player-{version}-linux-amd64.deb"),
            Self::LinuxRpm => format!("banksal-player-{version}-linux-x86_64.rpm"),
            Self::WindowsExe => format!("banksal-player-{version}-windows-x86_64.exe"),
            Self::WindowsZip => format!("banksal-player-{version}-windows-x86_64.zip"),
        }
    }

    pub fn can_self_replace(self) -> bool {
        matches!(
            self,
            Self::LinuxAppImage | Self::LinuxTarGz | Self::WindowsExe | Self::WindowsZip
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreIdent {
    Numeric(u64),
    AlphaNum(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Vec<PreIdent>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
        let without_build = s.split('+').next()?;
        let (core, pre_opt) = match without_build.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (without_build, None),
        };
        let mut core_parts = core.split('.');
        let major = parse_numeric_segment(core_parts.next()?)?;
        let minor = parse_numeric_segment(core_parts.next()?)?;
        let patch = parse_numeric_segment(core_parts.next()?)?;
        if core_parts.next().is_some() {
            return None;
        }
        let mut prerelease = Vec::new();
        if let Some(pre) = pre_opt {
            if pre.is_empty() {
                return None;
            }
            for part in pre.split('.') {
                if part.is_empty()
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                {
                    return None;
                }
                if part.bytes().all(|b| b.is_ascii_digit()) {
                    prerelease.push(PreIdent::Numeric(parse_numeric_segment(part)?));
                } else {
                    prerelease.push(PreIdent::AlphaNum(part.to_string()));
                }
            }
        }
        Some(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.prerelease.is_empty()
    }

    pub fn core_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }

    pub fn version_string(&self) -> String {
        if self.prerelease.is_empty() {
            self.core_string()
        } else {
            let pre = self
                .prerelease
                .iter()
                .map(|p| match p {
                    PreIdent::Numeric(n) => n.to_string(),
                    PreIdent::AlphaNum(s) => s.clone(),
                })
                .collect::<Vec<_>>()
                .join(".");
            format!("{}-{pre}", self.core_string())
        }
    }
}

fn parse_numeric_segment(seg: &str) -> Option<u64> {
    if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if seg.len() > 1 && seg.starts_with('0') {
        return None;
    }
    seg.parse::<u64>().ok()
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.prerelease.is_empty(), other.prerelease.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.prerelease.iter().zip(other.prerelease.iter()) {
                        let ord = match (a, b) {
                            (PreIdent::Numeric(x), PreIdent::Numeric(y)) => x.cmp(y),
                            (PreIdent::Numeric(_), PreIdent::AlphaNum(_)) => Ordering::Less,
                            (PreIdent::AlphaNum(_), PreIdent::Numeric(_)) => Ordering::Greater,
                            (PreIdent::AlphaNum(x), PreIdent::AlphaNum(y)) => x.cmp(y),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    self.prerelease.len().cmp(&other.prerelease.len())
                }
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn parse_stable_tag(tag: &str) -> Option<SemVer> {
    let trimmed = tag.trim();
    if !trimmed.starts_with('v') || trimmed.contains('+') {
        return None;
    }
    let parsed = SemVer::parse(trimmed)?;
    if parsed.is_prerelease() {
        return None;
    }
    Some(parsed)
}

pub fn parse_beta_tag(tag: &str) -> Option<SemVer> {
    let trimmed = tag.trim();
    if !trimmed.starts_with('v') || trimmed.contains('+') {
        return None;
    }
    let parsed = SemVer::parse(trimmed)?;
    let first = parsed.prerelease.first()?;
    let label = match first {
        PreIdent::AlphaNum(s) => s.to_ascii_lowercase(),
        PreIdent::Numeric(_) => return None,
    };
    let matches_prefix = ALLOWED_PRERELEASE_PREFIXES
        .iter()
        .any(|p| label == *p || label.starts_with(&format!("{p}-")));
    if !matches_prefix {
        return None;
    }
    Some(parsed)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseAssetInfo {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateReleaseInfo {
    pub channel: UpdateChannel,
    pub tag_name: String,
    pub version: String,
    pub name: String,
    pub body: String,
    pub published_at: String,
    pub html_url: String,
    pub asset: Option<ReleaseAssetInfo>,
    pub checksums_url: Option<String>,
    pub checksums_sig_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateCheckStatus {
    UpToDate,
    UpdateAvailable,
    InstalledNewerThanChannel,
    AssetUnavailable,
    RateLimited,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub status: UpdateCheckStatus,
    pub channel: UpdateChannel,
    pub current_version: String,
    pub current_is_prerelease: bool,
    pub release: Option<UpdateReleaseInfo>,
    pub checked_at: i64,
    pub from_cache: bool,
    pub can_install_in_place: bool,
    pub signature_ready: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStage {
    Idle,
    FetchingMetadata,
    VerifyingSignature,
    Downloading,
    VerifyingChecksum,
    ReadyToInstall,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub stage: DownloadStage,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub message: String,
}

impl Default for DownloadProgress {
    fn default() -> Self {
        Self {
            stage: DownloadStage::Idle,
            downloaded_bytes: 0,
            total_bytes: 0,
            message: String::new(),
        }
    }
}

pub fn select_latest_release(
    releases: &[GitHubRelease],
    channel: UpdateChannel,
    target: PlatformTarget,
    repo: &str,
) -> Option<UpdateReleaseInfo> {
    let mut best: Option<(SemVer, &GitHubRelease)> = None;
    for rel in releases {
        if rel.draft {
            continue;
        }
        let parsed = match channel {
            UpdateChannel::Stable => {
                if rel.prerelease {
                    continue;
                }
                match parse_stable_tag(&rel.tag_name) {
                    Some(v) => v,
                    None => continue,
                }
            }
            UpdateChannel::Beta => {
                if !rel.prerelease {
                    continue;
                }
                match parse_beta_tag(&rel.tag_name) {
                    Some(v) => v,
                    None => continue,
                }
            }
        };
        if best.as_ref().is_none_or(|(b, _)| parsed > *b) {
            best = Some((parsed, rel));
        }
    }

    let (ver, rel) = best?;
    let ver_str = ver.version_string();
    let wanted_name = target.asset_filename(&ver_str);
    let asset = rel
        .assets
        .iter()
        .find(|a| a.name == wanted_name)
        .and_then(|a| {
            validate_release_url(&a.browser_download_url, repo, &a.name)
                .ok()
                .map(|url| ReleaseAssetInfo {
                    name: a.name.clone(),
                    download_url: url.to_string(),
                    size_bytes: a.size,
                })
        });
    let checksums_url = rel
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_FILENAME)
        .and_then(|a| {
            validate_release_url(&a.browser_download_url, repo, CHECKSUMS_FILENAME)
                .ok()
                .map(|u| u.to_string())
        });
    let checksums_sig_url = rel
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_SIG_FILENAME)
        .and_then(|a| {
            validate_release_url(&a.browser_download_url, repo, CHECKSUMS_SIG_FILENAME)
                .ok()
                .map(|u| u.to_string())
        });

    Some(UpdateReleaseInfo {
        channel,
        tag_name: rel.tag_name.clone(),
        version: ver_str,
        name: if rel.name.trim().is_empty() {
            rel.tag_name.clone()
        } else {
            rel.name.clone()
        },
        body: rel.body.clone(),
        published_at: rel.published_at.clone(),
        html_url: rel.html_url.clone(),
        asset,
        checksums_url,
        checksums_sig_url,
    })
}

pub fn evaluate_release_status(
    channel: UpdateChannel,
    current_version: &str,
    latest: Option<UpdateReleaseInfo>,
    checked_at: i64,
    from_cache: bool,
    target: PlatformTarget,
) -> UpdateCheckResult {
    let cur = SemVer::parse(current_version);
    let current_is_prerelease = cur.as_ref().is_some_and(SemVer::is_prerelease);
    let signature_ready = !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty();

    let Some(rel) = latest else {
        return UpdateCheckResult {
            status: UpdateCheckStatus::UpToDate,
            channel,
            current_version: current_version.to_string(),
            current_is_prerelease,
            release: None,
            checked_at,
            from_cache,
            can_install_in_place: false,
            signature_ready,
            message: String::new(),
        };
    };

    let rel_ver = SemVer::parse(&rel.version);
    match (cur, rel_ver) {
        (Some(c), Some(r)) if r > c => {
            let has_asset = rel.asset.is_some();
            let has_sums = rel.checksums_url.is_some() && rel.checksums_sig_url.is_some();
            let status = if has_asset && has_sums {
                UpdateCheckStatus::UpdateAvailable
            } else {
                UpdateCheckStatus::AssetUnavailable
            };
            let can_install = matches!(status, UpdateCheckStatus::UpdateAvailable)
                && (target == PlatformTarget::AndroidArm64Apk || target.can_self_replace());
            UpdateCheckResult {
                status,
                channel,
                current_version: current_version.to_string(),
                current_is_prerelease,
                release: Some(rel),
                checked_at,
                from_cache,
                can_install_in_place: can_install,
                signature_ready,
                message: String::new(),
            }
        }
        (Some(c), Some(r)) if r < c => UpdateCheckResult {
            status: UpdateCheckStatus::InstalledNewerThanChannel,
            channel,
            current_version: current_version.to_string(),
            current_is_prerelease,
            release: Some(rel),
            checked_at,
            from_cache,
            can_install_in_place: false,
            signature_ready,
            message: String::new(),
        },
        _ => UpdateCheckResult {
            status: UpdateCheckStatus::UpToDate,
            channel,
            current_version: current_version.to_string(),
            current_is_prerelease,
            release: Some(rel),
            checked_at,
            from_cache,
            can_install_in_place: false,
            signature_ready,
            message: String::new(),
        },
    }
}

pub fn validate_release_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control())
}

pub fn validate_release_url(
    url_str: &str,
    repo: &str,
    expected_filename: &str,
) -> Result<Url, UpdaterError> {
    if !validate_release_filename(expected_filename) {
        return Err(UpdaterError::InvalidUrl("unsafe asset filename".into()));
    }
    let parsed = Url::parse(url_str.trim())
        .map_err(|e| UpdaterError::InvalidUrl(e.to_string()))?;
    if parsed.scheme() != "https" {
        return Err(UpdaterError::InvalidUrl("https scheme required".into()));
    }
    if parsed.host_str() != Some("github.com") {
        return Err(UpdaterError::InvalidUrl("host must be github.com".into()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(UpdaterError::InvalidUrl("userinfo not allowed".into()));
    }
    let prefix = format!("/{repo}/releases/download/");
    let path = parsed.path();
    if !path.starts_with(&prefix)
        || path.contains("..")
        || path.to_ascii_lowercase().contains("%2f")
        || path.contains('\\')
    {
        return Err(UpdaterError::InvalidUrl("path outside release downloads".into()));
    }
    let suffix = format!("/{expected_filename}");
    if !path.ends_with(&suffix) {
        return Err(UpdaterError::InvalidUrl("filename mismatch".into()));
    }
    Ok(parsed)
}

pub fn parse_sha256sums(content: &str, expected_filename: &str) -> Result<String, UpdaterError> {
    if !validate_release_filename(expected_filename) {
        return Err(UpdaterError::InvalidChecksums("unsafe filename".into()));
    }
    let mut found: Option<String> = None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_ascii_whitespace());
        let hash = parts.next().unwrap_or("").trim();
        let rest = parts.next().unwrap_or("").trim_start();
        let name = rest.strip_prefix('*').unwrap_or(rest).trim();
        if name != expected_filename {
            continue;
        }
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(UpdaterError::InvalidChecksums(format!(
                "invalid sha256 digest for {expected_filename}"
            )));
        }
        let normalized = hash.to_ascii_lowercase();
        if let Some(prev) = &found {
            if prev != &normalized {
                return Err(UpdaterError::InvalidChecksums(format!(
                    "conflicting checksum entries for {expected_filename}"
                )));
            }
        }
        found = Some(normalized);
    }
    found.ok_or_else(|| {
        UpdaterError::InvalidChecksums(format!("missing entry for {expected_filename}"))
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedReleaseFeed {
    #[serde(default)]
    etag: Option<String>,
    checked_at: i64,
    releases: Vec<GitHubRelease>,
}

fn parse_next_link_url(link_header: &str) -> Option<String> {
    for part in link_header.split(',') {
        let mut segs = part.split(';');
        let raw_url = segs.next()?.trim();
        let is_next = segs.any(|attr| attr.trim().eq_ignore_ascii_case("rel=\"next\""));
        if !is_next {
            continue;
        }
        let trimmed = raw_url.trim_start_matches('<').trim_end_matches('>');
        if let Ok(u) = Url::parse(trimmed) {
            if u.scheme() == "https" && u.host_str() == Some("api.github.com") {
                return Some(u.to_string());
            }
        }
    }
    None
}

fn build_updater_client(total_timeout: Option<Duration>) -> Result<Client, UpdaterError> {
    let policy = RedirectPolicy::custom(|attempt| {
        if attempt.previous().len() >= 6 {
            return attempt.error("too many redirects");
        }
        let url = attempt.url();
        let allowed = url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|h| ALLOWED_DOWNLOAD_HOSTS.contains(&h));
        if allowed {
            attempt.follow()
        } else {
            attempt.error("redirect host blocked")
        }
    });
    let mut b = Client::builder()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30));
    if let Some(t) = total_timeout {
        b = b.timeout(t);
    }
    b.build().map_err(UpdaterError::Network)
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub async fn check_for_update(
    store: &LocalStore,
    channel: UpdateChannel,
    current_version: &str,
    target: PlatformTarget,
    force: bool,
) -> UpdateCheckResult {
    let now = now_epoch();
    let cached_feed: Option<CachedReleaseFeed> = store
        .get_setting_value(channel.cache_key())
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok());

    if let Some(feed) = &cached_feed {
        let age = now.saturating_sub(feed.checked_at);
        if !force && age < UPDATE_CACHE_TTL_SECS {
            let latest = select_latest_release(&feed.releases, channel, target, GITHUB_REPO);
            return evaluate_release_status(
                channel,
                current_version,
                latest,
                feed.checked_at,
                true,
                target,
            );
        }
    }

    if force {
        let last_attempt = store
            .get_setting_value(channel.last_attempt_key())
            .ok()
            .flatten()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        if now.saturating_sub(last_attempt) < MANUAL_CHECK_MIN_INTERVAL_SECS {
            if let Some(feed) = &cached_feed {
                let latest = select_latest_release(&feed.releases, channel, target, GITHUB_REPO);
                return evaluate_release_status(
                    channel,
                    current_version,
                    latest,
                    feed.checked_at,
                    true,
                    target,
                );
            }
        }
    }

    let _ = store.set_setting_value(channel.last_attempt_key(), &now.to_string());
    let client = match build_updater_client(Some(Duration::from_secs(30))) {
        Ok(c) => c,
        Err(e) => {
            let cached_rel = cached_feed
                .as_ref()
                .and_then(|f| select_latest_release(&f.releases, channel, target, GITHUB_REPO));
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error,
                channel,
                current_version: current_version.to_string(),
                current_is_prerelease: SemVer::parse(current_version)
                    .is_some_and(|v| v.is_prerelease()),
                release: cached_rel,
                checked_at: now,
                from_cache: false,
                can_install_in_place: false,
                signature_ready: !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty(),
                message: e.to_string(),
            };
        }
    };

    let mut all_releases: Vec<GitHubRelease> = Vec::new();
    let mut next_url = Some(RELEASES_API_URL.to_string());
    let mut next_etag = cached_feed.as_ref().and_then(|f| f.etag.clone());
    let mut page = 0usize;

    while let Some(url) = next_url.take() {
        if page >= 5 {
            break;
        }
        let mut req = client
            .get(&url)
            .header(USER_AGENT, format!("banksal-player/{current_version}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");

        if page == 0 {
            if let Some(etag) = cached_feed.as_ref().and_then(|f| f.etag.as_deref()) {
                if !etag.trim().is_empty() {
                    req = req.header(IF_NONE_MATCH, etag.trim());
                }
            }
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                let cached_rel = cached_feed.as_ref().and_then(|f| {
                    select_latest_release(&f.releases, channel, target, GITHUB_REPO)
                });
                return UpdateCheckResult {
                    status: UpdateCheckStatus::Error,
                    channel,
                    current_version: current_version.to_string(),
                    current_is_prerelease: SemVer::parse(current_version)
                        .is_some_and(|v| v.is_prerelease()),
                    release: cached_rel,
                    checked_at: now,
                    from_cache: false,
                    can_install_in_place: false,
                    signature_ready: !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty(),
                    message: e.to_string(),
                };
            }
        };

        let status = resp.status();
        if page == 0 && status == StatusCode::NOT_MODIFIED {
            if let Some(mut feed) = cached_feed {
                feed.checked_at = now;
                if let Ok(json) = serde_json::to_string(&feed) {
                    let _ = store.set_setting_value(channel.cache_key(), &json);
                }
                let latest = select_latest_release(&feed.releases, channel, target, GITHUB_REPO);
                return evaluate_release_status(
                    channel,
                    current_version,
                    latest,
                    now,
                    true,
                    target,
                );
            }
            next_url = Some(RELEASES_API_URL.to_string());
            page += 1;
            continue;
        }

        let rate_limited = status == StatusCode::TOO_MANY_REQUESTS
            || (status == StatusCode::FORBIDDEN
                && resp
                    .headers()
                    .get("x-ratelimit-remaining")
                    .and_then(|v| v.to_str().ok())
                    == Some("0"));
        if rate_limited {
            let cached_rel = cached_feed
                .as_ref()
                .and_then(|f| select_latest_release(&f.releases, channel, target, GITHUB_REPO));
            return UpdateCheckResult {
                status: UpdateCheckStatus::RateLimited,
                channel,
                current_version: current_version.to_string(),
                current_is_prerelease: SemVer::parse(current_version)
                    .is_some_and(|v| v.is_prerelease()),
                release: cached_rel,
                checked_at: now,
                from_cache: true,
                can_install_in_place: false,
                signature_ready: !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty(),
                message: "GitHub API rate limit reached".to_string(),
            };
        }

        if !status.is_success() {
            let cached_rel = cached_feed
                .as_ref()
                .and_then(|f| select_latest_release(&f.releases, channel, target, GITHUB_REPO));
            return UpdateCheckResult {
                status: UpdateCheckStatus::Error,
                channel,
                current_version: current_version.to_string(),
                current_is_prerelease: SemVer::parse(current_version)
                    .is_some_and(|v| v.is_prerelease()),
                release: cached_rel,
                checked_at: now,
                from_cache: false,
                can_install_in_place: false,
                signature_ready: !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty(),
                message: format!("HTTP {status}"),
            };
        }

        if page == 0 {
            next_etag = resp
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string());
        }
        let link_header = resp
            .headers()
            .get("link")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let releases: Vec<GitHubRelease> = match resp.json().await {
            Ok(list) => list,
            Err(e) => {
                return UpdateCheckResult {
                    status: UpdateCheckStatus::Error,
                    channel,
                    current_version: current_version.to_string(),
                    current_is_prerelease: SemVer::parse(current_version)
                        .is_some_and(|v| v.is_prerelease()),
                    release: None,
                    checked_at: now,
                    from_cache: false,
                    can_install_in_place: false,
                    signature_ready: !RELEASE_MINISIGN_PUBLIC_KEY.trim().is_empty(),
                    message: e.to_string(),
                };
            }
        };

        all_releases.extend(releases);
        next_url = link_header.as_deref().and_then(parse_next_link_url);
        page += 1;
    }

    let feed = CachedReleaseFeed {
        etag: next_etag,
        checked_at: now,
        releases: all_releases,
    };
    if let Ok(json) = serde_json::to_string(&feed) {
        let _ = store.set_setting_value(channel.cache_key(), &json);
    }
    let latest = select_latest_release(&feed.releases, channel, target, GITHUB_REPO);
    evaluate_release_status(channel, current_version, latest, now, false, target)
}

async fn fetch_bounded_bytes(
    client: &Client,
    url: &Url,
    max_bytes: u64,
    user_agent: &str,
) -> Result<Vec<u8>, UpdaterError> {
    let resp = client
        .get(url.clone())
        .header(USER_AGENT, user_agent)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(UpdaterError::HttpStatus(status));
    }
    if resp.content_length().is_some_and(|len| len > max_bytes) {
        return Err(UpdaterError::FileTooLarge(max_bytes));
    }
    let mut stream = resp.bytes_stream();
    let mut out = Vec::new();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        if (out.len() as u64).saturating_add(bytes.len() as u64) > max_bytes {
            return Err(UpdaterError::FileTooLarge(max_bytes));
        }
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

pub async fn download_and_verify_asset<F>(
    release: &UpdateReleaseInfo,
    dest_dir: &Path,
    current_version: &str,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<PathBuf, UpdaterError>
where
    F: FnMut(DownloadProgress),
{
    download_and_verify_asset_with_key(
        release,
        dest_dir,
        current_version,
        RELEASE_MINISIGN_PUBLIC_KEY,
        GITHUB_REPO,
        cancel_flag,
        &mut on_progress,
    )
    .await
}

pub async fn download_and_verify_asset_with_key<F>(
    release: &UpdateReleaseInfo,
    dest_dir: &Path,
    current_version: &str,
    minisign_public_key: &str,
    repo: &str,
    cancel_flag: &AtomicBool,
    on_progress: &mut F,
) -> Result<PathBuf, UpdaterError>
where
    F: FnMut(DownloadProgress),
{
    if minisign_public_key.trim().is_empty() {
        return Err(UpdaterError::SigningKeyNotConfigured);
    }
    let asset = release
        .asset
        .as_ref()
        .ok_or_else(|| UpdaterError::InvalidUrl("missing target asset".into()))?;
    let sums_raw = release
        .checksums_url
        .as_deref()
        .ok_or_else(|| UpdaterError::InvalidChecksums("missing SHA256SUMS.txt URL".into()))?;
    let sig_raw = release
        .checksums_sig_url
        .as_deref()
        .ok_or_else(|| UpdaterError::InvalidSignature("missing SHA256SUMS.txt.minisig URL".into()))?;

    let asset_url = validate_release_url(&asset.download_url, repo, &asset.name)?;
    let sums_url = validate_release_url(sums_raw, repo, CHECKSUMS_FILENAME)?;
    let sig_url = validate_release_url(sig_raw, repo, CHECKSUMS_SIG_FILENAME)?;

    let ua = format!("banksal-player/{current_version}");
    let meta_client = build_updater_client(Some(Duration::from_secs(30)))?;
    let download_client = build_updater_client(None)?;

    on_progress(DownloadProgress {
        stage: DownloadStage::FetchingMetadata,
        downloaded_bytes: 0,
        total_bytes: asset.size_bytes,
        message: "Fetching checksums and signature".into(),
    });

    if cancel_flag.load(AtomicOrdering::SeqCst) {
        return Err(UpdaterError::Cancelled);
    }

    let sums_bytes = fetch_bounded_bytes(&meta_client, &sums_url, MAX_CHECKSUM_BYTES, &ua).await?;
    let sig_bytes = fetch_bounded_bytes(&meta_client, &sig_url, MAX_SIGNATURE_BYTES, &ua).await?;
    let sig_text = std::str::from_utf8(&sig_bytes)
        .map_err(|_| UpdaterError::InvalidSignature("signature file is not valid UTF-8".into()))?;

    on_progress(DownloadProgress {
        stage: DownloadStage::VerifyingSignature,
        downloaded_bytes: 0,
        total_bytes: asset.size_bytes,
        message: "Verifying release signature".into(),
    });

    verify_minisign_signature(minisign_public_key, &sums_bytes, sig_text)?;

    let sums_text = std::str::from_utf8(&sums_bytes)
        .map_err(|_| UpdaterError::InvalidChecksums("SHA256SUMS.txt is not valid UTF-8".into()))?;
    let expected_hex = parse_sha256sums(sums_text, &asset.name)?;
    let expected_digest = decode_hex_32(&expected_hex)
        .ok_or_else(|| UpdaterError::InvalidChecksums("invalid expected SHA-256 hex".into()))?;

    fs::create_dir_all(dest_dir)?;
    let final_path = dest_dir.join(&asset.name);
    let part_path = dest_dir.join(format!("{}.part", asset.name));
    let _ = fs::remove_file(&part_path);

    let resp = download_client
        .get(asset_url)
        .header(USER_AGENT, &ua)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(UpdaterError::HttpStatus(status));
    }
    let total = resp.content_length().unwrap_or(asset.size_bytes);
    if total > MAX_ASSET_BYTES {
        return Err(UpdaterError::FileTooLarge(MAX_ASSET_BYTES));
    }

    let mut file = File::create(&part_path)?;
    let mut hasher = DigestContext::new(&SHA256);
    let mut downloaded = 0u64;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(AtomicOrdering::SeqCst) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(UpdaterError::Cancelled);
        }
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&part_path);
                return Err(UpdaterError::Network(e));
            }
        };
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_ASSET_BYTES {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(UpdaterError::FileTooLarge(MAX_ASSET_BYTES));
        }
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(UpdaterError::Io(e));
        }
        hasher.update(&chunk);
        on_progress(DownloadProgress {
            stage: DownloadStage::Downloading,
            downloaded_bytes: downloaded,
            total_bytes: total,
            message: String::new(),
        });
    }
    file.flush()?;
    drop(file);

    on_progress(DownloadProgress {
        stage: DownloadStage::VerifyingChecksum,
        downloaded_bytes: downloaded,
        total_bytes: total,
        message: "Verifying SHA-256 checksum".into(),
    });

    let actual_digest = hasher.finish();
    if !constant_time_eq(actual_digest.as_ref(), &expected_digest) {
        let _ = fs::remove_file(&part_path);
        return Err(UpdaterError::ChecksumMismatch {
            filename: asset.name.clone(),
            expected: expected_hex,
            actual: encode_hex_lower(actual_digest.as_ref()),
        });
    }
    if cancel_flag.load(AtomicOrdering::SeqCst) {
        let _ = fs::remove_file(&part_path);
        return Err(UpdaterError::Cancelled);
    }

    fs::rename(&part_path, &final_path)?;
    on_progress(DownloadProgress {
        stage: DownloadStage::ReadyToInstall,
        downloaded_bytes: downloaded,
        total_bytes: downloaded,
        message: String::new(),
    });
    Ok(final_path)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let bytes = hex.as_bytes();
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = hex_val(bytes[i * 2])?;
        let lo = hex_val(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Verifies a standard minisign signature (both `ED` BLAKE2b-512 prehashed and legacy `Ed` pure Ed25519),
/// including key ID match and the global signature over `signature || trusted_comment`.
pub fn verify_minisign_signature(
    public_key_text: &str,
    message: &[u8],
    signature_text: &str,
) -> Result<String, UpdaterError> {
    let pk_trimmed = public_key_text.trim();
    if pk_trimmed.is_empty() {
        return Err(UpdaterError::SigningKeyNotConfigured);
    }
    let pk_b64 = pk_trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .next()
        .ok_or_else(|| UpdaterError::InvalidSignature("missing public key payload".into()))?;
    let pk_bytes = BASE64_STD
        .decode(pk_b64)
        .map_err(|_| UpdaterError::InvalidSignature("invalid public key base64".into()))?;
    if pk_bytes.len() != 42 || &pk_bytes[0..2] != b"Ed" {
        return Err(UpdaterError::InvalidSignature("invalid minisign public key".into()));
    }
    let pk_key_id = &pk_bytes[2..10];
    let pk_raw = &pk_bytes[10..42];

    let sig_lines: Vec<&str> = signature_text
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    if sig_lines.len() < 4 {
        return Err(UpdaterError::InvalidSignature("minisign file must have 4 lines".into()));
    }
    if !sig_lines[0].starts_with("untrusted comment: ") {
        return Err(UpdaterError::InvalidSignature("missing untrusted comment header".into()));
    }
    let sig_bytes = BASE64_STD
        .decode(sig_lines[1].trim())
        .map_err(|_| UpdaterError::InvalidSignature("invalid signature base64".into()))?;
    if sig_bytes.len() != 74 {
        return Err(UpdaterError::InvalidSignature("invalid signature length".into()));
    }
    let sig_alg = &sig_bytes[0..2];
    let sig_key_id = &sig_bytes[2..10];
    let sig_raw = &sig_bytes[10..74];
    if sig_key_id != pk_key_id {
        return Err(UpdaterError::InvalidSignature("minisign key ID mismatch".into()));
    }

    let trusted_comment = sig_lines[2]
        .strip_prefix("trusted comment: ")
        .ok_or_else(|| UpdaterError::InvalidSignature("missing trusted comment header".into()))?;
    let global_sig = BASE64_STD
        .decode(sig_lines[3].trim())
        .map_err(|_| UpdaterError::InvalidSignature("invalid global signature base64".into()))?;
    if global_sig.len() != 64 {
        return Err(UpdaterError::InvalidSignature("invalid global signature length".into()));
    }

    let verifier = UnparsedPublicKey::new(&ED25519, pk_raw);
    match sig_alg {
        b"ED" => {
            let digest = blake2b_512(message);
            verifier
                .verify(&digest, sig_raw)
                .map_err(|_| UpdaterError::InvalidSignature("prehashed Ed25519 verification failed".into()))?;
        }
        b"Ed" => {
            verifier
                .verify(message, sig_raw)
                .map_err(|_| UpdaterError::InvalidSignature("Ed25519 verification failed".into()))?;
        }
        _ => {
            return Err(UpdaterError::InvalidSignature("unsupported minisign algorithm".into()));
        }
    }

    let mut global_msg = Vec::with_capacity(64 + trusted_comment.len());
    global_msg.extend_from_slice(sig_raw);
    global_msg.extend_from_slice(trusted_comment.as_bytes());
    verifier
        .verify(&global_msg, &global_sig)
        .map_err(|_| UpdaterError::InvalidSignature("trusted comment signature failed".into()))?;

    Ok(trusted_comment.to_string())
}

// RFC 7693 BLAKE2b-512 (unkeyed, 64-byte digest) for minisign `ED` prehashed signatures.
fn blake2b_512(input: &[u8]) -> [u8; 64] {
    const IV: [u64; 8] = [
        0x6a09_e667_f3bc_c908,
        0xbb67_ae85_84ca_a73b,
        0x3c6e_f372_fe94_f82b,
        0xa54f_f53a_5f1d_36f1,
        0x510e_527f_ade6_82d1,
        0x9b05_688c_2b3e_6c1f,
        0x1f83_d9ab_fb41_bd6b,
        0x5be0_cd19_137e_2179,
    ];
    const SIGMA: [[usize; 16]; 10] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
        [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
        [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
        [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
        [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
        [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
        [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
        [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
        [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
    ];

    #[inline(always)]
    fn mix(v: &mut [u64; 16], a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) {
        v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
        v[d] = (v[d] ^ v[a]).rotate_right(32);
        v[c] = v[c].wrapping_add(v[d]);
        v[b] = (v[b] ^ v[c]).rotate_right(24);
        v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
        v[d] = (v[d] ^ v[a]).rotate_right(16);
        v[c] = v[c].wrapping_add(v[d]);
        v[b] = (v[b] ^ v[c]).rotate_right(63);
    }

    fn compress(h: &mut [u64; 8], block: &[u8; 128], t: u128, last: bool) {
        let mut m = [0u64; 16];
        for (i, slot) in m.iter_mut().enumerate() {
            let off = i * 8;
            *slot = u64::from_le_bytes(block[off..off + 8].try_into().expect("8-byte word"));
        }
        let mut v = [0u64; 16];
        v[..8].copy_from_slice(h);
        v[8..].copy_from_slice(&IV);
        v[12] ^= t as u64;
        v[13] ^= (t >> 64) as u64;
        if last {
            v[14] = !v[14];
        }
        for round in 0..12 {
            let s = &SIGMA[round % 10];
            mix(&mut v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
            mix(&mut v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
            mix(&mut v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
            mix(&mut v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
            mix(&mut v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
            mix(&mut v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
            mix(&mut v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
            mix(&mut v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
        }
        for i in 0..8 {
            h[i] ^= v[i] ^ v[i + 8];
        }
    }

    let mut h = IV;
    h[0] ^= 0x0101_0040;
    let mut offset = 0usize;
    let mut t: u128 = 0;

    while input.len().saturating_sub(offset) > 128 {
        let block: &[u8; 128] = input[offset..offset + 128].try_into().expect("128-byte block");
        offset += 128;
        t += 128;
        compress(&mut h, block, t, false);
    }

    let mut final_block = [0u8; 128];
    let rem = &input[offset..];
    final_block[..rem.len()].copy_from_slice(rem);
    t += rem.len() as u128;
    compress(&mut h, &final_block, t, true);

    let mut out = [0u8; 64];
    for (i, word) in h.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn fake_release(tag: &str, prerelease: bool, draft: bool, asset_name: &str) -> GitHubRelease {
        let base = format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}");
        GitHubRelease {
            tag_name: tag.to_string(),
            name: tag.to_string(),
            body: format!("Notes for {tag}"),
            draft,
            prerelease,
            published_at: "2027-01-02T00:00:00Z".to_string(),
            html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"),
            assets: vec![
                GitHubReleaseAsset {
                    name: asset_name.to_string(),
                    browser_download_url: format!("{base}/{asset_name}"),
                    size: 1024,
                },
                GitHubReleaseAsset {
                    name: CHECKSUMS_FILENAME.to_string(),
                    browser_download_url: format!("{base}/{CHECKSUMS_FILENAME}"),
                    size: 256,
                },
                GitHubReleaseAsset {
                    name: CHECKSUMS_SIG_FILENAME.to_string(),
                    browser_download_url: format!("{base}/{CHECKSUMS_SIG_FILENAME}"),
                    size: 256,
                },
            ],
        }
    }

    #[test]
    fn semver_orders_prereleases_numerically() {
        let v100 = SemVer::parse("v1.0.0").unwrap();
        let v101_b2 = SemVer::parse("v1.0.1-beta.2").unwrap();
        let v101_b10 = SemVer::parse("v1.0.1-beta.10").unwrap();
        let v101_rc1 = SemVer::parse("v1.0.1-rc.1").unwrap();
        let v101 = SemVer::parse("v1.0.1").unwrap();
        assert!(v100 < v101_b2);
        assert!(v101_b2 < v101_b10);
        assert!(v101_b10 < v101_rc1);
        assert!(v101_rc1 < v101);
        assert!(SemVer::parse("01.0.0").is_none());
        assert!(SemVer::parse("1.0").is_none());
    }

    #[test]
    fn strict_channel_separation_never_mixes_stable_and_beta() {
        let releases = vec![
            fake_release(
                "v1.2.0",
                false,
                false,
                "banksal-player-1.2.0-android-arm64-v8a.apk",
            ),
            fake_release(
                "v1.0.1-beta.2",
                true,
                false,
                "banksal-player-1.0.1-beta.2-android-arm64-v8a.apk",
            ),
            fake_release(
                "v1.0.1-beta.10",
                true,
                false,
                "banksal-player-1.0.1-beta.10-android-arm64-v8a.apk",
            ),
            fake_release(
                "v2.0.0",
                false,
                true,
                "banksal-player-2.0.0-android-arm64-v8a.apk",
            ),
            fake_release(
                "v1.5.0-experimental.1",
                true,
                false,
                "banksal-player-1.5.0-experimental.1-android-arm64-v8a.apk",
            ),
        ];

        let stable = select_latest_release(
            &releases,
            UpdateChannel::Stable,
            PlatformTarget::AndroidArm64Apk,
            GITHUB_REPO,
        )
        .unwrap();
        assert_eq!(stable.tag_name, "v1.2.0");

        let beta = select_latest_release(
            &releases,
            UpdateChannel::Beta,
            PlatformTarget::AndroidArm64Apk,
            GITHUB_REPO,
        )
        .unwrap();
        assert_eq!(beta.tag_name, "v1.0.1-beta.10");

        // Even when Stable (1.2.0) is newer than Beta (1.0.1-beta.10), Beta stays isolated.
        let eval_back_to_stable = evaluate_release_status(
            UpdateChannel::Stable,
            "1.2.1-beta.1",
            Some(stable),
            100,
            false,
            PlatformTarget::AndroidArm64Apk,
        );
        assert_eq!(
            eval_back_to_stable.status,
            UpdateCheckStatus::InstalledNewerThanChannel
        );
        assert!(!eval_back_to_stable.can_install_in_place);

        let with_odd_stable = vec![
            fake_release("nightly", false, false, "banksal-player-1.0.0-linux-x86_64.AppImage"),
            fake_release("v1.2.0", false, false, "banksal-player-1.2.0-linux-x86_64.AppImage"),
        ];
        let stable_res = select_latest_release(
            &with_odd_stable,
            UpdateChannel::Stable,
            PlatformTarget::LinuxAppImage,
            GITHUB_REPO,
        );
        assert_eq!(stable_res.unwrap().tag_name, "v1.2.0");
    }

    #[test]
    fn validates_urls_and_sha256sums_strictly() {
        let ok = validate_release_url(
            "https://github.com/efzynx/banksal-player/releases/download/v1.0.0/banksal-player-1.0.0-linux-x86_64.AppImage",
            GITHUB_REPO,
            "banksal-player-1.0.0-linux-x86_64.AppImage",
        );
        assert!(ok.is_ok());
        assert!(validate_release_url(
            "http://github.com/efzynx/banksal-player/releases/download/v1.0.0/SHA256SUMS.txt",
            GITHUB_REPO,
            "SHA256SUMS.txt",
        )
        .is_err());
        assert!(validate_release_url(
            "https://evil.example.com/efzynx/banksal-player/releases/download/v1.0.0/SHA256SUMS.txt",
            GITHUB_REPO,
            "SHA256SUMS.txt",
        )
        .is_err());
        assert!(validate_release_url(
            "https://github.com/efzynx/banksal-player/releases/download/v1.0.0/other.apk",
            GITHUB_REPO,
            "banksal-player-1.0.0-android-arm64-v8a.apk",
        )
        .is_err());

        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let sums = format!("{hash}  app.AppImage\n{hash} *other.apk\n");
        assert_eq!(parse_sha256sums(&sums, "app.AppImage").unwrap(), hash);
        assert_eq!(parse_sha256sums(&sums, "other.apk").unwrap(), hash);
        assert!(parse_sha256sums(&sums, "missing.apk").is_err());
    }

    #[test]
    fn blake2b_512_matches_rfc7693_vector() {
        let digest = blake2b_512(b"abc");
        assert_eq!(
            encode_hex_lower(&digest),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
    }

    fn make_minisign_fixture(prehashed: bool, message: &[u8], trusted: &str) -> (String, String) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let key_id = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];

        let mut pk_raw = Vec::with_capacity(42);
        pk_raw.extend_from_slice(b"Ed");
        pk_raw.extend_from_slice(&key_id);
        pk_raw.extend_from_slice(kp.public_key().as_ref());
        let pk_file = format!(
            "untrusted comment: test key\n{}\n",
            BASE64_STD.encode(&pk_raw)
        );

        let sig_bytes = if prehashed {
            kp.sign(&blake2b_512(message))
        } else {
            kp.sign(message)
        };
        let mut sig_payload = Vec::with_capacity(74);
        sig_payload.extend_from_slice(if prehashed { b"ED" } else { b"Ed" });
        sig_payload.extend_from_slice(&key_id);
        sig_payload.extend_from_slice(sig_bytes.as_ref());

        let mut global_msg = Vec::with_capacity(64 + trusted.len());
        global_msg.extend_from_slice(sig_bytes.as_ref());
        global_msg.extend_from_slice(trusted.as_bytes());
        let global_sig = kp.sign(&global_msg);

        let sig_file = format!(
            "untrusted comment: test sig\n{}\ntrusted comment: {trusted}\n{}\n",
            BASE64_STD.encode(&sig_payload),
            BASE64_STD.encode(global_sig.as_ref()),
        );
        (pk_file, sig_file)
    }

    #[test]
    fn minisign_verifies_prehashed_and_pure_and_fails_closed() {
        let msg = b"0123456789abcdef  banksal-player-1.0.1-linux-x86_64.AppImage\n";

        // Empty public key always fails closed.
        assert!(matches!(
            verify_minisign_signature("", msg, ""),
            Err(UpdaterError::SigningKeyNotConfigured)
        ));

        let (pk_ed, sig_ed) = make_minisign_fixture(true, msg, "banksal-player v1.0.1 stable");
        assert_eq!(
            verify_minisign_signature(&pk_ed, msg, &sig_ed).unwrap(),
            "banksal-player v1.0.1 stable"
        );
        assert!(verify_minisign_signature(&pk_ed, b"tampered", &sig_ed).is_err());
        assert!(verify_minisign_signature(
            &pk_ed,
            msg,
            &sig_ed.replace("stable", "beta")
        )
        .is_err());

        let (pk_pure, sig_pure) = make_minisign_fixture(false, msg, "banksal-player v1.0.1-beta.1 beta");
        assert_eq!(
            verify_minisign_signature(&pk_pure, msg, &sig_pure).unwrap(),
            "banksal-player v1.0.1-beta.1 beta"
        );
        assert!(verify_minisign_signature(&pk_ed, msg, &sig_pure).is_err());
    }
}
