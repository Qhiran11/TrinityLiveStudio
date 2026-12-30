//! State antarmuka terpusat untuk seluruh 4 halaman & 5 dialog `Trinity Live Studio`.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use iot_core::{
    AppConfig, EventType, MatchMode, RateLimiterStats, RelayConfig, SpamMode, StreamerDatabase,
    StreamerRecord, TargetMode, TriggerRule,
};
use iot_esp32::{ActiveTransport, BoardInfo, LineEnding, TransportStatusSnapshot, WifiNetworkInfo};
use iot_security::{ApplicationSignatureReport, UpdateCheckResult};

use crate::bridge::{ActivityLogEntry, BackendBridge, UiCommand};

pub const MAX_LOG_ENTRIES: usize = 2_000;

/// 4 halaman navigasi utama pada Left Sidebar Minimalis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    LiveMonitor,
    Actuator,
    Esp32Device,
    Settings,
}

impl NavPage {
    pub const ALL: [Self; 4] = [
        Self::LiveMonitor,
        Self::Actuator,
        Self::Esp32Device,
        Self::Settings,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::LiveMonitor => "Live Monitor",
            Self::Actuator => "Aktuator & Kombo",
            Self::Esp32Device => "Perangkat ESP32",
            Self::Settings => "Pengaturan",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::LiveMonitor => "Pantau interaksi TikTok LIVE & teruskan real-time ke aktuator",
            Self::Actuator => "Atur hingga 16 channel output pin & 32 aturan pemicu/kombo",
            Self::Esp32Device => "Mode Smart Hybrid USB/Wi-Fi, pemindai board & Serial Monitor",
            Self::Settings => "Protokol perangkat, pembaruan konektor mandiri & keaslian lisensi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActuatorSubTab {
    Outputs,
    TriggerRules,
}

#[derive(Debug, Clone)]
pub struct SerialLogLine {
    pub timestamp: String,
    pub direction: &'static str,
    pub text: String,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct ToastBanner {
    pub is_error: bool,
    pub message: String,
    pub created_at: Instant,
}

/// Form editor channel output relay.
#[derive(Debug, Clone)]
pub struct RelayEditorForm {
    pub editing_index: Option<usize>,
    pub id: String,
    pub name: String,
    pub note: String,
    pub pin: i32,
    pub active_low: bool,
    pub enabled: bool,
    pub event: EventType,
    pub min_threshold: u32,
    pub duration_ms: u32,
    pub cooldown_ms: u32,
    pub max_duration_ms: u32,
    pub spam_mode: SpamMode,
    pub max_queue: u32,
}

impl Default for RelayEditorForm {
    fn default() -> Self {
        Self {
            editing_index: None,
            id: String::new(),
            name: String::new(),
            note: String::new(),
            pin: 22,
            active_low: false,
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
}

impl RelayEditorForm {
    pub fn from_relay(index: usize, r: &RelayConfig) -> Self {
        Self {
            editing_index: Some(index),
            id: r.id.clone(),
            name: r.name.clone(),
            note: r.note.clone(),
            pin: r.pin,
            active_low: r.active_low,
            enabled: r.enabled,
            event: r.event,
            min_threshold: r.min_threshold,
            duration_ms: r.duration_ms,
            cooldown_ms: r.cooldown_ms,
            max_duration_ms: r.max_duration_ms,
            spam_mode: r.spam_mode,
            max_queue: r.max_queue,
        }
    }

    pub fn to_relay(&self) -> RelayConfig {
        RelayConfig {
            id: self.id.clone(),
            name: self.name.clone(),
            note: self.note.clone(),
            pin: self.pin,
            active_low: self.active_low,
            enabled: self.enabled,
            event: self.event,
            min_threshold: self.min_threshold,
            duration_ms: self.duration_ms,
            cooldown_ms: self.cooldown_ms,
            max_duration_ms: self.max_duration_ms,
            spam_mode: self.spam_mode,
            max_queue: self.max_queue,
        }
    }
}

/// Form editor aturan pemicu & kombo.
#[derive(Debug, Clone)]
pub struct RuleEditorForm {
    pub editing_index: Option<usize>,
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub event: EventType,
    pub match_mode: MatchMode,
    pub min_value: u32,
    pub max_value: u32,
    pub gift_name: String,
    pub target_mode: TargetMode,
    pub target_ids: Vec<String>,
    pub duration_override_ms: u32,
    pub cooldown_ms: u32,
}

impl Default for RuleEditorForm {
    fn default() -> Self {
        Self {
            editing_index: None,
            id: String::new(),
            name: String::new(),
            enabled: true,
            event: EventType::Gift,
            match_mode: MatchMode::Exact,
            min_value: 1,
            max_value: 1,
            gift_name: String::new(),
            target_mode: TargetMode::Selected,
            target_ids: Vec::new(),
            duration_override_ms: 0,
            cooldown_ms: 0,
        }
    }
}

impl RuleEditorForm {
    pub fn from_rule(index: usize, tr: &TriggerRule) -> Self {
        Self {
            editing_index: Some(index),
            id: tr.id.clone(),
            name: tr.name.clone(),
            enabled: tr.enabled,
            event: tr.event,
            match_mode: tr.match_mode,
            min_value: tr.min_value,
            max_value: tr.max_value,
            gift_name: tr.gift_name.clone(),
            target_mode: tr.target_mode,
            target_ids: tr.target_ids.clone(),
            duration_override_ms: tr.duration_override_ms,
            cooldown_ms: tr.cooldown_ms,
        }
    }

    pub fn to_rule(&self) -> TriggerRule {
        TriggerRule {
            id: self.id.clone(),
            name: self.name.clone(),
            enabled: self.enabled,
            event: self.event,
            match_mode: self.match_mode,
            min_value: self.min_value,
            max_value: self.max_value,
            gift_name: self.gift_name.clone(),
            target_mode: self.target_mode,
            target_ids: self.target_ids.clone(),
            duration_override_ms: self.duration_override_ms,
            cooldown_ms: self.cooldown_ms,
        }
    }
}

/// State dialog Simulator Uji Aturan.
#[derive(Debug, Clone)]
pub struct SimulatorState {
    pub open: bool,
    pub event: EventType,
    pub value: u32,
    pub gift_name: String,
}

impl Default for SimulatorState {
    fn default() -> Self {
        Self {
            open: false,
            event: EventType::Gift,
            value: 200,
            gift_name: String::new(),
        }
    }
}

/// Seluruh state aplikasi desktop yang hidup selama sesi.
pub struct AppState {
    pub current_page: NavPage,
    pub config: AppConfig,
    pub streamer_db: Arc<StreamerDatabase>,
    pub streamers: Vec<StreamerRecord>,
    pub bridge: BackendBridge,

    // --- Toast & status global ---
    pub toast: Option<ToastBanner>,
    pub transport_snapshot: Option<TransportStatusSnapshot>,

    // --- Live Monitor ---
    pub username_input: String,
    pub new_streamer_label: String,
    pub live_running: bool,
    pub live_status_label: String,
    pub live_room_id: Option<u64>,
    pub manual_ip_input: String,
    pub total_comments: u64,
    pub total_likes: u64,
    pub total_gifts: u64,
    pub total_follows_shares: u64,
    pub rate_limiter_stats: RateLimiterStats,
    pub activity_logs: VecDeque<ActivityLogEntry>,
    pub log_auto_scroll: bool,

    // --- Aktuator & Kombo + 3 Dialog ---
    pub actuator_tab: ActuatorSubTab,
    pub relay_form: RelayEditorForm,
    pub rule_form: RuleEditorForm,
    pub simulator: SimulatorState,
    pub profile_dialog_open: bool,
    pub wiring_dialog_open: bool,

    // --- Perangkat ESP32 (USB + Wi-Fi + Serial Monitor) + Board Scanner Dialog ---
    pub usb_boards: Vec<BoardInfo>,
    pub selected_usb_port: String,
    pub selected_baudrate: String,
    pub wifi_ssid_input: String,
    pub wifi_pass_input: String,
    pub wifi_pass_visible: bool,
    pub scanned_wifi_networks: Vec<WifiNetworkInfo>,
    pub wifi_picker_open: bool,
    pub device_info_json: Option<serde_json::Value>,
    pub serial_logs: VecDeque<SerialLogLine>,
    pub serial_auto_scroll: bool,
    pub serial_send_input: String,
    pub serial_line_ending: LineEnding,
    pub board_scanner_open: bool,
    pub last_board_scan_at: Instant,

    // --- Pengaturan & Digital Signature Dialog ---
    pub auth_key_visible: bool,
    pub euler_key_visible: bool,
    pub signature_dialog_open: bool,
    pub signature_report: Option<ApplicationSignatureReport>,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_check_result: Option<UpdateCheckResult>,
    pub update_status_text: String,
    pub update_status_is_error: bool,
}

impl AppState {
    pub fn active_transport(&self) -> ActiveTransport {
        self.transport_snapshot
            .as_ref()
            .map_or(ActiveTransport::None, |s| s.active_transport)
    }

    pub fn is_usb_connected(&self) -> bool {
        self.transport_snapshot
            .as_ref()
            .is_some_and(|s| s.usb.connected)
    }

    pub fn is_wifi_connected(&self) -> bool {
        self.transport_snapshot
            .as_ref()
            .is_some_and(|s| s.wifi.connected)
    }

    pub fn push_toast(&mut self, is_error: bool, message: impl Into<String>) {
        self.toast = Some(ToastBanner {
            is_error,
            message: message.into(),
            created_at: Instant::now(),
        });
    }

    pub fn push_activity_log(&mut self, entry: ActivityLogEntry) {
        if self.activity_logs.len() >= MAX_LOG_ENTRIES {
            self.activity_logs.pop_front();
        }
        self.activity_logs.push_back(entry);
    }

    pub fn push_serial_log(&mut self, line: SerialLogLine) {
        if self.serial_logs.len() >= MAX_LOG_ENTRIES {
            self.serial_logs.pop_front();
        }
        self.serial_logs.push_back(line);
    }

    pub fn refresh_streamers(&mut self) {
        if let Ok(list) = self.streamer_db.list_streamers() {
            self.streamers = list;
        }
    }

    pub fn save_and_sync_config(&mut self) {
        if let Err(err) = self.config.save() {
            self.push_toast(true, format!("Gagal menyimpan konfigurasi: {err}"));
        }
        self.bridge.send(UiCommand::SyncRuntimeConfig(Box::new(
            self.config.data().clone(),
        )));
    }
}
