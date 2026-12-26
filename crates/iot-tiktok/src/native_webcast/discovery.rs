//! HTTP Discovery untuk cek status LIVE (`is_live`) dan resolusi `room_id`.
//!
//! Paritas langsung dengan `fetch_is_live.py`, `fetch_room_id_api.py`, dan
//! `fetch_room_id_live_html.py` pada `TikTokLive v7.0.1`.

use reqwest::Client;
use serde_json::Value;
use tracing::debug;

use crate::error::TikTokError;
use crate::protocol_config::ProtocolConfig;

const SIGI_START_MARKER: &str = r#"<script id="SIGI_STATE" type="application/json">"#;
const SIGI_END_MARKER: &str = "</script>";

/// Mengambil payload JSON dari `GET /api-live/user/room/?uniqueId=...&sourceType=54`.
pub async fn fetch_user_room_data(
    http: &Client,
    config: &ProtocolConfig,
    unique_id: &str,
) -> Result<Value, TikTokError> {
    let url = format!(
        "{}/api-live/user/room/",
        config.tiktok_app_url.trim_end_matches('/')
    );
    let mut query: Vec<(&str, String)> = config
        .web_client_params
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    query.push(("uniqueId", unique_id.to_string()));
    query.push(("sourceType", "54".to_string()));

    let resp = http
        .get(&url)
        .query(&query)
        .header(
            "Referer",
            format!("{}/@{unique_id}/live", config.tiktok_app_url),
        )
        .send()
        .await?;

    let json: Value = resp.json().await?;
    if json.get("message").and_then(Value::as_str) == Some("user_not_found") {
        return Err(TikTokError::UserNotFound(unique_id.to_string()));
    }

    Ok(json)
}

/// Memeriksa apakah pengguna sedang LIVE berdasarkan `unique_id` (paritas `fetch_is_live_unique_id`).
pub async fn fetch_is_live_by_unique_id(
    http: &Client,
    config: &ProtocolConfig,
    unique_id: &str,
) -> Result<bool, TikTokError> {
    let json = fetch_user_room_data(http, config, unique_id).await?;
    let status = json
        .pointer("/data/liveRoom/status")
        .and_then(Value::as_i64)
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "field data.liveRoom.status tidak ditemukan pada respons TikTok".to_string(),
        })?;

    // Status 4 = offline; nilai lain (biasanya 2) = sedang LIVE.
    Ok(status != 4)
}

/// Memeriksa status alive satu atau lebih `room_id` lewat `/webcast/room/check_alive/`.
pub async fn fetch_is_live_room_ids(
    http: &Client,
    config: &ProtocolConfig,
    room_ids: &[u64],
) -> Result<Vec<bool>, TikTokError> {
    if room_ids.is_empty() {
        return Ok(Vec::new());
    }
    let joined = room_ids
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let url = format!(
        "{}/room/check_alive/",
        config.tiktok_webcast_url.trim_end_matches('/')
    );
    let mut query: Vec<(&str, String)> = config
        .web_client_params
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    query.push(("room_ids", joined));

    let resp = http.get(&url).query(&query).send().await?;
    let json: Value = resp.json().await?;
    let entries = json.get("data").and_then(Value::as_array).ok_or_else(|| {
        TikTokError::RoomIdParseFailed {
            unique_id: room_ids[0].to_string(),
            reason: "respons check_alive tidak memuat array data".to_string(),
        }
    })?;

    Ok(entries
        .iter()
        .map(|item| item.get("alive").and_then(Value::as_bool).unwrap_or(false))
        .collect())
}

/// Mengekstrak `room_id` dari halaman HTML `https://www.tiktok.com/@<unique_id>/live`.
pub async fn fetch_room_id_from_html(
    http: &Client,
    config: &ProtocolConfig,
    unique_id: &str,
) -> Result<u64, TikTokError> {
    let url = format!(
        "{}/@{unique_id}/live",
        config.tiktok_app_url.trim_end_matches('/')
    );
    let html = http.get(&url).send().await?.text().await?;
    parse_room_id_from_sigi_html(&html, unique_id)
}

/// Parser murni tag `<script id="SIGI_STATE">` dari HTML halaman LIVE TikTok.
pub fn parse_room_id_from_sigi_html(html: &str, unique_id: &str) -> Result<u64, TikTokError> {
    let start_idx = html
        .find(SIGI_START_MARKER)
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "tag SIGI_STATE tidak ditemukan (kemungkinan diblokir/captcha TikTok)"
                .to_string(),
        })?
        + SIGI_START_MARKER.len();

    let tail = &html[start_idx..];
    let end_idx = tail
        .find(SIGI_END_MARKER)
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "tag penutup </script> SIGI_STATE tidak ditemukan".to_string(),
        })?;

    let sigi_json: Value =
        serde_json::from_str(&tail[..end_idx]).map_err(|e| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: format!("gagal parse JSON SIGI_STATE: {e}"),
        })?;

    if sigi_json.get("LiveRoom").is_none() || sigi_json["LiveRoom"].is_null() {
        return Err(TikTokError::UserNotFound(unique_id.to_string()));
    }

    let user_obj = sigi_json
        .pointer("/LiveRoom/liveRoomUserInfo/user")
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "LiveRoom.liveRoomUserInfo.user tidak ditemukan".to_string(),
        })?;

    if user_obj.get("status").and_then(Value::as_i64) == Some(4) {
        return Err(TikTokError::UserOffline(unique_id.to_string()));
    }

    let room_id_str = user_obj
        .get("roomId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "field roomId kosong pada SIGI_STATE".to_string(),
        })?;

    room_id_str
        .parse::<u64>()
        .map_err(|e| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: format!("roomId bukan angka valid ({room_id_str}): {e}"),
        })
}

/// Mengambil `room_id` lewat fallback API `/api-live/user/room/`.
pub async fn fetch_room_id_from_api(
    http: &Client,
    config: &ProtocolConfig,
    unique_id: &str,
) -> Result<u64, TikTokError> {
    let json = fetch_user_room_data(http, config, unique_id).await?;
    if json
        .pointer("/data/liveRoom/status")
        .and_then(Value::as_i64)
        == Some(4)
    {
        return Err(TikTokError::UserOffline(unique_id.to_string()));
    }

    let room_id_str = json
        .pointer("/data/user/roomId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: "field data.user.roomId tidak ditemukan pada API TikTok".to_string(),
        })?;

    room_id_str
        .parse::<u64>()
        .map_err(|e| TikTokError::RoomIdParseFailed {
            unique_id: unique_id.to_string(),
            reason: format!("roomId API bukan angka valid ({room_id_str}): {e}"),
        })
}

/// Resolusi `room_id` 2-tahap persis `TikTokLiveClient.start()`: HTML `SIGI_STATE` -> fallback API.
pub async fn resolve_room_id(
    http: &Client,
    config: &ProtocolConfig,
    unique_id: &str,
) -> Result<u64, TikTokError> {
    match fetch_room_id_from_html(http, config, unique_id).await {
        Ok(id) => Ok(id),
        Err(TikTokError::UserOffline(u)) => Err(TikTokError::UserOffline(u)),
        Err(html_err) => {
            debug!(
                unique_id,
                error = %html_err,
                "HTML SIGI_STATE gagal; beralih ke fallback /api-live/user/room/"
            );
            fetch_room_id_from_api(http, config, unique_id).await
        }
    }
}
