//! Test suite paritas 100% antara `crates/iot-core` (Rust) dan proyek sumber Python v2.0.0,
//! mencakup GPIO safety, Relay & Trigger Rules, GiftStreakTracker, RateLimiter, Preset & Profil JSON v2,
//! AppConfig backward-compatibility (`.v2.bak`), StreamerDatabase SQLite, dan TikTok utilities.

use std::fs;

use iot_core::{
    build_interactive_chaos_preset, build_rig_12ch_active_high_preset, build_simple_starter_preset,
    export_profile_json, extract_username, format_time, import_profile_json,
    serialize_set_relays_command, serialize_test_relay_command, serialize_trigger_relays_command,
    validate_gpio_pin, validate_relay_entry, validate_relays_list, validate_trigger_rule,
    validate_trigger_rules_list, AppConfig, Esp32CommMode, EventType, GiftInput, GiftStreakMode,
    GiftStreakTracker, LiveCheckEntry, MatchMode, RelayConfig, RelayEventRateLimiter, SpamMode,
    StreamerDatabase, TargetMode, TriggerRule, FORBIDDEN_PIN_REASONS, MAX_RELAYS, SAFE_ESP32_PINS,
};
use tempfile::tempdir;

fn sample_relay(pin: i32) -> RelayConfig {
    RelayConfig {
        id: "relay_1".to_string(),
        name: "Lampu Sirine".to_string(),
        note: "Catatan lokal".to_string(),
        pin,
        active_low: true,
        enabled: true,
        event: EventType::Like,
        min_threshold: 1,
        duration_ms: 2000,
        cooldown_ms: 1000,
        max_duration_ms: 6000,
        spam_mode: SpamMode::Ignore,
        max_queue: 3,
    }
}

// =========================================================================
// 1. GPIO Pin Safety
// =========================================================================

#[test]
fn gpio_safe_pins_accepted_and_forbidden_rejected() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(SAFE_ESP32_PINS.len(), 19);
    assert_eq!(FORBIDDEN_PIN_REASONS.len(), 15);

    for &(pin, _) in SAFE_ESP32_PINS {
        let msg = validate_gpio_pin(pin)?;
        assert!(msg.contains(&format!("GPIO {pin}")));
    }

    for &(pin, _) in FORBIDDEN_PIN_REASONS {
        assert!(validate_gpio_pin(pin).is_err());
    }
    for invalid in [-1, 20, 24, 28, 29, 30, 31, 40, 99] {
        assert!(validate_gpio_pin(invalid).is_err());
    }
    Ok(())
}

// =========================================================================
// 2. Relay Schema, Duplicate Checks, Case-Insensitive JSON & Wire Compact
// =========================================================================

#[test]
fn relay_entry_normalization_and_case_insensitive_json() -> Result<(), Box<dyn std::error::Error>> {
    let raw = r#"{
        "id": "  ",
        "name": "  Strobo Gift  ",
        "pin": 16,
        "event": "gift",
        "spam_mode": "extend",
        "duration_ms": 2000,
        "cooldown_ms": 500,
        "max_duration_ms": 0,
        "min_threshold": 1,
        "max_queue": 5
    }"#;
    let parsed: RelayConfig = serde_json::from_str(raw)?;
    let norm = validate_relay_entry(&parsed, 3)?;

    assert_eq!(norm.id, "relay_3");
    assert_eq!(norm.name, "Strobo Gift");
    assert_eq!(norm.event, EventType::Gift);
    assert_eq!(norm.spam_mode, SpamMode::Extend);
    assert_eq!(norm.max_duration_ms, 6000);
    Ok(())
}

#[test]
fn relay_list_rejects_duplicate_pins_and_exceeding_max() {
    let dup = vec![
        RelayConfig {
            id: "r1".to_string(),
            name: "Lampu A".to_string(),
            ..sample_relay(16)
        },
        RelayConfig {
            id: "r2".to_string(),
            name: "Kipas B".to_string(),
            ..sample_relay(16)
        },
    ];
    let err = validate_relays_list(&dup);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("Konflik pin"));
        assert!(msg.contains("GPIO 16"));
    }

    let too_many: Vec<RelayConfig> = SAFE_ESP32_PINS
        .iter()
        .take(MAX_RELAYS + 1)
        .enumerate()
        .map(|(i, &(pin, _))| RelayConfig {
            id: format!("r{i}"),
            name: format!("Alat {i}"),
            ..sample_relay(pin)
        })
        .collect();
    assert!(validate_relays_list(&too_many).is_err());

    let mut bad_dur = sample_relay(16);
    bad_dur.duration_ms = 10;
    assert!(validate_relay_entry(&bad_dur, 1).is_err());
}

#[test]
fn wire_commands_are_compact_and_strip_local_note() -> Result<(), Box<dyn std::error::Error>> {
    let cmd = serialize_set_relays_command(&[sample_relay(18)])?;
    assert!(cmd.starts_with("SET_RELAYS:{"));
    let json_part = cmd.strip_prefix("SET_RELAYS:").ok_or("missing prefix")?;
    // Harus compact tanpa spasi setelah ':' atau ',' untuk parser indexOf ESP32
    assert!(!json_part.contains("\": "));
    assert!(!json_part.contains("\"note\""));

    let val: serde_json::Value = serde_json::from_str(json_part)?;
    assert_eq!(val["relays"][0]["pin"], 18);

    let test_cmd = serialize_test_relay_command(18, false, 1500)?;
    assert_eq!(
        test_cmd,
        r#"TEST_RELAY:{"pin":18,"active_low":false,"duration_ms":1500}"#
    );
    assert!(serialize_test_relay_command(6, true, 1000).is_err());

    let trig_cmd =
        serialize_trigger_relays_command(&["valve_2".to_string(), "valve_3".to_string()], 0, true)?;
    assert_eq!(
        trig_cmd,
        r#"TRIGGER_RELAYS:{"ids":["valve_2","valve_3"],"duration_ms":0,"force":true}"#
    );
    Ok(())
}

// =========================================================================
// 3. GiftStreakTracker Anti Double-Fire
// =========================================================================

#[test]
fn gift_streak_total_waits_for_end_no_double_fire() -> Result<(), Box<dyn std::error::Error>> {
    let mut tracker = GiftStreakTracker::default();

    let mid1 = GiftInput::new("budi", "5655", "Rose", 1, 1, true);
    let mid2 = GiftInput::new("budi", "5655", "Rose", 1, 5, true);
    let end = GiftInput::new("budi", "5655", "Rose", 1, 5, false);

    assert!(tracker.process_gift(&mid1, 0.0).is_none());
    assert!(tracker.process_gift(&mid2, 0.5).is_none());

    let res = tracker
        .process_gift(&end, 1.0)
        .ok_or("expected final streak total")?;
    assert_eq!(res.coins, 5);
    assert_eq!(res.repeat_count, 5);
    assert_eq!(res.unit_coins, 1);
    Ok(())
}

#[test]
fn gift_streak_instant_unit_fires_deltas_and_skips_duplicate_end(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut tracker = GiftStreakTracker::default();

    let g1 = GiftInput::new("ani", "5655", "Rose", 1, 1, true)
        .with_group_id("10")
        .with_mode(GiftStreakMode::InstantUnit);
    let g2 = GiftInput::new("ani", "5655", "Rose", 1, 3, true)
        .with_group_id("10")
        .with_mode(GiftStreakMode::InstantUnit);
    let g_end = GiftInput::new("ani", "5655", "Rose", 1, 3, false)
        .with_group_id("10")
        .with_mode(GiftStreakMode::InstantUnit);

    let r1 = tracker.process_gift(&g1, 0.0).ok_or("expected delta 1")?;
    assert_eq!(r1.coins, 1);
    assert_eq!(r1.repeat_count, 1);

    let r2 = tracker.process_gift(&g2, 0.5).ok_or("expected delta 2")?;
    assert_eq!(r2.coins, 2);
    assert_eq!(r2.repeat_count, 2);

    // Paket repeat_end dengan repeat_count sama (3) tidak boleh double-fire!
    assert!(tracker.process_gift(&g_end, 1.0).is_none());

    // Cek expiry pruning (45 detik): paket baru setelah 50 detik dianggap streak segar
    let g_stale = GiftInput::new("siti", "5655", "Rose", 1, 2, true)
        .with_group_id("99")
        .with_mode(GiftStreakMode::InstantUnit);
    assert!(tracker.process_gift(&g_stale, 10.0).is_some());
    let g_after_expiry = GiftInput::new("siti", "5655", "Rose", 1, 1, true)
        .with_group_id("99")
        .with_mode(GiftStreakMode::InstantUnit);
    let r_fresh = tracker
        .process_gift(&g_after_expiry, 60.0)
        .ok_or("expected fresh streak after expiry")?;
    assert_eq!(r_fresh.coins, 1);
    Ok(())
}

// =========================================================================
// 4. Anti-Spam Rate Limiter (Legacy & Trigger Rules + Combos)
// =========================================================================

#[test]
fn rate_limiter_ignore_extend_queue_and_thresholds() {
    // IGNORE mode
    let mut ignore_lim = RelayEventRateLimiter::new(
        &[RelayConfig {
            event: EventType::Like,
            duration_ms: 2000,
            cooldown_ms: 1000,
            spam_mode: SpamMode::Ignore,
            ..sample_relay(16)
        }],
        None,
        0,
        250,
    );
    assert!(
        ignore_lim
            .should_forward(EventType::Like, 1, "", 0.0)
            .should_forward
    );
    let active_res = ignore_lim.should_forward(EventType::Like, 1, "", 0.5);
    assert!(!active_res.should_forward);
    assert_eq!(active_res.reason, "active_ignore");
    let cd_res = ignore_lim.should_forward(EventType::Like, 1, "", 2.5);
    assert!(!cd_res.should_forward);
    assert_eq!(cd_res.reason, "cooldown");
    assert!(
        ignore_lim
            .should_forward(EventType::Like, 1, "", 3.1)
            .should_forward
    );

    // EXTEND mode capped at max_duration_ms
    let mut extend_lim = RelayEventRateLimiter::new(
        &[RelayConfig {
            event: EventType::Gift,
            duration_ms: 2000,
            cooldown_ms: 500,
            max_duration_ms: 5000,
            spam_mode: SpamMode::Extend,
            ..sample_relay(16)
        }],
        None,
        0,
        250,
    );
    assert!(
        extend_lim
            .should_forward(EventType::Gift, 1, "", 0.0)
            .should_forward
    );
    assert!(
        extend_lim
            .should_forward(EventType::Gift, 1, "", 0.5)
            .should_forward
    );
    assert!(
        extend_lim
            .should_forward(EventType::Gift, 1, "", 1.0)
            .should_forward
    );
    let capped = extend_lim.should_forward(EventType::Gift, 1, "", 1.5);
    assert!(!capped.should_forward);
    assert_eq!(capped.reason, "max_duration_reached");

    // QUEUE mode up to max_queue
    let mut queue_lim = RelayEventRateLimiter::new(
        &[RelayConfig {
            event: EventType::Follow,
            duration_ms: 1000,
            cooldown_ms: 0,
            spam_mode: SpamMode::Queue,
            max_queue: 2,
            ..sample_relay(16)
        }],
        None,
        0,
        250,
    );
    assert!(
        queue_lim
            .should_forward(EventType::Follow, 1, "", 0.0)
            .should_forward
    );
    assert!(
        queue_lim
            .should_forward(EventType::Follow, 1, "", 0.1)
            .should_forward
    );
    assert!(
        queue_lim
            .should_forward(EventType::Follow, 1, "", 0.2)
            .should_forward
    );
    let full = queue_lim.should_forward(EventType::Follow, 1, "", 0.3);
    assert!(!full.should_forward);
    assert_eq!(full.reason, "queue_full");

    // Legacy min_threshold: LIKE cumulative vs GIFT minimum
    let mut thresh_lim = RelayEventRateLimiter::new(
        &[
            RelayConfig {
                id: "r_like".to_string(),
                name: "Kipas".to_string(),
                pin: 16,
                event: EventType::Like,
                min_threshold: 5,
                ..sample_relay(16)
            },
            RelayConfig {
                id: "r_gift".to_string(),
                name: "Sirine".to_string(),
                pin: 17,
                event: EventType::Gift,
                min_threshold: 10,
                ..sample_relay(17)
            },
        ],
        None,
        0,
        250,
    );
    assert!(
        !thresh_lim
            .should_forward(EventType::Like, 2, "", 0.0)
            .should_forward
    );
    assert!(
        !thresh_lim
            .should_forward(EventType::Like, 2, "", 0.1)
            .should_forward
    );
    assert!(
        thresh_lim
            .should_forward(EventType::Like, 1, "", 0.2)
            .should_forward
    );
    assert!(
        !thresh_lim
            .should_forward(EventType::Gift, 5, "", 0.3)
            .should_forward
    );
    assert!(
        thresh_lim
            .should_forward(EventType::Gift, 10, "", 0.4)
            .should_forward
    );

    // Empty relays -> no_actuator_configured
    let mut empty_lim = RelayEventRateLimiter::default();
    let empty_res = empty_lim.should_forward(EventType::Like, 1, "", 0.0);
    assert!(!empty_res.should_forward);
    assert_eq!(empty_res.reason, "no_actuator_configured");
}

#[test]
fn interactive_chaos_preset_matches_all_13_client_scenarios(
) -> Result<(), Box<dyn std::error::Error>> {
    let (relays, rules) = build_interactive_chaos_preset();
    let norm_r = validate_relays_list(&relays)?;
    assert_eq!(norm_r.len(), 11);

    let norm_t = validate_trigger_rules_list(&rules, Some(&norm_r))?;
    assert_eq!(norm_t.len(), 14);

    let mut limiter = RelayEventRateLimiter::new(&norm_r, Some(&norm_t), 0, 250);

    // Uji 11 skenario koin tunggal (tepat, tanpa salah picu channel lain)
    let single_coin_cases = [
        (199_u32, "valve_1"),
        (100, "valve_2"),
        (99, "valve_3"),
        (15, "valve_4"),
        (10, "valve_5"),
        (1, "valve_6"),
        (20, "valve_7"),
        (5, "pingpong"),
        (30, "gelembung"),
        (149, "sprayer"),
        (6, "sirene"),
    ];
    let mut t = 0.0;
    for (coins, expected_id) in single_coin_cases {
        let res = limiter.should_forward(EventType::Gift, coins, "", t);
        assert!(res.should_forward, "Gagal memicu {coins} Koin");
        assert_eq!(res.dispatches.len(), 1);
        assert_eq!(res.dispatches[0].resolved_ids, vec![expected_id]);
        assert_eq!(res.dispatches[0].duration_ms, 0);
        t += 20.0;
    }

    // Nilai koin tidak terdaftar (7 Koin) -> tidak memicu apa pun
    let unmatched = limiter.should_forward(EventType::Gift, 7, "", t);
    assert!(!unmatched.should_forward);
    assert!(unmatched.dispatches.is_empty());

    // Valve 6 dual-trigger: 50 Tap-Tap Like
    t += 20.0;
    assert!(
        !limiter
            .should_forward(EventType::Like, 49, "", t)
            .should_forward
    );
    let like_50 = limiter.should_forward(EventType::Like, 1, "", t + 0.1);
    assert!(like_50.should_forward);
    assert_eq!(like_50.dispatches[0].resolved_ids, vec!["valve_6"]);

    // Kombo 200 Koin -> Valve 2 + Valve 3
    t += 20.0;
    let combo_200 = limiter.should_forward(EventType::Gift, 200, "", t);
    assert!(combo_200.should_forward);
    assert_eq!(combo_200.dispatches[0].ids, vec!["valve_2", "valve_3"]);

    // Kombo 1000+ Koin -> ["ALL"] resolving ke 11 channel
    t += 20.0;
    let combo_all = limiter.should_forward(EventType::Gift, 1000, "", t);
    assert!(combo_all.should_forward);
    assert_eq!(combo_all.dispatches[0].ids, vec!["ALL"]);
    assert_eq!(combo_all.dispatches[0].resolved_ids.len(), 11);

    // Dry-run simulator tidak mengubah state atau counter statistik
    let stats_before = limiter.get_stats();
    let sim = limiter.simulate_match(EventType::Gift, 200, "");
    assert_eq!(sim.len(), 1);
    assert_eq!(sim[0].ids, vec!["valve_2", "valve_3"]);
    assert_eq!(limiter.get_stats(), stats_before);

    // Validasi Starter Preset juga bersih
    let (s_relays, s_rules) = build_simple_starter_preset();
    let norm_sr = validate_relays_list(&s_relays)?;
    let norm_st = validate_trigger_rules_list(&s_rules, Some(&norm_sr))?;
    assert_eq!(norm_sr.len(), 2);
    assert_eq!(norm_st.len(), 2);

    // Validasi Template Rig 12-Ch Aktual (Active-HIGH / Jumper H)
    let (rig_relays, rig_rules) = build_rig_12ch_active_high_preset();
    let norm_rig_r = validate_relays_list(&rig_relays)?;
    let norm_rig_t = validate_trigger_rules_list(&rig_rules, Some(&norm_rig_r))?;
    assert_eq!(norm_rig_r.len(), 12);
    assert_eq!(norm_rig_t.len(), 14);
    let actual_pins: Vec<i32> = norm_rig_r.iter().map(|r| r.pin).collect();
    assert_eq!(
        actual_pins,
        vec![22, 21, 18, 19, 27, 14, 13, 23, 32, 33, 25, 26]
    );
    assert!(
        norm_rig_r.iter().all(|r| !r.active_low),
        "Seluruh 12 channel Rig Aktual wajib Active-HIGH (active_low = false)"
    );
    let rig_json = export_profile_json(&norm_rig_r, &norm_rig_t, GiftStreakMode::StreakTotal)?;
    let rig_reimported = import_profile_json(&rig_json)?;
    assert_eq!(rig_reimported.relays.len(), 12);
    assert_eq!(rig_reimported.trigger_rules.len(), 14);

    Ok(())
}

#[test]
fn trigger_rule_range_gift_name_wire_throttle_and_profile_roundtrip(
) -> Result<(), Box<dyn std::error::Error>> {
    let relays = vec![RelayConfig {
        id: "ch_a".to_string(),
        name: "Channel A".to_string(),
        ..sample_relay(16)
    }];
    let rules = vec![
        TriggerRule {
            id: "r_range".to_string(),
            name: "Rentang 10-25".to_string(),
            enabled: true,
            event: EventType::Gift,
            match_mode: MatchMode::Range,
            min_value: 10,
            max_value: 25,
            gift_name: String::new(),
            target_mode: TargetMode::Selected,
            target_ids: vec!["ch_a".to_string()],
            duration_override_ms: 0,
            cooldown_ms: 0,
        },
        TriggerRule {
            id: "r_name".to_string(),
            name: "Nama Rose".to_string(),
            enabled: true,
            event: EventType::Gift,
            match_mode: MatchMode::GiftName,
            min_value: 1,
            max_value: 1,
            gift_name: "rose".to_string(),
            target_mode: TargetMode::Selected,
            target_ids: vec!["ch_a".to_string()],
            duration_override_ms: 1500,
            cooldown_ms: 0,
        },
    ];

    let mut limiter = RelayEventRateLimiter::new(&relays, Some(&rules), 120, 250);
    assert!(
        !limiter
            .should_forward(EventType::Gift, 9, "", 0.0)
            .should_forward
    );
    assert!(
        limiter
            .should_forward(EventType::Gift, 15, "", 1.0)
            .should_forward
    );

    // Wire burst throttle 120 ms pada event yang sama
    let mut fast_relays = relays.clone();
    fast_relays[0].duration_ms = 50;
    fast_relays[0].cooldown_ms = 0;
    let mut throttle_lim = RelayEventRateLimiter::new(&fast_relays, Some(&rules), 120, 250);
    assert!(
        throttle_lim
            .should_forward(EventType::Gift, 15, "", 0.0)
            .should_forward
    );
    let throttled = throttle_lim.should_forward(EventType::Gift, 15, "", 0.06);
    assert!(!throttled.should_forward);
    assert_eq!(throttled.reason, "wire_burst_throttle");

    // GiftName case-insensitive + duration_override_ms
    let rose = limiter.should_forward(EventType::Gift, 1, "Super Rose", 10.0);
    assert!(rose.should_forward);
    assert_eq!(rose.dispatches[0].duration_ms, 1500);

    // Tolak GIFT_NAME kosong
    let bad_rule = TriggerRule {
        id: String::new(),
        name: "Bad".to_string(),
        enabled: true,
        event: EventType::Gift,
        match_mode: MatchMode::GiftName,
        min_value: 1,
        max_value: 1,
        gift_name: String::new(),
        target_mode: TargetMode::All,
        target_ids: Vec::new(),
        duration_override_ms: 0,
        cooldown_ms: 0,
    };
    assert!(validate_trigger_rule(&bad_rule, 1, None).is_err());

    // Export / Import Profil JSON v2 roundtrip
    let (chaos_r, chaos_t) = build_interactive_chaos_preset();
    let exported = export_profile_json(&chaos_r, &chaos_t, GiftStreakMode::InstantUnit)?;
    let imported = import_profile_json(&exported)?;
    assert_eq!(imported.schema_version, 2);
    assert_eq!(imported.gift_streak_mode, GiftStreakMode::InstantUnit);
    assert_eq!(imported.relays.len(), 11);
    assert_eq!(imported.trigger_rules.len(), 14);

    // Unknown gift_streak_mode fallback ke STREAK_TOTAL (paritas Python)
    let fallback_json =
        r#"{"schema_version":2,"gift_streak_mode":"WEIRD","relays":[],"trigger_rules":[]}"#;
    let imported_fallback = import_profile_json(fallback_json)?;
    assert_eq!(
        imported_fallback.gift_streak_mode,
        GiftStreakMode::StreakTotal
    );

    Ok(())
}

// =========================================================================
// 5. AppConfig Persistence & Python v2 Backward Compatibility (.v2.bak)
// =========================================================================

#[test]
fn app_config_roundtrip_corrupt_fallback_and_v2_migration_backup(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let cfg_path = dir.path().join("settings").join("config.json");

    let mut cfg = AppConfig::load_or_default(Some(cfg_path.clone()));
    assert_eq!(cfg.data().device_id, "QHIRAN_TIKTOK_ESP32_01");
    assert_eq!(cfg.data().esp32_comm_mode, Esp32CommMode::UsbDirect);

    cfg.data_mut().device_id = "NEW_ESP32_99".to_string();
    cfg.data_mut().tcp_port = 4999;
    cfg.save()?;
    assert!(cfg_path.exists());

    let reloaded = AppConfig::load_or_default(Some(cfg_path.clone()));
    assert_eq!(reloaded.data().device_id, "NEW_ESP32_99");
    assert_eq!(reloaded.data().tcp_port, 4999);
    assert_eq!(reloaded.data().announce_port, 4210);

    // Corrupt JSON fallback ke default
    let corrupt_path = dir.path().join("corrupt.json");
    fs::write(&corrupt_path, "{corrupt json!!!")?;
    let corrupt_cfg = AppConfig::load_or_default(Some(corrupt_path));
    assert_eq!(corrupt_cfg.data().device_id, "QHIRAN_TIKTOK_ESP32_01");

    // Reset defaults
    let mut reset_cfg = AppConfig::load_or_default(Some(cfg_path));
    reset_cfg.reset_defaults()?;
    assert_eq!(reset_cfg.data().device_id, "QHIRAN_TIKTOK_ESP32_01");

    // Migrasi file Python v2 asli -> terload sempurna & membuat backup satu kali .v2.bak saat disimpan
    let v2_path = dir.path().join("v2_config.json");
    let raw_v2 = r#"{
      "device_id": "LEGACY_ESP32_V2",
      "mdns_hostname": "qhiran-tiktok-esp32.local",
      "auth_key": "QHIRAN_TIKTOK_LOCAL_2026",
      "announce_port": 4210,
      "tcp_port": 4212,
      "heartbeat_interval": 3.0,
      "auto_reconnect": true,
      "auto_check_library_updates": true,
      "auto_detect_live_on_startup": true,
      "default_baudrate": "115200",
      "last_username": "trinity_host",
      "last_manual_ip": "192.168.1.44",
      "forward_events": {
        "comment": true,
        "like": true,
        "gift": true,
        "follow": false,
        "share": true
      },
      "gift_streak_mode": "INSTANT_UNIT",
      "relays": [],
      "trigger_rules": []
    }"#;
    fs::write(&v2_path, raw_v2)?;

    let mut migrated = AppConfig::load_or_default(Some(v2_path.clone()));
    assert_eq!(migrated.data().device_id, "LEGACY_ESP32_V2");
    assert!(migrated.data().auto_reconnect);
    assert!(migrated.data().forward_events.comment);
    assert!(!migrated.data().forward_events.follow);
    assert_eq!(
        migrated.data().gift_streak_mode,
        GiftStreakMode::InstantUnit
    );
    assert_eq!(migrated.data().esp32_comm_mode, Esp32CommMode::UsbDirect);
    assert_eq!(migrated.data().tiktok_provider, "native-webcast-rust");

    migrated.save()?;
    let backup_path = dir.path().join("v2_config.json.v2.bak");
    assert!(backup_path.exists());
    let backup_content = fs::read_to_string(&backup_path)?;
    assert!(backup_content.contains("LEGACY_ESP32_V2"));
    assert!(!backup_content.contains("esp32_comm_mode"));

    Ok(())
}

// =========================================================================
// 6. StreamerDatabase CRUD & Python v2 SQLite Compatibility
// =========================================================================

#[test]
fn streamer_db_crud_and_python_v2_sqlite_compatibility() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir()?;
    let db_path = dir.path().join("streamers.db");
    let db = StreamerDatabase::open(Some(db_path.clone()))?;
    assert!(db.list_streamers()?.is_empty());

    let first = db.add_streamer(
        "https://www.tiktok.com/@QhiranLive/live",
        "Utama",
        false,
        true,
    )?;
    assert_eq!(first.username, "qhiranlive");
    assert!(first.is_default);
    assert!(first.auto_detect);

    let second = db.add_streamer("@GamingAccount", "Gaming", false, true)?;
    assert_eq!(second.username, "gamingaccount");
    assert!(!second.is_default);

    let names: Vec<String> = db
        .list_streamers()?
        .into_iter()
        .map(|s| s.username)
        .collect();
    assert_eq!(names, vec!["qhiranlive", "gamingaccount"]);

    assert!(db.set_default("gamingaccount")?);
    let def = db.get_default_streamer()?.ok_or("expected default")?;
    assert_eq!(def.username, "gamingaccount");

    assert!(db.set_auto_detect("qhiranlive", false)?);
    let auto_names: Vec<String> = db
        .get_auto_detect_streamers()?
        .into_iter()
        .map(|s| s.username)
        .collect();
    assert_eq!(auto_names, vec!["gamingaccount"]);

    assert!(db.mark_live_seen("gamingaccount")?);
    let updated_def = db
        .get_default_streamer()?
        .ok_or("expected updated default")?;
    assert!(updated_def.last_live_at.is_some());

    assert!(db.remove_streamer("qhiranlive")?);
    assert_eq!(db.list_streamers()?.len(), 1);

    assert!(db.add_streamer("   ", "", false, true).is_err());

    // Uji baca ulang file SQLite yang dibuat langsung oleh skema Python v2
    let legacy_db_path = dir.path().join("legacy_v2_streamers.db");
    {
        let raw_conn = rusqlite::Connection::open(&legacy_db_path)?;
        raw_conn.execute_batch(
            "CREATE TABLE streamers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                username TEXT UNIQUE NOT NULL,
                label TEXT NOT NULL DEFAULT '',
                is_default INTEGER NOT NULL DEFAULT 0,
                auto_detect INTEGER NOT NULL DEFAULT 1,
                last_live_at TEXT,
                created_at TEXT NOT NULL
            );
            INSERT INTO streamers (username, label, is_default, auto_detect, last_live_at, created_at)
            VALUES ('trinity_talent_1', 'Studio A', 1, 1, '2026-12-20 10:00:00 UTC', '2026-12-01 08:00:00 UTC');",
        )?;
    }

    let opened_legacy = StreamerDatabase::open(Some(legacy_db_path))?;
    let rows = opened_legacy.list_streamers()?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].username, "trinity_talent_1");
    assert_eq!(rows[0].label, "Studio A");
    assert!(rows[0].is_default);
    assert_eq!(
        rows[0].last_live_at.as_deref(),
        Some("2026-12-20 10:00:00 UTC")
    );

    Ok(())
}

#[test]
fn streamer_db_live_detection_report_marks_live_timestamp_and_handles_errors(
) -> Result<(), Box<dyn std::error::Error>> {
    let db = StreamerDatabase::open_in_memory()?;
    db.add_streamer("@offline_user", "", false, true)?;
    db.add_streamer("@active_streamer", "", false, true)?;
    db.add_streamer("@disabled_user", "", false, false)?;

    let targets = db.get_auto_detect_streamers()?;
    assert_eq!(targets.len(), 2);

    let checks: Vec<LiveCheckEntry> = targets
        .iter()
        .map(|s| LiveCheckEntry {
            username: s.username.clone(),
            is_live: s.username == "active_streamer",
            error: if s.username == "offline_user" {
                Some("network timeout".to_string())
            } else {
                None
            },
        })
        .collect();

    let report = db.record_live_check_results(checks)?;
    assert_eq!(report.checked, 2);
    assert_eq!(report.live_users, vec!["active_streamer"]);
    assert_eq!(report.primary_live.as_deref(), Some("active_streamer"));
    assert_eq!(
        report.results.iter().filter(|r| r.error.is_some()).count(),
        1
    );

    let all = db.list_streamers()?;
    let active_row = all
        .iter()
        .find(|r| r.username == "active_streamer")
        .ok_or("missing active_streamer")?;
    let offline_row = all
        .iter()
        .find(|r| r.username == "offline_user")
        .ok_or("missing offline_user")?;
    assert!(active_row.last_live_at.is_some());
    assert!(offline_row.last_live_at.is_none());

    // Empty check report
    let empty = db.record_live_check_results(Vec::new())?;
    assert_eq!(empty.checked, 0);
    assert!(empty.live_users.is_empty());
    assert!(empty.primary_live.is_none());

    Ok(())
}

// =========================================================================
// 7. TikTok Utilities Parity
// =========================================================================

#[test]
fn tiktok_utils_username_and_time_format_parity() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(extract_username("qhiran")?, "qhiran");
    assert_eq!(extract_username("@qhiran")?, "qhiran");
    assert_eq!(
        extract_username("https://www.tiktok.com/@qhiran/live")?,
        "qhiran"
    );
    assert_eq!(
        extract_username("https://m.tiktok.com/@creator_id/live?enter_from=share")?,
        "creator_id"
    );
    assert!(extract_username("").is_err());
    assert!(extract_username("https://youtube.com/@qhiran/live").is_err());
    assert!(extract_username("https://www.tiktok.com/explore").is_err());

    let ts = format_time();
    let parts: Vec<&str> = ts.split(':').collect();
    assert_eq!(parts.len(), 3);
    assert!(parts
        .iter()
        .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_digit())));
    Ok(())
}
