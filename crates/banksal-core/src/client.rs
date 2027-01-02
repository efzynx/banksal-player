use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT_ENCODING, ACCEPT_LANGUAGE, AUTHORIZATION, CONTENT_LENGTH,
    CONTENT_RANGE, CONTENT_TYPE, RANGE,
};
use reqwest::{Client, Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use thiserror::Error;
use url::Url;

use crate::models::{
    AlbumDetailResponse, AlbumsPage,
    ApiErrorBody, ArtistsPage, BillingChannelsResponse, BillingCheckoutInput,
    BillingConfirmInput, BillingOrder, BillingOrderResponse, BillingOrdersResponse,
    BillingPlansResponse, BillingSubscriptionResponse, EmailRequestResponse,
    FavoritesResponse, HistoryResponse,
    LyricsResponse, PasswordCodeResponse, PasswordResetRequestResponse, PlaylistCreatedResponse,
    PlaylistDetailResponse, PlaylistSummary, PlaylistsResponse, ProfileResponse,
    ProfileStatsResponse, ProfileUpdateResponse, SessionResponse, StreamResponse,
    TokenCreatedResponse, TracksPage, UserInfo, UsernameCheckResponse, VaultDeleteResponse,
    VaultQuota, VaultVisibilityUpdateResponse,
};

/// Kesalahan jaringan maupun respons HTTP dari server BANKSAL.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Invalid server URL: {0}")]
    InvalidUrl(String),
    #[error("Network connection failed: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Server response error ({status}): {message}")]
    Http {
        status: StatusCode,
        code: Option<String>,
        message: String,
        retry_after: Option<u64>,
    },
}

impl ApiError {
    /// Melaporkan apakah error berasal dari HTTP 401 (sesi/token tidak valid atau dicabut).
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, ApiError::Http { status, .. } if *status == StatusCode::UNAUTHORIZED)
    }

    /// Melaporkan apakah error HTTP 401 berasal dari sesi/token dicabut atau kedaluwarsa
    /// (bukan kesalahan password saat login / konfirmasi password).
    pub fn is_session_expired(&self) -> bool {
        matches!(
            self,
            ApiError::Http { status, code, .. }
                if *status == StatusCode::UNAUTHORIZED
                    && !code
                        .as_deref()
                        .unwrap_or("")
                        .trim()
                        .eq_ignore_ascii_case("invalid credentials")
        )
    }

    /// Pesan ramah pengguna tanpa kode HTTP mentah, mengikuti bahasa aktif (`en`).
    pub fn user_message(&self, en: bool) -> String {
        match self {
            ApiError::InvalidUrl(_) => if en {
                "Please enter a valid server address."
            } else {
                "Alamat server tidak valid."
            }
            .to_string(),
            ApiError::Network(_) => if en {
                "Couldn't reach the server. Please check your connection."
            } else {
                "Tidak dapat terhubung ke server. Periksa koneksi Anda."
            }
            .to_string(),
            ApiError::Http {
                status,
                code,
                message,
                retry_after,
            } => {
                let _ = retry_after;
                let norm = code.as_deref().unwrap_or("").trim().to_ascii_lowercase();
                let clean_detail = {
                    let m = message.trim();
                    let raw_status = status.as_str();
                    let canonical = status.canonical_reason().unwrap_or("");
                    if !m.is_empty()
                        && !m.eq_ignore_ascii_case(norm.as_str())
                        && !m.eq_ignore_ascii_case(raw_status)
                        && !m.eq_ignore_ascii_case(canonical)
                        && !m.contains("http_")
                    {
                        Some(m.to_string())
                    } else {
                        None
                    }
                };
                let msg = match norm.as_str() {
                    "invalid credentials" => {
                        if en {
                            "Incorrect username or password."
                        } else {
                            "Username atau kata sandi salah."
                        }
                    }
                    "email_taken" => {
                        if en {
                            "This email is already verified by another account."
                        } else {
                            "Email ini sudah digunakan oleh akun lain."
                        }
                    }
                    "username_taken" => {
                        if en {
                            "This username is already taken."
                        } else {
                            "Username ini sudah dipakai akun lain."
                        }
                    }
                    "invalid_username" => {
                        if en {
                            "Username cannot be empty, longer than 32 characters, or contain spaces."
                        } else {
                            "Username tidak boleh kosong, lebih dari 32 karakter, atau mengandung spasi."
                        }
                    }
                    "invalid_code" => {
                        if en {
                            "The verification code is incorrect or has expired."
                        } else {
                            "Kode verifikasi salah atau sudah kedaluwarsa."
                        }
                    }
                    "code_required" => {
                        if en {
                            "Please enter the 6-digit code sent to your email."
                        } else {
                            "Masukkan kode 6 digit yang dikirim ke email Anda."
                        }
                    }
                    "invalid current password" => {
                        if en {
                            "Your current password is incorrect."
                        } else {
                            "Kata sandi saat ini tidak cocok."
                        }
                    }
                    "invalid password" => {
                        if en {
                            "Password must be at least 8 characters."
                        } else {
                            "Kata sandi minimal 8 karakter."
                        }
                    }
                    "invalid email" => {
                        if en {
                            "Please enter a valid email address."
                        } else {
                            "Masukkan alamat email yang valid."
                        }
                    }
                    "already_verified" => {
                        if en {
                            "This email address is already verified."
                        } else {
                            "Alamat email ini sudah terverifikasi."
                        }
                    }
                    "email_not_verified" => {
                        if en {
                            "Please verify your email address first."
                        } else {
                            "Verifikasi alamat email Anda terlebih dahulu."
                        }
                    }
                    "smtp_not_configured" => {
                        if en {
                            "Email service is not configured on this server yet."
                        } else {
                            "Layanan email belum dikonfigurasi pada server ini."
                        }
                    }
                    "email_send_failed" => {
                        if en {
                            "Couldn't send the email right now. Please try again shortly."
                        } else {
                            "Email belum bisa dikirim saat ini. Coba lagi sebentar."
                        }
                    }
                    "registration_disabled" => {
                        if en {
                            "Public sign-up is currently closed."
                        } else {
                            "Pendaftaran akun publik sedang ditutup."
                        }
                    }
                    "tier_download_disabled" => {
                        if en {
                            "Offline downloads require a Pro or Premium plan."
                        } else {
                            "Unduh offline memerlukan langganan Pro atau Premium."
                        }
                    }
                    "stream_only" => {
                        if en {
                            "This track is stream-only (owner policy)."
                        } else {
                            "Lagu ini hanya bisa di-stream (kebijakan pemilik)."
                        }
                    }
                    "tier_stream_disabled" => {
                        if en {
                            "Streaming is not available for your current plan."
                        } else {
                            "Streaming tidak tersedia untuk paket akun Anda."
                        }
                    }
                    "too many attempts" => {
                        if let Some(secs) = retry_after.filter(|&s| s > 0) {
                            let mins = (secs + 59) / 60;
                            if en {
                                return if secs >= 60 {
                                    format!("Too many attempts. Please try again in {mins} min.")
                                } else {
                                    format!("Too many attempts. Please try again in {secs}s.")
                                };
                            }
                            return if secs >= 60 {
                                format!("Terlalu banyak percobaan. Coba lagi dalam {mins} menit.")
                            } else {
                                format!("Terlalu banyak percobaan. Coba lagi dalam {secs} detik.")
                            };
                        }
                        if en {
                            "Too many attempts. Please wait a moment and try again."
                        } else {
                            "Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi."
                        }
                    }
                    "unauthorized" => {
                        if en {
                            "Your session expired. Please sign in again."
                        } else {
                            "Sesi berakhir. Silakan masuk kembali."
                        }
                    }
                    "forbidden" => {
                        if en {
                            "You don't have permission to do that."
                        } else {
                            "Anda tidak memiliki izin untuk melakukan ini."
                        }
                    }
                    "insufficient scope" => {
                        if en {
                            "You don't have permission to perform this action."
                        } else {
                            "Anda tidak memiliki izin untuk tindakan ini."
                        }
                    }
                    "not found" => {
                        if en {
                            "The requested item could not be found."
                        } else {
                            "Data yang diminta tidak ditemukan."
                        }
                    }
                    "storage unavailable" => {
                        if en {
                            "Audio storage is temporarily unavailable."
                        } else {
                            "Penyimpanan audio sedang tidak tersedia."
                        }
                    }
                    "quota exceeded" => {
                        if en {
                            "Server Vault quota is full or 0 B. Switch upload target to BYO R2 or upgrade your plan."
                        } else {
                            "Kuota Vault server penuh atau 0 B. Pilih tujuan unggah BYO R2 atau upgrade paket."
                        }
                    }
                    "byo not enabled" => {
                        if en {
                            "BYO R2 is not enabled on this account."
                        } else {
                            "Fitur BYO R2 belum aktif pada akun ini."
                        }
                    }
                    "storage not found" => {
                        if en {
                            "The selected BYO R2 bucket could not be found."
                        } else {
                            "Bucket BYO R2 yang dipilih tidak ditemukan."
                        }
                    }
                    "encryption unavailable" => {
                        if en {
                            "Server encryption key is not configured for BYO R2."
                        } else {
                            "Kunci enkripsi server belum diatur untuk BYO R2."
                        }
                    }
                    "incomplete credentials" => {
                        if en {
                            "Bucket name, Access Key ID, and Secret Access Key are required."
                        } else {
                            "Nama bucket, Access Key ID, dan Secret Access Key wajib diisi."
                        }
                    }
                    "invalid endpoint" => {
                        if en {
                            "Invalid R2 S3 endpoint URL. Use https://<account_id>.r2.cloudflarestorage.com."
                        } else {
                            "URL endpoint S3 R2 tidak valid. Gunakan https://<account_id>.r2.cloudflarestorage.com."
                        }
                    }
                    _ => match *status {
                        StatusCode::UNAUTHORIZED => {
                            if en {
                                "Your session expired or your credentials are incorrect."
                            } else {
                                "Sesi berakhir atau kredensial salah."
                            }
                        }
                        StatusCode::FORBIDDEN => {
                            if en {
                                "You don't have permission to do that."
                            } else {
                                "Anda tidak memiliki izin untuk tindakan ini."
                            }
                        }
                        StatusCode::NOT_FOUND => {
                            if en {
                                "The requested item could not be found."
                            } else {
                                "Data tidak ditemukan."
                            }
                        }
                        StatusCode::CONFLICT => {
                            if en {
                                "This value is already in use."
                            } else {
                                "Data tersebut sudah digunakan."
                            }
                        }
                        StatusCode::TOO_MANY_REQUESTS => {
                            if en {
                                "Too many attempts. Please try again later."
                            } else {
                                "Terlalu banyak percobaan. Coba lagi nanti."
                            }
                        }
                        StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY => {
                            if en {
                                "The server is temporarily unavailable. Please try again."
                            } else {
                                "Server sedang tidak tersedia sementara. Coba lagi nanti."
                            }
                        }
                        StatusCode::REQUEST_TIMEOUT => {
                            if en {
                                "Upload timed out. Please try again."
                            } else {
                                "Waktu unggah habis. Silakan coba lagi."
                            }
                        }
                        StatusCode::PAYLOAD_TOO_LARGE => {
                            if let Some(ref d) = clean_detail {
                                return d.clone();
                            }
                            if en {
                                "The file is too large."
                            } else {
                                "Ukuran file terlalu besar."
                            }
                        }
                        StatusCode::UNSUPPORTED_MEDIA_TYPE => {
                            if let Some(ref d) = clean_detail {
                                return d.clone();
                            }
                            if en {
                                "This file format is not supported."
                            } else {
                                "Format file tidak didukung."
                            }
                        }
                        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => {
                            if let Some(ref d) = clean_detail {
                                return d.clone();
                            }
                            if en {
                                "Please check your input and try again."
                            } else {
                                "Periksa kembali data yang dimasukkan lalu coba lagi."
                            }
                        }
                        _ => {
                            if let Some(ref d) = clean_detail {
                                return d.clone();
                            }
                            if en {
                                "Something went wrong. Please try again."
                            } else {
                                "Terjadi kendala. Silakan coba lagi."
                            }
                        }
                    },
                };
                msg.to_string()
            }
        }
    }
}

#[derive(Default, Clone)]
struct AuthState {
    bearer_token: Option<String>,
    csrf_token: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UploadSummary {
    pub avg_bps: u64,
    pub had_slow_chunk: bool,
    pub had_retry: bool,
}

impl UploadSummary {
    /// Returns the adaptive cooldown before starting the next queued upload.
    pub fn cooldown_ms(&self, next_remaining_bytes: u64) -> u64 {
        if self.had_slow_chunk || self.had_retry {
            3_000
        } else if next_remaining_bytes > 0 && next_remaining_bytes <= 2 * 1024 * 1024 {
            0
        } else if self.avg_bps >= 2 * 1024 * 1024 {
            500
        } else {
            1_000
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadOutcome {
    Completed(UploadSummary),
    Paused {
        upload_id: String,
        offset: u64,
        total_size: u64,
    },
}

#[derive(Debug, Clone, Serialize)]
struct UploadInitBody<'a> {
    filename: &'a str,
    size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    storage_id: Option<&'a str>,
    auto_organize: bool,
}

#[derive(Debug, serde::Deserialize)]
struct UploadInitResp {
    upload_id: String,
    #[serde(default)]
    chunk_size: usize,
}

static DEFAULT_ACCEPT_LANG_ID: AtomicBool = AtomicBool::new(false);
static DEFAULT_CLIENT_SOURCE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Sets the process-wide `source_client` label (`"android"`, `"desktop"`, or `"rust"`)
/// sent when recording play history.
pub fn set_default_client_source(src: &'static str) {
    let _ = DEFAULT_CLIENT_SOURCE.set(src);
}

pub fn default_client_source() -> &'static str {
    DEFAULT_CLIENT_SOURCE.get().copied().unwrap_or("rust")
}

fn client_source_header() -> HeaderValue {
    HeaderValue::from_static(default_client_source())
}

fn client_user_agent_for(source: &str) -> String {
    let ver = env!("CARGO_PKG_VERSION");
    match source.trim().to_ascii_lowercase().as_str() {
        "desktop" => format!("BANKSAL-Desktop/{ver}"),
        "android" => format!("BANKSAL-Android/{ver}"),
        _ => format!("BANKSAL-Player/{ver}"),
    }
}

/// Returns the process-wide `User-Agent` matching [`default_client_source`].
pub fn default_user_agent() -> String {
    client_user_agent_for(default_client_source())
}

fn normalize_accept_language(lang: &str) -> bool {
    let lower = lang.trim().to_ascii_lowercase();
    lower == "id"
        || lower == "in"
        || lower == "indonesian"
        || lower.starts_with("id-")
        || lower.starts_with("in-")
}

/// Sets the process-wide `Accept-Language` value (`"id"` or `"en"`) sent on API requests.
pub fn set_default_accept_language(lang: &str) {
    DEFAULT_ACCEPT_LANG_ID.store(normalize_accept_language(lang), Ordering::Relaxed);
}

/// Returns the active `Accept-Language` value (`"id"` or `"en"`).
pub fn default_accept_language() -> &'static str {
    if DEFAULT_ACCEPT_LANG_ID.load(Ordering::Relaxed) {
        "id"
    } else {
        "en"
    }
}

fn accept_language_header() -> HeaderValue {
    HeaderValue::from_static(default_accept_language())
}

/// Klien REST asinkron untuk API BANKSAL v2 (`/api/v1/*`).
#[derive(Clone)]
pub struct BanksalClient {
    base_url: Url,
    http: Client,
    download_http: Client,
    upload_http: Client,
    upload_http_fresh: Client,
    auth: Arc<RwLock<AuthState>>,
}

impl BanksalClient {
    /// Membuat klien baru terhadap origin server BANKSAL (mis. `https://api.banksal.my.id`).
    pub fn new(base_url: &str, bearer_token: Option<String>) -> Result<Self, ApiError> {
        let trimmed = base_url.trim().trim_end_matches('/');
        let parsed = Url::parse(trimmed).map_err(|e| ApiError::InvalidUrl(e.to_string()))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(ApiError::InvalidUrl("harus http:// atau https://".into()));
        }

        let jar = Arc::new(reqwest::cookie::Jar::default());
        let user_agent = default_user_agent();

        let http = Client::builder()
            .cookie_provider(jar.clone())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            .user_agent(&user_agent)
            .build()?;

        // Keep offline download read timeout short so stalled connections retry quickly.
        let download_http = Client::builder()
            .cookie_provider(jar.clone())
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .tcp_keepalive(Duration::from_secs(20))
            .user_agent(&user_agent)
            .build()?;

        // Keep chunk uploads on HTTP/1.1 to avoid H2 flow-control bottlenecks and keep `Connection: close` valid on complete.
        let upload_http = Client::builder()
            .cookie_provider(jar.clone())
            .http1_only()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(180))
            .tcp_keepalive(Duration::from_secs(20))
            .user_agent(&user_agent)
            .build()?;

        // Disables connection pooling on HTTP/1.1 so the chunk right after a slow transfer gets a fresh TCP socket.
        let upload_http_fresh = Client::builder()
            .cookie_provider(jar)
            .http1_only()
            .pool_max_idle_per_host(0)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(180))
            .tcp_keepalive(Duration::from_secs(20))
            .user_agent(&user_agent)
            .build()?;

        Ok(Self {
            base_url: parsed,
            http,
            download_http,
            upload_http,
            upload_http_fresh,
            auth: Arc::new(RwLock::new(AuthState {
                bearer_token: bearer_token.filter(|t| !t.trim().is_empty()),
                csrf_token: None,
            })),
        })
    }

    pub fn base_url(&self) -> &str {
        self.base_url.as_str().trim_end_matches('/')
    }

    pub fn set_bearer_token(&self, token: Option<String>) {
        if let Ok(mut st) = self.auth.write() {
            st.bearer_token = token.filter(|t| !t.trim().is_empty());
        }
    }

    pub fn bearer_token(&self) -> Option<String> {
        self.auth.read().ok().and_then(|st| st.bearer_token.clone())
    }

    /// Mengembalikan bearer token hanya untuk URL stream proxy `/media`.
    /// Direct presigned URL (R2/BYO) sudah membawa tanda tangan sendiri dan
    /// akan ditolak bila dikirimi header `Authorization` tambahan.
    fn is_same_origin(&self, full_url: &str) -> bool {
        let Ok(parsed) = Url::parse(full_url) else {
            return false;
        };
        parsed.scheme() == self.base_url.scheme()
            && parsed.host_str() == self.base_url.host_str()
            && parsed.port_or_known_default() == self.base_url.port_or_known_default()
    }

    pub fn stream_auth_header(&self, stream: &StreamResponse) -> Option<String> {
        if stream.direct {
            return None;
        }
        // Resolve exactly like HTTP callers so protocol-relative URLs (//host/...) never receive the API bearer token.
        let full = self.resolve_asset_url(&stream.url);
        if self.is_same_origin(&full) {
            self.bearer_token()
        } else {
            None
        }
    }

    /// Resolusi path aset relatif API (`/api/v1/covers/...`) menjadi URL penuh.
    pub fn resolve_asset_url(&self, path_or_url: &str) -> String {
        let s = path_or_url.trim();
        if s.starts_with("http://") || s.starts_with("https://") {
            return s.to_string();
        }
        if let Ok(joined) = self.base_url.join(s) {
            return joined.to_string();
        }
        format!("{}{}", self.base_url(), s)
    }

    fn endpoint(&self, path: &str) -> Result<Url, ApiError> {
        let mut u = self.base_url.clone();
        u.set_path(path);
        Ok(u)
    }

    async fn send_json<T: DeserializeOwned, B: Serialize>(
        &self,
        method: Method,
        url: Url,
        body: Option<&B>,
    ) -> Result<T, ApiError> {
        let resp = self.send_raw(method, url, body).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(resp.json::<T>().await?)
    }

    async fn send_raw<B: Serialize>(
        &self,
        method: Method,
        url: Url,
        body: Option<&B>,
    ) -> Result<Response, ApiError> {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_LANGUAGE, accept_language_header());
        headers.insert("X-Banksal-Client", client_source_header());
        let (bearer, csrf) = self
            .auth
            .read()
            .map(|st| (st.bearer_token.clone(), st.csrf_token.clone()))
            .unwrap_or((None, None));

        if let Some(tok) = bearer {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        } else if !matches!(method, Method::GET | Method::HEAD) {
            if let Some(csrf_val) = csrf {
                if let Ok(val) = HeaderValue::from_str(&csrf_val) {
                    headers.insert("X-CSRF-Token", val);
                }
            }
        }

        let mut req = self.http.request(method, url).headers(headers);
        if let Some(payload) = body {
            req = req.header(CONTENT_TYPE, "application/json").json(payload);
        }
        Ok(req.send().await?)
    }

    pub async fn get_session(&self) -> Result<SessionResponse, ApiError> {
        let url = self.endpoint("/api/v1/session")?;
        let sess: SessionResponse = self
            .send_json::<SessionResponse, ()>(Method::GET, url, None)
            .await?;
        if let Ok(mut st) = self.auth.write() {
            st.csrf_token = sess.csrf.clone();
        }
        Ok(sess)
    }

    /// Masuk memakai username & kata sandi, lalu opsional menerbitkan token `bks_pat_` permanen.
    pub async fn login_and_mint_token(
        &self,
        username: &str,
        password: &str,
        device_name: &str,
    ) -> Result<(SessionResponse, Option<String>), ApiError> {
        #[derive(Serialize)]
        struct LoginBody<'a> {
            username: &'a str,
            password: &'a str,
        }
        let url = self.endpoint("/api/v1/session")?;
        let sess: SessionResponse = self
            .send_json(
                Method::POST,
                url,
                Some(&LoginBody {
                    username: username.trim(),
                    password,
                }),
            )
            .await?;
        if let Ok(mut st) = self.auth.write() {
            st.csrf_token = sess.csrf.clone();
        }

        // Terbitkan Bearer token bks_pat_ agar sesi selanjutnya tidak perlu menyimpan password.
        #[derive(Serialize)]
        struct TokenBody<'a> {
            name: &'a str,
            scopes: &'a str,
        }
        let tok_url = self.endpoint("/api/v1/me/tokens")?;
        let minted = self
            .send_json::<TokenCreatedResponse, _>(
                Method::POST,
                tok_url,
                Some(&TokenBody {
                    name: device_name,
                    scopes: "player",
                }),
            )
            .await
            .ok();

        let token_str = minted.map(|t| t.plain).filter(|s| !s.is_empty());
        if let Some(ref tok) = token_str {
            self.set_bearer_token(Some(tok.clone()));
        }
        Ok((sess, token_str))
    }

    pub async fn logout(&self) -> Result<(), ApiError> {
        let url = self.endpoint("/api/v1/session")?;
        let _ = self.send_raw::<()>(Method::DELETE, url, None).await;
        if let Ok(mut st) = self.auth.write() {
            st.bearer_token = None;
            st.csrf_token = None;
        }
        Ok(())
    }

    pub async fn list_albums(
        &self,
        scope: &str,
        query: &str,
        sort: &str,
        limit: u32,
        offset: u32,
    ) -> Result<AlbumsPage, ApiError> {
        let mut url = self.endpoint("/api/v1/library/albums")?;
        url.query_pairs_mut()
            .append_pair("scope", scope)
            .append_pair("q", query)
            .append_pair("sort", sort)
            .append_pair("limit", &limit.to_string())
            .append_pair("offset", &offset.to_string());
        self.send_json::<AlbumsPage, ()>(Method::GET, url, None)
            .await
    }

    /// Mengambil seluruh album sesuai filter dengan paginasi otomatis (tidak terpotong batas 200/halaman server).
    pub async fn list_all_albums(
        &self,
        scope: &str,
        query: &str,
        sort: &str,
    ) -> Result<AlbumsPage, ApiError> {
        let mut all_albums = Vec::new();
        let mut offset = 0u32;
        let limit = 200u32;
        let total = loop {
            let page = self.list_albums(scope, query, sort, limit, offset).await?;
            let got = page.albums.len();
            all_albums.extend(page.albums);
            if got == 0 || (all_albums.len() as i64) >= page.total || (got as u32) < limit {
                break page.total;
            }
            offset += got as u32;
        };
        let count = all_albums.len() as i64;
        Ok(AlbumsPage {
            total: total.max(count),
            limit: count,
            offset: 0,
            albums: all_albums,
        })
    }

    pub async fn list_artists(
        &self,
        scope: &str,
        query: &str,
        limit: u32,
    ) -> Result<ArtistsPage, ApiError> {
        let mut url = self.endpoint("/api/v1/library/artists")?;
        url.query_pairs_mut()
            .append_pair("scope", scope)
            .append_pair("q", query)
            .append_pair("limit", &limit.to_string());
        self.send_json::<ArtistsPage, ()>(Method::GET, url, None)
            .await
    }

    pub async fn list_tracks(
        &self,
        scope: &str,
        query: &str,
        artist: &str,
        album: &str,
        limit: u32,
        offset: u32,
    ) -> Result<TracksPage, ApiError> {
        let mut url = self.endpoint("/api/v1/library/tracks")?;
        {
            let mut qp = url.query_pairs_mut();
            qp.append_pair("scope", scope)
                .append_pair("limit", &limit.to_string())
                .append_pair("offset", &offset.to_string());
            if !query.is_empty() {
                qp.append_pair("q", query);
            }
            if !artist.is_empty() {
                qp.append_pair("artist", artist);
            }
            if !album.is_empty() {
                qp.append_pair("album", album);
            }
        }
        self.send_json::<TracksPage, ()>(Method::GET, url, None)
            .await
    }

    /// Mengambil seluruh track sesuai filter dengan paginasi otomatis (tidak terpotong batas halaman server).
    pub async fn list_all_tracks(
        &self,
        scope: &str,
        query: &str,
        artist: &str,
        album: &str,
    ) -> Result<TracksPage, ApiError> {
        let mut all_tracks = Vec::new();
        let mut offset = 0u32;
        let limit = 200u32;
        let total = loop {
            let page = self
                .list_tracks(scope, query, artist, album, limit, offset)
                .await?;
            let got = page.tracks.len();
            all_tracks.extend(page.tracks);
            if got == 0
                || (all_tracks.len() as i64) >= page.total
                || (got as u32) < limit
                || all_tracks.len() >= 5000
            {
                break page.total;
            }
            offset += got as u32;
        };
        let count = all_tracks.len() as i64;
        Ok(TracksPage {
            total: total.max(count),
            limit: count,
            offset: 0,
            tracks: all_tracks,
        })
    }

    pub async fn album_detail(
        &self,
        artist: &str,
        album: &str,
        scope: &str,
    ) -> Result<AlbumDetailResponse, ApiError> {
        let mut page = self.list_all_tracks(scope, "", artist, album).await?;
        // Fallback kompatibilitas server lama: track Vault/M4A tanpa tag album dikelompokkan
        // sebagai "Single / Tanpa Album" oleh /albums, tetapi /tracks?album=... mengembalikan kosong.
        if page.tracks.is_empty() && album.eq_ignore_ascii_case("Single / Tanpa Album") {
            let by_artist = self.list_all_tracks(scope, "", artist, "").await?;
            page.tracks = by_artist
                .tracks
                .into_iter()
                .filter(|t| t.album.trim().is_empty())
                .collect();
            page.total = page.tracks.len() as i64;
        }
        Ok(AlbumDetailResponse {
            artist: artist.to_string(),
            album: album.to_string(),
            total: page.total.max(page.tracks.len() as i64),
            tracks: page.tracks,
        })
    }

    pub async fn track_stream(&self, track_id: &str) -> Result<StreamResponse, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "library", "tracks", track_id, "stream"]);
        }
        self.send_json::<StreamResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn track_lyrics(&self, track_id: &str) -> Result<LyricsResponse, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "library", "tracks", track_id, "lyrics"]);
        }
        self.send_json::<LyricsResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn fetch_cover_bytes(&self, cover_hash: &str) -> Result<Vec<u8>, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "covers", cover_hash]);
        }
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(resp.bytes().await?.to_vec())
    }

    pub async fn list_playlists(&self) -> Result<PlaylistsResponse, ApiError> {
        let url = self.endpoint("/api/v1/playlists")?;
        self.send_json::<PlaylistsResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn get_playlist(&self, id: &str) -> Result<PlaylistDetailResponse, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "playlists", id]);
        }
        self.send_json::<PlaylistDetailResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn create_playlist(
        &self,
        name: &str,
        description: &str,
    ) -> Result<PlaylistSummary, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a str,
            description: &'a str,
        }
        let url = self.endpoint("/api/v1/playlists")?;
        let created: PlaylistCreatedResponse = self
            .send_json(
                Method::POST,
                url,
                Some(&Body {
                    name: name.trim(),
                    description: description.trim(),
                }),
            )
            .await?;
        Ok(created.playlist)
    }

    pub async fn update_playlist(
        &self,
        id: &str,
        name: &str,
        description: &str,
    ) -> Result<PlaylistSummary, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a str,
            description: &'a str,
        }
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "playlists", id]);
        }
        let updated: PlaylistCreatedResponse = self
            .send_json(
                Method::PATCH,
                url,
                Some(&Body {
                    name: name.trim(),
                    description: description.trim(),
                }),
            )
            .await?;
        Ok(updated.playlist)
    }

    pub async fn delete_playlist(&self, id: &str) -> Result<(), ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "playlists", id]);
        }
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn add_track_to_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<(), ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            track_id: &'a str,
        }
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "playlists", playlist_id, "tracks"]);
        }
        let resp = self
            .send_raw(Method::POST, url, Some(&Body { track_id }))
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        position: usize,
    ) -> Result<(), ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            let pos_str = position.to_string();
            segs.extend(["api", "v1", "playlists", playlist_id, "tracks", &pos_str]);
        }
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn list_favorites(&self) -> Result<FavoritesResponse, ApiError> {
        let url = self.endpoint("/api/v1/favorites")?;
        self.send_json::<FavoritesResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn set_favorite(&self, track_id: &str, active: bool) -> Result<(), ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "favorites", track_id]);
        }
        let method = if active { Method::PUT } else { Method::DELETE };
        let resp = self.send_raw::<()>(method, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn list_history(&self, limit: u32) -> Result<HistoryResponse, ApiError> {
        let mut url = self.endpoint("/api/v1/history")?;
        url.query_pairs_mut()
            .append_pair("limit", &limit.to_string());
        self.send_json::<HistoryResponse, ()>(Method::GET, url, None)
            .await
    }

    /// Mengambil statistik mendengar sepanjang waktu dari `GET /api/v1/me/stats`.
    /// Mengembalikan `Ok(None)` jika server belum menyediakan endpoint tersebut (HTTP 404/405).
    pub async fn get_me_stats(&self, limit: u32) -> Result<Option<ProfileStatsResponse>, ApiError> {
        let mut url = self.endpoint("/api/v1/me/stats")?;
        url.query_pairs_mut()
            .append_pair("limit", &limit.to_string());
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let body: ProfileStatsResponse = resp.json().await?;
        Ok(Some(body))
    }

    /// Mengambil statistik mendengarkan beserta deret grafik untuk periode
    /// `day` / `week` / `month` / `year` / `all` pada offset zona waktu lokal (menit).
    pub async fn get_me_stats_for_period(
        &self,
        limit: u32,
        period: &str,
        tz_offset_min: i32,
        tz_iana: Option<&str>,
    ) -> Result<Option<ProfileStatsResponse>, ApiError> {
        let mut url = self.endpoint("/api/v1/me/stats")?;
        {
            let mut qp = url.query_pairs_mut();
            qp.append_pair("limit", &limit.to_string())
                .append_pair("period", period)
                .append_pair("tz_offset", &tz_offset_min.clamp(-720, 840).to_string());
            if let Some(tz) = tz_iana.map(str::trim).filter(|s| !s.is_empty()) {
                qp.append_pair("tz", tz);
            }
        }
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let body: ProfileStatsResponse = resp.json().await?;
        Ok(Some(body))
    }

    pub async fn record_history(
        &self,
        track_id: &str,
        duration_played_ms: i64,
    ) -> Result<(), ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            track_id: &'a str,
            duration_played_ms: i64,
            source_client: &'a str,
        }
        let url = self.endpoint("/api/v1/history")?;
        let resp = self
            .send_raw(
                Method::POST,
                url,
                Some(&Body {
                    track_id,
                    duration_played_ms,
                    source_client: default_client_source(),
                }),
            )
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn vault_quota(&self) -> Result<VaultQuota, ApiError> {
        let url = self.endpoint("/api/v1/me/vault/quota")?;
        self.send_json::<VaultQuota, ()>(Method::GET, url, None)
            .await
    }

    /// Menghapus satu atau beberapa lagu Personal Vault (`POST /api/v1/me/vault/delete`).
    pub async fn delete_vault_tracks(
        &self,
        track_ids: &[String],
        delete_file: bool,
    ) -> Result<VaultDeleteResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            track_ids: &'a [String],
            delete_file: bool,
        }
        let url = self.endpoint("/api/v1/me/vault/delete")?;
        self.send_json(
            Method::POST,
            url,
            Some(&Body {
                track_ids,
                delete_file,
            }),
        )
        .await
    }

    /// Memperbarui metadata dasar lagu Personal Vault (`PATCH /api/v1/me/vault/tracks/{id}`).
    /// Mengembalikan `Ok(true)` jika tersinkron ke server, atau `Ok(false)` jika server
    /// belum menyediakan endpoint tersebut (HTTP 404/405).
    pub async fn update_vault_track_metadata(
        &self,
        track_id: &str,
        title: &str,
        artist: &str,
        album: &str,
        album_artist: Option<&str>,
        track_no: i32,
    ) -> Result<bool, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            title: &'a str,
            artist: &'a str,
            album: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            album_artist: Option<&'a str>,
            track_no: i32,
        }
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "me", "vault", "tracks", track_id]);
        }
        let resp = self
            .send_raw(
                Method::PATCH,
                url,
                Some(&Body {
                    title,
                    artist,
                    album,
                    album_artist,
                    track_no,
                }),
            )
            .await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(true);
        }
        if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
            return Ok(false);
        }
        Err(parse_http_error(resp, status).await)
    }

    /// Mengambil profil akun aktif (`GET /api/v1/me/profile`).
    pub async fn get_me_profile(&self) -> Result<UserInfo, ApiError> {
        let url = self.endpoint("/api/v1/me/profile")?;
        let resp: ProfileResponse = self
            .send_json::<ProfileResponse, ()>(Method::GET, url, None)
            .await?;
        Ok(resp.user)
    }

    /// Memeriksa validitas dan ketersediaan username baru (`GET /api/v1/me/username/check`).
    pub async fn check_username_availability(
        &self,
        username: &str,
    ) -> Result<UsernameCheckResponse, ApiError> {
        let mut url = self.endpoint("/api/v1/me/username/check")?;
        url.query_pairs_mut()
            .append_pair("username", username.trim());
        self.send_json::<UsernameCheckResponse, ()>(Method::GET, url, None)
            .await
    }

    /// Mengganti username akun aktif (`PATCH /api/v1/me/username`) dengan
    /// konfirmasi kata sandi saat ini. User ID acak tetap permanen.
    pub async fn change_username(
        &self,
        username: &str,
        current_password: &str,
    ) -> Result<UserInfo, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            username: &'a str,
            current_password: &'a str,
        }
        let url = self.endpoint("/api/v1/me/username")?;
        let resp: ProfileResponse = self
            .send_json(
                Method::PATCH,
                url,
                Some(&Body {
                    username: username.trim(),
                    current_password,
                }),
            )
            .await?;
        Ok(resp.user)
    }

    /// Memperbarui field profil yang diberikan (`PATCH /api/v1/me/profile`).
    pub async fn update_me_profile(
        &self,
        display_name: Option<&str>,
        bio: Option<&str>,
        email: Option<&str>,
    ) -> Result<UserInfo, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            display_name: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            bio: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            email: Option<&'a str>,
        }
        let url = self.endpoint("/api/v1/me/profile")?;
        let resp: ProfileResponse = self
            .send_json(
                Method::PATCH,
                url,
                Some(&Body {
                    display_name,
                    bio,
                    email,
                }),
            )
            .await?;
        Ok(resp.user)
    }

    /// Memperbarui field profil dan mengembalikan info apakah OTP verifikasi email dikirim.
    pub async fn update_me_profile_detailed(
        &self,
        display_name: Option<&str>,
        bio: Option<&str>,
        email: Option<&str>,
    ) -> Result<ProfileUpdateResponse, ApiError> {
        self.update_me_profile_with_password(display_name, bio, email, None)
            .await
    }

    /// Memperbarui field profil termasuk `current_password` opsional (wajib saat
    /// mengganti atau menghapus alamat email yang sudah terverifikasi).
    pub async fn update_me_profile_with_password(
        &self,
        display_name: Option<&str>,
        bio: Option<&str>,
        email: Option<&str>,
        current_password: Option<&str>,
    ) -> Result<ProfileUpdateResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            display_name: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            bio: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            email: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            current_password: Option<&'a str>,
        }
        let url = self.endpoint("/api/v1/me/profile")?;
        self.send_json(
            Method::PATCH,
            url,
            Some(&Body {
                display_name,
                bio,
                email,
                current_password: current_password.filter(|s| !s.is_empty()),
            }),
        )
        .await
    }

    /// Meminta kode OTP verifikasi untuk menautkan atau memverifikasi email akun.
    pub async fn request_email_bind(
        &self,
        email: Option<&str>,
    ) -> Result<EmailRequestResponse, ApiError> {
        self.request_email_bind_with_password(email, None).await
    }

    /// Meminta kode OTP verifikasi email termasuk `current_password` opsional
    /// (wajib saat mengganti alamat email yang sudah terverifikasi).
    pub async fn request_email_bind_with_password(
        &self,
        email: Option<&str>,
        current_password: Option<&str>,
    ) -> Result<EmailRequestResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            email: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            current_password: Option<&'a str>,
        }
        let url = self.endpoint("/api/v1/me/email/request")?;
        self.send_json(
            Method::POST,
            url,
            Some(&Body {
                email,
                current_password: current_password.filter(|s| !s.is_empty()),
            }),
        )
        .await
    }

    /// Mengonfirmasi OTP 6 digit untuk memindahkan `pending_email` menjadi email terverifikasi.
    pub async fn confirm_email_bind(&self, code: &str) -> Result<UserInfo, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            code: &'a str,
        }
        let url = self.endpoint("/api/v1/me/email/confirm")?;
        let resp: ProfileResponse = self
            .send_json(Method::POST, url, Some(&Body { code: code.trim() }))
            .await?;
        Ok(resp.user)
    }

    /// Membatalkan permintaan verifikasi/perubahan email yang tertunda.
    pub async fn cancel_pending_email(&self) -> Result<UserInfo, ApiError> {
        let url = self.endpoint("/api/v1/me/email/pending")?;
        let resp: ProfileResponse = self
            .send_json::<ProfileResponse, ()>(Method::DELETE, url, None)
            .await?;
        Ok(resp.user)
    }

    /// Meminta kode OTP konfirmasi ganti kata sandi ke email terverifikasi akun aktif.
    pub async fn request_password_change_code(&self) -> Result<PasswordCodeResponse, ApiError> {
        let url = self.endpoint("/api/v1/me/password/code")?;
        self.send_json(Method::POST, url, Some(&serde_json::json!({})))
            .await
    }

    /// Mengganti kata sandi akun aktif (`POST /api/v1/me/password`).
    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> Result<Option<String>, ApiError> {
        self.change_password_with_code(current_password, new_password, None)
            .await
    }

    pub async fn change_password_with_code(
        &self,
        current_password: &str,
        new_password: &str,
        code: Option<&str>,
    ) -> Result<Option<String>, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            current_password: &'a str,
            new_password: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            code: Option<&'a str>,
        }
        #[derive(serde::Deserialize, Default)]
        struct Resp {
            #[serde(default)]
            token: String,
        }
        let url = self.endpoint("/api/v1/me/password")?;
        let resp = self
            .send_raw(
                Method::POST,
                url,
                Some(&Body {
                    current_password,
                    new_password,
                    code: code.map(str::trim).filter(|s| !s.is_empty()),
                }),
            )
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let body: Resp = resp.json().await.unwrap_or_default();
        let trimmed = body.token.trim().to_string();
        if !trimmed.is_empty() {
            if let Ok(mut auth) = self.auth.write() {
                auth.bearer_token = Some(trimmed.clone());
            }
            return Ok(Some(trimmed));
        }
        Ok(None)
    }

    /// Mengajukan kode OTP reset kata sandi (endpoint publik anti-enumerasi).
    pub async fn request_password_reset(
        &self,
        email: &str,
    ) -> Result<PasswordResetRequestResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            email: &'a str,
        }
        let url = self.endpoint("/api/v1/password-reset/request")?;
        self.send_json(
            Method::POST,
            url,
            Some(&Body {
                email: email.trim(),
            }),
        )
        .await
    }

    /// Menyelesaikan reset kata sandi memakai kode OTP 6 digit.
    pub async fn confirm_password_reset(
        &self,
        email: &str,
        code: &str,
        new_password: &str,
    ) -> Result<(), ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            email: &'a str,
            code: &'a str,
            new_password: &'a str,
        }
        let url = self.endpoint("/api/v1/password-reset/confirm")?;
        let resp = self
            .send_raw(
                Method::POST,
                url,
                Some(&Body {
                    email: email.trim(),
                    code: code.trim(),
                    new_password,
                }),
            )
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    fn auth_header_map(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_LANGUAGE, accept_language_header());
        headers.insert("X-Banksal-Client", client_source_header());
        let (bearer, csrf) = self
            .auth
            .read()
            .map(|st| (st.bearer_token.clone(), st.csrf_token.clone()))
            .unwrap_or((None, None));
        if let Some(tok) = bearer {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        } else if let Some(csrf_val) = csrf {
            if let Ok(val) = HeaderValue::from_str(&csrf_val) {
                headers.insert("X-CSRF-Token", val);
            }
        }
        headers
    }

    /// Mengunggah avatar (raw bytes, maksimal 1 MiB) ke `PUT /api/v1/me/avatar`.
    pub async fn upload_avatar_bytes(&self, bytes: &[u8]) -> Result<UserInfo, ApiError> {
        let mime = if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
            "image/jpeg"
        } else if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
            "image/png"
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            "image/webp"
        } else {
            "application/octet-stream"
        };
        let url = self.endpoint("/api/v1/me/avatar")?;
        let mut headers = self.auth_header_map();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static(mime));
        let resp = self
            .http
            .request(Method::PUT, url)
            .headers(headers)
            .body(bytes.to_vec())
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let parsed: ProfileResponse = resp.json().await?;
        Ok(parsed.user)
    }

    /// Menghapus avatar akun (`DELETE /api/v1/me/avatar`).
    pub async fn delete_avatar(&self) -> Result<UserInfo, ApiError> {
        let url = self.endpoint("/api/v1/me/avatar")?;
        let resp: ProfileResponse = self
            .send_json::<ProfileResponse, ()>(Method::DELETE, url, None)
            .await?;
        Ok(resp.user)
    }

    /// Lists active server announcements; returns `Ok(None)` on HTTP 404/405 for older servers.
    pub async fn list_announcements(
        &self,
        platform: &str,
        since: Option<i64>,
    ) -> Result<Option<crate::announcements::AnnouncementsResponse>, ApiError> {
        let mut url = self.endpoint("/api/v1/announcements")?;
        {
            let mut qp = url.query_pairs_mut();
            let plat = platform.trim();
            if !plat.is_empty() {
                qp.append_pair("platform", plat);
            }
            if let Some(ts) = since.filter(|v| *v > 0) {
                qp.append_pair("since", &ts.to_string());
            }
        }
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let body: crate::announcements::AnnouncementsResponse = resp.json().await?;
        Ok(Some(body))
    }

    pub async fn mark_announcement_read(&self, id: i64) -> Result<(), ApiError> {
        let path = format!("/api/v1/announcements/{id}/read");
        let url = self.endpoint(&path)?;
        let resp = self.send_raw::<()>(Method::POST, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn dismiss_announcement(&self, id: i64) -> Result<(), ApiError> {
        let path = format!("/api/v1/announcements/{id}/dismiss");
        let url = self.endpoint(&path)?;
        let resp = self.send_raw::<()>(Method::POST, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub fn announcement_stream_url(&self, platform: &str) -> Result<Url, ApiError> {
        let mut url = self.endpoint("/api/v1/announcements/stream")?;
        let plat = platform.trim();
        if !plat.is_empty() {
            url.query_pairs_mut().append_pair("platform", plat);
        }
        Ok(url)
    }

    /// Mengunduh bytes avatar publik milik user (`GET /api/v1/users/{id}/avatar`).
    pub async fn fetch_user_avatar_bytes(
        &self,
        user_id: i64,
        version: &str,
    ) -> Result<Vec<u8>, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "users", &user_id.to_string(), "avatar"]);
        }
        if !version.trim().is_empty() {
            url.query_pairs_mut().append_pair("v", version.trim());
        }
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(resp.bytes().await?.to_vec())
    }

    /// Memperbarui visibilitas banyak track Personal Vault (`PATCH /api/v1/me/vault/visibility`).
    pub async fn update_vault_visibility(
        &self,
        track_ids: &[String],
        visibility: &str,
    ) -> Result<VaultVisibilityUpdateResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            track_ids: &'a [String],
            visibility: &'a str,
        }
        let url = self.endpoint("/api/v1/me/vault/visibility")?;
        self.send_json(
            Method::PATCH,
            url,
            Some(&Body {
                track_ids,
                visibility,
            }),
        )
        .await
    }

    /// Mengunggah berkas audio (.flac/.m4a/.alac) ke Personal Vault menggunakan protokol chunked 3-langkah:
    /// `POST /api/v1/me/vault/uploads` -> `PUT /api/v1/me/vault/uploads/{id}?offset=...` -> `POST .../complete`.
    pub async fn upload_vault_file_with_progress<F>(
        &self,
        file_path: &std::path::Path,
        filename: &str,
        on_progress: F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        self.upload_vault_file_with_progress_cancellable(
            file_path,
            filename,
            Arc::new(AtomicBool::new(false)),
            None,
            on_progress,
        )
        .await
    }

    /// Varian unggah Vault dengan dukungan pembatalan lokal maupun pembersihan sesi unggah di server.
    pub async fn upload_vault_file_with_progress_cancellable<F>(
        &self,
        file_path: &std::path::Path,
        filename: &str,
        cancel: Arc<AtomicBool>,
        active_upload_id: Option<Arc<RwLock<Option<String>>>>,
        on_progress: F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        self.upload_vault_file_with_progress_pausable(
            file_path,
            filename,
            Arc::new(AtomicBool::new(false)),
            cancel,
            active_upload_id,
            on_progress,
        )
        .await
    }

    pub async fn upload_vault_file_with_progress_pausable<F>(
        &self,
        file_path: &std::path::Path,
        filename: &str,
        pause: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
        active_upload_id: Option<Arc<RwLock<Option<String>>>>,
        mut on_progress: F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        let mut resume: Option<(String, u64)> = None;
        loop {
            match self
                .upload_vault_file_resumable(
                    file_path,
                    filename,
                    resume.clone(),
                    pause.clone(),
                    cancel.clone(),
                    active_upload_id.clone(),
                    &mut on_progress,
                )
                .await?
            {
                UploadOutcome::Completed(_) => return Ok(()),
                UploadOutcome::Paused {
                    upload_id, offset, ..
                } => {
                    resume = if upload_id.is_empty() {
                        None
                    } else {
                        Some((upload_id, offset))
                    };
                    while pause.load(Ordering::SeqCst) && !cancel.load(Ordering::SeqCst) {
                        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                    }
                    if cancel.load(Ordering::SeqCst) {
                        if let Some((uid, _)) = resume.take() {
                            self.cancel_vault_upload_logged(&uid).await;
                        }
                        return Err(ApiError::InvalidUrl("CANCELLED".into()));
                    }
                }
            }
        }
    }

    pub async fn upload_vault_file_resumable<F>(
        &self,
        file_path: &std::path::Path,
        filename: &str,
        resume: Option<(String, u64)>,
        pause: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
        active_upload_id: Option<Arc<RwLock<Option<String>>>>,
        on_progress: &mut F,
    ) -> Result<UploadOutcome, ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        self.upload_vault_file_resumable_to(
            file_path,
            filename,
            None,
            resume,
            pause,
            cancel,
            active_upload_id,
            on_progress,
        )
        .await
    }

    pub async fn upload_vault_file_resumable_to<F>(
        &self,
        file_path: &std::path::Path,
        filename: &str,
        storage_id: Option<&str>,
        resume: Option<(String, u64)>,
        pause: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
        active_upload_id: Option<Arc<RwLock<Option<String>>>>,
        on_progress: &mut F,
    ) -> Result<UploadOutcome, ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        use std::io::{Read, Seek, SeekFrom};

        let target_storage_id = storage_id.map(str::trim).filter(|s| !s.is_empty());

        if cancel.load(Ordering::SeqCst) {
            if let Some((uid, _)) = resume {
                self.cancel_vault_upload_logged(&uid).await;
            }
            return Err(ApiError::InvalidUrl("CANCELLED".into()));
        }

        let meta = std::fs::metadata(file_path)
            .map_err(|e| ApiError::InvalidUrl(format!("Gagal membaca berkas lokal: {e}")))?;
        let total_size = meta.len();
        if total_size == 0 {
            return Err(ApiError::InvalidUrl("Berkas audio kosong (0 byte).".into()));
        }

        let mut resumed = resume.is_some();
        let (mut upload_id, mut offset, mut server_chunk) = match resume {
            Some((id, off)) if !id.trim().is_empty() && off < total_size => {
                (id, off, 1024 * 1024usize)
            }
            Some((id, _off)) if !id.trim().is_empty() => (id, total_size, 1024 * 1024usize),
            _ => {
                let init_url = self.endpoint("/api/v1/me/vault/uploads")?;
                let init_resp: UploadInitResp = self
                    .send_json(
                        Method::POST,
                        init_url,
                        Some(&UploadInitBody {
                            filename,
                            size_bytes: total_size,
                            storage_id: target_storage_id,
                            auto_organize: true,
                        }),
                    )
                    .await?;
                resumed = false;
                let sc = if init_resp.chunk_size > 0 {
                    init_resp.chunk_size
                } else {
                    1024 * 1024
                };
                (init_resp.upload_id, 0u64, sc)
            }
        };

        if let Some(ref slot) = active_upload_id {
            if let Ok(mut g) = slot.write() {
                *g = Some(upload_id.clone());
            }
        }
        let clear_active = || {
            if let Some(ref slot) = active_upload_id {
                if let Ok(mut g) = slot.write() {
                    *g = None;
                }
            }
        };

        if cancel.load(Ordering::SeqCst) {
            self.cancel_vault_upload_logged(&upload_id).await;
            clear_active();
            return Err(ApiError::InvalidUrl("CANCELLED".into()));
        }

        if pause.load(Ordering::SeqCst) {
            clear_active();
            if offset == 0 {
                // Free the server upload slot when nothing has been transferred yet.
                self.cancel_vault_upload_logged(&upload_id).await;
                on_progress(0, total_size, "paused");
                return Ok(UploadOutcome::Paused {
                    upload_id: String::new(),
                    offset: 0,
                    total_size,
                });
            }
            on_progress(offset, total_size, "paused");
            return Ok(UploadOutcome::Paused {
                upload_id,
                offset,
                total_size,
            });
        }

        // 4 MiB chunks balance upload throughput over WAN/tunnels with responsive pause.
        let mut chunk_size = server_chunk.clamp(256 * 1024, 4 * 1024 * 1024);

        let mut file = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(e) => {
                self.cancel_vault_upload_logged(&upload_id).await;
                clear_active();
                return Err(ApiError::InvalidUrl(format!(
                    "Gagal membuka berkas untuk unggah: {e}"
                )));
            }
        };
        if offset > 0 {
            if let Err(e) = file.seek(SeekFrom::Start(offset)) {
                self.cancel_vault_upload_logged(&upload_id).await;
                clear_active();
                return Err(ApiError::InvalidUrl(format!(
                    "Gagal membaca posisi unggah berkas: {e}"
                )));
            }
        }
        let mut buf = vec![0u8; chunk_size];
        let mut force_fresh_conn = false;
        let upload_started = std::time::Instant::now();
        let mut transferred_bytes = 0u64;
        let mut had_slow_chunk = false;
        let mut had_retry = false;
        on_progress(offset, total_size, "uploading");

        while offset < total_size {
            if cancel.load(Ordering::SeqCst) {
                self.cancel_vault_upload_logged(&upload_id).await;
                clear_active();
                return Err(ApiError::InvalidUrl("CANCELLED".into()));
            }
            if pause.load(Ordering::SeqCst) {
                clear_active();
                if offset == 0 {
                    self.cancel_vault_upload_logged(&upload_id).await;
                    on_progress(0, total_size, "paused");
                    return Ok(UploadOutcome::Paused {
                        upload_id: String::new(),
                        offset: 0,
                        total_size,
                    });
                }
                on_progress(offset, total_size, "paused");
                return Ok(UploadOutcome::Paused {
                    upload_id,
                    offset,
                    total_size,
                });
            }
            let mut filled = 0usize;
            let want = ((total_size - offset) as usize).min(chunk_size);
            while filled < want {
                let n = match file.read(&mut buf[filled..want]) {
                    Ok(n) => n,
                    Err(e) => {
                        self.cancel_vault_upload_logged(&upload_id).await;
                        clear_active();
                        return Err(ApiError::InvalidUrl(format!(
                            "Gagal membaca chunk berkas: {e}"
                        )));
                    }
                };
                if n == 0 {
                    break;
                }
                filled += n;
            }
            if filled == 0 {
                break;
            }

            let mut chunk_url = self.base_url.clone();
            {
                let mut segs = chunk_url
                    .path_segments_mut()
                    .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
                segs.extend(["api", "v1", "me", "vault", "uploads", &upload_id]);
            }
            chunk_url
                .query_pairs_mut()
                .append_pair("offset", &offset.to_string());

            let chunk_bytes = buf[..filled].to_vec();
            let mut last_err: Option<ApiError> = None;
            let mut restart_fresh = false;
            let mut advanced_offset: Option<u64> = None;
            let mut paused_now = false;
            let mut attempt = 0usize;
            let mut busy_retries = 0usize;
            while attempt < 3 {
                if cancel.load(Ordering::SeqCst) {
                    self.cancel_vault_upload_logged(&upload_id).await;
                    clear_active();
                    return Err(ApiError::InvalidUrl("CANCELLED".into()));
                }
                if pause.load(Ordering::SeqCst) {
                    paused_now = true;
                    break;
                }
                let mut headers = HeaderMap::new();
                headers.insert(ACCEPT_LANGUAGE, accept_language_header());
                headers.insert("X-Banksal-Client", client_source_header());
                headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/octet-stream"),
                );
                let use_fresh = force_fresh_conn;
                if use_fresh {
                    headers.insert(
                        reqwest::header::CONNECTION,
                        HeaderValue::from_static("close"),
                    );
                    force_fresh_conn = false;
                }
                if let Some(tok) = self.bearer_token() {
                    if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                        headers.insert(AUTHORIZATION, val);
                    }
                }
                let chunk_started = std::time::Instant::now();
                let total_chunk = chunk_bytes.len();
                headers.insert(CONTENT_LENGTH, HeaderValue::from(total_chunk as u64));
                let sent_atomic = Arc::new(AtomicU64::new(0));
                let sent_reader = sent_atomic.clone();
                let stream = futures_util::stream::unfold(
                    (chunk_bytes.clone(), 0usize),
                    move |(data, pos)| {
                        let sent_reader = sent_reader.clone();
                        async move {
                            if pos >= data.len() {
                                return None;
                            }
                            let end = (pos + 256 * 1024).min(data.len());
                            let slice = data[pos..end].to_vec();
                            sent_reader.store(end as u64, Ordering::Relaxed);
                            Some((Ok::<Vec<u8>, std::io::Error>(slice), (data, end)))
                        }
                    },
                );
                let client = if use_fresh {
                    &self.upload_http_fresh
                } else {
                    &self.upload_http
                };
                let send_fut = client
                    .put(chunk_url.clone())
                    .headers(headers)
                    .body(reqwest::Body::wrap_stream(stream))
                    .send();
                tokio::pin!(send_fut);
                let mut tick = tokio::time::interval(Duration::from_millis(120));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                tick.tick().await;
                let mut aborted_by_cancel = false;
                let mut aborted_by_pause = false;
                let res = loop {
                    tokio::select! {
                        r = &mut send_fut => break Some(r),
                        _ = tick.tick() => {
                            if cancel.load(Ordering::SeqCst) {
                                aborted_by_cancel = true;
                                break None;
                            }
                            if pause.load(Ordering::SeqCst) {
                                aborted_by_pause = true;
                                break None;
                            }
                            let partial = sent_atomic.load(Ordering::Relaxed).min(total_chunk as u64);
                            if partial > 0 {
                                on_progress(offset + partial, total_size, "uploading");
                            }
                        }
                    }
                };
                if aborted_by_cancel || cancel.load(Ordering::SeqCst) {
                    self.cancel_vault_upload_logged(&upload_id).await;
                    clear_active();
                    return Err(ApiError::InvalidUrl("CANCELLED".into()));
                }
                if aborted_by_pause {
                    paused_now = true;
                    break;
                }
                let Some(res) = res else {
                    self.cancel_vault_upload_logged(&upload_id).await;
                    clear_active();
                    return Err(ApiError::InvalidUrl("CANCELLED".into()));
                };
                let mut wait_ms = 500 * (attempt as u64 + 1);
                let mut is_busy_retry = false;
                match res {
                    Ok(resp) => {
                        let status = resp.status();
                        if status.is_success() {
                            if filled >= 512 * 1024 {
                                let secs = chunk_started.elapsed().as_secs_f64().max(0.05);
                                if (filled as f64 / secs) < 400.0 * 1024.0 {
                                    force_fresh_conn = true;
                                    had_slow_chunk = true;
                                }
                            }
                            last_err = None;
                            break;
                        }
                        if resumed && status == StatusCode::NOT_FOUND {
                            restart_fresh = true;
                            break;
                        }
                        if status == StatusCode::CONFLICT {
                            let text = resp.text().await.unwrap_or_default();
                            let val = serde_json::from_str::<serde_json::Value>(&text).ok();
                            let code = val
                                .as_ref()
                                .and_then(|v| v.get("error"))
                                .and_then(|v| v.as_str())
                                .unwrap_or_default();
                            if code == "offset mismatch" {
                                if let Some(recv) = val
                                    .as_ref()
                                    .and_then(|v| v.get("received"))
                                    .and_then(|v| v.as_u64())
                                {
                                    if recv <= total_size && recv != offset {
                                        advanced_offset = Some(recv);
                                        last_err = None;
                                        break;
                                    }
                                }
                            }
                            let msg = val
                                .as_ref()
                                .and_then(|v| v.get("detail").or_else(|| v.get("error")))
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                                .unwrap_or("409 Conflict")
                                .to_string();
                            last_err = Some(ApiError::Http {
                                status,
                                code: if code.is_empty() {
                                    None
                                } else {
                                    Some(code.to_string())
                                },
                                message: msg,
                                retry_after: None,
                            });
                            if code != "upload busy" {
                                break;
                            }
                            if busy_retries >= 8 {
                                break;
                            }
                            busy_retries += 1;
                            is_busy_retry = true;
                            wait_ms = (500 * busy_retries as u64).min(1500);
                        } else {
                            last_err = Some(parse_http_error(resp, status).await);
                            if status.is_client_error() && status != StatusCode::REQUEST_TIMEOUT {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        last_err = Some(ApiError::Network(e));
                    }
                }
                if !is_busy_retry {
                    attempt += 1;
                }
                if is_busy_retry || attempt < 3 {
                    had_retry = true;
                    on_progress(offset, total_size, "uploading");
                    let mut waited = 0u64;
                    while waited < wait_ms {
                        if cancel.load(Ordering::SeqCst) {
                            self.cancel_vault_upload_logged(&upload_id).await;
                            clear_active();
                            return Err(ApiError::InvalidUrl("CANCELLED".into()));
                        }
                        if pause.load(Ordering::SeqCst) {
                            paused_now = true;
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        waited += 100;
                    }
                    if paused_now {
                        break;
                    }
                }
            }

            if paused_now {
                clear_active();
                if offset == 0 {
                    self.cancel_vault_upload_logged(&upload_id).await;
                    on_progress(0, total_size, "paused");
                    return Ok(UploadOutcome::Paused {
                        upload_id: String::new(),
                        offset: 0,
                        total_size,
                    });
                }
                on_progress(offset, total_size, "paused");
                return Ok(UploadOutcome::Paused {
                    upload_id,
                    offset,
                    total_size,
                });
            }

            if let Some(recv) = advanced_offset {
                had_retry = true;
                offset = recv;
                file.seek(SeekFrom::Start(offset))
                    .map_err(|e| ApiError::InvalidUrl(format!("Gagal melanjutkan posisi berkas: {e}")))?;
                on_progress(offset, total_size, "uploading");
                continue;
            }

            if restart_fresh {
                // Server expired the paused session; restart cleanly from offset 0 once.
                had_retry = true;
                resumed = false;
                let init_url = self.endpoint("/api/v1/me/vault/uploads")?;
                let init_resp: UploadInitResp = self
                    .send_json(
                        Method::POST,
                        init_url,
                        Some(&UploadInitBody {
                            filename,
                            size_bytes: total_size,
                            storage_id: target_storage_id,
                            auto_organize: true,
                        }),
                    )
                    .await?;
                upload_id = init_resp.upload_id;
                if let Some(ref slot) = active_upload_id {
                    if let Ok(mut g) = slot.write() {
                        *g = Some(upload_id.clone());
                    }
                }
                server_chunk = if init_resp.chunk_size > 0 {
                    init_resp.chunk_size
                } else {
                    1024 * 1024
                };
                chunk_size = server_chunk.clamp(256 * 1024, 4 * 1024 * 1024);
                buf.resize(chunk_size, 0);
                offset = 0;
                file.seek(SeekFrom::Start(0))
                    .map_err(|e| ApiError::InvalidUrl(format!("Gagal mengulang berkas: {e}")))?;
                on_progress(0, total_size, "uploading");
                continue;
            }

            if let Some(err) = last_err {
                let keep_for_busy = matches!(
                    &err,
                    ApiError::Http {
                        status: StatusCode::CONFLICT,
                        code: Some(c),
                        ..
                    } if c == "upload busy"
                );
                if !keep_for_busy {
                    self.cancel_vault_upload_logged(&upload_id).await;
                }
                clear_active();
                return Err(err);
            }

            offset += filled as u64;
            transferred_bytes += filled as u64;
            on_progress(offset, total_size, "uploading");
            if pause.load(Ordering::SeqCst) && offset < total_size && !cancel.load(Ordering::SeqCst) {
                clear_active();
                on_progress(offset, total_size, "paused");
                return Ok(UploadOutcome::Paused {
                    upload_id,
                    offset,
                    total_size,
                });
            }
        }

        if cancel.load(Ordering::SeqCst) {
            self.cancel_vault_upload_logged(&upload_id).await;
            clear_active();
            return Err(ApiError::InvalidUrl("CANCELLED".into()));
        }

        on_progress(total_size, total_size, "processing");
        let mut complete_url = self.base_url.clone();
        {
            let mut segs = complete_url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend([
                "api",
                "v1",
                "me",
                "vault",
                "uploads",
                &upload_id,
                "complete",
            ]);
        }
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_LANGUAGE, accept_language_header());
        headers.insert("X-Banksal-Client", client_source_header());
        headers.insert(reqwest::header::CONNECTION, HeaderValue::from_static("close"));
        if let Some(tok) = self.bearer_token() {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        }
        let resp = match self
            .upload_http
            .post(complete_url)
            .headers(headers)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                self.cancel_vault_upload_logged(&upload_id).await;
                clear_active();
                return Err(ApiError::Network(e));
            }
        };
        let status = resp.status();
        if !status.is_success() {
            self.cancel_vault_upload_logged(&upload_id).await;
            clear_active();
            return Err(parse_http_error(resp, status).await);
        }
        clear_active();
        let elapsed_secs = upload_started.elapsed().as_secs_f64().max(0.05);
        let avg_bps = (transferred_bytes as f64 / elapsed_secs) as u64;
        Ok(UploadOutcome::Completed(UploadSummary {
            avg_bps,
            had_slow_chunk,
            had_retry,
        }))
    }

    pub async fn cancel_vault_upload_logged(&self, upload_id: &str) {
        if let Err(err) = self.cancel_vault_upload(upload_id).await {
            tracing::warn!("failed to cancel vault upload session {upload_id}: {err}");
        }
    }

    pub async fn cancel_vault_upload(&self, upload_id: &str) -> Result<(), ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "me", "vault", "uploads", upload_id]);
        }
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    /// Mengunduh byte audio penuh untuk penyimpanan offline dengan streaming chunk + otomatis resume via HTTP Range.
    pub async fn download_stream_bytes(
        &self,
        stream: &StreamResponse,
    ) -> Result<Vec<u8>, ApiError> {
        self.download_stream_bytes_with_progress(stream, |_, _| {})
            .await
    }

    /// Varian streaming unduhan audio yang melaporkan progres `(downloaded_bytes, total_bytes)` setiap chunk.
    pub async fn download_stream_bytes_with_progress<F>(
        &self,
        stream: &StreamResponse,
        mut on_progress: F,
    ) -> Result<Vec<u8>, ApiError>
    where
        F: FnMut(u64, u64),
    {
        let full_url = self.resolve_asset_url(&stream.url);
        let parsed = Url::parse(&full_url).map_err(|e| ApiError::InvalidUrl(e.to_string()))?;

        let mut buf: Vec<u8> = Vec::new();
        let mut expected_total: Option<usize> = None;
        const MAX_ERROR_RETRIES: usize = 5;
        const MAX_CHUNKS: usize = 512;
        let mut err_attempts: usize = 0;

        for _ in 0..MAX_CHUNKS {
            let mut headers = HeaderMap::new();
            headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
            if !stream.direct && self.is_same_origin(&full_url) {
                headers.insert("X-Banksal-Client", client_source_header());
            }
            if let Some(tok) = self.stream_auth_header(stream) {
                headers.insert(ACCEPT_LANGUAGE, accept_language_header());
                if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                    headers.insert(AUTHORIZATION, val);
                }
            }
            // Always send Range so edge workers requiring Range accept the initial fetch.
            if let Ok(val) = HeaderValue::from_str(&format!("bytes={}-", buf.len())) {
                headers.insert(RANGE, val);
            }

            let resp_res = self
                .download_http
                .get(parsed.clone())
                .headers(headers)
                .send()
                .await;
            let mut resp = match resp_res {
                Ok(r) => r,
                Err(e) => {
                    err_attempts += 1;
                    if err_attempts < MAX_ERROR_RETRIES {
                        tokio::time::sleep(Duration::from_millis(400 * (err_attempts as u64))).await;
                        continue;
                    }
                    return Err(ApiError::Network(e));
                }
            };

            let status = resp.status();
            if status == StatusCode::RANGE_NOT_SATISFIABLE && !buf.is_empty() {
                let done = buf.len() as u64;
                on_progress(done, expected_total.map(|t| t as u64).unwrap_or(done));
                return Ok(buf);
            }
            if !status.is_success() {
                return Err(parse_http_error(resp, status).await);
            }

            if status == StatusCode::OK {
                buf.clear();
                if let Some(cl) = resp.content_length().and_then(|v| usize::try_from(v).ok()) {
                    expected_total = Some(cl);
                    if cl <= 256 * 1024 * 1024 {
                        buf.reserve(cl);
                    }
                }
            } else if status == StatusCode::PARTIAL_CONTENT && expected_total.is_none() {
                if let Some(total) = resp
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.rsplit('/').next())
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    expected_total = Some(total);
                }
            }

            let prev_len = buf.len();
            let total_u64 = expected_total.map(|t| t as u64).unwrap_or(0);
            on_progress(prev_len as u64, total_u64);

            let mut chunk_err: Option<reqwest::Error> = None;
            loop {
                match resp.chunk().await {
                    Ok(Some(chunk)) => {
                        buf.extend_from_slice(&chunk);
                        on_progress(
                            buf.len() as u64,
                            expected_total.map(|t| t as u64).unwrap_or(0),
                        );
                    }
                    Ok(None) => break,
                    Err(e) => {
                        chunk_err = Some(e);
                        break;
                    }
                }
            }

            if let Some(err) = chunk_err {
                err_attempts += 1;
                if err_attempts < MAX_ERROR_RETRIES {
                    tokio::time::sleep(Duration::from_millis(500 * (err_attempts as u64))).await;
                    continue;
                }
                return Err(ApiError::Network(err));
            }

            if let Some(total) = expected_total {
                if buf.len() < total {
                    // Forward progress on a clamped 206 chunk should not burn error retries.
                    if status == StatusCode::PARTIAL_CONTENT && buf.len() > prev_len {
                        err_attempts = 0;
                        continue;
                    }
                    err_attempts += 1;
                    if err_attempts < MAX_ERROR_RETRIES {
                        tokio::time::sleep(Duration::from_millis(400 * (err_attempts as u64))).await;
                        continue;
                    }
                }
            }

            let final_len = buf.len() as u64;
            on_progress(
                final_len,
                expected_total.map(|t| t as u64).unwrap_or(final_len),
            );
            return Ok(buf);
        }

        let final_len = buf.len() as u64;
        if let Some(total) = expected_total {
            if buf.len() < total {
                return Err(ApiError::InvalidUrl("Unduhan terputus sebelum berkas lengkap.".into()));
            }
        }
        on_progress(
            final_len,
            expected_total.map(|t| t as u64).unwrap_or(final_len),
        );
        Ok(buf)
    }

    // ── Billing Multi-Provider (QRIS Mandiri + Mayar V2) ────────────────────

    pub async fn billing_plans(&self) -> Result<BillingPlansResponse, ApiError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?
            .extend(["api", "v1", "billing", "plans"]);
        self.send_json::<BillingPlansResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn billing_channels(&self) -> Result<BillingChannelsResponse, ApiError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?
            .extend(["api", "v1", "billing", "channels"]);
        self.send_json::<BillingChannelsResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn billing_subscription(&self) -> Result<BillingSubscriptionResponse, ApiError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?
            .extend(["api", "v1", "billing", "subscription"]);
        self.send_json::<BillingSubscriptionResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn billing_checkout(
        &self,
        input: &BillingCheckoutInput,
    ) -> Result<BillingOrder, ApiError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?
            .extend(["api", "v1", "billing", "checkout"]);
        let resp = self
            .send_json::<BillingOrderResponse, BillingCheckoutInput>(
                Method::POST,
                url,
                Some(input),
            )
            .await?;
        Ok(resp.order)
    }

    pub async fn billing_orders(&self) -> Result<Vec<BillingOrder>, ApiError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?
            .extend(["api", "v1", "billing", "orders"]);
        let resp = self
            .send_json::<BillingOrdersResponse, ()>(Method::GET, url, None)
            .await?;
        Ok(resp.orders)
    }

    pub async fn billing_order(&self, order_id: &str) -> Result<BillingOrder, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "billing", "orders", order_id]);
        }
        let resp = self.send_raw::<()>(Method::GET, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        let parsed = resp
            .json::<BillingOrderResponse>()
            .await
            .map_err(ApiError::Network)?;
        Ok(parsed.order)
    }

    pub async fn billing_confirm(
        &self,
        order_id: &str,
        payer_note: &str,
    ) -> Result<BillingOrder, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "billing", "orders", order_id, "confirm"]);
        }
        let body = BillingConfirmInput {
            payer_note: payer_note.trim().to_string(),
        };
        let resp = self
            .send_json::<BillingOrderResponse, BillingConfirmInput>(Method::POST, url, Some(&body))
            .await?;
        Ok(resp.order)
    }

    pub async fn billing_cancel(&self, order_id: &str) -> Result<BillingOrder, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "billing", "orders", order_id, "cancel"]);
        }
        let empty = serde_json::json!({});
        let resp = self
            .send_json::<BillingOrderResponse, serde_json::Value>(Method::POST, url, Some(&empty))
            .await?;
        Ok(resp.order)
    }
}

async fn parse_http_error(resp: Response, status: StatusCode) -> ApiError {
    let retry_after = resp
        .headers()
        .get("Retry-After")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    let text = resp.text().await.unwrap_or_default();
    let parsed = serde_json::from_str::<ApiErrorBody>(&text).ok();
    let code = parsed
        .as_ref()
        .map(|b| b.error.trim().to_string())
        .filter(|s| !s.is_empty());
    let message = parsed
        .map(|b| b.detail.filter(|d| !d.is_empty()).unwrap_or(b.error))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| status.to_string());
    ApiError::Http {
        status,
        code,
        message,
        retry_after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn api_error_user_message_hides_http_codes() {
        let conflict = ApiError::Http {
            status: StatusCode::CONFLICT,
            code: Some("email_taken".into()),
            message: "Email sudah diverifikasi oleh akun lain.".into(),
            retry_after: None,
        };
        let en_msg = conflict.user_message(true);
        assert!(!en_msg.contains("409") && !en_msg.contains("Conflict"));
        assert!(en_msg.to_lowercase().contains("email"));

        let unauth = ApiError::Http {
            status: StatusCode::UNAUTHORIZED,
            code: Some("invalid credentials".into()),
            message: "invalid credentials".into(),
            retry_after: None,
        };
        assert_eq!(unauth.user_message(true), "Incorrect username or password.");
        assert_eq!(
            unauth.user_message(false),
            "Username atau kata sandi salah."
        );

        let rate = ApiError::Http {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: Some("too many attempts".into()),
            message: "too many attempts".into(),
            retry_after: Some(120),
        };
        assert!(rate.user_message(true).contains("2 min"));
    }

    #[tokio::test]
    async fn client_sends_bearer_token_and_parses_albums() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req_text.contains("GET /api/v1/library/albums?scope=all"));
            assert!(req_text.contains("authorization: Bearer bks_pat_demo123"));

            let body = r#"{"albums":[{"album":"AM","artist":"Arctic Monkeys","track_count":12,"duration_ms":2500000,"scope":"global"}],"total":1,"limit":40,"offset":0}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        });

        let client = BanksalClient::new(
            &format!("http://{addr}"),
            Some("bks_pat_demo123".to_string()),
        )
        .unwrap();
        let page = client
            .list_albums("all", "", "recent", 40, 0)
            .await
            .unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.albums[0].album, "AM");
        assert_eq!(page.albums[0].artist, "Arctic Monkeys");
    }

    #[tokio::test]
    async fn client_album_detail_queries_library_tracks() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(req_text.contains("GET /api/v1/library/tracks?"));
            assert!(req_text.contains("artist=Billie+Eilish"));
            assert!(req_text.contains("album=Happier+Than+Ever"));

            let body = r#"{"tracks":[{"id":"trk-1","title":"Getting Older","artist":"Billie Eilish","album":"Happier Than Ever","duration_ms":244000,"codec":"flac","sample_rate":44100,"bit_depth":24,"scope":"global"}],"total":1,"limit":200,"offset":0}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        });

        let client = BanksalClient::new(
            &format!("http://{addr}"),
            Some("bks_pat_demo123".to_string()),
        )
        .unwrap();
        let detail = client
            .album_detail("Billie Eilish", "Happier Than Ever", "all")
            .await
            .unwrap();
        assert_eq!(detail.total, 1);
        assert_eq!(detail.tracks[0].title, "Getting Older");
    }

    #[tokio::test]
    async fn client_login_mints_plain_bearer_token() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            // 1. POST /api/v1/session
            let (mut sock1, _) = listener.accept().await.unwrap();
            let mut buf1 = [0u8; 2048];
            let n1 = sock1.read(&mut buf1).await.unwrap();
            assert!(String::from_utf8_lossy(&buf1[..n1]).contains("POST /api/v1/session"));
            let b1 = r#"{"authenticated":true,"csrf":"csrf-1","user":{"id":1,"username":"owner","tier":"vvip"}}"#;
            let r1 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nSet-Cookie: banksal=abc; Path=/\r\nContent-Length: {}\r\n\r\n{}",
                b1.len(),
                b1
            );
            sock1.write_all(r1.as_bytes()).await.unwrap();
            drop(sock1);

            // 2. POST /api/v1/me/tokens
            let (mut sock2, _) = listener.accept().await.unwrap();
            let mut buf2 = [0u8; 2048];
            let n2 = sock2.read(&mut buf2).await.unwrap();
            let req2 = String::from_utf8_lossy(&buf2[..n2]).to_string();
            assert!(req2.contains("POST /api/v1/me/tokens"));
            assert!(req2.to_ascii_lowercase().contains("x-csrf-token: csrf-1"));
            let b2 = r#"{"token":{"id":"tok-1","name":"BANKSAL Desktop","scopes":"player"},"plain":"bks_pat_minted_ok"}"#;
            let r2 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                b2.len(),
                b2
            );
            sock2.write_all(r2.as_bytes()).await.unwrap();
        });

        let client = BanksalClient::new(&format!("http://{addr}"), None).unwrap();
        let (sess, tok) = client
            .login_and_mint_token("owner", "secret", "BANKSAL Desktop")
            .await
            .unwrap();
        assert!(sess.authenticated);
        assert_eq!(tok.as_deref(), Some("bks_pat_minted_ok"));
        assert_eq!(client.bearer_token().as_deref(), Some("bks_pat_minted_ok"));
    }

    #[test]
    fn stream_auth_header_only_for_proxy_streams() {
        let client = BanksalClient::new(
            "https://api.banksal.example",
            Some("bks_pat_demo123".to_string()),
        )
        .unwrap();
        let direct = StreamResponse {
            url: "https://r2.example/audio.flac?X-Amz-Signature=abc".to_string(),
            direct: true,
            ..Default::default()
        };
        let proxy = StreamResponse {
            url: "/api/v1/library/tracks/trk-1/media".to_string(),
            direct: false,
            ..Default::default()
        };

        let worker = StreamResponse {
            url: "https://stream.banksal.my.id/stream?key=global/a.flac&sig=abc".to_string(),
            direct: false,
            ..Default::default()
        };
        let same_origin_proxy = StreamResponse {
            url: "https://api.banksal.example/api/v1/library/tracks/trk-1/media".to_string(),
            direct: false,
            ..Default::default()
        };

        let proto_rel_worker = StreamResponse {
            url: "//stream.banksal.my.id/stream?key=global/a.flac&sig=abc".to_string(),
            direct: false,
            ..Default::default()
        };
        let rel_no_slash = StreamResponse {
            url: "api/v1/library/tracks/trk-1/media".to_string(),
            direct: false,
            ..Default::default()
        };

        assert_eq!(client.stream_auth_header(&direct), None);
        assert_eq!(client.stream_auth_header(&worker), None);
        assert_eq!(client.stream_auth_header(&proto_rel_worker), None);
        assert_eq!(
            client.stream_auth_header(&proxy).as_deref(),
            Some("bks_pat_demo123")
        );
        assert_eq!(
            client.stream_auth_header(&same_origin_proxy).as_deref(),
            Some("bks_pat_demo123")
        );
        assert_eq!(
            client.stream_auth_header(&rel_no_slash).as_deref(),
            Some("bks_pat_demo123")
        );
    }

    #[tokio::test]
    async fn download_stream_resumes_after_truncated_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let full_payload = b"fLaC_PART1_AUDIO_DATA_PART2_FINISH".to_vec();
        let split_at = 14usize;
        let payload_clone = full_payload.clone();

        tokio::spawn(async move {
            // Attempt 1: send Content-Length = full len, but close early after split_at bytes
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut b1 = [0u8; 2048];
            let _ = s1.read(&mut b1).await.unwrap();
            let hdr1 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: audio/flac\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload_clone.len()
            );
            s1.write_all(hdr1.as_bytes()).await.unwrap();
            s1.write_all(&payload_clone[..split_at]).await.unwrap();
            drop(s1);

            // Attempt 2: expect Range: bytes=14-, reply 206 Partial Content with remainder
            let (mut s2, _) = listener.accept().await.unwrap();
            let mut b2 = [0u8; 2048];
            let n2 = s2.read(&mut b2).await.unwrap();
            let req2 = String::from_utf8_lossy(&b2[..n2]).to_ascii_lowercase();
            assert!(req2.contains(&format!("range: bytes={split_at}-")));
            let rem = &payload_clone[split_at..];
            let hdr2 = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/flac\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                split_at,
                payload_clone.len() - 1,
                payload_clone.len(),
                rem.len()
            );
            s2.write_all(hdr2.as_bytes()).await.unwrap();
            s2.write_all(rem).await.unwrap();
        });

        let client = BanksalClient::new(&format!("http://{addr}"), None).unwrap();
        let stream = StreamResponse {
            url: format!("http://{addr}/audio/style.flac"),
            direct: true,
            ..Default::default()
        };
        let got = client.download_stream_bytes(&stream).await.unwrap();
        assert_eq!(got, full_payload);
    }

    #[tokio::test]
    async fn upload_vault_file_chunks_and_completes() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let tmp_path = std::env::temp_dir().join("banksal_vault_upload_test.flac");
        let payload = vec![0x5Au8; 300_000];
        std::fs::write(&tmp_path, &payload).unwrap();
        let expected_len = payload.len();

        tokio::spawn(async move {
            // 1. POST /api/v1/me/vault/uploads
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut b1 = [0u8; 4096];
            let n1 = s1.read(&mut b1).await.unwrap();
            let r1_txt = String::from_utf8_lossy(&b1[..n1]);
            assert!(r1_txt.contains("POST /api/v1/me/vault/uploads"));
            let body1 = format!(
                r#"{{"upload_id":"up-test-1","chunk_size":262144,"size_bytes":{expected_len}}}"#
            );
            let resp1 = format!(
                "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body1.len(),
                body1
            );
            s1.write_all(resp1.as_bytes()).await.unwrap();
            drop(s1);

            // 2. PUT chunk 1 (offset=0, 262144 bytes) + PUT chunk 2 (offset=262144, remainder)
            let mut received_total = 0usize;
            for expected_off in [0usize, 262144usize] {
                let (mut sc, _) = listener.accept().await.unwrap();
                let mut head_buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let header_end = loop {
                    let n = sc.read(&mut tmp).await.unwrap();
                    head_buf.extend_from_slice(&tmp[..n]);
                    if let Some(pos) = head_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                };
                let head_str = String::from_utf8_lossy(&head_buf[..header_end]).to_string();
                assert!(head_str.contains(&format!(
                    "PUT /api/v1/me/vault/uploads/up-test-1?offset={expected_off}"
                )));
                let cl: usize = head_str
                    .lines()
                    .find_map(|l| {
                        let (k, v) = l.split_once(':')?;
                        if k.eq_ignore_ascii_case("content-length") {
                            v.trim().parse().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                let mut got_body = head_buf.len() - header_end;
                while got_body < cl {
                    let n = sc.read(&mut tmp).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    got_body += n;
                }
                received_total += got_body;
                let ok_b = format!(
                    r#"{{"upload_id":"up-test-1","received":{received_total},"total":{expected_len}}}"#
                );
                let ok_r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                    ok_b.len(),
                    ok_b
                );
                sc.write_all(ok_r.as_bytes()).await.unwrap();
            }
            assert_eq!(received_total, expected_len);

            // 3. POST /api/v1/me/vault/uploads/up-test-1/complete
            let (mut s3, _) = listener.accept().await.unwrap();
            let mut b3 = [0u8; 2048];
            let n3 = s3.read(&mut b3).await.unwrap();
            assert!(String::from_utf8_lossy(&b3[..n3])
                .contains("POST /api/v1/me/vault/uploads/up-test-1/complete"));
            let b3_ok = r#"{"ok":true}"#;
            let r3 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                b3_ok.len(),
                b3_ok
            );
            s3.write_all(r3.as_bytes()).await.unwrap();
        });

        let client =
            BanksalClient::new(&format!("http://{addr}"), Some("bks_pat_up".into())).unwrap();
        let mut stages = Vec::new();
        client
            .upload_vault_file_with_progress(&tmp_path, "demo.flac", |sent, tot, stage| {
                stages.push((sent, tot, stage));
            })
            .await
            .unwrap();
        let _ = std::fs::remove_file(&tmp_path);
        assert!(stages.iter().any(|&(_, _, st)| st == "uploading"));
        assert_eq!(stages.last().map(|&(_, _, st)| st), Some("processing"));
    }

    #[tokio::test]
    async fn upload_vault_file_sends_storage_id_and_quota_error_message() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let tmp_path = std::env::temp_dir().join("banksal_byo_upload_test.flac");
        let payload = vec![0x42u8; 1024];
        std::fs::write(&tmp_path, &payload).unwrap();

        tokio::spawn(async move {
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut b1 = [0u8; 4096];
            let n1 = s1.read(&mut b1).await.unwrap();
            let r1_txt = String::from_utf8_lossy(&b1[..n1]);
            assert!(r1_txt.contains("\"storage_id\":\"byo-1\""));
            let body1 = r#"{"error":"quota exceeded","detail":"Kuota Vault penuh"}"#;
            let resp1 = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body1.len(),
                body1
            );
            s1.write_all(resp1.as_bytes()).await.unwrap();
        });

        let client =
            BanksalClient::new(&format!("http://{addr}"), Some("bks_pat_byo".into())).unwrap();
        let mut on_prog = |_sent: u64, _tot: u64, _stage: &'static str| {};
        let err = client
            .upload_vault_file_resumable_to(
                &tmp_path,
                "byo.flac",
                Some("byo-1"),
                None,
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(false)),
                None,
                &mut on_prog,
            )
            .await
            .unwrap_err();
        let _ = std::fs::remove_file(&tmp_path);
        let msg = err.user_message(true);
        assert!(msg.contains("BYO R2"), "unexpected msg: {msg}");
        assert!(!msg.contains("permission"), "unexpected generic 403: {msg}");
    }

    #[tokio::test]
    async fn delete_vault_tracks_and_metadata_patch() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            // 1. POST /api/v1/me/vault/delete
            let (mut s1, _) = listener.accept().await.unwrap();
            let mut b1 = [0u8; 4096];
            let n1 = s1.read(&mut b1).await.unwrap();
            let req1 = String::from_utf8_lossy(&b1[..n1]);
            assert!(req1.contains("POST /api/v1/me/vault/delete"));
            assert!(req1.contains("v-trk-1"));
            assert!(req1.contains("\"delete_file\":true"));
            let body1 = r#"{"deleted":1,"used_bytes":2048}"#;
            let resp1 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body1.len(),
                body1
            );
            s1.write_all(resp1.as_bytes()).await.unwrap();

            // 2. PATCH /api/v1/me/vault/tracks/v-trk-2 -> 404 (album_artist omitted)
            let (mut s2, _) = listener.accept().await.unwrap();
            let mut b2 = [0u8; 4096];
            let n2 = s2.read(&mut b2).await.unwrap();
            let req2 = String::from_utf8_lossy(&b2[..n2]);
            assert!(req2.contains("PATCH /api/v1/me/vault/tracks/v-trk-2"));
            assert!(!req2.contains("album_artist"));
            let body2 = r#"{"error":"not found"}"#;
            let resp2 = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body2.len(),
                body2
            );
            s2.write_all(resp2.as_bytes()).await.unwrap();

            // 3. PATCH /api/v1/me/vault/tracks/v-trk-3 -> 200 (album_artist set)
            let (mut s3, _) = listener.accept().await.unwrap();
            let mut b3 = [0u8; 4096];
            let n3 = s3.read(&mut b3).await.unwrap();
            let req3 = String::from_utf8_lossy(&b3[..n3]);
            assert!(req3.contains("PATCH /api/v1/me/vault/tracks/v-trk-3"));
            assert!(req3.contains("\"album_artist\":\"Various Artists\""));
            let body3 = r#"{"track":{"id":"v-trk-3"}}"#;
            let resp3 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body3.len(),
                body3
            );
            s3.write_all(resp3.as_bytes()).await.unwrap();

            // 4. PATCH /api/v1/me/vault/tracks/v-trk-4 -> 200 (album_artist cleared explicitly)
            let (mut s4, _) = listener.accept().await.unwrap();
            let mut b4 = [0u8; 4096];
            let n4 = s4.read(&mut b4).await.unwrap();
            let req4 = String::from_utf8_lossy(&b4[..n4]);
            assert!(req4.contains("PATCH /api/v1/me/vault/tracks/v-trk-4"));
            assert!(req4.contains("\"album_artist\":\"\""));
            let body4 = r#"{"track":{"id":"v-trk-4"}}"#;
            let resp4 = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body4.len(),
                body4
            );
            s4.write_all(resp4.as_bytes()).await.unwrap();
        });

        let client =
            BanksalClient::new(&format!("http://{addr}"), Some("bks_pat_v".into())).unwrap();
        let del = client
            .delete_vault_tracks(&["v-trk-1".into()], true)
            .await
            .unwrap();
        assert_eq!(del.deleted, 1);
        assert_eq!(del.used_bytes, 2048);

        let synced = client
            .update_vault_track_metadata("v-trk-2", "Baru", "Artis", "Album", None, 3)
            .await
            .unwrap();
        assert!(!synced);

        let synced_aa = client
            .update_vault_track_metadata(
                "v-trk-3",
                "Baru",
                "Artis A",
                "Kompilasi",
                Some("Various Artists"),
                3,
            )
            .await
            .unwrap();
        assert!(synced_aa);

        let cleared_aa = client
            .update_vault_track_metadata("v-trk-4", "Baru", "Artis A", "Solo", Some(""), 3)
            .await
            .unwrap();
        assert!(cleared_aa);
    }

    #[test]
    fn adaptive_upload_cooldown_matches_transfer_health() {
        let slow = UploadSummary {
            avg_bps: 4 * 1024 * 1024,
            had_slow_chunk: true,
            had_retry: false,
        };
        assert_eq!(slow.cooldown_ms(1024), 3_000);
        assert_eq!(slow.cooldown_ms(40 * 1024 * 1024), 3_000);

        let retried = UploadSummary {
            avg_bps: 4 * 1024 * 1024,
            had_slow_chunk: false,
            had_retry: true,
        };
        assert_eq!(retried.cooldown_ms(40 * 1024 * 1024), 3_000);

        let fast = UploadSummary {
            avg_bps: 3 * 1024 * 1024,
            had_slow_chunk: false,
            had_retry: false,
        };
        assert_eq!(fast.cooldown_ms(1024 * 1024), 0);
        assert_eq!(fast.cooldown_ms(40 * 1024 * 1024), 500);

        let steady = UploadSummary {
            avg_bps: 900 * 1024,
            had_slow_chunk: false,
            had_retry: false,
        };
        assert_eq!(steady.cooldown_ms(10 * 1024 * 1024), 1_000);
    }

    #[tokio::test]
    async fn sends_accept_language_header() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        assert!(normalize_accept_language("id"));
        assert!(normalize_accept_language("id-ID"));
        assert!(normalize_accept_language("in"));
        assert!(normalize_accept_language("Indonesian"));
        assert!(!normalize_accept_language("en"));
        assert!(!normalize_accept_language("en-US"));
        assert!(!normalize_accept_language("system"));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut captured = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let lang = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("accept-language:"))
                    .map(|l| l.split_once(':').unwrap().1.trim().to_string())
                    .unwrap_or_default();
                let client_hdr = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("x-banksal-client:"))
                    .map(|l| l.split_once(':').unwrap().1.trim().to_string())
                    .unwrap_or_default();
                captured.push((lang, client_hdr));
                let body = r#"{"authenticated":false}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
            captured
        });

        let client = BanksalClient::new(&format!("http://{addr}"), None).unwrap();
        set_default_accept_language("en");
        let _ = client.get_session().await.unwrap();
        set_default_accept_language("id-ID");
        let _ = client.get_session().await.unwrap();
        set_default_accept_language("en");

        let captured = server.await.unwrap();
        assert_eq!(
            captured,
            vec![
                ("en".to_string(), default_client_source().to_string()),
                ("id".to_string(), default_client_source().to_string()),
            ]
        );
    }

    #[tokio::test]
    async fn client_user_agent_matches_client_source() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let ver = env!("CARGO_PKG_VERSION");
        assert_eq!(
            client_user_agent_for("desktop"),
            format!("BANKSAL-Desktop/{ver}")
        );
        assert_eq!(
            client_user_agent_for("ANDROID"),
            format!("BANKSAL-Android/{ver}")
        );
        assert_eq!(
            client_user_agent_for("rust"),
            format!("BANKSAL-Player/{ver}")
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut captured = Vec::new();
            for _ in 0..4 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let ua = req
                    .lines()
                    .find(|l| l.to_ascii_lowercase().starts_with("user-agent:"))
                    .map(|l| l.split_once(':').unwrap().1.trim().to_string())
                    .unwrap_or_default();
                captured.push(ua);
                let resp = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
            captured
        });

        let expected = default_user_agent();
        let client = BanksalClient::new(&format!("http://{addr}"), None).unwrap();
        let url = format!("http://{addr}/ua");
        for cli in [
            &client.http,
            &client.download_http,
            &client.upload_http,
            &client.upload_http_fresh,
        ] {
            let _ = cli.get(&url).send().await.unwrap();
        }

        let captured = server.await.unwrap();
        assert_eq!(captured, vec![expected; 4]);
    }
}
