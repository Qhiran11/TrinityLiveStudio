//! Klien Wi-Fi TCP asinkron untuk ESP32 (mDNS → UDP Broadcast 4210 → TCP 4212 + Auth compact JSON).
//!
//! 100% kompatibel mundur dengan `ArduinoTiktokLive v2.0.0` dan mendukung ekstensi `v3.0`.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;

use iot_core::{
    serialize_set_relays_command, serialize_test_relay_command, serialize_trigger_relays_command,
    Esp32CommMode, EventType, RelayConfig,
};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, SockAddr, SockRef, Socket, Type};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Mutex;
use tracing::{debug, info, warn};

use crate::error::Esp32Error;
use crate::protocol_parser::{
    serialize_live_event_command, serialize_set_comm_mode_command,
    serialize_tcp_trigger_relays_command,
};

pub const DEFAULT_ANNOUNCE_PORT: u16 = 4210;
pub const DEFAULT_TCP_PORT: u16 = 4212;
pub const DEFAULT_DEVICE_ID: &str = "QHIRAN_TIKTOK_ESP32_01";
pub const DEFAULT_MDNS_HOSTNAME: &str = "qhiran-tiktok-esp32.local";
pub const DEFAULT_AUTH_KEY: &str = "QHIRAN_TIKTOK_LOCAL_2026";
pub const ANNOUNCE_TYPE: &str = "ESP32_ANNOUNCE_V1";

const MAX_STANDARD_JSON_LINE: usize = 4_096;
const MAX_RELAYS_JSON_LINE: usize = 16_384;

/// Parameter identitas, port, dan timeout untuk [`Esp32WifiClient`].
#[derive(Debug, Clone)]
pub struct WifiClientConfig {
    pub device_id: String,
    pub mdns_hostname: String,
    pub auth_key: String,
    pub announce_port: u16,
    pub tcp_port: u16,
    pub mdns_timeout: Duration,
    pub announce_timeout: Duration,
    pub tcp_timeout: Duration,
    pub auth_timeout: Duration,
    pub command_timeout: Duration,
}

impl Default for WifiClientConfig {
    fn default() -> Self {
        Self {
            device_id: DEFAULT_DEVICE_ID.to_string(),
            mdns_hostname: DEFAULT_MDNS_HOSTNAME.to_string(),
            auth_key: DEFAULT_AUTH_KEY.to_string(),
            announce_port: DEFAULT_ANNOUNCE_PORT,
            tcp_port: DEFAULT_TCP_PORT,
            mdns_timeout: Duration::from_secs(1),
            announce_timeout: Duration::from_secs(5),
            tcp_timeout: Duration::from_secs(2),
            auth_timeout: Duration::from_secs(3),
            command_timeout: Duration::from_secs(3),
        }
    }
}

/// Informasi perangkat hasil paket UDP Broadcast `ESP32_ANNOUNCE_V1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnouncementInfo {
    pub ip: String,
    pub port: u16,
    pub mac: Option<String>,
}

/// Snapshot telemetri koneksi Wi-Fi TCP ESP32.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Esp32Telemetry {
    pub connected: bool,
    pub status: String,
    pub ip: Option<String>,
    pub mac: Option<String>,
    pub ssid: Option<String>,
    pub rssi: Option<i32>,
    pub firmware: Option<String>,
    pub comm_mode: Option<Esp32CommMode>,
    pub relay_count: Option<u64>,
}

impl Default for Esp32Telemetry {
    fn default() -> Self {
        Self {
            connected: false,
            status: "Tidak terhubung".to_string(),
            ip: None,
            mac: None,
            ssid: None,
            rssi: None,
            firmware: None,
            comm_mode: None,
            relay_count: None,
        }
    }
}

/// Klien jaringan asinkron ESP32 (mDNS, UDP 4210, TCP 4212, Auth, Heartbeat, Relay CRUD).
#[derive(Clone)]
pub struct Esp32WifiClient {
    config: Arc<Mutex<WifiClientConfig>>,
    stream: Arc<Mutex<Option<TcpStream>>>,
    telemetry: Arc<Mutex<Esp32Telemetry>>,
}

impl Esp32WifiClient {
    pub fn new(config: WifiClientConfig) -> Self {
        Self {
            config: Arc::new(Mutex::new(config)),
            stream: Arc::new(Mutex::new(None)),
            telemetry: Arc::new(Mutex::new(Esp32Telemetry::default())),
        }
    }

    pub async fn configure(&self, new_config: WifiClientConfig) {
        let mut cfg = self.config.lock().await;
        *cfg = new_config;
    }

    pub async fn config_snapshot(&self) -> WifiClientConfig {
        self.config.lock().await.clone()
    }

    pub async fn is_connected(&self) -> bool {
        self.stream.lock().await.is_some()
    }

    pub async fn telemetry(&self) -> Esp32Telemetry {
        self.telemetry.lock().await.clone()
    }

    async fn set_status(&self, status: &str) {
        let mut t = self.telemetry.lock().await;
        t.status = status.to_string();
    }

    // =====================================================
    // DISCOVERY TAHAP 1: mDNS (OS lookup + mdns-sd fallback)
    // =====================================================

    pub async fn resolve_mdns(&self) -> Option<String> {
        let cfg = self.config_snapshot().await;
        let hostname = cfg.mdns_hostname.trim().to_string();
        if hostname.is_empty() {
            return None;
        }
        debug!(hostname = %hostname, "Mencari ESP32 via mDNS");

        // Jalur 1a: OS resolver cepat (Windows 10/11 Bonjour/mDNS bawaan)
        let host_port = format!("{hostname}:{}", cfg.tcp_port);
        if let Ok(Ok(mut addrs)) =
            tokio::time::timeout(cfg.mdns_timeout, tokio::net::lookup_host(host_port)).await
        {
            if let Some(ip) = addrs.find_map(|a| match a {
                SocketAddr::V4(v4) => Some(v4.ip().to_string()),
                SocketAddr::V6(_) => None,
            }) {
                info!(ip = %ip, "ESP32 ditemukan via OS mDNS");
                return Some(ip);
            }
        }

        // Jalur 1b: Pure-Rust mdns-sd browse `_tiktok-esp32._tcp.local.`
        let device_id = cfg.device_id.clone();
        let timeout = cfg.mdns_timeout;
        let mdns_res = tokio::task::spawn_blocking(move || {
            let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
                return None;
            };
            let Ok(receiver) = daemon.browse("_tiktok-esp32._tcp.local.") else {
                let _ = daemon.shutdown();
                return None;
            };

            let deadline = std::time::Instant::now() + timeout;
            let mut found_ip = None;
            while std::time::Instant::now() < deadline {
                let wait = deadline.saturating_duration_since(std::time::Instant::now());
                match receiver.recv_timeout(wait) {
                    Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) => {
                        let id_match = info
                            .get_property_val_str("device_id")
                            .map_or(true, |val| val == device_id);
                        if id_match {
                            if let Some(ip) = info.get_addresses_v4().into_iter().next() {
                                found_ip = Some(ip.to_string());
                                break;
                            }
                        }
                    }
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
            let _ = daemon.shutdown();
            found_ip
        })
        .await;

        mdns_res.ok().flatten()
    }

    // =====================================================
    // DISCOVERY TAHAP 2: UDP ACTIVE ANNOUNCE (Port 4210)
    // =====================================================

    pub async fn wait_for_announcement(&self) -> Result<Option<AnnouncementInfo>, Esp32Error> {
        let cfg = self.config_snapshot().await;
        self.wait_for_announcement_on_port(cfg.announce_port, cfg.announce_timeout)
            .await
    }

    /// Menunggu paket UDP `ESP32_ANNOUNCE_V1` pada port tertentu (memudahkan test dengan port ephemeral).
    pub async fn wait_for_announcement_on_port(
        &self,
        announce_port: u16,
        timeout: Duration,
    ) -> Result<Option<AnnouncementInfo>, Esp32Error> {
        let cfg = self.config_snapshot().await;

        let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        sock.set_reuse_address(true)?;
        sock.set_nonblocking(true)?;
        let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, announce_port);
        sock.bind(&SockAddr::from(bind_addr))?;

        let std_udp: std::net::UdpSocket = sock.into();
        let udp = UdpSocket::from_std(std_udp)?;
        self.receive_announcement_from_socket(&udp, &cfg.device_id, cfg.tcp_port, timeout)
            .await
    }

    /// Membaca paket pengumuman dari [`UdpSocket`] yang sudah ter-bind (dipakai juga oleh unit test).
    pub async fn receive_announcement_from_socket(
        &self,
        udp: &UdpSocket,
        expected_device_id: &str,
        default_tcp_port: u16,
        timeout: Duration,
    ) -> Result<Option<AnnouncementInfo>, Esp32Error> {
        let deadline = tokio::time::Instant::now() + timeout;
        let mut buf = [0_u8; 2048];

        while tokio::time::Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            let step = remaining.min(Duration::from_millis(500));

            let recv_res = tokio::time::timeout(step, udp.recv_from(&mut buf)).await;
            let Ok(Ok((len, sender))) = recv_res else {
                continue;
            };

            let Ok(text) = std::str::from_utf8(&buf[..len]) else {
                continue;
            };
            let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
                continue;
            };

            if val.get("type").and_then(serde_json::Value::as_str) != Some(ANNOUNCE_TYPE) {
                continue;
            }
            if val.get("device_id").and_then(serde_json::Value::as_str) != Some(expected_device_id)
            {
                continue;
            }

            let sender_ip = sender.ip().to_string();
            let ip = if sender_ip.is_empty() {
                val.get("ip")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_string()
            } else {
                sender_ip
            };
            let port = val
                .get("tcp_port")
                .and_then(serde_json::Value::as_u64)
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(default_tcp_port);
            let mac = val
                .get("mac")
                .and_then(serde_json::Value::as_str)
                .map(ToString::to_string);

            info!(ip = %ip, port, "ESP32 ditemukan melalui UDP Broadcast");
            return Ok(Some(AnnouncementInfo { ip, port, mac }));
        }

        Ok(None)
    }

    // =====================================================
    // TCP CONNECT & AUTH COMPACT JSON
    // =====================================================

    pub async fn connect_tcp(
        &self,
        ip: &str,
        port: Option<u16>,
        mac: Option<String>,
    ) -> Result<(), Esp32Error> {
        let cfg = self.config_snapshot().await;
        let target_port = port.unwrap_or(cfg.tcp_port);
        let addr = format!("{ip}:{target_port}");

        info!(addr = %addr, "Menghubungkan TCP ke ESP32");
        let mut candidate = tokio::time::timeout(cfg.tcp_timeout, TcpStream::connect(&addr))
            .await
            .map_err(|_| Esp32Error::Timeout(format!("Timeout menghubungkan ke {addr}.")))?
            .map_err(Esp32Error::Io)?;

        candidate.set_nodelay(true)?;
        let sock_ref = SockRef::from(&candidate);
        let _ = sock_ref.set_keepalive(true);

        // Kirim compact JSON AUTH (tanpa spasi agar kompatibel dengan indexOf ESP32!)
        #[derive(Serialize)]
        struct AuthReq<'a> {
            #[serde(rename = "type")]
            kind: &'static str,
            device_id: &'a str,
            auth_key: &'a str,
        }

        let auth_json = serde_json::to_string(&AuthReq {
            kind: "AUTH",
            device_id: &cfg.device_id,
            auth_key: &cfg.auth_key,
        })?;
        let auth_line = format!("{auth_json}\n");
        tokio::time::timeout(cfg.auth_timeout, candidate.write_all(auth_line.as_bytes()))
            .await
            .map_err(|_| Esp32Error::Timeout("Timeout mengirim AUTH ke ESP32.".to_string()))??;

        let resp = read_json_line(&mut candidate, cfg.auth_timeout, MAX_STANDARD_JSON_LINE).await?;
        if resp.get("type").and_then(serde_json::Value::as_str) != Some("AUTH_RESULT") {
            return Err(Esp32Error::AuthFailed(
                "Respons autentikasi tidak valid.".to_string(),
            ));
        }
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Autentikasi ditolak.");
            return Err(Esp32Error::AuthFailed(msg.to_string()));
        }
        if resp.get("device_id").and_then(serde_json::Value::as_str) != Some(cfg.device_id.as_str())
        {
            return Err(Esp32Error::AuthFailed(
                "Identitas ESP32 tidak sesuai.".to_string(),
            ));
        }

        {
            let mut guard = self.stream.lock().await;
            *guard = Some(candidate);
        }
        {
            let mut t = self.telemetry.lock().await;
            t.connected = true;
            t.status = "Terhubung".to_string();
            t.ip = Some(ip.to_string());
            t.mac = mac;
        }
        info!(ip = %ip, port = target_port, "TCP ESP32 berhasil diautentikasi");
        Ok(())
    }

    /// Menjalankan discovery 2-tahap (mDNS → UDP 4210) lalu langsung menghubungkan TCP 4212.
    pub async fn discover_and_connect(&self) -> Result<(), Esp32Error> {
        if self.is_connected().await {
            return Ok(());
        }

        self.set_status("Mencari perangkat").await;

        if let Some(ip) = self.resolve_mdns().await {
            if self.connect_tcp(&ip, None, None).await.is_ok() {
                return Ok(());
            }
        }

        if let Some(ann) = self.wait_for_announcement().await? {
            if self
                .connect_tcp(&ann.ip, Some(ann.port), ann.mac)
                .await
                .is_ok()
            {
                return Ok(());
            }
        }

        self.set_status("Gagal terhubung").await;
        Err(Esp32Error::DiscoveryFailed(
            "ESP32 tidak ditemukan melalui mDNS maupun UDP Broadcast.".to_string(),
        ))
    }

    pub async fn disconnect(&self, unexpected: bool, reason: Option<&str>) {
        let taken = {
            let mut guard = self.stream.lock().await;
            guard.take()
        };
        if let Some(mut s) = taken {
            let _ = s.shutdown().await;
        }

        let status = if unexpected {
            "Terputus"
        } else {
            "Tidak terhubung"
        };
        {
            let mut t = self.telemetry.lock().await;
            t.connected = false;
            t.status = status.to_string();
            t.ip = None;
            t.mac = None;
            t.ssid = None;
            t.rssi = None;
            t.firmware = None;
            t.comm_mode = None;
            t.relay_count = None;
        }
        if let Some(r) = reason {
            warn!(reason = %r, unexpected, "Koneksi Wi-Fi TCP ESP32 ditutup");
        }
    }

    // =====================================================
    // PENGIRIMAN FIRE-AND-FORGET & REQUEST-RESPONSE
    // =====================================================

    pub async fn send_raw_line(&self, line: &str) -> Result<(), Esp32Error> {
        let payload = if line.ends_with('\n') {
            line.to_string()
        } else {
            format!("{line}\n")
        };

        let mut guard = self.stream.lock().await;
        let Some(stream) = guard.as_mut() else {
            return Err(Esp32Error::NotConnected(
                "Belum terhubung ke ESP32 melalui WiFi.".to_string(),
            ));
        };

        if let Err(err) = stream.write_all(payload.as_bytes()).await {
            drop(guard);
            self.disconnect(true, Some(&format!("Pengiriman gagal: {err}")))
                .await;
            return Err(Esp32Error::Disconnected(format!("Pengiriman gagal: {err}")));
        }
        Ok(())
    }

    pub async fn send_event(
        &self,
        event_type: EventType,
        value: u32,
        user: &str,
    ) -> Result<(), Esp32Error> {
        let cmd = serialize_live_event_command(event_type, value, user)?;
        self.send_raw_line(&cmd).await
    }

    pub async fn send_trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<(), Esp32Error> {
        let cmd = serialize_tcp_trigger_relays_command(target_ids, duration_ms, force, false)?;
        self.send_raw_line(&cmd).await
    }

    async fn tcp_request_json(
        &self,
        raw_line: &str,
        expected_type: &str,
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<serde_json::Value, Esp32Error> {
        let payload = if raw_line.ends_with('\n') {
            raw_line.to_string()
        } else {
            format!("{raw_line}\n")
        };

        let mut guard = self.stream.lock().await;
        let Some(stream) = guard.as_mut() else {
            return Err(Esp32Error::NotConnected(
                "Belum terhubung ke ESP32 melalui WiFi.".to_string(),
            ));
        };

        if let Err(err) = stream.write_all(payload.as_bytes()).await {
            drop(guard);
            self.disconnect(true, Some(&err.to_string())).await;
            return Err(Esp32Error::Disconnected(format!(
                "Koneksi TCP terputus: {err}"
            )));
        }

        let resp = match read_json_line(stream, timeout, max_bytes).await {
            Ok(v) => v,
            Err(Esp32Error::Disconnected(msg)) => {
                drop(guard);
                self.disconnect(true, Some(&msg)).await;
                return Err(Esp32Error::Disconnected(msg));
            }
            Err(Esp32Error::Io(err)) => {
                let msg = format!("Koneksi TCP terputus: {err}");
                drop(guard);
                self.disconnect(true, Some(&msg)).await;
                return Err(Esp32Error::Disconnected(msg));
            }
            Err(other) => return Err(other),
        };

        if resp.get("type").and_then(serde_json::Value::as_str) != Some(expected_type) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Respons ESP32 tidak sesuai.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }

        Ok(resp)
    }

    pub async fn set_relays(
        &self,
        relays: &[RelayConfig],
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_set_relays_command(relays)?;
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json(&cmd, "SET_RELAYS_RESULT", timeout, MAX_STANDARD_JSON_LINE)
            .await?;
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("ESP32 menolak konfigurasi relay.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }
        Ok(resp)
    }

    pub async fn get_relays(&self) -> Result<Vec<RelayConfig>, Esp32Error> {
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json("GET_RELAYS", "RELAYS_CONFIG", timeout, MAX_RELAYS_JSON_LINE)
            .await?;
        let relays_val = resp.get("relays").cloned().ok_or_else(|| {
            Esp32Error::Protocol("Format daftar relay dari ESP32 tidak valid.".to_string())
        })?;
        Ok(serde_json::from_value(relays_val)?)
    }

    pub async fn test_relay(
        &self,
        pin: i32,
        active_low: bool,
        duration_ms: u32,
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_test_relay_command(pin, active_low, duration_ms)?;
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json(&cmd, "TEST_RELAY_RESULT", timeout, MAX_STANDARD_JSON_LINE)
            .await?;
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Test relay gagal di ESP32.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }
        Ok(resp)
    }

    pub async fn trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_trigger_relays_command(target_ids, duration_ms, force)?;
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json(
                &cmd,
                "TRIGGER_RELAYS_RESULT",
                timeout,
                MAX_STANDARD_JSON_LINE,
            )
            .await?;
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Aktivasi kombo relay gagal di ESP32.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }
        Ok(resp)
    }

    pub async fn stop_all_relays(&self) -> Result<serde_json::Value, Esp32Error> {
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json(
                "STOP_ALL_RELAYS",
                "STOP_ALL_RESULT",
                timeout,
                MAX_STANDARD_JSON_LINE,
            )
            .await?;
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Gagal mematikan seluruh relay.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }
        Ok(resp)
    }

    pub async fn set_comm_mode(&self, mode: Esp32CommMode) -> Result<Esp32CommMode, Esp32Error> {
        let cmd = serialize_set_comm_mode_command(mode);
        let timeout = self.config_snapshot().await.command_timeout;
        let resp = self
            .tcp_request_json(&cmd, "COMM_MODE_RESULT", timeout, MAX_STANDARD_JSON_LINE)
            .await?;
        if resp.get("success").and_then(serde_json::Value::as_bool) != Some(true) {
            let msg = resp
                .get("message")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Gagal mengubah mode komunikasi.");
            return Err(Esp32Error::Protocol(msg.to_string()));
        }
        let applied = resp
            .get("mode")
            .and_then(|v| serde_json::from_value::<Esp32CommMode>(v.clone()).ok())
            .unwrap_or(mode);
        {
            let mut t = self.telemetry.lock().await;
            t.comm_mode = Some(applied);
        }
        Ok(applied)
    }

    /// Mengirim paket heartbeat `{"type":"PING"}` dan memperbarui telemetri jika balasan valid.
    /// Mengembalikan `(Ok(telemetry))` atau `Err((is_fatal, message))`.
    pub async fn ping(&self, timeout: Duration) -> Result<Esp32Telemetry, (bool, String)> {
        let mut guard = self.stream.lock().await;
        let Some(stream) = guard.as_mut() else {
            return Err((true, "Tidak terhubung ke ESP32.".to_string()));
        };

        if let Err(err) = stream.write_all(b"{\"type\":\"PING\"}\n").await {
            return Err((true, err.to_string()));
        }

        let resp = match read_json_line(stream, timeout, MAX_STANDARD_JSON_LINE).await {
            Ok(v) => v,
            Err(Esp32Error::Timeout(msg)) => return Err((false, msg)),
            Err(Esp32Error::Json(err)) => return Err((false, err.to_string())),
            Err(Esp32Error::Protocol(msg)) => return Err((false, msg)),
            Err(Esp32Error::Disconnected(msg)) => return Err((true, msg)),
            Err(Esp32Error::Io(err)) => return Err((true, err.to_string())),
            Err(other) => return Err((false, other.to_string())),
        };
        drop(guard);

        let kind = resp.get("type").and_then(serde_json::Value::as_str);
        if !matches!(kind, Some("PONG" | "STATUS")) {
            return Err((false, "Respons heartbeat tidak valid.".to_string()));
        }

        let mut t = self.telemetry.lock().await;
        if let Some(ip) = resp.get("ip").and_then(serde_json::Value::as_str) {
            if !ip.is_empty() {
                t.ip = Some(ip.to_string());
            }
        }
        if let Some(ssid) = resp.get("ssid").and_then(serde_json::Value::as_str) {
            t.ssid = Some(ssid.to_string());
        }
        if let Some(rssi) = resp.get("rssi").and_then(serde_json::Value::as_i64) {
            if let Ok(r) = i32::try_from(rssi) {
                t.rssi = Some(r);
            }
        }
        if let Some(fw) = resp.get("firmware").and_then(serde_json::Value::as_str) {
            t.firmware = Some(fw.to_string());
        }
        if let Some(rc) = resp.get("relay_count").and_then(serde_json::Value::as_u64) {
            t.relay_count = Some(rc);
        }
        if let Some(mode) = resp
            .get("comm_mode")
            .and_then(|m| serde_json::from_value::<Esp32CommMode>(m.clone()).ok())
        {
            t.comm_mode = Some(mode);
        }
        Ok(t.clone())
    }
}

/// Membaca satu baris JSON terbatasi (`\n`) dengan timeout deterministik.
pub async fn read_json_line(
    stream: &mut TcpStream,
    timeout: Duration,
    max_bytes: usize,
) -> Result<serde_json::Value, Esp32Error> {
    let read_fut = async {
        let mut buf = Vec::with_capacity(256);
        let mut byte = [0_u8; 1];
        loop {
            let n = stream.read(&mut byte).await?;
            if n == 0 {
                return Err(Esp32Error::Disconnected(
                    "Koneksi ditutup sebelum respons diterima.".to_string(),
                ));
            }
            if byte[0] == b'\n' {
                break;
            }
            buf.push(byte[0]);
            if buf.len() > max_bytes {
                return Err(Esp32Error::Protocol(
                    "Respons ESP32 terlalu panjang.".to_string(),
                ));
            }
        }
        let text = std::str::from_utf8(&buf)
            .map_err(|e| Esp32Error::Protocol(format!("UTF-8 tidak valid: {e}")))?
            .trim();
        let val: serde_json::Value = serde_json::from_str(text)?;
        Ok(val)
    };

    tokio::time::timeout(timeout, read_fut)
        .await
        .map_err(|_| Esp32Error::Timeout("Timeout menunggu respons dari ESP32.".to_string()))?
}
