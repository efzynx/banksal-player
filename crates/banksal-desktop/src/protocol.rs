use std::sync::{Arc, Mutex};

use tauri::http::{header, Response, StatusCode};

use crate::state::AppState;

fn detect_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else {
        "image/jpeg"
    }
}

/// Menangani custom protocol `banksal-cover://localhost/cover/{hash}` dan
/// `banksal-cover://localhost/avatar/{key}` langsung dari cache disk/memori Rust.
pub fn handle_cover_protocol(
    state: Arc<Mutex<AppState>>,
    request: tauri::http::Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let mut parts = path.splitn(2, '/');
    let kind = parts.next().unwrap_or_default();
    let raw_key = parts.next().unwrap_or_default();
    let key = raw_key.split('?').next().unwrap_or(raw_key).trim();

    if key.is_empty() {
        return empty_not_found();
    }

    match kind {
        "cover" => {
            // 1. Cek cache disk SQLite/filesystem terlebih dahulu
            let (store, client, rt) = {
                let st = state.lock().unwrap();
                (st.store.clone(), st.client.clone(), st.rt.clone())
            };

            if let Ok(Some(cached_path)) = store.read_or_write_cover(key, None) {
                if let Ok(bytes) = std::fs::read(&cached_path) {
                    if !bytes.is_empty() {
                        return image_response(bytes);
                    }
                }
            }

            // 2. Jika belum ada di cache lokal, unduh dari server BANKSAL lalu cache ke disk
            if let Some(cli) = client {
                let hash_owned = key.to_string();
                let fetched = rt.block_on(async move { cli.fetch_cover_bytes(&hash_owned).await });
                if let Ok(bytes) = fetched {
                    if !bytes.is_empty() {
                        let _ = store.read_or_write_cover(key, Some(&bytes));
                        return image_response(bytes);
                    }
                }
            }
            empty_not_found()
        }
        "avatar" => {
            let (mem_bytes, store) = {
                let st = state.lock().unwrap();
                let by_acct = st
                    .account_avatar_keys
                    .iter()
                    .find(|(_, v)| v.as_str() == key)
                    .and_then(|(aid, _)| st.account_avatars.get(aid))
                    .cloned();
                let direct = if by_acct.is_some() {
                    by_acct
                } else if !st.avatar_cache_key.is_empty() && st.avatar_cache_key == key {
                    st.avatar_bytes.clone()
                } else {
                    None
                };
                (direct, st.store.clone())
            };
            if let Some(bytes) = mem_bytes {
                if !bytes.is_empty() {
                    return image_response(bytes);
                }
            }
            if let Ok(Some(cached_path)) = store.read_or_write_cover(key, None) {
                if let Ok(bytes) = std::fs::read(&cached_path) {
                    if !bytes.is_empty() {
                        return image_response(bytes);
                    }
                }
            }
            empty_not_found()
        }
        _ => empty_not_found(),
    }
}

fn image_response(bytes: Vec<u8>) -> Response<Vec<u8>> {
    let mime = detect_mime(&bytes);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(bytes)
        .unwrap_or_else(|_| empty_not_found())
}

fn empty_not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Vec::new())
        .unwrap()
}
