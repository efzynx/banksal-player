//! Jembatan JNI ke `BanksalMediaService` (Foreground Service, MediaSession, Notifikasi MediaStyle),
//! supervisor pemutaran latar belakang, pelepasan bersih USB DAC, izin penyimpanan lokal,
//! dan deteksi tema gelap sistem Android.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use banksal_core::{AudioEngine, AudioInput, BanksalClient, LocalStore, PlaybackStatus, PlayerTrack};

#[derive(Debug, Clone)]
pub enum BgUiEvent {
    TrackChanged(usize),
    Stopped,
    PlayStateChanged(bool),
    Error(String),
}

struct BgPlaybackCtx {
    audio: Arc<AudioEngine>,
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    client: Option<BanksalClient>,
    queue: Vec<PlayerTrack>,
    queue_index: Option<usize>,
    shuffle_on: bool,
    repeat_on: bool,
    exclusive: bool,
    auto_advancing: bool,
    released_resume_pos_ms: Option<u64>,
    last_cover_key: String,
    last_playing: bool,
    last_track_id: String,
    last_sync: Instant,
    on_event: Arc<dyn Fn(BgUiEvent) + Send + Sync>,
}

static BG_CTX: OnceLock<Mutex<BgPlaybackCtx>> = OnceLock::new();

pub fn init(
    audio: Arc<AudioEngine>,
    rt: Arc<tokio::runtime::Runtime>,
    store: Arc<LocalStore>,
    exclusive: bool,
    on_event: impl Fn(BgUiEvent) + Send + Sync + 'static,
) {
    let already_init = BG_CTX.get().is_some();
    let _ = BG_CTX.set(Mutex::new(BgPlaybackCtx {
        audio,
        rt,
        store,
        client: None,
        queue: Vec::new(),
        queue_index: None,
        shuffle_on: false,
        repeat_on: false,
        exclusive,
        auto_advancing: false,
        released_resume_pos_ms: None,
        last_cover_key: String::new(),
        last_playing: false,
        last_track_id: String::new(),
        last_sync: Instant::now() - Duration::from_secs(10),
        on_event: Arc::new(on_event),
    }));

    if !already_init {
        spawn_supervisor_thread();
    }
    request_notification_permission();
}

pub fn set_client(client: Option<BanksalClient>) {
    if let Some(lock) = BG_CTX.get() {
        if let Ok(mut ctx) = lock.lock() {
            ctx.client = client;
        }
    }
}

pub fn set_flags(shuffle_on: bool, repeat_on: bool, exclusive: bool) {
    if let Some(lock) = BG_CTX.get() {
        if let Ok(mut ctx) = lock.lock() {
            ctx.shuffle_on = shuffle_on;
            ctx.repeat_on = repeat_on;
            ctx.exclusive = exclusive;
        }
    }
}

pub fn set_queue_and_index(queue: Vec<PlayerTrack>, index: Option<usize>) {
    if let Some(lock) = BG_CTX.get() {
        if let Ok(mut ctx) = lock.lock() {
            ctx.queue = queue;
            ctx.queue_index = index;
            ctx.auto_advancing = false;
            ctx.released_resume_pos_ms = None;
        }
    }
}

pub fn is_system_dark_mode() -> bool {
    jni_is_system_dark_mode()
}

pub fn has_storage_permission() -> bool {
    jni_has_storage_permission()
}

pub fn request_storage_permission() {
    jni_request_storage_permission();
}

/// Memperbarui notifikasi Android + MediaSession (cover, judul, artis, album, status & posisi).
pub fn push_notification_update(force: bool) {
    let Some(lock) = BG_CTX.get() else { return };
    let payload = {
        let Ok(mut ctx) = lock.lock() else { return };
        let Some(idx) = ctx.queue_index else { return };
        let Some(track) = ctx.queue.get(idx).cloned() else { return };

        let snap = ctx.audio.snapshot();
        let playing = snap.status == PlaybackStatus::Playing || snap.status == PlaybackStatus::Loading;
        let dur_ms = snap.duration_ms.max(track.duration_ms.max(0) as u64);
        let pos_ms = snap.position_ms;

        let track_changed = ctx.last_track_id != track.id;
        let play_changed = ctx.last_playing != playing;
        let cover_changed = ctx.last_cover_key != track.cover_hash;
        let periodic_due = playing && ctx.last_sync.elapsed() >= Duration::from_secs(3);

        if !force && !track_changed && !play_changed && !cover_changed && !periodic_due {
            return;
        }

        let cover_bytes = if !track.cover_hash.is_empty() && (cover_changed || force) {
            ctx.store
                .read_or_write_cover(&track.cover_hash, None)
                .ok()
                .flatten()
                .and_then(|p| std::fs::read(p).ok())
        } else {
            None
        };

        if cover_bytes.is_some() || track.cover_hash.is_empty() {
            ctx.last_cover_key = track.cover_hash.clone();
        }
        ctx.last_track_id = track.id.clone();
        ctx.last_playing = playing;
        ctx.last_sync = Instant::now();

        (
            track.title,
            track.artist,
            track.album,
            playing,
            pos_ms,
            dur_ms,
            track.cover_hash,
            cover_bytes,
        )
    };

    jni_start_or_update(
        &payload.0,
        &payload.1,
        &payload.2,
        payload.3,
        payload.4,
        payload.5,
        &payload.6,
        payload.7.as_deref(),
    );
}

/// Dipanggil ketika cover baru selesai diunduh agar notifikasi segera menampilkan artwork.
pub fn notify_cover_ready(hash: &str) {
    let Some(lock) = BG_CTX.get() else { return };
    let should_refresh = {
        let Ok(mut ctx) = lock.lock() else { return };
        let matches = ctx
            .queue_index
            .and_then(|i| ctx.queue.get(i))
            .map(|t| t.cover_hash == hash)
            .unwrap_or(false);
        if matches {
            ctx.last_cover_key.clear();
        }
        matches
    };
    if should_refresh {
        push_notification_update(true);
    }
}

pub fn stop_notification_service() {
    if let Some(lock) = BG_CTX.get() {
        if let Ok(mut ctx) = lock.lock() {
            ctx.last_playing = false;
            ctx.last_track_id.clear();
            ctx.last_cover_key.clear();
        }
    }
    jni_stop_service();
}

pub fn request_notification_permission() {
    jni_request_notification_permission();
}

// ── Background Supervisor Thread ────────────────────────────────────────────

fn spawn_supervisor_thread() {
    let _ = std::thread::Builder::new()
        .name("banksal-bg-supervisor".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(500));
            let Some(lock) = BG_CTX.get() else { continue };
            let ended_and_ready = {
                let Ok(mut ctx) = lock.lock() else { continue };
                if ctx.queue.is_empty() || ctx.queue_index.is_none() {
                    continue;
                }
                let snap = ctx.audio.snapshot();
                if snap.status == PlaybackStatus::Ended && !ctx.auto_advancing {
                    ctx.auto_advancing = true;
                    true
                } else {
                    false
                }
            };

            if ended_and_ready {
                handle_advance_in_background(1, 0);
            } else {
                push_notification_update(false);
            }
        });
}

fn handle_media_action(action: i32, seek_ms: i64) {
    match action {
        1 => {
            // PLAY
            let Some(lock) = BG_CTX.get() else { return };
            let (audio, status, cb, has_cur, resume_pos) = {
                let Ok(mut ctx) = lock.lock() else { return };
                let rp = ctx.released_resume_pos_ms.take();
                (
                    ctx.audio.clone(),
                    ctx.audio.snapshot().status,
                    ctx.on_event.clone(),
                    ctx.queue_index.is_some(),
                    rp,
                )
            };
            if let Some(pos) = resume_pos {
                if has_cur {
                    handle_advance_in_background(0, pos);
                    return;
                }
            }
            match status {
                PlaybackStatus::Paused | PlaybackStatus::Loading => {
                    audio.resume();
                    cb(BgUiEvent::PlayStateChanged(true));
                    push_notification_update(true);
                }
                PlaybackStatus::Playing => {
                    push_notification_update(true);
                }
                _ => {
                    if has_cur {
                        handle_advance_in_background(0, 0);
                    }
                }
            }
        }
        2 => {
            // PAUSE
            let Some(lock) = BG_CTX.get() else { return };
            let (audio, cb) = {
                let Ok(ctx) = lock.lock() else { return };
                (ctx.audio.clone(), ctx.on_event.clone())
            };
            audio.pause();
            cb(BgUiEvent::PlayStateChanged(false));
            push_notification_update(true);
        }
        3 => {
            // PREV
            handle_advance_in_background(-1, 0);
        }
        4 => {
            // NEXT
            handle_advance_in_background(1, 0);
        }
        5 => {
            // STOP
            let Some(lock) = BG_CTX.get() else { return };
            let (audio, cb) = {
                let Ok(mut ctx) = lock.lock() else { return };
                ctx.released_resume_pos_ms = None;
                (ctx.audio.clone(), ctx.on_event.clone())
            };
            audio.stop_and_release_sync();
            stop_notification_service();
            cb(BgUiEvent::Stopped);
        }
        6 => {
            // SEEK
            let Some(lock) = BG_CTX.get() else { return };
            let audio = {
                let Ok(ctx) = lock.lock() else { return };
                ctx.audio.clone()
            };
            audio.seek_ms(seek_ms.max(0) as u64);
            push_notification_update(true);
        }
        7 => {
            // TASK REMOVED (swipe dari Recent Apps) -> lepas USB DAC secara sinkron!
            let Some(lock) = BG_CTX.get() else { return };
            let audio = {
                let Ok(ctx) = lock.lock() else { return };
                ctx.audio.clone()
            };
            audio.stop_and_release_sync();
        }
        8 => {
            // AUDIOFOCUS_LOSS -> simpan posisi & lepas USB DAC agar aplikasi lain langsung berbunyi
            let Some(lock) = BG_CTX.get() else { return };
            let (audio, cb) = {
                let Ok(mut ctx) = lock.lock() else { return };
                let pos = ctx.audio.snapshot().position_ms;
                ctx.released_resume_pos_ms = Some(pos);
                (ctx.audio.clone(), ctx.on_event.clone())
            };
            audio.stop_and_release_sync();
            cb(BgUiEvent::PlayStateChanged(false));
            push_notification_update(true);
        }
        _ => {}
    }
}

fn resolve_local_track_path(track: &PlayerTrack) -> Option<PathBuf> {
    if let Some(p) = track.id.strip_prefix("local::") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    None
}

fn handle_advance_in_background(delta: isize, start_pos_ms: u64) {
    let Some(lock) = BG_CTX.get() else { return };
    let next_job = {
        let Ok(mut ctx) = lock.lock() else { return };
        let len = ctx.queue.len();
        if len == 0 {
            ctx.auto_advancing = false;
            return;
        }
        let cur = ctx.queue_index.unwrap_or(0).min(len - 1);
        let target = if delta == 0 {
            Some(cur)
        } else if ctx.shuffle_on && len > 1 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let mut pick = seed % len;
            if pick == cur {
                pick = (pick + 1) % len;
            }
            Some(pick)
        } else if delta > 0 {
            let nxt = cur + delta as usize;
            if nxt >= len {
                if ctx.repeat_on {
                    Some(0)
                } else {
                    None
                }
            } else {
                Some(nxt)
            }
        } else {
            let prev = if cur == 0 {
                if ctx.repeat_on {
                    len - 1
                } else {
                    0
                }
            } else {
                cur - 1
            };
            Some(prev)
        };

        let Some(target_idx) = target else {
            ctx.auto_advancing = false;
            let audio = ctx.audio.clone();
            let cb = ctx.on_event.clone();
            drop(ctx);
            audio.stop_and_release_sync();
            stop_notification_service();
            cb(BgUiEvent::Stopped);
            return;
        };

        ctx.queue_index = Some(target_idx);
        ctx.auto_advancing = false;
        ctx.released_resume_pos_ms = None;
        let track = ctx.queue[target_idx].clone();
        (
            target_idx,
            track,
            ctx.audio.clone(),
            ctx.rt.clone(),
            ctx.store.clone(),
            ctx.client.clone(),
            ctx.exclusive,
            ctx.on_event.clone(),
        )
    };

    let (target_idx, track, audio, rt, store, client, exclusive, cb) = next_job;

    if let Some(local_path) = resolve_local_track_path(&track)
        .or_else(|| store.get_cached_track_path(&track.id).ok().flatten())
    {
        audio.play_at(
            AudioInput::LocalFile {
                path: local_path,
                codec_hint: track.codec.clone(),
            },
            None,
            exclusive,
            start_pos_ms,
        );
    } else if let Some(cli) = client {
        let (tid, codec, dur) = (track.id.clone(), track.codec.clone(), track.duration_ms);
        let cb_err = cb.clone();
        let cli_stream = cli.clone();
        rt.spawn(async move {
            match cli_stream.track_stream(&tid).await {
                Ok(stream) => {
                    let url = cli_stream.resolve_asset_url(&stream.url);
                    audio.play_at(
                        AudioInput::HttpUrl {
                            url,
                            codec_hint: codec,
                        },
                        None,
                        exclusive,
                        start_pos_ms,
                    );
                    push_notification_update(true);
                }
                Err(err) => cb_err(BgUiEvent::Error(format!(
                    "Gagal memutar di latar belakang: {err}"
                ))),
            }
        });
        let tid_hist = track.id.clone();
        rt.spawn(async move {
            let _ = cli.record_history(&tid_hist, dur).await;
        });
    }

    push_notification_update(true);
    cb(BgUiEvent::TrackChanged(target_idx));
}

// ── JNI Bindings (hanya dikompilasi di target Android) ──────────────────────

#[cfg(target_os = "android")]
mod jni_bridge {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    use jni::objects::{GlobalRef, JClass, JObject, JValue};
    use jni::sys::{jint, jlong};
    use jni::{JNIEnv, JavaVM, NativeMethod};

    static SERVICE_CLASS: OnceLock<GlobalRef> = OnceLock::new();

    #[unsafe(no_mangle)]
    pub extern "C" fn Java_id_banksal_player_BanksalMediaService_nativeOnMediaAction(
        _env: JNIEnv<'_>,
        _cls: JClass<'_>,
        action: jint,
        seek_ms: jlong,
    ) {
        super::handle_media_action(action, seek_ms);
    }

    fn with_service_class<R, F>(default: R, f: F) -> R
    where
        F: FnOnce(&mut JNIEnv<'_>, &JClass<'_>, &JObject<'_>) -> R,
    {
        let ctx = ndk_context::android_context();
        if ctx.vm().is_null() || ctx.context().is_null() {
            return default;
        }
        let Ok(vm) = (unsafe { JavaVM::from_raw(ctx.vm().cast()) }) else {
            return default;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return default;
        };
        let activity = unsafe { JObject::from_raw(ctx.context().cast()) };

        let cls_ref = SERVICE_CLASS.get_or_init(|| {
            let Ok(loader) = env
                .call_method(&activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])
                .and_then(|v| v.l())
            else {
                let _ = env.exception_clear();
                panic!("ClassLoader Android tidak tersedia");
            };
            let cname = env
                .new_string("id.banksal.player.BanksalMediaService")
                .expect("new_string");
            let loaded = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&cname)],
                )
                .and_then(|v| v.l())
                .expect("BanksalMediaService.class tidak ditemukan di classes.dex");

            // Daftarkan fungsi native secara eksplisit agar Java tidak bergantung pada
            // `System.loadLibrary` (NativeActivity memuat .so via dlopen C++).
            let cls_tmp: JClass<'_> = loaded.into();
            let methods = [NativeMethod {
                name: "nativeOnMediaAction".into(),
                sig: "(IJ)V".into(),
                fn_ptr: Java_id_banksal_player_BanksalMediaService_nativeOnMediaAction as *mut c_void,
            }];
            let _ = env.register_native_methods(&cls_tmp, &methods);
            let _ = env.exception_clear();
            env.new_global_ref(cls_tmp).expect("new_global_ref")
        });

        let cls: &JClass<'_> = cls_ref.as_obj().into();
        let res = f(&mut env, cls, &activity);
        let _ = env.exception_clear();
        res
    }

    pub fn is_system_dark_mode() -> bool {
        with_service_class(true, |env, cls, activity| {
            env.call_static_method(
                cls,
                "isSystemDarkMode",
                "(Landroid/content/Context;)Z",
                &[JValue::Object(activity)],
            )
            .ok()
            .and_then(|v| v.z().ok())
            .unwrap_or(true)
        })
    }

    pub fn has_storage_permission() -> bool {
        with_service_class(false, |env, cls, activity| {
            env.call_static_method(
                cls,
                "hasStoragePermission",
                "(Landroid/content/Context;)Z",
                &[JValue::Object(activity)],
            )
            .ok()
            .and_then(|v| v.z().ok())
            .unwrap_or(false)
        })
    }

    pub fn request_storage_permission() {
        with_service_class((), |env, cls, activity| {
            let _ = env.call_static_method(
                cls,
                "requestStoragePermissionIfNeeded",
                "(Landroid/content/Context;)V",
                &[JValue::Object(activity)],
            );
        });
    }

    pub fn request_notification_permission() {
        with_service_class((), |env, cls, activity| {
            let _ = env.call_static_method(
                cls,
                "requestNotificationPermissionIfNeeded",
                "(Landroid/content/Context;)V",
                &[JValue::Object(activity)],
            );
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_or_update(
        title: &str,
        artist: &str,
        album: &str,
        playing: bool,
        pos_ms: u64,
        dur_ms: u64,
        cover_key: &str,
        cover_bytes: Option<&[u8]>,
    ) {
        with_service_class((), |env, cls, activity| {
            let Ok(j_title) = env.new_string(title) else { return };
            let Ok(j_artist) = env.new_string(artist) else { return };
            let Ok(j_album) = env.new_string(album) else { return };
            let Ok(j_key) = env.new_string(cover_key) else { return };
            let j_bytes = match cover_bytes {
                Some(b) if !b.is_empty() => env
                    .byte_array_from_slice(b)
                    .map(JObject::from)
                    .unwrap_or_else(|_| JObject::null()),
                _ => JObject::null(),
            };

            let _ = env.call_static_method(
                cls,
                "startOrUpdate",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZJJLjava/lang/String;[B)V",
                &[
                    JValue::Object(activity),
                    JValue::Object(&j_title),
                    JValue::Object(&j_artist),
                    JValue::Object(&j_album),
                    JValue::Bool(if playing { 1 } else { 0 }),
                    JValue::Long(pos_ms as i64),
                    JValue::Long(dur_ms as i64),
                    JValue::Object(&j_key),
                    JValue::Object(&j_bytes),
                ],
            );
        });
    }

    pub fn stop_service() {
        with_service_class((), |env, cls, activity| {
            let _ = env.call_static_method(
                cls,
                "stopService",
                "(Landroid/content/Context;)V",
                &[JValue::Object(activity)],
            );
        });
    }
}

#[cfg(target_os = "android")]
use jni_bridge::{
    has_storage_permission as jni_has_storage_permission,
    is_system_dark_mode as jni_is_system_dark_mode,
    request_notification_permission as jni_request_notification_permission,
    request_storage_permission as jni_request_storage_permission,
    start_or_update as jni_start_or_update,
    stop_service as jni_stop_service,
};

#[cfg(not(target_os = "android"))]
fn jni_is_system_dark_mode() -> bool {
    true
}

#[cfg(not(target_os = "android"))]
fn jni_has_storage_permission() -> bool {
    true
}

#[cfg(not(target_os = "android"))]
fn jni_request_storage_permission() {}

#[cfg(not(target_os = "android"))]
fn jni_request_notification_permission() {}

#[cfg(not(target_os = "android"))]
#[allow(clippy::too_many_arguments)]
fn jni_start_or_update(
    _title: &str,
    _artist: &str,
    _album: &str,
    _playing: bool,
    _pos_ms: u64,
    _dur_ms: u64,
    _cover_key: &str,
    _cover_bytes: Option<&[u8]>,
) {
}

#[cfg(not(target_os = "android"))]
fn jni_stop_service() {}
