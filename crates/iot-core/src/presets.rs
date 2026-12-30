//! Template opsional (*Rig 12-Ch Aktual Active-HIGH*, *Interactive Chaos* 11+14, & *Starter* 2+2)
//! serta Export/Import Profil JSON v2.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::relay::{
    validate_relays_list, validate_trigger_rules_list, EventType, GiftStreakMode, MatchMode,
    RelayConfig, SpamMode, TargetMode, TriggerRule,
};

pub const PROFILE_SCHEMA_VERSION: u32 = 2;

fn default_schema_version() -> u32 {
    PROFILE_SCHEMA_VERSION
}

/// Dokumen profil JSON portabel (kompatibel 100% dengan skema ekspor Python v2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileDocument {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub gift_streak_mode: GiftStreakMode,
    #[serde(default)]
    pub relays: Vec<RelayConfig>,
    #[serde(default)]
    pub trigger_rules: Vec<TriggerRule>,
}

/// Menghasilkan template profil **Rig 12-Channel Aktual (Active-HIGH / Jumper H)**
/// yang langsung dipetakan 1:1 ke 3 modul relay fisik pada papan ESP32:
/// - **Modul 1 (12V, Jumper H):** GPIO `22, 21, 18, 19` (Valve 1–4)
/// - **Modul 2 (12V, Jumper H):** GPIO `27, 14, 13, 23` (Valve 5–7 + Cadangan M2-CH4)
/// - **Modul 3 (5V,  Jumper H):** GPIO `32, 33, 25, 26` (Pingpong, Gelembung, Sprayer, Sirene)
///
/// Seluruh 12 channel memakai `active_low: false` (Active-HIGH) dan 100% dapat diedit di UI.
pub fn build_rig_12ch_active_high_preset() -> (Vec<RelayConfig>, Vec<TriggerRule>) {
    let (mut relays, trigger_rules) = build_interactive_chaos_preset();

    // Sisipkan Channel #8 (Modul 2 CH4 — GPIO 23) tepat setelah Valve 7 (GPIO 13)
    // agar urutan channel cocok 1:1 dengan urutan fisik 3 modul × 4 channel.
    relays.insert(
        7,
        RelayConfig {
            id: "modul2_ch4".to_string(),
            name: "Cadangan (M2-CH4)".to_string(),
            note: "Modul 2 [12V] CH4 — Cadangan / Aktuator tambahan".to_string(),
            pin: 23,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 50,
            duration_ms: 1000,
            cooldown_ms: 1000,
            max_duration_ms: 3000,
            spam_mode: SpamMode::Ignore,
            max_queue: 3,
        },
    );

    (relays, trigger_rules)
}

/// Menghasilkan template profil **Interactive Chaos** (11 Output + 14 Aturan termasuk 2 Kombo)
/// dengan pemetaan pin aktual papan klien (`22, 21, 18, 19 | 27, 14, 13 | 32, 33, 25, 26`)
/// dan logika **Active-HIGH** (`active_low: false`, sesuai Jumper posisi `H`).
pub fn build_interactive_chaos_preset() -> (Vec<RelayConfig>, Vec<TriggerRule>) {
    let relays = vec![
        RelayConfig {
            id: "valve_1".to_string(),
            name: "Valve 1".to_string(),
            note: "Modul 1 [12V] CH1 — Meja 1 dan ember jatuh sekaligus".to_string(),
            pin: 22,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 199,
            duration_ms: 1000,
            cooldown_ms: 1000,
            max_duration_ms: 3000,
            spam_mode: SpamMode::Ignore,
            max_queue: 3,
        },
        RelayConfig {
            id: "valve_2".to_string(),
            name: "Valve 2".to_string(),
            note: "Modul 1 [12V] CH2 — Ember di Meja 2 jatuh".to_string(),
            pin: 21,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 100,
            duration_ms: 1000,
            cooldown_ms: 1000,
            max_duration_ms: 3000,
            spam_mode: SpamMode::Ignore,
            max_queue: 3,
        },
        RelayConfig {
            id: "valve_3".to_string(),
            name: "Valve 3".to_string(),
            note: "Modul 1 [12V] CH3 — Hanya ember di Meja 1 yang jatuh".to_string(),
            pin: 18,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 99,
            duration_ms: 1000,
            cooldown_ms: 1000,
            max_duration_ms: 3000,
            spam_mode: SpamMode::Ignore,
            max_queue: 3,
        },
        RelayConfig {
            id: "valve_4".to_string(),
            name: "Valve 4".to_string(),
            note: "Modul 1 [12V] CH4 — Belanga di meja terpental".to_string(),
            pin: 19,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 15,
            duration_ms: 800,
            cooldown_ms: 800,
            max_duration_ms: 2400,
            spam_mode: SpamMode::Queue,
            max_queue: 5,
        },
        RelayConfig {
            id: "valve_5".to_string(),
            name: "Valve 5".to_string(),
            note: "Modul 2 [12V] CH1 — Magic Com di meja terpental".to_string(),
            pin: 27,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 10,
            duration_ms: 800,
            cooldown_ms: 800,
            max_duration_ms: 2400,
            spam_mode: SpamMode::Queue,
            max_queue: 5,
        },
        RelayConfig {
            id: "valve_6".to_string(),
            name: "Valve 6".to_string(),
            note: "Modul 2 [12V] CH2 — Gelas / mangkuk terpental".to_string(),
            pin: 14,
            active_low: false,
            enabled: true,
            event: EventType::Like,
            min_threshold: 50,
            duration_ms: 800,
            cooldown_ms: 800,
            max_duration_ms: 2400,
            spam_mode: SpamMode::Queue,
            max_queue: 5,
        },
        RelayConfig {
            id: "valve_7".to_string(),
            name: "Valve 7 (Tiup Balon)".to_string(),
            note: "Modul 2 [12V] CH3 — Tiup balon".to_string(),
            pin: 13,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 20,
            duration_ms: 3000,
            cooldown_ms: 1000,
            max_duration_ms: 12000,
            spam_mode: SpamMode::Extend,
            max_queue: 5,
        },
        RelayConfig {
            id: "pingpong".to_string(),
            name: "Pelontar Pingpong".to_string(),
            note: "Modul 3 [5V] CH1 — Melontarkan bola pingpong".to_string(),
            pin: 32,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 5,
            duration_ms: 3000,
            cooldown_ms: 800,
            max_duration_ms: 12000,
            spam_mode: SpamMode::Extend,
            max_queue: 5,
        },
        RelayConfig {
            id: "gelembung".to_string(),
            name: "Mesin Gelembung".to_string(),
            note: "Modul 3 [5V] CH2 — Mengeluarkan gelembung".to_string(),
            pin: 33,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 30,
            duration_ms: 4000,
            cooldown_ms: 1000,
            max_duration_ms: 16000,
            spam_mode: SpamMode::Extend,
            max_queue: 5,
        },
        RelayConfig {
            id: "sprayer".to_string(),
            name: "Sprayer / Hujan".to_string(),
            note: "Modul 3 [5V] CH3 — Menyemprotkan air (efek hujan)".to_string(),
            pin: 25,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 149,
            duration_ms: 10000,
            cooldown_ms: 2000,
            max_duration_ms: 30000,
            spam_mode: SpamMode::Extend,
            max_queue: 3,
        },
        RelayConfig {
            id: "sirene".to_string(),
            name: "Lampu Sirene".to_string(),
            note: "Modul 3 [5V] CH4 — Menyalakan lampu sirene".to_string(),
            pin: 26,
            active_low: false,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 6,
            duration_ms: 4000,
            cooldown_ms: 1000,
            max_duration_ms: 16000,
            spam_mode: SpamMode::Extend,
            max_queue: 5,
        },
    ];

    let trigger_rules = vec![
        exact_gift_rule(
            "rule_valve_1",
            "199 Koin -> Valve 1 (Meja 1 + Ember)",
            199,
            &["valve_1"],
        ),
        exact_gift_rule(
            "rule_valve_2",
            "100 Koin -> Valve 2 (Ember Meja 2)",
            100,
            &["valve_2"],
        ),
        exact_gift_rule(
            "rule_valve_3",
            "99 Koin -> Valve 3 (Ember Meja 1)",
            99,
            &["valve_3"],
        ),
        exact_gift_rule(
            "rule_valve_4",
            "15 Koin -> Valve 4 (Belanga Terpental)",
            15,
            &["valve_4"],
        ),
        exact_gift_rule(
            "rule_valve_5",
            "10 Koin -> Valve 5 (Magic Com Terpental)",
            10,
            &["valve_5"],
        ),
        TriggerRule {
            id: "rule_valve_6_like".to_string(),
            name: "50 Tap-Tap -> Valve 6 (Gelas/Mangkuk)".to_string(),
            enabled: true,
            event: EventType::Like,
            match_mode: MatchMode::Multiple,
            min_value: 50,
            max_value: 50,
            gift_name: String::new(),
            target_mode: TargetMode::Selected,
            target_ids: vec!["valve_6".to_string()],
            duration_override_ms: 0,
            cooldown_ms: 0,
        },
        exact_gift_rule(
            "rule_valve_6_coin",
            "1 Koin -> Valve 6 (Gelas/Mangkuk)",
            1,
            &["valve_6"],
        ),
        exact_gift_rule(
            "rule_valve_7",
            "20 Koin -> Valve 7 (Tiup Balon 3 dtk)",
            20,
            &["valve_7"],
        ),
        exact_gift_rule(
            "rule_pingpong",
            "5 Koin -> Pelontar Pingpong (3 dtk)",
            5,
            &["pingpong"],
        ),
        exact_gift_rule(
            "rule_gelembung",
            "30 Koin -> Mesin Gelembung (4 dtk)",
            30,
            &["gelembung"],
        ),
        exact_gift_rule(
            "rule_sprayer",
            "149 Koin -> Sprayer / Hujan (10 dtk)",
            149,
            &["sprayer"],
        ),
        exact_gift_rule(
            "rule_sirene",
            "6 Koin -> Lampu Sirene (4 dtk)",
            6,
            &["sirene"],
        ),
        exact_gift_rule(
            "rule_combo_ember",
            "200 Koin -> Kombo Ember (Valve 2 + 3)",
            200,
            &["valve_2", "valve_3"],
        ),
        TriggerRule {
            id: "rule_combo_all".to_string(),
            name: "1000+ Koin -> KOMBO SEMUA PERANGKAT".to_string(),
            enabled: true,
            event: EventType::Gift,
            match_mode: MatchMode::Min,
            min_value: 1000,
            max_value: 1000,
            gift_name: String::new(),
            target_mode: TargetMode::All,
            target_ids: Vec::new(),
            duration_override_ms: 0,
            cooldown_ms: 0,
        },
    ];

    (relays, trigger_rules)
}

/// Template sederhana 2 channel + 2 aturan untuk pemula.
pub fn build_simple_starter_preset() -> (Vec<RelayConfig>, Vec<TriggerRule>) {
    let relays = vec![
        RelayConfig {
            id: "relay_1".to_string(),
            name: "Lampu Sirine Gift".to_string(),
            note: "Menyala saat penonton kirim Gift".to_string(),
            pin: 16,
            active_low: true,
            enabled: true,
            event: EventType::Gift,
            min_threshold: 1,
            duration_ms: 3000,
            cooldown_ms: 1000,
            max_duration_ms: 12000,
            spam_mode: SpamMode::Extend,
            max_queue: 5,
        },
        RelayConfig {
            id: "relay_2".to_string(),
            name: "Kipas / Strobo Like".to_string(),
            note: "Menyala tiap kelipatan 10 Tap-Tap Like".to_string(),
            pin: 17,
            active_low: true,
            enabled: true,
            event: EventType::Like,
            min_threshold: 10,
            duration_ms: 1500,
            cooldown_ms: 1000,
            max_duration_ms: 5000,
            spam_mode: SpamMode::Ignore,
            max_queue: 3,
        },
    ];

    let rules = vec![
        TriggerRule {
            id: "rule_gift_1".to_string(),
            name: "1+ Koin -> Lampu Sirine".to_string(),
            enabled: true,
            event: EventType::Gift,
            match_mode: MatchMode::Min,
            min_value: 1,
            max_value: 1,
            gift_name: String::new(),
            target_mode: TargetMode::Selected,
            target_ids: vec!["relay_1".to_string()],
            duration_override_ms: 0,
            cooldown_ms: 0,
        },
        TriggerRule {
            id: "rule_like_10".to_string(),
            name: "10 Tap-Tap -> Kipas / Strobo".to_string(),
            enabled: true,
            event: EventType::Like,
            match_mode: MatchMode::Multiple,
            min_value: 10,
            max_value: 10,
            gift_name: String::new(),
            target_mode: TargetMode::Selected,
            target_ids: vec!["relay_2".to_string()],
            duration_override_ms: 0,
            cooldown_ms: 0,
        },
    ];

    (relays, rules)
}

fn exact_gift_rule(id: &str, name: &str, coins: u32, targets: &[&str]) -> TriggerRule {
    TriggerRule {
        id: id.to_string(),
        name: name.to_string(),
        enabled: true,
        event: EventType::Gift,
        match_mode: MatchMode::Exact,
        min_value: coins,
        max_value: coins,
        gift_name: String::new(),
        target_mode: TargetMode::Selected,
        target_ids: targets.iter().map(|s| (*s).to_string()).collect(),
        duration_override_ms: 0,
        cooldown_ms: 0,
    }
}

/// Mengekspor profil relay + trigger rules + mode gift streak ke JSON v2 terformat.
pub fn export_profile_json(
    relays: &[RelayConfig],
    trigger_rules: &[TriggerRule],
    gift_streak_mode: GiftStreakMode,
) -> Result<String, CoreError> {
    let doc = ProfileDocument {
        schema_version: PROFILE_SCHEMA_VERSION,
        gift_streak_mode,
        relays: relays.to_vec(),
        trigger_rules: trigger_rules.to_vec(),
    };
    Ok(serde_json::to_string_pretty(&doc)?)
}

/// Memvalidasi dan mengimpor profil JSON v2 (kompatibel dengan file ekspor Python v2).
pub fn import_profile_json(raw_json: &str) -> Result<ProfileDocument, CoreError> {
    let value: serde_json::Value = serde_json::from_str(raw_json)?;
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidProfile(
            "Format file profil JSON tidak valid.".to_string(),
        ));
    };

    let raw_relays: Vec<RelayConfig> = match obj.get("relays") {
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| CoreError::InvalidProfile(format!("Daftar relay tidak valid: {e}")))?,
        None => Vec::new(),
    };
    let norm_relays = validate_relays_list(&raw_relays)?;

    let raw_rules: Vec<TriggerRule> = match obj.get("trigger_rules") {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| {
            CoreError::InvalidProfile(format!("Daftar aturan pemicu tidak valid: {e}"))
        })?,
        None => Vec::new(),
    };
    let norm_rules = validate_trigger_rules_list(&raw_rules, Some(&norm_relays))?;

    let gift_streak_mode = obj
        .get("gift_streak_mode")
        .and_then(|v| serde_json::from_value::<GiftStreakMode>(v.clone()).ok())
        .unwrap_or(GiftStreakMode::StreakTotal);

    let schema_version = obj
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(PROFILE_SCHEMA_VERSION);

    Ok(ProfileDocument {
        schema_version,
        gift_streak_mode,
        relays: norm_relays,
        trigger_rules: norm_rules,
    })
}
