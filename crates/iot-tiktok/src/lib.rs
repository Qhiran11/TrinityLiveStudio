//! # `iot-tiktok` — 100% Pure Rust TikTok LIVE Webcast Provider
//!
//! Crate ini mengisolasi seluruh komunikasi protokol TikTok LIVE (HTTP discovery,
//! EulerStream handshake, WebSocket gzip + dekode Protobuf v3 minimal) di balik
//! trait [`TikTokLiveProvider`], tanpa bergantung pada runtime Python maupun PyO3.

pub mod error;
pub mod native_webcast;
pub mod protocol_config;
pub mod provider;

pub use error::TikTokError;
pub use native_webcast::NativeWebcastProvider;
pub use protocol_config::ProtocolConfig;
pub use provider::{extract_username, TikTokEvent, TikTokLiveProvider};
