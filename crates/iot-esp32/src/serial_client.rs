//! Klien USB Serial non-blocking dengan 2-layer USB Cut Detection (I/O error + OS Port Presence)
//! serta dukungan penuh perintah v2.0 dan Smart Hybrid LIVE v3.0.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use iot_core::{
    serialize_set_relays_command, serialize_test_relay_command, serialize_trigger_relays_command,
    Esp32CommMode, EventType, RelayConfig,
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tracing::{debug, info, warn};

use crate::error::Esp32Error;
use crate::protocol_parser::{
    parse_esp32_serial_line, serialize_change_wifi_command, serialize_live_event_command,
    serialize_set_comm_mode_command, serialize_tcp_trigger_relays_command, Esp32SerialEvent,
    LineEnding,
};
use crate::usb_scanner::{is_port_present_with, SerialPortEnumerator, SystemSerialPortEnumerator};

pub const DEFAULT_BAUDRATE: u32 = 115_200;
pub const DEFAULT_BOOT_DELAY_MS: u64 = 1_500;
pub const DEFAULT_PRESENCE_INTERVAL_MS: u64 = 500;
pub const DEFAULT_READ_TIMEOUT_MS: u64 = 100;
pub const MAX_SERIAL_LINE_BYTES: usize = 16_384;

/// Abstraksi stream serial yang dapat dikloning untuk pembacaan & penulisan paralel (mockable).
pub trait SerialStream: Read + Write + Send {
    fn try_clone_stream(&self) -> Result<Box<dyn SerialStream>, Esp32Error>;
    fn clear_buffers(&mut self) -> Result<(), Esp32Error>;
}

/// Pabrik pembuka koneksi port serial (mockable untuk pengujian zero-hardware).
pub trait SerialConnector: Send + Sync {
    fn open(
        &self,
        port: &str,
        baudrate: u32,
        timeout: Duration,
    ) -> Result<Box<dyn SerialStream>, Esp32Error>;
}

struct OsSerialStream {
    inner: Box<dyn serialport::SerialPort>,
}

impl Read for OsSerialStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl Write for OsSerialStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl SerialStream for OsSerialStream {
    fn try_clone_stream(&self) -> Result<Box<dyn SerialStream>, Esp32Error> {
        let cloned = self
            .inner
            .try_clone()
            .map_err(|e| Esp32Error::Serial(format!("gagal kloning handle serial: {e}")))?;
        Ok(Box::new(OsSerialStream { inner: cloned }))
    }

    fn clear_buffers(&mut self) -> Result<(), Esp32Error> {
        self.inner
            .clear(serialport::ClearBuffer::All)
            .map_err(|e| Esp32Error::Serial(format!("gagal membersihkan buffer serial: {e}")))
    }
}

/// Implementasi nyata pembuka port serial OS menggunakan crate `serialport`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemSerialConnector;

impl SerialConnector for SystemSerialConnector {
    fn open(
        &self,
        port: &str,
        baudrate: u32,
        timeout: Duration,
    ) -> Result<Box<dyn SerialStream>, Esp32Error> {
        let opened = serialport::new(port, baudrate)
            .timeout(timeout)
            .open()
            .map_err(|e| Esp32Error::Serial(format!("Gagal terhubung ke {port}: {e}")))?;
        Ok(Box::new(OsSerialStream { inner: opened }))
    }
}

/// Konfigurasi timing klien serial USB.
#[derive(Debug, Clone)]
pub struct SerialClientConfig {
    pub boot_delay: Duration,
    pub read_timeout: Duration,
    pub presence_interval: Duration,
    pub command_timeout: Duration,
}

impl Default for SerialClientConfig {
    fn default() -> Self {
        Self {
            boot_delay: Duration::from_millis(DEFAULT_BOOT_DELAY_MS),
            read_timeout: Duration::from_millis(DEFAULT_READ_TIMEOUT_MS),
            presence_interval: Duration::from_millis(DEFAULT_PRESENCE_INTERVAL_MS),
            command_timeout: Duration::from_secs(3),
        }
    }
}

/// Snapshot telemetri koneksi USB Serial ESP32.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbTelemetry {
    pub connected: bool,
    pub port: Option<String>,
    pub baudrate: u32,
    pub firmware: Option<String>,
    pub chip: Option<String>,
    pub comm_mode: Option<Esp32CommMode>,
    pub free_heap: Option<u64>,
    pub relay_count: Option<u64>,
}

/// Pesan yang dipancarkan oleh reader thread serial ke konsumen (UI Serial Monitor & request-waiter).
#[derive(Debug, Clone)]
pub enum SerialInboundMessage {
    Line {
        raw: String,
        parsed: Esp32SerialEvent,
    },
    Disconnected {
        reason: String,
    },
}

struct ActiveSerialConnection {
    port: String,
    baudrate: u32,
    writer: Arc<Mutex<Box<dyn SerialStream>>>,
    stop_flag: Arc<AtomicBool>,
    reader_handle: Option<JoinHandle<()>>,
}

/// Klien USB Serial thread-safe untuk ESP32 (mendukung mode `USB_DIRECT` penuh & `Change WiFi`).
pub struct Esp32SerialClient {
    config: SerialClientConfig,
    connector: Arc<dyn SerialConnector>,
    enumerator: Arc<dyn SerialPortEnumerator>,
    conn: Mutex<Option<ActiveSerialConnection>>,
    connected_flag: Arc<AtomicBool>,
    telemetry: Arc<Mutex<UsbTelemetry>>,
    inbound_tx: broadcast::Sender<SerialInboundMessage>,
}

impl Esp32SerialClient {
    /// Membuat klien USB Serial dengan connector & enumerator OS standar.
    pub fn new(config: SerialClientConfig) -> Self {
        Self::with_backends(
            config,
            Arc::new(SystemSerialConnector),
            Arc::new(SystemSerialPortEnumerator),
        )
    }

    /// Membuat klien USB Serial dengan backend mock/kustom (untuk pengujian zero-hardware).
    pub fn with_backends(
        config: SerialClientConfig,
        connector: Arc<dyn SerialConnector>,
        enumerator: Arc<dyn SerialPortEnumerator>,
    ) -> Self {
        let (inbound_tx, _) = broadcast::channel(256);
        Self {
            config,
            connector,
            enumerator,
            conn: Mutex::new(None),
            connected_flag: Arc::new(AtomicBool::new(false)),
            telemetry: Arc::new(Mutex::new(UsbTelemetry {
                connected: false,
                port: None,
                baudrate: DEFAULT_BAUDRATE,
                firmware: None,
                chip: None,
                comm_mode: None,
                free_heap: None,
                relay_count: None,
            })),
            inbound_tx,
        }
    }

    /// Berlangganan aliran baris & event serial (untuk Serial Monitor UI maupun waiter internal).
    pub fn subscribe(&self) -> broadcast::Receiver<SerialInboundMessage> {
        self.inbound_tx.subscribe()
    }

    pub fn is_connected(&self) -> bool {
        self.connected_flag.load(Ordering::Acquire)
    }

    pub fn telemetry(&self) -> UsbTelemetry {
        self.telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Membuka port serial USB, menunggu boot delay (default 1,5 dtk), membersihkan buffer,
    /// dan menyalakan reader thread non-blocking beserta OS Port Presence Watcher.
    pub fn connect(&self, port: &str, baudrate: u32) -> Result<String, Esp32Error> {
        let clean_port = port.trim();
        if clean_port.is_empty() {
            return Err(Esp32Error::Validation(
                "Port serial belum dipilih.".to_string(),
            ));
        }

        if self.is_connected() {
            return Err(Esp32Error::Serial(format!(
                "Port {clean_port} sudah terhubung."
            )));
        }

        let mut stream = self
            .connector
            .open(clean_port, baudrate, self.config.read_timeout)?;

        if !self.config.boot_delay.is_zero() {
            thread::sleep(self.config.boot_delay);
        }

        // Abaikan error flush jika driver serial virtual tidak mendukung clear
        let _ = stream.clear_buffers();

        let reader_stream = stream.try_clone_stream()?;
        let writer = Arc::new(Mutex::new(stream));
        let stop_flag = Arc::new(AtomicBool::new(false));

        {
            let mut t = self
                .telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            t.connected = true;
            t.port = Some(clean_port.to_string());
            t.baudrate = baudrate;
            t.firmware = None;
            t.chip = None;
            t.comm_mode = None;
            t.free_heap = None;
            t.relay_count = None;
        }
        self.connected_flag.store(true, Ordering::Release);

        let reader_handle = spawn_serial_reader(ReaderContext {
            port: clean_port.to_string(),
            reader: reader_stream,
            stop_flag: Arc::clone(&stop_flag),
            connected_flag: Arc::clone(&self.connected_flag),
            telemetry: Arc::clone(&self.telemetry),
            enumerator: Arc::clone(&self.enumerator),
            presence_interval: self.config.presence_interval,
            inbound_tx: self.inbound_tx.clone(),
        });

        {
            let mut guard = self
                .conn
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *guard = Some(ActiveSerialConnection {
                port: clean_port.to_string(),
                baudrate,
                writer,
                stop_flag,
                reader_handle: Some(reader_handle),
            });
        }

        info!(
            port = clean_port,
            baudrate, "Terhubung ke ESP32 via USB Serial"
        );
        Ok(format!("Terhubung ke {clean_port} pada {baudrate} baud."))
    }

    /// Menutup koneksi serial dan menghentikan reader thread secara bersih.
    pub fn disconnect(&self) -> String {
        let taken = {
            let mut guard = self
                .conn
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.take()
        };

        self.connected_flag.store(false, Ordering::Release);
        {
            let mut t = self
                .telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            t.connected = false;
            t.port = None;
        }

        let Some(mut active) = taken else {
            return "Koneksi serial sudah ditutup.".to_string();
        };

        active.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = active.reader_handle.take() {
            let _ = handle.join();
        }
        info!(port = %active.port, baudrate = active.baudrate, "Koneksi USB Serial ditutup");
        format!("Koneksi ke {} ditutup.", active.port)
    }

    /// Mengirim satu baris perintah (otomatis menambahkan `\n` jika belum ada).
    pub fn send_command(&self, command: &str) -> Result<(), Esp32Error> {
        let payload = if command.ends_with('\n') {
            command.to_string()
        } else {
            format!("{command}\n")
        };
        self.write_bytes(payload.as_bytes())
    }

    /// Mengirim pesan mentah dengan pilihan [`LineEnding`] (bergaya Arduino IDE Serial Monitor).
    pub fn send_raw(&self, message: &str, line_ending: LineEnding) -> Result<(), Esp32Error> {
        let payload = format!("{message}{}", line_ending.suffix());
        self.write_bytes(payload.as_bytes())
    }

    fn write_bytes(&self, data: &[u8]) -> Result<(), Esp32Error> {
        if !self.is_connected() {
            return Err(Esp32Error::NotConnected(
                "Koneksi serial belum dibuka.".to_string(),
            ));
        }

        let writer_arc = {
            let guard = self
                .conn
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match guard.as_ref() {
                Some(active) => Arc::clone(&active.writer),
                None => {
                    return Err(Esp32Error::NotConnected(
                        "Koneksi serial belum dibuka.".to_string(),
                    ));
                }
            }
        };

        let mut writer = writer_arc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        writer
            .write_all(data)
            .and_then(|()| writer.flush())
            .map_err(|e| Esp32Error::Serial(format!("Gagal mengirim perintah: {e}")))
    }

    // =====================================================
    // PERINTAH HIGH-LEVEL (v2.0 & SMART HYBRID v3.0)
    // =====================================================

    /// Mengirim kredensial Wi-Fi baru melalui USB Serial (password tidak pernah di-log!).
    pub fn change_wifi(&self, ssid: &str, password: &str) -> Result<String, Esp32Error> {
        let cmd = serialize_change_wifi_command(ssid, password)?;
        let clean_ssid = ssid.trim();
        debug!(
            ssid = clean_ssid,
            "Mengirim CHANGE_WIFI:[HIDDEN] melalui USB"
        );
        self.send_command(&cmd)?;
        Ok(format!(
            "Konfigurasi WiFi untuk \"{clean_ssid}\" telah dikirim."
        ))
    }

    pub fn restart_device(&self) -> Result<(), Esp32Error> {
        self.send_command("RESTART")
    }

    pub fn request_device_info(&self) -> Result<(), Esp32Error> {
        self.send_command("GET_INFO")
    }

    pub fn scan_wifi_networks(&self) -> Result<(), Esp32Error> {
        self.send_command("SCAN_WIFI")
    }

    pub fn ping_fire(&self) -> Result<(), Esp32Error> {
        self.send_command("PING")
    }

    /// Mengirim event TikTok LIVE langsung lewat USB Serial (v3.0 Smart Hybrid, latensi < 2 ms).
    pub fn send_event(
        &self,
        event_type: EventType,
        value: u32,
        user: &str,
    ) -> Result<(), Esp32Error> {
        let cmd = serialize_live_event_command(event_type, value, user)?;
        self.send_command(&cmd)
    }

    /// Mengirim pemicu relay/kombo fire-and-forget lewat USB Serial (`ack:false`).
    pub fn send_trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<(), Esp32Error> {
        let cmd = serialize_tcp_trigger_relays_command(target_ids, duration_ms, force, false)?;
        self.send_command(&cmd)
    }

    /// Mengirim `PING` dan menunggu balasan `PONG` atau `PONG:{...}` secara asinkron.
    pub async fn ping(&self, timeout: Duration) -> Result<UsbTelemetry, Esp32Error> {
        let mut rx = self.subscribe();
        self.ping_fire()?;

        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(Esp32Error::Timeout(
                    "Timeout menunggu balasan PONG dari USB Serial.".to_string(),
                ));
            }
            match tokio::time::timeout(remaining, rx.recv()).await {
                Ok(Ok(SerialInboundMessage::Line {
                    parsed: Esp32SerialEvent::Pong | Esp32SerialEvent::PongJson(_),
                    ..
                })) => return Ok(self.telemetry()),
                Ok(Ok(SerialInboundMessage::Disconnected { reason })) => {
                    return Err(Esp32Error::Disconnected(reason));
                }
                Ok(Ok(_)) => continue,
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
                Ok(Err(broadcast::error::RecvError::Closed)) => {
                    return Err(Esp32Error::Disconnected(
                        "Saluran reader serial ditutup.".to_string(),
                    ));
                }
                Err(_) => {
                    return Err(Esp32Error::Timeout(
                        "Timeout menunggu balasan PONG dari USB Serial.".to_string(),
                    ));
                }
            }
        }
    }

    /// Mengirim `SET_RELAYS` dan menunggu `SET_RELAYS_OK:` / `SET_RELAYS_ERROR:`.
    pub async fn set_relays(
        &self,
        relays: &[RelayConfig],
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_set_relays_command(relays)?;
        let mut rx = self.subscribe();
        self.send_command(&cmd)?;

        self.await_response(&mut rx, self.config.command_timeout, |ev| match ev {
            Esp32SerialEvent::SetRelaysOk(val) => Some(Ok(val)),
            Esp32SerialEvent::SetRelaysError(val) => {
                let msg = val
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("ESP32 menolak konfigurasi relay.")
                    .to_string();
                Some(Err(Esp32Error::Protocol(msg)))
            }
            _ => None,
        })
        .await
    }

    /// Membaca daftar konfigurasi relay dari ESP32 melalui USB (`GET_RELAYS`).
    pub async fn get_relays(&self) -> Result<Vec<RelayConfig>, Esp32Error> {
        let mut rx = self.subscribe();
        self.send_command("GET_RELAYS")?;

        let val = self
            .await_response(&mut rx, self.config.command_timeout, |ev| match ev {
                Esp32SerialEvent::RelaysConfig(v) => Some(Ok(v)),
                _ => None,
            })
            .await?;

        let relays_val = val.get("relays").cloned().ok_or_else(|| {
            Esp32Error::Protocol(
                "Format RELAYS_CONFIG dari ESP32 tidak memiliki array relays.".to_string(),
            )
        })?;
        let relays: Vec<RelayConfig> = serde_json::from_value(relays_val)?;
        Ok(relays)
    }

    /// Menguji 1 pin relay via USB (`TEST_RELAY:`).
    pub async fn test_relay(
        &self,
        pin: i32,
        active_low: bool,
        duration_ms: u32,
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_test_relay_command(pin, active_low, duration_ms)?;
        let mut rx = self.subscribe();
        self.send_command(&cmd)?;

        self.await_response(&mut rx, self.config.command_timeout, |ev| match ev {
            Esp32SerialEvent::TestRelayOk(v) => Some(Ok(v)),
            Esp32SerialEvent::TestRelayError(v) => {
                let msg = v
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Test relay gagal di ESP32.")
                    .to_string();
                Some(Err(Esp32Error::Protocol(msg)))
            }
            _ => None,
        })
        .await
    }

    /// Memicu 1/multi/ALL relay dengan konfirmasi via USB (`TRIGGER_RELAYS:`).
    pub async fn trigger_relays(
        &self,
        target_ids: &[String],
        duration_ms: u32,
        force: bool,
    ) -> Result<serde_json::Value, Esp32Error> {
        let cmd = serialize_trigger_relays_command(target_ids, duration_ms, force)?;
        let mut rx = self.subscribe();
        self.send_command(&cmd)?;

        self.await_response(&mut rx, self.config.command_timeout, |ev| match ev {
            Esp32SerialEvent::TriggerRelaysOk(v) => Some(Ok(v)),
            Esp32SerialEvent::TriggerRelaysError(v) => {
                let msg = v
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Aktivasi kombo relay gagal di ESP32.")
                    .to_string();
                Some(Err(Esp32Error::Protocol(msg)))
            }
            _ => None,
        })
        .await
    }

    /// Mematikan seluruh relay darurat via USB (`STOP_ALL_RELAYS`).
    pub async fn stop_all_relays(&self) -> Result<serde_json::Value, Esp32Error> {
        let mut rx = self.subscribe();
        self.send_command("STOP_ALL_RELAYS")?;

        self.await_response(&mut rx, self.config.command_timeout, |ev| match ev {
            Esp32SerialEvent::StopAllOk(v) => Some(Ok(v)),
            _ => None,
        })
        .await
    }

    /// Mengubah mode komunikasi Smart Hybrid pada firmware ESP32 v3.0 (`SET_COMM_MODE:`).
    pub async fn set_comm_mode(&self, mode: Esp32CommMode) -> Result<Esp32CommMode, Esp32Error> {
        let cmd = serialize_set_comm_mode_command(mode);
        let mut rx = self.subscribe();
        self.send_command(&cmd)?;

        self.await_response(&mut rx, self.config.command_timeout, |ev| match ev {
            Esp32SerialEvent::CommModeOk { mode: m, .. } => Some(Ok(m)),
            Esp32SerialEvent::CommModeError(v) => {
                let msg = v
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Gagal mengubah mode komunikasi ESP32.")
                    .to_string();
                Some(Err(Esp32Error::Protocol(msg)))
            }
            Esp32SerialEvent::Log(line) if line.contains("UNKNOWN_COMMAND") => {
                Some(Err(Esp32Error::Protocol(
                    "Firmware ESP32 versi lama (v2.0) belum mendukung SET_COMM_MODE.".to_string(),
                )))
            }
            _ => None,
        })
        .await
    }

    async fn await_response<T, F>(
        &self,
        rx: &mut broadcast::Receiver<SerialInboundMessage>,
        timeout: Duration,
        mut matcher: F,
    ) -> Result<T, Esp32Error>
    where
        F: FnMut(Esp32SerialEvent) -> Option<Result<T, Esp32Error>>,
    {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(Esp32Error::Timeout(
                    "Timeout menunggu respons dari ESP32 melalui USB Serial.".to_string(),
                ));
            }
            match tokio::time::timeout(remaining, rx.recv()).await {
                Ok(Ok(SerialInboundMessage::Line { parsed, .. })) => {
                    if let Some(outcome) = matcher(parsed) {
                        return outcome;
                    }
                }
                Ok(Ok(SerialInboundMessage::Disconnected { reason })) => {
                    return Err(Esp32Error::Disconnected(reason));
                }
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
                Ok(Err(broadcast::error::RecvError::Closed)) => {
                    return Err(Esp32Error::Disconnected(
                        "Saluran reader serial ditutup.".to_string(),
                    ));
                }
                Err(_) => {
                    return Err(Esp32Error::Timeout(
                        "Timeout menunggu respons dari ESP32 melalui USB Serial.".to_string(),
                    ));
                }
            }
        }
    }
}

impl Drop for Esp32SerialClient {
    fn drop(&mut self) {
        let _ = self.disconnect();
    }
}

struct ReaderContext {
    port: String,
    reader: Box<dyn SerialStream>,
    stop_flag: Arc<AtomicBool>,
    connected_flag: Arc<AtomicBool>,
    telemetry: Arc<Mutex<UsbTelemetry>>,
    enumerator: Arc<dyn SerialPortEnumerator>,
    presence_interval: Duration,
    inbound_tx: broadcast::Sender<SerialInboundMessage>,
}

fn spawn_serial_reader(mut ctx: ReaderContext) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut line_buf: Vec<u8> = Vec::with_capacity(512);
        let mut chunk = [0_u8; 256];
        let mut last_presence_check = Instant::now()
            .checked_sub(ctx.presence_interval)
            .unwrap_or_else(Instant::now);

        while !ctx.stop_flag.load(Ordering::Acquire) {
            if last_presence_check.elapsed() >= ctx.presence_interval {
                last_presence_check = Instant::now();
                if !is_port_present_with(ctx.enumerator.as_ref(), &ctx.port) {
                    let reason = format!(
                        "Koneksi USB pada {} terputus (perangkat dicabut).",
                        ctx.port
                    );
                    mark_disconnected(&ctx, reason);
                    return;
                }
            }

            match ctx.reader.read(&mut chunk) {
                Ok(0) => {
                    // Timeout lembut atau belum ada byte baru
                    thread::sleep(Duration::from_millis(5));
                }
                Ok(n) => {
                    for &b in chunk.iter().take(n) {
                        if b == b'\r' {
                            continue;
                        }
                        if b == b'\n' {
                            if !line_buf.is_empty() {
                                let raw = String::from_utf8_lossy(&line_buf).trim().to_string();
                                line_buf.clear();
                                if !raw.is_empty() {
                                    let parsed = parse_esp32_serial_line(&raw);
                                    update_telemetry_from_event(&ctx.telemetry, &parsed);
                                    let _ = ctx
                                        .inbound_tx
                                        .send(SerialInboundMessage::Line { raw, parsed });
                                }
                            }
                        } else if line_buf.len() < MAX_SERIAL_LINE_BYTES {
                            line_buf.push(b);
                        } else {
                            line_buf.clear();
                        }
                    }
                }
                Err(err)
                    if err.kind() == io::ErrorKind::TimedOut
                        || err.kind() == io::ErrorKind::WouldBlock =>
                {
                    continue;
                }
                Err(err) => {
                    if !ctx.stop_flag.load(Ordering::Acquire) {
                        let reason = format!("Koneksi serial {} terputus: {err}", ctx.port);
                        mark_disconnected(&ctx, reason);
                    }
                    return;
                }
            }
        }
    })
}

fn mark_disconnected(ctx: &ReaderContext, reason: String) {
    warn!(port = %ctx.port, reason = %reason, "USB Cut Detection memutus koneksi");
    ctx.connected_flag.store(false, Ordering::Release);
    ctx.stop_flag.store(true, Ordering::Release);
    {
        let mut t = ctx
            .telemetry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        t.connected = false;
    }
    let _ = ctx
        .inbound_tx
        .send(SerialInboundMessage::Disconnected { reason });
}

fn update_telemetry_from_event(telemetry: &Arc<Mutex<UsbTelemetry>>, ev: &Esp32SerialEvent) {
    match ev {
        Esp32SerialEvent::DeviceInfo(val) | Esp32SerialEvent::PongJson(val) => {
            let mut t = telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(fw) = val.get("firmware").and_then(serde_json::Value::as_str) {
                t.firmware = Some(fw.to_string());
            }
            if let Some(chip) = val.get("chip").and_then(serde_json::Value::as_str) {
                t.chip = Some(chip.to_string());
            }
            if let Some(heap) = val.get("free_heap").and_then(serde_json::Value::as_u64) {
                t.free_heap = Some(heap);
            }
            if let Some(rc) = val.get("relay_count").and_then(serde_json::Value::as_u64) {
                t.relay_count = Some(rc);
            }
            if let Some(mode) = val
                .get("comm_mode")
                .and_then(|m| serde_json::from_value::<Esp32CommMode>(m.clone()).ok())
            {
                t.comm_mode = Some(mode);
            }
        }
        Esp32SerialEvent::CommModeOk { mode, .. } => {
            let mut t = telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            t.comm_mode = Some(*mode);
        }
        _ => {}
    }
}
