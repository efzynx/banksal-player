//! Jembatan JNI ke `id.banksal.player.PlayerService` (Java).
//!
//! Android tidak mengizinkan audio latar belakang tanpa `ForegroundService` +
//! `MediaSession`, jadi modul ini:
//! 1. menyalakan service (`startForegroundService`) saat pemutaran dimulai,
//! 2. mengirim metadata/status ke notifikasi lewat `PlayerService.updateState`,
//! 3. menerima perintah tombol MediaSession lewat `nativeCommand` dan
//!    meneruskannya ke event loop Slint (`MediaCommand`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use jni::objects::{JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use slint::android::AndroidApp;

use crate::{push_media_command, MediaCommand};

const SERVICE_CLASS: &str = "id/banksal/player/PlayerService";

static VM_PTR: AtomicUsize = AtomicUsize::new(0);
static ACTIVITY_PTR: AtomicUsize = AtomicUsize::new(0);
static NOW_PLAYING: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

/// Simpan pointer JVM + Activity global milik `AndroidApp` sebelum `app`
/// dipindahkan ke backend Slint.
pub fn capture_jvm(app: &AndroidApp) {
    VM_PTR.store(app.vm_as_ptr() as usize, Ordering::Relaxed);
    ACTIVITY_PTR.store(app.activity_as_ptr() as usize, Ordering::Relaxed);
}

fn with_env<F: FnOnce(&mut JNIEnv)>(f: F) {
    let raw = VM_PTR.load(Ordering::Relaxed) as *mut jni::sys::JavaVM;
    if raw.is_null() {
        return;
    }
    // SAFETY: pointer berasal dari `AndroidApp`; JVM hidup selama proses.
    let Ok(vm) = (unsafe { JavaVM::from_raw(raw) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    f(&mut env);
}

fn application_context<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JObject<'a>> {
    let raw = ACTIVITY_PTR.load(Ordering::Relaxed) as jni::sys::jobject;
    if raw.is_null() {
        return Err(jni::errors::Error::NullPtr("activity"));
    }
    // SAFETY: ini referensi global milik `AndroidApp`; jangan sampai dihapus.
    let activity = std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(raw) });
    env.call_method(
        &*activity,
        "getApplicationContext",
        "()Landroid/content/Context;",
        &[],
    )?
    .l()
}

fn put_string_extra(env: &mut JNIEnv, intent: &JObject, key: &str, value: &str) {
    let Ok(k) = env.new_string(key) else { return };
    let Ok(v) = env.new_string(value) else { return };
    let _ = env.call_method(
        intent,
        "putExtra",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&k), JValue::Object(&v)],
    );
}

fn send_service_action(env: &mut JNIEnv, action: &str, title: &str, artist: &str) {
    let Ok(ctx) = application_context(env) else {
        return;
    };
    let Ok(class) = env.find_class(SERVICE_CLASS) else {
        return;
    };
    let Ok(intent) = env.new_object(
        "android/content/Intent",
        "(Landroid/content/Context;Ljava/lang/Class;)V",
        &[JValue::Object(&ctx), JValue::Object(&class)],
    ) else {
        return;
    };
    let Ok(action_str) = env.new_string(action) else {
        return;
    };
    let _ = env.call_method(
        &intent,
        "setAction",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&action_str)],
    );
    if !title.is_empty() {
        put_string_extra(env, &intent, "title", title);
    }
    if !artist.is_empty() {
        put_string_extra(env, &intent, "artist", artist);
    }

    let _ = env.call_method(
        &ctx,
        "startForegroundService",
        "(Landroid/content/Intent;)Landroid/content/ComponentName;",
        &[JValue::Object(&intent)],
    );
}

/// Nyalakan foreground service + notifikasi media.
pub fn start_foreground(title: &str, artist: &str) {
    if let Ok(mut now) = NOW_PLAYING.lock() {
        *now = (title.to_string(), artist.to_string());
    }
    with_env(|env| {
        send_service_action(env, "id.banksal.player.action.START", title, artist);
    });
    publish_state(false, 0, 0);
}

/// Kirim status pemutaran terbaru ke MediaSession/notifikasi.
pub fn publish_state(playing: bool, position_ms: i64, duration_ms: i64) {
    let (title, artist) = NOW_PLAYING.lock().map(|n| n.clone()).unwrap_or_default();
    with_env(|env| {
        let Ok(t) = env.new_string(&title) else { return };
        let Ok(a) = env.new_string(&artist) else { return };
        let Ok(class) = env.find_class(SERVICE_CLASS) else {
            return;
        };
        let t: JObject = t.into();
        let a: JObject = a.into();
        let _ = env.call_static_method(
            &class,
            "updateState",
            "(Ljava/lang/String;Ljava/lang/String;ZJJ)V",
            &[
                JValue::Object(&t),
                JValue::Object(&a),
                JValue::Bool(playing as u8),
                JValue::Long(position_ms),
                JValue::Long(duration_ms),
            ],
        );
    });
}

/// Hentikan foreground service beserta notifikasinya.
pub fn stop_foreground() {
    with_env(|env| {
        send_service_action(env, "id.banksal.player.action.STOP", "", "");
    });
}

/// Minta izin `POST_NOTIFICATIONS` (Android 13+) agar notifikasi media tampil.
pub fn request_notification_permission() {
    with_env(|env| {
        let raw = ACTIVITY_PTR.load(Ordering::Relaxed) as jni::sys::jobject;
        if raw.is_null() {
            return;
        }
        let activity = std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(raw) });
        let Ok(class) = env.find_class(SERVICE_CLASS) else {
            return;
        };
        let _ = env.call_static_method(
            &class,
            "ensureNotificationPermission",
            "(Landroid/app/Activity;)V",
            &[JValue::Object(&*activity)],
        );
    });
}

fn map_command(command: i32) -> Option<MediaCommand> {
    match command {
        1 => Some(MediaCommand::Toggle),
        2 => Some(MediaCommand::Prev),
        3 => Some(MediaCommand::Next),
        4 => Some(MediaCommand::Stop),
        5 => Some(MediaCommand::Play),
        6 => Some(MediaCommand::Pause),
        _ => None,
    }
}

/// Dipanggil Java dari `PlayerService` saat tombol notifikasi/MediaSession ditekan.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_banksal_player_PlayerService_nativeCommand<'local>(
    mut _env: JNIEnv<'local>,
    _class: JClass<'local>,
    command: jni::sys::jint,
) {
    if let Some(cmd) = map_command(command) {
        push_media_command(cmd);
    }
}

/// Cadangan bila Java perlu membaca judul/artis terakhir dari sisi Rust.
#[unsafe(no_mangle)]
pub extern "system" fn Java_id_banksal_player_PlayerService_nativeNowPlaying<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let (title, artist) = NOW_PLAYING.lock().map(|n| n.clone()).unwrap_or_default();
    let text = if title.is_empty() {
        "BANKSAL Player".to_string()
    } else if artist.is_empty() {
        title
    } else {
        format!("{title} — {artist}")
    };
    env.new_string(text).unwrap_or_else(|_| JString::default())
}