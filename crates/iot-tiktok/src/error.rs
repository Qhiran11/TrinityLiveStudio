//! Error types for the Pure Rust TikTok LIVE Webcast provider.

use thiserror::Error;

/// Structured errors returned by [`crate::TikTokLiveProvider`] implementations.
#[derive(Debug, Error)]
pub enum TikTokError {
    #[error("username atau URL TikTok tidak valid: {0}")]
    InvalidUsername(String),

    #[error("pengguna @{0} tidak ditemukan atau belum pernah LIVE di TikTok")]
    UserNotFound(String),

    #[error("pengguna @{0} sedang tidak LIVE (offline)")]
    UserOffline(String),

    #[error("gagal mengekstrak room_id untuk @{unique_id}: {reason}")]
    RoomIdParseFailed { unique_id: String, reason: String },

    #[error("rate limit pada Sign Server (HTTP 429): {message}")]
    SignRateLimited {
        message: String,
        retry_after_seconds: Option<u64>,
    },

    #[error("Sign Server menolak permintaan (HTTP {status}): {message}")]
    SignApiError { status: u16, message: String },

    #[error("Sign Server tidak mengembalikan header cookie X-Set-TT-Cookie")]
    MissingSessionCookies,

    #[error("URL WebSocket atau cursor tidak ditemukan pada respons awal Webcast")]
    MissingWebSocketRoute,

    #[error("koneksi WebSocket ditolak oleh TikTok (HTTP {status}): {reason}")]
    WebcastBlocked { status: u16, reason: String },

    #[error("kesalahan jaringan HTTP: {0}")]
    Http(#[from] reqwest::Error),

    #[error("kesalahan koneksi WebSocket: {0}")]
    WebSocket(String),

    #[error("gagal mendekompresi payload gzip Webcast: {0}")]
    GzipDecompress(String),

    #[error("gagal mendekode payload Protobuf Webcast: {0}")]
    ProtobufDecode(#[from] prost::DecodeError),

    #[error("kesalahan konfigurasi protokol: {0}")]
    InvalidConfig(String),
}
