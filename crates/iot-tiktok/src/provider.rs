//! Abstraksi trait [`TikTokLiveProvider`] dan model event terstandarisasi.
//!
//! Seluruh lapisan atas (Rate Limiter, ESP32 Transport, Desktop UI) hanya berinteraksi
//! dengan enum [`TikTokEvent`] dan trait [`TikTokLiveProvider`], sehingga terisolasi penuh
//! dari detail protokol Webcast TikTok.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::error::TikTokError;

/// Event real-time yang dihasilkan oleh sesi pemantauan TikTok LIVE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TikTokEvent {
    /// Koneksi Webcast berhasil dibuka ke room target.
    Connected { unique_id: String, room_id: u64 },

    /// Penonton mengirim komentar chat.
    Comment { user: String, comment: String },

    /// Penonton melakukan tap-tap like.
    Like { user: String, count: u32 },

    /// Penonton mengirim gift (termasuk metadata streak untuk anti double-fire).
    Gift {
        user: String,
        gift_id: u64,
        gift_name: String,
        diamond_count: u32,
        repeat_count: u32,
        streaking: bool,
        group_id: u64,
    },

    /// Penonton mulai mengikuti (follow) host.
    Follow { user: String },

    /// Penonton membagikan (share) siaran LIVE.
    Share { user: String },

    /// Siaran dijeda sementara oleh host.
    StreamPaused,

    /// Siaran dilanjutkan kembali oleh host.
    StreamUnpaused,

    /// Siaran diakhiri atau ditangguhkan oleh host/platform.
    StreamEnded,

    /// Koneksi WebSocket berakhir.
    Disconnected { reason: String },
}

/// Kontrak abstrak untuk setiap mesin konektor TikTok LIVE (Native Webcast, Fallback Adapter, Mock).
#[async_trait]
pub trait TikTokLiveProvider: Send + Sync {
    /// Nama unik provider untuk tampilan status/diagnostik.
    fn provider_name(&self) -> &'static str;

    /// Memeriksa apakah pengguna TikTok sedang menyiarkan LIVE saat ini.
    async fn is_live(&self, unique_id_or_url: &str) -> Result<bool, TikTokError>;

    /// Membuka sesi streaming event LIVE hingga dibatalkan melalui `cancel` atau siaran berakhir.
    async fn connect(
        &self,
        unique_id_or_url: &str,
        tx: mpsc::Sender<TikTokEvent>,
        cancel: CancellationToken,
    ) -> Result<(), TikTokError>;
}

/// Mengekstrak `unique_id` bersih dari `@username`, `username`, atau URL LIVE TikTok standar.
///
/// Mendukung domain `tiktok.com`, `www.tiktok.com`, dan `m.tiktok.com` — paritas penuh
/// dengan `utils/tiktok_utils.py::extract_username`.
pub fn extract_username(raw: &str) -> Result<String, TikTokError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(TikTokError::InvalidUsername(
            "Masukkan tautan atau username TikTok LIVE terlebih dahulu.".to_string(),
        ));
    }

    let without_at = trimmed.strip_prefix('@').unwrap_or(trimmed);
    if !without_at.contains("://") && !without_at.contains('/') {
        let cleaned = without_at.trim_start_matches('@').trim();
        if cleaned.is_empty() {
            return Err(TikTokError::InvalidUsername(
                "Username TikTok tidak boleh kosong.".to_string(),
            ));
        }
        return Ok(cleaned.to_string());
    }

    let url_str = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&url_str).map_err(|_| {
        TikTokError::InvalidUsername(
            "Gunakan URL TikTok standar, misalnya https://www.tiktok.com/@username/live"
                .to_string(),
        )
    })?;

    match parsed.host_str() {
        Some("tiktok.com" | "www.tiktok.com" | "m.tiktok.com") => {}
        _ => {
            return Err(TikTokError::InvalidUsername(
                "Gunakan URL TikTok standar, misalnya https://www.tiktok.com/@username/live"
                    .to_string(),
            ));
        }
    }

    let path = parsed.path();
    let after_at = path.split_once("/@").map(|(_, rest)| rest).ok_or_else(|| {
        TikTokError::InvalidUsername(
            "Username tidak ditemukan. Periksa kembali tautan LIVE.".to_string(),
        )
    })?;

    let username = after_at.split('/').next().unwrap_or("").trim();
    if username.is_empty() {
        return Err(TikTokError::InvalidUsername(
            "Username tidak ditemukan. Periksa kembali tautan LIVE.".to_string(),
        ));
    }

    Ok(username.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_username_supports_handle_plain_and_urls() {
        assert_eq!(
            extract_username("qhiranlive").ok().as_deref(),
            Some("qhiranlive")
        );
        assert_eq!(
            extract_username("@qhiranlive").ok().as_deref(),
            Some("qhiranlive")
        );
        assert_eq!(
            extract_username("https://www.tiktok.com/@trinity_host/live?enter_from=share")
                .ok()
                .as_deref(),
            Some("trinity_host")
        );
        assert_eq!(
            extract_username("m.tiktok.com/@mobile_user/live")
                .ok()
                .as_deref(),
            Some("mobile_user")
        );
        assert_eq!(
            extract_username("https://tiktok.com/@short_domain")
                .ok()
                .as_deref(),
            Some("short_domain")
        );
    }

    #[test]
    fn extract_username_rejects_empty_and_non_tiktok_domains() {
        assert!(extract_username("   ").is_err());
        assert!(extract_username("https://youtube.com/@user/live").is_err());
        assert!(extract_username("https://www.tiktok.com/explore").is_err());
    }
}
