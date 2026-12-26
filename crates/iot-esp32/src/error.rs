//! Tipe error terstruktur untuk seluruh lapisan transport ESP32 (`iot-esp32`).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Esp32Error {
    #[error("belum terhubung ke ESP32: {0}")]
    NotConnected(String),

    #[error("validasi input gagal: {0}")]
    Validation(String),

    #[error("pencarian perangkat ESP32 gagal: {0}")]
    DiscoveryFailed(String),

    #[error("autentikasi ESP32 ditolak: {0}")]
    AuthFailed(String),

    #[error("timeout menunggu respons ESP32: {0}")]
    Timeout(String),

    #[error("kesalahan protokol ESP32: {0}")]
    Protocol(String),

    #[error("kesalahan port serial USB: {0}")]
    Serial(String),

    #[error("koneksi ESP32 terputus: {0}")]
    Disconnected(String),

    #[error("kesalahan I/O jaringan/serial: {0}")]
    Io(#[from] std::io::Error),

    #[error("kesalahan JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("kesalahan validasi domain: {0}")]
    Core(#[from] iot_core::CoreError),
}
