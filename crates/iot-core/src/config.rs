//! Penyimpanan konfigurasi aplikasi desktop persisten yang 100% backward-compatible
//! dengan `%APPDATA%\IoTTikTokLive\config.json` dari versi Python v2.0.0.

use std::fs;
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::relay::{Esp32CommMode, GiftStreakMode, RelayConfig, TriggerRule};

/// Pilihan mode tampilan antarmuka desktop (*Hybrid Light/Dark Mode*).
/// Default menggunakan `Light` agar menyatu penuh dengan logo resmi Trinity Rise berlatar putih.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiThemeMode {
    #[default]
    Light,
    Dark,
}

impl UiThemeMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "LIGHT",
            Self::Dark => "DARK",
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

impl Serialize for UiThemeMode {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for UiThemeMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "DARK" | "GELAP" => Ok(Self::Dark),
            _ => Ok(Self::Light),
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_device_id() -> String {
    "QHIRAN_TIKTOK_ESP32_01".to_string()
}
fn default_mdns_hostname() -> String {
    "qhiran-tiktok-esp32.local".to_string()
}
fn default_auth_key() -> String {
    "QHIRAN_TIKTOK_LOCAL_2026".to_string()
}
fn default_announce_port() -> u16 {
    4210
}
fn default_tcp_port() -> u16 {
    4212
}
fn default_heartbeat_interval() -> f64 {
    3.0
}
fn default_baudrate() -> String {
    "115200".to_string()
}
fn default_tiktok_provider() -> String {
    "native-webcast-rust".to_string()
}

/// Filter jenis event TikTok LIVE yang diteruskan ke ESP32.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardEventsConfig {
    #[serde(default)]
    pub comment: bool,
    #[serde(default = "default_true")]
    pub like: bool,
    #[serde(default = "default_true")]
    pub gift: bool,
    #[serde(default = "default_true")]
    pub follow: bool,
    #[serde(default = "default_true")]
    pub share: bool,
}

impl Default for ForwardEventsConfig {
    fn default() -> Self {
        Self {
            comment: false,
            like: true,
            gift: true,
            follow: true,
            share: true,
        }
    }
}

/// Struktur penuh `config.json` (16 kunci Python v2 + field aditif v3 yang opsional).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfigData {
    #[serde(default = "default_device_id")]
    pub device_id: String,
    #[serde(default = "default_mdns_hostname")]
    pub mdns_hostname: String,
    #[serde(default = "default_auth_key")]
    pub auth_key: String,
    #[serde(default = "default_announce_port")]
    pub announce_port: u16,
    #[serde(default = "default_tcp_port")]
    pub tcp_port: u16,
    #[serde(default = "default_heartbeat_interval")]
    pub heartbeat_interval: f64,
    #[serde(default)]
    pub auto_reconnect: bool,
    #[serde(default = "default_true")]
    pub auto_check_library_updates: bool,
    #[serde(default)]
    pub auto_detect_live_on_startup: bool,
    #[serde(default = "default_baudrate")]
    pub default_baudrate: String,
    #[serde(default)]
    pub last_username: String,
    #[serde(default)]
    pub last_manual_ip: String,
    #[serde(default)]
    pub forward_events: ForwardEventsConfig,
    #[serde(default)]
    pub gift_streak_mode: GiftStreakMode,
    #[serde(default)]
    pub relays: Vec<RelayConfig>,
    #[serde(default)]
    pub trigger_rules: Vec<TriggerRule>,

    // --- Field aditif versi Rust v3 (selalu punya default agar file v2 langsung terbaca) ---
    #[serde(default)]
    pub esp32_comm_mode: Esp32CommMode,
    #[serde(default = "default_tiktok_provider")]
    pub tiktok_provider: String,
    #[serde(default)]
    pub euler_api_key: String,
    #[serde(default)]
    pub last_serial_port: String,
    #[serde(default)]
    pub ui_theme: UiThemeMode,
}

impl Default for AppConfigData {
    fn default() -> Self {
        Self {
            device_id: default_device_id(),
            mdns_hostname: default_mdns_hostname(),
            auth_key: default_auth_key(),
            announce_port: default_announce_port(),
            tcp_port: default_tcp_port(),
            heartbeat_interval: default_heartbeat_interval(),
            auto_reconnect: false,
            auto_check_library_updates: true,
            auto_detect_live_on_startup: false,
            default_baudrate: default_baudrate(),
            last_username: String::new(),
            last_manual_ip: String::new(),
            forward_events: ForwardEventsConfig::default(),
            gift_streak_mode: GiftStreakMode::StreakTotal,
            relays: Vec::new(),
            trigger_rules: Vec::new(),
            esp32_comm_mode: Esp32CommMode::UsbDirect,
            tiktok_provider: default_tiktok_provider(),
            euler_api_key: String::new(),
            last_serial_port: String::new(),
            ui_theme: UiThemeMode::Light,
        }
    }
}

/// Menentukan lokasi standar `config.json` lintas platform, 100% kompatibel dengan Python v2.
pub fn get_default_config_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata)
                .join("IoTTikTokLive")
                .join("config.json");
        }
    }

    if let Some(base_dirs) = BaseDirs::new() {
        return base_dirs
            .home_dir()
            .join(".config")
            .join("iot_tiktok_live")
            .join("config.json");
    }

    PathBuf::from("config.json")
}

/// Manajer baca/tulis atomik untuk `config.json` dengan cadangan otomatis satu kali (`*.v2.bak`).
#[derive(Debug, Clone)]
pub struct AppConfig {
    path: PathBuf,
    data: AppConfigData,
    needs_v2_backup: bool,
}

impl AppConfig {
    /// Memuat konfigurasi dari `config_path` (atau path default OS bila `None`).
    /// Jika file belum ada atau JSON rusak, otomatis kembali ke nilai default tanpa crash.
    pub fn load_or_default(config_path: Option<PathBuf>) -> Self {
        let path = config_path.unwrap_or_else(get_default_config_path);
        let mut cfg = Self {
            path,
            data: AppConfigData::default(),
            needs_v2_backup: false,
        };
        cfg.reload();
        cfg
    }

    /// Membaca ulang file dari disk dan menggabungkannya dengan nilai default.
    pub fn reload(&mut self) {
        self.data = AppConfigData::default();
        self.needs_v2_backup = false;

        let Ok(content) = fs::read_to_string(&self.path) else {
            return;
        };
        let Ok(raw_value) = serde_json::from_str::<serde_json::Value>(&content) else {
            return;
        };
        let Some(obj) = raw_value.as_object() else {
            return;
        };

        // Tandai untuk backup satu kali jika ini file peninggalan Python v2 (belum memiliki kunci v3).
        let has_v3_keys =
            obj.contains_key("esp32_comm_mode") || obj.contains_key("tiktok_provider");
        if !has_v3_keys {
            self.needs_v2_backup = true;
        }

        if let Ok(parsed) = serde_json::from_value::<AppConfigData>(raw_value) {
            self.data = parsed;
        }
    }

    /// Menyimpan konfigurasi aktif secara atomik (`.tmp` + rename) dengan backup otomatis file v2.
    pub fn save(&mut self) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        if self.needs_v2_backup && self.path.exists() {
            let backup_path = v2_backup_path(&self.path);
            if !backup_path.exists() {
                let _ = fs::copy(&self.path, &backup_path);
            }
            self.needs_v2_backup = false;
        }

        let payload = serde_json::to_string_pretty(&self.data)?;
        let tmp_path = temp_config_path(&self.path);
        fs::write(&tmp_path, payload)?;

        if let Err(rename_err) = fs::rename(&tmp_path, &self.path) {
            // Fallback Windows jika target sedang dibuka sesaat atau filesystem tidak mendukung overwrite rename
            if let Err(copy_err) = fs::copy(&tmp_path, &self.path) {
                let _ = fs::remove_file(&tmp_path);
                return Err(CoreError::Io(
                    if copy_err.kind() != std::io::ErrorKind::Other {
                        copy_err
                    } else {
                        rename_err
                    },
                ));
            }
            let _ = fs::remove_file(&tmp_path);
        }

        Ok(())
    }

    /// Mengembalikan seluruh pengaturan ke nilai default dan langsung menyimpannya ke disk.
    pub fn reset_defaults(&mut self) -> Result<(), CoreError> {
        self.data = AppConfigData::default();
        self.save()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn data(&self) -> &AppConfigData {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut AppConfigData {
        &mut self.data
    }
}

fn v2_backup_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".v2.bak");
    PathBuf::from(os)
}

fn temp_config_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}
