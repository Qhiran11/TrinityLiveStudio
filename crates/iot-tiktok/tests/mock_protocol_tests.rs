//! Integration tests end-to-end (zero-internet) untuk `NativeWebcastProvider`.
//!
//! Memverifikasi:
//! 1. HTTP discovery (`is_live`, `SIGI_STATE` HTML, fallback `/api-live/user/room/`, `check_alive`).
//! 2. EulerStream `/webcast/fetch` handshake, `X-Set-TT-Cookie`, dan HTTP 429 rate-limit.
//! 3. WebSocket Webcast end-to-end: `im_enter_room`, frame gzipped 6 event, balasan `ack`, dan `StreamEnded`.

use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

use flate2::write::GzEncoder;
use flate2::Compression;
use futures_util::{SinkExt, StreamExt};
use iot_tiktok::native_webcast::proto_min::{
    BaseProtoMessage, CommonMessageData, ProtoGift, ProtoMessageFetchResult, ProtoText, ProtoUser,
    PushHeader, WebcastChatMessage, WebcastControlMessage, WebcastGiftMessage,
    WebcastImEnterRoomMessage, WebcastLikeMessage, WebcastPushFrame, WebcastSocialMessage,
};
use iot_tiktok::{
    NativeWebcastProvider, ProtocolConfig, TikTokError, TikTokEvent, TikTokLiveProvider,
};
use prost::Message;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn gzip_bytes(raw: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(raw)?;
    enc.finish()
}

fn mock_config(base_http_url: &str) -> ProtocolConfig {
    ProtocolConfig {
        tiktok_app_url: base_http_url.to_string(),
        tiktok_webcast_url: format!("{base_http_url}/webcast"),
        sign_api_url: base_http_url.to_string(),
        sign_api_key: Some("test-api-key".to_string()),
        default_ping_interval_secs: 60,
        http_timeout_secs: 5,
        ..ProtocolConfig::default()
    }
}

#[tokio::test]
async fn is_live_returns_true_false_and_user_not_found() -> Result<(), Box<dyn std::error::Error>> {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api-live/user/room/"))
        .respond_with(|req: &wiremock::Request| {
            let unique_id = req
                .url
                .query_pairs()
                .find(|(k, _)| k == "uniqueId")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();

            match unique_id.as_str() {
                "live_host" => ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "message": "success",
                    "data": { "user": { "roomId": "778899" }, "liveRoom": { "status": 2 } }
                })),
                "offline_host" => ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "message": "success",
                    "data": { "user": { "roomId": "112233" }, "liveRoom": { "status": 4 } }
                })),
                _ => ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "message": "user_not_found"
                })),
            }
        })
        .mount(&server)
        .await;

    let provider = NativeWebcastProvider::new(mock_config(&server.uri()))?;

    assert!(provider.is_live("@live_host").await?);
    assert!(
        !provider
            .is_live("https://www.tiktok.com/@offline_host/live")
            .await?
    );

    let err = provider.is_live("ghost_account").await;
    assert!(matches!(err, Err(TikTokError::UserNotFound(ref u)) if u == "ghost_account"));

    // Cek paralel beberapa streamer sekaligus
    let batch = provider
        .check_many_live(&["live_host".to_string(), "offline_host".to_string()])
        .await;
    assert_eq!(batch.len(), 2);
    assert!(matches!(batch[0], (ref n, Ok(true)) if n == "live_host"));
    assert!(matches!(batch[1], (ref n, Ok(false)) if n == "offline_host"));

    Ok(())
}

#[tokio::test]
async fn sign_server_429_maps_to_sign_rate_limited_error() -> Result<(), Box<dyn std::error::Error>>
{
    let server = MockServer::start().await;

    let sigi_html = r#"<html><script id="SIGI_STATE" type="application/json">{"LiveRoom":{"liveRoomUserInfo":{"user":{"uniqueId":"trinity_live","roomId":"900123","status":2}}}}</script></html>"#;

    Mock::given(method("GET"))
        .and(path("/@trinity_live/live"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sigi_html))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/webcast/room/check_alive/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{ "alive": true }]
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/webcast/fetch"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "30")
                .set_body_json(serde_json::json!({ "message": "Too many sign requests" })),
        )
        .mount(&server)
        .await;

    let provider = NativeWebcastProvider::new(mock_config(&server.uri()))?;
    let (tx, _rx) = mpsc::channel(16);
    let err = provider
        .connect("@trinity_live", tx, CancellationToken::new())
        .await;

    assert!(matches!(
        err,
        Err(TikTokError::SignRateLimited {
            retry_after_seconds: Some(30),
            ..
        })
    ));

    Ok(())
}

#[tokio::test]
async fn full_end_to_end_discovery_handshake_websocket_ack_and_events(
) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Jalankan local mock WebSocket Webcast server
    let ws_listener = TcpListener::bind("127.0.0.1:0").await?;
    let ws_addr = ws_listener.local_addr()?;
    let ws_url = format!("ws://{ws_addr}/webcast/im/push/v2/");

    let ws_task: tokio::task::JoinHandle<Result<(bool, bool), String>> = tokio::spawn(async move {
        let (stream, _) = ws_listener
            .accept()
            .await
            .map_err(|e| format!("accept failed: {e}"))?;
        let mut ws = tokio_tungstenite::accept_hdr_async(
            stream,
            |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
             mut resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
                if let Some(proto) = req.headers().get("Sec-WebSocket-Protocol") {
                    resp.headers_mut()
                        .insert("Sec-WebSocket-Protocol", proto.clone());
                }
                if let Ok(opts) =
                    tokio_tungstenite::tungstenite::http::HeaderValue::from_str("ping-interval=10")
                {
                    resp.headers_mut().insert("Handshake-Options", opts);
                }
                Ok(resp)
            },
        )
        .await
        .map_err(|e| format!("ws handshake failed: {e}"))?;

        // Client wajib mengirim frame im_enter_room pertama kali
        let first_frame = ws
            .next()
            .await
            .ok_or_else(|| "no enter_room frame".to_string())?
            .map_err(|e| format!("read enter_room failed: {e}"))?;
        let mut saw_enter_room = false;
        if let WsMessage::Binary(raw) = first_frame {
            let pf = WebcastPushFrame::decode(raw.as_ref())
                .map_err(|e| format!("decode enter push frame failed: {e}"))?;
            if pf.payload_type == "im_enter_room" {
                let enter = WebcastImEnterRoomMessage::decode(pf.payload.as_slice())
                    .map_err(|e| format!("decode enter msg failed: {e}"))?;
                saw_enter_room = enter.room_id == 555_001 && enter.identity == "audience";
            }
        }

        // Kirim 1 batch frame gzipped berisi Chat + Like + Gift + Follow + Share + StreamEnded (need_ack=true)
        let batch = ProtoMessageFetchResult {
            messages: vec![
                BaseProtoMessage {
                    method: "WebcastChatMessage".to_string(),
                    payload: WebcastChatMessage {
                        common: None,
                        user: Some(ProtoUser {
                            id: 1,
                            nickname: "Viewer1".to_string(),
                            display_id: "viewer1".to_string(),
                        }),
                        content: "Halo Trinity!".to_string(),
                    }
                    .encode_to_vec(),
                    msg_id: 10,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastLikeMessage".to_string(),
                    payload: WebcastLikeMessage {
                        common: None,
                        count: 25,
                        total: 100,
                        user: Some(ProtoUser {
                            id: 2,
                            nickname: "Tapper".to_string(),
                            display_id: "tapper".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 11,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: WebcastGiftMessage {
                        common: None,
                        gift_id: 7001,
                        repeat_count: 3,
                        combo_count: 3,
                        user: Some(ProtoUser {
                            id: 3,
                            nickname: "Sultan".to_string(),
                            display_id: "sultan".to_string(),
                        }),
                        repeat_end: 1,
                        group_id: 88,
                        gift: Some(ProtoGift {
                            id: 7001,
                            combo: true,
                            gift_type: 1,
                            diamond_count: 199,
                            name: "Sunglasses".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 12,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastSocialMessage".to_string(),
                    payload: WebcastSocialMessage {
                        common: Some(CommonMessageData {
                            method: "WebcastSocialMessage".to_string(),
                            msg_id: 13,
                            room_id: 555_001,
                            display_text: Some(ProtoText {
                                key: "pm_main_follow_message_viewer_2".to_string(),
                                default_pattern: String::new(),
                            }),
                        }),
                        user: Some(ProtoUser {
                            id: 4,
                            nickname: "FansBaru".to_string(),
                            display_id: "fansbaru".to_string(),
                        }),
                        share_type: 0,
                        action: 1,
                    }
                    .encode_to_vec(),
                    msg_id: 13,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastSocialMessage".to_string(),
                    payload: WebcastSocialMessage {
                        common: Some(CommonMessageData {
                            method: "WebcastSocialMessage".to_string(),
                            msg_id: 14,
                            room_id: 555_001,
                            display_text: Some(ProtoText {
                                key: "pm_mt_guidance_viewer_3_share".to_string(),
                                default_pattern: String::new(),
                            }),
                        }),
                        user: Some(ProtoUser {
                            id: 5,
                            nickname: "Sharer".to_string(),
                            display_id: "sharer".to_string(),
                        }),
                        share_type: 1,
                        action: 3,
                    }
                    .encode_to_vec(),
                    msg_id: 14,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastControlMessage".to_string(),
                    payload: WebcastControlMessage {
                        common: None,
                        action: 3,
                    }
                    .encode_to_vec(),
                    msg_id: 15,
                    msg_type: 1,
                },
            ],
            cursor: "next_cursor".to_string(),
            internal_ext: "ack_token_999".to_string(),
            need_ack: true,
            ..ProtoMessageFetchResult::default()
        };

        let gz = gzip_bytes(&batch.encode_to_vec()).map_err(|e| e.to_string())?;
        let push = WebcastPushFrame {
            log_id: 4242,
            headers: vec![PushHeader {
                key: "compress_type".to_string(),
                value: "gzip".to_string(),
            }],
            payload_type: "msg".to_string(),
            payload: gz,
            ..WebcastPushFrame::default()
        };
        ws.send(WsMessage::Binary(push.encode_to_vec().into()))
            .await
            .map_err(|e| format!("send push failed: {e}"))?;

        // Client wajib membalas frame ack dengan log_id=4242 dan payload="ack_token_999"
        let ack_msg = tokio::time::timeout(Duration::from_secs(3), ws.next())
            .await
            .map_err(|_| "timeout waiting ack".to_string())?
            .ok_or_else(|| "no ack frame".to_string())?
            .map_err(|e| format!("read ack failed: {e}"))?;

        let mut saw_valid_ack = false;
        if let WsMessage::Binary(raw) = ack_msg {
            let ack_pf = WebcastPushFrame::decode(raw.as_ref())
                .map_err(|e| format!("decode ack failed: {e}"))?;
            saw_valid_ack = ack_pf.payload_type == "ack"
                && ack_pf.log_id == 4242
                && ack_pf.payload == b"ack_token_999";
        }

        Ok((saw_enter_room, saw_valid_ack))
    });

    // 2. Jalankan mock HTTP server untuk Discovery & EulerStream /webcast/fetch
    let http_server = MockServer::start().await;

    // Sengaja kembalikan HTML tanpa SIGI_STATE agar menguji jalur fallback API /api-live/user/room/
    Mock::given(method("GET"))
        .and(path("/@trinity_agency/live"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>no sigi</html>"))
        .mount(&http_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api-live/user/room/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "message": "success",
            "data": { "user": { "roomId": "555001" }, "liveRoom": { "status": 2 } }
        })))
        .mount(&http_server)
        .await;

    Mock::given(method("GET"))
        .and(path("/webcast/room/check_alive/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{ "alive": true }]
        })))
        .mount(&http_server)
        .await;

    let mut route_params = HashMap::new();
    route_params.insert("cursor".to_string(), "init_cursor".to_string());
    route_params.insert("internal_ext".to_string(), "init_ext".to_string());

    let initial_fetch = ProtoMessageFetchResult {
        cursor: "init_cursor".to_string(),
        push_server: ws_url,
        route_params,
        is_first: true,
        ..ProtoMessageFetchResult::default()
    };

    Mock::given(method("GET"))
        .and(path("/webcast/fetch"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Set-TT-Cookie", "ttwid=mock_ttwid; Path=/; HttpOnly")
                .set_body_bytes(initial_fetch.encode_to_vec()),
        )
        .mount(&http_server)
        .await;

    // 3. Jalankan NativeWebcastProvider::connect end-to-end
    let provider = NativeWebcastProvider::new(mock_config(&http_server.uri()))?;
    let (tx, mut rx) = mpsc::channel(64);

    provider
        .connect("@trinity_agency", tx, CancellationToken::new())
        .await?;

    let mut received = Vec::new();
    while let Some(ev) = rx.recv().await {
        received.push(ev);
    }

    let (saw_enter_room, saw_valid_ack) = ws_task.await??;
    assert!(
        saw_enter_room,
        "Client harus mengirim im_enter_room dengan room_id=555001"
    );
    assert!(
        saw_valid_ack,
        "Client harus membalas frame ack sesuai log_id & internal_ext"
    );

    assert_eq!(received.len(), 8);
    assert_eq!(
        received[0],
        TikTokEvent::Connected {
            unique_id: "trinity_agency".to_string(),
            room_id: 555_001,
        }
    );
    assert_eq!(
        received[1],
        TikTokEvent::Comment {
            user: "Viewer1".to_string(),
            comment: "Halo Trinity!".to_string(),
        }
    );
    assert_eq!(
        received[2],
        TikTokEvent::Like {
            user: "Tapper".to_string(),
            count: 25,
        }
    );
    assert_eq!(
        received[3],
        TikTokEvent::Gift {
            user: "Sultan".to_string(),
            gift_id: 7001,
            gift_name: "Sunglasses".to_string(),
            diamond_count: 199,
            repeat_count: 3,
            streaking: false,
            group_id: 88,
        }
    );
    assert_eq!(
        received[4],
        TikTokEvent::Follow {
            user: "FansBaru".to_string(),
        }
    );
    assert_eq!(
        received[5],
        TikTokEvent::Share {
            user: "Sharer".to_string(),
        }
    );
    assert_eq!(received[6], TikTokEvent::StreamEnded);
    assert!(matches!(received[7], TikTokEvent::Disconnected { .. }));

    Ok(())
}

#[tokio::test]
async fn ws_connect_falls_back_cleanly_when_server_omits_subprotocol_header(
) -> Result<(), Box<dyn std::error::Error>> {
    // Simulasi perilaku nyata server TikTok Webcast: menerima upgrade 101 TANPA Sec-WebSocket-Protocol.
    let ws_listener = TcpListener::bind("127.0.0.1:0").await?;
    let ws_addr = ws_listener.local_addr()?;
    let ws_url = format!("ws://{ws_addr}/webcast/im/push/v2/");

    let ws_task: tokio::task::JoinHandle<Result<(), String>> = tokio::spawn(async move {
        // Koneksi pertama (dengan echo-protocol) akan dibatalkan client setelah 101 tanpa subprotocol,
        // lalu client langsung mencoba ulang koneksi kedua tanpa header subprotocol.
        for attempt in 0..2 {
            let (stream, _) = ws_listener
                .accept()
                .await
                .map_err(|e| format!("accept {attempt} failed: {e}"))?;
            let Ok(mut ws) = tokio_tungstenite::accept_async(stream).await else {
                continue;
            };
            let Some(Ok(_enter)) = ws.next().await else {
                continue;
            };

            let end_batch = ProtoMessageFetchResult {
                messages: vec![BaseProtoMessage {
                    method: "WebcastControlMessage".to_string(),
                    payload: WebcastControlMessage {
                        common: None,
                        action: 3,
                    }
                    .encode_to_vec(),
                    msg_id: 99,
                    msg_type: 1,
                }],
                ..ProtoMessageFetchResult::default()
            };
            let push = WebcastPushFrame {
                log_id: 77,
                payload_type: "msg".to_string(),
                payload: end_batch.encode_to_vec(),
                ..WebcastPushFrame::default()
            };
            let _ = ws
                .send(WsMessage::Binary(push.encode_to_vec().into()))
                .await;
            return Ok(());
        }
        Err("client tidak berhasil terhubung setelah fallback".to_string())
    });

    let http_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/@real_tik/live"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"<html><script id="SIGI_STATE" type="application/json">{"LiveRoom":{"liveRoomUserInfo":{"user":{"uniqueId":"real_tik","roomId":"888001","status":2}}}}</script></html>"#,
        ))
        .mount(&http_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/webcast/room/check_alive/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [{ "alive": true }]
        })))
        .mount(&http_server)
        .await;

    let mut route_params = HashMap::new();
    route_params.insert("cursor".to_string(), "c1".to_string());
    let initial_fetch = ProtoMessageFetchResult {
        cursor: "c1".to_string(),
        push_server: ws_url,
        route_params,
        is_first: true,
        ..ProtoMessageFetchResult::default()
    };
    Mock::given(method("GET"))
        .and(path("/webcast/fetch"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Set-TT-Cookie", "ttwid=mock_ttwid; Path=/")
                .set_body_bytes(initial_fetch.encode_to_vec()),
        )
        .mount(&http_server)
        .await;

    // Paksa ws_subprotocol = "echo-protocol" untuk menguji fallback otomatis!
    let mut cfg = mock_config(&http_server.uri());
    cfg.ws_subprotocol = "echo-protocol".to_string();

    let provider = NativeWebcastProvider::new(cfg)?;
    let (tx, mut rx) = mpsc::channel(16);
    provider
        .connect("@real_tik", tx, CancellationToken::new())
        .await?;

    let mut saw_connected = false;
    let mut saw_ended = false;
    while let Some(ev) = rx.recv().await {
        match ev {
            TikTokEvent::Connected {
                room_id: 888_001, ..
            } => saw_connected = true,
            TikTokEvent::StreamEnded => saw_ended = true,
            _ => {}
        }
    }

    ws_task.await??;
    assert!(saw_connected, "Harus menerima Connected setelah fallback");
    assert!(saw_ended, "Harus menerima StreamEnded setelah fallback");
    Ok(())
}
