//! CLI pembantu penandatanganan & verifikasi kriptografi 100% Pure Rust (tanpa Python)
//! untuk `scripts/sign_app.ps1` dan GitHub Actions CI/CD (Fase 7 & ADR-003).

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::Utc;
use iot_security::{
    build_manifest_payload, canonicalize_json_payload, extract_rsa_public_key_from_der,
    sha256_file, verify_author_manifest, AuthorManifestEnvelope, ConnectorReleaseManifest,
};

/// Daftar berkas eksternal terpantau yang hadir baik di repositori maupun bundel rilis `dist/`
/// (aset visual `logo.png`/`app-icon.ico`/`splash.gif` sudah tertanam langsung di biner `.exe`
/// dan dilindungi oleh Windows PE Authenticode SHA-256).
const TRACKED_INTEGRITY_FILES: &[&str] = &[
    "certs/qhiran_codesign.cer",
    "config/protocol_config.json",
    "firmware/ArduinoTiktokLive/ArduinoTiktokLive.ino",
    "firmware/ArduinoTiktokLive/RelayManager.ino",
    "firmware/ArduinoTiktokLive/CommandManager.ino",
    "firmware/ArduinoTiktokLive/connectWifi.ino",
    "firmware/ArduinoTiktokLive/SerialAndWifiManager.ino",
    "firmware/ArduinoTiktokLive/AutentikasiKonektifitas.ino",
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("[trinity-sign-tool] ERROR: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return Err("Subcommand wajib diberikan.".to_string());
    };

    let flags = parse_flags(&args[1..])?;

    match cmd {
        "prepare-manifest" => cmd_prepare_manifest(&flags),
        "write-manifest" => cmd_write_manifest(&flags),
        "verify-manifest" => cmd_verify_manifest(&flags),
        "build-connector-manifest" => cmd_build_connector_manifest(&flags),
        "sha256" => {
            let file = req_flag(&flags, "--file")?;
            let digest = sha256_file(Path::new(&file)).map_err(|e| e.to_string())?;
            println!("{digest}");
            Ok(())
        }
        "--help" | "-h" | "help" => {
            print_usage();
            Ok(())
        }
        other => Err(format!("Subcommand tidak dikenal: '{other}'")),
    }
}

fn cmd_prepare_manifest(flags: &BTreeMap<String, String>) -> Result<(), String> {
    let cer_path = PathBuf::from(req_flag(flags, "--cer")?);
    let root_dir = PathBuf::from(
        flags
            .get("--root")
            .cloned()
            .unwrap_or_else(|| ".".to_string()),
    );
    let app_name = flags
        .get("--app-name")
        .cloned()
        .unwrap_or_else(|| "Trinity Live Studio (Engineered by QHIRAN)".to_string());
    let app_version = flags
        .get("--app-version")
        .cloned()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    let out_payload = PathBuf::from(req_flag(flags, "--out-payload")?);
    let out_canonical = PathBuf::from(req_flag(flags, "--out-canonical")?);

    let cer_bytes = fs::read(&cer_path).map_err(|e| format!("Gagal membaca .cer: {e}"))?;
    let cert_info =
        extract_rsa_public_key_from_der(&cer_bytes).map_err(|e| format!("Cert invalid: {e}"))?;

    let mut files_sha256 = BTreeMap::new();
    for rel in TRACKED_INTEGRITY_FILES {
        let full = root_dir.join(rel);
        if full.is_file() {
            let digest = sha256_file(&full).map_err(|e| format!("Hash {rel} gagal: {e}"))?;
            files_sha256.insert((*rel).to_string(), digest);
        }
    }

    let payload = build_manifest_payload(&app_name, &app_version, &cert_info, files_sha256);
    let canonical_bytes = canonicalize_json_payload(&payload);
    let pretty_payload = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;

    write_file_with_dirs(&out_payload, &pretty_payload)?;
    write_file_with_dirs(&out_canonical, &canonical_bytes)?;

    println!(
        "Prepared manifest payload ({} tracked files, key_bits={}).",
        payload
            .get("files_sha256")
            .and_then(serde_json::Value::as_object)
            .map_or(0, serde_json::Map::len),
        cert_info.key_bits
    );
    Ok(())
}

fn cmd_write_manifest(flags: &BTreeMap<String, String>) -> Result<(), String> {
    let payload_path = PathBuf::from(req_flag(flags, "--payload")?);
    let sig_b64 = req_flag(flags, "--signature-b64")?;
    let algorithm = flags
        .get("--algorithm")
        .cloned()
        .unwrap_or_else(|| "RSA-4096-PKCS1-v1_5-SHA256".to_string());
    let out_path = PathBuf::from(req_flag(flags, "--out")?);

    let raw_payload =
        fs::read_to_string(&payload_path).map_err(|e| format!("Gagal membaca payload: {e}"))?;
    let payload: serde_json::Value =
        serde_json::from_str(&raw_payload).map_err(|e| format!("Payload JSON invalid: {e}"))?;

    let envelope = AuthorManifestEnvelope {
        signature_algorithm: algorithm,
        payload,
        signature_b64: sig_b64.trim().to_string(),
    };
    let encoded = serde_json::to_vec_pretty(&envelope).map_err(|e| e.to_string())?;
    write_file_with_dirs(&out_path, &encoded)?;
    println!("Signed author manifest ditulis ke {}", out_path.display());
    Ok(())
}

fn cmd_verify_manifest(flags: &BTreeMap<String, String>) -> Result<(), String> {
    let cer_path = PathBuf::from(
        flags
            .get("--cer")
            .cloned()
            .unwrap_or_else(|| "certs/qhiran_codesign.cer".to_string()),
    );
    let manifest_path = PathBuf::from(
        flags
            .get("--manifest")
            .cloned()
            .unwrap_or_else(|| "certs/author_signature.json".to_string()),
    );
    let root_dir = PathBuf::from(
        flags
            .get("--root")
            .cloned()
            .unwrap_or_else(|| ".".to_string()),
    );

    let res = verify_author_manifest(&cer_path, &manifest_path, true, Some(&root_dir));
    println!(
        "{}",
        serde_json::to_string_pretty(&res).map_err(|e| e.to_string())?
    );
    if res.valid {
        Ok(())
    } else {
        Err(res.message)
    }
}

fn cmd_build_connector_manifest(flags: &BTreeMap<String, String>) -> Result<(), String> {
    let version = req_flag(flags, "--version")?;
    let notes = flags
        .get("--notes")
        .cloned()
        .unwrap_or_else(|| format!("Rilis resmi konektor TikTok LIVE v{version}"));
    let out_path = PathBuf::from(req_flag(flags, "--out")?);

    let connector_sha256 = match flags.get("--connector-file") {
        Some(path) if !path.trim().is_empty() => Some(
            sha256_file(Path::new(path)).map_err(|e| format!("SHA-256 connector gagal: {e}"))?,
        ),
        _ => None,
    };
    let protocol_config_sha256 = match flags.get("--config-file") {
        Some(path) if !path.trim().is_empty() => {
            Some(sha256_file(Path::new(path)).map_err(|e| format!("SHA-256 config gagal: {e}"))?)
        }
        _ => None,
    };

    let manifest = ConnectorReleaseManifest {
        schema_version: 1,
        version,
        release_notes: notes,
        published_at_utc: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        connector_url: flags
            .get("--connector-url")
            .cloned()
            .filter(|v| !v.is_empty()),
        connector_sha256,
        connector_sig_b64: flags
            .get("--connector-sig-b64")
            .cloned()
            .filter(|v| !v.is_empty()),
        protocol_config_url: flags.get("--config-url").cloned().filter(|v| !v.is_empty()),
        protocol_config_sha256,
        protocol_config_sig_b64: flags
            .get("--config-sig-b64")
            .cloned()
            .filter(|v| !v.is_empty()),
    };

    let encoded = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    write_file_with_dirs(&out_path, &encoded)?;
    println!(
        "Connector release manifest ditulis ke {}",
        out_path.display()
    );
    Ok(())
}

fn parse_flags(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    let mut idx = 0;
    while idx < args.len() {
        let key = &args[idx];
        if !key.starts_with("--") {
            return Err(format!("Argumen tidak terduga: '{key}'"));
        }
        let val = args
            .get(idx + 1)
            .ok_or_else(|| format!("Flag '{key}' memerlukan nilai."))?;
        map.insert(key.clone(), val.clone());
        idx += 2;
    }
    Ok(map)
}

fn req_flag(flags: &BTreeMap<String, String>, key: &str) -> Result<String, String> {
    flags
        .get(key)
        .filter(|v| !v.trim().is_empty())
        .cloned()
        .ok_or_else(|| format!("Flag wajib '{key}' tidak diberikan."))
}

fn write_file_with_dirs(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder: {e}"))?;
        }
    }
    fs::write(path, bytes).map_err(|e| format!("Gagal menulis {}: {e}", path.display()))
}

fn print_usage() {
    eprintln!(
        "Trinity Sign Tool (Pure Rust — QHIRAN Studio)\n\
         Subcommands:\n\
         - prepare-manifest --cer <cer> --out-payload <json> --out-canonical <bin> [--root <dir>] [--app-name <name>] [--app-version <ver>]\n\
         - write-manifest --payload <json> --signature-b64 <b64> --out <manifest.json> [--algorithm <alg>]\n\
         - verify-manifest [--cer <cer>] [--manifest <json>] [--root <dir>]\n\
         - build-connector-manifest --version <ver> --out <json> [--notes <str>] [--connector-file <exe> --connector-url <url> --connector-sig-b64 <b64>] [--config-file <json> --config-url <url> --config-sig-b64 <b64>]\n\
         - sha256 --file <path>"
    );
}
