use std::sync::{Arc, Mutex};

use tauri::http::{header, Response, StatusCode};
use tauri::UriSchemeResponder;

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
/// `banksal-cover://localhost/avatar/{key}` secara asinkron tanpa memblokir thread WebView.
pub fn handle_cover_protocol_async(
    state: Arc<Mutex<AppState>>,
    request: tauri::http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let path = request.uri().path().trim_start_matches('/');
    let mut parts = path.splitn(2, '/');
    let kind = parts.next().unwrap_or_default().to_string();
    let raw_key = parts.next().unwrap_or_default();
    let key = raw_key.split('?').next().unwrap_or(raw_key).trim().to_string();

    if key.is_empty() {
        responder.respond(empty_not_found());
        return;
    }

    match kind.as_str() {
        "cover" => {
            let (store, client, rt) = {
                let st = state.lock().unwrap();
                (st.store.clone(), st.client.clone(), st.rt.clone())
            };

            rt.spawn(async move {
                // 1. Cek cache disk lokal di thread blocking pool agar tidak menahan thread UI/async
                let store_read = store.clone();
                let key_read = key.clone();
                let cached = tokio::task::spawn_blocking(move || {
                    store_read
                        .read_or_write_cover(&key_read, None)
                        .ok()
                        .flatten()
                        .and_then(|p| std::fs::read(&p).ok())
                        .filter(|b| !b.is_empty())
                })
                .await
                .ok()
                .flatten();

                if let Some(bytes) = cached {
                    responder.respond(image_response(bytes));
                    return;
                }

                // 2. Jika belum ada di cache lokal, unduh secara paralel tanpa memblokir WebView
                if let Some(cli) = client {
                    if let Ok(bytes) = cli.fetch_cover_bytes(&key).await {
                        if !bytes.is_empty() {
                            let bytes_save = bytes.clone();
                            let store_save = store.clone();
                            let key_save = key.clone();
                            let _ = tokio::task::spawn_blocking(move || {
                                let _ = store_save.read_or_write_cover(&key_save, Some(&bytes_save));
                            })
                            .await;
                            responder.respond(image_response(bytes));
                            return;
                        }
                    }
                }
                responder.respond(empty_not_found());
            });
        }
        "avatar" => {
            let (mem_bytes, store, rt) = {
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
                (direct, st.store.clone(), st.rt.clone())
            };
            if let Some(bytes) = mem_bytes {
                if !bytes.is_empty() {
                    responder.respond(image_response(bytes));
                    return;
                }
            }
            rt.spawn(async move {
                let cached = tokio::task::spawn_blocking(move || {
                    store
                        .read_or_write_cover(&key, None)
                        .ok()
                        .flatten()
                        .and_then(|p| std::fs::read(&p).ok())
                        .filter(|b| !b.is_empty())
                })
                .await
                .ok()
                .flatten();
                if let Some(bytes) = cached {
                    responder.respond(image_response(bytes));
                } else {
                    responder.respond(empty_not_found());
                }
            });
        }
        _ => responder.respond(empty_not_found()),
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
