#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod dto;
mod media;
mod protocol;
mod state;
mod tray;

use std::sync::{Arc, Mutex};

use banksal_core::LocalStore;
use tauri::{Manager, WindowEvent};
use tokio::runtime::Runtime;

use crate::media::OsMediaController;
use crate::playback::{handle_os_media_cmd, handle_tray_cmd, spawn_playback_tick_loop, sync_tray_and_media};
use crate::state::AppState;
use crate::tray::{TrayController, TraySnapshot};

mod playback;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();

    let rt = Arc::new(Runtime::new()?);
    let store = Arc::new(LocalStore::open_default()?);
    let settings = store.load_settings().unwrap_or_default();

    let shared_state = Arc::new(Mutex::new(AppState::new(rt.clone(), store, settings)));
    let proto_state = shared_state.clone();
    let setup_state = shared_state.clone();
    let close_state = shared_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(shared_state)
        .register_asynchronous_uri_scheme_protocol(
            "banksal-cover",
            move |_ctx, req, responder| {
                protocol::handle_cover_protocol_async(proto_state.clone(), req, responder);
            },
        )
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let win = app.get_webview_window("main");
            if let Some(ref w) = win {
                if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/128x128.png")) {
                    let _ = w.set_icon(icon);
                }
                // Gunakan CacheModel::DocumentViewer pada WebKitGTK agar tidak menimbun
                // bitmap gambar terdekode & halaman lama hingga ratusan MB di RAM.
                #[cfg(target_os = "linux")]
                {
                    use webkit2gtk::{CacheModel, WebContextExt, WebViewExt};
                    let _ = w.with_webview(|wv| {
                        if let Some(ctx) = wv.inner().context() {
                            ctx.set_cache_model(CacheModel::DocumentViewer);
                        }
                    });
                }
            }

            // Pasang OS Media Controls (MPRIS Linux / SMTC Windows)
            let media_app = app_handle.clone();
            let media_state = setup_state.clone();
            let media = OsMediaController::start(win.as_ref(), move |cmd| {
                handle_os_media_cmd(&media_app, &media_state, cmd);
            });

            // Pasang System Tray (ksni Linux / tray-icon Windows)
            let tray_app = app_handle.clone();
            let tray_state = setup_state.clone();
            let bg_enabled = { setup_state.lock().unwrap().settings.background_playback };
            let tray = TrayController::spawn(
                app_handle.clone(),
                &rt,
                TraySnapshot {
                    playing: false,
                    title: "Belum ada lagu diputar".into(),
                    artist: "BANKSAL".into(),
                    window_visible: true,
                    background_playback: bg_enabled,
                },
                move |cmd| {
                    handle_tray_cmd(&tray_app, &tray_state, cmd);
                },
            );

            {
                let mut st = setup_state.lock().unwrap();
                st.media = Some(media);
                st.tray = Some(tray);
            }

            // Mulai loop sinkronisasi playback, lirik, gapless & sleep timer
            spawn_playback_tick_loop(app_handle.clone(), setup_state.clone());

            // Auto-scan musik lokal di latar belakang saat aplikasi dibuka agar tidak perlu rescan manual
            commands::spawn_local_music_autoscan(app_handle, setup_state.clone());
            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let bg = { close_state.lock().unwrap().settings.background_playback };
                if bg {
                    api.prevent_close();
                    let _ = window.hide();
                    if let Ok(mut st) = close_state.lock() {
                        st.window_visible = false;
                        sync_tray_and_media(&mut st);
                    }
                } else if let Ok(st) = close_state.lock() {
                    st.save_playback_session();
                    st.audio.stop_and_release_sync();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::login_credentials,
            commands::login_token,
            commands::logout,
            commands::switch_account,
            commands::remove_account,
            commands::refresh_account_data,
            commands::get_home_data,
            commands::load_library,
            commands::open_album_detail,
            commands::inspect_track,
            commands::play_track_in_list,
            commands::play_album,
            commands::play_queue_index,
            commands::toggle_play,
            commands::prev_track,
            commands::next_track,
            commands::seek_ratio,
            commands::seek_ms,
            commands::set_volume,
            commands::toggle_mute,
            commands::toggle_shuffle,
            commands::cycle_repeat,
            commands::queue_remove,
            commands::queue_move,
            commands::queue_clear_upcoming,
            commands::save_queue_playlist,
            commands::switch_lyrics_source,
            commands::step_lyric_offset,
            commands::set_sleep_timer,
            commands::get_collections_data,
            commands::select_playlist,
            commands::create_playlist,
            commands::delete_playlist,
            commands::toggle_favorite,
            commands::get_vault_data,
            commands::toggle_vault_group,
            commands::toggle_vault_select,
            commands::toggle_vault_group_select,
            commands::select_all_vault,
            commands::refresh_vault,
            commands::upload_vault_files,
            commands::delete_vault_tracks,
            commands::set_vault_visibility,
            commands::save_vault_metadata,
            commands::get_offline_data,
            commands::toggle_offline_group,
            commands::get_download_queue,
            commands::cancel_download,
            commands::cancel_all_downloads,
            commands::retry_download,
            commands::remove_download_item,
            commands::clear_finished_downloads,
            commands::toggle_cache,
            commands::cache_album,
            commands::remove_offline_target,
            commands::clear_offline_cache,
            commands::scan_local_music,
            commands::get_settings_data,
            commands::scan_dacs,
            commands::select_device,
            commands::select_dac,
            commands::update_audio_settings,
            commands::update_dsp_settings,
            commands::cycle_eq_preset,
            commands::import_autoeq,
            commands::save_output_profile,
            commands::update_stream_cache,
            commands::clear_stream_cache,
            commands::update_ui_settings,
            commands::get_profile_data,
            commands::refresh_stats,
            commands::save_profile,
            commands::change_password,
            commands::upload_avatar,
            commands::delete_avatar,
            commands::open_web_player,
            commands::get_playback_state,
        ])
        .run(tauri::generate_context!())?;

    Ok(())
}
