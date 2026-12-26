//! Native Rust Webcast Engine (HTTP Discovery + EulerStream Sign API + WebSocket + Prost v3).

pub mod discovery;
pub mod proto_min;
pub mod signer;
pub mod ws_session;

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, ORIGIN, REFERER, USER_AGENT,
};
use reqwest::Client;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::info;

use crate::error::TikTokError;
use crate::protocol_config::ProtocolConfig;
use crate::provider::{extract_username, TikTokEvent, TikTokLiveProvider};

/// Implementasi utama [`TikTokLiveProvider`] dalam 100% Pure Rust.
#[derive(Debug, Clone)]
pub struct NativeWebcastProvider {
    config: ProtocolConfig,
    http: Client,
}

impl NativeWebcastProvider {
    /// Membuat instance [`NativeWebcastProvider`] dengan konfigurasi protokol tertentu.
    pub fn new(config: ProtocolConfig) -> Result<Self, TikTokError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_str(&config.user_agent)
                .map_err(|e| TikTokError::InvalidConfig(format!("User-Agent tidak valid: {e}")))?,
        );
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("text/html,application/json,application/protobuf"),
        );
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.9"));
        headers.insert(REFERER, HeaderValue::from_static("https://www.tiktok.com/"));
        headers.insert(ORIGIN, HeaderValue::from_static("https://www.tiktok.com"));

        let http = Client::builder()
            .default_headers(headers)
            .cookie_store(true)
            .timeout(Duration::from_secs(config.http_timeout_secs))
            .build()?;

        Ok(Self { config, http })
    }

    /// Membuat instance dengan konfigurasi protokol default.
    pub fn with_defaults() -> Result<Self, TikTokError> {
        Self::new(ProtocolConfig::default())
    }

    /// Mengakses konfigurasi protokol aktif.
    pub const fn config(&self) -> &ProtocolConfig {
        &self.config
    }

    /// Memeriksa status LIVE beberapa akun secara paralel (paritas `check_streamers_live`).
    pub async fn check_many_live(
        &self,
        usernames: &[String],
    ) -> Vec<(String, Result<bool, TikTokError>)> {
        let futures = usernames.iter().map(|u| {
            let name = u.clone();
            async move {
                let res = self.is_live(&name).await;
                (name, res)
            }
        });
        futures_util::future::join_all(futures).await
    }
}

#[async_trait]
impl TikTokLiveProvider for NativeWebcastProvider {
    fn provider_name(&self) -> &'static str {
        "native-webcast-rust"
    }

    async fn is_live(&self, unique_id_or_url: &str) -> Result<bool, TikTokError> {
        let unique_id = extract_username(unique_id_or_url)?;
        discovery::fetch_is_live_by_unique_id(&self.http, &self.config, &unique_id).await
    }

    async fn connect(
        &self,
        unique_id_or_url: &str,
        tx: mpsc::Sender<TikTokEvent>,
        cancel: CancellationToken,
    ) -> Result<(), TikTokError> {
        let unique_id = extract_username(unique_id_or_url)?;
        info!(unique_id = %unique_id, "Memulai resolusi room_id TikTok LIVE");

        let room_id = discovery::resolve_room_id(&self.http, &self.config, &unique_id).await?;

        // Verifikasi room benar-benar masih hidup sebelum menghubungi Sign Server
        let alive = discovery::fetch_is_live_room_ids(&self.http, &self.config, &[room_id])
            .await
            .unwrap_or_else(|_| vec![true]);
        if alive.first().copied() == Some(false) {
            return Err(TikTokError::UserOffline(unique_id));
        }

        info!(unique_id = %unique_id, room_id, "Room aktif; mengambil signed WebSocket URL");
        let handshake = signer::fetch_signed_webcast(&self.http, &self.config, room_id).await?;

        ws_session::connect_and_stream(&unique_id, room_id, handshake, &self.config, tx, cancel)
            .await
    }
}
