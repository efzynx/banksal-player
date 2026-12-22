use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use banksal_core::{
    eq::parse_autoeq_txt, local_music::scan_local_music_with_options, normalize_tier,
    AudioEngine, BanksalClient, OutputDeviceProfile, PlaybackStatus, PlayerTrack, SavedAccount,
    ThemeMode, TrackMetaOverride,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::dto::{
    AlbumDetailDto, AlbumDto, AudioSettingsPatch, BootstrapDto, CollectionsDataDto,
    DownloadQueueItemDto, DspSettingsPatch, HomeDataDto, OfflineDataDto, PlaybackStateDto,
    ProfileDataDto, SettingsDataDto, TrackDto, TrackInspectDto, UiSettingsPatch,
    UploadProgressDto, VaultDataDto,
};
use crate::playback::{
    advance_queue, emit_playback_state, emit_toast, play_current_queue_track, start_queue_at,
    switch_lyrics_provider, toggle_play_or_resume,
};
use crate::state::{
    avatar_disk_key, build_local_albums, build_shuffle_order, download_blocked_message,
    download_permitted, eq_config_from_settings, eq_preset_label_for, AppState, EQ_PRESETS,
};

pub type SharedState = Arc<Mutex<AppState>>;

async fn sync_account_data(
    app: &AppHandle,
    state: &SharedState,
    cli: BanksalClient,
    acct: SavedAccount,
    expected_gen: u64,
) {
    let store = {
        let mut st = state.lock().unwrap();
        if st.account_gen.load(Ordering::SeqCst) != expected_gen {
            return;
        }
        st.client = Some(cli.clone());
        st.account_id = acct.id.clone();
        st.server_url = acct.server_url.clone();
        st.audio.set_stream_cache_account(&acct.id);
        st.store.clone()
    };

    // Muat profil, album, track, favorit, playlist, riwayat, statistik, kuota vault secara paralel
    let (
        prof_res,
        albums_res,
        tracks_res,
        fav_res,
        pl_res,
        hist_res,
        stats_res,
        quota_res,
        vault_res,
    ) = tokio::join!(
        cli.get_me_profile(),
        cli.list_albums("all", "", "", 300, 0),
        cli.list_all_tracks("all", "", "", ""),
        cli.list_favorites(),
        cli.list_playlists(),
        cli.list_history(200),
        cli.get_me_stats(10),
        cli.vault_quota(),
        cli.list_all_tracks("personal", "", "", ""),
    );

    let mut avatar_bytes: Option<Vec<u8>> = None;
    let mut avatar_key = String::new();
    let active_disk_key = avatar_disk_key(&acct.id);
    if let Ok(ref user) = prof_res {
        if !user.avatar_url.trim().is_empty() {
            avatar_key = format!("{}-{}", active_disk_key, user.avatar_url.len());
            if let Ok(bytes) = cli.fetch_user_avatar_bytes(user.id, &user.avatar_url).await {
                if !bytes.is_empty() {
                    let _ = store.read_or_write_cover(&active_disk_key, Some(&bytes));
                    avatar_bytes = Some(bytes);
                }
            }
        }
    }

    let other_accounts: Vec<SavedAccount> = {
        let mut st = state.lock().unwrap();
        // Guard race condition: jika pengguna sudah pindah akun atau logout saat sinkronisasi berjalan,
        // buang respons akun lama agar tidak mencemari state akun aktif.
        if st.account_gen.load(Ordering::SeqCst) != expected_gen || st.account_id != acct.id {
            return;
        }
        if let Ok(user) = prof_res {
            st.user_can_download = user.can_download;
            st.profile = Some(user);
        }
        if let Some(ref b) = avatar_bytes {
            st.account_avatars.insert(acct.id.clone(), b.clone());
            st.account_avatar_keys
                .insert(acct.id.clone(), avatar_key.clone());
        } else {
            st.account_avatars.remove(&acct.id);
            st.account_avatar_keys.remove(&acct.id);
        }
        st.avatar_bytes = avatar_bytes;
        st.avatar_cache_key = avatar_key;

        if let Ok(page) = albums_res {
            st.albums = page.albums;
        }
        if let Ok(page) = tracks_res {
            let mut trks = page.tracks;
            store.apply_track_meta_overrides(&mut trks);
            st.library_tracks = trks;
        }
        if let Ok(favs) = fav_res {
            let mut trks = favs.tracks;
            store.apply_track_meta_overrides(&mut trks);
            st.favorite_tracks = trks;
        }
        if let Ok(pls) = pl_res {
            st.playlists = pls.playlists;
        }
        if let Ok(hist) = hist_res {
            st.history_tracks = hist.history.iter().map(|i| i.track.clone()).collect();
            st.history_items = hist.history;
        }
        match stats_res {
            Ok(Some(stats)) => {
                st.top_song_tracks = stats.top_songs.iter().map(|s| s.track.clone()).collect();
                st.top_song_counts = stats.top_songs.iter().map(|s| s.plays.max(0) as usize).collect();
                st.stats_from_history_fallback = false;
                st.stats_capped = stats.history_capped;
                st.profile_stats = Some(stats);
            }
            Ok(None) => {
                // Endpoint /api/v1/me/stats returned HTTP 404/405: fall back to history with capped marker
                st.profile_stats = None;
                st.stats_from_history_fallback = true;
                st.stats_capped = st.history_items.len() >= 200;
                let computed = crate::state::compute_listening_stats(&st.history_items);
                st.top_song_tracks = computed.top_songs.iter().map(|(t, _)| t.clone()).collect();
                st.top_song_counts = computed.top_songs.iter().map(|(_, c)| *c).collect();
            }
            Err(err) => {
                tracing::warn!("sync_account_data: /api/v1/me/stats failed: {err}");
            }
        }
        if let Ok(q) = quota_res {
            st.vault_quota = q;
        }
        if let Ok(page) = vault_res {
            let mut vtrks = page.tracks;
            store.apply_track_meta_overrides(&mut vtrks);
            st.vault_tracks = vtrks;
        }
        st.recompute_home_hires();

        // Pulihkan sesi antrean terakhir akun ini (tanpa autoplay otomatis)
        if st.queue.is_empty() {
            if let Ok(Some(sess)) = store.load_playback_session(&acct.id) {
                if !sess.queue.is_empty() {
                    let idx = sess.current_index.min(sess.queue.len() - 1);
                    st.queue = sess.queue;
                    st.queue_index = Some(idx);
                    st.shuffle_on = sess.shuffle_on;
                    if sess.shuffle_on {
                        st.shuffle_order = build_shuffle_order(st.queue.len(), idx);
                    } else {
                        st.shuffle_order.clear();
                    }
                    let restored_mode = match sess.repeat_mode.trim().to_ascii_lowercase().as_str() {
                        "one" | "single" | "track" => "one".to_string(),
                        "all" | "queue" => "all".to_string(),
                        "off" => "off".to_string(),
                        _ => {
                            if sess.repeat_on {
                                "all".to_string()
                            } else {
                                "off".to_string()
                            }
                        }
                    };
                    st.repeat_on = restored_mode != "off";
                    st.repeat_mode = restored_mode;
                }
            }
        }

        store
            .list_accounts()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.id != acct.id && !a.token.trim().is_empty())
            .collect()
    };

    // Ambil foto profil untuk akun tersimpan lainnya di latar belakang agar muncul di Account Switcher
    if !other_accounts.is_empty() {
        let app_bg = app.clone();
        let state_bg = state.clone();
        let store_bg = store.clone();
        let rt_bg = { state.lock().unwrap().rt.clone() };
        rt_bg.spawn(async move {
            let mut changed = false;
            for oa in other_accounts {
                let Ok(oc) = BanksalClient::new(&oa.server_url, Some(oa.token.clone())) else {
                    continue;
                };
                if let Ok(u) = oc.get_me_profile().await {
                    if !u.avatar_url.trim().is_empty() {
                        if let Ok(bytes) = oc.fetch_user_avatar_bytes(u.id, &u.avatar_url).await {
                            if !bytes.is_empty() {
                                let dkey = avatar_disk_key(&oa.id);
                                let key = format!("{}-{}", dkey, u.avatar_url.len());
                                let _ = store_bg.read_or_write_cover(&dkey, Some(&bytes));
                                let mut st = state_bg.lock().unwrap();
                                st.account_avatars.insert(oa.id.clone(), bytes);
                                st.account_avatar_keys.insert(oa.id.clone(), key);
                                changed = true;
                            }
                        }
                    }
                }
            }
            if changed {
                let _ = app_bg.emit("data:refreshed", ());
            }
        });
    }

    let _ = app.emit("data:refreshed", ());
    emit_playback_state(app, state);
}

#[tauri::command]
pub async fn get_bootstrap(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<BootstrapDto, String> {
    let (active_acct, sync_gen) = {
        let st = state.lock().unwrap();
        if st.client.is_none() {
            (
                st.store.active_account().ok().flatten(),
                st.account_gen.load(Ordering::SeqCst),
            )
        } else {
            (None, 0)
        }
    };

    if let Some(acct) = active_acct {
        if let Ok(cli) = BanksalClient::new(&acct.server_url, Some(acct.token.clone())) {
            sync_account_data(&app, state.inner(), cli, acct, sync_gen).await;
        }
    }

    let st = state.lock().unwrap();
    let active_username = st
        .profile
        .as_ref()
        .map(|u| u.username.clone())
        .unwrap_or_default();
    let active_display_name = st
        .profile
        .as_ref()
        .map(|u| {
            if !u.display.trim().is_empty() {
                u.display.clone()
            } else {
                u.username.clone()
            }
        })
        .unwrap_or_else(|| active_username.clone());
    let active_avatar_key = if st.avatar_bytes.is_some() {
        st.avatar_cache_key.clone()
    } else {
        String::new()
    };
    Ok(BootstrapDto {
        logged_in: st.client.is_some(),
        server_url: st.server_url.clone(),
        active_account_id: st.account_id.clone(),
        active_username,
        active_display_name,
        active_avatar_key,
        is_english: st.is_english(),
        is_dark: st.is_dark(),
        settings: st.settings.clone(),
        playback: st.build_playback_state_dto(),
        pipeline: st.build_pipeline_dto(),
        vault_quota: st.build_vault_quota_dto(),
        cache_info: st.build_cache_info_dto(),
        saved_accounts: st.build_account_dtos(),
    })
}

#[tauri::command]
pub async fn login_credentials(
    app: AppHandle,
    state: State<'_, SharedState>,
    server_url: String,
    username: String,
    password: String,
) -> Result<BootstrapDto, String> {
    let srv = server_url.trim().trim_end_matches('/').to_string();
    let user = username.trim().to_string();
    if srv.is_empty() || user.is_empty() || password.is_empty() {
        return Err("Server, username, dan kata sandi wajib diisi.".to_string());
    }

    let cli = BanksalClient::new(&srv, None).map_err(|e| e.to_string())?;
    let (sess, minted) = cli
        .login_and_mint_token(&user, &password, "BANKSAL Desktop")
        .await
        .map_err(|e| e.to_string())?;
    let token = minted.ok_or_else(|| "Server tidak mengembalikan token API native.".to_string())?;
    cli.set_bearer_token(Some(token.clone()));

    let uinfo = sess.user.unwrap_or_default();
    let uname = if uinfo.username.is_empty() {
        user
    } else {
        uinfo.username.clone()
    };
    let hint = if token.len() > 12 {
        format!("{}••••", &token[..10])
    } else {
        "bks_pat_••••".to_string()
    };
    let acct = SavedAccount {
        id: format!("{}::{}", srv, uname),
        server_url: srv,
        username: uname,
        tier: normalize_tier(&uinfo.tier),
        token,
        token_hint: hint,
        active: true,
    };

    let sync_gen = {
        let mut st = state.lock().unwrap();
        let next_gen = st.account_gen.fetch_add(1, Ordering::SeqCst) + 1;
        st.reset_playback_state();
        st.clear_account_data();
        st.store
            .upsert_account(acct.clone(), true)
            .map_err(|e| e.to_string())?;
        next_gen
    };

    sync_account_data(&app, state.inner(), cli, acct, sync_gen).await;
    get_bootstrap(app, state).await
}

#[tauri::command]
pub async fn login_token(
    app: AppHandle,
    state: State<'_, SharedState>,
    server_url: String,
    token: String,
) -> Result<BootstrapDto, String> {
    let srv = server_url.trim().trim_end_matches('/').to_string();
    let tok = token.trim().to_string();
    if srv.is_empty() || tok.is_empty() {
        return Err("Server dan token API wajib diisi.".to_string());
    }

    let cli = BanksalClient::new(&srv, Some(tok.clone())).map_err(|e| e.to_string())?;
    let uinfo = cli.get_me_profile().await.map_err(|e| e.to_string())?;
    let uname = if uinfo.username.is_empty() {
        "user".to_string()
    } else {
        uinfo.username.clone()
    };
    let hint = if tok.len() > 12 {
        format!("{}••••", &tok[..10])
    } else {
        "bks_pat_••••".to_string()
    };
    let acct = SavedAccount {
        id: format!("{}::{}", srv, uname),
        server_url: srv,
        username: uname,
        tier: normalize_tier(&uinfo.tier),
        token: tok,
        token_hint: hint,
        active: true,
    };

    let sync_gen = {
        let mut st = state.lock().unwrap();
        let next_gen = st.account_gen.fetch_add(1, Ordering::SeqCst) + 1;
        st.reset_playback_state();
        st.clear_account_data();
        st.store
            .upsert_account(acct.clone(), true)
            .map_err(|e| e.to_string())?;
        next_gen
    };

    sync_account_data(&app, state.inner(), cli, acct, sync_gen).await;
    get_bootstrap(app, state).await
}

#[tauri::command]
pub async fn logout(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<BootstrapDto, String> {
    let (cli, acct_id) = {
        let mut st = state.lock().unwrap();
        st.account_gen.fetch_add(1, Ordering::SeqCst);
        // Account isolation invariant: stop playback & clear account-scoped playback state immediately
        st.reset_playback_state();
        for flag in st.download_cancels.values() {
            flag.store(true, Ordering::SeqCst);
        }
        for (_, h) in st.download_handles.drain() {
            h.abort();
        }
        st.download_cancels.clear();
        st.download_jobs.clear();
        st.download_tracks.clear();
        let aid = st.account_id.clone();
        if !aid.is_empty() {
            let _ = st.audio.clear_stream_cache_for_account(&aid);
            let _ = st.store.remove_account(&aid);
        }
        let c = st.client.take();
        st.clear_account_data();
        st.account_id.clear();
        (c, aid)
    };

    if let Some(c) = cli {
        let _ = c.logout().await;
    }
    let _ = acct_id;
    emit_playback_state(&app, state.inner());
    let _ = app.emit("data:refreshed", ());
    get_bootstrap(app, state).await
}

#[tauri::command]
pub async fn switch_account(
    app: AppHandle,
    state: State<'_, SharedState>,
    account_id: String,
) -> Result<BootstrapDto, String> {
    let (switched, sync_gen) = {
        let mut st = state.lock().unwrap();
        let next_gen = st.account_gen.fetch_add(1, Ordering::SeqCst) + 1;
        // Account isolation invariant: stop playback & clear account-scoped state immediately
        st.reset_playback_state();
        for flag in st.download_cancels.values() {
            flag.store(true, Ordering::SeqCst);
        }
        for (_, h) in st.download_handles.drain() {
            h.abort();
        }
        st.download_cancels.clear();
        st.download_jobs.clear();
        st.download_tracks.clear();
        st.clear_account_data();
        let sw = st
            .store
            .switch_active_account(&account_id)
            .map_err(|e| e.to_string())?;
        (sw, next_gen)
    };

    let Some(acct) = switched else {
        return Err("Akun tidak ditemukan.".to_string());
    };
    let cli = BanksalClient::new(&acct.server_url, Some(acct.token.clone()))
        .map_err(|e| e.to_string())?;
    sync_account_data(&app, state.inner(), cli, acct, sync_gen).await;
    get_bootstrap(app, state).await
}

#[tauri::command]
pub fn remove_account(state: State<'_, SharedState>, account_id: String) -> Result<Vec<crate::dto::AccountDto>, String> {
    let st = state.lock().unwrap();
    if st.account_id == account_id {
        st.account_gen.fetch_add(1, Ordering::SeqCst);
    }
    st.store
        .remove_account(&account_id)
        .map_err(|e| e.to_string())?;
    Ok(st.build_account_dtos())
}

#[tauri::command]
pub async fn refresh_account_data(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    let (cli, acct, sync_gen) = {
        let st = state.lock().unwrap();
        let c = st.client.clone();
        let a = st.store.active_account().ok().flatten();
        let g = st.account_gen.load(Ordering::SeqCst);
        (c, a, g)
    };
    spawn_local_music_autoscan(app.clone(), state.inner().clone());
    if let (Some(c), Some(a)) = (cli, acct) {
        sync_account_data(&app, state.inner(), c, a, sync_gen).await;
    }
    Ok(())
}

#[tauri::command]
pub fn get_home_data(state: State<'_, SharedState>) -> Result<HomeDataDto, String> {
    let st = state.lock().unwrap();
    let cur_id = st.current_track().map(|t| t.id.as_str()).unwrap_or("");
    let albums = st.build_album_dtos(&st.albums.iter().take(7).cloned().collect::<Vec<_>>());
    let stats = st.build_listening_stats_dto();
    let top_songs = stats.top_songs.into_iter().take(4).collect();
    let hi_res_tracks = st.build_track_dtos(&st.home_hires_tracks, cur_id);

    Ok(HomeDataDto {
        albums,
        top_songs,
        hi_res_tracks,
        favorite_count: st.favorite_tracks.len(),
        offline_count: st.offline_tracks.len(),
        vault_count: st.vault_tracks.len(),
        local_count: st.local_tracks.len(),
    })
}

#[tauri::command]
pub async fn load_library(
    state: State<'_, SharedState>,
    scope: String,
    query: String,
    sort_mode: String,
    hi_res_only: bool,
) -> Result<(Vec<AlbumDto>, Vec<TrackDto>), String> {
    let (cli, store) = {
        let mut st = state.lock().unwrap();
        st.active_scope = scope.clone();
        st.search_query = query.clone();
        st.sort_mode = sort_mode.clone();
        st.hi_res_only = hi_res_only;
        (st.client.clone(), st.store.clone())
    };

    if scope != "local" {
        if let Some(c) = cli {
            let (al_res, tr_res) = tokio::join!(
                c.list_albums(&scope, &query, "", 300, 0),
                c.list_all_tracks(&scope, &query, "", ""),
            );
            let mut st = state.lock().unwrap();
            if let Ok(page) = al_res {
                st.albums = page.albums;
            }
            if let Ok(page) = tr_res {
                let mut trks = page.tracks;
                store.apply_track_meta_overrides(&mut trks);
                st.library_tracks = trks;
            }
        }
    }

    let mut st = state.lock().unwrap();
    let q_low = query.trim().to_ascii_lowercase();

    let mut albums = if scope == "local" {
        st.local_albums.clone()
    } else if scope == "all" {
        let mut merged = st.albums.clone();
        merged.extend(st.local_albums.clone());
        merged
    } else {
        st.albums.clone()
    };

    if !q_low.is_empty() {
        albums.retain(|a| {
            a.album.to_ascii_lowercase().contains(&q_low)
                || a.artist.to_ascii_lowercase().contains(&q_low)
        });
    }

    let mut tracks = if scope == "local" {
        st.local_tracks.clone()
    } else if scope == "all" {
        let mut merged = st.library_tracks.clone();
        merged.extend(st.local_tracks.clone());
        merged
    } else {
        st.library_tracks.clone()
    };

    if !q_low.is_empty() {
        tracks.retain(|t| {
            t.title.to_ascii_lowercase().contains(&q_low)
                || t.artist.to_ascii_lowercase().contains(&q_low)
                || t.album.to_ascii_lowercase().contains(&q_low)
        });
    }
    if hi_res_only {
        tracks.retain(|t| t.is_hi_res());
    }
    match sort_mode.as_str() {
        "title" => tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
        "artist" => tracks.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase())),
        "quality" => tracks.sort_by(|a, b| {
            b.is_hi_res()
                .cmp(&a.is_hi_res())
                .then_with(|| b.sample_rate.cmp(&a.sample_rate))
        }),
        _ => {}
    }

    st.displayed_library_tracks = tracks.clone();
    let cur_id = st
        .current_track()
        .map(|t| t.id.clone())
        .unwrap_or_default();
    let album_dtos = st.build_album_dtos(&albums);
    let track_dtos = st.build_track_dtos(&tracks, &cur_id);
    Ok((album_dtos, track_dtos))
}

#[tauri::command]
pub async fn open_album_detail(
    state: State<'_, SharedState>,
    album_name: String,
    artist_name: String,
    scope: String,
    cover_hash: String,
) -> Result<AlbumDetailDto, String> {
    let (cli, store, local_match, cached_lib_match) = {
        let st = state.lock().unwrap();
        let loc: Vec<PlayerTrack> = st
            .local_tracks
            .iter()
            .filter(|t| t.album == album_name && t.artist == artist_name)
            .cloned()
            .collect();
        let lib_match: Vec<PlayerTrack> = st
            .library_tracks
            .iter()
            .filter(|t| {
                t.album.eq_ignore_ascii_case(&album_name)
                    && (artist_name.is_empty()
                        || t.artist.eq_ignore_ascii_case(&artist_name)
                        || t.album_artist.eq_ignore_ascii_case(&artist_name))
            })
            .cloned()
            .collect();
        (st.client.clone(), st.store.clone(), loc, lib_match)
    };

    let mut tracks = if scope == "local" {
        local_match
    } else if let Some(c) = cli {
        let sc = if scope.is_empty() { "all" } else { scope.as_str() };
        let resp = c
            .album_detail(&artist_name, &album_name, sc)
            .await
            .map_err(|e| e.to_string())?;
        let mut trks = resp.tracks;
        // Fallback: album Personal Vault publik milik user lain ber-scope "personal" pada
        // daftar album, tetapi /tracks?scope=personal hanya mengembalikan Vault milik akun aktif.
        // Query ulang dengan scope="all" agar track Vault publik tetap tampil lengkap.
        if trks.is_empty() && sc != "all" {
            if let Ok(fallback) = c.album_detail(&artist_name, &album_name, "all").await {
                trks = fallback.tracks;
            }
        }
        // Fallback tambahan untuk album multi-artis / album_artist berbeda
        if trks.is_empty() && !album_name.trim().is_empty() {
            if let Ok(page) = c.list_all_tracks("all", "", "", &album_name).await {
                trks = page.tracks;
            }
        }
        if trks.is_empty() && !cached_lib_match.is_empty() {
            trks = cached_lib_match;
        }
        store.apply_track_meta_overrides(&mut trks);
        trks
    } else {
        cached_lib_match
    };

    tracks.sort_by_key(|t| (t.disc_no, t.track_no));
    let total_ms: i64 = tracks.iter().map(|t| t.duration_ms.max(0)).sum();
    let spec = tracks
        .first()
        .map(|t| {
            format!(
                "{} {}",
                t.short_spec(),
                if t.codec.is_empty() {
                    "FLAC".to_string()
                } else {
                    t.codec.to_uppercase()
                }
            )
        })
        .unwrap_or_else(|| "FLAC".to_string());

    let mut st = state.lock().unwrap();
    let is_en = st.is_english();
    let meta = format!(
        "{} {} · {} · {}",
        tracks.len(),
        if is_en { "tracks" } else { "lagu" },
        crate::state::format_ms(total_ms.max(0) as u64),
        spec
    );
    st.detail_tracks = tracks;
    let cur_id = st.current_track().map(|t| t.id.as_str()).unwrap_or("");
    let track_dtos = st.build_track_dtos(&st.detail_tracks, cur_id);

    Ok(AlbumDetailDto {
        title: album_name,
        artist: artist_name,
        meta,
        scope,
        cover_hash,
        tracks: track_dtos,
    })
}

#[tauri::command]
pub fn inspect_track(
    state: State<'_, SharedState>,
    track_id: Option<String>,
) -> Result<TrackInspectDto, String> {
    let st = state.lock().unwrap();
    let trk = match track_id {
        Some(id) if !id.is_empty() => st.find_track_by_id(&id),
        _ => st.current_track().cloned(),
    }
    .ok_or_else(|| "Track tidak ditemukan.".to_string())?;
    Ok(st.inspect_track_dto(&trk))
}

#[tauri::command]
pub fn play_track_in_list(
    app: AppHandle,
    state: State<'_, SharedState>,
    kind: String,
    index: usize,
) -> Result<(), String> {
    let list = {
        let st = state.lock().unwrap();
        match kind.as_str() {
            "detail" => st.detail_tracks.clone(),
            "collections" => st.collection_tracks.clone(),
            "favorites" => st.favorite_tracks.clone(),
            "history" => st.history_tracks.clone(),
            "offline" => st.offline_tracks.clone(),
            "home-hires" => st.home_hires_tracks.clone(),
            "top-songs" => st.top_song_tracks.clone(),
            "queue" => {
                drop(st);
                return play_queue_index(app, state, index);
            }
            _ => {
                if !st.displayed_library_tracks.is_empty() {
                    st.displayed_library_tracks.clone()
                } else if st.active_scope == "local" {
                    st.local_tracks.clone()
                } else {
                    st.library_tracks.clone()
                }
            }
        }
    };
    if list.is_empty() {
        return Ok(());
    }
    let target = index.min(list.len() - 1);
    start_queue_at(&app, state.inner(), list, target, 0);
    Ok(())
}

#[tauri::command]
pub fn play_album(
    app: AppHandle,
    state: State<'_, SharedState>,
    shuffled: bool,
) -> Result<(), String> {
    let list = {
        let mut st = state.lock().unwrap();
        st.shuffle_on = shuffled;
        st.detail_tracks.clone()
    };
    if !list.is_empty() {
        start_queue_at(&app, state.inner(), list, 0, 0);
    }
    Ok(())
}

#[tauri::command]
pub fn play_queue_index(
    app: AppHandle,
    state: State<'_, SharedState>,
    index: usize,
) -> Result<(), String> {
    let valid = {
        let mut st = state.lock().unwrap();
        if index < st.queue.len() {
            st.queue_index = Some(index);
            true
        } else {
            false
        }
    };
    if valid {
        play_current_queue_track(&app, state.inner(), 0);
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_play(app: AppHandle, state: State<'_, SharedState>) {
    toggle_play_or_resume(&app, state.inner());
}

#[tauri::command]
pub fn prev_track(app: AppHandle, state: State<'_, SharedState>) {
    advance_queue(&app, state.inner(), -1);
}

#[tauri::command]
pub fn next_track(app: AppHandle, state: State<'_, SharedState>) {
    advance_queue(&app, state.inner(), 1);
}

#[tauri::command]
pub fn seek_ratio(app: AppHandle, state: State<'_, SharedState>, ratio: f32) {
    let st = state.lock().unwrap();
    let snap = st.audio.snapshot();
    let dur = if snap.duration_ms > 0 {
        snap.duration_ms
    } else {
        st.current_track()
            .map(|t| t.duration_ms.max(0) as u64)
            .unwrap_or(0)
    };
    if dur > 0 {
        let target = ((dur as f64) * (ratio.clamp(0.0, 1.0) as f64)) as u64;
        st.audio.seek_ms(target);
    }
    drop(st);
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn seek_ms(app: AppHandle, state: State<'_, SharedState>, ms: u64) {
    {
        let st = state.lock().unwrap();
        st.audio.seek_ms(ms);
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn set_volume(app: AppHandle, state: State<'_, SharedState>, volume: f32) {
    {
        let mut st = state.lock().unwrap();
        let v = volume.clamp(0.0, 1.0);
        st.settings.volume = v;
        st.settings.muted = false;
        st.audio.set_muted(false);
        st.audio.set_volume(v);
        let _ = st.store.save_settings(&st.settings);
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn toggle_mute(app: AppHandle, state: State<'_, SharedState>) {
    {
        let mut st = state.lock().unwrap();
        st.settings.muted = !st.settings.muted;
        st.audio.set_muted(st.settings.muted);
        let _ = st.store.save_settings(&st.settings);
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn toggle_shuffle(app: AppHandle, state: State<'_, SharedState>) {
    {
        let mut st = state.lock().unwrap();
        st.shuffle_on = !st.shuffle_on;
        if st.shuffle_on && !st.queue.is_empty() {
            let cur = st.queue_index.unwrap_or(0);
            st.shuffle_order = build_shuffle_order(st.queue.len(), cur);
        } else {
            st.shuffle_order.clear();
        }
        st.save_playback_session();
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn cycle_repeat(app: AppHandle, state: State<'_, SharedState>) {
    {
        let mut st = state.lock().unwrap();
        let next_mode = match st.repeat_mode.as_str() {
            "off" => "all",
            "all" => "one",
            _ => "off",
        };
        st.repeat_mode = next_mode.to_string();
        st.repeat_on = next_mode != "off";
        st.audio.clear_next();
        st.save_playback_session();
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn queue_remove(app: AppHandle, state: State<'_, SharedState>, index: usize) {
    {
        let mut st = state.lock().unwrap();
        if index >= st.queue.len() {
            return;
        }
        st.queue.remove(index);
        if let Some(cur) = st.queue_index {
            if st.queue.is_empty() {
                st.queue_index = None;
            } else if index < cur {
                st.queue_index = Some(cur - 1);
            } else if index == cur {
                st.queue_index = Some(cur.min(st.queue.len() - 1));
            }
        }
        st.save_playback_session();
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn queue_move(app: AppHandle, state: State<'_, SharedState>, from: usize, to: usize) {
    {
        let mut st = state.lock().unwrap();
        if from >= st.queue.len() || to >= st.queue.len() || from == to {
            return;
        }
        let cur_id = st.current_track().map(|t| t.id.clone());
        let item = st.queue.remove(from);
        st.queue.insert(to, item);
        if let Some(cid) = cur_id {
            st.queue_index = st.queue.iter().position(|t| t.id == cid);
        }
        st.save_playback_session();
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn queue_clear_upcoming(app: AppHandle, state: State<'_, SharedState>) {
    {
        let mut st = state.lock().unwrap();
        if let Some(cur) = st.queue_index {
            if cur + 1 < st.queue.len() {
                st.queue.truncate(cur + 1);
            }
        }
        st.audio.clear_next();
        st.save_playback_session();
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub async fn save_queue_playlist(
    app: AppHandle,
    state: State<'_, SharedState>,
    name: String,
) -> Result<(), String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Nama playlist tidak boleh kosong.".to_string());
    }
    let (cli, track_ids) = {
        let st = state.lock().unwrap();
        let ids: Vec<String> = st
            .queue
            .iter()
            .filter(|t| t.scope != "local")
            .map(|t| t.id.clone())
            .collect();
        (st.client.clone(), ids)
    };
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    let pl = cli
        .create_playlist(&trimmed, "")
        .await
        .map_err(|e| e.to_string())?;
    for tid in track_ids {
        let _ = cli.add_track_to_playlist(&pl.id, &tid).await;
    }
    if let Ok(pls) = cli.list_playlists().await {
        let mut st = state.lock().unwrap();
        st.playlists = pls.playlists;
    }
    emit_toast(&app, format!("Playlist \"{trimmed}\" berhasil disimpan."));
    let _ = app.emit("data:refreshed", ());
    Ok(())
}

#[tauri::command]
pub fn switch_lyrics_source(app: AppHandle, state: State<'_, SharedState>, source: String) {
    switch_lyrics_provider(&app, state.inner(), source);
}

#[tauri::command]
pub fn step_lyric_offset(app: AppHandle, state: State<'_, SharedState>, delta_steps: i32) {
    {
        let mut st = state.lock().unwrap();
        let next = (st.lyric_offset_ms + (delta_steps as i64) * 100).clamp(-10_000, 10_000);
        st.lyric_offset_ms = next;
        if let Some(trk) = st.current_track().cloned() {
            let _ = st.store.set_lyric_offset_ms(&trk.id, next);
        }
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn set_sleep_timer(
    app: AppHandle,
    state: State<'_, SharedState>,
    minutes: Option<u64>,
    end_of_track: bool,
) {
    {
        let mut st = state.lock().unwrap();
        if end_of_track {
            st.sleep_deadline = None;
            st.sleep_end_of_track = true;
            st.audio.clear_next();
            st.sleep_label = if st.is_english() {
                "End of track".to_string()
            } else {
                "Akhir lagu".to_string()
            };
        } else if let Some(m) = minutes {
            if m == 0 {
                st.sleep_deadline = None;
                st.sleep_end_of_track = false;
                st.sleep_label.clear();
            } else {
                st.sleep_deadline = Some(Instant::now() + Duration::from_secs(m * 60));
                st.sleep_end_of_track = false;
                st.sleep_label = format!("{m}m");
            }
        } else {
            st.sleep_deadline = None;
            st.sleep_end_of_track = false;
            st.sleep_label.clear();
        }
    }
    emit_playback_state(&app, state.inner());
}

#[tauri::command]
pub fn get_collections_data(state: State<'_, SharedState>) -> Result<CollectionsDataDto, String> {
    let st = state.lock().unwrap();
    let cur_id = st.current_track().map(|t| t.id.as_str()).unwrap_or("");
    Ok(CollectionsDataDto {
        playlists: st.build_playlist_dtos(),
        selected_playlist_id: st.selected_playlist_id.clone(),
        selected_playlist_name: st.selected_playlist_name.clone(),
        playlist_tracks: st.build_track_dtos(&st.collection_tracks, cur_id),
        favorite_tracks: st.build_track_dtos(&st.favorite_tracks, cur_id),
        history_tracks: st.build_track_dtos(&st.history_tracks, cur_id),
    })
}

#[tauri::command]
pub async fn select_playlist(
    state: State<'_, SharedState>,
    playlist_id: String,
) -> Result<CollectionsDataDto, String> {
    let (cli, store) = {
        let st = state.lock().unwrap();
        (st.client.clone(), st.store.clone())
    };
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    let detail = cli
        .get_playlist(&playlist_id)
        .await
        .map_err(|e| e.to_string())?;
    let mut trks = detail.tracks;
    store.apply_track_meta_overrides(&mut trks);
    {
        let mut st = state.lock().unwrap();
        st.selected_playlist_id = detail.playlist.id;
        st.selected_playlist_name = detail.playlist.name;
        st.collection_tracks = trks;
    }
    get_collections_data(state)
}

#[tauri::command]
pub async fn create_playlist(
    app: AppHandle,
    state: State<'_, SharedState>,
    name: String,
    note: String,
) -> Result<CollectionsDataDto, String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Nama playlist wajib diisi.".to_string());
    }
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    let created = cli
        .create_playlist(&trimmed, note.trim())
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(pls) = cli.list_playlists().await {
        let mut st = state.lock().unwrap();
        st.playlists = pls.playlists;
        st.selected_playlist_id = created.id;
        st.selected_playlist_name = created.name;
        st.collection_tracks.clear();
    }
    emit_toast(&app, format!("Playlist \"{trimmed}\" dibuat."));
    get_collections_data(state)
}

#[tauri::command]
pub async fn delete_playlist(
    app: AppHandle,
    state: State<'_, SharedState>,
    playlist_id: String,
) -> Result<CollectionsDataDto, String> {
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    cli.delete_playlist(&playlist_id)
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(pls) = cli.list_playlists().await {
        let mut st = state.lock().unwrap();
        st.playlists = pls.playlists;
        if st.selected_playlist_id == playlist_id {
            st.selected_playlist_id.clear();
            st.selected_playlist_name.clear();
            st.collection_tracks.clear();
        }
    }
    emit_toast(&app, "Playlist dihapus.");
    get_collections_data(state)
}

#[tauri::command]
pub async fn toggle_favorite(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<bool, String> {
    let (cli, was_fav, found_trk) = {
        let st = state.lock().unwrap();
        let is_fav = st.favorite_tracks.iter().any(|t| t.id == track_id);
        let trk = st.find_track_by_id(&track_id);
        (st.client.clone(), is_fav, trk)
    };
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    let next = !was_fav;
    cli.set_favorite(&track_id, next)
        .await
        .map_err(|e| e.to_string())?;

    {
        let mut st = state.lock().unwrap();
        if next {
            if let Some(mut t) = found_trk {
                t.favorite = true;
                if !st.favorite_tracks.iter().any(|x| x.id == t.id) {
                    st.favorite_tracks.insert(0, t);
                }
            }
        } else {
            st.favorite_tracks.retain(|t| t.id != track_id);
        }
    }

    emit_playback_state(&app, state.inner());
    let _ = app.emit("data:refreshed", ());
    Ok(next)
}

#[tauri::command]
pub fn get_vault_data(
    state: State<'_, SharedState>,
    group_mode: Option<String>,
    search: Option<String>,
) -> Result<VaultDataDto, String> {
    let mut st = state.lock().unwrap();
    if let Some(m) = group_mode {
        st.vault_group_mode = m;
    }
    if let Some(s) = search {
        st.vault_search = s;
    }
    let tier_label = st
        .profile
        .as_ref()
        .map(|p| normalize_tier(&p.tier).to_uppercase())
        .unwrap_or_else(|| "FREE".to_string());
    let is_owner = st
        .profile
        .as_ref()
        .map(|p| p.role.eq_ignore_ascii_case("owner") || p.role.eq_ignore_ascii_case("admin"))
        .unwrap_or(false);

    Ok(VaultDataDto {
        quota: st.build_vault_quota_dto(),
        group_mode: st.vault_group_mode.clone(),
        search: st.vault_search.clone(),
        group_rows: st.build_vault_group_rows(),
        selected_ids: st.vault_selected.iter().cloned().collect(),
        selected_count: st.vault_selected.len(),
        tier_label,
        is_owner,
    })
}

#[tauri::command]
pub fn toggle_vault_group(
    state: State<'_, SharedState>,
    kind: String,
    key: String,
) -> Result<VaultDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if kind == "artist" {
            if !st.vault_expanded_artists.remove(&key) {
                st.vault_expanded_artists.insert(key);
            }
        } else if kind == "album" {
            if !st.vault_expanded_albums.remove(&key) {
                st.vault_expanded_albums.insert(key);
            }
        }
    }
    get_vault_data(state, None, None)
}

#[tauri::command]
pub fn toggle_vault_select(
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<VaultDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if !st.vault_selected.remove(&track_id) {
            st.vault_selected.insert(track_id);
        }
    }
    get_vault_data(state, None, None)
}

#[tauri::command]
pub fn toggle_vault_group_select(
    state: State<'_, SharedState>,
    kind: String,
    key: String,
) -> Result<VaultDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        let matching_ids: Vec<String> = st
            .vault_tracks
            .iter()
            .filter(|t| {
                let artist = if t.artist.trim().is_empty() {
                    "Unknown Artist"
                } else {
                    t.artist.as_str()
                };
                let album = if t.album.trim().is_empty() {
                    "Singles"
                } else {
                    t.album.as_str()
                };
                match kind.as_str() {
                    "artist" => artist == key,
                    "album" => format!("{artist}::{album}") == key,
                    _ => false,
                }
            })
            .map(|t| t.id.clone())
            .collect();

        if !matching_ids.is_empty() {
            let all_selected = matching_ids.iter().all(|id| st.vault_selected.contains(id));
            if all_selected {
                for id in &matching_ids {
                    st.vault_selected.remove(id);
                }
            } else {
                for id in matching_ids {
                    st.vault_selected.insert(id);
                }
            }
        }
    }
    get_vault_data(state, None, None)
}

#[tauri::command]
pub fn select_all_vault(state: State<'_, SharedState>) -> Result<VaultDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if st.vault_selected.len() == st.vault_tracks.len() && !st.vault_tracks.is_empty() {
            st.vault_selected.clear();
        } else {
            st.vault_selected = st.vault_tracks.iter().map(|t| t.id.clone()).collect();
        }
    }
    get_vault_data(state, None, None)
}

#[tauri::command]
pub async fn refresh_vault(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<VaultDataDto, String> {
    let (cli, store) = {
        let st = state.lock().unwrap();
        (st.client.clone(), st.store.clone())
    };
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    let (q_res, tr_res) = tokio::join!(cli.vault_quota(), cli.list_all_tracks("personal", "", "", ""));
    {
        let mut st = state.lock().unwrap();
        if let Ok(q) = q_res {
            st.vault_quota = q;
        }
        if let Ok(page) = tr_res {
            let mut trks = page.tracks;
            store.apply_track_meta_overrides(&mut trks);
            st.vault_tracks = trks;
        }
        st.recompute_home_hires();
    }
    let _ = app.emit("data:refreshed", ());
    get_vault_data(state, None, None)
}

#[tauri::command]
pub async fn upload_vault_files(
    app: AppHandle,
    state: State<'_, SharedState>,
    paths: Vec<String>,
) -> Result<VaultDataDto, String> {
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;

    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let expanded = expand_tilde(trimmed);
        let path = PathBuf::from(&expanded);
        if !path.is_file() {
            emit_toast(&app, format!("Berkas tidak ditemukan: {trimmed}"));
            continue;
        }
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("track.flac")
            .to_string();
        let total = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let app_prog = app.clone();
        let fname_prog = fname.clone();

        let res = cli
            .upload_vault_file_with_progress(&path, &fname, move |done_b, tot_b, _stage| {
                let ratio = if tot_b > 0 {
                    (done_b as f32 / tot_b as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let _ = app_prog.emit(
                    "vault:upload-progress",
                    UploadProgressDto {
                        file_name: fname_prog.clone(),
                        uploaded_bytes: done_b,
                        total_bytes: tot_b,
                        ratio,
                        done: false,
                        error: None,
                    },
                );
            })
            .await;

        match res {
            Ok(_) => {
                let _ = app.emit(
                    "vault:upload-progress",
                    UploadProgressDto {
                        file_name: fname.clone(),
                        uploaded_bytes: total,
                        total_bytes: total,
                        ratio: 1.0,
                        done: true,
                        error: None,
                    },
                );
                emit_toast(&app, format!("Berhasil mengunggah {fname} ke Vault."));
            }
            Err(e) => {
                let _ = app.emit(
                    "vault:upload-progress",
                    UploadProgressDto {
                        file_name: fname.clone(),
                        uploaded_bytes: 0,
                        total_bytes: total,
                        ratio: 0.0,
                        done: true,
                        error: Some(e.to_string()),
                    },
                );
                emit_toast(&app, format!("Gagal mengunggah {fname}: {e}"));
            }
        }
    }

    refresh_vault(app, state).await
}

#[tauri::command]
pub async fn delete_vault_tracks(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_ids: Option<Vec<String>>,
) -> Result<VaultDataDto, String> {
    let (cli, ids) = {
        let st = state.lock().unwrap();
        let list = track_ids.unwrap_or_else(|| st.vault_selected.iter().cloned().collect());
        (st.client.clone(), list)
    };
    if ids.is_empty() {
        return Err("Pilih minimal satu lagu Vault untuk dihapus.".to_string());
    }
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    cli.delete_vault_tracks(&ids, true)
        .await
        .map_err(|e| e.to_string())?;
    {
        let mut st = state.lock().unwrap();
        for id in &ids {
            st.vault_selected.remove(id);
        }
    }
    emit_toast(&app, format!("{} lagu dihapus dari Vault.", ids.len()));
    refresh_vault(app, state).await
}

#[tauri::command]
pub async fn set_vault_visibility(
    app: AppHandle,
    state: State<'_, SharedState>,
    visibility: String,
    track_ids: Option<Vec<String>>,
) -> Result<VaultDataDto, String> {
    let (cli, ids) = {
        let st = state.lock().unwrap();
        let list = track_ids.unwrap_or_else(|| st.vault_selected.iter().cloned().collect());
        (st.client.clone(), list)
    };
    if ids.is_empty() {
        return Err("Pilih lagu Vault terlebih dahulu.".to_string());
    }
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;
    cli.update_vault_visibility(&ids, &visibility)
        .await
        .map_err(|e| e.to_string())?;
    emit_toast(&app, format!("Visibilitas diperbarui ke {visibility}."));
    refresh_vault(app, state).await
}

#[tauri::command]
pub async fn save_vault_metadata(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: Option<String>,
    title: String,
    artist: String,
    album: String,
) -> Result<VaultDataDto, String> {
    let (cli, store, target_id) = {
        let st = state.lock().unwrap();
        let tid = track_id
            .filter(|s| !s.trim().is_empty())
            .or_else(|| st.vault_selected.iter().next().cloned());
        (st.client.clone(), st.store.clone(), tid)
    };
    let tid = target_id.ok_or_else(|| "Pilih lagu Vault yang ingin diedit.".to_string())?;
    let cli = cli.ok_or_else(|| "Belum login.".to_string())?;

    match cli
        .update_vault_track_metadata(&tid, title.trim(), artist.trim(), album.trim(), 0)
        .await
    {
        Ok(_) => {
            let _ = store.delete_track_meta_override(&tid);
            emit_toast(&app, "Metadata lagu berhasil disimpan ke server.");
        }
        Err(_) => {
            // Invariant: fallback lokal saat endpoint PATCH server belum tersedia (404/405)
            let ov = TrackMetaOverride {
                track_id: tid.clone(),
                title: title.trim().to_string(),
                artist: artist.trim().to_string(),
                album: album.trim().to_string(),
                track_no: 0,
            };
            store
                .save_track_meta_override(&ov)
                .map_err(|e| e.to_string())?;
            emit_toast(
                &app,
                "Metadata disimpan lokal di perangkat (endpoint server belum tersedia).",
            );
        }
    }

    refresh_vault(app, state).await
}

#[tauri::command]
pub fn get_offline_data(
    state: State<'_, SharedState>,
    group_mode: Option<String>,
    search: Option<String>,
) -> Result<OfflineDataDto, String> {
    let mut st = state.lock().unwrap();
    if let Some(m) = group_mode {
        st.offline_group_mode = m;
    }
    if let Some(s) = search {
        st.offline_search = s;
    }
    Ok(OfflineDataDto {
        cache_info: st.build_cache_info_dto(),
        group_mode: st.offline_group_mode.clone(),
        search: st.offline_search.clone(),
        group_rows: st.build_offline_group_rows(),
        local_folder: st.local_folder.clone(),
        local_count: st.local_tracks.len(),
    })
}

#[tauri::command]
pub fn toggle_offline_group(
    state: State<'_, SharedState>,
    kind: String,
    key: String,
) -> Result<OfflineDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if kind == "artist" {
            if !st.offline_expanded_artists.remove(&key) {
                st.offline_expanded_artists.insert(key);
            }
        } else if kind == "album" {
            if !st.offline_expanded_albums.remove(&key) {
                st.offline_expanded_albums.insert(key);
            }
        }
    }
    get_offline_data(state, None, None)
}

fn emit_download_queue(app: &AppHandle, state: &SharedState) {
    let jobs = { state.lock().unwrap().download_jobs.clone() };
    let _ = app.emit("offline:download-queue", jobs);
}

fn ensure_download_worker(app: AppHandle, state: SharedState) {
    let rt = {
        let mut st = state.lock().unwrap();
        if st.download_worker_running {
            return;
        }
        st.download_worker_running = true;
        st.rt.clone()
    };

    rt.spawn(async move {
        loop {
            let next_job = {
                let mut st = state.lock().unwrap();
                let pos = st.download_jobs.iter().position(|j| j.status == "queued");
                if let Some(i) = pos {
                    let tid = st.download_jobs[i].track_id.clone();
                    st.download_jobs[i].status = "downloading".to_string();
                    st.download_jobs[i].error = None;
                    let cancel_flag = Arc::new(AtomicBool::new(false));
                    st.download_cancels.insert(tid.clone(), cancel_flag.clone());
                    let track = st
                        .download_tracks
                        .get(&tid)
                        .cloned()
                        .or_else(|| st.find_track_by_id(&tid));
                    Some((
                        tid,
                        track,
                        st.client.clone(),
                        st.store.clone(),
                        cancel_flag,
                        st.rt.clone(),
                    ))
                } else {
                    st.download_worker_running = false;
                    None
                }
            };

            let Some((tid, track_opt, cli_opt, store, cancel_flag, inner_rt)) = next_job else {
                break;
            };

            emit_download_queue(&app, &state);

            let Some(track) = track_opt else {
                let mut st = state.lock().unwrap();
                st.download_cancels.remove(&tid);
                if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid) {
                    j.status = "failed".to_string();
                    j.error = Some("Track tidak ditemukan.".to_string());
                }
                drop(st);
                emit_download_queue(&app, &state);
                continue;
            };

            let Some(cli) = cli_opt else {
                let mut st = state.lock().unwrap();
                st.download_cancels.remove(&tid);
                if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid) {
                    j.status = "failed".to_string();
                    j.error = Some("Belum login.".to_string());
                }
                drop(st);
                emit_download_queue(&app, &state);
                continue;
            };

            let app_prog = app.clone();
            let state_prog = state.clone();
            let tid_inner = tid.clone();
            let fallback_total = track.size_bytes.max(0) as u64;
            let cancel_inner = cancel_flag.clone();

            let jh = inner_rt.spawn(async move {
                if cancel_inner.load(Ordering::SeqCst) {
                    return Err("__cancelled__".to_string());
                }
                let stream = cli.track_stream(&tid_inner).await.map_err(|e| e.to_string())?;
                if cancel_inner.load(Ordering::SeqCst) {
                    return Err("__cancelled__".to_string());
                }
                let mut last_emit = Instant::now() - Duration::from_secs(1);
                let bytes = cli
                    .download_stream_bytes_with_progress(&stream, move |done_b, tot_b| {
                        if cancel_inner.load(Ordering::SeqCst) {
                            return;
                        }
                        let eff_total = if tot_b > 0 { tot_b } else { fallback_total };
                        let now = Instant::now();
                        if now.duration_since(last_emit) >= Duration::from_millis(100)
                            || (eff_total > 0 && done_b >= eff_total)
                        {
                            last_emit = now;
                            let ratio = if eff_total > 0 {
                                (done_b as f32 / eff_total as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let jobs = {
                                let mut st = state_prog.lock().unwrap();
                                if let Some(j) =
                                    st.download_jobs.iter_mut().find(|j| j.track_id == tid_inner)
                                {
                                    if j.status == "downloading" {
                                        j.downloaded_bytes = done_b;
                                        j.total_bytes = eff_total;
                                        j.ratio = ratio;
                                    }
                                }
                                st.download_jobs.clone()
                            };
                            let _ = app_prog.emit("offline:download-queue", jobs);
                        }
                    })
                    .await
                    .map_err(|e| e.to_string())?;
                Ok::<Vec<u8>, String>(bytes)
            });

            {
                let mut st = state.lock().unwrap();
                st.download_handles.insert(tid.clone(), jh.abort_handle());
            }

            let res = jh.await;

            {
                let mut st = state.lock().unwrap();
                st.download_handles.remove(&tid);
                st.download_cancels.remove(&tid);
            }

            match res {
                Ok(Ok(bytes)) if !cancel_flag.load(Ordering::SeqCst) => {
                    let final_len = bytes.len() as u64;
                    match store.store_cached_audio(&track, &bytes) {
                        Ok(_) => {
                            let mut st = state.lock().unwrap();
                            st.cached_ids.insert(track.id.clone());
                            if !st.offline_tracks.iter().any(|t| t.id == track.id) {
                                st.offline_tracks.insert(0, track.clone());
                            }
                            if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid)
                            {
                                j.downloaded_bytes = final_len;
                                j.total_bytes = final_len;
                                j.ratio = 1.0;
                                j.status = "done".to_string();
                                j.error = None;
                            }
                            drop(st);
                            emit_download_queue(&app, &state);
                            let _ = app.emit("data:refreshed", ());
                        }
                        Err(e) => {
                            let mut st = state.lock().unwrap();
                            if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid)
                            {
                                j.status = "failed".to_string();
                                j.error = Some(e.to_string());
                            }
                            drop(st);
                            emit_download_queue(&app, &state);
                        }
                    }
                }
                Ok(Err(e)) if e != "__cancelled__" && !cancel_flag.load(Ordering::SeqCst) => {
                    let mut st = state.lock().unwrap();
                    if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid) {
                        j.status = "failed".to_string();
                        j.error = Some(e);
                    }
                    drop(st);
                    emit_download_queue(&app, &state);
                }
                _ => {
                    let mut st = state.lock().unwrap();
                    if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == tid) {
                        j.status = "cancelled".to_string();
                        j.error = None;
                    }
                    drop(st);
                    emit_download_queue(&app, &state);
                }
            }
        }
    });
}

fn enqueue_download_tracks(app: &AppHandle, state: &SharedState, tracks: Vec<PlayerTrack>) -> usize {
    let mut added = 0usize;
    let mut skipped_count = 0usize;
    let mut last_blocked_msg = String::new();
    let is_en = { state.lock().unwrap().is_english() };
    {
        let mut st = state.lock().unwrap();
        let can_dl = st.user_can_download;
        for track in tracks {
            if st.cached_ids.contains(&track.id) {
                continue;
            }
            if !download_permitted(&track, can_dl) {
                skipped_count += 1;
                last_blocked_msg = download_blocked_message(&track, is_en);
                continue;
            }
            st.download_tracks.insert(track.id.clone(), track.clone());
            if let Some(existing) = st
                .download_jobs
                .iter_mut()
                .find(|j| j.track_id == track.id)
            {
                if existing.status == "queued" || existing.status == "downloading" {
                    continue;
                }
                existing.downloaded_bytes = 0;
                existing.total_bytes = track.size_bytes.max(0) as u64;
                existing.ratio = 0.0;
                existing.status = "queued".to_string();
                existing.error = None;
                added += 1;
            } else {
                st.download_jobs.push(DownloadQueueItemDto {
                    track_id: track.id.clone(),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    cover_hash: track.cover_hash.clone(),
                    downloaded_bytes: 0,
                    total_bytes: track.size_bytes.max(0) as u64,
                    ratio: 0.0,
                    status: "queued".to_string(),
                    error: None,
                });
                added += 1;
            }
        }
    }
    if skipped_count == 1 && !last_blocked_msg.is_empty() {
        emit_toast(app, last_blocked_msg);
    } else if skipped_count > 1 {
        let msg = if is_en {
            format!("{skipped_count} tracks skipped because downloads are not allowed.")
        } else {
            format!("{skipped_count} lagu dilewati karena unduhan tidak diizinkan.")
        };
        emit_toast(app, msg);
    }
    if added > 0 {
        emit_download_queue(app, state);
        ensure_download_worker(app.clone(), state.clone());
    }
    added
}

#[tauri::command]
pub fn get_download_queue(state: State<'_, SharedState>) -> Result<Vec<DownloadQueueItemDto>, String> {
    Ok(state.lock().unwrap().download_jobs.clone())
}

#[tauri::command]
pub fn cancel_download(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<Vec<DownloadQueueItemDto>, String> {
    let jobs = {
        let mut st = state.lock().unwrap();
        if let Some(flag) = st.download_cancels.get(&track_id) {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = st.download_handles.remove(&track_id) {
            handle.abort();
        }
        if let Some(j) = st.download_jobs.iter_mut().find(|j| j.track_id == track_id) {
            if j.status == "queued" || j.status == "downloading" {
                j.status = "cancelled".to_string();
                j.error = None;
            }
        }
        st.download_jobs.clone()
    };
    let _ = app.emit("offline:download-queue", jobs.clone());
    Ok(jobs)
}

#[tauri::command]
pub fn cancel_all_downloads(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<Vec<DownloadQueueItemDto>, String> {
    let jobs = {
        let mut st = state.lock().unwrap();
        for flag in st.download_cancels.values() {
            flag.store(true, Ordering::SeqCst);
        }
        for (_, handle) in st.download_handles.drain() {
            handle.abort();
        }
        for j in &mut st.download_jobs {
            if j.status == "queued" || j.status == "downloading" {
                j.status = "cancelled".to_string();
                j.error = None;
            }
        }
        st.download_jobs.clone()
    };
    let _ = app.emit("offline:download-queue", jobs.clone());
    Ok(jobs)
}

#[tauri::command]
pub fn retry_download(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<Vec<DownloadQueueItemDto>, String> {
    let track = {
        let st = state.lock().unwrap();
        st.download_tracks
            .get(&track_id)
            .cloned()
            .or_else(|| st.find_track_by_id(&track_id))
    }
    .ok_or_else(|| "Track tidak ditemukan untuk diulang.".to_string())?;
    enqueue_download_tracks(&app, state.inner(), vec![track]);
    Ok(state.lock().unwrap().download_jobs.clone())
}

#[tauri::command]
pub fn remove_download_item(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<Vec<DownloadQueueItemDto>, String> {
    let jobs = {
        let mut st = state.lock().unwrap();
        if let Some(flag) = st.download_cancels.get(&track_id) {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = st.download_handles.remove(&track_id) {
            handle.abort();
        }
        st.download_jobs.retain(|j| j.track_id != track_id);
        st.download_jobs.clone()
    };
    let _ = app.emit("offline:download-queue", jobs.clone());
    Ok(jobs)
}

#[tauri::command]
pub fn clear_finished_downloads(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<Vec<DownloadQueueItemDto>, String> {
    let jobs = {
        let mut st = state.lock().unwrap();
        st.download_jobs
            .retain(|j| j.status == "queued" || j.status == "downloading");
        st.download_jobs.clone()
    };
    let _ = app.emit("offline:download-queue", jobs.clone());
    Ok(jobs)
}

#[tauri::command]
pub async fn toggle_cache(
    app: AppHandle,
    state: State<'_, SharedState>,
    track_id: String,
) -> Result<bool, String> {
    let (store, already, active_dl, track_opt) = {
        let st = state.lock().unwrap();
        let active = st
            .download_jobs
            .iter()
            .any(|j| j.track_id == track_id && (j.status == "queued" || j.status == "downloading"));
        (
            st.store.clone(),
            st.cached_ids.contains(&track_id),
            active,
            st.find_track_by_id(&track_id),
        )
    };

    if active_dl {
        let _ = cancel_download(app, state, track_id);
        return Ok(false);
    }

    if already {
        store
            .remove_cached_track(&track_id)
            .map_err(|e| e.to_string())?;
        let mut st = state.lock().unwrap();
        st.cached_ids.remove(&track_id);
        st.offline_tracks.retain(|t| t.id != track_id);
        let _ = app.emit("data:refreshed", ());
        emit_toast(&app, "Lagu dihapus dari cache offline.");
        return Ok(false);
    }

    let track = track_opt.ok_or_else(|| "Track tidak ditemukan.".to_string())?;
    let added = enqueue_download_tracks(&app, state.inner(), vec![track]);
    Ok(added > 0)
}

#[tauri::command]
pub async fn cache_album(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<usize, String> {
    let tracks = { state.lock().unwrap().detail_tracks.clone() };
    let added = enqueue_download_tracks(&app, state.inner(), tracks);
    if added > 0 {
        emit_toast(&app, format!("{added} lagu ditambahkan ke antrean unduhan."));
    }
    Ok(added)
}

#[tauri::command]
pub fn remove_offline_target(
    app: AppHandle,
    state: State<'_, SharedState>,
    kind: String,
    key: String,
) -> Result<OfflineDataDto, String> {
    let (removed, label) = {
        let mut st = state.lock().unwrap();
        let ids: Vec<String> = match kind.as_str() {
            "track" => vec![key.clone()],
            "artist" => st
                .offline_tracks
                .iter()
                .filter(|t| {
                    let art = if t.artist.trim().is_empty() {
                        "Unknown Artist"
                    } else {
                        t.artist.as_str()
                    };
                    art == key
                })
                .map(|t| t.id.clone())
                .collect(),
            "album" => {
                let (want_art, want_alb) = key.split_once("::").unwrap_or(("", key.as_str()));
                st.offline_tracks
                    .iter()
                    .filter(|t| {
                        let art = if t.artist.trim().is_empty() {
                            "Unknown Artist"
                        } else {
                            t.artist.as_str()
                        };
                        let alb = if t.album.trim().is_empty() {
                            "Singles"
                        } else {
                            t.album.as_str()
                        };
                        art == want_art && alb == want_alb
                    })
                    .map(|t| t.id.clone())
                    .collect()
            }
            _ => Vec::new(),
        };

        let mut count = 0usize;
        for id in &ids {
            let _ = st.store.remove_cached_track(id);
            st.cached_ids.remove(id);
            count += 1;
        }
        let id_set: std::collections::HashSet<&str> = ids.iter().map(|s| s.as_str()).collect();
        st.offline_tracks.retain(|t| !id_set.contains(t.id.as_str()));
        let lbl = match kind.as_str() {
            "artist" => format!("{count} lagu dari artis \"{key}\" dihapus dari offline."),
            "album" => {
                let alb = key.split_once("::").map(|(_, a)| a).unwrap_or(&key);
                format!("{count} lagu dari album \"{alb}\" dihapus dari offline.")
            }
            _ => "Lagu dihapus dari offline.".to_string(),
        };
        (count, lbl)
    };
    if removed > 0 {
        emit_toast(&app, label);
        let _ = app.emit("data:refreshed", ());
    }
    get_offline_data(state, None, None)
}

#[tauri::command]
pub fn clear_offline_cache(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<OfflineDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        st.store.clear_audio_cache().map_err(|e| e.to_string())?;
        st.cached_ids.clear();
        st.offline_tracks.clear();
    }
    emit_toast(&app, "Cache offline dibersihkan.");
    let _ = app.emit("data:refreshed", ());
    get_offline_data(state, None, None)
}

/// Memindai folder musik lokal di latar belakang (non-blocking) saat startup atau refresh.
pub fn spawn_local_music_autoscan(app: AppHandle, state: SharedState) {
    let (rt, enabled, folder, store, min_dur, skip_banksal, scan_gen) = {
        let st = state.lock().unwrap();
        let next_gen = st.local_scan_gen.fetch_add(1, Ordering::SeqCst) + 1;
        (
            st.rt.clone(),
            st.settings.local_music_enabled,
            st.local_folder.clone(),
            st.store.clone(),
            if st.settings.local_skip_short_enabled {
                st.settings.local_min_duration_secs
            } else {
                0
            },
            st.settings.local_skip_banksal_folder,
            next_gen,
        )
    };
    if !enabled || folder.trim().is_empty() {
        return;
    }
    let expanded = expand_tilde(folder.trim());
    let path = PathBuf::from(&expanded);
    if !path.is_dir() {
        return;
    }
    rt.spawn(async move {
        let scan_res = tokio::task::spawn_blocking(move || {
            let tracks =
                scan_local_music_with_options(&[path], min_dur, skip_banksal, Some(&store));
            let albums = build_local_albums(&tracks);
            (tracks, albums)
        })
        .await;
        if let Ok((tracks, albums)) = scan_res {
            let committed = {
                let mut st = state.lock().unwrap();
                if st.local_scan_gen.load(Ordering::SeqCst) == scan_gen {
                    st.local_tracks = tracks;
                    st.local_albums = albums;
                    st.recompute_home_hires();
                    true
                } else {
                    false
                }
            };
            if committed {
                let _ = app.emit("data:refreshed", ());
            }
        }
    });
}

#[tauri::command]
pub async fn scan_local_music(
    app: AppHandle,
    state: State<'_, SharedState>,
    folder: String,
) -> Result<OfflineDataDto, String> {
    let trimmed = folder.trim().to_string();
    let expanded = expand_tilde(&trimmed);
    let path = PathBuf::from(&expanded);
    if !path.is_dir() {
        return Err(format!("Folder tidak ditemukan: {}", trimmed));
    }
    let (store, min_dur, skip_banksal, scan_gen) = {
        let st = state.lock().unwrap();
        let next_gen = st.local_scan_gen.fetch_add(1, Ordering::SeqCst) + 1;
        (
            st.store.clone(),
            if st.settings.local_skip_short_enabled {
                st.settings.local_min_duration_secs
            } else {
                0
            },
            st.settings.local_skip_banksal_folder,
            next_gen,
        )
    };
    let (tracks, albums) = tokio::task::spawn_blocking(move || {
        let tracks = scan_local_music_with_options(&[path], min_dur, skip_banksal, Some(&store));
        let albums = build_local_albums(&tracks);
        (tracks, albums)
    })
    .await
    .map_err(|e| format!("Gagal memindai musik lokal: {e}"))?;

    let count = tracks.len();
    let committed = {
        let mut st = state.lock().unwrap();
        if st.local_scan_gen.load(Ordering::SeqCst) == scan_gen {
            st.local_folder = trimmed;
            st.settings.local_music_folder = st.local_folder.clone();
            let _ = st.store.save_settings(&st.settings);
            st.local_tracks = tracks;
            st.local_albums = albums;
            st.recompute_home_hires();
            true
        } else {
            false
        }
    };
    if committed {
        emit_toast(&app, format!("{count} lagu lokal berhasil dipindai."));
        let _ = app.emit("data:refreshed", ());
    }
    get_offline_data(state, None, None)
}

#[tauri::command]
pub fn get_settings_data(state: State<'_, SharedState>) -> Result<SettingsDataDto, String> {
    let st = state.lock().unwrap();
    let saved_profile_count = st
        .store
        .list_output_profiles()
        .map(|v| v.len())
        .unwrap_or(0);
    let selected_device = if st.settings.output_device.trim().is_empty() {
        "Default Output".to_string()
    } else {
        st.settings.output_device.clone()
    };
    Ok(SettingsDataDto {
        settings: st.settings.clone(),
        devices: st.audio_devices.clone(),
        selected_device,
        dac_devices: st.dac_devices.clone(),
        selected_dac: st.settings.direct_dac_device.clone(),
        cache_info: st.build_cache_info_dto(),
        pipeline: st.build_pipeline_dto(),
        eq_preset_label: eq_preset_label_for(&st.settings.eq_preset),
        peq_filters: st.settings.peq_filters.clone(),
        saved_profile_count,
    })
}

#[tauri::command]
pub fn scan_dacs(state: State<'_, SharedState>) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        st.audio_devices = AudioEngine::list_output_devices()
            .into_iter()
            .map(|d| d.name)
            .collect();
        st.dac_devices = AudioEngine::list_dac_devices();
    }
    get_settings_data(state)
}

#[tauri::command]
pub fn select_device(
    app: AppHandle,
    state: State<'_, SharedState>,
    device: String,
) -> Result<SettingsDataDto, String> {
    let reopen_pos = {
        let mut st = state.lock().unwrap();
        let pref = if device == "Default Output" || device.trim().is_empty() {
            st.settings.output_device.clear();
            None
        } else {
            st.settings.output_device = device.clone();
            Some(device)
        };
        st.audio.set_preferred_device(pref.clone());
        st.audio
            .reconfigure_output(pref, st.settings.exclusive_bit_perfect);
        let _ = st.store.save_settings(&st.settings);
        let snap = st.audio.snapshot();
        if matches!(snap.status, PlaybackStatus::Playing | PlaybackStatus::Loading)
            && st.current_track().is_some()
        {
            Some(snap.position_ms)
        } else {
            None
        }
    };
    if let Some(pos_ms) = reopen_pos {
        play_current_queue_track(&app, state.inner(), pos_ms);
    } else {
        emit_playback_state(&app, state.inner());
    }
    get_settings_data(state)
}

#[tauri::command]
pub fn select_dac(
    app: AppHandle,
    state: State<'_, SharedState>,
    hw_id: String,
) -> Result<SettingsDataDto, String> {
    let reopen_pos = {
        let mut st = state.lock().unwrap();
        st.settings.direct_dac_device = hw_id.clone();
        st.audio.set_direct_dac_device(&hw_id);
        let pref = if st.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(st.settings.output_device.clone())
        };
        st.audio
            .reconfigure_output(pref, st.settings.exclusive_bit_perfect);
        let _ = st.store.save_settings(&st.settings);
        let snap = st.audio.snapshot();
        if matches!(snap.status, PlaybackStatus::Playing | PlaybackStatus::Loading)
            && st.current_track().is_some()
        {
            Some(snap.position_ms)
        } else {
            None
        }
    };
    if let Some(pos_ms) = reopen_pos {
        play_current_queue_track(&app, state.inner(), pos_ms);
    } else {
        emit_playback_state(&app, state.inner());
    }
    get_settings_data(state)
}

#[tauri::command]
pub fn update_audio_settings(
    app: AppHandle,
    state: State<'_, SharedState>,
    patch: AudioSettingsPatch,
) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if let Some(v) = patch.exclusive_bit_perfect {
            st.settings.exclusive_bit_perfect = v;
        }
        if let Some(v) = patch.bit_perfect_app_volume {
            st.settings.bit_perfect_app_volume = v;
            st.audio.set_bit_perfect_app_volume(v);
        }
        if let Some(v) = patch.gapless_playback {
            st.settings.gapless_playback = v;
        }
        if let Some(m) = patch.replay_gain_mode {
            st.settings.replay_gain_mode = m.clone();
            st.audio.set_replay_gain_mode(&m);
        }
        if let Some(c) = patch.channel_mode {
            st.settings.channel_mode = c.clone();
            st.audio.set_channel_mode(&c);
        }
        if let Some(ms) = patch.buffer_ms {
            st.settings.buffer_ms = ms;
            st.audio.set_buffer_ms(ms);
        }
        if let Some(bg) = patch.background_playback {
            st.settings.background_playback = bg;
        }
        if let Some(al) = patch.auto_lyrics_enabled {
            st.settings.auto_lyrics_enabled = al;
        }
        if let Some(rp) = patch.remember_track_position {
            st.settings.remember_track_position = rp;
        }
        let pref = if st.settings.output_device.trim().is_empty() {
            None
        } else {
            Some(st.settings.output_device.clone())
        };
        st.audio
            .reconfigure_output(pref, st.settings.exclusive_bit_perfect);
        let _ = st.store.save_settings(&st.settings);
    }
    emit_playback_state(&app, state.inner());
    get_settings_data(state)
}

#[tauri::command]
pub fn update_dsp_settings(
    app: AppHandle,
    state: State<'_, SharedState>,
    patch: DspSettingsPatch,
) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if let Some(en) = patch.eq_enabled {
            st.settings.eq_enabled = en;
        }
        if let Some(m) = patch.eq_mode {
            st.settings.eq_mode = m;
        }
        if let Some(preset) = patch.eq_preset {
            st.settings.eq_preset = preset.clone();
            if let Some((_, _, bands)) = EQ_PRESETS
                .iter()
                .find(|(k, _, _)| k.eq_ignore_ascii_case(&preset))
            {
                st.settings.eq_bands = *bands;
            }
        }
        if let Some(bands) = patch.eq_bands {
            st.settings.eq_bands = bands;
            st.settings.eq_preset = "custom".to_string();
        }
        if let Some(cf) = patch.crossfeed_enabled {
            st.settings.crossfeed_enabled = cf;
        }
        if let Some(lv) = patch.crossfeed_level {
            st.settings.crossfeed_level = lv.clamp(0.0, 1.0);
        }
        if let Some(bal) = patch.balance_lr_db {
            st.settings.balance_lr_db = bal.clamp(-6.0, 6.0);
        }
        st.audio.set_eq_config(eq_config_from_settings(&st.settings));
        let _ = st.store.save_settings(&st.settings);
    }
    emit_playback_state(&app, state.inner());
    get_settings_data(state)
}

#[tauri::command]
pub fn cycle_eq_preset(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        let idx = EQ_PRESETS
            .iter()
            .position(|(k, _, _)| k.eq_ignore_ascii_case(&st.settings.eq_preset))
            .map(|i| (i + 1) % EQ_PRESETS.len())
            .unwrap_or(0);
        let (code, _, bands) = EQ_PRESETS[idx];
        st.settings.eq_preset = code.to_string();
        st.settings.eq_bands = bands;
        st.settings.eq_mode = "geq".to_string();
        st.settings.eq_enabled = code != "flat";
        st.audio.set_eq_config(eq_config_from_settings(&st.settings));
        let _ = st.store.save_settings(&st.settings);
    }
    emit_playback_state(&app, state.inner());
    get_settings_data(state)
}

#[tauri::command]
pub fn import_autoeq(
    app: AppHandle,
    state: State<'_, SharedState>,
    path: String,
) -> Result<SettingsDataDto, String> {
    let expanded = expand_tilde(path.trim());
    let content = std::fs::read_to_string(&expanded)
        .map_err(|e| format!("Gagal membaca berkas AutoEQ: {e}"))?;
    let name = Path::new(&expanded)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("AutoEQ");
    let parsed = parse_autoeq_txt(&content, name);
    if parsed.filters.is_empty() {
        return Err("Tidak ada filter Parametric EQ valid ditemukan di berkas AutoEQ.".to_string());
    }
    let filter_count = parsed.filters.len();
    {
        let mut st = state.lock().unwrap();
        st.settings.eq_mode = "peq".to_string();
        st.settings.eq_enabled = true;
        st.settings.peq_profile_name = parsed.name.clone();
        st.settings.eq_preamp_db = parsed.preamp_db;
        st.settings.peq_filters = parsed.filters;
        st.audio.set_eq_config(eq_config_from_settings(&st.settings));
        let _ = st.store.save_settings(&st.settings);
    }
    emit_toast(
        &app,
        format!("Profil AutoEQ \"{name}\" ({filter_count} filter) diaktifkan."),
    );
    get_settings_data(state)
}

#[tauri::command]
pub fn save_output_profile(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<SettingsDataDto, String> {
    {
        let st = state.lock().unwrap();
        let dev = if st.settings.direct_dac_device != "auto"
            && !st.settings.direct_dac_device.is_empty()
        {
            st.settings.direct_dac_device.clone()
        } else if !st.settings.output_device.is_empty() {
            st.settings.output_device.clone()
        } else {
            "default".to_string()
        };
        let mut prof = OutputDeviceProfile::default_for(&dev, &dev, "usb_dac");
        prof.exclusive_bit_perfect = st.settings.exclusive_bit_perfect;
        prof.bit_perfect_app_volume = st.settings.bit_perfect_app_volume;
        prof.safe_volume = st.settings.volume;
        prof.eq_enabled = st.settings.eq_enabled;
        prof.eq_preset = st.settings.eq_preset.clone();
        st.store
            .upsert_output_profile(prof)
            .map_err(|e| e.to_string())?;
    }
    emit_toast(&app, "Profil perangkat output tersimpan.");
    get_settings_data(state)
}

#[tauri::command]
pub fn update_stream_cache(
    state: State<'_, SharedState>,
    enabled: bool,
    prefetch_secs: u32,
    max_mb: u32,
) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        st.settings.stream_cache_enabled = enabled;
        st.settings.stream_prefetch_secs = prefetch_secs;
        st.settings.stream_cache_max_mb = max_mb;
        st.audio.set_stream_cache_enabled(enabled);
        st.audio.set_stream_cache_prefetch_secs(prefetch_secs);
        st.audio.set_stream_cache_max_mb(max_mb);
        let _ = st.store.save_settings(&st.settings);
    }
    get_settings_data(state)
}

#[tauri::command]
pub fn clear_stream_cache(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<SettingsDataDto, String> {
    {
        let st = state.lock().unwrap();
        st.audio.clear_stream_cache().map_err(|e| e.to_string())?;
    }
    emit_toast(&app, "Cache streaming sementara dibersihkan.");
    get_settings_data(state)
}

#[tauri::command]
pub fn update_ui_settings(
    state: State<'_, SharedState>,
    patch: UiSettingsPatch,
) -> Result<SettingsDataDto, String> {
    {
        let mut st = state.lock().unwrap();
        if let Some(t) = patch.theme {
            st.settings.theme = match t.as_str() {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                _ => ThemeMode::System,
            };
        }
        if let Some(cs) = patch.color_scheme {
            st.settings.color_scheme = cs;
        }
        if let Some(style) = patch.ui_style {
            let norm = style.trim().to_ascii_lowercase();
            st.settings.ui_style = if norm.is_empty() {
                "default".to_string()
            } else {
                norm
            };
        }
        if let Some(lang) = patch.language {
            st.settings.language = lang;
        }
        if let Some(sc) = patch.ui_scale_pct {
            st.settings.ui_scale_pct = sc.clamp(90, 110);
        }
        if let Some(v) = patch.spin_disc {
            st.settings.spin_disc = v;
        }
        if let Some(v) = patch.reduce_motion {
            st.settings.reduce_motion = v;
        }
        if let Some(v) = patch.depth_aura {
            st.settings.depth_aura = v;
        }
        if let Some(v) = patch.browse_queue_inspector {
            st.settings.browse_queue_inspector = v;
        }
        let _ = st.store.save_settings(&st.settings);
    }
    get_settings_data(state)
}

#[tauri::command]
pub fn get_profile_data(state: State<'_, SharedState>) -> Result<ProfileDataDto, String> {
    let st = state.lock().unwrap();
    let user = st.profile.clone();
    let username = user
        .as_ref()
        .map(|u| {
            if !u.display.trim().is_empty() {
                u.display.clone()
            } else {
                u.username.clone()
            }
        })
        .unwrap_or_else(|| "owner".to_string());
    let tier_norm = user
        .as_ref()
        .map(|u| normalize_tier(&u.tier))
        .unwrap_or_else(|| "free".to_string());
    let tier_label = tier_norm.to_uppercase();
    let is_owner = user
        .as_ref()
        .map(|u| u.role.eq_ignore_ascii_case("owner") || u.role.eq_ignore_ascii_case("admin"))
        .unwrap_or(false);
    let handle = user
        .as_ref()
        .map(|u| u.username.clone())
        .unwrap_or_else(|| "owner".to_string());
    let subtitle = format!("@{handle} · {tier_label}");

    Ok(ProfileDataDto {
        user,
        username,
        subtitle,
        tier_label,
        tier_style: tier_norm,
        is_owner,
        has_avatar: st.avatar_bytes.is_some(),
        avatar_cache_key: st.avatar_cache_key.clone(),
        vault_quota: st.build_vault_quota_dto(),
        accounts: st.build_account_dtos(),
        stats: st.build_listening_stats_dto(),
    })
}

#[tauri::command]
pub async fn refresh_stats(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ProfileDataDto, String> {
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    let (prof_res, stats_res, hist_res, quota_res) = tokio::join!(
        cli.get_me_profile(),
        cli.get_me_stats(10),
        cli.list_history(200),
        cli.vault_quota(),
    );
    let mut stats_err: Option<String> = None;
    {
        let mut st = state.lock().unwrap();
        if let Ok(u) = prof_res {
            st.user_can_download = u.can_download;
            st.profile = Some(u);
        }
        if let Ok(hist) = hist_res {
            st.history_tracks = hist.history.iter().map(|i| i.track.clone()).collect();
            st.history_items = hist.history;
        }
        match stats_res {
            Ok(Some(stats)) => {
                st.top_song_tracks = stats.top_songs.iter().map(|s| s.track.clone()).collect();
                st.top_song_counts = stats.top_songs.iter().map(|s| s.plays.max(0) as usize).collect();
                st.stats_from_history_fallback = false;
                st.stats_capped = stats.history_capped;
                st.profile_stats = Some(stats);
            }
            Ok(None) => {
                st.profile_stats = None;
                st.stats_from_history_fallback = true;
                st.stats_capped = st.history_items.len() >= 200;
                let computed = crate::state::compute_listening_stats(&st.history_items);
                st.top_song_tracks = computed.top_songs.iter().map(|(t, _)| t.clone()).collect();
                st.top_song_counts = computed.top_songs.iter().map(|(_, c)| *c).collect();
            }
            Err(err) => {
                tracing::warn!("refresh_stats: /api/v1/me/stats failed: {err}");
                stats_err = Some(format!("Gagal memuat statistik server: {err}"));
            }
        }
        if let Ok(q) = quota_res {
            st.vault_quota = q;
        }
    }
    if let Some(msg) = stats_err {
        emit_toast(&app, msg);
    }
    let _ = app.emit("data:refreshed", ());
    get_profile_data(state)
}

#[tauri::command]
pub async fn save_profile(
    app: AppHandle,
    state: State<'_, SharedState>,
    display_name: String,
    bio: String,
    email: String,
) -> Result<ProfileDataDto, String> {
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    let updated = cli
        .update_me_profile(
            Some(display_name.trim()),
            Some(bio.trim()),
            Some(email.trim()),
        )
        .await
        .map_err(|e| e.to_string())?;
    {
        let mut st = state.lock().unwrap();
        st.profile = Some(updated);
    }
    emit_toast(&app, "Profil berhasil diperbarui.");
    get_profile_data(state)
}

#[tauri::command]
pub async fn change_password(
    app: AppHandle,
    state: State<'_, SharedState>,
    current_password: String,
    new_password: String,
) -> Result<(), String> {
    if new_password.len() < 8 {
        return Err("Kata sandi baru minimal 8 karakter.".to_string());
    }
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    cli.change_password(&current_password, &new_password)
        .await
        .map_err(|e| e.to_string())?;
    emit_toast(&app, "Kata sandi berhasil diperbarui.");
    Ok(())
}

#[tauri::command]
pub async fn upload_avatar(
    app: AppHandle,
    state: State<'_, SharedState>,
    path: String,
) -> Result<ProfileDataDto, String> {
    let expanded = expand_tilde(path.trim());
    let bytes = std::fs::read(&expanded).map_err(|e| format!("Gagal membaca file avatar: {e}"))?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("Ukuran avatar maksimal 2 MB.".to_string());
    }
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    let updated = cli
        .upload_avatar_bytes(&bytes)
        .await
        .map_err(|e| e.to_string())?;
    {
        let mut st = state.lock().unwrap();
        let dkey = avatar_disk_key(&st.account_id);
        let new_key = format!(
            "{}-{}",
            dkey,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        let _ = st.store.read_or_write_cover(&dkey, Some(&bytes));
        let aid = st.account_id.clone();
        st.profile = Some(updated);
        st.avatar_bytes = Some(bytes.clone());
        st.avatar_cache_key = new_key.clone();
        if !aid.is_empty() {
            st.account_avatars.insert(aid.clone(), bytes);
            st.account_avatar_keys.insert(aid, new_key);
        }
    }
    let _ = app.emit("data:refreshed", ());
    emit_toast(&app, "Foto profil berhasil diperbarui.");
    get_profile_data(state)
}

#[tauri::command]
pub async fn delete_avatar(
    app: AppHandle,
    state: State<'_, SharedState>,
) -> Result<ProfileDataDto, String> {
    let cli = { state.lock().unwrap().client.clone() }
        .ok_or_else(|| "Belum login.".to_string())?;
    let updated = cli.delete_avatar().await.map_err(|e| e.to_string())?;
    {
        let mut st = state.lock().unwrap();
        let aid = st.account_id.clone();
        st.profile = Some(updated);
        st.avatar_bytes = None;
        st.avatar_cache_key.clear();
        if !aid.is_empty() {
            st.account_avatars.remove(&aid);
            st.account_avatar_keys.remove(&aid);
        }
    }
    let _ = app.emit("data:refreshed", ());
    emit_toast(&app, "Foto profil dihapus.");
    get_profile_data(state)
}

#[tauri::command]
pub fn open_web_player(app: AppHandle, state: State<'_, SharedState>) -> Result<(), String> {
    let url = { state.lock().unwrap().server_url.clone() };
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_playback_state(state: State<'_, SharedState>) -> Result<PlaybackStateDto, String> {
    let st = state.lock().unwrap();
    Ok(st.build_playback_state_dto())
}

fn expand_tilde(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return format!("{home}/{rest}");
        }
    }
    raw.to_string()
}
