use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use banksal_core::lyrics::{
    clean_lyric_lines, clean_plain_lyrics, fetch_lyrics_from_provider, fetch_online_lyrics,
};
use banksal_core::{AudioInput, PlaybackStatus, PlayerTrack};
use tauri::{AppHandle, Emitter, Manager};

use crate::dto::PlaybackTickDto;
use crate::media::OsMediaCmd;
use crate::state::{
    build_shuffle_order, dedup_queue_with_target, find_active_lyric_index, format_ms,
    is_snapshot_buffering, resolve_next_queue_index, AppState,
};
use crate::tray::{TrayCmd, TraySnapshot};

pub fn emit_playback_state(app: &AppHandle, state: &Arc<Mutex<AppState>>) {
    emit_playback_state_with_playing(app, state, None);
}

pub fn emit_playback_state_with_playing(
    app: &AppHandle,
    state: &Arc<Mutex<AppState>>,
    playing_override: Option<bool>,
) {
    let (mut pb, pipe) = {
        let st = state.lock().unwrap();
        (st.build_playback_state_dto(), st.build_pipeline_dto())
    };
    if let Some(p) = playing_override {
        pb.playing = p;
        if !p {
            pb.buffering = false;
        }
    }
    let _ = app.emit("playback:state", pb);
    let _ = app.emit("pipeline:update", pipe);
}

pub fn emit_toast(app: &AppHandle, msg: impl Into<String>) {
    let _ = app.emit("status:toast", msg.into());
}

fn codec_hint_for_track(t: &PlayerTrack) -> String {
    let c = t.codec.trim().to_ascii_lowercase();
    if !c.is_empty() {
        return c;
    }
    let ct = t.container.trim().to_ascii_lowercase();
    if !ct.is_empty() {
        return ct;
    }
    "flac".to_string()
}

fn local_path_for_track(t: &PlayerTrack) -> Option<PathBuf> {
    if let Some(rest) = t.id.strip_prefix("local::") {
        let p = PathBuf::from(rest);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn sync_tray_and_media(state: &mut AppState) {
    let snap = state.audio.snapshot();
    let playing = snap.status == PlaybackStatus::Playing;
    let cur = state.current_track().cloned();
    let cur_id = cur.as_ref().map(|t| t.id.clone()).unwrap_or_default();

    if state.last_tray_playing != playing || state.last_tray_track_id != cur_id {
        state.last_tray_playing = playing;
        state.last_tray_track_id = cur_id.clone();
        if let Some(ref tray) = state.tray {
            tray.update(
                &state.rt,
                TraySnapshot {
                    playing,
                    title: cur
                        .as_ref()
                        .map(|t| t.title.clone())
                        .unwrap_or_else(|| "Belum ada lagu diputar".into()),
                    artist: cur
                        .as_ref()
                        .map(|t| t.artist.clone())
                        .unwrap_or_else(|| "BANKSAL".into()),
                    window_visible: state.window_visible,
                    background_playback: state.settings.background_playback,
                },
            );
        }
    }

    if state.last_media_track_id != cur_id {
        state.last_media_track_id = cur_id;
        if let (Some(ref t), Some(ref mut media)) = (&cur, &mut state.media) {
            let cover_uri = if !t.cover_hash.is_empty() {
                state
                    .store
                    .read_or_write_cover(&t.cover_hash, None)
                    .ok()
                    .flatten()
                    .map(|p| format!("file://{}", p.display()))
            } else {
                None
            };
            media.set_metadata(
                &t.title,
                &t.artist,
                &t.album,
                t.duration_ms.max(0) as u64,
                cover_uri.as_deref(),
            );
        }
    }

    state.media_pos_ticks = state.media_pos_ticks.wrapping_add(1);
    if state.last_media_status != snap.status || state.media_pos_ticks % 10 == 0 {
        state.last_media_status = snap.status;
        if let Some(ref mut media) = state.media {
            media.set_playback(snap.status, snap.position_ms);
        }
    }
}

pub fn start_queue_at(
    app: &AppHandle,
    state: &Arc<Mutex<AppState>>,
    tracks: Vec<PlayerTrack>,
    idx: usize,
    start_pos_ms: u64,
) {
    if tracks.is_empty() {
        return;
    }
    let (deduped, mapped) = dedup_queue_with_target(tracks, idx);
    let target = mapped.min(deduped.len() - 1);

    {
        let mut st = state.lock().unwrap();
        st.queue = deduped;
        st.queue_index = Some(target);
        if st.shuffle_on {
            st.shuffle_order = build_shuffle_order(st.queue.len(), target);
        } else {
            st.shuffle_order.clear();
        }
    }

    play_current_queue_track(app, state, start_pos_ms);
}

pub fn play_current_queue_track(
    app: &AppHandle,
    state: &Arc<Mutex<AppState>>,
    explicit_start_ms: u64,
) {
    let (
        track,
        gen,
        store,
        audio,
        client,
        rt,
        preferred_device,
        exclusive,
        account_id,
        remember_pos,
        auto_lyrics,
        gapless,
        next_track,
    ) = {
        let mut st = state.lock().unwrap();
        let Some(trk) = st.current_track().cloned() else {
            return;
        };
        let gen = st.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
        st.last_ended_gen = None;
        st.lyrics.clear();
        st.plain_lyrics.clear();
        st.lyrics_source.clear();
        st.last_active_lyric_idx = -1;
        st.lyric_offset_ms = st.store.get_lyric_offset_ms(&trk.id).unwrap_or(0);
        st.audio.mark_loading();
        st.audio.clear_next();
        st.save_playback_session();

        if st.shuffle_on && !st.queue.is_empty() && st.shuffle_order.len() != st.queue.len() {
            let cur = st.queue_index.unwrap_or(0);
            st.shuffle_order = build_shuffle_order(st.queue.len(), cur);
        }

        let next_trk = st.queue_index.and_then(|cur| {
            if st.repeat_mode == "one" {
                st.queue.get(cur).cloned()
            } else {
                resolve_next_queue_index(
                    st.queue.len(),
                    cur,
                    1,
                    st.repeat_on,
                    st.shuffle_on,
                    &st.shuffle_order,
                )
                .and_then(|ni| st.queue.get(ni).cloned())
            }
        });

        let pref = if st.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(st.settings.output_device.clone())
        };

        (
            trk,
            gen,
            st.store.clone(),
            st.audio.clone(),
            st.client.clone(),
            st.rt.clone(),
            pref,
            st.settings.exclusive_bit_perfect,
            st.account_id.clone(),
            st.settings.remember_track_position,
            st.settings.auto_lyrics_enabled,
            st.settings.gapless_playback && !st.sleep_end_of_track,
            next_trk,
        )
    };

    emit_playback_state(app, state);

    let start_pos_ms = if explicit_start_ms > 0 {
        explicit_start_ms
    } else if remember_pos && !account_id.is_empty() {
        store
            .get_track_progress(&account_id, &track.id)
            .ok()
            .flatten()
            .and_then(|p| {
                let dur = track.duration_ms.max(0) as u64;
                if p.position_ms >= 5_000 && (dur == 0 || p.position_ms + 10_000 < dur) {
                    Some(p.position_ms)
                } else {
                    None
                }
            })
            .unwrap_or(0)
    } else {
        0
    };

    let app_clone = app.clone();
    let state_clone = state.clone();
    let track_for_play = track.clone();
    let client_for_play = client.clone();
    let store_for_play = store.clone();
    let audio_for_play = audio.clone();

    rt.spawn(async move {
        let input_res: Result<AudioInput, String> =
            if let Some(local_p) = local_path_for_track(&track_for_play) {
                Ok(AudioInput::LocalFile {
                    path: local_p,
                    codec_hint: codec_hint_for_track(&track_for_play),
                })
            } else if let Ok(Some(cached_p)) = store_for_play.get_cached_track_path(&track_for_play.id) {
                Ok(AudioInput::LocalFile {
                    path: cached_p,
                    codec_hint: codec_hint_for_track(&track_for_play),
                })
            } else if let Some(ref cli) = client_for_play {
                match cli.track_stream(&track_for_play.id).await {
                    Ok(stream) => {
                        let url = cli.resolve_asset_url(&stream.url);
                        let auth_header = cli.stream_auth_header(&stream);
                        let bps = if track_for_play.size_bytes > 0 && track_for_play.duration_ms > 1000
                        {
                            Some(
                                ((track_for_play.size_bytes as u64) * 1000)
                                    / (track_for_play.duration_ms as u64),
                            )
                        } else {
                            None
                        };
                        Ok(AudioInput::HttpUrl {
                            url,
                            codec_hint: codec_hint_for_track(&track_for_play),
                            expected_bytes_per_sec: bps,
                            auth_header,
                        })
                    }
                    Err(e) => Err(format!("Gagal memuat stream: {e}")),
                }
            } else {
                Err("Tidak terhubung ke server BANKSAL.".to_string())
            };

        let still_current = {
            let st = state_clone.lock().unwrap();
            st.playback_gen.load(Ordering::SeqCst) == gen
        };
        if !still_current {
            return;
        }

        match input_res {
            Ok(input) => {
                audio_for_play.play_at(input, preferred_device.clone(), exclusive, start_pos_ms);
                if let Some(ref cli) = client_for_play {
                    if track_for_play.scope != "local" {
                        let _ = cli.record_history(&track_for_play.id, 0).await;
                    }
                }
                emit_playback_state(&app_clone, &state_clone);

                // Preload gapless untuk lagu berikutnya
                if gapless {
                    if let Some(next_t) = next_track {
                        preload_next_track_async(
                            state_clone.clone(),
                            audio_for_play.clone(),
                            store_for_play.clone(),
                            client_for_play.clone(),
                            next_t,
                            gen,
                        )
                        .await;
                    }
                }
            }
            Err(err) => {
                audio_for_play.stop();
                emit_toast(&app_clone, err);
                emit_playback_state(&app_clone, &state_clone);
            }
        }
    });

    // Fetch lirik secara paralel tanpa memblokir pemutaran
    spawn_lyrics_fetch_for_track(
        app.clone(),
        state.clone(),
        track,
        gen,
        store,
        client,
        rt,
        auto_lyrics,
    );
}

async fn preload_next_track_async(
    state: Arc<Mutex<AppState>>,
    audio: Arc<banksal_core::AudioEngine>,
    store: Arc<banksal_core::LocalStore>,
    client: Option<banksal_core::BanksalClient>,
    next_t: PlayerTrack,
    gen: u64,
) {
    let next_input = if let Some(lp) = local_path_for_track(&next_t) {
        Some(AudioInput::LocalFile {
            path: lp,
            codec_hint: codec_hint_for_track(&next_t),
        })
    } else if let Ok(Some(cp)) = store.get_cached_track_path(&next_t.id) {
        Some(AudioInput::LocalFile {
            path: cp,
            codec_hint: codec_hint_for_track(&next_t),
        })
    } else if let Some(ref cli) = client {
        cli.track_stream(&next_t.id).await.ok().map(|s| {
            let url = cli.resolve_asset_url(&s.url);
            let auth_header = cli.stream_auth_header(&s);
            AudioInput::HttpUrl {
                url,
                codec_hint: codec_hint_for_track(&next_t),
                expected_bytes_per_sec: None,
                auth_header,
            }
        })
    } else {
        None
    };
    let still_same = {
        let st = state.lock().unwrap();
        st.playback_gen.load(Ordering::SeqCst) == gen && !st.sleep_end_of_track
    };
    if still_same {
        if let Some(ni) = next_input {
            audio.preload_next(ni);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_lyrics_fetch_for_track(
    app_lyr: AppHandle,
    state_lyr: Arc<Mutex<AppState>>,
    trk_lyr: PlayerTrack,
    gen: u64,
    store_lyr: Arc<banksal_core::LocalStore>,
    client_lyr: Option<banksal_core::BanksalClient>,
    rt: Arc<tokio::runtime::Runtime>,
    auto_lyrics: bool,
) {
    rt.spawn(async move {
        let mut found: Option<(Vec<banksal_core::LyricLine>, String, String)> = None;

        let trk_dur = trk_lyr.duration_ms;

        if let Ok(Some(cached)) = store_lyr.get_cached_lyrics(&trk_lyr.id) {
            let plausible = banksal_core::lyrics::lyrics_duration_plausible(&cached.0, trk_dur);
            if plausible && (!cached.0.is_empty() || !cached.1.trim().is_empty()) {
                found = Some(cached);
            }
        }

        if found.is_none() {
            if let Some(ref cli) = client_lyr {
                if trk_lyr.scope != "local" {
                    if let Ok(res) = cli.track_lyrics(&trk_lyr.id).await {
                        let lines = clean_lyric_lines(res.lines);
                        let plain = clean_plain_lyrics(&res.text);
                        if banksal_core::lyrics::lyrics_duration_plausible(&lines, trk_dur)
                            && (!lines.is_empty() || !plain.is_empty())
                        {
                            let _ = store_lyr.save_cached_lyrics(
                                &trk_lyr.id,
                                "Server",
                                &lines,
                                &plain,
                            );
                            found = Some((lines, plain, "Server".to_string()));
                        }
                    }
                }
            }
        }

        // Emit fallback segera agar lirik cepat muncul, lalu upgrade ke word-synced hanya jika
        // bukan pilihan manual user sebelumnya dan belum punya timing kata.
        let mut need_word_upgrade = false;
        if let Some((ref lines, ref plain, ref src)) = found {
            let is_manual_choice = src.ends_with("(Manual)");
            need_word_upgrade =
                auto_lyrics && !is_manual_choice && !banksal_core::lyrics::has_word_timing(lines);
            let updated = {
                let mut st = state_lyr.lock().unwrap();
                if st.playback_gen.load(Ordering::SeqCst) == gen {
                    st.lyrics = lines.clone();
                    st.plain_lyrics = plain.clone();
                    st.lyrics_source = src.clone();
                    true
                } else {
                    false
                }
            };
            if updated {
                emit_playback_state(&app_lyr, &state_lyr);
            }
        }

        if (found.is_none() && auto_lyrics) || need_word_upgrade {
            let online_opt = if need_word_upgrade {
                banksal_core::lyrics::fetch_word_synced_lyrics(
                    &trk_lyr.title,
                    &trk_lyr.artist,
                    &trk_lyr.album,
                    trk_lyr.duration_ms,
                )
                .await
            } else {
                fetch_online_lyrics(
                    &trk_lyr.title,
                    &trk_lyr.artist,
                    &trk_lyr.album,
                    trk_lyr.duration_ms,
                )
                .await
            };
            if let Some(online) = online_opt {
                let lines = clean_lyric_lines(online.lines);
                let plain = clean_plain_lyrics(&online.text);
                // Jika ini upgrade atas lirik yang sudah terverifikasi, pastikan teks kandidat benar-benar
                // cocok dengan lagu yang sama & punya word-timing agar tidak menimpa lirik yang benar.
                let upgrade_valid = if let Some((ref existing_lines, _, _)) = found {
                    banksal_core::lyrics::has_word_timing(&lines)
                        && (existing_lines.is_empty()
                            || banksal_core::lyrics::lyrics_text_compatible(existing_lines, &lines))
                } else {
                    true
                };
                if upgrade_valid && (!lines.is_empty() || !plain.is_empty()) {
                    let src = if online.source.is_empty() {
                        "Online".to_string()
                    } else {
                        online.source
                    };
                    let _ = store_lyr.save_cached_lyrics(&trk_lyr.id, &src, &lines, &plain);
                    let updated = {
                        let mut st = state_lyr.lock().unwrap();
                        if st.playback_gen.load(Ordering::SeqCst) == gen {
                            st.lyrics = lines;
                            st.plain_lyrics = plain;
                            st.lyrics_source = src;
                            true
                        } else {
                            false
                        }
                    };
                    if updated {
                        emit_playback_state(&app_lyr, &state_lyr);
                    }
                }
            }
        }
    });
}

pub fn switch_lyrics_provider(
    app: &AppHandle,
    state: &Arc<Mutex<AppState>>,
    provider: String,
) {
    let (trk, gen, client, store, rt) = {
        let st = state.lock().unwrap();
        let Some(t) = st.current_track().cloned() else {
            return;
        };
        (
            t,
            st.playback_gen.load(Ordering::SeqCst),
            st.client.clone(),
            st.store.clone(),
            st.rt.clone(),
        )
    };
    let app_c = app.clone();
    let state_c = state.clone();

    rt.spawn(async move {
        let fetched = if provider.eq_ignore_ascii_case("server") {
            if let Some(ref cli) = client {
                cli.track_lyrics(&trk.id).await.ok().map(|r| {
                    (
                        clean_lyric_lines(r.lines),
                        clean_plain_lyrics(&r.text),
                        "Server".to_string(),
                    )
                })
            } else {
                None
            }
        } else {
            fetch_lyrics_from_provider(
                &provider,
                &trk.title,
                &trk.artist,
                &trk.album,
                trk.duration_ms,
            )
            .await
            .map(|r| {
                (
                    clean_lyric_lines(r.lines),
                    clean_plain_lyrics(&r.text),
                    if r.source.is_empty() {
                        provider.clone()
                    } else {
                        r.source
                    },
                )
            })
        };

        if let Some((lines, plain, src)) = fetched {
            if !lines.is_empty() || !plain.is_empty() {
                let tagged_src = if !provider.eq_ignore_ascii_case("auto") && !src.ends_with("(Manual)") {
                    format!("{src} (Manual)")
                } else {
                    src
                };
                let _ = store.save_cached_lyrics(&trk.id, &tagged_src, &lines, &plain);
                let ok = {
                    let mut st = state_c.lock().unwrap();
                    if st.playback_gen.load(Ordering::SeqCst) == gen {
                        st.lyrics = lines;
                        st.plain_lyrics = plain;
                        st.lyrics_source = tagged_src;
                        true
                    } else {
                        false
                    }
                };
                if ok {
                    emit_playback_state(&app_c, &state_c);
                }
                return;
            }
        }
        emit_toast(&app_c, format!("Lirik tidak ditemukan di sumber {provider}."));
    });
}

pub fn toggle_play_or_resume(app: &AppHandle, state: &Arc<Mutex<AppState>>) {
    let action = {
        let st = state.lock().unwrap();
        let snap = st.audio.snapshot();
        match snap.status {
            PlaybackStatus::Playing => {
                st.audio.pause();
                st.save_playback_session();
                3 // paused
            }
            PlaybackStatus::Loading => {
                st.playback_gen.fetch_add(1, Ordering::SeqCst);
                st.audio.stop();
                st.save_playback_session();
                3 // cancelled pending load
            }
            PlaybackStatus::Paused => {
                st.audio.resume();
                4 // resumed
            }
            _ => {
                if st.current_track().is_some() {
                    1
                } else if !st.queue.is_empty() {
                    2
                } else {
                    0
                }
            }
        }
    };
    if action == 1 {
        play_current_queue_track(app, state, 0);
    } else if action == 2 {
        {
            let mut st = state.lock().unwrap();
            st.queue_index = Some(0);
        }
        play_current_queue_track(app, state, 0);
    } else if action == 3 {
        emit_playback_state_with_playing(app, state, Some(false));
    } else if action == 4 {
        emit_playback_state_with_playing(app, state, Some(true));
    } else {
        emit_playback_state(app, state);
    }
}

pub fn advance_queue(app: &AppHandle, state: &Arc<Mutex<AppState>>, delta: isize) {
    let next_idx = {
        let mut st = state.lock().unwrap();
        if st.queue.is_empty() {
            return;
        }
        let cur = st.queue_index.unwrap_or(0);
        if st.shuffle_on && st.shuffle_order.len() != st.queue.len() {
            st.shuffle_order = build_shuffle_order(st.queue.len(), cur);
        }
        let next = resolve_next_queue_index(
            st.queue.len(),
            cur,
            delta,
            st.repeat_on,
            st.shuffle_on,
            &st.shuffle_order,
        );
        if let Some(ni) = next {
            st.queue_index = Some(ni);
        }
        next
    };

    if next_idx.is_some() {
        play_current_queue_track(app, state, 0);
    } else {
        let st = state.lock().unwrap();
        st.audio.stop();
        drop(st);
        emit_playback_state(app, state);
    }
}

pub fn handle_os_media_cmd(app: &AppHandle, state: &Arc<Mutex<AppState>>, cmd: OsMediaCmd) {
    match cmd {
        OsMediaCmd::Play => {
            let st = state.lock().unwrap();
            if st.audio.snapshot().status == PlaybackStatus::Paused {
                st.audio.resume();
                drop(st);
                emit_playback_state_with_playing(app, state, Some(true));
            } else {
                drop(st);
                toggle_play_or_resume(app, state);
            }
        }
        OsMediaCmd::Pause => {
            let st = state.lock().unwrap();
            if st.audio.snapshot().status == PlaybackStatus::Loading {
                st.playback_gen.fetch_add(1, Ordering::SeqCst);
                st.audio.stop();
            } else {
                st.audio.pause();
            }
            st.save_playback_session();
            drop(st);
            emit_playback_state_with_playing(app, state, Some(false));
        }
        OsMediaCmd::Toggle => toggle_play_or_resume(app, state),
        OsMediaCmd::Next => advance_queue(app, state, 1),
        OsMediaCmd::Previous => advance_queue(app, state, -1),
        OsMediaCmd::Stop => {
            let st = state.lock().unwrap();
            st.playback_gen.fetch_add(1, Ordering::SeqCst);
            st.audio.clear_next();
            st.audio.stop();
            st.save_playback_session();
            drop(st);
            emit_playback_state_with_playing(app, state, Some(false));
        }
        OsMediaCmd::SeekToMs(ms) => {
            let st = state.lock().unwrap();
            st.audio.seek_ms(ms);
        }
        OsMediaCmd::SeekByMs(delta) => {
            let st = state.lock().unwrap();
            let cur = st.audio.snapshot().position_ms as i64;
            st.audio.seek_ms((cur + delta).max(0) as u64);
        }
    }
}

pub fn handle_tray_cmd(app: &AppHandle, state: &Arc<Mutex<AppState>>, cmd: TrayCmd) {
    match cmd {
        TrayCmd::ToggleWindow => {
            if let Some(win) = app.get_webview_window("main") {
                let visible = win.is_visible().unwrap_or(true);
                if visible {
                    let _ = win.hide();
                    if let Ok(mut st) = state.lock() {
                        st.window_visible = false;
                        sync_tray_and_media(&mut st);
                    }
                } else {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                    if let Ok(mut st) = state.lock() {
                        st.window_visible = true;
                        sync_tray_and_media(&mut st);
                    }
                }
            }
        }
        TrayCmd::TogglePlay => toggle_play_or_resume(app, state),
        TrayCmd::NextTrack => advance_queue(app, state, 1),
        TrayCmd::PrevTrack => advance_queue(app, state, -1),
        TrayCmd::ToggleBackground => {
            if let Ok(mut st) = state.lock() {
                st.settings.background_playback = !st.settings.background_playback;
                let _ = st.store.save_settings(&st.settings);
                sync_tray_and_media(&mut st);
            }
        }
        TrayCmd::Quit => {
            if let Ok(st) = state.lock() {
                st.save_playback_session();
                st.audio.stop_and_release_sync();
            }
            app.exit(0);
        }
    }
}

/// Loop background 75ms yang menyinkronkan progress playback, live bass/VU meter,
/// lirik aktif, gapless transition, auto-advance, sleep timer, OS media, dan system tray.
pub fn spawn_playback_tick_loop(app: AppHandle, state: Arc<Mutex<AppState>>) {
    let rt = { state.lock().unwrap().rt.clone() };
    rt.spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(75));
        let mut save_counter: u32 = 0;
        let mut last_emitted_status = PlaybackStatus::Stopped;

        loop {
            interval.tick().await;
            save_counter = save_counter.wrapping_add(1);

            let mut should_advance = false;
            let mut should_repeat_one = false;
            let mut should_emit_full = false;
            let mut sleep_triggered = false;
            let mut gapless_new_track: Option<(
                PlayerTrack,
                u64,
                Arc<banksal_core::LocalStore>,
                Option<banksal_core::BanksalClient>,
                Arc<tokio::runtime::Runtime>,
                bool,
                Option<PlayerTrack>,
                Arc<banksal_core::AudioEngine>,
            )> = None;
            let mut tick_payload: Option<PlaybackTickDto> = None;

            {
                let mut st = state.lock().unwrap();
                let snap = st.audio.snapshot();
                let cur_gen = st.playback_gen.load(Ordering::SeqCst);

                if snap.status != last_emitted_status {
                    last_emitted_status = snap.status;
                    should_emit_full = true;
                }

                // Deteksi transisi gapless bawaan audio engine
                let g_count = st.audio.gapless_transitions();
                if g_count > st.last_gapless_transitions {
                    st.last_gapless_transitions = g_count;
                    if st.sleep_end_of_track {
                        st.sleep_end_of_track = false;
                        st.sleep_label.clear();
                        st.playback_gen.fetch_add(1, Ordering::SeqCst);
                        st.audio.clear_next();
                        st.audio.stop();
                        sleep_triggered = true;
                        should_emit_full = true;
                    } else {
                        let switched = if st.repeat_mode == "one" {
                            true
                        } else if let Some(cur) = st.queue_index {
                            if st.shuffle_on
                                && st.shuffle_order.len() != st.queue.len()
                                && !st.queue.is_empty()
                            {
                                st.shuffle_order = build_shuffle_order(st.queue.len(), cur);
                            }
                            if let Some(ni) = resolve_next_queue_index(
                                st.queue.len(),
                                cur,
                                1,
                                st.repeat_on,
                                st.shuffle_on,
                                &st.shuffle_order,
                            ) {
                                st.queue_index = Some(ni);
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };

                        if switched {
                            let new_gen = st.playback_gen.fetch_add(1, Ordering::SeqCst) + 1;
                            st.last_ended_gen = None;
                            st.lyrics.clear();
                            st.plain_lyrics.clear();
                            st.lyrics_source.clear();
                            st.last_active_lyric_idx = -1;
                            if let Some(new_trk) = st.current_track().cloned() {
                                st.lyric_offset_ms =
                                    st.store.get_lyric_offset_ms(&new_trk.id).unwrap_or(0);
                                st.save_playback_session();
                                let upcoming = if st.settings.gapless_playback && !st.sleep_end_of_track {
                                    st.queue_index.and_then(|c| {
                                        if st.repeat_mode == "one" {
                                            st.queue.get(c).cloned()
                                        } else {
                                            resolve_next_queue_index(
                                                st.queue.len(),
                                                c,
                                                1,
                                                st.repeat_on,
                                                st.shuffle_on,
                                                &st.shuffle_order,
                                            )
                                            .and_then(|ni| st.queue.get(ni).cloned())
                                        }
                                    })
                                } else {
                                    None
                                };
                                gapless_new_track = Some((
                                    new_trk,
                                    new_gen,
                                    st.store.clone(),
                                    st.client.clone(),
                                    st.rt.clone(),
                                    st.settings.auto_lyrics_enabled,
                                    upcoming,
                                    st.audio.clone(),
                                ));
                            }
                            should_emit_full = true;
                        }
                    }
                }

                // Cek sleep timer
                if let Some(deadline) = st.sleep_deadline {
                    let now = Instant::now();
                    if now >= deadline {
                        st.sleep_deadline = None;
                        st.sleep_label.clear();
                        st.audio.pause();
                        sleep_triggered = true;
                        should_emit_full = true;
                    } else {
                        let rem = deadline.saturating_duration_since(now).as_secs();
                        let mins = (rem + 59) / 60;
                        st.sleep_label = format!("{mins}m");
                    }
                }

                // Cek akhir lagu
                if snap.status == PlaybackStatus::Ended && st.last_ended_gen != Some(cur_gen) {
                    st.last_ended_gen = Some(cur_gen);
                    if st.sleep_end_of_track {
                        st.sleep_end_of_track = false;
                        st.sleep_label.clear();
                        st.audio.stop();
                        sleep_triggered = true;
                        should_emit_full = true;
                    } else if st.repeat_mode == "one" {
                        should_repeat_one = true;
                    } else {
                        should_advance = true;
                    }
                }

                // Simpan progress track setiap ~5 detik saat memutar
                if snap.status == PlaybackStatus::Playing && save_counter % 66 == 0 {
                    if st.settings.remember_track_position && !st.account_id.is_empty() {
                        if let Some(trk) = st.current_track().cloned() {
                            let _ = st.store.set_track_progress(
                                &st.account_id,
                                &trk.id,
                                snap.position_ms,
                                trk.duration_ms,
                            );
                        }
                    }
                }

                sync_tray_and_media(&mut st);

                if snap.status == PlaybackStatus::Playing
                    || snap.status == PlaybackStatus::Loading
                {
                    let duration_ms = if snap.duration_ms > 0 {
                        snap.duration_ms
                    } else {
                        st.current_track()
                            .map(|t| t.duration_ms.max(0) as u64)
                            .unwrap_or(0)
                    };
                    let pos_ms = snap.position_ms;
                    let progress = if duration_ms > 0 {
                        (pos_ms as f32 / duration_ms as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let latency_comp_ms = (snap.buffer_ms.min(120) / 2) as i64;
                    let active_lyric = find_active_lyric_index(
                        &st.lyrics,
                        (pos_ms as i64 - latency_comp_ms) + st.lyric_offset_ms,
                    );
                    st.last_active_lyric_idx = active_lyric;

                    tick_payload = Some(PlaybackTickDto {
                        playing: snap.status == PlaybackStatus::Playing,
                        buffering: is_snapshot_buffering(&snap),
                        progress,
                        position_ms: pos_ms,
                        duration_ms,
                        time_elapsed: format_ms(pos_ms),
                        time_total: format_ms(duration_ms),
                        active_lyric_index: active_lyric,
                        bit_perfect_active: snap.bit_perfect_active,
                        sleep_timer_label: st.sleep_label.clone(),
                        live_peak_l_db: snap.live_peak_l_db,
                        live_peak_r_db: snap.live_peak_r_db,
                        live_rms_db: snap.live_rms_db,
                        live_peak_db: snap.live_peak_db,
                        live_bass_db: snap.live_bass_db,
                        buffer_fill_pct: snap.buffer_fill_pct,
                        played_frames: snap.played_frames,
                        stream_buffered_ahead_ms: snap.stream_buffered_ahead_ms,
                        pcm_kbps: snap.pcm_data_rate_kbps,
                        buffer_ms: snap.buffer_ms,
                    });
                }
            }

            if sleep_triggered {
                emit_toast(&app, "Sleep timer selesai — pemutaran dijeda.");
            }
            if let Some((new_trk, new_gen, store_g, cli_g, rt_g, auto_lyr_g, upcoming_g, audio_g)) =
                gapless_new_track
            {
                emit_playback_state(&app, &state);
                spawn_lyrics_fetch_for_track(
                    app.clone(),
                    state.clone(),
                    new_trk.clone(),
                    new_gen,
                    store_g.clone(),
                    cli_g.clone(),
                    rt_g.clone(),
                    auto_lyr_g,
                );
                let state_h = state.clone();
                rt_g.spawn(async move {
                    if let Some(ref cli) = cli_g {
                        if new_trk.scope != "local" {
                            let _ = cli.record_history(&new_trk.id, 0).await;
                        }
                    }
                    if let Some(next_t) = upcoming_g {
                        preload_next_track_async(state_h, audio_g, store_g, cli_g, next_t, new_gen)
                            .await;
                    }
                });
            } else if should_repeat_one {
                play_current_queue_track(&app, &state, 0);
            } else if should_advance {
                advance_queue(&app, &state, 1);
            } else if should_emit_full {
                emit_playback_state(&app, &state);
            } else if let Some(tick) = tick_payload {
                let _ = app.emit("playback:tick", tick);
            }
        }
    });
}
