//! Klien Sign Server (EulerStream `/webcast/fetch`) untuk memperoleh payload awal
//! [`ProtoMessageFetchResult`] dan cookie sesi `X-Set-TT-Cookie`.
//!
//! Paritas langsung dengan `fetch_signed_websocket.py` & `EulerApiSdk/fetch_webcast_url.py`.

use std::collections::BTreeMap;

use reqwest::Client;
use serde_json::Value;
use tracing::debug;

use crate::error::TikTokError;
use crate::native_webcast::proto_min::{
    extract_fetch_result, ProtoMessageFetchResult, WebcastPushFrame,
};
use crate::protocol_config::ProtocolConfig;

/// Hasil handshake dari Sign Server yang siap diteruskan ke koneksi WebSocket.
#[derive(Debug, Clone)]
pub struct SignedWebcastHandshake {
    pub initial_response: ProtoMessageFetchResult,
    pub cookies: BTreeMap<String, String>,
}

/// Memanggil `GET <sign_api_url>/webcast/fetch` untuk mendapatkan URL WebSocket bertanda tangan.
pub async fn fetch_signed_webcast(
    http: &Client,
    config: &ProtocolConfig,
    room_id: u64,
) -> Result<SignedWebcastHandshake, TikTokError> {
    let url = format!(
        "{}/webcast/fetch",
        config.sign_api_url.trim_end_matches('/')
    );

    let mut req = http
        .get(&url)
        .query(&[
            ("client", config.client_name.as_str()),
            ("room_id", &room_id.to_string()),
            ("user_agent", config.user_agent.as_str()),
            ("platform", "web"),
            ("client_enter", "true"),
        ])
        .header("User-Agent", &config.sign_user_agent);

    if let Some(api_key) = config.sign_api_key.as_deref() {
        if !api_key.trim().is_empty() {
            req = req.header("X-Api-Key", api_key.trim());
        }
    }

    let resp = req.send().await?;
    let status = resp.status().as_u16();
    let headers = resp.headers().clone();
    let body = resp.bytes().await?;

    debug!(
        status,
        request_id = headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-"),
        payload_len = body.len(),
        "Respons EulerStream /webcast/fetch diterima"
    );

    if status == 429 {
        let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let msg = parsed
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Terlalu banyak koneksi dimulai (rate limit). Coba lagi beberapa saat.")
            .to_string();
        let retry_after = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        return Err(TikTokError::SignRateLimited {
            message: msg,
            retry_after_seconds: retry_after,
        });
    }

    if body.is_empty() {
        return Err(TikTokError::SignApiError {
            status,
            message: "Sign Server mengembalikan payload kosong.".to_string(),
        });
    }

    if status != 200 {
        let message = String::from_utf8_lossy(&body).into_owned();
        return Err(TikTokError::SignApiError { status, message });
    }

    let cookie_header = headers
        .get("x-set-tt-cookie")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.trim().is_empty())
        .ok_or(TikTokError::MissingSessionCookies)?;

    let mut cookies = BTreeMap::new();
    cookies.insert("tt-target-idc".to_string(), "useast1a".to_string());
    parse_cookie_header_into(cookie_header, &mut cookies);

    // Bungkus raw protobuf bytes sebagai WebcastPushFrame("msg") agar jalur dekode identik
    let synthetic_frame = WebcastPushFrame {
        log_id: -1,
        payload_type: "msg".to_string(),
        payload: body.to_vec(),
        ..WebcastPushFrame::default()
    };
    let initial_response = extract_fetch_result(&synthetic_frame)?;

    Ok(SignedWebcastHandshake {
        initial_response,
        cookies,
    })
}

/// Mengurai header `X-Set-TT-Cookie` (format `k1=v1; Path=/; HttpOnly, k2=v2` atau `k1=v1; k2=v2`).
pub fn parse_cookie_header_into(header: &str, out: &mut BTreeMap<String, String>) {
    const IGNORED_ATTRS: &[&str] = &[
        "path",
        "domain",
        "expires",
        "max-age",
        "samesite",
        "secure",
        "httponly",
        "priority",
        "partitioned",
    ];

    for segment in header.split([';', ',']) {
        let trimmed = segment.trim();
        let Some((name, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = name.trim();
        if key.is_empty() || IGNORED_ATTRS.contains(&key.to_lowercase().as_str()) {
            continue;
        }
        out.insert(key.to_string(), val.trim().to_string());
    }
}

/// Membangun string header `Cookie` untuk dikirim saat upgrade WebSocket.
pub fn format_cookie_header(cookies: &BTreeMap<String, String>) -> String {
    cookies
        .iter()
        .map(|(k, v)| format!("{k}={v};"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_x_set_tt_cookie_ignoring_attributes() {
        let mut jar = BTreeMap::new();
        parse_cookie_header_into(
            "ttwid=abc123; Path=/; Domain=.tiktok.com; HttpOnly, msToken=xyz789; SameSite=None",
            &mut jar,
        );
        assert_eq!(jar.get("ttwid").map(String::as_str), Some("abc123"));
        assert_eq!(jar.get("msToken").map(String::as_str), Some("xyz789"));
        assert!(!jar.contains_key("Path"));
        assert!(!jar.contains_key("Domain"));
    }
}
