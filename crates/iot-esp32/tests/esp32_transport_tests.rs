//! Zero-hardware integration & parity tests untuk `crates/iot-esp32`:
//! 1. USB Scanner (14 VID:PID, keyword fallback, ESP32-first sorting, hot-plug diff)
//! 2. Protocol Parser & Credential Validation (v2.0 + v3.0 Smart Hybrid)
//! 3. Mock USB Serial Client + 2-Layer USB Cut Detection (I/O error + OS Port Disappearance)
//! 4. Loopback UDP Announce + TCP Auth + Relay CRUD + Heartbeat Watchdog Cut Detection
//! 5. Unified Esp32TransportManager Smart Hybrid Auto-Failover (USB -> Wi-Fi seamless)

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iot_core::{Esp32CommMode, EventType, RelayConfig, SpamMode};
use iot_esp32::serial_client::SerialInboundMessage;
use iot_esp32::{
    diff_boards, identify_board, is_port_present_with, parse_esp32_serial_line, scan_boards_with,
    serialize_change_wifi_command, serialize_set_comm_mode_command, validate_wifi_credentials,
    ActiveTransport, Esp32Error, Esp32SerialClient, Esp32SerialEvent, Esp32TransportManager,
    Esp32WifiClient, HeartbeatConfig, HeartbeatEvent, HeartbeatHandle, LineEnding,
    RawSerialPortInfo, SerialClientConfig, SerialConnector, SerialPortEnumerator, SerialStream,
    WifiClientConfig, ANNOUNCE_TYPE, DEFAULT_AUTH_KEY, DEFAULT_DEVICE_ID,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::mpsc;

// =========================================================================
// Mock Infrastructure untuk Serial & Enumerator (Zero Hardware)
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

    fn set_ports(&self, updated: Vec<RawSerialPortInfo>) {
        let mut g = self
            .ports
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *g = updated;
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

type ResponderFn = Box<dyn Fn(&str) -> Option<String> + Send>;

struct MockSerialShared {
    rx_queue: Mutex<VecDeque<u8>>,
    tx_log: Mutex<Vec<u8>>,
    fail_reads: AtomicBool,
    fail_writes: AtomicBool,
    auto_responder: Mutex<Option<ResponderFn>>,
}

impl MockSerialShared {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            rx_queue: Mutex::new(VecDeque::new()),
            tx_log: Mutex::new(Vec::new()),
            fail_reads: AtomicBool::new(false),
            fail_writes: AtomicBool::new(false),
            auto_responder: Mutex::new(None),
        })
    }

    fn push_rx(&self, text: &str) {
        let mut q = self
            .rx_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        q.extend(text.as_bytes());
    }

    fn set_responder<F>(&self, f: F)
    where
        F: Fn(&str) -> Option<String> + Send + 'static,
    {
        let mut g = self
            .auto_responder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *g = Some(Box::new(f));
    }

    fn tx_string(&self) -> String {
        let g = self
            .tx_log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        String::from_utf8_lossy(&g).into_owned()
    }
}

struct MockSerialStream {
    shared: Arc<MockSerialShared>,
}

impl Read for MockSerialStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.shared.fail_reads.load(Ordering::Acquire) {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "Device disconnected",
            ));
        }
        let mut q = self
            .shared
            .rx_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if q.is_empty() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "no bytes yet"));
        }
        let mut count = 0;
        while count < buf.len() {
            if let Some(b) = q.pop_front() {
                buf[count] = b;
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
        if self.shared.fail_writes.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "USB cut"));
        }
        {
            let mut tx = self
                .shared
                .tx_log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            tx.extend_from_slice(buf);
        }
        let line = String::from_utf8_lossy(buf).trim().to_string();
        let reply = {
            let guard = self
                .shared
                .auto_responder
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.as_ref().and_then(|f| f(&line))
        };
        if let Some(resp) = reply {
            self.shared.push_rx(&resp);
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

fn make_port(device: &str, vid: Option<u16>, pid: Option<u16>, desc: &str) -> RawSerialPortInfo {
    RawSerialPortInfo {
        device: device.to_string(),
        description: Some(desc.to_string()),
        manufacturer: Some("Vendor".to_string()),
        vid,
        pid,
        serial_number: Some("SN001".to_string()),
        hwid: Some("USB VID:PID".to_string()),
    }
}

fn sample_relay(pin: i32) -> RelayConfig {
    RelayConfig {
        id: "valve_1".to_string(),
        name: "Valve 1".to_string(),
        note: "lokal".to_string(),
        pin,
        active_low: true,
        enabled: true,
        event: EventType::Gift,
        min_threshold: 1,
        duration_ms: 1000,
        cooldown_ms: 500,
        max_duration_ms: 3000,
        spam_mode: SpamMode::Ignore,
        max_queue: 3,
    }
}

// =========================================================================
// 1. USB Board Scanner & Hot-Plug Diffing
// =========================================================================

#[test]
fn usb_scanner_identifies_all_chips_sorts_esp32_first_and_diffs_hotplug(
) -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        (0x10C4_u16, 0xEA60_u16, "CP210x"),
        (0x1A86, 0x7523, "CH340"),
        (0x1A86, 0x55D4, "CH9102"),
        (0x303A, 0x1001, "ESP32-S3 / C3 / C6"),
        (0x303A, 0x0002, "ESP32-S2"),
        (0x303A, 0x9999, "Espressif Native USB"),
        (0x0403, 0x6001, "FT232R"),
    ];
    for (vid, pid, expected) in cases {
        let info = identify_board(&make_port("COM5", Some(vid), Some(pid), "USB"));
        assert!(info.is_esp32);
        assert!(info.board_name.contains(expected));
        assert_eq!(info.vid_pid, format!("{vid:04X}:{pid:04X}"));
        assert!(info.display_label.starts_with("COM5 — "));
    }

    // Fallback keyword
    let kw_board = identify_board(&make_port("COM9", None, None, "Silicon Labs CP2102 Bridge"));
    assert!(kw_board.is_esp32);
    assert_eq!(kw_board.vid_pid, "-");

    // Non-ESP32 generic port
    let generic = identify_board(&make_port("COM1", None, None, "Communications Port (COM1)"));
    assert!(!generic.is_esp32);

    // Sort ESP32 first
    let enumerator = MockEnumerator::new(vec![
        make_port("COM1", None, None, "Communications Port"),
        make_port("COM8", Some(0x1A86), Some(0x7523), "CH340"),
        make_port("COM3", Some(0x10C4), Some(0xEA60), "CP210x"),
    ]);
    let sorted = scan_boards_with(&enumerator)?;
    let devices: Vec<&str> = sorted.iter().map(|b| b.device.as_str()).collect();
    assert_eq!(devices, vec!["COM3", "COM8", "COM1"]);
    assert!(sorted[0].is_esp32 && sorted[1].is_esp32 && !sorted[2].is_esp32);

    assert!(is_port_present_with(&enumerator, "COM3"));
    assert!(!is_port_present_with(&enumerator, "COM99"));
    assert!(!is_port_present_with(&enumerator, ""));

    // Hot-plug diff
    let next_boards = vec![
        identify_board(&make_port("COM3", Some(0x10C4), Some(0xEA60), "CP210x")),
        identify_board(&make_port("COM12", Some(0x303A), Some(0x1001), "ESP32-S3")),
    ];
    let diff = diff_boards(&sorted, &next_boards);
    assert_eq!(diff.added.len(), 1);
    assert_eq!(diff.added[0].device, "COM12");
    assert!(diff.removed.contains(&"COM8".to_string()));
    assert!(diff.removed.contains(&"COM1".to_string()));

    Ok(())
}

// =========================================================================
// 2. Protocol Parser & Credential Validation
// =========================================================================

#[test]
fn protocol_parser_and_wifi_credentials_validation() -> Result<(), Box<dyn std::error::Error>> {
    assert!(matches!(
        parse_esp32_serial_line(r#"DEVICE_INFO:{"chip":"ESP32","ip":"192.168.1.50"}"#),
        Esp32SerialEvent::DeviceInfo(ref v) if v["ip"] == "192.168.1.50"
    ));
    assert!(matches!(
        parse_esp32_serial_line(r#"WIFI_SCAN:[{"ssid":"StudioWiFi","rssi":-45,"open":false}]"#),
        Esp32SerialEvent::WifiScan(ref list) if list.len() == 1 && list[0].ssid == "StudioWiFi"
    ));
    assert!(matches!(
        parse_esp32_serial_line("DEVICE_INFO:{bad-json"),
        Esp32SerialEvent::Log(_)
    ));
    assert!(matches!(
        parse_esp32_serial_line(r#"COMM_MODE_OK:{"mode":"USB_DIRECT","wifi_off":true}"#),
        Esp32SerialEvent::CommModeOk {
            mode: Esp32CommMode::UsbDirect,
            ..
        }
    ));
    assert!(matches!(
        parse_esp32_serial_line(r#"PONG:{"firmware":"3.0.0","free_heap":240000}"#),
        Esp32SerialEvent::PongJson(_)
    ));
    assert_eq!(
        parse_esp32_serial_line("WIFI_CONNECTED:10.0.0.5"),
        Esp32SerialEvent::WifiConnected {
            ip: "10.0.0.5".to_string()
        }
    );
    assert_eq!(
        parse_esp32_serial_line("CHANGE_WIFI_OK"),
        Esp32SerialEvent::ChangeWifiOk
    );
    assert_eq!(
        parse_esp32_serial_line("CHANGE_WIFI_FAILED:CONNECTION_FAILED"),
        Esp32SerialEvent::ChangeWifiFailed {
            reason: "CONNECTION_FAILED".to_string()
        }
    );
    assert_eq!(
        parse_esp32_serial_line("WIFI_ERROR:EMPTY_SSID"),
        Esp32SerialEvent::WifiError {
            code: "EMPTY_SSID".to_string()
        }
    );
    assert_eq!(parse_esp32_serial_line("PONG"), Esp32SerialEvent::Pong);
    assert_eq!(
        parse_esp32_serial_line("RESTARTING"),
        Esp32SerialEvent::Restarting
    );
    assert_eq!(parse_esp32_serial_line("   "), Esp32SerialEvent::Empty);

    // Wi-Fi validation parity
    assert!(validate_wifi_credentials("", "12345678").is_err());
    assert!(validate_wifi_credentials("   ", "12345678").is_err());
    assert!(validate_wifi_credentials(&"A".repeat(33), "12345678").is_err());
    assert!(validate_wifi_credentials(&"A".repeat(32), "12345678").is_ok());
    assert!(validate_wifi_credentials("Home", "1234567").is_err());
    assert!(validate_wifi_credentials("Home", "").is_ok());
    assert!(validate_wifi_credentials("Home", &"P".repeat(65)).is_err());

    let cmd = serialize_change_wifi_command("  WiFi-Trinity  ", "rahasia123")?;
    assert_eq!(
        cmd,
        r#"CHANGE_WIFI:{"ssid":"WiFi-Trinity","password":"rahasia123"}"#
    );
    assert_eq!(
        serialize_set_comm_mode_command(Esp32CommMode::UsbDirect),
        r#"SET_COMM_MODE:{"mode":"USB_DIRECT"}"#
    );

    Ok(())
}

// =========================================================================
// 3. Mock USB Serial Client + 2-Layer USB Cut Detection
// =========================================================================

#[tokio::test]
async fn usb_serial_commands_live_events_and_two_layer_cut_detection(
) -> Result<(), Box<dyn std::error::Error>> {
    let shared = MockSerialShared::new();
    shared.set_responder(|cmd| {
        if cmd == "PING" {
            Some("PONG\n".to_string())
        } else if cmd.starts_with("SET_RELAYS:") {
            Some("SET_RELAYS_OK:{\"count\":1,\"saved\":true}\n".to_string())
        } else if cmd == "GET_RELAYS" {
            Some(
                "RELAYS_CONFIG:{\"relays\":[{\"id\":\"valve_1\",\"name\":\"Valve 1\",\"pin\":16,\"active_low\":true,\"enabled\":true,\"event\":\"GIFT\",\"min_threshold\":1,\"duration_ms\":1000,\"cooldown_ms\":500,\"max_duration_ms\":3000,\"spam_mode\":\"IGNORE\",\"max_queue\":3}]}\n"
                    .to_string(),
            )
        } else if cmd.starts_with("TEST_RELAY:") {
            Some("TEST_RELAY_OK:{\"pin\":16,\"duration_ms\":1000}\n".to_string())
        } else if cmd.starts_with("TRIGGER_RELAYS:") {
            Some("TRIGGER_RELAYS_OK:{\"triggered\":1}\n".to_string())
        } else if cmd == "STOP_ALL_RELAYS" {
            Some("STOP_ALL_OK:{\"stopped\":true}\n".to_string())
        } else if cmd.starts_with("SET_COMM_MODE:") {
            Some("COMM_MODE_OK:{\"mode\":\"USB_DIRECT\",\"wifi_off\":true}\n".to_string())
        } else {
            None
        }
    });

    let enumerator = Arc::new(MockEnumerator::new(vec![make_port(
        "COM5",
        Some(0x10C4),
        Some(0xEA60),
        "CP210x",
    )]));

    let client = Esp32SerialClient::with_backends(
        SerialClientConfig {
            boot_delay: Duration::ZERO,
            read_timeout: Duration::from_millis(20),
            presence_interval: Duration::from_millis(25),
            command_timeout: Duration::from_secs(2),
        },
        Arc::new(MockConnector {
            shared: Arc::clone(&shared),
        }),
        enumerator.clone(),
    );

    let msg = client.connect("COM5", 115_200)?;
    assert!(msg.contains("COM5"));
    assert!(client.is_connected());

    // Line endings
    client.send_raw("A", LineEnding::NoLineEnding)?;
    client.send_raw("B", LineEnding::BothNlCr)?;
    assert!(shared.tx_string().contains("AB\r\n"));

    // Request-response roundtrips
    let _ = client.ping(Duration::from_secs(1)).await?;
    let set_res = client.set_relays(&[sample_relay(16)]).await?;
    assert_eq!(set_res["count"], 1);
    let relays = client.get_relays().await?;
    assert_eq!(relays.len(), 1);
    assert_eq!(relays[0].pin, 16);
    let _ = client.test_relay(16, true, 1000).await?;
    let _ = client
        .trigger_relays(&["valve_1".to_string()], 0, true)
        .await?;
    let _ = client.stop_all_relays().await?;
    let mode = client.set_comm_mode(Esp32CommMode::UsbDirect).await?;
    assert_eq!(mode, Esp32CommMode::UsbDirect);

    // Fire-and-forget TikTok LIVE events over USB Direct
    client.send_event(EventType::Gift, 199, "Sultan")?;
    client.send_trigger_relays(&["ALL".to_string()], 0, false)?;
    let tx_all = shared.tx_string();
    assert!(tx_all.contains(r#"{"type":"EVENT","event":"GIFT","value":199,"user":"Sultan"}"#));
    assert!(tx_all.contains(
        r#"{"type":"TRIGGER_RELAYS","ids":["ALL"],"duration_ms":0,"force":false,"ack":false}"#
    ));

    // Layer 2 USB Cut Detection: cabut kabel (port menghilang dari OS)
    let mut rx = client.subscribe();
    enumerator.set_ports(Vec::new());
    let cut_msg = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Ok(SerialInboundMessage::Disconnected { reason }) = rx.recv().await {
                return reason;
            }
        }
    })
    .await?;
    assert!(cut_msg.contains("COM5"));
    assert!(!client.is_connected());

    // Layer 1 USB Cut Detection: Read I/O error pada koneksi baru
    let shared_io = MockSerialShared::new();
    let enum_io = Arc::new(MockEnumerator::new(vec![make_port(
        "COM6",
        Some(0x1A86),
        Some(0x7523),
        "CH340",
    )]));
    let client_io = Esp32SerialClient::with_backends(
        SerialClientConfig {
            boot_delay: Duration::ZERO,
            read_timeout: Duration::from_millis(20),
            presence_interval: Duration::from_secs(10),
            command_timeout: Duration::from_secs(1),
        },
        Arc::new(MockConnector {
            shared: Arc::clone(&shared_io),
        }),
        enum_io,
    );
    client_io.connect("COM6", 115_200)?;
    let mut rx_io = client_io.subscribe();
    shared_io.fail_reads.store(true, Ordering::Release);
    let io_cut = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Ok(SerialInboundMessage::Disconnected { reason }) = rx_io.recv().await {
                return reason;
            }
        }
    })
    .await?;
    assert!(io_cut.contains("COM6"));
    assert!(!client_io.is_connected());

    Ok(())
}

// =========================================================================
// 4. Loopback UDP Announce + TCP Auth + Relay CRUD + Heartbeat Cut Detection
// =========================================================================

#[tokio::test]
async fn wifi_udp_announce_tcp_auth_relays_and_heartbeat_cut_detection(
) -> Result<(), Box<dyn std::error::Error>> {
    // 4A. Uji UDP Announce parser via loopback ephemeral port
    let recv_udp = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).await?;
    let recv_addr = recv_udp.local_addr()?;

    let sender_task = tokio::spawn(async move {
        let Ok(tx) = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).await else {
            return;
        };
        // Kirim paket sampah/device lain terlebih dahulu, lalu paket sah
        let _ = tx.send_to(b"bukan-json", recv_addr).await;
        let _ = tx
            .send_to(
                br#"{"type":"WRONG","device_id":"QHIRAN_TIKTOK_ESP32_01"}"#,
                recv_addr,
            )
            .await;
        let _ = tx
            .send_to(
                br#"{"type":"ESP32_ANNOUNCE_V1","device_id":"PERANGKAT_LAIN"}"#,
                recv_addr,
            )
            .await;
        let valid = serde_json::json!({
            "type": ANNOUNCE_TYPE,
            "device_id": DEFAULT_DEVICE_ID,
            "ip": "10.0.0.99",
            "tcp_port": 4999,
            "mac": "AA:BB:CC:DD:EE:FF"
        })
        .to_string();
        let _ = tx.send_to(valid.as_bytes(), recv_addr).await;
    });

    let wifi = Esp32WifiClient::new(WifiClientConfig {
        command_timeout: Duration::from_secs(2),
        auth_timeout: Duration::from_secs(2),
        ..WifiClientConfig::default()
    });
    let ann = wifi
        .receive_announcement_from_socket(
            &recv_udp,
            DEFAULT_DEVICE_ID,
            4212,
            Duration::from_secs(2),
        )
        .await?
        .ok_or("expected valid UDP announcement")?;
    sender_task.await?;
    assert_eq!(ann.ip, "127.0.0.1");
    assert_eq!(ann.port, 4999);
    assert_eq!(ann.mac.as_deref(), Some("AA:BB:CC:DD:EE:FF"));

    // 4B. Mock TCP ESP32 server: Auth + Relay CRUD + 1x PONG lalu diam (picu heartbeat cut)
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let tcp_port = listener.local_addr()?.port();
    let ping_count = Arc::new(Mutex::new(0_u32));
    let ping_count_srv = Arc::clone(&ping_count);

    let server_task = tokio::spawn(async move {
        let Ok((socket, _)) = listener.accept().await else {
            return;
        };
        let (read_half, mut write_half) = socket.into_split();
        let mut lines = BufReader::new(read_half).lines();

        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("\"type\":\"AUTH\"") {
                let ok_auth = line.contains(DEFAULT_DEVICE_ID) && line.contains(DEFAULT_AUTH_KEY);
                let resp = serde_json::json!({
                    "type": "AUTH_RESULT",
                    "success": ok_auth,
                    "device_id": DEFAULT_DEVICE_ID,
                    "message": if ok_auth { "OK" } else { "Ditolak" }
                });
                let _ = write_half.write_all(format!("{resp}\n").as_bytes()).await;
            } else if line.starts_with("SET_RELAYS:") {
                let _ = write_half
                    .write_all(b"{\"type\":\"SET_RELAYS_RESULT\",\"success\":true,\"count\":1,\"message\":\"Tersimpan\"}\n")
                    .await;
            } else if line == "GET_RELAYS" {
                let _ = write_half
                    .write_all(b"{\"type\":\"RELAYS_CONFIG\",\"relays\":[{\"id\":\"valve_1\",\"name\":\"Valve 1\",\"pin\":16,\"active_low\":true,\"enabled\":true,\"event\":\"GIFT\",\"min_threshold\":1,\"duration_ms\":1000,\"cooldown_ms\":500,\"max_duration_ms\":3000,\"spam_mode\":\"IGNORE\",\"max_queue\":3}]}\n")
                    .await;
            } else if line.starts_with("TEST_RELAY:") {
                let _ = write_half
                    .write_all(b"{\"type\":\"TEST_RELAY_RESULT\",\"success\":true,\"pin\":16,\"duration_ms\":1000,\"message\":\"Aktif\"}\n")
                    .await;
            } else if line.starts_with("TRIGGER_RELAYS:") {
                let _ = write_half
                    .write_all(b"{\"type\":\"TRIGGER_RELAYS_RESULT\",\"success\":true,\"triggered\":2,\"message\":\"2 aktif\"}\n")
                    .await;
            } else if line == "STOP_ALL_RELAYS" {
                let _ = write_half
                    .write_all(b"{\"type\":\"STOP_ALL_RESULT\",\"success\":true,\"message\":\"Stopped\"}\n")
                    .await;
            } else if line.starts_with("SET_COMM_MODE:") {
                let _ = write_half
                    .write_all(b"{\"type\":\"COMM_MODE_RESULT\",\"success\":true,\"mode\":\"HYBRID_FAILOVER\"}\n")
                    .await;
            } else if line.contains("\"type\":\"PING\"") {
                let n = {
                    let mut c = ping_count_srv
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    *c += 1;
                    *c
                };
                if n == 1 {
                    let _ = write_half
                        .write_all(b"{\"type\":\"PONG\",\"firmware\":\"3.0.0\",\"comm_mode\":\"HYBRID_FAILOVER\",\"ip\":\"127.0.0.1\",\"ssid\":\"StudioWiFi\",\"rssi\":-48,\"relay_count\":1}\n")
                        .await;
                }
                // Ping #2 dan #3 sengaja tidak dibalas -> uji Heartbeat Cut Detection (max_missed=2)!
            }
        }
    });

    wifi.connect_tcp("127.0.0.1", Some(tcp_port), None).await?;
    assert!(wifi.is_connected().await);

    let set_r = wifi.set_relays(&[sample_relay(16)]).await?;
    assert_eq!(set_r["count"], 1);
    let got_r = wifi.get_relays().await?;
    assert_eq!(got_r[0].pin, 16);
    let _ = wifi.test_relay(16, true, 1000).await?;
    let _ = wifi
        .trigger_relays(&["valve_1".to_string()], 0, true)
        .await?;
    let _ = wifi.stop_all_relays().await?;
    let applied_mode = wifi.set_comm_mode(Esp32CommMode::HybridFailover).await?;
    assert_eq!(applied_mode, Esp32CommMode::HybridFailover);

    // Jalankan Heartbeat Watchdog: 1 PONG sukses (Telemetry), lalu 2 timeout -> CutDetected!
    let (hb_tx, mut hb_rx) = mpsc::channel(16);
    let hb = HeartbeatHandle::start_wifi(
        wifi.clone(),
        HeartbeatConfig {
            interval: Duration::from_millis(20),
            timeout: Duration::from_millis(60),
            max_missed: 2,
        },
        hb_tx,
    );

    let ev1 = tokio::time::timeout(Duration::from_secs(2), hb_rx.recv())
        .await?
        .ok_or("expected telemetry event")?;
    assert!(matches!(
        ev1,
        HeartbeatEvent::Telemetry(ref t) if t.rssi == Some(-48) && t.firmware.as_deref() == Some("3.0.0")
    ));

    let ev2 = tokio::time::timeout(Duration::from_secs(2), hb_rx.recv())
        .await?
        .ok_or("expected cut detected event")?;
    assert!(matches!(ev2, HeartbeatEvent::CutDetected { .. }));
    assert!(!wifi.is_connected().await);

    hb.stop().await;
    server_task.abort();
    Ok(())
}

// =========================================================================
// 5. Unified Esp32TransportManager — Smart Hybrid Auto-Failover (ADR-005)
// =========================================================================

#[tokio::test]
async fn hybrid_transport_automatically_fails_over_from_usb_to_wifi_without_dropping_live(
) -> Result<(), Box<dyn std::error::Error>> {
    // Setup Mock USB Serial
    let shared_usb = MockSerialShared::new();
    let enumerator = Arc::new(MockEnumerator::new(vec![make_port(
        "COM5",
        Some(0x10C4),
        Some(0xEA60),
        "CP210x",
    )]));
    let usb = Arc::new(Esp32SerialClient::with_backends(
        SerialClientConfig {
            boot_delay: Duration::ZERO,
            read_timeout: Duration::from_millis(20),
            presence_interval: Duration::from_millis(20),
            command_timeout: Duration::from_secs(1),
        },
        Arc::new(MockConnector {
            shared: Arc::clone(&shared_usb),
        }),
        enumerator.clone(),
    ));
    usb.connect("COM5", 115_200)?;

    // Setup Mock TCP Wi-Fi cadangan
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let tcp_port = listener.local_addr()?.port();
    let received_tcp_lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let received_tcp_srv = Arc::clone(&received_tcp_lines);

    let tcp_srv = tokio::spawn(async move {
        let Ok((socket, _)) = listener.accept().await else {
            return;
        };
        let (r, mut w) = socket.into_split();
        let mut lines = BufReader::new(r).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.contains("\"type\":\"AUTH\"") {
                let _ = w
                    .write_all(
                        format!(
                            "{{\"type\":\"AUTH_RESULT\",\"success\":true,\"device_id\":\"{DEFAULT_DEVICE_ID}\"}}\n"
                        )
                        .as_bytes(),
                    )
                    .await;
            } else {
                received_tcp_srv
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(line);
            }
        }
    });

    let wifi = Esp32WifiClient::new(WifiClientConfig::default());
    wifi.connect_tcp("127.0.0.1", Some(tcp_port), None).await?;

    let manager = Esp32TransportManager::new(Esp32CommMode::HybridFailover, usb, wifi);
    assert_eq!(manager.active_transport().await, ActiveTransport::UsbDirect);

    // Event #1: USB masih hidup -> otomatis lewat USB Direct!
    let route1 = manager.send_event(EventType::Gift, 100, "Budi").await?;
    assert_eq!(route1, ActiveTransport::UsbDirect);
    assert!(shared_usb.tx_string().contains("\"value\":100"));

    // Simulasikan kabel USB dicabut / write gagal mendadak saat LIVE berlangsung!
    shared_usb.fail_writes.store(true, Ordering::Release);
    enumerator.set_ports(Vec::new());

    // Event #2: langsung failover mulus ke Wi-Fi TCP tanpa error!
    let route2 = manager
        .send_trigger_relays(&["valve_2".to_string(), "valve_3".to_string()], 0, false)
        .await?;
    assert_eq!(route2, ActiveTransport::WifiTcp);

    // Beri jeda singkat agar server loopback membaca baris TCP
    tokio::time::sleep(Duration::from_millis(40)).await;
    let tcp_log = received_tcp_lines
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(tcp_log.iter().any(|l| l.contains("\"valve_2\"")));

    manager.disconnect_all().await;
    tcp_srv.abort();
    Ok(())
}
