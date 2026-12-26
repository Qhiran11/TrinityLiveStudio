//! Konfigurasi protokol TikTok LIVE yang dapat dimuat ulang secara dinamis (`protocol_config.json`).
//!
//! Nilai default mengacu langsung pada `TikTokLive v7.0.1` (`web_settings.py` & `EulerApiSdk`),
//! namun seluruh URL, User-Agent, dan parameter WebSocket dapat ditimpa melalui berkas JSON
//! eksternal tanpa kompilasi ulang aplikasi (ADR-003 Lapis 1).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::TikTokError;

/// Konfigurasi runtime untuk Native Rust Webcast Engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtocolConfig {
    /// Versi skema konfigurasi protokol.
    pub schema_version: u32,
    /// Base URL web TikTok (default: `https://www.tiktok.com`).
    pub tiktok_app_url: String,
    /// Base URL webcast API TikTok (default: `https://webcast.tiktok.com/webcast`).
    pub tiktok_webcast_url: String,
    /// Base URL EulerStream Sign Server (default: `https://api.eulerstream.com`).
    pub sign_api_url: String,
    /// API Key opsional untuk EulerStream (`X-Api-Key`). Kosong = mode anonymous.
    pub sign_api_key: Option<String>,
    /// Nama identifikasi client yang dikirim ke EulerStream.
    pub client_name: String,
    /// User-Agent browser untuk HTTP & WebSocket.
    pub user_agent: String,
    /// Header `User-Agent` yang dikirim khusus ke Sign Server.
    pub sign_user_agent: String,
    /// Parameter query standar untuk request HTTP Webcast.
    pub web_client_params: BTreeMap<String, String>,
    /// Parameter query standar untuk URI WebSocket Webcast.
    pub ws_client_params: BTreeMap<String, String>,
    /// String query tambahan di ujung URI WebSocket (mis. `&version_code=270000`).
    pub ws_params_append_str: String,
    /// Subprotocol WebSocket (default kosong karena server Webcast TikTok tidak selalu meng-echo `Sec-WebSocket-Protocol`).
    pub ws_subprotocol: String,
    /// Aktifkan kompresi gzip pada WebSocket Webcast.
    pub compress_ws_events: bool,
    /// Interval default pengiriman `HeartBeatMessage` (detik).
    pub default_ping_interval_secs: u64,
    /// Timeout request HTTP (detik).
    pub http_timeout_secs: u64,
}

impl Default for ProtocolConfig {
    fn default() -> Self {
        let mut web_params = BTreeMap::new();
        for (k, v) in [
            ("aid", "1988"),
            ("app_language", "en"),
            ("app_name", "tiktok_web"),
            ("browser_language", "en-US"),
            ("browser_name", "Mozilla"),
            ("browser_online", "true"),
            ("browser_platform", "Win32"),
            (
                "browser_version",
                "5.0%20%28Windows%20NT%2010.0%3B%20Win64%3B%20x64%29%20AppleWebKit%2F537.36%20%28KHTML%2C%20like%20Gecko%29%20Chrome%2F131.0.0.0%20Safari%2F537.36",
            ),
            ("channel", "tiktok_web"),
            ("cookie_enabled", "true"),
            ("data_collection_enabled", "true"),
            ("device_platform", "web_pc"),
            ("focus_state", "true"),
            ("from_page", ""),
            ("history_len", "6"),
            ("is_fullscreen", "false"),
            ("is_page_visible", "true"),
            ("msToken", ""),
            ("os", "windows"),
            ("priority_region", "US"),
            ("region", "US"),
            ("screen_height", "1080"),
            ("screen_width", "1920"),
            ("tz_name", "America/New_York"),
            ("user_is_login", "false"),
            ("webcast_language", "en"),
        ] {
            web_params.insert(k.to_string(), v.to_string());
        }

        let mut ws_params = BTreeMap::new();
        for (k, v) in [
            ("aid", "1988"),
            ("app_language", "en"),
            ("app_name", "tiktok_web"),
            ("browser_language", "en-US"),
            ("browser_name", "Mozilla"),
            ("browser_online", "true"),
            ("browser_platform", "Win32"),
            (
                "browser_version",
                "5.0%20%28Windows%20NT%2010.0%3B%20Win64%3B%20x64%29%20AppleWebKit%2F537.36%20%28KHTML%2C%20like%20Gecko%29%20Chrome%2F131.0.0.0%20Safari%2F537.36",
            ),
            ("client_enter", "1"),
            ("cookie_enabled", "true"),
            ("device_platform", "web"),
            ("did_rule", "3"),
            ("heartbeat_duration", "10000"),
            ("history_comment_count", "6"),
            ("identity", "audience"),
            ("last_rtt", "142"),
            ("live_id", "12"),
            ("resp_content_type", "protobuf"),
            ("screen_height", "1080"),
            ("screen_width", "1920"),
            ("sup_ws_ds_opt", "1"),
            ("tz_name", "America/New_York"),
            ("update_version_code", "2.0.0"),
            ("version_code", "180800"),
            ("webcast_language", "en"),
            ("ws_direct", "1"),
        ] {
            ws_params.insert(k.to_string(), v.to_string());
        }

        Self {
            schema_version: 1,
            tiktok_app_url: "https://www.tiktok.com".to_string(),
            tiktok_webcast_url: "https://webcast.tiktok.com/webcast".to_string(),
            sign_api_url: "https://api.eulerstream.com".to_string(),
            sign_api_key: std::env::var("SIGN_API_KEY")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            client_name: "ttlive-python".to_string(),
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string(),
            sign_user_agent: "TrinityLiveStudio-Rust/3.0.0".to_string(),
            web_client_params: web_params,
            ws_client_params: ws_params,
            ws_params_append_str: "&version_code=270000".to_string(),
            ws_subprotocol: String::new(),
            compress_ws_events: true,
            default_ping_interval_secs: 5,
            http_timeout_secs: 15,
        }
    }
}

impl ProtocolConfig {
    /// Memuat override konfigurasi protokol dari berkas JSON; memakai default untuk field yang tidak ada.
    pub fn load_from_file(path: &Path) -> Result<Self, TikTokError> {
        let raw = std::fs::read_to_string(path).map_err(|e| {
            TikTokError::InvalidConfig(format!("gagal membaca {}: {e}", path.display()))
        })?;
        serde_json::from_str(&raw).map_err(|e| {
            TikTokError::InvalidConfig(format!("JSON protocol_config tidak valid: {e}"))
        })
    }

    /// Builder helper untuk mengatur API Key EulerStream secara eksplisit.
    #[must_use]
    pub fn with_sign_api_key(mut self, key: impl Into<String>) -> Self {
        let k = key.into();
        self.sign_api_key = if k.trim().is_empty() { None } else { Some(k) };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_override_merges_with_defaults() {
        let json =
            r#"{"sign_api_url":"https://custom-sign.example.com","default_ping_interval_secs":10}"#;
        let parsed: Result<ProtocolConfig, _> = serde_json::from_str(json);
        assert!(parsed.is_ok());
        if let Ok(cfg) = parsed {
            assert_eq!(cfg.sign_api_url, "https://custom-sign.example.com");
            assert_eq!(cfg.default_ping_interval_secs, 10);
            assert_eq!(cfg.tiktok_app_url, "https://www.tiktok.com");
            assert!(cfg.compress_ws_events);
        }
    }
}
