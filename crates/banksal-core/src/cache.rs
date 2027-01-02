use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use directories::{ProjectDirs, UserDirs};
use rusqlite::{Connection, OptionalExtension, params};

use crate::models::{
    AppSettings, CachedTrackEntry, LyricLine, OutputDeviceProfile, PlaybackSessionSnapshot,
    PlayerTrack, SavedAccount, TrackMetaOverride, TrackProgress,
};

/// Penyimpanan lokal SQLite + folder cache audio/cover offline (`banksal-core`).
pub struct LocalStore {
    conn: Mutex<Connection>,
    cache_audio_dir: PathBuf,
    cache_cover_dir: PathBuf,
}

impl LocalStore {
    /// Membuka SQLite di direktori data OS standar dan menyimpan audio offline langsung di `~/Music/banksal/`.
    pub fn open_default() -> Result<Self> {
        let base = ProjectDirs::from("id", "banksal", "banksal-player")
            .map(|d| d.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".banksal-player"));
        let music_dir = UserDirs::new()
            .and_then(|u| u.audio_dir().map(|p| p.join("banksal")))
            .unwrap_or_else(|| base.join("Music").join("banksal"));
        Self::open_in_with_audio_dir(&base, &music_dir)
    }

    /// Membuka store pada direktori tertentu (berguna untuk pengujian unit dan mode portabel).
    pub fn open_in(base_dir: &Path) -> Result<Self> {
        let audio_dir = base_dir.join("Music").join("banksal");
        Self::open_in_with_audio_dir(base_dir, &audio_dir)
    }

    /// Membuka store dengan direktori musik offline khusus (mis. `/storage/emulated/0/Music/banksal` atau `~/Music/banksal`).
    pub fn open_in_with_audio_dir(base_dir: &Path, preferred_audio_dir: &Path) -> Result<Self> {
        let fallback_audio_dir = base_dir.join("Music").join("banksal");
        let audio_dir = if fs::create_dir_all(preferred_audio_dir).is_ok() {
            preferred_audio_dir.to_path_buf()
        } else {
            fs::create_dir_all(&fallback_audio_dir)
                .context("gagal membuat folder musik offline")?;
            fallback_audio_dir
        };
        let cover_dir = base_dir.join("cache").join("covers");
        fs::create_dir_all(&cover_dir).context("gagal membuat folder cache sampul")?;

        let db_path = base_dir.join("player.db");
        let conn = Connection::open(&db_path).context("gagal membuka player.db")?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS seen_announcements (
                 account_id TEXT NOT NULL,
                 announcement_id TEXT NOT NULL,
                 updated_at INTEGER NOT NULL,
                 notified_at INTEGER NOT NULL,
                 PRIMARY KEY (account_id, announcement_id)
             );
             CREATE TABLE IF NOT EXISTS accounts (
                 id TEXT PRIMARY KEY,
                 server_url TEXT NOT NULL,
                 username TEXT NOT NULL,
                 server_user_id INTEGER NOT NULL DEFAULT 0,
                 tier TEXT NOT NULL DEFAULT 'free',
                 token TEXT NOT NULL,
                 token_hint TEXT NOT NULL,
                 active INTEGER NOT NULL DEFAULT 0,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS cached_tracks (
                 account_id TEXT NOT NULL DEFAULT '',
                 track_id TEXT NOT NULL,
                 track_json TEXT NOT NULL,
                 local_path TEXT NOT NULL,
                 size_bytes INTEGER NOT NULL,
                 cached_at INTEGER NOT NULL,
                 PRIMARY KEY (account_id, track_id)
             );
             CREATE TABLE IF NOT EXISTS cached_lyrics (
                 track_key TEXT PRIMARY KEY,
                 source TEXT NOT NULL,
                 lines_json TEXT NOT NULL,
                 plain_text TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS lyric_offsets (
                 track_id TEXT PRIMARY KEY,
                 offset_ms INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS output_profiles (
                 profile_key TEXT PRIMARY KEY,
                 profile_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS track_meta_overrides (
                 track_id TEXT PRIMARY KEY,
                 title TEXT NOT NULL,
                 artist TEXT NOT NULL,
                 album TEXT NOT NULL,
                 album_artist TEXT,
                 track_no INTEGER NOT NULL DEFAULT 0,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS playback_session (
                 account_id TEXT PRIMARY KEY,
                 queue_json TEXT NOT NULL,
                 current_index INTEGER NOT NULL DEFAULT 0,
                 position_ms INTEGER NOT NULL DEFAULT 0,
                 shuffle_on INTEGER NOT NULL DEFAULT 0,
                 repeat_on INTEGER NOT NULL DEFAULT 0,
                 repeat_mode TEXT NOT NULL DEFAULT '',
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS track_progress (
                 account_id TEXT NOT NULL,
                 track_key TEXT NOT NULL,
                 position_ms INTEGER NOT NULL DEFAULT 0,
                 duration_ms INTEGER NOT NULL DEFAULT 0,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (account_id, track_key)
             );",
        )?;
        // Migrasi aman untuk basis data lama yang belum memiliki kolom `repeat_mode`.
        let _ = conn.execute(
            "ALTER TABLE playback_session ADD COLUMN repeat_mode TEXT NOT NULL DEFAULT ''",
            [],
        );
        // Migrasi aman untuk basis data lama yang belum memiliki `accounts.server_user_id`.
        let _ = conn.execute(
            "ALTER TABLE accounts ADD COLUMN server_user_id INTEGER NOT NULL DEFAULT 0",
            [],
        );
        // Safe migration for databases created before `track_meta_overrides.album_artist`.
        let _ = conn.execute(
            "ALTER TABLE track_meta_overrides ADD COLUMN album_artist TEXT",
            [],
        );
        // Migrasi aman `cached_tracks` lama (PK `track_id`) -> PK `(account_id, track_id)`.
        migrate_cached_tracks_schema(&conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            cache_audio_dir: audio_dir,
            cache_cover_dir: cover_dir,
        })
    }

    pub fn cache_dir_display(&self) -> String {
        self.cache_audio_dir.display().to_string()
    }

    pub fn load_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().expect("lock store");
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO settings(key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn get_setting_value(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("lock store");
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn set_setting_value(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn delete_setting_value(&self, key: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn has_notified_announcement(
        &self,
        account_id: &str,
        announcement_id: i64,
        updated_at: i64,
    ) -> Result<bool> {
        let conn = self.conn.lock().expect("lock store");
        let saved: Option<i64> = conn
            .query_row(
                "SELECT updated_at FROM seen_announcements WHERE account_id = ?1 AND announcement_id = ?2",
                params![account_id, announcement_id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(saved.is_some_and(|ts| ts >= updated_at))
    }

    pub fn mark_announcement_notified(
        &self,
        account_id: &str,
        announcement_id: i64,
        updated_at: i64,
    ) -> Result<()> {
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO seen_announcements(account_id, announcement_id, updated_at, notified_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(account_id, announcement_id)
             DO UPDATE SET updated_at = excluded.updated_at, notified_at = excluded.notified_at",
            params![account_id, announcement_id.to_string(), updated_at, now],
        )?;
        Ok(())
    }

    pub fn clear_announcement_state_for_account(&self, account_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM seen_announcements WHERE account_id = ?1",
            params![account_id],
        )?;
        Ok(())
    }

    pub fn upsert_account(&self, mut acct: SavedAccount, set_active: bool) -> Result<()> {
        let srv = acct.server_url.trim_end_matches('/').to_string();
        acct.server_url = srv.clone();
        acct.tier = crate::models::normalize_tier(&acct.tier);
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");

        // Rekonsiliasi berdasarkan server_user_id stabil bila tersedia agar login ulang
        // setelah rename username memakai kembali ID lokal yang sama & tidak kehilangan
        // unduhan offline, progres putar, maupun cache avatar.
        if acct.server_user_id > 0 {
            let matched_id: Option<String> = conn
                .query_row(
                    "SELECT id FROM accounts WHERE server_url = ?1 AND server_user_id = ?2 LIMIT 1",
                    params![&srv, acct.server_user_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(existing_id) = matched_id {
                acct.id = existing_id;
            }
        }
        if acct.id.is_empty() {
            acct.id = if acct.server_user_id > 0 {
                format!("u{}@{}", acct.server_user_id, srv)
            } else {
                format!("{}@{}", acct.username, srv)
            };
        }
        if set_active {
            conn.execute("UPDATE accounts SET active = 0", [])?;
        }
        conn.execute(
            "INSERT INTO accounts(id, server_url, username, server_user_id, tier, token, token_hint, active, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               username = excluded.username,
               server_user_id = CASE WHEN excluded.server_user_id > 0 THEN excluded.server_user_id ELSE accounts.server_user_id END,
               tier = excluded.tier,
               token = excluded.token,
               token_hint = excluded.token_hint,
               active = CASE WHEN ?8 = 1 THEN 1 ELSE accounts.active END,
               updated_at = excluded.updated_at",
            params![
                acct.id,
                srv,
                acct.username,
                acct.server_user_id,
                acct.tier,
                acct.token,
                acct.token_hint,
                if set_active { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    /// Menyimpan `SavedAccount` hasil login dan mengembalikan versi yang sudah
    /// direkonsiliasi (termasuk `id` lokal eksisting jika `server_user_id` cocok).
    pub fn reconcile_login_account(
        &self,
        mut acct: SavedAccount,
        set_active: bool,
    ) -> Result<SavedAccount> {
        let srv = acct.server_url.trim_end_matches('/').to_string();
        acct.server_url = srv.clone();
        acct.tier = crate::models::normalize_tier(&acct.tier);
        let resolved_id = {
            let conn = self.conn.lock().expect("lock store");
            let mut id_opt: Option<String> = None;
            if acct.server_user_id > 0 {
                id_opt = conn
                    .query_row(
                        "SELECT id FROM accounts WHERE server_url = ?1 AND server_user_id = ?2 LIMIT 1",
                        params![&srv, acct.server_user_id],
                        |r| r.get(0),
                    )
                    .optional()?;
            }
            if id_opt.is_none() && !acct.id.is_empty() {
                let exists: Option<String> = conn
                    .query_row(
                        "SELECT id FROM accounts WHERE id = ?1 LIMIT 1",
                        params![&acct.id],
                        |r| r.get(0),
                    )
                    .optional()?;
                id_opt = exists;
            }
            id_opt
        };
        if let Some(existing_id) = resolved_id {
            acct.id = existing_id;
        } else if acct.id.is_empty() {
            acct.id = if acct.server_user_id > 0 {
                format!("u{}@{}", acct.server_user_id, srv)
            } else {
                format!("{}@{}", acct.username, srv)
            };
        }
        acct.active = set_active;
        self.upsert_account(acct.clone(), set_active)?;
        Ok(acct)
    }

    /// Memperbarui metadata stabil (`server_user_id`, `username`, `tier`) akun tersimpan
    /// tanpa mengganti `id` lokal maupun menghapus token/cache offline.
    pub fn backfill_account_identity(
        &self,
        id: &str,
        server_user_id: i64,
        username: &str,
        tier: &str,
    ) -> Result<()> {
        if id.trim().is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE accounts
             SET server_user_id = CASE WHEN ?1 > 0 THEN ?1 ELSE server_user_id END,
                 username = CASE WHEN ?2 != '' THEN ?2 ELSE username END,
                 tier = CASE WHEN ?3 != '' THEN ?3 ELSE tier END,
                 updated_at = ?4
             WHERE id = ?5",
            params![
                server_user_id,
                username.trim(),
                crate::models::normalize_tier(tier),
                now_epoch(),
                id
            ],
        )?;
        Ok(())
    }

    /// Menghapus token tersimpan akun (dipakai saat reset kata sandi dari Profile)
    /// tanpa menghapus baris akun, unduhan offline, progres putar, maupun avatar.
    pub fn clear_account_token(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE accounts SET token = '', token_hint = '', active = 0, updated_at = ?1 WHERE id = ?2",
            params![now_epoch(), id],
        )?;
        Ok(())
    }

    pub fn update_account_token(&self, id: &str, token: &str) -> Result<()> {
        let hint: String = token.chars().take(10).collect::<String>() + "…";
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE accounts SET token = ?1, token_hint = ?2, updated_at = ?3 WHERE id = ?4",
            params![token, hint, now_epoch(), id],
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<SavedAccount>> {
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT id, server_url, username, server_user_id, tier, token, token_hint, active
             FROM accounts ORDER BY active DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SavedAccount {
                id: r.get(0)?,
                server_url: r.get(1)?,
                username: r.get(2)?,
                server_user_id: r.get(3)?,
                tier: crate::models::normalize_tier(&r.get::<_, String>(4)?),
                token: r.get(5)?,
                token_hint: r.get(6)?,
                active: r.get::<_, i64>(7)? != 0,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn active_account(&self) -> Result<Option<SavedAccount>> {
        Ok(self.list_accounts()?.into_iter().find(|a| a.active))
    }

    pub fn switch_active_account(&self, id: &str) -> Result<Option<SavedAccount>> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute("UPDATE accounts SET active = 0", [])?;
        conn.execute(
            "UPDATE accounts SET active = 1, updated_at = ?1 WHERE id = ?2",
            params![now_epoch(), id],
        )?;
        drop(conn);
        self.active_account()
    }

    /// Memperbarui username akun tersimpan tanpa mengubah `id` lokal sehingga
    /// unduhan offline, progres putar, dan cache avatar tetap utuh.
    pub fn update_account_username(&self, id: &str, new_username: &str) -> Result<()> {
        let trimmed = new_username.trim();
        if id.trim().is_empty() || trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE accounts SET username = ?1, updated_at = ?2 WHERE id = ?3",
            params![trimmed, now_epoch(), id],
        )?;
        Ok(())
    }

    pub fn remove_account(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Menyimpan file audio FLAC/ALAC ke folder `Music/banksal/` secara atomik dan mencatatnya di SQLite.
    pub fn store_cached_audio(&self, track: &PlayerTrack, bytes: &[u8]) -> Result<CachedTrackEntry> {
        self.store_cached_audio_for("", track, bytes)
    }

    /// Varian per-akun untuk menyimpan audio offline tanpa mencampur unduhan antar akun.
    pub fn store_cached_audio_for(
        &self,
        account_id: &str,
        track: &PlayerTrack,
        bytes: &[u8],
    ) -> Result<CachedTrackEntry> {
        let acct = account_id.trim();
        let ext = safe_audio_ext(&track.codec);
        let base_stem = build_friendly_audio_stem(track);
        let file_stem = if acct.is_empty() {
            base_stem
        } else {
            format!("{base_stem}-{}", account_cache_tag(acct))
        };
        let _ = fs::create_dir_all(&self.cache_audio_dir);
        let target = self.cache_audio_dir.join(format!("{file_stem}.{ext}"));
        let tmp = self.cache_audio_dir.join(format!(".{file_stem}.{ext}.part"));
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &target)?;

        let entry = CachedTrackEntry {
            track: track.clone(),
            local_path: target.display().to_string(),
            size_bytes: bytes.len() as i64,
            cached_at: now_epoch(),
        };
        let track_json = serde_json::to_string(track)?;
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO cached_tracks(account_id, track_id, track_json, local_path, size_bytes, cached_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(account_id, track_id) DO UPDATE SET
               track_json = excluded.track_json,
               local_path = excluded.local_path,
               size_bytes = excluded.size_bytes,
               cached_at = excluded.cached_at",
            params![
                acct,
                track.id,
                track_json,
                entry.local_path,
                entry.size_bytes,
                entry.cached_at
            ],
        )?;
        Ok(entry)
    }

    /// Menetapkan baris unduhan legacy (`account_id = ''`) ke satu-satunya akun yang ada.
    /// Pada instalasi multi-akun, baris legacy dibiarkan tidak diklaim agar tidak bocor ke akun lain.
    pub fn claim_legacy_cached_tracks(&self, account_id: &str) -> Result<usize> {
        let acct = account_id.trim();
        if acct.is_empty() {
            return Ok(0);
        }
        let conn = self.conn.lock().expect("lock store");
        let acct_count: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        if acct_count > 1 {
            return Ok(0);
        }
        let changed = conn.execute(
            "UPDATE OR IGNORE cached_tracks SET account_id = ?1 WHERE account_id = ''",
            params![acct],
        )?;
        // Bersihkan sisa baris legacy yang bentrok dengan entri akun aktif.
        conn.execute(
            "DELETE FROM cached_tracks
             WHERE account_id = '' AND EXISTS (
                 SELECT 1 FROM cached_tracks c2
                 WHERE c2.account_id = ?1 AND c2.track_id = cached_tracks.track_id
             )",
            params![acct],
        )?;
        Ok(changed)
    }

    /// Memperbarui path lokal berkas offline (mis. setelah Android MediaStore memindahkannya ke `Music/banksal/`).
    pub fn update_cached_track_path(&self, track_id: &str, new_path: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE cached_tracks SET local_path = ?1 WHERE track_id = ?2",
            params![new_path, track_id],
        )?;
        Ok(())
    }

    /// Varian per-akun untuk memperbarui path lokal berkas offline.
    pub fn update_cached_track_path_for(
        &self,
        account_id: &str,
        track_id: &str,
        new_path: &str,
    ) -> Result<()> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "UPDATE cached_tracks SET local_path = ?1 WHERE account_id = ?2 AND track_id = ?3",
            params![new_path, acct, track_id],
        )?;
        Ok(())
    }

    pub fn get_cached_track_path(&self, track_id: &str) -> Result<Option<PathBuf>> {
        let conn = self.conn.lock().expect("lock store");
        let path: Option<String> = conn
            .query_row(
                "SELECT local_path FROM cached_tracks
                 WHERE track_id = ?1
                 ORDER BY (account_id = '') DESC, cached_at DESC
                 LIMIT 1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(p) = path {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Ok(Some(pb));
            }
        }
        Ok(None)
    }

    pub fn get_cached_track_path_for(
        &self,
        account_id: &str,
        track_id: &str,
    ) -> Result<Option<PathBuf>> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        let path: Option<String> = conn
            .query_row(
                "SELECT local_path FROM cached_tracks WHERE account_id = ?1 AND track_id = ?2",
                params![acct, track_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(p) = path {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Ok(Some(pb));
            }
        }
        Ok(None)
    }

    pub fn list_cached_tracks(&self) -> Result<Vec<CachedTrackEntry>> {
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT track_json, local_path, size_bytes, cached_at
             FROM cached_tracks ORDER BY cached_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let tj: String = r.get(0)?;
            let track: PlayerTrack = serde_json::from_str(&tj).unwrap_or_default();
            Ok(CachedTrackEntry {
                track,
                local_path: r.get(1)?,
                size_bytes: r.get(2)?,
                cached_at: r.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn list_cached_tracks_for(&self, account_id: &str) -> Result<Vec<CachedTrackEntry>> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT track_json, local_path, size_bytes, cached_at
             FROM cached_tracks WHERE account_id = ?1 ORDER BY cached_at DESC",
        )?;
        let rows = stmt.query_map(params![acct], |r| {
            let tj: String = r.get(0)?;
            let track: PlayerTrack = serde_json::from_str(&tj).unwrap_or_default();
            Ok(CachedTrackEntry {
                track,
                local_path: r.get(1)?,
                size_bytes: r.get(2)?,
                cached_at: r.get(3)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn remove_cached_track(&self, track_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        let paths: Vec<String> = {
            let mut stmt =
                conn.prepare("SELECT local_path FROM cached_tracks WHERE track_id = ?1")?;
            let rows: Vec<String> = stmt
                .query_map(params![track_id], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        conn.execute("DELETE FROM cached_tracks WHERE track_id = ?1", params![track_id])?;
        remove_unreferenced_cache_files(&conn, paths);
        Ok(())
    }

    pub fn remove_cached_track_for(&self, account_id: &str, track_id: &str) -> Result<()> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        let path: Option<String> = conn
            .query_row(
                "SELECT local_path FROM cached_tracks WHERE account_id = ?1 AND track_id = ?2",
                params![acct, track_id],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute(
            "DELETE FROM cached_tracks WHERE account_id = ?1 AND track_id = ?2",
            params![acct, track_id],
        )?;
        if let Some(p) = path {
            remove_unreferenced_cache_files(&conn, vec![p]);
        }
        Ok(())
    }

    pub fn get_lyric_offset_ms(&self, track_id: &str) -> Result<i64> {
        let conn = self.conn.lock().expect("lock store");
        let val: Option<i64> = conn
            .query_row(
                "SELECT offset_ms FROM lyric_offsets WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val.unwrap_or(0))
    }

    pub fn set_lyric_offset_ms(&self, track_id: &str, offset_ms: i64) -> Result<i64> {
        let clamped = offset_ms.clamp(-10_000, 10_000);
        let conn = self.conn.lock().expect("lock store");
        if clamped == 0 {
            conn.execute("DELETE FROM lyric_offsets WHERE track_id = ?1", params![track_id])?;
        } else {
            conn.execute(
                "INSERT INTO lyric_offsets(track_id, offset_ms, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(track_id) DO UPDATE SET offset_ms = excluded.offset_ms, updated_at = excluded.updated_at",
                params![track_id, clamped, now_epoch()],
            )?;
        }
        Ok(clamped)
    }

    pub fn list_output_profiles(&self) -> Result<Vec<OutputDeviceProfile>> {
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT profile_json FROM output_profiles ORDER BY updated_at DESC, profile_key ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let raw: String = r.get(0)?;
            Ok(raw)
        })?;
        let mut out = Vec::new();
        for raw in rows.flatten() {
            if let Ok(p) = serde_json::from_str::<OutputDeviceProfile>(&raw) {
                if !p.profile_key.is_empty() {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    pub fn get_output_profile(&self, profile_key: &str) -> Result<Option<OutputDeviceProfile>> {
        let conn = self.conn.lock().expect("lock store");
        let raw: Option<String> = conn
            .query_row(
                "SELECT profile_json FROM output_profiles WHERE profile_key = ?1",
                params![profile_key],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).ok()),
            None => Ok(None),
        }
    }

    pub fn upsert_output_profile(&self, mut profile: OutputDeviceProfile) -> Result<OutputDeviceProfile> {
        profile.profile_key = profile.profile_key.trim().to_string();
        profile.safe_volume = profile.safe_volume.clamp(0.0, 1.0);
        profile.updated_at = now_epoch();
        let json = serde_json::to_string(&profile)?;
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO output_profiles(profile_key, profile_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(profile_key) DO UPDATE SET
               profile_json = excluded.profile_json,
               updated_at = excluded.updated_at",
            params![profile.profile_key, json, profile.updated_at],
        )?;
        Ok(profile)
    }

    pub fn delete_output_profile(&self, profile_key: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM output_profiles WHERE profile_key = ?1",
            params![profile_key],
        )?;
        Ok(())
    }

    pub fn clear_audio_cache(&self) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        let paths: Vec<String> = {
            let mut stmt = conn.prepare("SELECT local_path FROM cached_tracks")?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        conn.execute("DELETE FROM cached_tracks", [])?;
        drop(conn);
        for p in paths {
            let _ = fs::remove_file(p);
        }
        Ok(())
    }

    pub fn clear_audio_cache_for(&self, account_id: &str) -> Result<()> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        let paths: Vec<String> = {
            let mut stmt =
                conn.prepare("SELECT local_path FROM cached_tracks WHERE account_id = ?1")?;
            let rows: Vec<String> = stmt
                .query_map(params![acct], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        conn.execute(
            "DELETE FROM cached_tracks WHERE account_id = ?1",
            params![acct],
        )?;
        remove_unreferenced_cache_files(&conn, paths);
        Ok(())
    }

    /// Menghapus baris unduhan legacy yang belum diklaim (`account_id = ''`) beserta berkasnya
    /// yang tidak lagi dirujuk akun mana pun, agar ruang penyimpanan di perangkat multi-akun tetap bisa dibersihkan.
    pub fn clear_unclaimed_legacy_cached_tracks(&self) -> Result<usize> {
        let conn = self.conn.lock().expect("lock store");
        let paths: Vec<String> = {
            let mut stmt =
                conn.prepare("SELECT local_path FROM cached_tracks WHERE account_id = ''")?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            rows
        };
        let deleted = conn.execute("DELETE FROM cached_tracks WHERE account_id = ''", [])?;
        remove_unreferenced_cache_files(&conn, paths);
        Ok(deleted)
    }

    pub fn cache_total_bytes(&self) -> Result<(usize, i64)> {
        let conn = self.conn.lock().expect("lock store");
        let (cnt, sum): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) FROM cached_tracks",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((cnt.max(0) as usize, sum))
    }

    pub fn cache_total_bytes_for(&self, account_id: &str) -> Result<(usize, i64)> {
        let acct = account_id.trim();
        let conn = self.conn.lock().expect("lock store");
        let (cnt, sum): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) FROM cached_tracks WHERE account_id = ?1",
            params![acct],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((cnt.max(0) as usize, sum))
    }

    // ── Persistensi sesi pemutaran & resume posisi (Fase 13) ─────────────────

    /// Menyimpan snapshot antrean/posisi terkini untuk akun aktif (satu baris per akun).
    pub fn save_playback_session(&self, account_id: &str, session: &PlaybackSessionSnapshot) -> Result<()> {
        let now = now_epoch();
        let queue_json = serde_json::to_string(&session.queue)?;
        let idx = if session.queue.is_empty() {
            0
        } else {
            session.current_index.min(session.queue.len() - 1)
        };
        let conn = self.conn.lock().expect("lock store");
        if session.queue.is_empty() {
            conn.execute("DELETE FROM playback_session WHERE account_id = ?1", params![account_id])?;
            return Ok(());
        }
        let normalized_repeat_mode = match session.repeat_mode.trim().to_ascii_lowercase().as_str() {
            "one" | "single" | "track" => "one",
            "all" | "queue" => "all",
            "off" => "off",
            _ => {
                if session.repeat_on {
                    "all"
                } else {
                    "off"
                }
            }
        };
        conn.execute(
            "INSERT INTO playback_session(account_id, queue_json, current_index, position_ms, shuffle_on, repeat_on, repeat_mode, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(account_id) DO UPDATE SET
               queue_json = excluded.queue_json,
               current_index = excluded.current_index,
               position_ms = excluded.position_ms,
               shuffle_on = excluded.shuffle_on,
               repeat_on = excluded.repeat_on,
               repeat_mode = excluded.repeat_mode,
               updated_at = excluded.updated_at",
            params![
                account_id,
                queue_json,
                idx as i64,
                session.position_ms.min(i64::MAX as u64) as i64,
                if session.shuffle_on { 1 } else { 0 },
                if normalized_repeat_mode != "off" { 1 } else { 0 },
                normalized_repeat_mode,
                now,
            ],
        )?;
        Ok(())
    }

    /// Memuat snapshot sesi pemutaran milik akun (None bila belum ada / kosong).
    pub fn load_playback_session(&self, account_id: &str) -> Result<Option<PlaybackSessionSnapshot>> {
        let conn = self.conn.lock().expect("lock store");
        let row: Option<(String, i64, i64, i64, i64, String, i64)> = conn
            .query_row(
                "SELECT queue_json, current_index, position_ms, shuffle_on, repeat_on, repeat_mode, updated_at
                 FROM playback_session WHERE account_id = ?1",
                params![account_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                        r.get(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((queue_json, idx, pos, shuffle, repeat, raw_mode, updated_at)) = row else {
            return Ok(None);
        };
        let queue: Vec<PlayerTrack> = serde_json::from_str(&queue_json).unwrap_or_default();
        if queue.is_empty() {
            return Ok(None);
        }
        let current_index = (idx.max(0) as usize).min(queue.len() - 1);
        let repeat_mode = match raw_mode.trim().to_ascii_lowercase().as_str() {
            "one" | "single" | "track" => "one".to_string(),
            "all" | "queue" => "all".to_string(),
            "off" => "off".to_string(),
            _ => {
                if repeat != 0 {
                    "all".to_string()
                } else {
                    "off".to_string()
                }
            }
        };
        Ok(Some(PlaybackSessionSnapshot {
            queue,
            current_index,
            position_ms: pos.max(0) as u64,
            shuffle_on: shuffle != 0,
            repeat_on: repeat_mode != "off",
            repeat_mode,
            updated_at,
        }))
    }

    /// Menghapus sesi pemutaran tersimpan untuk satu akun.
    pub fn clear_playback_session(&self, account_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM playback_session WHERE account_id = ?1",
            params![account_id],
        )?;
        Ok(())
    }

    /// Menghapus seluruh state pemutaran (sesi + progres track) milik satu akun.
    pub fn clear_all_playback_state(&self, account_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM playback_session WHERE account_id = ?1",
            params![account_id],
        )?;
        conn.execute(
            "DELETE FROM track_progress WHERE account_id = ?1",
            params![account_id],
        )?;
        Ok(())
    }

    /// Menyimpan posisi terakhir sebuah track untuk resume per lagu.
    pub fn set_track_progress(
        &self,
        account_id: &str,
        track_key: &str,
        position_ms: u64,
        duration_ms: i64,
    ) -> Result<()> {
        if track_key.trim().is_empty() {
            return Ok(());
        }
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO track_progress(account_id, track_key, position_ms, duration_ms, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, track_key) DO UPDATE SET
               position_ms = excluded.position_ms,
               duration_ms = excluded.duration_ms,
               updated_at = excluded.updated_at",
            params![
                account_id,
                track_key,
                position_ms.min(i64::MAX as u64) as i64,
                duration_ms.max(0),
                now,
            ],
        )?;
        Ok(())
    }

    /// Mengambil posisi terakhir sebuah track milik akun (None bila tidak ada).
    pub fn get_track_progress(&self, account_id: &str, track_key: &str) -> Result<Option<TrackProgress>> {
        let conn = self.conn.lock().expect("lock store");
        let row: Option<(i64, i64, i64)> = conn
            .query_row(
                "SELECT position_ms, duration_ms, updated_at FROM track_progress
                 WHERE account_id = ?1 AND track_key = ?2",
                params![account_id, track_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(row.map(|(pos, dur, updated_at)| TrackProgress {
            track_key: track_key.to_string(),
            position_ms: pos.max(0) as u64,
            duration_ms: dur.max(0),
            updated_at,
        }))
    }

    /// Menghapus progres satu track (mis. setelah lagu selesai diputar).
    pub fn clear_track_progress(&self, account_id: &str, track_key: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM track_progress WHERE account_id = ?1 AND track_key = ?2",
            params![account_id, track_key],
        )?;
        Ok(())
    }

    /// Membatasi jumlah baris progres per akun (menyisakan `max_rows` terbaru).
    pub fn prune_track_progress(&self, account_id: &str, max_rows: usize) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM track_progress
             WHERE account_id = ?1
               AND track_key NOT IN (
                 SELECT track_key FROM track_progress
                 WHERE account_id = ?1
                 ORDER BY updated_at DESC, track_key ASC
                 LIMIT ?2
               )",
            params![account_id, max_rows.max(1) as i64],
        )?;
        Ok(())
    }

    pub fn read_or_write_cover(&self, cover_hash: &str, bytes: Option<&[u8]>) -> Result<Option<PathBuf>> {
        let safe_hash: String = cover_hash
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if safe_hash.is_empty() {
            return Ok(None);
        }
        let target = self.cache_cover_dir.join(safe_hash);
        if let Some(data) = bytes {
            fs::write(&target, data)?;
            return Ok(Some(target));
        }
        if target.is_file() {
            Ok(Some(target))
        } else {
            Ok(None)
        }
    }

    /// Menyimpan foto profil akun ke file ber-hash konten unik (`av_<acct>_<hash>.png`)
    /// sekaligus membersihkan file avatar lama milik akun tersebut agar cache tekstur UI
    /// langsung memuat foto terbaru tanpa perlu restart aplikasi.
    pub fn write_account_avatar(&self, account_id: &str, bytes: &[u8]) -> Result<PathBuf> {
        let _ = fs::create_dir_all(&self.cache_cover_dir);
        let prefix = account_avatar_prefix(account_id);
        let content_hash = fnv1a64_hex(bytes);
        let file_name = format!("{prefix}{content_hash}.png");
        let target = self.cache_cover_dir.join(&file_name);

        if !target.is_file() {
            let tmp = self.cache_cover_dir.join(format!(".{file_name}.part"));
            fs::write(&tmp, bytes)?;
            if let Err(err) = fs::rename(&tmp, &target) {
                let _ = fs::remove_file(&tmp);
                return Err(err.into());
            }
        }

        // Hapus berkas avatar versi lama milik akun yang sama (termasuk nama legacy & sisa .part).
        let dot_prefix = format!(".{prefix}");
        let legacy_name = legacy_avatar_filename(account_id);
        if let Ok(entries) = fs::read_dir(&self.cache_cover_dir) {
            for ent in entries.flatten() {
                let name = ent.file_name();
                let name_str = name.to_string_lossy();
                if (name_str.starts_with(&prefix) && name_str != file_name)
                    || (name_str.starts_with(&dot_prefix) && name_str.ends_with(".part"))
                    || (!legacy_name.is_empty() && name_str == legacy_name)
                {
                    let _ = fs::remove_file(ent.path());
                }
            }
        }
        Ok(target)
    }

    /// Membaca path avatar tersimpan terbaru milik akun (mendukung migrasi nama legacy).
    pub fn read_account_avatar(&self, account_id: &str) -> Option<PathBuf> {
        let prefix = account_avatar_prefix(account_id);
        let mut best: Option<(SystemTime, PathBuf)> = None;
        if let Ok(entries) = fs::read_dir(&self.cache_cover_dir) {
            for ent in entries.flatten() {
                let name = ent.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with(&prefix)
                    && (name_str.ends_with(".png") || name_str.ends_with(".jpg"))
                {
                    let path = ent.path();
                    if path.is_file() {
                        let mtime = ent
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(UNIX_EPOCH);
                        if best.as_ref().map(|(t, _)| mtime >= *t).unwrap_or(true) {
                            best = Some((mtime, path));
                        }
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return Some(p);
        }
        let legacy = legacy_avatar_filename(account_id);
        if !legacy.is_empty() {
            let p = self.cache_cover_dir.join(legacy);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    /// Menghapus seluruh berkas avatar tersimpan milik akun dari cache lokal.
    pub fn delete_account_avatar(&self, account_id: &str) -> Result<()> {
        let prefix = account_avatar_prefix(account_id);
        let dot_prefix = format!(".{prefix}");
        let legacy_name = legacy_avatar_filename(account_id);
        if let Ok(entries) = fs::read_dir(&self.cache_cover_dir) {
            for ent in entries.flatten() {
                let name = ent.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with(&prefix)
                    || (name_str.starts_with(&dot_prefix) && name_str.ends_with(".part"))
                    || (!legacy_name.is_empty() && name_str == legacy_name)
                {
                    let _ = fs::remove_file(ent.path());
                }
            }
        }
        Ok(())
    }

    pub fn get_cached_lyrics(&self, track_key: &str) -> Result<Option<(Vec<LyricLine>, String, String)>> {
        let conn = self.conn.lock().expect("lock store");
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT source, lines_json, plain_text FROM cached_lyrics WHERE track_key = ?1",
                params![track_key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match row {
            Some((source, lines_json, plain_text)) => {
                let lines: Vec<LyricLine> = serde_json::from_str(&lines_json).unwrap_or_default();
                Ok(Some((lines, plain_text, source)))
            }
            None => Ok(None),
        }
    }

    pub fn save_cached_lyrics(
        &self,
        track_key: &str,
        source: &str,
        lines: &[LyricLine],
        plain_text: &str,
    ) -> Result<()> {
        let lines_json = serde_json::to_string(lines)?;
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO cached_lyrics(track_key, source, lines_json, plain_text, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_key) DO UPDATE SET
               source = excluded.source,
               lines_json = excluded.lines_json,
               plain_text = excluded.plain_text,
               updated_at = excluded.updated_at",
            params![track_key, source, lines_json, plain_text, now],
        )?;
        Ok(())
    }

    pub fn save_track_meta_override(&self, ov: &TrackMetaOverride) -> Result<()> {
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "INSERT INTO track_meta_overrides(track_id, title, artist, album, album_artist, track_no, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(track_id) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               album = excluded.album,
               album_artist = excluded.album_artist,
               track_no = excluded.track_no,
               updated_at = excluded.updated_at",
            params![
                ov.track_id,
                ov.title,
                ov.artist,
                ov.album,
                ov.album_artist,
                ov.track_no,
                now
            ],
        )?;
        Ok(())
    }

    pub fn delete_track_meta_override(&self, track_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute(
            "DELETE FROM track_meta_overrides WHERE track_id = ?1",
            params![track_id],
        )?;
        Ok(())
    }

    pub fn list_track_meta_overrides(&self) -> Result<Vec<TrackMetaOverride>> {
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT track_id, title, artist, album, album_artist, track_no FROM track_meta_overrides",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TrackMetaOverride {
                track_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                album_artist: r.get(4)?,
                track_no: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn apply_track_meta_overrides(&self, tracks: &mut [PlayerTrack]) {
        let Ok(overrides) = self.list_track_meta_overrides() else {
            return;
        };
        if overrides.is_empty() {
            return;
        }
        let map: std::collections::HashMap<_, _> =
            overrides.into_iter().map(|o| (o.track_id.clone(), o)).collect();
        for t in tracks.iter_mut() {
            if let Some(ov) = map.get(&t.id) {
                let prev_artist = t.artist.trim().to_string();
                let next_artist = ov.artist.trim();
                let artist_changed = !next_artist.is_empty() && next_artist != prev_artist;
                if !ov.title.trim().is_empty() {
                    t.title = ov.title.clone();
                }
                if !next_artist.is_empty() {
                    t.artist = ov.artist.clone();
                }
                if !ov.album.trim().is_empty() {
                    t.album = ov.album.clone();
                }
                if let Some(ref aa) = ov.album_artist {
                    t.album_artist = aa.trim().to_string();
                } else if artist_changed
                    && (t.album_artist.trim().is_empty() || t.album_artist.trim() == prev_artist)
                {
                    // Mirror artist -> album_artist sync for non-compilation tracks on offline fallback.
                    t.album_artist = next_artist.to_string();
                }
                if ov.track_no > 0 {
                    t.track_no = ov.track_no;
                }
            }
        }
    }
}

fn sanitize_filename_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r' | '\t' => ' ',
            _ if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    cleaned
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(72)
        .collect()
}

fn build_friendly_audio_stem(track: &PlayerTrack) -> String {
    let artist = sanitize_filename_segment(&track.artist);
    let title = sanitize_filename_segment(&track.title);
    let short_id: String = track
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect();
    let base = match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} - {title}"),
        (true, false) => title,
        (false, true) => artist,
        (true, true) => "track".to_string(),
    };
    if short_id.is_empty() {
        base
    } else {
        format!("{base} [{short_id}]")
    }
}

fn safe_audio_ext(codec: &str) -> &'static str {
    match codec.to_ascii_lowercase().as_str() {
        "alac" | "m4a" | "aac" => "m4a",
        "mp3" => "mp3",
        "opus" => "opus",
        "wav" => "wav",
        _ => "flac",
    }
}

pub fn fnv1a64_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in data {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn account_avatar_prefix(account_id: &str) -> String {
    format!("av_{}_", fnv1a64_hex(account_id.as_bytes()))
}

fn legacy_avatar_filename(account_id: &str) -> String {
    let clean: String = account_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if clean.is_empty() {
        String::new()
    } else {
        format!("avatar{clean}")
    }
}

fn account_cache_tag(account_id: &str) -> String {
    // FNV-1a 64-bit deterministik agar berkas unduhan dua akun untuk track yang sama tidak saling menimpa.
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in account_id.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("a{hash:08x}")
}

fn migrate_cached_tracks_schema(conn: &Connection) -> Result<()> {
    let has_account_id: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(cached_tracks)")?;
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(Result::ok)
            .collect();
        cols.iter().any(|c| c == "account_id")
    };
    if has_account_id {
        return Ok(());
    }
    conn.execute_batch(
        "BEGIN;
         ALTER TABLE cached_tracks RENAME TO cached_tracks_legacy;
         CREATE TABLE cached_tracks (
             account_id TEXT NOT NULL DEFAULT '',
             track_id TEXT NOT NULL,
             track_json TEXT NOT NULL,
             local_path TEXT NOT NULL,
             size_bytes INTEGER NOT NULL,
             cached_at INTEGER NOT NULL,
             PRIMARY KEY (account_id, track_id)
         );
         INSERT OR IGNORE INTO cached_tracks(account_id, track_id, track_json, local_path, size_bytes, cached_at)
         SELECT '', track_id, track_json, local_path, size_bytes, cached_at FROM cached_tracks_legacy;
         DROP TABLE cached_tracks_legacy;
         COMMIT;",
    )?;
    Ok(())
}

fn remove_unreferenced_cache_files(conn: &Connection, paths: Vec<String>) {
    for p in paths {
        let refs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM cached_tracks WHERE local_path = ?1",
                params![p],
                |r| r.get(0),
            )
            .unwrap_or(1);
        if refs == 0 {
            let _ = fs::remove_file(p);
        }
    }
}

fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("banksal-cache-test-{nanos}"))
    }

    #[test]
    fn settings_accounts_and_audio_cache_roundtrip() {
        let dir = temp_dir();
        let store = LocalStore::open_in(&dir).unwrap();

        let mut cfg = store.load_settings().unwrap();
        assert_eq!(cfg.buffer_ms, 64);
        cfg.exclusive_bit_perfect = true;
        cfg.buffer_ms = 128;
        store.save_settings(&cfg).unwrap();
        assert!(store.load_settings().unwrap().exclusive_bit_perfect);

        store
            .upsert_account(
                SavedAccount {
                    id: String::new(),
                    server_url: "https://api.banksal.my.id".into(),
                    username: "owner".into(),
                    server_user_id: 0,
                    tier: "vvip".into(),
                    token: "bks_pat_abc".into(),
                    token_hint: "bks_pat_••••".into(),
                    active: true,
                },
                true,
            )
            .unwrap();
        let active = store.active_account().unwrap().unwrap();
        assert_eq!(active.username, "owner");
        assert_eq!(active.tier, "premium");

        let trk = PlayerTrack {
            id: "trk-1".into(),
            title: "Teh Hijau".into(),
            artist: "Tulus".into(),
            album: "Teh Hijau".into(),
            codec: "flac".into(),
            ..Default::default()
        };
        store.store_cached_audio(&trk, b"fLaC-fake-payload").unwrap();
        assert_eq!(store.cache_total_bytes().unwrap(), (1, 17));
        assert!(store.get_cached_track_path("trk-1").unwrap().is_some());

        assert_eq!(store.get_lyric_offset_ms("trk-1").unwrap(), 0);
        assert_eq!(store.set_lyric_offset_ms("trk-1", -400).unwrap(), -400);
        assert_eq!(store.get_lyric_offset_ms("trk-1").unwrap(), -400);
        assert_eq!(store.set_lyric_offset_ms("trk-1", 0).unwrap(), 0);
        assert_eq!(store.get_lyric_offset_ms("trk-1").unwrap(), 0);

        let mut ja11 = OutputDeviceProfile::default_for("usb:2fc6:f001", "JadeAudio JA11", "usb_dac");
        ja11.safe_volume = 0.35;
        let saved_prof = store.upsert_output_profile(ja11).unwrap();
        assert!(saved_prof.exclusive_bit_perfect);
        assert!((saved_prof.safe_volume - 0.35).abs() < 0.001);
        assert_eq!(store.list_output_profiles().unwrap().len(), 1);
        assert_eq!(
            store.get_output_profile("usb:2fc6:f001").unwrap().unwrap().display_name,
            "JadeAudio JA11"
        );
        store.delete_output_profile("usb:2fc6:f001").unwrap();
        assert!(store.list_output_profiles().unwrap().is_empty());

        store
            .save_track_meta_override(&TrackMetaOverride {
                track_id: "trk-1".into(),
                title: "Teh Hijau (Remaster)".into(),
                artist: "Tulus".into(),
                album: "Monokrom".into(),
                album_artist: Some("Various Artists".into()),
                track_no: 4,
            })
            .unwrap();
        let mut items = vec![trk.clone()];
        store.apply_track_meta_overrides(&mut items);
        assert_eq!(items[0].title, "Teh Hijau (Remaster)");
        assert_eq!(items[0].album, "Monokrom");
        assert_eq!(items[0].album_artist, "Various Artists");
        assert_eq!(items[0].track_no, 4);
        // Clearing album_artist locally stores empty string and clears the field on apply.
        store
            .save_track_meta_override(&TrackMetaOverride {
                track_id: "trk-1".into(),
                title: "Teh Hijau (Remaster)".into(),
                artist: "Tulus".into(),
                album: "Monokrom".into(),
                album_artist: Some(String::new()),
                track_no: 4,
            })
            .unwrap();
        store.apply_track_meta_overrides(&mut items);
        assert_eq!(items[0].album_artist, "");
        // None preserves custom compilation album_artist when artist changes.
        let mut untouched = vec![PlayerTrack {
            album_artist: "Keep Me".into(),
            ..trk.clone()
        }];
        store
            .save_track_meta_override(&TrackMetaOverride {
                track_id: "trk-1".into(),
                title: "Teh Hijau (Remaster)".into(),
                artist: "New Artist".into(),
                album: "Monokrom".into(),
                album_artist: None,
                track_no: 4,
            })
            .unwrap();
        store.apply_track_meta_overrides(&mut untouched);
        assert_eq!(untouched[0].album_artist, "Keep Me");
        // None syncs album_artist when it previously matched artist (solo track offline fallback).
        let mut solo_trk = vec![PlayerTrack {
            artist: "Old Solo".into(),
            album_artist: "Old Solo".into(),
            ..trk.clone()
        }];
        store.apply_track_meta_overrides(&mut solo_trk);
        assert_eq!(solo_trk[0].artist, "New Artist");
        assert_eq!(solo_trk[0].album_artist, "New Artist");
        store.delete_track_meta_override("trk-1").unwrap();
        assert!(store.list_track_meta_overrides().unwrap().is_empty());

        store.clear_audio_cache().unwrap();
        assert_eq!(store.cache_total_bytes().unwrap(), (0, 0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn playback_session_and_track_progress_roundtrip_and_account_isolation() {
        let dir = temp_dir();
        let store = LocalStore::open_in(&dir).unwrap();

        let mk = |id: &str| PlayerTrack {
            id: id.into(),
            title: format!("Track {id}"),
            artist: "Artis".into(),
            album: "Album".into(),
            codec: "flac".into(),
            duration_ms: 180_000,
            ..Default::default()
        };

        // Belum ada sesi
        assert!(store.load_playback_session("akun-a").unwrap().is_none());

        let session = PlaybackSessionSnapshot {
            queue: vec![mk("t1"), mk("t2"), mk("t3")],
            current_index: 1,
            position_ms: 42_500,
            shuffle_on: true,
            repeat_on: true,
            repeat_mode: "one".to_string(),
            updated_at: 0,
        };
        store.save_playback_session("akun-a", &session).unwrap();
        let loaded = store.load_playback_session("akun-a").unwrap().unwrap();
        assert_eq!(loaded.queue.len(), 3);
        assert_eq!(loaded.queue[1].id, "t2");
        assert_eq!(loaded.current_index, 1);
        assert_eq!(loaded.position_ms, 42_500);
        assert!(loaded.shuffle_on);
        assert!(loaded.repeat_on);
        assert_eq!(loaded.repeat_mode, "one");
        assert!(loaded.updated_at > 0);

        // Index di luar batas dijepit saat simpan
        let mut overflow = session.clone();
        overflow.current_index = 99;
        store.save_playback_session("akun-a", &overflow).unwrap();
        let loaded = store.load_playback_session("akun-a").unwrap().unwrap();
        assert_eq!(loaded.current_index, 2);

        // Antrean kosong menghapus sesi
        let empty = PlaybackSessionSnapshot::default();
        store.save_playback_session("akun-a", &empty).unwrap();
        assert!(store.load_playback_session("akun-a").unwrap().is_none());

        // Isolasi akun
        store.save_playback_session("akun-a", &session).unwrap();
        store.save_playback_session("akun-b", &session).unwrap();
        store.clear_playback_session("akun-b").unwrap();
        assert!(store.load_playback_session("akun-a").unwrap().is_some());
        assert!(store.load_playback_session("akun-b").unwrap().is_none());

        // Progres per track
        assert!(store.get_track_progress("akun-a", "t1").unwrap().is_none());
        store.set_track_progress("akun-a", "t1", 63_000, 180_000).unwrap();
        let prog = store.get_track_progress("akun-a", "t1").unwrap().unwrap();
        assert_eq!(prog.position_ms, 63_000);
        assert_eq!(prog.duration_ms, 180_000);
        assert!(store.get_track_progress("akun-b", "t1").unwrap().is_none());
        store.clear_track_progress("akun-a", "t1").unwrap();
        assert!(store.get_track_progress("akun-a", "t1").unwrap().is_none());

        // Pruning membatasi jumlah baris per akun
        for i in 0..6 {
            store.set_track_progress("akun-a", &format!("k{i}"), (i + 1) * 1000, 60_000).unwrap();
        }
        store.prune_track_progress("akun-a", 3).unwrap();
        let remaining = 6 - (0..6)
            .filter(|i| store.get_track_progress("akun-a", &format!("k{i}")).unwrap().is_none())
            .count();
        assert_eq!(remaining, 3);

        // clear_all menghapus sesi + progres akun tersebut saja
        store.save_playback_session("akun-a", &session).unwrap();
        store.save_playback_session("akun-b", &session).unwrap();
        store.set_track_progress("akun-b", "t1", 10_000, 180_000).unwrap();
        store.clear_all_playback_state("akun-a").unwrap();
        assert!(store.load_playback_session("akun-a").unwrap().is_none());
        assert!(store.get_track_progress("akun-a", "k5").unwrap().is_none());
        assert!(store.load_playback_session("akun-b").unwrap().is_some());
        assert!(store.get_track_progress("akun-b", "t1").unwrap().is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cached_tracks_account_isolation_and_legacy_migration() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let legacy_audio = dir.join("legacy.flac");
        fs::write(&legacy_audio, b"fLaC-old").unwrap();

        // Simulasikan database lama sebelum kolom `account_id` ada.
        {
            let conn = Connection::open(dir.join("player.db")).unwrap();
            conn.execute_batch(
                "CREATE TABLE cached_tracks (
                     track_id TEXT PRIMARY KEY,
                     track_json TEXT NOT NULL,
                     local_path TEXT NOT NULL,
                     size_bytes INTEGER NOT NULL,
                     cached_at INTEGER NOT NULL
                 );
                 CREATE TABLE accounts (
                     id TEXT PRIMARY KEY,
                     server_url TEXT NOT NULL,
                     username TEXT NOT NULL,
                     tier TEXT NOT NULL DEFAULT 'free',
                     token TEXT NOT NULL,
                     token_hint TEXT NOT NULL,
                     active INTEGER NOT NULL DEFAULT 0,
                     updated_at INTEGER NOT NULL
                 );",
            )
            .unwrap();
            let trk_json = serde_json::to_string(&PlayerTrack {
                id: "legacy-1".into(),
                title: "Legacy".into(),
                codec: "flac".into(),
                ..Default::default()
            })
            .unwrap();
            conn.execute(
                "INSERT INTO cached_tracks(track_id, track_json, local_path, size_bytes, cached_at)
                 VALUES ('legacy-1', ?1, ?2, 8, 100)",
                params![trk_json, legacy_audio.display().to_string()],
            )
            .unwrap();
        }

        let store = LocalStore::open_in(&dir).unwrap();
        store
            .upsert_account(
                SavedAccount {
                    id: "srv::alice".into(),
                    server_url: "https://example.test".into(),
                    username: "alice".into(),
                    server_user_id: 0,
                    tier: "free".into(),
                    token: "tok-a".into(),
                    token_hint: "tok".into(),
                    active: true,
                },
                true,
            )
            .unwrap();
        assert_eq!(store.claim_legacy_cached_tracks("srv::alice").unwrap(), 1);
        assert!(store.get_cached_track_path_for("srv::alice", "legacy-1").unwrap().is_some());
        assert!(store.get_cached_track_path_for("srv::bob", "legacy-1").unwrap().is_none());

        let shared = PlayerTrack {
            id: "shared-1".into(),
            title: "Same Track".into(),
            artist: "Artis".into(),
            codec: "flac".into(),
            ..Default::default()
        };
        store.store_cached_audio_for("srv::alice", &shared, b"alice-bytes").unwrap();
        store.store_cached_audio_for("srv::bob", &shared, b"bob-bytes-longer").unwrap();
        let pa = store.get_cached_track_path_for("srv::alice", "shared-1").unwrap().unwrap();
        let pb = store.get_cached_track_path_for("srv::bob", "shared-1").unwrap().unwrap();
        assert_ne!(pa, pb);
        store
            .update_cached_track_path_for("srv::alice", "shared-1", "/tmp/alice-only.flac")
            .unwrap();
        let pb_after = store.get_cached_track_path_for("srv::bob", "shared-1").unwrap().unwrap();
        assert_eq!(pb_after, pb);
        assert_ne!(pa, pb);
        assert_eq!(store.cache_total_bytes_for("srv::alice").unwrap(), (2, 19));
        assert_eq!(store.cache_total_bytes_for("srv::bob").unwrap(), (1, 16));

        store.clear_audio_cache_for("srv::alice").unwrap();
        assert_eq!(store.cache_total_bytes_for("srv::alice").unwrap(), (0, 0));
        assert_eq!(store.cache_total_bytes_for("srv::bob").unwrap(), (1, 16));
        assert!(pb.is_file());

        // Uji pembersihan baris legacy yang belum diklaim tanpa menyentuh milik akun lain.
        let orphan_file = dir.join("orphan.flac");
        fs::write(&orphan_file, b"fLaC-orphan").unwrap();
        {
            let conn = store.conn.lock().unwrap();
            let trk_json = serde_json::to_string(&PlayerTrack {
                id: "orphan-1".into(),
                title: "Orphan".into(),
                codec: "flac".into(),
                ..Default::default()
            })
            .unwrap();
            conn.execute(
                "INSERT INTO cached_tracks(account_id, track_id, track_json, local_path, size_bytes, cached_at)
                 VALUES ('', 'orphan-1', ?1, ?2, 11, 200)",
                params![trk_json, orphan_file.display().to_string()],
            )
            .unwrap();
        }
        assert_eq!(store.clear_unclaimed_legacy_cached_tracks().unwrap(), 1);
        assert!(!orphan_file.exists());
        assert_eq!(store.cache_total_bytes_for("srv::bob").unwrap(), (1, 16));
        assert!(pb.is_file());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn account_avatar_versioned_cache_roundtrip() {
        let dir = temp_dir();
        let store = LocalStore::open_in(&dir).unwrap();

        assert!(store.read_account_avatar("srv::alice").is_none());
        let p1 = store.write_account_avatar("srv::alice", b"img-v1").unwrap();
        assert!(p1.is_file());
        assert_eq!(store.read_account_avatar("srv::alice"), Some(p1.clone()));

        // Sisa berkas sementara .part yang terputus harus dibersihkan saat write maupun delete.
        let cover_dir = p1.parent().unwrap();
        let orphan_write = cover_dir
            .join(format!(".{}deadbeef.png.part", account_avatar_prefix("srv::alice")));
        fs::write(&orphan_write, b"partial").unwrap();

        // Foto baru harus menghasilkan path unik agar cache tekstur UI langsung diperbarui.
        let p2 = store.write_account_avatar("srv::alice", b"img-v2-updated").unwrap();
        assert_ne!(p1, p2);
        assert!(!p1.exists(), "berkas avatar lama harus dibersihkan");
        assert!(!orphan_write.exists(), "berkas .part sisa harus dibersihkan saat tulis");
        assert!(p2.is_file());
        assert_eq!(store.read_account_avatar("srv::alice"), Some(p2.clone()));

        // Akun lain tetap terisolasi, dan .part sisa juga dibersihkan saat delete.
        let orphan_del = cover_dir
            .join(format!(".{}cafebabe.png.part", account_avatar_prefix("srv::alice")));
        fs::write(&orphan_del, b"partial-del").unwrap();
        let pb = store.write_account_avatar("srv::bob", b"bob-img").unwrap();
        store.delete_account_avatar("srv::alice").unwrap();
        assert!(store.read_account_avatar("srv::alice").is_none());
        assert!(!p2.exists());
        assert!(!orphan_del.exists(), "berkas .part sisa harus dibersihkan saat hapus");
        assert_eq!(store.read_account_avatar("srv::bob"), Some(pb));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reconcile_login_after_username_rename_preserves_offline_data() {
        let dir = temp_dir();
        let store = LocalStore::open_in(&dir).unwrap();

        let first = store
            .reconcile_login_account(
                SavedAccount {
                    id: "https://example.test::alice".into(),
                    server_url: "https://example.test/".into(),
                    username: "alice".into(),
                    server_user_id: 482_910_331,
                    tier: "pro".into(),
                    token: "tok-old".into(),
                    token_hint: "tok-old".into(),
                    active: true,
                },
                true,
            )
            .unwrap();
        let trk = PlayerTrack {
            id: "trk-rename".into(),
            title: "Keep Me".into(),
            artist: "Artis".into(),
            codec: "flac".into(),
            ..Default::default()
        };
        store
            .store_cached_audio_for(&first.id, &trk, b"offline-audio")
            .unwrap();

        // User renames to alice_new on server (same server_user_id), then logs in again.
        let second = store
            .reconcile_login_account(
                SavedAccount {
                    id: String::new(),
                    server_url: "https://example.test".into(),
                    username: "alice_new".into(),
                    server_user_id: 482_910_331,
                    tier: "pro".into(),
                    token: "tok-new".into(),
                    token_hint: "tok-new".into(),
                    active: true,
                },
                true,
            )
            .unwrap();
        assert_eq!(second.id, first.id, "must reuse local account id after rename");
        let list = store.list_accounts().unwrap();
        assert_eq!(list.len(), 1, "must not duplicate saved account row");
        assert_eq!(list[0].username, "alice_new");
        assert_eq!(list[0].token, "tok-new");
        assert!(
            store
                .get_cached_track_path_for(&second.id, "trk-rename")
                .unwrap()
                .is_some(),
            "offline download must stay attached after rename + re-login"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_kv_and_announcement_dedup_are_account_scoped() {
        let dir = std::env::temp_dir().join(format!(
            "banksal-cache-101-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = LocalStore::open_in(&dir).unwrap();

        assert_eq!(store.get_setting_value("update_etag_stable").unwrap(), None);
        store
            .set_setting_value("update_etag_stable", "\"abc123\"")
            .unwrap();
        assert_eq!(
            store.get_setting_value("update_etag_stable").unwrap().as_deref(),
            Some("\"abc123\"")
        );
        store.delete_setting_value("update_etag_stable").unwrap();
        assert_eq!(store.get_setting_value("update_etag_stable").unwrap(), None);

        assert!(!store.has_notified_announcement("acct-a", 7, 100).unwrap());
        store.mark_announcement_notified("acct-a", 7, 100).unwrap();
        assert!(store.has_notified_announcement("acct-a", 7, 100).unwrap());
        // Edited announcement with newer updated_at must notify again.
        assert!(!store.has_notified_announcement("acct-a", 7, 105).unwrap());
        // Account isolation: acct-b must not see acct-a notification state.
        assert!(!store.has_notified_announcement("acct-b", 7, 100).unwrap());
        store.mark_announcement_notified("acct-b", 7, 100).unwrap();

        store.clear_announcement_state_for_account("acct-a").unwrap();
        assert!(!store.has_notified_announcement("acct-a", 7, 100).unwrap());
        assert!(store.has_notified_announcement("acct-b", 7, 100).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }
}
