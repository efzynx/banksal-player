#[cfg(target_os = "android")]
use std::sync::Arc;

#[cfg(target_os = "android")]
use banksal_core::{AudioEngine, BanksalClient, LocalStore};

slint::include_modules!();

/// Titik masuk resmi Android NativeActivity melalui backend `slint` + `android-activity`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("gagal menginisialisasi Slint Android backend");

    let rt = Arc::new(tokio::runtime::Runtime::new().expect("tokio runtime"));
    let ui = MobileWindow::new().expect("gagal membuat MobileWindow");
    let audio = Arc::new(AudioEngine::start(0.9, false));

    let ui_w = ui.as_weak();
    let rt_login = rt.clone();
    ui.on_login(move |server, user, pass| {
        let srv = server.to_string();
        let usr = user.to_string();
        let pwd = pass.to_string();
        let ui_cb = ui_w.clone();
        rt_login.spawn(async move {
            let ok = async {
                let cli = BanksalClient::new(&srv, None)?;
                cli.login_and_mint_token(&usr, &pwd, "BANKSAL Android")
                    .await
            }
            .await;
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(u) = ui_cb.upgrade() {
                    match ok {
                        Ok(_) => u.set_logged_in(true),
                        Err(err) => u.set_status_text(err.to_string().into()),
                    }
                }
            });
        });
    });

    let audio_ctl = audio.clone();
    ui.on_toggle_play(move || {
        let snap = audio_ctl.snapshot();
        if snap.status == banksal_core::PlaybackStatus::Playing {
            audio_ctl.pause();
        } else {
            audio_ctl.resume();
        }
    });

    if let Ok(store) = LocalStore::open_default() {
        if let Ok((cnt, bytes)) = store.cache_total_bytes() {
            ui.set_offline_summary(
                format!("{cnt} FLAC · {:.1} MB", (bytes as f64) / (1024.0 * 1024.0)).into(),
            );
        }
    }

    ui.run().expect("event loop Android berhenti tak terduga");
}
