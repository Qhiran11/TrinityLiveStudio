//! Skema & validasi 2-lapisan: Channel Output Relay (maks. 16) + Aturan Pemicu & Kombo (maks. 32),
//! serta serialisasi perintah protokol wire ESP32 (`SET_RELAYS`, `TEST_RELAY`, `TRIGGER_RELAYS`).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::gpio::validate_gpio_pin;

pub const MAX_RELAYS: usize = 16;
pub const MAX_TRIGGER_RULES: usize = 32;
pub const MIN_DURATION_MS: u32 = 50;
pub const MAX_DURATION_MS: u32 = 300_000;
pub const MAX_COOLDOWN_MS: u32 = 300_000;
pub const MAX_TEST_DURATION_MS: u32 = 15_000;
pub const MAX_QUEUE_LIMIT: u32 = 20;
pub const MAX_TRIGGER_VALUE: u32 = 1_000_000;

/// Jenis event TikTok LIVE yang dapat memicu aktuator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EventType {
    Like,
    Gift,
    Follow,
    Share,
    Comment,
}

impl<'de> Deserialize<'de> for EventType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse_lossy(&raw).ok_or_else(|| {
            serde::de::Error::custom(format!("Event pemicu '{}' tidak valid.", raw.trim()))
        })
    }
}

impl EventType {
    pub const ALL: [Self; 5] = [
        Self::Like,
        Self::Gift,
        Self::Follow,
        Self::Share,
        Self::Comment,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Like => "LIKE",
            Self::Gift => "GIFT",
            Self::Follow => "FOLLOW",
            Self::Share => "SHARE",
            Self::Comment => "COMMENT",
        }
    }

    pub const fn label_id(self) -> &'static str {
        match self {
            Self::Like => "Like (Tap-Tap)",
            Self::Gift => "Gift (Koin)",
            Self::Follow => "Follow",
            Self::Share => "Share",
            Self::Comment => "Komentar",
        }
    }

    pub fn parse_lossy(raw: &str) -> Option<Self> {
        match raw.trim().to_uppercase().as_str() {
            "LIKE" => Some(Self::Like),
            "GIFT" => Some(Self::Gift),
            "FOLLOW" => Some(Self::Follow),
            "SHARE" => Some(Self::Share),
            "COMMENT" => Some(Self::Comment),
            _ => None,
        }
    }
}

/// Perilaku anti-spam ketika relay sedang menyala atau dalam masa jeda cooldown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum SpamMode {
    #[default]
    Ignore,
    Extend,
    Queue,
}

impl<'de> Deserialize<'de> for SpamMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "IGNORE" => Ok(Self::Ignore),
            "EXTEND" => Ok(Self::Extend),
            "QUEUE" => Ok(Self::Queue),
            other => Err(serde::de::Error::custom(format!(
                "Mode anti-spam '{other}' tidak valid."
            ))),
        }
    }
}

impl SpamMode {
    pub const ALL: [Self; 3] = [Self::Ignore, Self::Extend, Self::Queue];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ignore => "IGNORE",
            Self::Extend => "EXTEND",
            Self::Queue => "QUEUE",
        }
    }

    pub const fn label_id(self) -> &'static str {
        match self {
            Self::Ignore => "Abaikan selama aktif & jeda (Aman)",
            Self::Extend => "Perpanjang durasi (dibatasi maks.)",
            Self::Queue => "Antrekan pemicu (dibatasi maks.)",
        }
    }
}

/// Mode pencocokan nilai pemicu pada [`TriggerRule`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MatchMode {
    #[default]
    Exact,
    Min,
    Range,
    Multiple,
    GiftName,
}

impl<'de> Deserialize<'de> for MatchMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "EXACT" => Ok(Self::Exact),
            "MIN" => Ok(Self::Min),
            "RANGE" => Ok(Self::Range),
            "MULTIPLE" => Ok(Self::Multiple),
            "GIFT_NAME" => Ok(Self::GiftName),
            other => Err(serde::de::Error::custom(format!(
                "Mode pencocokan '{other}' tidak valid."
            ))),
        }
    }
}

impl MatchMode {
    pub const ALL: [Self; 5] = [
        Self::Exact,
        Self::Min,
        Self::Range,
        Self::Multiple,
        Self::GiftName,
    ];

    pub const fn label_id(self) -> &'static str {
        match self {
            Self::Exact => "Tepat (= N Koin)",
            Self::Min => "Minimal (>= N Koin)",
            Self::Range => "Rentang (Min – Maks Koin)",
            Self::Multiple => "Kelipatan (Tiap N Tap-Tap/Event)",
            Self::GiftName => "Nama Gift Tertentu",
        }
    }
}

/// Mode target channel pada [`TriggerRule`] (tertentu atau seluruh channel aktif).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum TargetMode {
    #[default]
    Selected,
    All,
}

impl<'de> Deserialize<'de> for TargetMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "SELECTED" => Ok(Self::Selected),
            "ALL" => Ok(Self::All),
            other => Err(serde::de::Error::custom(format!(
                "Mode target '{other}' tidak valid."
            ))),
        }
    }
}

/// Mode pemrosesan Gift Streak TikTok (anti double-fire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GiftStreakMode {
    #[default]
    StreakTotal,
    InstantUnit,
}

impl<'de> Deserialize<'de> for GiftStreakMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "STREAK_TOTAL" => Ok(Self::StreakTotal),
            "INSTANT_UNIT" => Ok(Self::InstantUnit),
            other => Err(serde::de::Error::custom(format!(
                "Mode gift streak '{other}' tidak valid."
            ))),
        }
    }
}

impl GiftStreakMode {
    pub const fn label_id(self) -> &'static str {
        match self {
            Self::StreakTotal => "Total Koin Akhir Streak (Akurat, Anti Double-Fire)",
            Self::InstantUnit => "Respons Instan Per Unit Gift (Anti Double-Fire)",
        }
    }
}

/// Mode komunikasi ESP32 Smart Hybrid (ADR-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Esp32CommMode {
    /// Mode default paling stabil: USB Serial langsung, radio Wi-Fi ESP32 dimatikan (`WIFI_OFF`).
    #[default]
    UsbDirect,
    /// Mode nirkabel Wi-Fi TCP (untuk rig jarak jauh > 5 m).
    WifiOnly,
    /// USB utama + Wi-Fi cadangan otomatis jika kabel USB terputus.
    HybridFailover,
}

impl<'de> Deserialize<'de> for Esp32CommMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_uppercase().as_str() {
            "USB_DIRECT" => Ok(Self::UsbDirect),
            "WIFI_ONLY" => Ok(Self::WifiOnly),
            "HYBRID_FAILOVER" => Ok(Self::HybridFailover),
            other => Err(serde::de::Error::custom(format!(
                "Mode komunikasi ESP32 '{other}' tidak valid."
            ))),
        }
    }
}

impl Esp32CommMode {
    pub const fn as_wire_str(self) -> &'static str {
        match self {
            Self::UsbDirect => "USB_DIRECT",
            Self::WifiOnly => "WIFI_ONLY",
            Self::HybridFailover => "HYBRID_FAILOVER",
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_event_gift() -> EventType {
    EventType::Gift
}
fn default_min_threshold() -> u32 {
    1
}
fn default_duration_ms() -> u32 {
    1000
}
fn default_cooldown_ms() -> u32 {
    500
}
fn default_max_queue() -> u32 {
    5
}

/// Entri konfigurasi 1 channel output relay/aktuator (kompatibel 100% dengan JSON Python v2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayConfig {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    pub pin: i32,
    #[serde(default = "default_true")]
    pub active_low: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_event_gift")]
    pub event: EventType,
    #[serde(default = "default_min_threshold")]
    pub min_threshold: u32,
    #[serde(default = "default_duration_ms")]
    pub duration_ms: u32,
    #[serde(default = "default_cooldown_ms")]
    pub cooldown_ms: u32,
    #[serde(default)]
    pub max_duration_ms: u32,
    #[serde(default)]
    pub spam_mode: SpamMode,
    #[serde(default = "default_max_queue")]
    pub max_queue: u32,
}

/// Representasi ringkas 12 field yang dikirim melalui wire `SET_RELAYS` ke NVS ESP32
/// (menghilangkan `note` lokal guna menghemat RAM/NVS ESP32).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireRelayConfig {
    pub id: String,
    pub name: String,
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

impl From<&RelayConfig> for WireRelayConfig {
    fn from(r: &RelayConfig) -> Self {
        Self {
            id: r.id.clone(),
            name: r.name.clone(),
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
}

/// Aturan pemicu lapisan kedua (single output maupun kombo multi-output / ALL).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerRule {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_event_gift")]
    pub event: EventType,
    #[serde(default)]
    pub match_mode: MatchMode,
    #[serde(default = "default_min_threshold")]
    pub min_value: u32,
    #[serde(default)]
    pub max_value: u32,
    #[serde(default)]
    pub gift_name: String,
    #[serde(default)]
    pub target_mode: TargetMode,
    #[serde(default)]
    pub target_ids: Vec<String>,
    #[serde(default)]
    pub duration_override_ms: u32,
    #[serde(default)]
    pub cooldown_ms: u32,
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    s.trim().chars().take(max_chars).collect()
}

/// Memvalidasi dan menormalisasi satu entri [`RelayConfig`].
pub fn validate_relay_entry(
    entry: &RelayConfig,
    fallback_index: usize,
) -> Result<RelayConfig, CoreError> {
    validate_gpio_pin(entry.pin)?;

    let name = entry.name.trim();
    if name.is_empty() {
        return Err(CoreError::InvalidRelay(
            "Nama komponen/alat tidak boleh kosong.".to_string(),
        ));
    }
    if name.chars().count() > 40 {
        return Err(CoreError::InvalidRelay(
            "Nama komponen maksimal 40 karakter.".to_string(),
        ));
    }

    if !(MIN_DURATION_MS..=MAX_DURATION_MS).contains(&entry.duration_ms) {
        return Err(CoreError::InvalidRelay(
            "Durasi nyala harus antara 50 ms hingga 300.000 ms (5 menit).".to_string(),
        ));
    }
    if entry.cooldown_ms > MAX_COOLDOWN_MS {
        return Err(CoreError::InvalidRelay(
            "Jeda anti-spam (cooldown) harus antara 0 hingga 300.000 ms.".to_string(),
        ));
    }
    if !(1..=MAX_TRIGGER_VALUE).contains(&entry.min_threshold) {
        return Err(CoreError::InvalidRelay(format!(
            "Ambang batas minimal (threshold) harus antara 1 hingga {MAX_TRIGGER_VALUE}."
        )));
    }

    let max_duration_ms = if entry.max_duration_ms == 0 {
        entry.duration_ms.saturating_mul(3).min(MAX_DURATION_MS)
    } else {
        entry.max_duration_ms
    };
    if max_duration_ms < entry.duration_ms || max_duration_ms > MAX_DURATION_MS {
        return Err(CoreError::InvalidRelay(
            "Durasi maksimal mode Perpanjang harus >= durasi nyala dan <= 300.000 ms.".to_string(),
        ));
    }

    if !(1..=MAX_QUEUE_LIMIT).contains(&entry.max_queue) {
        return Err(CoreError::InvalidRelay(format!(
            "Batas antrean maksimal harus antara 1 hingga {MAX_QUEUE_LIMIT}."
        )));
    }

    let id = {
        let trimmed = entry.id.trim();
        if trimmed.is_empty() {
            format!("relay_{fallback_index}")
        } else {
            trimmed.to_string()
        }
    };

    Ok(RelayConfig {
        id,
        name: name.to_string(),
        note: truncate_chars(&entry.note, 80),
        pin: entry.pin,
        active_low: entry.active_low,
        enabled: entry.enabled,
        event: entry.event,
        min_threshold: entry.min_threshold,
        duration_ms: entry.duration_ms,
        cooldown_ms: entry.cooldown_ms,
        max_duration_ms,
        spam_mode: entry.spam_mode,
        max_queue: entry.max_queue,
    })
}

/// Memvalidasi daftar konfigurasi relay (maks. 16, tolak konflik pin, dedup ID).
pub fn validate_relays_list(relays: &[RelayConfig]) -> Result<Vec<RelayConfig>, CoreError> {
    if relays.len() > MAX_RELAYS {
        return Err(CoreError::InvalidRelay(format!(
            "Maksimal {MAX_RELAYS} komponen relay/aktuator yang didukung."
        )));
    }

    let mut normalized = Vec::with_capacity(relays.len());
    let mut used_pins: HashMap<i32, String> = HashMap::new();
    let mut used_ids: HashSet<String> = HashSet::new();

    for (i, item) in relays.iter().enumerate() {
        let idx = i + 1;
        let mut norm = validate_relay_entry(item, idx)
            .map_err(|e| CoreError::InvalidRelay(format!("Entri #{idx}: {e}")))?;

        if let Some(owner) = used_pins.get(&norm.pin) {
            return Err(CoreError::InvalidRelay(format!(
                "Konflik pin: GPIO {} sudah digunakan oleh '{owner}'.",
                norm.pin
            )));
        }
        used_pins.insert(norm.pin, norm.name.clone());

        while used_ids.contains(&norm.id) {
            norm.id = format!("{}_{idx}", norm.id);
        }
        used_ids.insert(norm.id.clone());
        normalized.push(norm);
    }

    Ok(normalized)
}

/// Memvalidasi dan menormalisasi satu [`TriggerRule`].
pub fn validate_trigger_rule(
    rule: &TriggerRule,
    fallback_index: usize,
    valid_relay_ids: Option<&HashSet<String>>,
) -> Result<TriggerRule, CoreError> {
    let name = rule.name.trim();
    if name.is_empty() {
        return Err(CoreError::InvalidTriggerRule(
            "Nama aturan pemicu tidak boleh kosong.".to_string(),
        ));
    }
    if name.chars().count() > 50 {
        return Err(CoreError::InvalidTriggerRule(
            "Nama aturan maksimal 50 karakter.".to_string(),
        ));
    }

    if !(1..=MAX_TRIGGER_VALUE).contains(&rule.min_value) {
        return Err(CoreError::InvalidTriggerRule(format!(
            "Nilai target pemicu harus antara 1 hingga {MAX_TRIGGER_VALUE}."
        )));
    }

    let max_value = if rule.match_mode == MatchMode::Range {
        if rule.max_value < rule.min_value || rule.max_value > MAX_TRIGGER_VALUE {
            return Err(CoreError::InvalidTriggerRule(
                "Nilai maksimum rentang harus >= nilai minimum.".to_string(),
            ));
        }
        rule.max_value
    } else {
        rule.min_value
    };

    if rule.duration_override_ms != 0
        && !(MIN_DURATION_MS..=MAX_DURATION_MS).contains(&rule.duration_override_ms)
    {
        return Err(CoreError::InvalidTriggerRule(
            "Durasi override harus 0 (ikuti durasi channel) atau 50..300.000 ms.".to_string(),
        ));
    }
    if rule.cooldown_ms > MAX_COOLDOWN_MS {
        return Err(CoreError::InvalidTriggerRule(
            "Cooldown aturan harus antara 0 hingga 300.000 ms.".to_string(),
        ));
    }

    let gift_name = truncate_chars(&rule.gift_name, 50);
    if rule.match_mode == MatchMode::GiftName && gift_name.is_empty() {
        return Err(CoreError::InvalidTriggerRule(
            "Nama Gift wajib diisi untuk mode pencocokan Nama Gift.".to_string(),
        ));
    }

    let target_ids = match rule.target_mode {
        TargetMode::All => Vec::new(),
        TargetMode::Selected => {
            let mut cleaned = Vec::new();
            for raw in &rule.target_ids {
                let id = raw.trim();
                if !id.is_empty() && !cleaned.iter().any(|existing: &String| existing == id) {
                    cleaned.push(id.to_string());
                }
            }
            if cleaned.is_empty() {
                return Err(CoreError::InvalidTriggerRule(
                    "Pilih minimal 1 channel output (atau pilih mode SEMUA CHANNEL).".to_string(),
                ));
            }
            if let Some(valid_set) = valid_relay_ids {
                let missing: Vec<&str> = cleaned
                    .iter()
                    .filter(|id| !valid_set.contains(id.as_str()))
                    .map(String::as_str)
                    .collect();
                if !missing.is_empty() {
                    return Err(CoreError::InvalidTriggerRule(format!(
                        "Target channel tidak ditemukan: {}.",
                        missing.join(", ")
                    )));
                }
            }
            cleaned
        }
    };

    let id = {
        let trimmed = rule.id.trim();
        if trimmed.is_empty() {
            format!("rule_{fallback_index}")
        } else {
            trimmed.to_string()
        }
    };

    Ok(TriggerRule {
        id,
        name: name.to_string(),
        enabled: rule.enabled,
        event: rule.event,
        match_mode: rule.match_mode,
        min_value: rule.min_value,
        max_value,
        gift_name,
        target_mode: rule.target_mode,
        target_ids,
        duration_override_ms: rule.duration_override_ms,
        cooldown_ms: rule.cooldown_ms,
    })
}

/// Memvalidasi seluruh daftar aturan pemicu & kombo (maks. 32).
pub fn validate_trigger_rules_list(
    rules: &[TriggerRule],
    relays: Option<&[RelayConfig]>,
) -> Result<Vec<TriggerRule>, CoreError> {
    if rules.len() > MAX_TRIGGER_RULES {
        return Err(CoreError::InvalidTriggerRule(format!(
            "Maksimal {MAX_TRIGGER_RULES} aturan pemicu yang didukung."
        )));
    }

    let valid_ids: Option<HashSet<String>> =
        relays.map(|list| list.iter().map(|r| r.id.clone()).collect());

    let mut normalized = Vec::with_capacity(rules.len());
    let mut used_ids: HashSet<String> = HashSet::new();

    for (i, item) in rules.iter().enumerate() {
        let idx = i + 1;
        let mut norm = validate_trigger_rule(item, idx, valid_ids.as_ref())
            .map_err(|e| CoreError::InvalidTriggerRule(format!("Aturan #{idx}: {e}")))?;
        while used_ids.contains(&norm.id) {
            norm.id = format!("{}_{idx}", norm.id);
        }
        used_ids.insert(norm.id.clone());
        normalized.push(norm);
    }

    Ok(normalized)
}

/// Menyusun perintah compact JSON `SET_RELAYS:{"relays":[...]}` yang siap dikirim ke ESP32.
pub fn serialize_set_relays_command(relays: &[RelayConfig]) -> Result<String, CoreError> {
    let normalized = validate_relays_list(relays)?;
    let wire_relays: Vec<WireRelayConfig> = normalized.iter().map(WireRelayConfig::from).collect();

    #[derive(Serialize)]
    struct SetRelaysWire {
        relays: Vec<WireRelayConfig>,
    }

    let payload = serde_json::to_string(&SetRelaysWire {
        relays: wire_relays,
    })?;
    Ok(format!("SET_RELAYS:{payload}"))
}

/// Menyusun perintah compact JSON `TEST_RELAY:{"pin":...,"active_low":...,"duration_ms":...}`.
pub fn serialize_test_relay_command(
    pin: i32,
    active_low: bool,
    duration_ms: u32,
) -> Result<String, CoreError> {
    validate_gpio_pin(pin)?;
    if !(MIN_DURATION_MS..=MAX_TEST_DURATION_MS).contains(&duration_ms) {
        return Err(CoreError::InvalidRelay(
            "Durasi test relay harus antara 50 hingga 15.000 ms.".to_string(),
        ));
    }

    #[derive(Serialize)]
    struct TestRelayWire {
        pin: i32,
        active_low: bool,
        duration_ms: u32,
    }

    let payload = serde_json::to_string(&TestRelayWire {
        pin,
        active_low,
        duration_ms,
    })?;
    Ok(format!("TEST_RELAY:{payload}"))
}

/// Menyusun perintah compact JSON `TRIGGER_RELAYS:{"ids":[...],"duration_ms":...,"force":...}`.
pub fn serialize_trigger_relays_command(
    target_ids: &[String],
    duration_ms: u32,
    force: bool,
) -> Result<String, CoreError> {
    let cleaned: Vec<&str> = target_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if cleaned.is_empty() {
        return Err(CoreError::InvalidRelay(
            "Target ID relay tidak boleh kosong.".to_string(),
        ));
    }
    if duration_ms != 0 && !(MIN_DURATION_MS..=MAX_DURATION_MS).contains(&duration_ms) {
        return Err(CoreError::InvalidRelay(
            "Durasi override harus 0 (durasi masing-masing) atau 50..300.000 ms.".to_string(),
        ));
    }

    #[derive(Serialize)]
    struct TriggerRelaysWire<'a> {
        ids: Vec<&'a str>,
        duration_ms: u32,
        force: bool,
    }

    let payload = serde_json::to_string(&TriggerRelaysWire {
        ids: cleaned,
        duration_ms,
        force,
    })?;
    Ok(format!("TRIGGER_RELAYS:{payload}"))
}
