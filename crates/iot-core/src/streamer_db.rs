//! Database lokal SQLite (`rusqlite` bundled) untuk daftar akun TikTok streamer.
//! 100% backward-compatible dengan skema `streamers.db` versi Python v2.0.0.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use directories::BaseDirs;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::tiktok_utils::extract_username;

const STREAMERS_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS streamers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT UNIQUE NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0,
    auto_detect INTEGER NOT NULL DEFAULT 1,
    last_live_at TEXT,
    created_at TEXT NOT NULL
);
"#;

/// Satu baris akun TikTok streamer tersimpan di tabel `streamers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamerRecord {
    pub id: i64,
    pub username: String,
    pub label: String,
    pub is_default: bool,
    pub auto_detect: bool,
    pub last_live_at: Option<String>,
    pub created_at: String,
}

/// Hasil pengecekan status LIVE untuk satu akun streamer (diisi oleh lapisan runtime/provider).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveCheckEntry {
    pub username: String,
    pub is_live: bool,
    pub error: Option<String>,
}

/// Laporan teragregasi hasil pemindaian LIVE paralel seluruh akun `auto_detect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDetectionReport {
    pub checked: usize,
    pub live_users: Vec<String>,
    pub results: Vec<LiveCheckEntry>,
    pub primary_live: Option<String>,
}

/// Menentukan path standar `streamers.db` lintas platform dengan fallback aman.
pub fn get_default_db_path() -> PathBuf {
    let mut candidates = Vec::new();

    if let Some(appdata) = std::env::var_os("APPDATA") {
        if !appdata.is_empty() {
            candidates.push(
                PathBuf::from(appdata)
                    .join("IoTTikTokLive")
                    .join("streamers.db"),
            );
        }
    } else if let Some(base_dirs) = BaseDirs::new() {
        candidates.push(
            base_dirs
                .home_dir()
                .join(".config")
                .join("iot_tiktok_live")
                .join("streamers.db"),
        );
    }

    candidates.push(
        std::env::temp_dir()
            .join("IoTTikTokLive")
            .join("streamers.db"),
    );

    for candidate in candidates {
        if let Some(parent) = candidate.parent() {
            if fs::create_dir_all(parent).is_err() {
                continue;
            }
        }
        if Connection::open(&candidate).is_ok() {
            return candidate;
        }
    }

    PathBuf::from(":memory:")
}

/// CRUD SQLite thread-safe untuk akun TikTok streamer yang sering dipantau.
pub struct StreamerDatabase {
    path: Option<PathBuf>,
    conn: Mutex<Connection>,
}

impl StreamerDatabase {
    /// Membuka (atau membuat) database SQLite pada `db_path` (atau lokasi default OS bila `None`).
    pub fn open(db_path: Option<PathBuf>) -> Result<Self, CoreError> {
        let target = db_path.unwrap_or_else(get_default_db_path);
        if target.as_os_str() == ":memory:" {
            return Self::open_in_memory();
        }
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(&target)?;
        conn.execute_batch(STREAMERS_SCHEMA_SQL)?;
        Ok(Self {
            path: Some(target),
            conn: Mutex::new(conn),
        })
    }

    /// Membuka database SQLite di memori (berguna untuk pengujian unit).
    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(STREAMERS_SCHEMA_SQL)?;
        Ok(Self {
            path: None,
            conn: Mutex::new(conn),
        })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn lock_conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn map_row(row: &Row<'_>) -> rusqlite::Result<StreamerRecord> {
        let is_default_int: i64 = row.get("is_default")?;
        let auto_detect_int: i64 = row.get("auto_detect")?;
        Ok(StreamerRecord {
            id: row.get("id")?,
            username: row.get("username")?,
            label: row.get("label")?,
            is_default: is_default_int != 0,
            auto_detect: auto_detect_int != 0,
            last_live_at: row.get("last_live_at")?,
            created_at: row.get("created_at")?,
        })
    }

    /// Menambah atau memperbarui akun TikTok ke database lokal.
    /// Akun pertama yang ditambahkan otomatis menjadi default.
    pub fn add_streamer(
        &self,
        username_or_url: &str,
        label: &str,
        is_default: bool,
        auto_detect: bool,
    ) -> Result<StreamerRecord, CoreError> {
        let username = extract_username(username_or_url)?.trim().to_lowercase();
        let clean_label: String = label.trim().chars().take(40).collect();
        let now_utc = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();

        let conn = self.lock_conn();
        if is_default {
            conn.execute("UPDATE streamers SET is_default = 0", [])?;
        }

        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM streamers WHERE username = ?1",
                params![username],
                |row| row.get(0),
            )
            .optional()?;

        if existing.is_some() {
            conn.execute(
                "UPDATE streamers SET label = ?1, is_default = ?2, auto_detect = ?3 WHERE username = ?4",
                params![clean_label, i64::from(is_default), i64::from(auto_detect), username],
            )?;
        } else {
            let count: i64 =
                conn.query_row("SELECT COUNT(1) FROM streamers", [], |row| row.get(0))?;
            let make_default = is_default || count == 0;
            conn.execute(
                "INSERT INTO streamers (username, label, is_default, auto_detect, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    username,
                    clean_label,
                    i64::from(make_default),
                    i64::from(auto_detect),
                    now_utc
                ],
            )?;
        }

        let record = conn.query_row(
            "SELECT id, username, label, is_default, auto_detect, last_live_at, created_at FROM streamers WHERE username = ?1",
            params![username],
            Self::map_row,
        )?;
        Ok(record)
    }

    /// Mengembalikan seluruh akun tersimpan (default paling atas, lalu `last_live_at` terbaru).
    pub fn list_streamers(&self) -> Result<Vec<StreamerRecord>, CoreError> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT id, username, label, is_default, auto_detect, last_live_at, created_at \
             FROM streamers \
             ORDER BY is_default DESC, COALESCE(last_live_at, '') DESC, username ASC",
        )?;
        let rows = stmt.query_map([], Self::map_row)?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    /// Mengembalikan daftar akun yang diaktifkan untuk deteksi LIVE otomatis.
    pub fn get_auto_detect_streamers(&self) -> Result<Vec<StreamerRecord>, CoreError> {
        let conn = self.lock_conn();
        let mut stmt = conn.prepare(
            "SELECT id, username, label, is_default, auto_detect, last_live_at, created_at \
             FROM streamers \
             WHERE auto_detect = 1 \
             ORDER BY is_default DESC, COALESCE(last_live_at, '') DESC, username ASC",
        )?;
        let rows = stmt.query_map([], Self::map_row)?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    /// Mengembalikan streamer default (atau baris pertama jika belum ada default).
    pub fn get_default_streamer(&self) -> Result<Option<StreamerRecord>, CoreError> {
        let conn = self.lock_conn();
        let record = conn
            .query_row(
                "SELECT id, username, label, is_default, auto_detect, last_live_at, created_at \
                 FROM streamers \
                 ORDER BY is_default DESC, id ASC LIMIT 1",
                [],
                Self::map_row,
            )
            .optional()?;
        Ok(record)
    }

    /// Menjadikan akun tertentu sebagai streamer default.
    pub fn set_default(&self, username_or_url: &str) -> Result<bool, CoreError> {
        let clean = extract_username(username_or_url)?.trim().to_lowercase();
        let conn = self.lock_conn();
        conn.execute("UPDATE streamers SET is_default = 0", [])?;
        let changed = conn.execute(
            "UPDATE streamers SET is_default = 1 WHERE username = ?1",
            params![clean],
        )?;
        Ok(changed > 0)
    }

    /// Mengubah flag `auto_detect` untuk akun tertentu.
    pub fn set_auto_detect(&self, username_or_url: &str, enabled: bool) -> Result<bool, CoreError> {
        let clean = extract_username(username_or_url)?.trim().to_lowercase();
        let conn = self.lock_conn();
        let changed = conn.execute(
            "UPDATE streamers SET auto_detect = ?1 WHERE username = ?2",
            params![i64::from(enabled), clean],
        )?;
        Ok(changed > 0)
    }

    /// Mencatat waktu UTC terakhir kali streamer terdeteksi LIVE.
    pub fn mark_live_seen(&self, username: &str) -> Result<bool, CoreError> {
        let clean = username.trim().trim_start_matches('@').to_lowercase();
        if clean.is_empty() {
            return Ok(false);
        }
        let now_utc = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let conn = self.lock_conn();
        let changed = conn.execute(
            "UPDATE streamers SET last_live_at = ?1 WHERE username = ?2",
            params![now_utc, clean],
        )?;
        Ok(changed > 0)
    }

    /// Menghapus akun streamer dari database lokal.
    pub fn remove_streamer(&self, username: &str) -> Result<bool, CoreError> {
        let clean = username.trim().trim_start_matches('@').to_lowercase();
        if clean.is_empty() {
            return Ok(false);
        }
        let conn = self.lock_conn();
        let changed = conn.execute("DELETE FROM streamers WHERE username = ?1", params![clean])?;
        Ok(changed > 0)
    }

    /// Merekam hasil deteksi LIVE paralel (memperbarui `last_live_at` bagi akun yang sedang LIVE)
    /// dan mengembalikan [`LiveDetectionReport`] setara `detect_live_from_db()` versi Python.
    pub fn record_live_check_results(
        &self,
        results: Vec<LiveCheckEntry>,
    ) -> Result<LiveDetectionReport, CoreError> {
        let checked = results.len();
        let mut live_users = Vec::new();
        for entry in &results {
            if entry.is_live {
                live_users.push(entry.username.clone());
                let _ = self.mark_live_seen(&entry.username)?;
            }
        }
        let primary_live = live_users.first().cloned();
        Ok(LiveDetectionReport {
            checked,
            live_users,
            results,
            primary_live,
        })
    }
}
