//! # `iot-esp32` — Unified Smart Hybrid Transport ESP32 *(Engineered by QHIRAN)*
//!
//! Implementasi penuh arsitektur **ADR-005 (Smart Hybrid FreeRTOS)** yang kompatibel mundur
//! dengan firmware `ArduinoTiktokLive v2.0.0` sekaligus membuka penuh fitur `v3.0`:
//! - [`usb_scanner`]: Pemindai board USB-Serial (14 pasangan VID:PID + 10 keyword fallback + hot-plug diffing)
//! - [`protocol_parser`]: Parser respons serial & pembuat perintah compact JSON v2.0 / v3.0
//! - [`serial_client`]: Klien USB Serial non-blocking + 2-layer USB Cut Detection (I/O + OS port presence)
//! - [`wifi_client`]: Klien Wi-Fi mDNS → UDP Broadcast 4210 → TCP 4212 + Auth compact JSON
//! - [`heartbeat`]: Watchdog `PING`/`PONG` asinkron dengan deteksi pemutusan (`MAX_MISSED_HEARTBEATS = 2`)
//! - [`transport`]: [`Esp32TransportManager`] terpadu (`USB_DIRECT`, `WIFI_ONLY`, `HYBRID_FAILOVER`)

pub mod error;
pub mod heartbeat;
pub mod protocol_parser;
pub mod serial_client;
pub mod transport;
pub mod usb_scanner;
pub mod wifi_client;

pub use error::Esp32Error;
pub use heartbeat::{HeartbeatConfig, HeartbeatEvent, HeartbeatHandle};
pub use protocol_parser::{
    parse_esp32_serial_line, serialize_change_wifi_command, serialize_live_event_command,
    serialize_set_comm_mode_command, serialize_tcp_trigger_relays_command,
    validate_wifi_credentials, Esp32SerialEvent, LineEnding, WifiNetworkInfo,
};
pub use serial_client::{
    Esp32SerialClient, SerialClientConfig, SerialConnector, SerialStream, SystemSerialConnector,
    UsbTelemetry,
};
pub use transport::{ActiveTransport, Esp32TransportManager, TransportStatusSnapshot};
pub use usb_scanner::{
    classify_usb_chip, diff_boards, identify_board, is_port_present_with, scan_boards,
    scan_boards_with, BoardInfo, BoardScanDiff, RawSerialPortInfo, SerialPortEnumerator,
    SystemSerialPortEnumerator, ESP32_DESCRIPTION_KEYWORDS, KNOWN_USB_CHIPS,
};
pub use wifi_client::{
    AnnouncementInfo, Esp32Telemetry, Esp32WifiClient, WifiClientConfig, ANNOUNCE_TYPE,
    DEFAULT_ANNOUNCE_PORT, DEFAULT_AUTH_KEY, DEFAULT_DEVICE_ID, DEFAULT_MDNS_HOSTNAME,
    DEFAULT_TCP_PORT,
};
