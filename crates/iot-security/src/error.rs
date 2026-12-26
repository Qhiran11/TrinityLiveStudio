//! Tipe error terstruktur untuk lapisan keamanan & updater (`iot-security`).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecurityError {
    #[error("sertifikat X.509 tidak valid: {0}")]
    InvalidCertificate(String),

    #[error("kunci publik RSA tidak valid: {0}")]
    InvalidPublicKey(String),

    #[error("verifikasi tanda tangan kriptografi gagal: {0}")]
    InvalidSignature(String),

    #[error("hash SHA-256 berkas tidak cocok: {0}")]
    HashMismatch(String),

    #[error("kesalahan pembaruan konektor: {0}")]
    UpdateFailed(String),

    #[error("kesalahan HTTP: {0}")]
    Http(#[from] reqwest::Error),

    #[error("kesalahan I/O: {0}")]
    Io(#[from] std::io::Error),

    #[error("kesalahan JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("kesalahan Base64: {0}")]
    Base64(#[from] base64::DecodeError),
}
