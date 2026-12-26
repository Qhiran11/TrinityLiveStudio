//! Klien WebSocket Webcast TikTok berbasis `tokio-tungstenite` (`rustls`).
//!
//! Menjaga paritas perilaku kritis `TikTokLive v7.0.1` (`ws_client.py` & `ws_connect.py`):
//! - Percent-encode seluruh `route_params` dari Sign Server sebelum digabung ke URI WS.
//! - Subprotocol `echo-protocol`, `Cookie`, dan `User-Agent`.
//! - **Tanpa WS Ping/Pong timeout** karena server TikTok tidak membalas frame ping WebSocket.
//! - Mengirim `WebcastImEnterRoomMessage` saat frame awal diterima, lalu loop `HeartBeatMessage`
//!   (`payload_type="hb"`) setiap 5–10 detik.
//! - Mengirim `ack` saat `need_ack == true` dan mendukung pembatalan bersih via `CancellationToken`.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use prost::Message;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};
use url::form_urlencoded;

use crate::error::TikTokError;
use crate::native_webcast::proto_min::{
    build_ack_frame, build_enter_room_frame, build_heartbeat_frame, decode_fetch_events,
    extract_fetch_result, ProtoMessageFetchResult, WebcastPushFrame,
};
use crate::native_webcast::signer::{format_cookie_header, SignedWebcastHandshake};
use crate::protocol_config::ProtocolConfig;
use crate::provider::TikTokEvent;

/// Membangun URI WebSocket Webcast dari respons awal Sign Server + parameter dasar protokol.
pub fn build_webcast_uri(
    initial: &ProtoMessageFetchResult,
    config: &ProtocolConfig,
    room_id: u64,
) -> Result<String, TikTokError> {
    if initial.cursor.is_empty()
        || initial.push_server.is_empty()
        || initial.route_params.is_empty()
    {
        return Err(TikTokError::MissingWebSocketRoute);
    }

    let mut merged: BTreeMap<String, String> = BTreeMap::new();

    // 1. Route params dari Sign Server wajib di-percent-encode penuh (melindungi User-Agent/spasi).
    for (k, v) in &initial.route_params {
        if !v.is_empty() {
            let encoded: String = form_urlencoded::byte_serialize(v.as_bytes()).collect();
            merged.insert(k.clone(), encoded);
        }
    }

    // 2. Base WS params (sudah pre-encoded seperti browser_version, jadi dibiarkan utuh).
    for (k, v) in &config.ws_client_params {
        merged.insert(k.clone(), v.clone());
    }

    merged.insert("room_id".to_string(), room_id.to_string());
    merged.insert(
        "compress".to_string(),
        if config.compress_ws_events {
            "gzip".to_string()
        } else {
            String::new()
        },
    );

    let query = merged
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    Ok(format!(
        "{}?{}{}",
        initial.push_server, query, config.ws_params_append_str
    ))
}

/// Membaca interval heartbeat dari header `Handshake-Options` (format cookie-style `ping-interval=10`).
fn parse_ping_interval_secs(handshake_options: Option<&str>, fallback_secs: u64) -> u64 {
    let Some(raw) = handshake_options else {
        return fallback_secs.max(1);
    };
    for part in raw.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim().eq_ignore_ascii_case("ping-interval") {
                if let Ok(parsed) = v.trim().parse::<f64>() {
                    if (1.0..=120.0).contains(&parsed) {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        return parsed.round() as u64;
                    }
                }
            }
        }
    }
    fallback_secs.max(1)
}

/// Membuka koneksi WebSocket Webcast dan mengalirkan seluruh [`TikTokEvent`] ke `tx`.
pub async fn connect_and_stream(
    unique_id: &str,
    room_id: u64,
    handshake: SignedWebcastHandshake,
    config: &ProtocolConfig,
    tx: mpsc::Sender<TikTokEvent>,
    cancel: CancellationToken,
) -> Result<(), TikTokError> {
    let uri = build_webcast_uri(&handshake.initial_response, config, room_id)?;
    debug!(uri = %uri, "Menghubungkan WebSocket Webcast TikTok");

    let mut request = uri
        .as_str()
        .into_client_request()
        .map_err(|e| TikTokError::WebSocket(format!("gagal membangun request WS: {e}")))?;

    let cookie_str = format_cookie_header(&handshake.cookies);
    if !cookie_str.is_empty() {
        let val = HeaderValue::from_str(&cookie_str)
            .map_err(|e| TikTokError::WebSocket(format!("header Cookie tidak valid: {e}")))?;
        request.headers_mut().insert("Cookie", val);
    }

    let ua_val = HeaderValue::from_str(&config.user_agent)
        .map_err(|e| TikTokError::WebSocket(format!("header User-Agent tidak valid: {e}")))?;
    request.headers_mut().insert("User-Agent", ua_val);

    if !config.ws_subprotocol.is_empty() {
        let proto_val = HeaderValue::from_str(&config.ws_subprotocol)
            .map_err(|e| TikTokError::WebSocket(format!("subprotocol WS tidak valid: {e}")))?;
        request
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", proto_val);
    }

    let (ws_stream, response) = match tokio_tungstenite::connect_async(request).await {
        Ok(pair) => pair,
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => {
            let status = resp.status().as_u16();
            let reason = resp
                .headers()
                .get("Handshake-Msg")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("alasan tidak diketahui")
                .to_string();
            return Err(TikTokError::WebcastBlocked { status, reason });
        }
        Err(e) => return Err(TikTokError::WebSocket(e.to_string())),
    };

    let ping_interval_secs = parse_ping_interval_secs(
        response
            .headers()
            .get("Handshake-Options")
            .and_then(|v| v.to_str().ok()),
        config.default_ping_interval_secs,
    );

    let (mut ws_sink, mut ws_reader) = ws_stream.split();

    // Emit ConnectEvent dan kirim im_enter_room
    let _ = tx
        .send(TikTokEvent::Connected {
            unique_id: unique_id.to_string(),
            room_id,
        })
        .await;

    let room_id_i64 = i64::try_from(room_id).unwrap_or(i64::MAX);
    let enter_frame = build_enter_room_frame(room_id_i64);
    ws_sink
        .send(WsMessage::Binary(enter_frame.encode_to_vec().into()))
        .await
        .map_err(|e| TikTokError::WebSocket(format!("gagal mengirim im_enter_room: {e}")))?;

    // Emit pesan awal (jika ada di initial_response)
    for ev in decode_fetch_events(&handshake.initial_response) {
        if tx.send(ev).await.is_err() {
            return Ok(());
        }
    }

    let mut hb_interval = tokio::time::interval(Duration::from_secs(ping_interval_secs));
    hb_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Tick pertama langsung dilewati karena kita baru saja mengirim im_enter_room
    hb_interval.tick().await;

    let mut seq_id: i64 = 1;
    let disconnect_reason: String;

    loop {
        tokio::select! {
            biased;

            () = cancel.cancelled() => {
                debug!("Sesi Webcast dibatalkan oleh pengguna");
                let _ = ws_sink.send(WsMessage::Close(None)).await;
                disconnect_reason = "Dihentikan oleh pengguna.".to_string();
                break;
            }

            _ = hb_interval.tick() => {
                let hb = build_heartbeat_frame(room_id_i64, seq_id);
                seq_id = seq_id.saturating_add(1);
                if let Err(e) = ws_sink.send(WsMessage::Binary(hb.encode_to_vec().into())).await {
                    warn!(error = %e, "Gagal mengirim heartbeat Webcast");
                    disconnect_reason = format!("Heartbeat gagal: {e}");
                    break;
                }
            }

            maybe_msg = ws_reader.next() => {
                match maybe_msg {
                    Some(Ok(WsMessage::Binary(raw))) => {
                        if let Some(stop_reason) = handle_binary_frame(
                            &raw,
                            &mut ws_sink,
                            &tx,
                        ).await? {
                            let _ = ws_sink.send(WsMessage::Close(None)).await;
                            disconnect_reason = stop_reason;
                            break;
                        }
                    }
                    Some(Ok(WsMessage::Text(text))) => {
                        if let Some(stop_reason) = handle_binary_frame(
                            text.as_bytes(),
                            &mut ws_sink,
                            &tx,
                        ).await? {
                            let _ = ws_sink.send(WsMessage::Close(None)).await;
                            disconnect_reason = stop_reason;
                            break;
                        }
                    }
                    Some(Ok(WsMessage::Close(frame))) => {
                        disconnect_reason = frame
                            .map(|f| format!("WebSocket ditutup server ({}): {}", f.code, f.reason))
                            .unwrap_or_else(|| "WebSocket ditutup oleh server.".to_string());
                        break;
                    }
                    Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_) | WsMessage::Frame(_))) => {}
                    Some(Err(e)) => {
                        disconnect_reason = format!("Koneksi WebSocket terputus: {e}");
                        break;
                    }
                    None => {
                        disconnect_reason = "Stream WebSocket berakhir.".to_string();
                        break;
                    }
                }
            }
        }
    }

    let _ = tx
        .send(TikTokEvent::Disconnected {
            reason: disconnect_reason,
        })
        .await;
    Ok(())
}

async fn handle_binary_frame<S>(
    raw: &[u8],
    ws_sink: &mut S,
    tx: &mpsc::Sender<TikTokEvent>,
) -> Result<Option<String>, TikTokError>
where
    S: SinkExt<WsMessage, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let push_frame = match WebcastPushFrame::decode(raw) {
        Ok(f) => f,
        Err(e) => {
            debug!(error = %e, len = raw.len(), "Abaikan frame non-protobuf");
            return Ok(None);
        }
    };

    // Hanya frame bertipe "msg" yang membawa stream event; hb/ack/im_enter_room_resp diabaikan
    if push_frame.payload_type != "msg" {
        debug!(
            payload_type = %push_frame.payload_type,
            len = push_frame.payload.len(),
            "Abaikan frame transport non-msg"
        );
        return Ok(None);
    }

    let fetch_result = extract_fetch_result(&push_frame)?;

    if fetch_result.need_ack {
        let ack = build_ack_frame(push_frame.log_id, &fetch_result.internal_ext);
        if let Err(e) = ws_sink
            .send(WsMessage::Binary(ack.encode_to_vec().into()))
            .await
        {
            return Err(TikTokError::WebSocket(format!("gagal mengirim ack: {e}")));
        }
    }

    for ev in decode_fetch_events(&fetch_result) {
        let ended = matches!(ev, TikTokEvent::StreamEnded);
        if tx.send(ev).await.is_err() {
            return Ok(Some("Penerima event ditutup.".to_string()));
        }
        if ended {
            return Ok(Some("Siaran TikTok LIVE telah berakhir.".to_string()));
        }
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn build_webcast_uri_percent_encodes_route_params_and_appends_version() {
        let mut route_params = HashMap::new();
        route_params.insert("user_agent".to_string(), "Mozilla/5.0 (Win)".to_string());
        route_params.insert("cursor".to_string(), "c_1".to_string());

        let initial = ProtoMessageFetchResult {
            cursor: "c_1".to_string(),
            push_server: "wss://webcast-ws.tiktok.com/webcast/im/push/v2/".to_string(),
            route_params,
            ..ProtoMessageFetchResult::default()
        };

        let cfg = ProtocolConfig::default();
        let uri = build_webcast_uri(&initial, &cfg, 7456_7890);
        assert!(uri.is_ok());
        let uri_str = uri.unwrap_or_default();
        assert!(uri_str.starts_with("wss://webcast-ws.tiktok.com/webcast/im/push/v2/?"));
        assert!(uri_str.contains("user_agent=Mozilla%2F5.0+%28Win%29"));
        assert!(uri_str.contains("room_id=74567890"));
        assert!(uri_str.contains("compress=gzip"));
        assert!(uri_str.ends_with("&version_code=270000"));
    }

    #[test]
    fn parse_ping_interval_reads_handshake_options() {
        assert_eq!(
            parse_ping_interval_secs(Some("ping-interval=10; foo=bar"), 5),
            10
        );
        assert_eq!(parse_ping_interval_secs(None, 5), 5);
        assert_eq!(parse_ping_interval_secs(Some("invalid"), 7), 7);
    }
}
