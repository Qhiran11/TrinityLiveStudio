//! Pemindai board USB-Serial bergaya Arduino IDE:
//! 14 pasangan VID:PID chip ESP32, 10 keyword fallback, pengurutan ESP32 di atas,
//! serta diffing hot-plug (`added` / `removed`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serialport::SerialPortType;

use crate::error::Esp32Error;

/// Daftar 14 pasangan `(VID, PID)` chip USB-UART / Native USB ESP32 (paritas 100% Python v2).
pub const KNOWN_USB_CHIPS: &[(u16, u16, &str, &str, bool)] = &[
    (
        0x303A,
        0x1001,
        "ESP32-S3 / C3 / C6 (Native USB)",
        "Espressif JTAG/Serial",
        true,
    ),
    (
        0x303A,
        0x0002,
        "ESP32-S2 (Native USB)",
        "Espressif ESP32-S2",
        true,
    ),
    (
        0x303A,
        0x0009,
        "ESP32-S3 (Native USB)",
        "Espressif ESP32-S3",
        true,
    ),
    (0x303A, 0x80D1, "ESP32-S3 DevKit", "Espressif USB", true),
    (
        0x10C4,
        0xEA60,
        "ESP32 Dev Module (CP210x)",
        "Silicon Labs CP210x",
        true,
    ),
    (
        0x10C4,
        0xEA70,
        "ESP32 Dev Module (CP2105)",
        "Silicon Labs CP2105",
        true,
    ),
    (
        0x10C4,
        0xEA71,
        "ESP32 Dev Module (CP2108)",
        "Silicon Labs CP2108",
        true,
    ),
    (
        0x1A86,
        0x7523,
        "ESP32 Dev Module (CH340)",
        "WCH CH340",
        true,
    ),
    (
        0x1A86,
        0x55D4,
        "ESP32 Dev Module (CH9102)",
        "WCH CH9102",
        true,
    ),
    (
        0x1A86,
        0x5523,
        "ESP32 Dev Module (CH341)",
        "WCH CH341",
        true,
    ),
    (
        0x0403,
        0x6001,
        "ESP32 / USB-UART (FT232R)",
        "FTDI FT232R",
        true,
    ),
    (
        0x0403,
        0x6010,
        "ESP32 / USB-UART (FT2232)",
        "FTDI FT2232",
        true,
    ),
    (
        0x0403,
        0x6015,
        "ESP32 / USB-UART (FT231X)",
        "FTDI FT231X",
        true,
    ),
    (
        0x067B,
        0x2303,
        "USB-Serial (PL2303)",
        "Prolific PL2303",
        false,
    ),
];

/// 10 keyword deskripsi fallback untuk board USB-UART tanpa metadata VID/PID lengkap.
pub const ESP32_DESCRIPTION_KEYWORDS: &[&str] = &[
    "esp32",
    "espressif",
    "cp210",
    "silicon labs",
    "ch340",
    "ch9102",
    "ch341",
    "ft232",
    "ftdi",
    "usb-enhanced-serial",
];

/// Metadata mentah sebuah port serial OS (mockable pada unit test).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSerialPortInfo {
    pub device: String,
    pub description: Option<String>,
    pub manufacturer: Option<String>,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub serial_number: Option<String>,
    pub hwid: Option<String>,
}

/// Hasil identifikasi & klasifikasi board USB-Serial untuk UI & auto-select.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardInfo {
    pub device: String,
    pub board_name: String,
    pub chip_label: String,
    pub is_esp32: bool,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub vid_pid: String,
    pub description: String,
    pub manufacturer: String,
    pub serial_number: String,
    pub hwid: String,
    pub display_label: String,
}

/// Selisih hot-plug antar dua hasil pindaian board USB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardScanDiff {
    pub added: Vec<BoardInfo>,
    pub removed: Vec<String>,
}

/// Trait abstraksi enumerasi port serial OS agar 100% dapat di-mock tanpa hardware.
pub trait SerialPortEnumerator: Send + Sync {
    fn list_ports(&self) -> Result<Vec<RawSerialPortInfo>, Esp32Error>;
}

/// Implementasi nyata enumerator port serial menggunakan `serialport::available_ports()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemSerialPortEnumerator;

impl SerialPortEnumerator for SystemSerialPortEnumerator {
    fn list_ports(&self) -> Result<Vec<RawSerialPortInfo>, Esp32Error> {
        let ports = serialport::available_ports()
            .map_err(|e| Esp32Error::Serial(format!("gagal memindai port USB: {e}")))?;

        let mut result = Vec::with_capacity(ports.len());
        for port in ports {
            let raw = match port.port_type {
                SerialPortType::UsbPort(usb) => {
                    let hwid = format!("USB VID:PID={:04X}:{:04X}", usb.vid, usb.pid);
                    RawSerialPortInfo {
                        device: port.port_name,
                        description: usb.product,
                        manufacturer: usb.manufacturer,
                        vid: Some(usb.vid),
                        pid: Some(usb.pid),
                        serial_number: usb.serial_number,
                        hwid: Some(hwid),
                    }
                }
                SerialPortType::PciPort => RawSerialPortInfo {
                    device: port.port_name,
                    description: Some("PCI Serial Port".to_string()),
                    manufacturer: None,
                    vid: None,
                    pid: None,
                    serial_number: None,
                    hwid: Some("PCI".to_string()),
                },
                SerialPortType::BluetoothPort => RawSerialPortInfo {
                    device: port.port_name,
                    description: Some("Bluetooth Serial Port".to_string()),
                    manufacturer: None,
                    vid: None,
                    pid: None,
                    serial_number: None,
                    hwid: Some("BLUETOOTH".to_string()),
                },
                SerialPortType::Unknown => RawSerialPortInfo {
                    device: port.port_name,
                    description: None,
                    manufacturer: None,
                    vid: None,
                    pid: None,
                    serial_number: None,
                    hwid: None,
                },
            };
            result.push(raw);
        }

        Ok(result)
    }
}

/// Mengklasifikasikan chip USB-UART/Native USB berdasarkan VID:PID, vendor Espressif, atau keyword.
pub fn classify_usb_chip(
    vid: Option<u16>,
    pid: Option<u16>,
    description: &str,
    manufacturer: &str,
) -> (String, String, bool) {
    if let (Some(v), Some(p)) = (vid, pid) {
        if let Some(&(_, _, board, chip, is_esp)) = KNOWN_USB_CHIPS
            .iter()
            .find(|&&(kv, kp, _, _, _)| kv == v && kp == p)
        {
            return (board.to_string(), chip.to_string(), is_esp);
        }
    }

    if vid == Some(0x303A) {
        return (
            "ESP32 (Espressif Native USB)".to_string(),
            "Espressif USB".to_string(),
            true,
        );
    }

    let combined = format!("{description} {manufacturer}").to_lowercase();
    if ESP32_DESCRIPTION_KEYWORDS
        .iter()
        .any(|kw| combined.contains(kw))
    {
        let chip_label = if manufacturer.trim().is_empty() || manufacturer == "-" {
            "USB-UART".to_string()
        } else {
            manufacturer.to_string()
        };
        return (format!("ESP32 ({description})"), chip_label, true);
    }

    let chip_label = if manufacturer.trim().is_empty() || manufacturer == "-" {
        "Serial Port".to_string()
    } else {
        manufacturer.to_string()
    };
    (description.to_string(), chip_label, false)
}

/// Mengubah metadata mentah port serial menjadi [`BoardInfo`] lengkap.
pub fn identify_board(port: &RawSerialPortInfo) -> BoardInfo {
    let description = port
        .description
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("USB Serial Device")
        .to_string();
    let manufacturer = port
        .manufacturer
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("-")
        .to_string();
    let serial_number = port
        .serial_number
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("-")
        .to_string();
    let hwid = port
        .hwid
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("-")
        .to_string();

    let (board_name, chip_label, is_esp32) =
        classify_usb_chip(port.vid, port.pid, &description, &manufacturer);

    let vid_pid = match (port.vid, port.pid) {
        (Some(v), Some(p)) => format!("{v:04X}:{p:04X}"),
        _ => "-".to_string(),
    };
    let display_label = format!("{} — {board_name}", port.device);

    BoardInfo {
        device: port.device.clone(),
        board_name,
        chip_label,
        is_esp32,
        vid: port.vid,
        pid: port.pid,
        vid_pid,
        description,
        manufacturer,
        serial_number,
        hwid,
        display_label,
    }
}

/// Memindai seluruh port USB/Serial sistem dan mengurutkan board ESP32 di posisi teratas.
pub fn scan_boards() -> Result<Vec<BoardInfo>, Esp32Error> {
    scan_boards_with(&SystemSerialPortEnumerator)
}

/// Memindai port menggunakan enumerator kustom (atau mock) dengan pengurutan ESP32 di atas.
pub fn scan_boards_with(
    enumerator: &dyn SerialPortEnumerator,
) -> Result<Vec<BoardInfo>, Esp32Error> {
    let mut boards: Vec<BoardInfo> = enumerator
        .list_ports()?
        .iter()
        .map(identify_board)
        .collect();
    boards.sort_by(|a, b| {
        (!a.is_esp32)
            .cmp(&(!b.is_esp32))
            .then_with(|| a.device.cmp(&b.device))
    });
    Ok(boards)
}

/// Menghitung perangkat yang baru tercolok (`added`) dan baru dicabut (`removed`).
pub fn diff_boards(previous: &[BoardInfo], current: &[BoardInfo]) -> BoardScanDiff {
    let prev_set: HashSet<&str> = previous.iter().map(|b| b.device.as_str()).collect();
    let curr_set: HashSet<&str> = current.iter().map(|b| b.device.as_str()).collect();

    let added = current
        .iter()
        .filter(|b| !prev_set.contains(b.device.as_str()))
        .cloned()
        .collect();
    let removed = previous
        .iter()
        .filter(|b| !curr_set.contains(b.device.as_str()))
        .map(|b| b.device.clone())
        .collect();

    BoardScanDiff { added, removed }
}

/// Memeriksa apakah nama port tertentu masih terdeteksi secara fisik oleh OS.
pub fn is_port_present_with(enumerator: &dyn SerialPortEnumerator, port_name: &str) -> bool {
    let trimmed = port_name.trim();
    if trimmed.is_empty() {
        return false;
    }
    enumerator
        .list_ports()
        .map(|ports| ports.iter().any(|p| p.device == trimmed))
        .unwrap_or(false)
}
