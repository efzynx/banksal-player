use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};

use image::codecs::jpeg::JpegEncoder;
use tauri::http::{header, Response, StatusCode};
use tauri::UriSchemeResponder;
use tokio::sync::Semaphore;

use crate::state::AppState;

/// Batasi jumlah decode/resize gambar paralel agar RAM tidak melonjak saat membuka grid album.
fn resize_semaphore() -> &'static Arc<Semaphore> {
    static SEM: OnceLock<Arc<Semaphore>> = OnceLock::new();
    SEM.get_or_init(|| Arc::new(Semaphore::new(4)))
}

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

/// Kuantisasi parameter `?w=<px>` ke bucket ukuran kecil agar cache disk tetap ringkas
/// dan WebKit hanya mendekode bitmap sesuai ukuran tampil (menghemat 30x–140x RAM per cover).
fn parse_width_bucket(query: Option<&str>) -> Option<u32> {
    let q = query?;
    for pair in q.split('&') {
        let mut kv = pair.splitn(2, '=');
        if kv.next() == Some("w") {
            if let Some(raw) = kv.next() {
                if let Ok(px) = raw.parse::<u32>() {
                    if px == 0 {
                        return None;
                    }
                    let bucket = if px <= 128 {
                        128
                    } else if px <= 320 {
                        320
                    } else if px <= 640 {
                        640
                    } else {
                        return None;
                    };
                    return Some(bucket);
                }
            }
        }
    }
    None
}

/// Resize gambar bila melebihi `max_dim` menjadi JPEG kompak (kualitas 84).
fn make_thumbnail_jpeg(bytes: &[u8], max_dim: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    if img.width() <= max_dim && img.height() <= max_dim {
        return None;
    }
    let thumb = img.thumbnail(max_dim, max_dim);
    let rgb = thumb.to_rgb8();
    let mut out = Vec::with_capacity(16 * 1024);
    let mut enc = JpegEncoder::new_with_quality(Cursor::new(&mut out), 84);
    enc.encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .ok()?;
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Menangani custom protocol `banksal-cover://localhost/cover/{hash}?w=320` dan
/// `banksal-cover://localhost/avatar/{key}?w=128` secara asinkron tanpa memblokir thread WebView.
pub fn handle_cover_protocol_async(
    state: Arc<Mutex<AppState>>,
    request: tauri::http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let uri = request.uri();
    let width_bucket = parse_width_bucket(uri.query());
    let path = uri.path().trim_start_matches('/');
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
                let thumb_key = width_bucket.map(|w| format!("{key}_w{w}"));

                // 0. Cek cache thumbnail disk langsung bila `?w=...` diminta
                if let Some(ref tk) = thumb_key {
                    let store_t = store.clone();
                    let tk_read = tk.clone();
                    let cached_thumb = tokio::task::spawn_blocking(move || {
                        store_t
                            .read_or_write_cover(&tk_read, None)
                            .ok()
                            .flatten()
                            .and_then(|p| std::fs::read(&p).ok())
                            .filter(|b| !b.is_empty())
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(bytes) = cached_thumb {
                        responder.respond(image_response(bytes));
                        return;
                    }
                }

                // 1. Cek cache gambar asli di disk lokal
                let store_read = store.clone();
                let key_read = key.clone();
                let mut orig = tokio::task::spawn_blocking(move || {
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

                // 2. Jika belum ada di cache lokal, unduh dari server
                if orig.is_none() {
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
                                orig = Some(bytes);
                            }
                        }
                    }
                }

                let Some(bytes) = orig else {
                    responder.respond(empty_not_found());
                    return;
                };

                // 3. Resize & simpan thumbnail bila dimensi asli lebih besar dari bucket
                if let (Some(w), Some(tk)) = (width_bucket, thumb_key) {
                    let _permit = resize_semaphore().clone().acquire_owned().await.ok();
                    let store_save = store.clone();
                    let bytes_for_resize = bytes.clone();
                    let resized = tokio::task::spawn_blocking(move || {
                        if let Some(thumb) = make_thumbnail_jpeg(&bytes_for_resize, w) {
                            let _ = store_save.read_or_write_cover(&tk, Some(&thumb));
                            Some(thumb)
                        } else {
                            None
                        }
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(thumb_bytes) = resized {
                        responder.respond(image_response(thumb_bytes));
                        return;
                    }
                }

                responder.respond(image_response(bytes));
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

            rt.spawn(async move {
                let thumb_key = width_bucket.map(|w| format!("av_{key}_w{w}"));
                if let Some(ref tk) = thumb_key {
                    let store_t = store.clone();
                    let tk_read = tk.clone();
                    let cached_thumb = tokio::task::spawn_blocking(move || {
                        store_t
                            .read_or_write_cover(&tk_read, None)
                            .ok()
                            .flatten()
                            .and_then(|p| std::fs::read(&p).ok())
                            .filter(|b| !b.is_empty())
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(bytes) = cached_thumb {
                        responder.respond(image_response(bytes));
                        return;
                    }
                }

                let raw = if let Some(b) = mem_bytes.filter(|b| !b.is_empty()) {
                    Some(b)
                } else {
                    let store_r = store.clone();
                    let k_r = key.clone();
                    tokio::task::spawn_blocking(move || {
                        store_r
                            .read_or_write_cover(&k_r, None)
                            .ok()
                            .flatten()
                            .and_then(|p| std::fs::read(&p).ok())
                            .filter(|b| !b.is_empty())
                    })
                    .await
                    .ok()
                    .flatten()
                };

                let Some(bytes) = raw else {
                    responder.respond(empty_not_found());
                    return;
                };

                if let (Some(w), Some(tk)) = (width_bucket, thumb_key) {
                    let _permit = resize_semaphore().clone().acquire_owned().await.ok();
                    let store_save = store.clone();
                    let bytes_for_resize = bytes.clone();
                    let resized = tokio::task::spawn_blocking(move || {
                        if let Some(thumb) = make_thumbnail_jpeg(&bytes_for_resize, w) {
                            let _ = store_save.read_or_write_cover(&tk, Some(&thumb));
                            Some(thumb)
                        } else {
                            None
                        }
                    })
                    .await
                    .ok()
                    .flatten();
                    if let Some(thumb_bytes) = resized {
                        responder.respond(image_response(thumb_bytes));
                        return;
                    }
                }

                responder.respond(image_response(bytes));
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
        .header(header::CACHE_CONTROL, "public, max-age=3600")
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
