use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Client, Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;
use url::Url;

use crate::models::{
    AlbumDetailResponse, AlbumsPage, ApiErrorBody, ArtistsPage, FavoritesResponse,
    HistoryResponse, LyricsResponse, PlaylistCreatedResponse, PlaylistDetailResponse,
    PlaylistSummary, PlaylistsResponse, SessionResponse, StreamResponse, TokenCreatedResponse,
    TracksPage, VaultQuota,
};

/// Kesalahan jaringan maupun respons HTTP dari server BANKSAL.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("URL server tidak valid: {0}")]
    InvalidUrl(String),
    #[error("Koneksi jaringan gagal: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Respons server tidak valid ({status}): {message}")]
    Http {
        status: StatusCode,
        message: String,
        retry_after: Option<u64>,
    },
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
            .user_agent("BANKSAL-Player/0.1")
            .build()?;

        Ok(Self {
            base_url: parsed,
            http,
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
            req = req
                .header(CONTENT_TYPE, "application/json")
                .json(payload);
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
        self.send_json::<AlbumsPage, ()>(Method::GET, url, None).await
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
        self.send_json::<ArtistsPage, ()>(Method::GET, url, None).await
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
        self.send_json::<TracksPage, ()>(Method::GET, url, None).await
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
        url.query_pairs_mut().append_pair("limit", &limit.to_string());
        self.send_json::<HistoryResponse, ()>(Method::GET, url, None)
            .await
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

    /// Membuka klien sinkron atau mengunduh byte audio penuh untuk cache offline.
    pub async fn download_stream_bytes(&self, stream: &StreamResponse) -> Result<Vec<u8>, ApiError> {
        let full_url = self.resolve_asset_url(&stream.url);
        let parsed = Url::parse(&full_url).map_err(|e| ApiError::InvalidUrl(e.to_string()))?;
        let resp = if stream.direct {
            self.http.get(parsed).send().await?
        } else {
            self.send_raw::<()>(Method::GET, parsed, None).await?
        };
        let status = resp.status();
        if !status.is_success() {
            return Err(parse_http_error(resp, status).await);
        }
        Ok(resp.bytes().await?.to_vec())
    }
}

async fn parse_http_error(resp: Response, status: StatusCode) -> ApiError {
    let retry_after = resp
        .headers()
        .get("Retry-After")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    let text = resp.text().await.unwrap_or_default();
    let message = serde_json::from_str::<ApiErrorBody>(&text)
        .map(|b| b.detail.filter(|d| !d.is_empty()).unwrap_or(b.error))
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| status.to_string());
    ApiError::Http {
        status,
        message,
        retry_after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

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
        let page = client.list_albums("all", "", "recent", 40, 0).await.unwrap();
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
}
