use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT_ENCODING, AUTHORIZATION, CONTENT_RANGE, CONTENT_TYPE, RANGE,
};
use reqwest::{Client, Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::models::{
    AdminCurrentJobResponse, AdminIndexJob, AdminJobStartResponse, AdminKeyEnvelope, AdminKeyInput,
    AdminKeysResponse, AdminOrganizePreviewResponse, AdminRevokeAllResponse,
    AdminSettingsPutRequest, AdminSettingsResponse, AdminSettingsValues, AdminStatsResponse,
    AdminStorageDeleteResponse, AdminStorageResponse, AdminTierDef, AdminTierTemplates,
    AdminTiersListResponse, AdminUserDetail, AdminUserEnvelope, AdminUsersResponse, AlbumDetailResponse, AlbumsPage,
    ApiErrorBody, ArtistsPage, BillingChannelsResponse, BillingCheckoutInput, BillingConfirmInput,
    BillingOrder, BillingOrderResponse, BillingOrdersResponse, BillingPlansResponse,
    BillingSubscriptionResponse, EmailRequestResponse,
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
                            "This session token doesn't have admin permission. Unlock Admin with your password first."
                        } else {
                            "Token sesi ini belum memiliki izin admin. Buka akses Admin dengan kata sandi terlebih dahulu."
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

/// Klien REST asinkron untuk API BANKSAL v2 (`/api/v1/*`).
#[derive(Clone)]
pub struct BanksalClient {
    base_url: Url,
    http: Client,
    download_http: Client,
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

        let http = Client::builder()
            .cookie_store(true)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            .user_agent("BANKSAL-Player/0.2")
            .build()?;

        // Klien khusus unduhan file besar (Hi-Res FLAC): tanpa batas total timeout,
        // hanya connect_timeout + read_timeout per chunk agar unduhan besar tidak terputus.
        let download_http = Client::builder()
            .cookie_store(true)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .tcp_keepalive(Duration::from_secs(20))
            .user_agent("BANKSAL-Player/0.2")
            .build()?;

        Ok(Self {
            base_url: parsed,
            http,
            download_http,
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
    pub fn stream_auth_header(&self, stream: &StreamResponse) -> Option<String> {
        if stream.direct {
            None
        } else {
            self.bearer_token()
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
                    source_client: "rust",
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
        track_no: i32,
    ) -> Result<bool, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            title: &'a str,
            artist: &'a str,
            album: &'a str,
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
    ) -> Result<(), ApiError> {
        self.change_password_with_code(current_password, new_password, None)
            .await
    }

    /// Mengganti kata sandi akun aktif beserta kode OTP email opsional (wajib bila email terverifikasi).
    pub async fn change_password_with_code(
        &self,
        current_password: &str,
        new_password: &str,
        code: Option<&str>,
    ) -> Result<(), ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            current_password: &'a str,
            new_password: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            code: Option<&'a str>,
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
        Ok(())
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
        mut on_progress: F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64, &'static str),
    {
        use std::io::Read;

        if cancel.load(Ordering::SeqCst) {
            return Err(ApiError::InvalidUrl("CANCELLED".into()));
        }

        let meta = std::fs::metadata(file_path)
            .map_err(|e| ApiError::InvalidUrl(format!("Gagal membaca berkas lokal: {e}")))?;
        let total_size = meta.len();
        if total_size == 0 {
            return Err(ApiError::InvalidUrl("Berkas audio kosong (0 byte).".into()));
        }

        #[derive(Serialize)]
        struct InitBody<'a> {
            filename: &'a str,
            size_bytes: u64,
            auto_organize: bool,
        }
        #[derive(serde::Deserialize)]
        struct InitResp {
            upload_id: String,
            #[serde(default)]
            chunk_size: usize,
        }

        let init_url = self.endpoint("/api/v1/me/vault/uploads")?;
        let init_resp: InitResp = self
            .send_json(
                Method::POST,
                init_url,
                Some(&InitBody {
                    filename,
                    size_bytes: total_size,
                    auto_organize: true,
                }),
            )
            .await?;

        if let Some(ref slot) = active_upload_id {
            if let Ok(mut g) = slot.write() {
                *g = Some(init_resp.upload_id.clone());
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
            if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                tracing::warn!(
                    "gagal membatalkan sesi upload Vault {}: {err}",
                    init_resp.upload_id
                );
            }
            clear_active();
            return Err(ApiError::InvalidUrl("CANCELLED".into()));
        }

        let server_chunk = if init_resp.chunk_size > 0 {
            init_resp.chunk_size
        } else {
            4 * 1024 * 1024
        };
        let chunk_size = server_chunk.clamp(256 * 1024, 2 * 1024 * 1024);

        let mut file = match std::fs::File::open(file_path) {
            Ok(f) => f,
            Err(e) => {
                if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                    tracing::warn!(
                        "gagal membatalkan sesi upload Vault {}: {err}",
                        init_resp.upload_id
                    );
                }
                clear_active();
                return Err(ApiError::InvalidUrl(format!(
                    "Gagal membuka berkas untuk unggah: {e}"
                )));
            }
        };
        let mut offset: u64 = 0;
        let mut buf = vec![0u8; chunk_size];
        on_progress(0, total_size, "uploading");

        while offset < total_size {
            if cancel.load(Ordering::SeqCst) {
                if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                    tracing::warn!(
                        "gagal membatalkan sesi upload Vault {}: {err}",
                        init_resp.upload_id
                    );
                }
                clear_active();
                return Err(ApiError::InvalidUrl("CANCELLED".into()));
            }
            let mut filled = 0usize;
            let want = ((total_size - offset) as usize).min(chunk_size);
            while filled < want {
                let n = match file.read(&mut buf[filled..want]) {
                    Ok(n) => n,
                    Err(e) => {
                        if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                            tracing::warn!(
                                "gagal membatalkan sesi upload Vault {}: {err}",
                                init_resp.upload_id
                            );
                        }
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
                segs.extend(["api", "v1", "me", "vault", "uploads", &init_resp.upload_id]);
            }
            chunk_url
                .query_pairs_mut()
                .append_pair("offset", &offset.to_string());

            let chunk_bytes = buf[..filled].to_vec();
            let mut last_err: Option<ApiError> = None;
            for attempt in 0..3 {
                if cancel.load(Ordering::SeqCst) {
                    if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                        tracing::warn!(
                            "gagal membatalkan sesi upload Vault {}: {err}",
                            init_resp.upload_id
                        );
                    }
                    clear_active();
                    return Err(ApiError::InvalidUrl("CANCELLED".into()));
                }
                let mut headers = HeaderMap::new();
                headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/octet-stream"),
                );
                if let Some(tok) = self.bearer_token() {
                    if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                        headers.insert(AUTHORIZATION, val);
                    }
                }
                let res = self
                    .download_http
                    .put(chunk_url.clone())
                    .headers(headers)
                    .body(chunk_bytes.clone())
                    .send()
                    .await;
                if cancel.load(Ordering::SeqCst) {
                    if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                        tracing::warn!(
                            "gagal membatalkan sesi upload Vault {}: {err}",
                            init_resp.upload_id
                        );
                    }
                    clear_active();
                    return Err(ApiError::InvalidUrl("CANCELLED".into()));
                }
                match res {
                    Ok(resp) => {
                        let status = resp.status();
                        if status.is_success() {
                            last_err = None;
                            break;
                        }
                        last_err = Some(parse_http_error(resp, status).await);
                        if status.is_client_error() && status != StatusCode::REQUEST_TIMEOUT {
                            break;
                        }
                    }
                    Err(e) => {
                        last_err = Some(ApiError::Network(e));
                    }
                }
                if attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
                }
            }

            if let Some(err) = last_err {
                if let Err(cerr) = self.cancel_vault_upload(&init_resp.upload_id).await {
                    tracing::warn!(
                        "gagal membatalkan sesi upload Vault {}: {cerr}",
                        init_resp.upload_id
                    );
                }
                clear_active();
                return Err(err);
            }

            offset += filled as u64;
            on_progress(offset, total_size, "uploading");
        }

        if cancel.load(Ordering::SeqCst) {
            if let Err(err) = self.cancel_vault_upload(&init_resp.upload_id).await {
                tracing::warn!(
                    "gagal membatalkan sesi upload Vault {}: {err}",
                    init_resp.upload_id
                );
            }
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
                &init_resp.upload_id,
                "complete",
            ]);
        }
        let mut headers = HeaderMap::new();
        if let Some(tok) = self.bearer_token() {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        }
        let resp = match self
            .download_http
            .post(complete_url)
            .headers(headers)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                clear_active();
                return Err(ApiError::Network(e));
            }
        };
        let status = resp.status();
        clear_active();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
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
        const MAX_ATTEMPTS: usize = 5;

        for attempt in 0..MAX_ATTEMPTS {
            let mut headers = HeaderMap::new();
            headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
            if let Some(tok) = self.stream_auth_header(stream) {
                if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                    headers.insert(AUTHORIZATION, val);
                }
            }
            if !buf.is_empty() {
                if let Ok(val) = HeaderValue::from_str(&format!("bytes={}-", buf.len())) {
                    headers.insert(RANGE, val);
                }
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
                    if attempt + 1 < MAX_ATTEMPTS {
                        tokio::time::sleep(Duration::from_millis(400 * (attempt as u64 + 1))).await;
                        continue;
                    }
                    return Err(ApiError::Network(e));
                }
            };

            let status = resp.status();
            if status == StatusCode::RANGE_NOT_SATISFIABLE && !buf.is_empty() {
                // Sudah terunduh penuh sampai akhir
                let done = buf.len() as u64;
                on_progress(done, expected_total.map(|t| t as u64).unwrap_or(done));
                return Ok(buf);
            }
            if !status.is_success() {
                return Err(parse_http_error(resp, status).await);
            }

            if status == StatusCode::OK {
                // Server tidak membalas 206 Partial Content; mulai ulang buffer dari byte 0
                buf.clear();
                if let Some(cl) = resp.content_length().and_then(|v| usize::try_from(v).ok()) {
                    expected_total = Some(cl);
                    if cl <= 256 * 1024 * 1024 {
                        buf.reserve(cl);
                    }
                }
            } else if status == StatusCode::PARTIAL_CONTENT {
                if expected_total.is_none() {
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
            }

            let total_u64 = expected_total.map(|t| t as u64).unwrap_or(0);
            on_progress(buf.len() as u64, total_u64);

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
                if attempt + 1 < MAX_ATTEMPTS {
                    tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
                    continue;
                }
                return Err(ApiError::Network(err));
            }

            if let Some(total) = expected_total {
                if buf.len() < total && attempt + 1 < MAX_ATTEMPTS {
                    tokio::time::sleep(Duration::from_millis(400 * (attempt as u64 + 1))).await;
                    continue;
                }
            }

            let final_len = buf.len() as u64;
            on_progress(
                final_len,
                expected_total.map(|t| t as u64).unwrap_or(final_len),
            );
            return Ok(buf);
        }

        Ok(buf)
    }
    /// Menerbitkan token `admin`-scoped sementara (hanya owner, wajib password step-up).
    pub async fn mint_admin_token(
        &self,
        device_name: &str,
        password: &str,
    ) -> Result<TokenCreatedResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a str,
            scopes: &'a str,
            password: &'a str,
        }
        let url = self.endpoint("/api/v1/me/tokens")?;
        self.send_json(
            Method::POST,
            url,
            Some(&Body {
                name: device_name,
                scopes: "admin",
                password,
            }),
        )
        .await
    }

    pub async fn admin_stats(&self) -> Result<AdminStatsResponse, ApiError> {
        let url = self.endpoint("/api/v1/stats")?;
        self.send_json::<AdminStatsResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_list_users(&self) -> Result<AdminUsersResponse, ApiError> {
        let url = self.endpoint("/api/v1/users")?;
        self.send_json::<AdminUsersResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_create_user(
        &self,
        username: &str,
        display: Option<&str>,
        role: &str,
        password: &str,
    ) -> Result<AdminUserDetail, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            username: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            display: Option<&'a str>,
            role: &'a str,
            password: &'a str,
        }
        let url = self.endpoint("/api/v1/users")?;
        let env: AdminUserEnvelope = self
            .send_json(
                Method::POST,
                url,
                Some(&Body {
                    username: username.trim(),
                    display: display.map(str::trim).filter(|s| !s.is_empty()),
                    role: role.trim(),
                    password,
                }),
            )
            .await?;
        Ok(env.user)
    }

    pub async fn admin_patch_user_quota(
        &self,
        user_id: i64,
        tier: &str,
        storage_quota_gb: f64,
        byo_storage_enabled: bool,
    ) -> Result<AdminUserDetail, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            tier: &'a str,
            storage_quota_gb: f64,
            byo_storage_enabled: bool,
        }
        let url = self.endpoint(&format!("/api/v1/users/{user_id}/quota"))?;
        let env: AdminUserEnvelope = self
            .send_json(
                Method::PATCH,
                url,
                Some(&Body {
                    tier: tier.trim(),
                    storage_quota_gb,
                    byo_storage_enabled,
                }),
            )
            .await?;
        Ok(env.user)
    }

    pub async fn admin_patch_user_tier(
        &self,
        user_id: i64,
        tier: &str,
    ) -> Result<AdminUserDetail, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            tier: &'a str,
        }
        let url = self.endpoint(&format!("/api/v1/users/{user_id}/quota"))?;
        let env: AdminUserEnvelope = self
            .send_json(
                Method::PATCH,
                url,
                Some(&Body { tier: tier.trim() }),
            )
            .await?;
        Ok(env.user)
    }

    pub async fn admin_disable_user(&self, user_id: i64) -> Result<AdminUserDetail, ApiError> {
        #[derive(Serialize)]
        struct Body {
            disabled: bool,
        }
        let url = self.endpoint(&format!("/api/v1/users/{user_id}"))?;
        let env: AdminUserEnvelope = self
            .send_json(Method::PATCH, url, Some(&Body { disabled: true }))
            .await?;
        Ok(env.user)
    }

    pub async fn admin_delete_user(&self, user_id: i64) -> Result<(), ApiError> {
        let url = self.endpoint(&format!("/api/v1/users/{user_id}"))?;
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn admin_reset_user_password(
        &self,
        user_id: i64,
        password: &str,
    ) -> Result<AdminUserDetail, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            password: &'a str,
        }
        let url = self.endpoint(&format!("/api/v1/users/{user_id}"))?;
        let env: AdminUserEnvelope = self
            .send_json(Method::PATCH, url, Some(&Body { password }))
            .await?;
        Ok(env.user)
    }

    pub async fn admin_get_settings(&self) -> Result<AdminSettingsResponse, ApiError> {
        let url = self.endpoint("/api/v1/settings")?;
        self.send_json::<AdminSettingsResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_list_tiers(&self) -> Result<AdminTiersListResponse, ApiError> {
        let url = self.endpoint("/api/v1/tiers")?;
        self.send_json::<AdminTiersListResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_create_tier(&self, tier: &AdminTierDef) -> Result<AdminTierDef, ApiError> {
        #[derive(Deserialize)]
        struct Env {
            tier: AdminTierDef,
        }
        let url = self.endpoint("/api/v1/tiers")?;
        let env: Env = self.send_json(Method::POST, url, Some(tier)).await?;
        Ok(env.tier)
    }

    pub async fn admin_update_tier(
        &self,
        slug: &str,
        tier: &AdminTierDef,
    ) -> Result<AdminTierDef, ApiError> {
        #[derive(Deserialize)]
        struct Env {
            tier: AdminTierDef,
        }
        let mut url = self.endpoint("/api/v1/tiers")?;
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("Cannot append tier path segment".into()))?
            .push(slug);
        let env: Env = self.send_json(Method::PUT, url, Some(tier)).await?;
        Ok(env.tier)
    }

    pub async fn admin_delete_tier(&self, slug: &str) -> Result<(), ApiError> {
        let mut url = self.endpoint("/api/v1/tiers")?;
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidUrl("Cannot append tier path segment".into()))?
            .push(slug);
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn admin_put_settings(
        &self,
        values: &AdminSettingsValues,
        tier_templates: Option<&AdminTierTemplates>,
    ) -> Result<AdminSettingsResponse, ApiError> {
        let url = self.endpoint("/api/v1/settings")?;
        let include_legacy = tier_templates.is_some();
        let payload = AdminSettingsPutRequest {
            durasi_maksimal_key: values.durasi_maksimal_key,
            kuota_per_ip: values.kuota_per_ip,
            kuota_maks_per_key: values.kuota_maks_per_key,
            budget_harian: values.budget_harian,
            stream_bersamaan: values.stream_bersamaan,
            buat_key_per_jam: values.buat_key_per_jam,
            allow_registration: values.allow_registration,
            stream_free: include_legacy.then_some(values.stream_free),
            stream_pro: include_legacy.then_some(values.stream_pro),
            stream_premium: include_legacy.then_some(values.stream_premium),
            download_free: include_legacy.then_some(values.download_free),
            download_pro: include_legacy.then_some(values.download_pro),
            download_premium: include_legacy.then_some(values.download_premium),
            tier_templates: tier_templates.cloned(),
        };
        self.send_json(Method::PUT, url, Some(&payload)).await
    }

    // ─── Admin: API Key addon ────────────────────────────────────────────────

    pub async fn admin_list_keys(
        &self,
        query: &str,
        status: &str,
        sort: &str,
        page: i64,
        limit: i64,
    ) -> Result<AdminKeysResponse, ApiError> {
        let mut url = self.endpoint("/api/v1/keys")?;
        {
            let mut qp = url.query_pairs_mut();
            if !query.trim().is_empty() {
                qp.append_pair("q", query.trim());
            }
            if !status.trim().is_empty() {
                qp.append_pair("status", status.trim());
            }
            if !sort.trim().is_empty() {
                qp.append_pair("sort", sort.trim());
            }
            qp.append_pair("page", &page.max(1).to_string());
            qp.append_pair("limit", &limit.clamp(1, 100).to_string());
        }
        self.send_json::<AdminKeysResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_create_key(
        &self,
        input: &AdminKeyInput,
    ) -> Result<AdminKeyEnvelope, ApiError> {
        let url = self.endpoint("/api/v1/keys")?;
        self.send_json(Method::POST, url, Some(input)).await
    }

    pub async fn admin_patch_key(
        &self,
        key_id: i64,
        input: &AdminKeyInput,
    ) -> Result<AdminKeyEnvelope, ApiError> {
        let url = self.endpoint(&format!("/api/v1/keys/{key_id}"))?;
        self.send_json(Method::PATCH, url, Some(input)).await
    }

    pub async fn admin_revoke_key(&self, key_id: i64) -> Result<AdminKeyEnvelope, ApiError> {
        let url = self.endpoint(&format!("/api/v1/keys/{key_id}/revoke"))?;
        self.send_json::<AdminKeyEnvelope, ()>(Method::POST, url, None)
            .await
    }

    pub async fn admin_restore_key(&self, key_id: i64) -> Result<AdminKeyEnvelope, ApiError> {
        let url = self.endpoint(&format!("/api/v1/keys/{key_id}/restore"))?;
        self.send_json::<AdminKeyEnvelope, ()>(Method::POST, url, None)
            .await
    }

    pub async fn admin_delete_key(&self, key_id: i64) -> Result<(), ApiError> {
        let url = self.endpoint(&format!("/api/v1/keys/{key_id}"))?;
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn admin_revoke_all_keys(&self) -> Result<AdminRevokeAllResponse, ApiError> {
        let url = self.endpoint("/api/v1/keys/revoke-all")?;
        self.send_json::<AdminRevokeAllResponse, ()>(Method::POST, url, None)
            .await
    }

    // ─── Admin: Penyimpanan global ───────────────────────────────────────────

    pub async fn admin_list_storage(
        &self,
        prefix: &str,
        status: &str,
        after: &str,
    ) -> Result<AdminStorageResponse, ApiError> {
        let mut url = self.endpoint("/api/v1/storage")?;
        {
            let mut qp = url.query_pairs_mut();
            if !prefix.is_empty() {
                qp.append_pair("prefix", prefix);
            }
            if !status.trim().is_empty() {
                qp.append_pair("status", status.trim());
            }
            if !after.is_empty() {
                qp.append_pair("after", after);
            }
        }
        self.send_json::<AdminStorageResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_storage_current_job(&self) -> Result<AdminCurrentJobResponse, ApiError> {
        let url = self.endpoint("/api/v1/storage/jobs")?;
        self.send_json::<AdminCurrentJobResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_storage_cancel_job(&self, job_id: &str) -> Result<AdminIndexJob, ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "storage", "jobs", job_id, "cancel"]);
        }
        self.send_json::<AdminIndexJob, ()>(Method::POST, url, None)
            .await
    }

    /// Indeks objek tertentu (`keys`) atau semua yang belum terindeks pada
    /// `prefix` (`mode="belum"`), mengikuti halaman Penyimpanan web.
    pub async fn admin_storage_start_index(
        &self,
        keys: &[String],
        prefix: &str,
    ) -> Result<AdminJobStartResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            keys: Option<&'a [String]>,
            #[serde(skip_serializing_if = "Option::is_none")]
            mode: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            prefix: Option<&'a str>,
        }
        let body = if keys.is_empty() {
            Body {
                keys: None,
                mode: Some("belum"),
                prefix: Some(prefix),
            }
        } else {
            Body {
                keys: Some(keys),
                mode: None,
                prefix: None,
            }
        };
        let url = self.endpoint("/api/v1/storage/index")?;
        self.send_json(Method::POST, url, Some(&body)).await
    }

    pub async fn admin_storage_organize_preview(
        &self,
        prefix: &str,
    ) -> Result<AdminOrganizePreviewResponse, ApiError> {
        let mut url = self.endpoint("/api/v1/storage/organize")?;
        if !prefix.is_empty() {
            url.query_pairs_mut().append_pair("prefix", prefix);
        }
        self.send_json::<AdminOrganizePreviewResponse, ()>(Method::GET, url, None)
            .await
    }

    pub async fn admin_storage_organize_start(
        &self,
        prefix: &str,
    ) -> Result<AdminJobStartResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            prefix: &'a str,
        }
        let url = self.endpoint("/api/v1/storage/organize")?;
        self.send_json(Method::POST, url, Some(&Body { prefix }))
            .await
    }

    pub async fn admin_storage_delete(
        &self,
        keys: &[String],
        delete_file: bool,
    ) -> Result<AdminStorageDeleteResponse, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            keys: &'a [String],
            delete_file: bool,
        }
        let url = self.endpoint("/api/v1/storage/delete")?;
        self.send_json(Method::POST, url, Some(&Body { keys, delete_file }))
            .await
    }

    /// Unggah satu berkas audio ke penyimpanan global:
    /// `POST /api/v1/storage/uploads` -> `PUT .../{id}?offset=...` ->
    /// `POST .../{id}/complete`. Sesi dibatalkan di server bila gagal.
    pub async fn admin_storage_upload_file<F>(
        &self,
        file_path: &std::path::Path,
        prefix: &str,
        auto_organize: bool,
        mut on_progress: F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64),
    {
        let filename = file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "upload.flac".to_string());
        let total_size = std::fs::metadata(file_path)
            .map_err(|e| ApiError::InvalidUrl(format!("Gagal membaca berkas lokal: {e}")))?
            .len();
        if total_size == 0 {
            return Err(ApiError::InvalidUrl("Berkas audio kosong (0 byte).".into()));
        }

        #[derive(Serialize)]
        struct InitBody<'a> {
            filename: &'a str,
            size_bytes: u64,
            #[serde(skip_serializing_if = "str::is_empty")]
            prefix: &'a str,
            auto_organize: bool,
        }
        #[derive(serde::Deserialize)]
        struct InitResp {
            upload_id: String,
            #[serde(default)]
            chunk_size: usize,
        }

        let init_url = self.endpoint("/api/v1/storage/uploads")?;
        let init_resp: InitResp = self
            .send_json(
                Method::POST,
                init_url,
                Some(&InitBody {
                    filename: &filename,
                    size_bytes: total_size,
                    prefix,
                    auto_organize,
                }),
            )
            .await?;

        let result = self
            .admin_storage_upload_chunks(
                file_path,
                &init_resp.upload_id,
                init_resp.chunk_size,
                total_size,
                &mut on_progress,
            )
            .await;
        if result.is_err() {
            let _ = self.admin_storage_cancel_upload(&init_resp.upload_id).await;
        }
        result
    }

    async fn admin_storage_upload_chunks<F>(
        &self,
        file_path: &std::path::Path,
        upload_id: &str,
        server_chunk: usize,
        total_size: u64,
        on_progress: &mut F,
    ) -> Result<(), ApiError>
    where
        F: FnMut(u64, u64),
    {
        use std::io::Read;

        let chunk_size = if server_chunk > 0 {
            server_chunk.clamp(256 * 1024, 2 * 1024 * 1024)
        } else {
            2 * 1024 * 1024
        };
        let mut file = std::fs::File::open(file_path)
            .map_err(|e| ApiError::InvalidUrl(format!("Gagal membuka berkas untuk unggah: {e}")))?;
        let mut offset: u64 = 0;
        let mut buf = vec![0u8; chunk_size];
        on_progress(0, total_size);

        while offset < total_size {
            let want = ((total_size - offset) as usize).min(chunk_size);
            let mut filled = 0usize;
            while filled < want {
                let n = file.read(&mut buf[filled..want]).map_err(|e| {
                    ApiError::InvalidUrl(format!("Gagal membaca chunk berkas: {e}"))
                })?;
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
                segs.extend(["api", "v1", "storage", "uploads", upload_id]);
            }
            chunk_url
                .query_pairs_mut()
                .append_pair("offset", &offset.to_string());

            let mut headers = HeaderMap::new();
            headers.insert(
                CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            if let Some(tok) = self.bearer_token() {
                if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                    headers.insert(AUTHORIZATION, val);
                }
            }
            let resp = self
                .download_http
                .put(chunk_url)
                .headers(headers)
                .body(buf[..filled].to_vec())
                .send()
                .await?;
            let status = resp.status();
            if !status.is_success() {
                return Err(parse_http_error(resp, status).await);
            }
            offset += filled as u64;
            on_progress(offset, total_size);
        }

        let mut complete_url = self.base_url.clone();
        {
            let mut segs = complete_url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "storage", "uploads", upload_id, "complete"]);
        }
        let mut headers = HeaderMap::new();
        if let Some(tok) = self.bearer_token() {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        }
        let resp = self
            .download_http
            .post(complete_url)
            .headers(headers)
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
    }

    pub async fn admin_storage_cancel_upload(&self, upload_id: &str) -> Result<(), ApiError> {
        let mut url = self.base_url.clone();
        {
            let mut segs = url
                .path_segments_mut()
                .map_err(|_| ApiError::InvalidUrl("base URL bukan hierarchical".into()))?;
            segs.extend(["api", "v1", "storage", "uploads", upload_id]);
        }
        let resp = self.send_raw::<()>(Method::DELETE, url, None).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(())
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

        assert_eq!(client.stream_auth_header(&direct), None);
        assert_eq!(
            client.stream_auth_header(&proxy).as_deref(),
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

            // 2. PATCH /api/v1/me/vault/tracks/v-trk-2 -> 404 (belum didukung server)
            let (mut s2, _) = listener.accept().await.unwrap();
            let mut b2 = [0u8; 4096];
            let n2 = s2.read(&mut b2).await.unwrap();
            let req2 = String::from_utf8_lossy(&b2[..n2]);
            assert!(req2.contains("PATCH /api/v1/me/vault/tracks/v-trk-2"));
            let body2 = r#"{"error":"not found"}"#;
            let resp2 = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                body2.len(),
                body2
            );
            s2.write_all(resp2.as_bytes()).await.unwrap();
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
            .update_vault_track_metadata("v-trk-2", "Baru", "Artis", "Album", 3)
            .await
            .unwrap();
        assert!(!synced);
    }
    #[tokio::test]
    async fn admin_keys_list_create_and_patch() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let bodies = [
                r#"{"keys":[{"id":7,"name":"Addon","masked":"bks_…1234","copy_value":"bks_1234","status":"aktif","status_label":"Aktif","created":"23 Des 2026","expires_label":"22 Jan 2027","days_left":30,"days_total":30,"quota_text":"60 track/hari","daily_tracks":60,"daily_gb":"2","slots":2,"user_id":1}],"total":1,"page":1,"pages":1,"limit":10,"limits":{"days":30,"max_per_key":60,"budget_gb":20}}"#,
                r#"{"key":{"id":8,"name":"Baru","status":"aktif","status_label":"Aktif"},"plain":"plain-test-key"}"#,
                r#"{"key":{"id":8,"name":"Baru Edit","status":"dicabut","status_label":"Dicabut","daily_tracks":0,"daily_gb":"","slots":0},"plain":""}"#,
            ];
            let expected = [
                "GET /api/v1/keys?q=addon&status=aktif&sort=terbaru&page=1&limit=10",
                "POST /api/v1/keys",
                "PATCH /api/v1/keys/8",
            ];
            for (body, want) in bodies.into_iter().zip(expected) {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains(want), "request: {req}");
                assert!(req
                    .to_ascii_lowercase()
                    .contains("authorization: bearer admin-test-token"));
                if want.starts_with("POST") {
                    assert!(req.contains(r#""name":"Baru""#));
                    assert!(req.contains(r#""daily_tracks":10"#));
                }
                if want.starts_with("PATCH") {
                    assert!(req.contains(r#""note":"Baru Edit""#));
                    assert!(req.contains(r#""status":"dicabut""#));
                    assert!(req.contains(r#""daily_tracks":0"#));
                }
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let client =
            BanksalClient::new(&format!("http://{addr}"), Some("admin-test-token".into())).unwrap();
        let listed = client
            .admin_list_keys("addon", "aktif", "terbaru", 1, 10)
            .await
            .unwrap();
        assert_eq!(listed.total, 1);
        assert_eq!(listed.keys[0].id, 7);
        assert_eq!(listed.keys[0].user_id, Some(1));
        assert_eq!(listed.limits.max_per_key, 60);

        let created = client
            .admin_create_key(&AdminKeyInput {
                name: Some("Baru".into()),
                daily_tracks: Some(10),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(created.key.id, 8);
        assert_eq!(created.plain, "plain-test-key");

        let patched = client
            .admin_patch_key(
                8,
                &AdminKeyInput {
                    note: Some("Baru Edit".into()),
                    status: Some("dicabut".into()),
                    days: Some(30),
                    daily_tracks: Some(0),
                    daily_gb: Some(0.0),
                    slots: Some(0),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(patched.key.name, "Baru Edit");
        assert_eq!(patched.key.status, "dicabut");
    }

    #[tokio::test]
    async fn admin_storage_list_job_organize_and_delete() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let bodies = [
                r#"{"available":true,"bucket":"music","prefix":"Album/","status":"belum","next":"","truncated":false,"count_sudah":1,"count_belum":1,"segments":[{"name":"Album","path":"Album/"}],"folders":[{"name":"Live","path":"Album/Live/"}],"objects":[{"key":"Album/a.flac","name":"a.flac","size":"10 MB","size_bytes":10485760,"modified":"23 Des 2026","track_id":"","title":"A","artist":"Artist"}]}"#,
                r#"{"job":{"id":"job-1","kind":"index","status":"running","percent":40,"total":10,"done":4,"ok":4,"failed":0,"created_at":123,"items":[]}}"#,
                r#"{"total_tracks":3,"already_organized":2,"pending_count":1,"pending":[{"track_id":"t1","title":"A","artist":"Artist","album":"Album","from":"a.flac","to":"Artist/Album/a.flac"}]}"#,
                r#"{"deleted":["Album/a.flac"],"failed":[],"deleted_count":1,"failed_count":0,"pruned_covers":1}"#,
            ];
            let expected = [
                "GET /api/v1/storage?prefix=Album%2F&status=belum",
                "GET /api/v1/storage/jobs",
                "GET /api/v1/storage/organize?prefix=Album%2F",
                "POST /api/v1/storage/delete",
            ];
            for (body, want) in bodies.into_iter().zip(expected) {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains(want), "request: {req}");
                assert!(req
                    .to_ascii_lowercase()
                    .contains("authorization: bearer admin-test-token"));
                if want.contains("delete") {
                    assert!(req.contains("Album/a.flac"));
                    assert!(req.contains(r#""delete_file":true"#));
                }
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let client =
            BanksalClient::new(&format!("http://{addr}"), Some("admin-test-token".into())).unwrap();
        let storage = client
            .admin_list_storage("Album/", "belum", "")
            .await
            .unwrap();
        assert!(storage.available);
        assert_eq!(storage.segments[0].path, "Album/");
        assert_eq!(storage.objects[0].title.as_deref(), Some("A"));

        let job = client
            .admin_storage_current_job()
            .await
            .unwrap()
            .job
            .unwrap();
        assert_eq!(job.id, "job-1");
        assert_eq!(job.percent, Some(40));

        let preview = client
            .admin_storage_organize_preview("Album/")
            .await
            .unwrap();
        assert_eq!(preview.pending_count, 1);
        assert_eq!(preview.pending[0].to, "Artist/Album/a.flac");

        let deleted = client
            .admin_storage_delete(&["Album/a.flac".into()], true)
            .await
            .unwrap();
        assert_eq!(deleted.deleted_count, 1);
        assert_eq!(deleted.pruned_covers, 1);
    }
}
