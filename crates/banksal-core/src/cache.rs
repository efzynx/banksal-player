use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use directories::{ProjectDirs, UserDirs};
use rusqlite::{Connection, OptionalExtension, params};

use crate::models::{
    AppSettings, CachedTrackEntry, LyricLine, OutputDeviceProfile, PlayerTrack, SavedAccount,
    TrackMetaOverride,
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
             CREATE TABLE IF NOT EXISTS accounts (
                 id TEXT PRIMARY KEY,
                 server_url TEXT NOT NULL,
                 username TEXT NOT NULL,
                 tier TEXT NOT NULL DEFAULT 'free',
                 token TEXT NOT NULL,
                 token_hint TEXT NOT NULL,
                 active INTEGER NOT NULL DEFAULT 0,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS cached_tracks (
                 track_id TEXT PRIMARY KEY,
                 track_json TEXT NOT NULL,
                 local_path TEXT NOT NULL,
                 size_bytes INTEGER NOT NULL,
                 cached_at INTEGER NOT NULL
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
                 track_no INTEGER NOT NULL DEFAULT 0,
                 updated_at INTEGER NOT NULL
             );",
        )?;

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

    pub fn upsert_account(&self, mut acct: SavedAccount, set_active: bool) -> Result<()> {
        if acct.id.is_empty() {
            acct.id = format!("{}@{}", acct.username, acct.server_url.trim_end_matches('/'));
        }
        let now = now_epoch();
        let conn = self.conn.lock().expect("lock store");
        if set_active {
            conn.execute("UPDATE accounts SET active = 0", [])?;
        }
        conn.execute(
            "INSERT INTO accounts(id, server_url, username, tier, token, token_hint, active, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               tier = excluded.tier,
               token = excluded.token,
               token_hint = excluded.token_hint,
               active = CASE WHEN ?7 = 1 THEN 1 ELSE accounts.active END,
               updated_at = excluded.updated_at",
            params![
                acct.id,
                acct.server_url.trim_end_matches('/'),
                acct.username,
                acct.tier,
                acct.token,
                acct.token_hint,
                if set_active { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<SavedAccount>> {
        let conn = self.conn.lock().expect("lock store");
        let mut stmt = conn.prepare(
            "SELECT id, server_url, username, tier, token, token_hint, active
             FROM accounts ORDER BY active DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SavedAccount {
                id: r.get(0)?,
                server_url: r.get(1)?,
                username: r.get(2)?,
                tier: r.get(3)?,
                token: r.get(4)?,
                token_hint: r.get(5)?,
                active: r.get::<_, i64>(6)? != 0,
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

    pub fn remove_account(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Menyimpan file audio FLAC/ALAC ke folder `Music/banksal/` secara atomik dan mencatatnya di SQLite.
    pub fn store_cached_audio(&self, track: &PlayerTrack, bytes: &[u8]) -> Result<CachedTrackEntry> {
        let ext = safe_audio_ext(&track.codec);
        let file_stem = build_friendly_audio_stem(track);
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
            "INSERT INTO cached_tracks(track_id, track_json, local_path, size_bytes, cached_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_id) DO UPDATE SET
               track_json = excluded.track_json,
               local_path = excluded.local_path,
               size_bytes = excluded.size_bytes,
               cached_at = excluded.cached_at",
            params![track.id, track_json, entry.local_path, entry.size_bytes, entry.cached_at],
        )?;
        Ok(entry)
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

    pub fn get_cached_track_path(&self, track_id: &str) -> Result<Option<PathBuf>> {
        let conn = self.conn.lock().expect("lock store");
        let path: Option<String> = conn
            .query_row(
                "SELECT local_path FROM cached_tracks WHERE track_id = ?1",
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

    pub fn remove_cached_track(&self, track_id: &str) -> Result<()> {
        let conn = self.conn.lock().expect("lock store");
        let path: Option<String> = conn
            .query_row(
                "SELECT local_path FROM cached_tracks WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(p) = path {
            let _ = fs::remove_file(p);
        }
        conn.execute("DELETE FROM cached_tracks WHERE track_id = ?1", params![track_id])?;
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

    pub fn cache_total_bytes(&self) -> Result<(usize, i64)> {
        let conn = self.conn.lock().expect("lock store");
        let (cnt, sum): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0) FROM cached_tracks",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((cnt.max(0) as usize, sum))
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
            "INSERT INTO track_meta_overrides(track_id, title, artist, album, track_no, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(track_id) DO UPDATE SET
               title = excluded.title,
               artist = excluded.artist,
               album = excluded.album,
               track_no = excluded.track_no,
               updated_at = excluded.updated_at",
            params![ov.track_id, ov.title, ov.artist, ov.album, ov.track_no, now],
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
            "SELECT track_id, title, artist, album, track_no FROM track_meta_overrides",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TrackMetaOverride {
                track_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                track_no: r.get(4)?,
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
                if !ov.title.trim().is_empty() {
                    t.title = ov.title.clone();
                }
                if !ov.artist.trim().is_empty() {
                    t.artist = ov.artist.clone();
                }
                if !ov.album.trim().is_empty() {
                    t.album = ov.album.clone();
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
                track_no: 4,
            })
            .unwrap();
        let mut items = vec![trk.clone()];
        store.apply_track_meta_overrides(&mut items);
        assert_eq!(items[0].title, "Teh Hijau (Remaster)");
        assert_eq!(items[0].album, "Monokrom");
        assert_eq!(items[0].track_no, 4);
        store.delete_track_meta_override("trk-1").unwrap();
        assert!(store.list_track_meta_overrides().unwrap().is_empty());

        store.clear_audio_cache().unwrap();
        assert_eq!(store.cache_total_bytes().unwrap(), (0, 0));
        let _ = fs::remove_dir_all(&dir);
    }
}
