//! Static integrity verification untuk firmware `firmware/ArduinoTiktokLive/` v3.0 (FreeRTOS Hybrid).
//!
//! Memastikan paritas penuh dengan `test_firmware_integrity.py` + jaminan keras ADR-005:
//! - Dual-Core FreeRTOS (`xTaskCreatePinnedToCore`, Core 1 Relay Engine, Core 0 Comm Protocol)
//! - Zero `readStringUntil` blocking di seluruh berkas `.ino`
//! - Zero `delay(` di `RelayManager.ino`
//! - `WIFI_OFF` saat mode default `USB_DIRECT`
//! - Kompatibilitas Arduino IDE auto-prototype & ArduinoJson v6/v7

use std::fs;
use std::path::PathBuf;

const SKETCH_FILES: &[&str] = &[
    "ArduinoTiktokLive.ino",
    "AutentikasiKonektifitas.ino",
    "CommandManager.ino",
    "RelayManager.ino",
    "SerialAndWifiManager.ino",
    "connectWifi.ino",
];

fn firmware_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("firmware")
        .join("ArduinoTiktokLive")
}

fn read_ino(name: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(firmware_dir().join(name))
}

fn strip_cpp_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '/' && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if i + 1 < chars.len() && chars[i] == '/' && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[test]
fn firmware_v3_all_sketch_files_exist_and_freertos_dual_core_configured(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = firmware_dir();
    for file in SKETCH_FILES {
        assert!(dir.join(file).is_file(), "Berkas firmware hilang: {file}");
    }
    assert!(!dir.join("TestOutput.ino").exists());
    assert!(!dir.join("TiktokCommand.ino").exists());

    let main_src = read_ino("ArduinoTiktokLive.ino")?;
    assert!(main_src.contains("FIRMWARE_VERSION = \"3.0.0\""));
    assert!(main_src.contains("initRelayManager();"));
    assert!(main_src.contains("updateRelays();"));
    assert!(main_src.contains("xTaskCreatePinnedToCore"));
    assert!(main_src.contains("relayEngineTask"));
    assert!(main_src.contains("commProtocolTask"));
    assert!(main_src.contains("COMM_MODE_USB_DIRECT"));
    assert!(!main_src.contains("Adafruit_NeoPixel"));

    Ok(())
}

#[test]
fn firmware_v3_has_zero_blocking_delay_in_relay_manager_and_zero_read_string_until(
) -> Result<(), Box<dyn std::error::Error>> {
    let relay_code = strip_cpp_comments(&read_ino("RelayManager.ino")?);
    assert!(
        !relay_code.contains("delay(") && !relay_code.contains("delay ("),
        "RelayManager.ino dilarang mengandung blocking delay()"
    );
    assert!(relay_code.contains("millis()"));
    assert!(relay_code.contains("MAX_RELAYS = 16"));
    assert!(relay_code.contains("SAFE_OUTPUT_PINS"));
    assert!(relay_code.contains("isSafeOutputPin"));
    assert!(relay_code.contains("triggerRelaysFromJson"));
    assert!(relay_code.contains("relayPrefs.begin(\"relay-config\""));
    assert!(relay_code.contains("DEFAULT_RIG_12CH_RELAYS"));
    assert!(relay_code.contains("loadDefaultRig12Relays"));
    assert!(relay_code.contains("\"EXTEND\""));
    assert!(relay_code.contains("\"QUEUE\""));
    assert!(relay_code.contains("xQueueSend"));

    // Pastikan seluruh sketch bebas blocking readStringUntil()
    for file in SKETCH_FILES {
        let code = strip_cpp_comments(&read_ino(file)?);
        assert!(
            !code.contains("readStringUntil"),
            "{file} masih menggunakan blocking readStringUntil()!"
        );
    }

    Ok(())
}

#[test]
fn firmware_v3_protocol_wifi_off_rollback_and_arduinojson_v7_compat(
) -> Result<(), Box<dyn std::error::Error>> {
    let wifi_src = read_ino("connectWifi.ino")?;
    assert!(wifi_src.contains("WiFi.mode(WIFI_OFF)"));
    assert!(wifi_src.contains("shutdownWiFiRadio"));
    assert!(wifi_src.contains("wifiConnectPending"));

    let serial_wifi_src = read_ino("SerialAndWifiManager.ino")?;
    assert!(serial_wifi_src.contains("CHANGE_WIFI_OK"));
    assert!(serial_wifi_src.contains("CHANGE_WIFI_FAILED:CONNECTION_FAILED"));
    assert!(serial_wifi_src.contains("connectWiFi(oldSSID, oldPassword)"));
    assert!(serial_wifi_src.contains("sendWiFiScanResult()"));
    assert!(serial_wifi_src.contains("comm_mode"));

    let cmd_src = read_ino("CommandManager.ino")?;
    for required in [
        "\\\"type\\\":\\\"PING\\\"",
        "sendTcpPong()",
        "response[\"type\"] = \"PONG\"",
        "SET_COMM_MODE:",
        "GET_COMM_MODE",
        "COMM_MODE_OK:",
        "SET_RELAYS:",
        "GET_RELAYS",
        "TEST_RELAY:",
        "TRIGGER_RELAYS:",
        "STOP_ALL_RELAYS",
        "STOP_ALL_RESULT",
        "STOP_ALL_OK",
        "enqueueRelayEvent",
        "LIKE :",
        "GIFT :",
        "FOLLOW :",
        "SHARE :",
        "CHANGE_WIFI:",
        "GET_INFO",
        "SCAN_WIFI",
        "RESTART",
    ] {
        assert!(
            cmd_src.contains(required),
            "CommandManager.ino wajib mendukung: {required}"
        );
    }
    assert!(!cmd_src.contains("TEST_LED"));
    assert!(!cmd_src.contains("lampu("));

    // ArduinoJson v7 & Arduino IDE auto-prototype safety
    for file in SKETCH_FILES {
        let code = strip_cpp_comments(&read_ino(file)?);
        if *file != "ArduinoTiktokLive.ino" {
            assert!(!code.contains("StaticJsonDocument"), "{file}");
            assert!(!code.contains("DynamicJsonDocument"), "{file}");
            assert!(!code.contains("createNestedArray"), "{file}");
            assert!(!code.contains("createNestedObject"), "{file}");
        }
        assert!(
            !code.contains("| (String("),
            "{file} mengandung StringSumHelper tidak kompatibel ArduinoJson v7"
        );
    }

    Ok(())
}
