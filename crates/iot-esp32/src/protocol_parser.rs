//! Parser baris respons serial ESP32 (v2.0 & v3.0) serta serialisasi perintah compact JSON.

use iot_core::{Esp32CommMode, EventType};
use serde::{Deserialize, Serialize};

use crate::error::Esp32Error;

/// Pilihan karakter akhir baris untuk Serial Monitor (bergaya Arduino IDE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineEnding {
    NoLineEnding,
    #[default]
    NewLine,
    CarriageReturn,
    BothNlCr,
}

impl LineEnding {
    pub const ALL: [Self; 4] = [
        Self::NoLineEnding,
        Self::NewLine,
        Self::CarriageReturn,
        Self::BothNlCr,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::NoLineEnding => "No Line Ending",
            Self::NewLine => "New Line",
            Self::CarriageReturn => "Carriage Return",
            Self::BothNlCr => "Both NL & CR",
        }
    }

    pub const fn suffix(self) -> &'static str {
        match self {
            Self::NoLineEnding => "",
            Self::NewLine => "\n",
            Self::CarriageReturn => "\r",
            Self::BothNlCr => "\r\n",
        }
    }
}

/// Hasil pindai 1 jaringan Wi-Fi dari perintah `SCAN_WIFI` ESP32.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiNetworkInfo {
    pub ssid: String,
    pub rssi: i32,
    #[serde(default)]
    pub open: bool,
}

/// Representasi terstruktur dari satu baris output serial firmware ESP32.
#[derive(Debug, Clone, PartialEq)]
pub enum Esp32SerialEvent {
    Empty,
    DeviceInfo(serde_json::Value),
    WifiScan(Vec<WifiNetworkInfo>),
    RelaysConfig(serde_json::Value),
    SetRelaysOk(serde_json::Value),
    SetRelaysError(serde_json::Value),
    TestRelayOk(serde_json::Value),
    TestRelayError(serde_json::Value),
    TriggerRelaysOk(serde_json::Value),
    TriggerRelaysError(serde_json::Value),
    StopAllOk(serde_json::Value),
    /// Respons v3.0 saat `SET_COMM_MODE` atau `GET_COMM_MODE` berhasil.
    CommModeOk {
        mode: Esp32CommMode,
        raw: serde_json::Value,
    },
    /// Respons v3.0 saat `SET_COMM_MODE` gagal.
    CommModeError(serde_json::Value),
    /// Respons v3.0 heartbeat USB bertelemetri (`PONG:{...}`).
    PongJson(serde_json::Value),
    WifiConnected {
        ip: String,
    },
    ChangeWifiOk,
    ChangeWifiFailed {
        reason: String,
    },
    WifiError {
        code: String,
    },
    Pong,
    Restarting,
    Log(String),
}

/// Mengurai satu baris teks dari port serial ESP32 menjadi [`Esp32SerialEvent`].
/// Kompatibel 100% dengan seluruh prefix v2.0.0 dan ekstensi Smart Hybrid v3.0.
pub fn parse_esp32_serial_line(line: &str) -> Esp32SerialEvent {
    let text = line.trim();
    if text.is_empty() {
        return Esp32SerialEvent::Empty;
    }

    if let Some(raw) = text.strip_prefix("DEVICE_INFO:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::DeviceInfo);
    }
    if let Some(raw) = text.strip_prefix("WIFI_SCAN:") {
        return match serde_json::from_str::<Vec<WifiNetworkInfo>>(raw.trim()) {
            Ok(networks) => Esp32SerialEvent::WifiScan(networks),
            Err(_) => Esp32SerialEvent::Log(text.to_string()),
        };
    }
    if let Some(raw) = text.strip_prefix("RELAYS_CONFIG:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::RelaysConfig);
    }
    if let Some(raw) = text.strip_prefix("SET_RELAYS_OK:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::SetRelaysOk);
    }
    if let Some(raw) = text.strip_prefix("SET_RELAYS_ERROR:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::SetRelaysError);
    }
    if let Some(raw) = text.strip_prefix("TEST_RELAY_OK:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::TestRelayOk);
    }
    if let Some(raw) = text.strip_prefix("TEST_RELAY_ERROR:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::TestRelayError);
    }
    if let Some(raw) = text.strip_prefix("TRIGGER_RELAYS_OK:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::TriggerRelaysOk);
    }
    if let Some(raw) = text.strip_prefix("TRIGGER_RELAYS_ERROR:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::TriggerRelaysError);
    }
    if let Some(raw) = text.strip_prefix("STOP_ALL_OK:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::StopAllOk);
    }
    if let Some(raw) = text.strip_prefix("COMM_MODE_OK:") {
        return match serde_json::from_str::<serde_json::Value>(raw.trim()) {
            Ok(val) => {
                let mode = val
                    .get("mode")
                    .and_then(|m| serde_json::from_value::<Esp32CommMode>(m.clone()).ok())
                    .unwrap_or(Esp32CommMode::UsbDirect);
                Esp32SerialEvent::CommModeOk { mode, raw: val }
            }
            Err(_) => Esp32SerialEvent::Log(text.to_string()),
        };
    }
    if let Some(raw) = text.strip_prefix("COMM_MODE_ERROR:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::CommModeError);
    }
    if let Some(raw) = text.strip_prefix("PONG:") {
        return parse_json_or_log(raw, text, Esp32SerialEvent::PongJson);
    }
    if let Some(ip) = text.strip_prefix("WIFI_CONNECTED:") {
        return Esp32SerialEvent::WifiConnected {
            ip: ip.trim().to_string(),
        };
    }
    if let Some(reason) = text.strip_prefix("CHANGE_WIFI_FAILED:") {
        return Esp32SerialEvent::ChangeWifiFailed {
            reason: reason.trim().to_string(),
        };
    }
    if let Some(code) = text.strip_prefix("WIFI_ERROR:") {
        return Esp32SerialEvent::WifiError {
            code: code.trim().to_string(),
        };
    }

    match text {
        "CHANGE_WIFI_OK" => Esp32SerialEvent::ChangeWifiOk,
        "PONG" => Esp32SerialEvent::Pong,
        "RESTARTING" => Esp32SerialEvent::Restarting,
        _ => Esp32SerialEvent::Log(text.to_string()),
    }
}

fn parse_json_or_log<F>(raw: &str, full_line: &str, ctor: F) -> Esp32SerialEvent
where
    F: FnOnce(serde_json::Value) -> Esp32SerialEvent,
{
    match serde_json::from_str::<serde_json::Value>(raw.trim()) {
        Ok(val) => ctor(val),
        Err(_) => Esp32SerialEvent::Log(full_line.to_string()),
    }
}

/// Memvalidasi kredensial Wi-Fi sesuai aturan WPA/WPA2 & firmware ESP32.
pub fn validate_wifi_credentials(
    ssid: &str,
    password: &str,
) -> Result<(String, String), Esp32Error> {
    let clean_ssid = ssid.trim();
    if clean_ssid.is_empty() {
        return Err(Esp32Error::Validation(
            "SSID tidak boleh kosong.".to_string(),
        ));
    }
    if clean_ssid.len() > 32 {
        return Err(Esp32Error::Validation("SSID maksimal 32 byte.".to_string()));
    }
    if password.len() > 64 {
        return Err(Esp32Error::Validation(
            "Password maksimal 64 byte.".to_string(),
        ));
    }
    if !password.is_empty() && password.chars().count() < 8 {
        return Err(Esp32Error::Validation(
            "Password WPA/WPA2 minimal 8 karakter, atau kosongkan untuk jaringan terbuka."
                .to_string(),
        ));
    }
    Ok((clean_ssid.to_string(), password.to_string()))
}

/// Menyusun perintah compact `CHANGE_WIFI:{"ssid":...,"password":...}` (UTF-8 tanpa escape ASCII).
pub fn serialize_change_wifi_command(ssid: &str, password: &str) -> Result<String, Esp32Error> {
    let (clean_ssid, clean_password) = validate_wifi_credentials(ssid, password)?;

    #[derive(Serialize)]
    struct ChangeWifiPayload<'a> {
        ssid: &'a str,
        password: &'a str,
    }

    let payload = serde_json::to_string(&ChangeWifiPayload {
        ssid: &clean_ssid,
        password: &clean_password,
    })?;
    Ok(format!("CHANGE_WIFI:{payload}"))
}

/// Menyusun perintah v3.0 compact `SET_COMM_MODE:{"mode":"USB_DIRECT"}`.
pub fn serialize_set_comm_mode_command(mode: Esp32CommMode) -> String {
    format!("SET_COMM_MODE:{{\"mode\":\"{}\"}}", mode.as_wire_str())
}

/// Menyusun perintah compact JSON event LIVE (`{"type":"EVENT","event":"GIFT","value":5,"user":"..."}`).
/// Kompatibel di jalur TCP Wi-Fi v2.0/v3.0 maupun USB Serial v3.0.
pub fn serialize_live_event_command(
    event_type: EventType,
    value: u32,
    user: &str,
) -> Result<String, Esp32Error> {
    let clean_user: String = user.chars().take(40).collect();

    #[derive(Serialize)]
    struct LiveEventWire<'a> {
        #[serde(rename = "type")]
        kind: &'static str,
        event: &'static str,
        value: u32,
        user: &'a str,
    }

    let json = serde_json::to_string(&LiveEventWire {
        kind: "EVENT",
        event: event_type.as_str(),
        value: value.max(1),
        user: &clean_user,
    })?;
    Ok(json)
}

/// Menyusun perintah compact JSON `{"type":"TRIGGER_RELAYS","ids":[...],"duration_ms":...,"force":...,"ack":false}`
/// untuk aktivasi cepat fire-and-forget (baik via TCP Wi-Fi maupun USB Serial v3.0).
pub fn serialize_tcp_trigger_relays_command(
    target_ids: &[String],
    duration_ms: u32,
    force: bool,
    ack: bool,
) -> Result<String, Esp32Error> {
    let cleaned: Vec<&str> = target_ids
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if cleaned.is_empty() {
        return Err(Esp32Error::Validation(
            "Target ID relay tidak boleh kosong.".to_string(),
        ));
    }

    #[derive(Serialize)]
    struct TcpTriggerWire<'a> {
        #[serde(rename = "type")]
        kind: &'static str,
        ids: Vec<&'a str>,
        duration_ms: u32,
        force: bool,
        ack: bool,
    }

    Ok(serde_json::to_string(&TcpTriggerWire {
        kind: "TRIGGER_RELAYS",
        ids: cleaned,
        duration_ms,
        force,
        ack,
    })?)
}
