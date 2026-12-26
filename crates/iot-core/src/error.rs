//! Tipe error terstruktur untuk seluruh lapisan domain `iot-core`.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0}")]
    InvalidPin(String),

    #[error("{0}")]
    InvalidRelay(String),

    #[error("{0}")]
    InvalidTriggerRule(String),

    #[error("{0}")]
    InvalidProfile(String),

    #[error("{0}")]
    InvalidUsername(String),

    #[error("kesalahan serialisasi JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("kesalahan I/O konfigurasi: {0}")]
    Io(#[from] std::io::Error),

    #[error("kesalahan database SQLite: {0}")]
    Database(#[from] rusqlite::Error),
}
