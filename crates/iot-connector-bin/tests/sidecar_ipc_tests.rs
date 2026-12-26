//! End-to-end process tests untuk biner sidecar `trinity-tiktok-connector`:
//! memverifikasi `--self-check`, `--version`, serta protokol NDJSON stdin/stdout (`ping` & `shutdown`).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn connector_bin() -> &'static str {
    env!("CARGO_BIN_EXE_trinity-tiktok-connector")
}

#[test]
fn sidecar_self_check_and_version_succeed() -> Result<(), Box<dyn std::error::Error>> {
    let out = Command::new(connector_bin()).arg("--self-check").output()?;
    assert!(out.status.success());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(json["ok"], true);
    assert_eq!(json["name"], "trinity-tiktok-connector");
    assert_eq!(json["protocol_schema"], 1);

    let ver = Command::new(connector_bin()).arg("--version").output()?;
    assert!(ver.status.success());
    let ver_text = String::from_utf8(ver.stdout)?;
    assert!(ver_text.contains("trinity-tiktok-connector"));

    Ok(())
}

#[test]
fn sidecar_ndjson_ipc_ready_ping_reload_and_shutdown() -> Result<(), Box<dyn std::error::Error>> {
    let mut child = Command::new(connector_bin())
        .arg("--serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;

    let mut stdin = child.stdin.take().ok_or("missing child stdin")?;
    let stdout = child.stdout.take().ok_or("missing child stdout")?;
    let mut reader = BufReader::new(stdout);

    // 1. Terima event Ready saat startup
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let ready: serde_json::Value = serde_json::from_str(line.trim())?;
    assert_eq!(ready["type"], "ready");
    assert_eq!(ready["name"], "trinity-tiktok-connector");

    // 2. Kirim Ping -> terima Pong
    writeln!(stdin, r#"{{"cmd":"ping"}}"#)?;
    stdin.flush()?;
    line.clear();
    reader.read_line(&mut line)?;
    let pong: serde_json::Value = serde_json::from_str(line.trim())?;
    assert_eq!(pong["type"], "pong");

    // 3. Hot-reload ProtocolConfig tanpa restart sidecar!
    writeln!(
        stdin,
        r#"{{"cmd":"reload_config","config":{{"http_timeout_secs":20}}}}"#
    )?;
    stdin.flush()?;
    line.clear();
    reader.read_line(&mut line)?;
    let reloaded: serde_json::Value = serde_json::from_str(line.trim())?;
    assert_eq!(reloaded["type"], "config_reloaded");
    assert_eq!(reloaded["ok"], true);

    // 4. Shutdown bersih
    writeln!(stdin, r#"{{"cmd":"shutdown"}}"#)?;
    stdin.flush()?;
    let status = child.wait()?;
    assert!(status.success());

    Ok(())
}
