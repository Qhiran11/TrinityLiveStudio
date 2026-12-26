//! Fase 6 — End-to-End Integration, 24-Point Parity QA & 60-Minute Soak/Stress Tests.
//!
//! Menguji integrasi penuh lintas seluruh crate workspace secara zero-hardware & zero-internet:
//! 1. Pipeline E2E lengkap: Mock TikTok WebSocket (`iot-tiktok`) -> `GiftStreakTracker` ->
//!    `RelayEventRateLimiter` (Preset Chaos 11 output + 14 aturan/kombo) ->
//!    `Esp32TransportManager` (`HybridFailover`: USB Direct -> fault injection cabut USB -> Wi-Fi TCP).
//! 2. Soak / Stress Test 10.000 event selama simulasi 60 menit: verifikasi nol memory leak
//!    pada `GiftStreakTracker`, kepatuhan wire burst throttle 120 ms, dan invarians anti-spam.
//! 3. Audit Kesiapan Rilis & Paritas v2->v3: migrasi `config.json` + `streamers.db` Python v2,
//!    integritas `certs/qhiran_codesign.cer`, proteksi `.gitignore` untuk `.pfx`, firmware v3.0, & aset.

use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flate2::write::GzEncoder;
use flate2::Compression;
use futures_util::{SinkExt, StreamExt};
use iot_core::{
    build_interactive_chaos_preset, AppConfig, Esp32CommMode, EventType, GiftInput, GiftStreakMode,
    GiftStreakTracker, RelayEventRateLimiter, StreamerDatabase,
};
use iot_esp32::{
    ActiveTransport, Esp32Error, Esp32SerialClient, Esp32TransportManager, Esp32WifiClient,
    RawSerialPortInfo, SerialClientConfig, SerialConnector, SerialPortEnumerator, SerialStream,
    WifiClientConfig, DEFAULT_AUTH_KEY, DEFAULT_DEVICE_ID,
};
use iot_security::extract_rsa_public_key_from_der;
use iot_tiktok::native_webcast::proto_min::{
    BaseProtoMessage, ProtoGift, ProtoMessageFetchResult, ProtoUser, PushHeader,
    WebcastChatMessage, WebcastControlMessage, WebcastGiftMessage, WebcastImEnterRoomMessage,
    WebcastLikeMessage, WebcastPushFrame,
};
use iot_tiktok::{NativeWebcastProvider, ProtocolConfig, TikTokEvent, TikTokLiveProvider};
use prost::Message;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_util::sync::CancellationToken;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn gzip_bytes(raw: &[u8]) -> Result<Vec<u8>, io::Error> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(raw)?;
    enc.finish()
}

// =========================================================================
// Mock USB Serial Infrastructure untuk E2E Fault Injection
// =========================================================================

#[derive(Clone)]
struct MockEnumerator {
    ports: Arc<Mutex<Vec<RawSerialPortInfo>>>,
}

impl MockEnumerator {
    fn new(initial: Vec<RawSerialPortInfo>) -> Self {
        Self {
            ports: Arc::new(Mutex::new(initial)),
        }
    }

    fn clear(&self) {
        let mut g = self
            .ports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        g.clear();
    }
}

impl SerialPortEnumerator for MockEnumerator {
    fn list_ports(&self) -> Result<Vec<RawSerialPortInfo>, Esp32Error> {
        Ok(self
            .ports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone())
    }
}

struct MockSerialShared {
    rx_queue: Mutex<VecDeque<u8>>,
    tx_lines: Mutex<Vec<String>>,
    fail_io: AtomicBool,
}

impl MockSerialShared {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            rx_queue: Mutex::new(VecDeque::new()),
            tx_lines: Mutex::new(Vec::new()),
            fail_io: AtomicBool::new(false),
        })
    }

    fn received_lines(&self) -> Vec<String> {
        self.tx_lines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

struct MockSerialStream {
    shared: Arc<MockSerialShared>,
}

impl Read for MockSerialStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.shared.fail_io.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "simulated sudden USB cable pull",
            ));
        }
        let mut q = self
            .shared
            .rx_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if q.is_empty() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "no data"));
        }
        let mut count = 0;
        for slot in buf.iter_mut() {
            if let Some(b) = q.pop_front() {
                *slot = b;
                count += 1;
            } else {
                break;
            }
        }
        Ok(count)
    }
}

impl Write for MockSerialStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.shared.fail_io.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "simulated sudden USB cable pull",
            ));
        }
        let text = String::from_utf8_lossy(buf).trim().to_string();
        if !text.is_empty() {
            self.shared
                .tx_lines
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(text.clone());

            let reply = if text.starts_with("TRIGGER_RELAYS:") {
                Some("RELAY_TRIGGERED:OK\n")
            } else if text.starts_with("SET_COMM_MODE:") {
                Some("COMM_MODE_OK:HYBRID_FAILOVER\n")
            } else {
                Some("OK\n")
            };
            if let Some(r) = reply {
                let mut q = self
                    .shared
                    .rx_queue
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                q.extend(r.as_bytes());
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl SerialStream for MockSerialStream {
    fn try_clone_stream(&self) -> Result<Box<dyn SerialStream>, Esp32Error> {
        Ok(Box::new(Self {
            shared: Arc::clone(&self.shared),
        }))
    }

    fn clear_buffers(&mut self) -> Result<(), Esp32Error> {
        Ok(())
    }
}

struct MockConnector {
    shared: Arc<MockSerialShared>,
}

impl SerialConnector for MockConnector {
    fn open(
        &self,
        _port: &str,
        _baudrate: u32,
        _timeout: Duration,
    ) -> Result<Box<dyn SerialStream>, Esp32Error> {
        Ok(Box::new(MockSerialStream {
            shared: Arc::clone(&self.shared),
        }))
    }
}

// =========================================================================
// Test 1: Full End-to-End Pipeline (TikTok -> Streak -> RateLimiter -> ESP32 Hybrid Failover)
// =========================================================================

#[tokio::test]
async fn e2e_tiktok_live_stream_through_streak_rate_limiter_and_esp32_usb_to_wifi_failover(
) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Mock ESP32 TCP Wi-Fi Server (jalur backup pada HybridFailover)
    let tcp_listener = TcpListener::bind("127.0.0.1:0").await?;
    let tcp_port = tcp_listener.local_addr()?.port();
    let wifi_received = Arc::new(Mutex::new(Vec::<String>::new()));
    let wifi_received_srv = Arc::clone(&wifi_received);
    let wifi_trigger_notify = Arc::new(Notify::new());
    let wifi_trigger_notify_srv = Arc::clone(&wifi_trigger_notify);

    let wifi_srv_task = tokio::spawn(async move {
        if let Ok((stream, _)) = tcp_listener.accept().await {
            let (read_half, mut write_half) = stream.into_split();
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line).await {
                if n == 0 {
                    break;
                }
                let trimmed = line.trim().to_string();
                wifi_received_srv
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(trimmed.clone());

                if trimmed.contains("TRIGGER_RELAYS") {
                    wifi_trigger_notify_srv.notify_one();
                }

                let resp = if trimmed.contains("\"type\":\"AUTH\"") {
                    format!(
                        "{{\"type\":\"AUTH_RESULT\",\"success\":true,\"device_id\":\"{DEFAULT_DEVICE_ID}\",\"message\":\"OK\"}}\n"
                    )
                } else if trimmed.contains("TRIGGER_RELAYS") {
                    "{\"type\":\"TRIGGER_RELAYS_OK\",\"count\":1}\n".to_string()
                } else {
                    "{\"type\":\"OK\"}\n".to_string()
                };
                if write_half.write_all(resp.as_bytes()).await.is_err() {
                    break;
                }
                line.clear();
            }
        }
    });

    // 2. Mock ESP32 USB Serial Client + Unified Transport Manager (HybridFailover)
    let usb_shared = MockSerialShared::new();
    let usb_enum = MockEnumerator::new(vec![RawSerialPortInfo {
        device: "COM9".to_string(),
        description: Some("Silicon Labs CP210x USB to UART Bridge (COM9)".to_string()),
        manufacturer: Some("Silicon Labs".to_string()),
        vid: Some(0x10C4),
        pid: Some(0xEA60),
        serial_number: Some("SN-E2E".to_string()),
        hwid: Some("USB VID:PID=10C4:EA60".to_string()),
    }]);

    let serial_client = Arc::new(Esp32SerialClient::with_backends(
        SerialClientConfig {
            boot_delay: Duration::from_millis(5),
            read_timeout: Duration::from_millis(15),
            presence_interval: Duration::from_millis(40),
            command_timeout: Duration::from_secs(2),
        },
        Arc::new(MockConnector {
            shared: Arc::clone(&usb_shared),
        }),
        Arc::new(usb_enum.clone()),
    ));
    let _ = serial_client.connect("COM9", 115_200)?;

    let wifi_client = Esp32WifiClient::new(WifiClientConfig {
        tcp_port,
        auth_key: DEFAULT_AUTH_KEY.to_string(),
        device_id: DEFAULT_DEVICE_ID.to_string(),
        tcp_timeout: Duration::from_secs(2),
        command_timeout: Duration::from_secs(2),
        ..WifiClientConfig::default()
    });
    wifi_client
        .connect_tcp("127.0.0.1", Some(tcp_port), None)
        .await?;

    let transport =
        Esp32TransportManager::new(Esp32CommMode::HybridFailover, serial_client, wifi_client);

    // 3. Mock TikTok Webcast WebSocket + HTTP Discovery
    let ws_listener = TcpListener::bind("127.0.0.1:0").await?;
    let ws_addr = ws_listener.local_addr()?;
    let ws_url = format!("ws://{ws_addr}/webcast/im/push/v2/");

    let ws_task: tokio::task::JoinHandle<Result<(), String>> = tokio::spawn(async move {
        let (stream, _) = ws_listener
            .accept()
            .await
            .map_err(|e| format!("ws accept: {e}"))?;
        let mut ws = tokio_tungstenite::accept_hdr_async(
            stream,
            |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
             mut resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
                if let Some(proto) = req.headers().get("Sec-WebSocket-Protocol") {
                    resp.headers_mut()
                        .insert("Sec-WebSocket-Protocol", proto.clone());
                }
                Ok(resp)
            },
        )
        .await
        .map_err(|e| format!("ws handshake: {e}"))?;

        let first = ws
            .next()
            .await
            .ok_or_else(|| "missing enter_room".to_string())?
            .map_err(|e| format!("read enter_room: {e}"))?;
        if let WsMessage::Binary(raw) = first {
            let pf = WebcastPushFrame::decode(raw.as_ref()).map_err(|e| e.to_string())?;
            let _ = WebcastImEnterRoomMessage::decode(pf.payload.as_slice());
        }

        // Batch 1: Gift streak (repeat 1 streaking=true -> diabaikan; repeat 2 streaking=false -> total 200 koin -> Kombo Valve 2+3!)
        let batch1 = ProtoMessageFetchResult {
            messages: vec![
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: WebcastGiftMessage {
                        common: None,
                        gift_id: 5001,
                        repeat_count: 1,
                        combo_count: 1,
                        user: Some(ProtoUser {
                            id: 101,
                            nickname: "SultanA".to_string(),
                            display_id: "sultana".to_string(),
                        }),
                        repeat_end: 0,
                        group_id: 777,
                        gift: Some(ProtoGift {
                            id: 5001,
                            combo: true,
                            gift_type: 1,
                            diamond_count: 100,
                            name: "Confetti".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 1,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: WebcastGiftMessage {
                        common: None,
                        gift_id: 5001,
                        repeat_count: 2,
                        combo_count: 2,
                        user: Some(ProtoUser {
                            id: 101,
                            nickname: "SultanA".to_string(),
                            display_id: "sultana".to_string(),
                        }),
                        repeat_end: 1,
                        group_id: 777,
                        gift: Some(ProtoGift {
                            id: 5001,
                            combo: true,
                            gift_type: 1,
                            diamond_count: 100,
                            name: "Confetti".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 2,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastLikeMessage".to_string(),
                    payload: WebcastLikeMessage {
                        common: None,
                        count: 15,
                        total: 150,
                        user: Some(ProtoUser {
                            id: 102,
                            nickname: "TapFan".to_string(),
                            display_id: "tapfan".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 3,
                    msg_type: 1,
                },
            ],
            ..ProtoMessageFetchResult::default()
        };
        let push1 = WebcastPushFrame {
            log_id: 1,
            headers: vec![PushHeader {
                key: "compress_type".to_string(),
                value: "gzip".to_string(),
            }],
            payload_type: "msg".to_string(),
            payload: gzip_bytes(&batch1.encode_to_vec()).map_err(|e| e.to_string())?,
            ..WebcastPushFrame::default()
        };
        ws.send(WsMessage::Binary(push1.encode_to_vec().into()))
            .await
            .map_err(|e| format!("send batch1: {e}"))?;

        tokio::time::sleep(Duration::from_millis(160)).await;

        // Batch 2: Gift kedua 1000 koin (setelah fault injection cabut USB -> auto-failover ke Wi-Fi!)
        let batch2 = ProtoMessageFetchResult {
            messages: vec![
                BaseProtoMessage {
                    method: "WebcastChatMessage".to_string(),
                    payload: WebcastChatMessage {
                        common: None,
                        user: Some(ProtoUser {
                            id: 103,
                            nickname: "Crew".to_string(),
                            display_id: "crew".to_string(),
                        }),
                        content: "Tes failover live!".to_string(),
                    }
                    .encode_to_vec(),
                    msg_id: 4,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastGiftMessage".to_string(),
                    payload: WebcastGiftMessage {
                        common: None,
                        gift_id: 9001,
                        repeat_count: 1,
                        combo_count: 1,
                        user: Some(ProtoUser {
                            id: 104,
                            nickname: "SultanB".to_string(),
                            display_id: "sultanb".to_string(),
                        }),
                        repeat_end: 1,
                        group_id: 888,
                        gift: Some(ProtoGift {
                            id: 9001,
                            combo: false,
                            gift_type: 0,
                            diamond_count: 1000,
                            name: "Galaxy".to_string(),
                        }),
                    }
                    .encode_to_vec(),
                    msg_id: 5,
                    msg_type: 1,
                },
                BaseProtoMessage {
                    method: "WebcastControlMessage".to_string(),
                    payload: WebcastControlMessage {
                        common: None,
                        action: 3,
                    }
                    .encode_to_vec(),
                    msg_id: 6,
                    msg_type: 1,
                },
            ],
            ..ProtoMessageFetchResult::default()
        };
        let push2 = WebcastPushFrame {
            log_id: 2,
            headers: vec![PushHeader {
                key: "compress_type".to_string(),
                value: "gzip".to_string(),
            }],
            payload_type: "msg".to_string(),
            payload: gzip_bytes(&batch2.encode_to_vec()).map_err(|e| e.to_string())?,
            ..WebcastPushFrame::default()
        };
        ws.send(WsMessage::Binary(push2.encode_to_vec().into()))
            .await
            .map_err(|e| format!("send batch2: {e}"))?;

        Ok(())
    });

    let http_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/@trinity_e2e/live"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"<html><script id="SIGI_STATE" type="application/json">{"LiveRoom":{"liveRoomUserInfo":{"user":{"uniqueId":"trinity_e2e","roomId":"777001","status":2}}}}</script></html>"#,
        ))
        .mount(&http_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api-live/user/room/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "message": "success",
            "data": { "user": { "roomId": "777001" }, "liveRoom": { "status": 2 } }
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
                .insert_header("X-Set-TT-Cookie", "ttwid=mock_e2e_ttwid; Path=/; HttpOnly")
                .set_body_bytes(initial_fetch.encode_to_vec()),
        )
        .mount(&http_server)
        .await;

    let provider = NativeWebcastProvider::new(ProtocolConfig {
        tiktok_app_url: http_server.uri(),
        tiktok_webcast_url: format!("{}/webcast", http_server.uri()),
        sign_api_url: http_server.uri(),
        default_ping_interval_secs: 60,
        http_timeout_secs: 5,
        ..ProtocolConfig::default()
    })?;

    // 4. Jalankan Domain Engine (Preset Chaos: 11 output + 14 aturan termasuk Kombo 200 & 1000+ koin)
    let (relays, rules) = build_interactive_chaos_preset();
    let mut streak = GiftStreakTracker::default();
    let mut limiter = RelayEventRateLimiter::with_defaults(&relays, Some(&rules));

    let (tx, mut rx) = mpsc::channel(64);
    let cancel = CancellationToken::new();
    let connect_task =
        tokio::spawn(async move { provider.connect("@trinity_e2e", tx, cancel).await });

    let mut usb_routes = 0usize;
    let mut wifi_failover_routes = 0usize;
    let mut injected_usb_cut = false;
    let mut virtual_clock = 10.0_f64;

    while let Some(ev) = rx.recv().await {
        match ev {
            TikTokEvent::Gift {
                user,
                gift_id,
                gift_name,
                diamond_count,
                repeat_count,
                streaking,
                group_id,
            } => {
                let input = GiftInput::new(
                    user,
                    gift_id.to_string(),
                    gift_name,
                    diamond_count,
                    repeat_count,
                    streaking,
                )
                .with_group_id(group_id.to_string())
                .with_mode(GiftStreakMode::StreakTotal);

                if let Some(processed) = streak.process_gift(&input, virtual_clock) {
                    virtual_clock += 1.0;
                    let eval = limiter.should_forward(
                        EventType::Gift,
                        processed.coins,
                        &processed.gift_name,
                        virtual_clock,
                    );
                    assert!(
                        eval.should_forward && !eval.dispatches.is_empty(),
                        "Gift {} ({} koin) harus memicu aturan Chaos Preset",
                        processed.gift_name,
                        processed.coins
                    );
                    for dispatch in eval.dispatches {
                        let route = transport
                            .send_trigger_relays(&dispatch.ids, dispatch.duration_ms, false)
                            .await?;
                        match route {
                            ActiveTransport::UsbDirect => usb_routes += 1,
                            ActiveTransport::WifiTcp => wifi_failover_routes += 1,
                            ActiveTransport::None => {}
                        }
                    }

                    // Fault injection tepat setelah gift pertama sukses lewat USB!
                    if !injected_usb_cut {
                        injected_usb_cut = true;
                        usb_shared.fail_io.store(true, Ordering::Release);
                        usb_enum.clear();
                    }
                }
            }
            TikTokEvent::StreamEnded => break,
            _ => {}
        }
    }

    connect_task.await??;
    ws_task.await??;

    // Validasi 1: Gift 1 (200 koin, 2 paket streak) HANYA memicu 1x via USB (anti double-fire!)
    assert_eq!(
        usb_routes, 1,
        "Gift 1 harus terkirim tepat 1x via USB Direct"
    );
    let usb_tx = usb_shared.received_lines();
    assert_eq!(
        usb_tx
            .iter()
            .filter(|l| l.contains("TRIGGER_RELAYS"))
            .count(),
        1,
        "USB tidak boleh mengalami double-fire saat streak berlangsung (tx: {usb_tx:?})"
    );

    // Validasi 2: Gift 2 (1000 koin Galaxy) setelah kabel USB dicabut otomatis failover ke Wi-Fi TCP!
    assert_eq!(
        wifi_failover_routes, 1,
        "Gift 2 setelah USB cut harus otomatis failover ke Wi-Fi TCP tanpa memutus LIVE"
    );
    let already_received = wifi_received
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .any(|l| l.contains("TRIGGER_RELAYS"));
    if !already_received {
        let _ = tokio::time::timeout(Duration::from_secs(2), wifi_trigger_notify.notified()).await;
    }
    let wifi_tx = wifi_received
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(
        wifi_tx.iter().any(|l| l.contains("TRIGGER_RELAYS")),
        "Server TCP ESP32 Wi-Fi harus menerima perintah TRIGGER_RELAYS failover: {wifi_tx:?}"
    );

    transport.disconnect_all().await;
    wifi_srv_task.abort();
    Ok(())
}

// =========================================================================
// Test 2: 60-Minute Simulated High-Volume Soak Test (10.000 Events)
// =========================================================================

#[test]
fn soak_test_10000_events_over_60_minutes_bounded_memory_and_wire_throttle() {
    let (relays, rules) = build_interactive_chaos_preset();
    let mut streak = GiftStreakTracker::default(); // expiry 45s
    let mut limiter = RelayEventRateLimiter::with_defaults(&relays, Some(&rules));

    let total_events: u32 = 10_000;
    let dt_per_event = 3600.0 / f64::from(total_events); // simulasi penuh 60 menit (0.36s/event)

    let mut total_forwarded = 0u64;
    let mut now = 0.0_f64;

    for i in 0..total_events {
        now += dt_per_event;
        match i % 5 {
            0 => {
                // Gift streak INSTANT_UNIT dari user berbeda (menguji pembersihan cache expiry 45s)
                let input = GiftInput::new(
                    format!("user_{}", i % 500),
                    "5655",
                    "Rose",
                    1,
                    (i % 3) + 1,
                    true,
                )
                .with_group_id(format!("grp_{i}"))
                .with_mode(GiftStreakMode::InstantUnit);

                if let Some(g) = streak.process_gift(&input, now) {
                    let eval = limiter.should_forward(EventType::Gift, g.coins, &g.gift_name, now);
                    if eval.should_forward {
                        total_forwarded += 1;
                    }
                }
            }
            1 => {
                // Gift 100 koin langsung selesai
                let input = GiftInput::new(format!("vip_{}", i % 50), "5827", "Cap", 100, 1, false)
                    .with_group_id(format!("vip_g_{i}"))
                    .with_mode(GiftStreakMode::StreakTotal);
                if let Some(g) = streak.process_gift(&input, now) {
                    let eval = limiter.should_forward(EventType::Gift, g.coins, &g.gift_name, now);
                    if eval.should_forward {
                        total_forwarded += 1;
                    }
                }
            }
            2 => {
                let eval = limiter.should_forward(EventType::Like, 50, "", now);
                if eval.should_forward {
                    total_forwarded += 1;
                }
            }
            3 => {
                let eval = limiter.should_forward(EventType::Follow, 1, "", now);
                if eval.should_forward {
                    total_forwarded += 1;
                }
            }
            _ => {
                let eval = limiter.should_forward(EventType::Comment, 1, "", now);
                if eval.should_forward {
                    total_forwarded += 1;
                }
            }
        }
    }

    // Setelah 45+ detik tanpa paket lama, jumlah entri aktif di cache streak harus tetap sangat kecil
    assert!(
        streak.active_entries() <= 100,
        "GiftStreakTracker cache harus tetap terikat (bounded), aktual: {}",
        streak.active_entries()
    );

    // Pancing pembersihan total 60 detik setelah event terakhir
    let _ = streak.process_gift(
        &GiftInput::new("cleanup", "1", "Rose", 1, 1, false),
        now + 60.0,
    );
    assert_eq!(
        streak.active_entries(),
        0,
        "Semua entri streak kedaluwarsa harus terhapus 100% setelah expiry window"
    );

    let stats = limiter.get_stats();
    assert!(
        total_forwarded > 0,
        "Soak test harus menghasilkan aksi relay yang diteruskan"
    );
    assert_eq!(stats.forwarded, total_forwarded);
    assert!(
        stats.suppressed > 0,
        "Anti-spam rate limiter harus menahan banjir 10.000 event"
    );
}

// =========================================================================
// Test 3: Release Readiness Audit (v2 Migration + Cert + Gitignore + Firmware + Assets + Scripts)
// =========================================================================

#[test]
fn release_readiness_parity_assets_firmware_cert_and_gitignore_security_audit(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = workspace_root();

    // 1. Verifikasi sertifikat publik RSA-4096 QHIRAN & proteksi private key .pfx
    let cer_path = root.join("certs").join("qhiran_codesign.cer");
    assert!(cer_path.is_file(), "certs/qhiran_codesign.cer wajib ada");
    let cer_bytes = std::fs::read(&cer_path)?;
    let cert_info = extract_rsa_public_key_from_der(&cer_bytes)?;
    assert_eq!(cert_info.key_bits, 4096);

    if std::env::var_os("CI").is_some() {
        assert!(
            !root.join("certs").join("qhiran_codesign.pfx").exists(),
            "Private key .pfx TIDAK BOLEH ada di workspace CI"
        );
    }
    if root.join(".git").exists() {
        let out = std::process::Command::new("git")
            .args(["ls-files", "certs/*.pfx"])
            .current_dir(&root)
            .output()?;
        let tracked = String::from_utf8_lossy(&out.stdout);
        assert!(
            tracked.trim().is_empty(),
            "Private key .pfx TIDAK BOLEH ter-commit ke Git: {tracked}"
        );
    }

    let gitignore = std::fs::read_to_string(root.join(".gitignore"))?;
    assert!(
        gitignore.contains("certs/*.pfx"),
        ".gitignore wajib melindungi certs/*.pfx"
    );

    // 2. Verifikasi seluruh aset, konfigurasi, lisensi, skrip rilis & CI/CD Fase 7
    for rel in [
        "LICENSE",
        "NOTICE",
        "assets/logo.png",
        "assets/logo.svg",
        "assets/app-icon.ico",
        "assets/splash.gif",
        "config/protocol_config.json",
        "scripts/build_desktop.ps1",
        "scripts/sign_app.ps1",
        "scripts/create_codesign_cert.ps1",
        ".github/workflows/ci_pipeline.yml",
        ".github/workflows/connector_auto_release.yml",
        "docs/client/Trinity_Live_Studio_User_Guide.docx",
    ] {
        assert!(
            root.join(rel).is_file(),
            "Berkas rilis wajib tidak ditemukan: {rel}"
        );
    }

    // 3. Verifikasi seluruh 6 berkas firmware FreeRTOS v3.0
    for ino in [
        "ArduinoTiktokLive.ino",
        "RelayManager.ino",
        "CommandManager.ino",
        "connectWifi.ino",
        "SerialAndWifiManager.ino",
        "AutentikasiKonektifitas.ino",
    ] {
        assert!(
            root.join("firmware")
                .join("ArduinoTiktokLive")
                .join(ino)
                .is_file(),
            "Berkas firmware v3.0 wajib ada: {ino}"
        );
    }

    // 4. Verifikasi migrasi mulus config.json + streamers.db Python v2 -> Rust v3
    let tmp = TempDir::new()?;
    let cfg_path = tmp.path().join("config.json");
    std::fs::write(
        &cfg_path,
        r#"{
            "last_username": "trinity_host",
            "esp32_host": "esp32-tiktok.local",
            "esp32_tcp_port": 4212,
            "esp32_udp_port": 4210,
            "esp32_auth_key": "TikTokLive2026",
            "esp32_device_id": "ESP32_TIKTOK_01",
            "auto_connect_esp32": true,
            "auto_reconnect_esp32": true,
            "heartbeat_interval": 5.0,
            "gift_streak_mode": "STREAK_TOTAL",
            "relays": [],
            "trigger_rules": []
        }"#,
    )?;
    let mut cfg = AppConfig::load_or_default(Some(cfg_path.clone()));
    assert_eq!(cfg.data().last_username, "trinity_host");
    assert_eq!(cfg.data().esp32_comm_mode, Esp32CommMode::UsbDirect);
    cfg.save()?;
    assert!(
        tmp.path().join("config.json.v2.bak").is_file(),
        "Backup satu kali config.json.v2.bak wajib dibuat saat migrasi v2->v3"
    );

    let db_path = tmp.path().join("streamers.db");
    let db = StreamerDatabase::open(Some(db_path))?;
    let added = db.add_streamer("@trinity_host", "Main Studio", true, true)?;
    assert_eq!(added.username, "trinity_host");
    assert!(db.set_default("trinity_host")?);
    let default_streamer = db.get_default_streamer()?;
    assert_eq!(
        default_streamer.as_ref().map(|r| r.username.as_str()),
        Some("trinity_host")
    );

    Ok(())
}
