//! # `iot-core` — Core Domain Engine untuk Trinity Live Studio *(Engineered by QHIRAN)*
//!
//! Crate domain murni (zero UI, zero network) yang menyimpan 100% logika bisnis IoT:
//! - Validasi pin GPIO aman ESP32 (19 whitelist, 15 terlarang)
//! - Skema & validasi 2-lapisan: 16 Channel Output Relay + 32 Aturan Pemicu & Kombo
//! - Serialisasi compact JSON wire-compatible dengan firmware `ArduinoTiktokLive v2.0 / v3.0`
//! - [`GiftStreakTracker`] anti double-fire (`STREAK_TOTAL` & `INSTANT_UNIT`)
//! - [`RelayEventRateLimiter`] (`IGNORE`, `EXTEND`, `QUEUE`, wire throttle, dry-run simulator)
//! - Template opsional (*Interactive Chaos* & *Starter*) + Export/Import JSON v2
//! - [`AppConfig`] persisten (backward-compatible `%APPDATA%\IoTTikTokLive\config.json`)
//! - [`StreamerDatabase`] SQLite bundled (backward-compatible `streamers.db`)

pub mod config;
pub mod error;
pub mod gpio;
pub mod presets;
pub mod rate_limiter;
pub mod relay;
pub mod streak;
pub mod streamer_db;
pub mod tiktok_utils;

pub use config::{
    get_default_config_path, AppConfig, AppConfigData, ForwardEventsConfig, UiThemeMode,
};
pub use error::CoreError;
pub use gpio::{
    is_safe_gpio_pin, safe_pin_label, validate_gpio_pin, FORBIDDEN_PIN_REASONS, SAFE_ESP32_PINS,
};
pub use presets::{
    build_interactive_chaos_preset, build_rig_12ch_active_high_preset, build_simple_starter_preset,
    export_profile_json, import_profile_json, ProfileDocument,
};
pub use rate_limiter::{
    DispatchAction, EvaluationResult, RateLimiterStats, RelayEventRateLimiter, SimulationMatch,
};
pub use relay::{
    serialize_set_relays_command, serialize_test_relay_command, serialize_trigger_relays_command,
    validate_relay_entry, validate_relays_list, validate_trigger_rule, validate_trigger_rules_list,
    Esp32CommMode, EventType, GiftStreakMode, MatchMode, RelayConfig, SpamMode, TargetMode,
    TriggerRule, WireRelayConfig, MAX_COOLDOWN_MS, MAX_DURATION_MS, MAX_QUEUE_LIMIT, MAX_RELAYS,
    MAX_TEST_DURATION_MS, MAX_TRIGGER_RULES, MAX_TRIGGER_VALUE, MIN_DURATION_MS,
};
pub use streak::{GiftInput, GiftStreakTracker, ProcessedGift};
pub use streamer_db::{
    get_default_db_path, LiveCheckEntry, LiveDetectionReport, StreamerDatabase, StreamerRecord,
};
pub use tiktok_utils::{extract_username, format_time};
