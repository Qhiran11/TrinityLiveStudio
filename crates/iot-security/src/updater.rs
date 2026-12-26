//! Zero-Touch Signed Connector Updater (ADR-003):
//! - Lapis 1: Hot-reload `protocol_config.json` bertanda tangan RSA-4096 (instan, tanpa restart).
//! - Lapis 2: Pembaruan Sidecar Binary `trinity-tiktok-connector.exe` dengan verifikasi ganda
//!   (SHA-256 + RSA-4096 PKCS#1 v1.5), smoke-test `--self-check`, atomic swap, dan rollback otomatis.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use base64::Engine;
use chrono::Utc;
use directories::BaseDirs;
use iot_tiktok::ProtocolConfig;
use semver::Version;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::error::SecurityError;
use crate::x509_rsa::{
    extract_rsa_public_key_from_der, sha256_bytes, verify_rsa_pkcs1_v15_sha256,
    CertificatePublicInfo,
};

#[cfg(target_os = "windows")]
pub const CONNECTOR_BINARY_NAME: &str = "trinity-tiktok-connector.exe";
#[cfg(not(target_os = "windows"))]
pub const CONNECTOR_BINARY_NAME: &str = "trinity-tiktok-connector";

/// Lokasi penyimpanan lokal terkelola di `%APPDATA%\IoTTikTokLive\` untuk updater konektor.
#[derive(Debug, Clone)]
pub struct ConnectorStoragePaths {
    pub base_dir: PathBuf,
    pub protocol_config_path: PathBuf,
    pub protocol_config_backup_path: PathBuf,
    pub active_binary_path: PathBuf,
    pub backup_binary_path: PathBuf,
    pub staging_binary_path: PathBuf,
    pub installed_manifest_path: PathBuf,
}

impl ConnectorStoragePaths {
    pub fn from_base_dir(base_dir: PathBuf) -> Self {
        let connectors = base_dir.join("connectors");
        Self {
            protocol_config_path: base_dir.join("protocol_config.json"),
            protocol_config_backup_path: base_dir.join("protocol_config.json.bak"),
            active_binary_path: connectors.join("active").join(CONNECTOR_BINARY_NAME),
            backup_binary_path: connectors.join("backup").join(CONNECTOR_BINARY_NAME),
            staging_binary_path: connectors.join("staging").join(CONNECTOR_BINARY_NAME),
            installed_manifest_path: connectors.join("connector_manifest.json"),
            base_dir,
        }
    }

    pub fn default_os() -> Self {
        let base_dir = if let Some(appdata) = std::env::var_os("APPDATA") {
            if !appdata.is_empty() {
                PathBuf::from(appdata).join("IoTTikTokLive")
            } else {
                fallback_config_dir()
            }
        } else {
            fallback_config_dir()
        };
        Self::from_base_dir(base_dir)
    }
}

fn fallback_config_dir() -> PathBuf {
    BaseDirs::new()
        .map(|d| d.home_dir().join(".config").join("iot_tiktok_live"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Manifest rilis resmi yang diterbitkan oleh GitHub Actions Auto-Bot (ADR-003).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorReleaseManifest {
    pub schema_version: u32,
    pub version: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub published_at_utc: String,
    /// URL unduhan biner sidecar (opsional bila rilis ini hanya memperbarui `protocol_config.json`).
    pub connector_url: Option<String>,
    pub connector_sha256: Option<String>,
    pub connector_sig_b64: Option<String>,
    /// URL unduhan `protocol_config.json` (opsional).
    pub protocol_config_url: Option<String>,
    pub protocol_config_sha256: Option<String>,
    pub protocol_config_sig_b64: Option<String>,
}

/// Status konektor yang saat ini terpasang di mesin klien.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledConnectorState {
    pub version: String,
    pub installed_at_utc: String,
    pub binary_sha256: Option<String>,
    pub protocol_config_sha256: Option<String>,
}

/// Hasil pengecekan pembaruan terhadap server rilis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_notes: String,
    pub manifest: ConnectorReleaseManifest,
}

/// Laporan hasil pemasangan pembaruan konektor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInstallReport {
    pub installed_version: String,
    pub updated_binary: bool,
    pub updated_protocol_config: bool,
    pub self_check_passed: bool,
    pub message: String,
}

/// Pengelola pembaruan konektor TikTok LIVE bertanda tangan RSA-4096 milik QHIRAN.
pub struct ConnectorUpdater {
    paths: ConnectorStoragePaths,
    pub_cert: CertificatePublicInfo,
    http: reqwest::Client,
    release_manifest_url: String,
}

impl ConnectorUpdater {
    /// Membuat updater dengan byte sertifikat X.509 DER (`certs/qhiran_codesign.cer`).
    pub fn new(
        paths: ConnectorStoragePaths,
        cer_bytes: &[u8],
        release_manifest_url: impl Into<String>,
    ) -> Result<Self, SecurityError> {
        let pub_cert = extract_rsa_public_key_from_der(cer_bytes)?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("TrinityLiveStudio-Updater/3.0")
            .build()?;
        Ok(Self {
            paths,
            pub_cert,
            http,
            release_manifest_url: release_manifest_url.into(),
        })
    }

    pub fn paths(&self) -> &ConnectorStoragePaths {
        &self.paths
    }

    pub fn installed_state(&self) -> Option<InstalledConnectorState> {
        let text = fs::read_to_string(&self.paths.installed_manifest_path).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Memuat `ProtocolConfig` aktif jika ada override valid di `%APPDATA%`, atau default bawaan.
    pub fn load_effective_protocol_config(&self) -> ProtocolConfig {
        ProtocolConfig::load_from_file(&self.paths.protocol_config_path).unwrap_or_default()
    }

    /// Memeriksa apakah tersedia versi konektor lebih baru di URL manifest rilis.
    pub async fn check_for_update(
        &self,
        current_version: &str,
    ) -> Result<UpdateCheckResult, SecurityError> {
        let resp = self
            .http
            .get(&self.release_manifest_url)
            .send()
            .await
            .map_err(|e| {
                SecurityError::UpdateFailed(format!(
                    "Tidak dapat terhubung ke server pembaruan. Periksa koneksi internet Anda ({e})."
                ))
            })?;

        let status = resp.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(UpdateCheckResult {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                update_available: false,
                release_notes:
                    "Belum ada paket pembaruan konektor tambahan di server rilis — Anda sudah memakai konektor bawaan terbaru."
                        .to_string(),
                manifest: ConnectorReleaseManifest {
                    schema_version: 1,
                    version: current_version.to_string(),
                    release_notes: String::new(),
                    published_at_utc: String::new(),
                    connector_url: None,
                    connector_sha256: None,
                    connector_sig_b64: None,
                    protocol_config_url: None,
                    protocol_config_sha256: None,
                    protocol_config_sig_b64: None,
                },
            });
        }
        if status == reqwest::StatusCode::FORBIDDEN
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            return Err(SecurityError::UpdateFailed(
                "Server rilis sedang membatasi permintaan sementara (rate-limit). Coba lagi beberapa saat lagi."
                    .to_string(),
            ));
        }
        if !status.is_success() {
            return Err(SecurityError::UpdateFailed(format!(
                "Server pembaruan mengembalikan status HTTP {} — coba lagi nanti.",
                status.as_u16()
            )));
        }

        let manifest: ConnectorReleaseManifest = resp.json().await.map_err(|e| {
            SecurityError::UpdateFailed(format!(
                "Format manifest pembaruan dari server tidak valid: {e}"
            ))
        })?;

        let update_available = is_newer_version(current_version, &manifest.version);
        Ok(UpdateCheckResult {
            current_version: current_version.to_string(),
            latest_version: manifest.version.clone(),
            update_available,
            release_notes: manifest.release_notes.clone(),
            manifest,
        })
    }

    /// Lapis 1: Memverifikasi tanda tangan RSA-4096 & skema `protocol_config.json`, lalu menerapkannya secara atomik.
    pub fn apply_signed_protocol_config(
        &self,
        raw_bytes: &[u8],
        expected_sha256: Option<&str>,
        sig_b64: &str,
    ) -> Result<ProtocolConfig, SecurityError> {
        self.verify_payload_integrity(raw_bytes, expected_sha256, sig_b64, "protocol_config.json")?;

        let text = std::str::from_utf8(raw_bytes).map_err(|e| {
            SecurityError::UpdateFailed(format!("protocol_config.json bukan UTF-8 valid: {e}"))
        })?;
        let parsed: ProtocolConfig = serde_json::from_str(text).map_err(|e| {
            SecurityError::UpdateFailed(format!("skema protocol_config.json tidak valid: {e}"))
        })?;

        ensure_parent_dir(&self.paths.protocol_config_path)?;
        if self.paths.protocol_config_path.exists() {
            let _ = fs::copy(
                &self.paths.protocol_config_path,
                &self.paths.protocol_config_backup_path,
            );
        }
        atomic_write_bytes(&self.paths.protocol_config_path, raw_bytes)?;
        info!(path = %self.paths.protocol_config_path.display(), "protocol_config.json diperbarui & terverifikasi RSA");
        Ok(parsed)
    }

    /// Mengunduh, memverifikasi (SHA-256 + RSA-4096), menjalankan `--self-check`, lalu melakukan
    /// *atomic swap* dengan **rollback otomatis** jika tahap mana pun gagal.
    pub async fn download_and_install(
        &self,
        manifest: &ConnectorReleaseManifest,
        run_self_check: bool,
    ) -> Result<UpdateInstallReport, SecurityError> {
        let mut updated_protocol_config = false;
        let mut updated_binary = false;
        let mut self_check_passed = false;
        let mut binary_sha256 = None;
        let mut config_sha256 = None;

        // 1. Lapis 1 (opsional): protocol_config.json
        if let Some(cfg_url) = manifest.protocol_config_url.as_deref() {
            let sig_b64 = manifest.protocol_config_sig_b64.as_deref().ok_or_else(|| {
                SecurityError::InvalidSignature(
                    "Tanda tangan RSA protocol_config.json wajib ada.".to_string(),
                )
            })?;
            let bytes = self
                .http
                .get(cfg_url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;
            let _ = self.apply_signed_protocol_config(
                &bytes,
                manifest.protocol_config_sha256.as_deref(),
                sig_b64,
            )?;
            config_sha256 = Some(sha256_bytes(&bytes));
            updated_protocol_config = true;
        }

        // 2. Lapis 2 (opsional): Sidecar binary konektor
        if let Some(bin_url) = manifest.connector_url.as_deref() {
            let expected_sha = manifest.connector_sha256.as_deref().ok_or_else(|| {
                SecurityError::HashMismatch(
                    "Hash SHA-256 biner konektor wajib tercantum pada manifest.".to_string(),
                )
            })?;
            let sig_b64 = manifest.connector_sig_b64.as_deref().ok_or_else(|| {
                SecurityError::InvalidSignature(
                    "Tanda tangan RSA biner konektor wajib tercantum pada manifest.".to_string(),
                )
            })?;

            let bytes = self
                .http
                .get(bin_url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;

            // WAJIB verifikasi SHA-256 + RSA sebelum menulis ke staging!
            self.verify_payload_integrity(
                &bytes,
                Some(expected_sha),
                sig_b64,
                CONNECTOR_BINARY_NAME,
            )?;

            ensure_parent_dir(&self.paths.staging_binary_path)?;
            ensure_parent_dir(&self.paths.active_binary_path)?;
            ensure_parent_dir(&self.paths.backup_binary_path)?;

            fs::write(&self.paths.staging_binary_path, &bytes)?;

            if run_self_check {
                if let Err(err) = run_connector_self_check(&self.paths.staging_binary_path) {
                    let _ = fs::remove_file(&self.paths.staging_binary_path);
                    return Err(err);
                }
                self_check_passed = true;
            }

            // Cadangkan biner aktif sebelumnya agar bisa rollback otomatis bila swap gagal
            let had_previous = self.paths.active_binary_path.is_file();
            if had_previous {
                fs::copy(
                    &self.paths.active_binary_path,
                    &self.paths.backup_binary_path,
                )?;
            }

            if let Err(swap_err) = replace_file_atomically(
                &self.paths.staging_binary_path,
                &self.paths.active_binary_path,
            ) {
                let _ = fs::remove_file(&self.paths.staging_binary_path);
                if had_previous && self.paths.backup_binary_path.is_file() {
                    let _ = fs::copy(
                        &self.paths.backup_binary_path,
                        &self.paths.active_binary_path,
                    );
                }
                return Err(SecurityError::UpdateFailed(format!(
                    "Swap biner konektor gagal (rollback otomatis diterapkan): {swap_err}"
                )));
            }

            binary_sha256 = Some(sha256_bytes(&bytes));
            updated_binary = true;
        }

        if !updated_binary && !updated_protocol_config {
            return Err(SecurityError::UpdateFailed(
                "Manifest rilis tidak berisi artefak pembaruan apa pun.".to_string(),
            ));
        }

        let state = InstalledConnectorState {
            version: manifest.version.clone(),
            installed_at_utc: Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
            binary_sha256,
            protocol_config_sha256: config_sha256,
        };
        ensure_parent_dir(&self.paths.installed_manifest_path)?;
        let state_bytes = serde_json::to_vec_pretty(&state)?;
        atomic_write_bytes(&self.paths.installed_manifest_path, &state_bytes)?;

        Ok(UpdateInstallReport {
            installed_version: manifest.version.clone(),
            updated_binary,
            updated_protocol_config,
            self_check_passed,
            message: format!(
                "Pembaruan konektor v{} berhasil diverifikasi dan diterapkan.",
                manifest.version
            ),
        })
    }

    /// Memulihkan biner & konfigurasi dari salinan cadangan (`backup/`) jika ada.
    pub fn rollback(&self) -> Result<bool, SecurityError> {
        let mut restored = false;
        if self.paths.backup_binary_path.is_file() {
            ensure_parent_dir(&self.paths.active_binary_path)?;
            fs::copy(
                &self.paths.backup_binary_path,
                &self.paths.active_binary_path,
            )?;
            restored = true;
        }
        if self.paths.protocol_config_backup_path.is_file() {
            fs::copy(
                &self.paths.protocol_config_backup_path,
                &self.paths.protocol_config_path,
            )?;
            restored = true;
        }
        if restored {
            warn!("Rollback konektor ke versi cadangan berhasil dilakukan");
        }
        Ok(restored)
    }

    /// Menghapus seluruh override konektor & konfigurasi protokol agar kembali ke versi bawaan aplikasi.
    pub fn reset_to_bundled(&self) -> Result<(), SecurityError> {
        for path in [
            &self.paths.active_binary_path,
            &self.paths.backup_binary_path,
            &self.paths.staging_binary_path,
            &self.paths.installed_manifest_path,
            &self.paths.protocol_config_path,
            &self.paths.protocol_config_backup_path,
        ] {
            if path.is_file() {
                fs::remove_file(path)?;
            }
        }
        info!("Konektor & konfigurasi protokol dikembalikan ke bawaan aplikasi");
        Ok(())
    }

    fn verify_payload_integrity(
        &self,
        raw_bytes: &[u8],
        expected_sha256: Option<&str>,
        sig_b64: &str,
        label: &str,
    ) -> Result<(), SecurityError> {
        if let Some(expected) = expected_sha256 {
            let actual = sha256_bytes(raw_bytes);
            if actual != expected.trim().to_uppercase() {
                return Err(SecurityError::HashMismatch(format!(
                    "{label}: SHA-256 tidak cocok (diharapkan {}, aktual {actual}).",
                    expected.trim().to_uppercase()
                )));
            }
        }

        let sig_bytes = base64::engine::general_purpose::STANDARD.decode(sig_b64.trim())?;
        if !verify_rsa_pkcs1_v15_sha256(&self.pub_cert.public_key, raw_bytes, &sig_bytes) {
            return Err(SecurityError::InvalidSignature(format!(
                "{label}: tanda tangan kriptografi RSA-SHA256 tidak sah!"
            )));
        }
        Ok(())
    }
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    let clean_cur = current.trim().trim_start_matches('v');
    let clean_lat = latest.trim().trim_start_matches('v');
    match (Version::parse(clean_cur), Version::parse(clean_lat)) {
        (Ok(cur), Ok(lat)) => lat > cur,
        _ => clean_lat != clean_cur,
    }
}

fn run_connector_self_check(binary_path: &Path) -> Result<(), SecurityError> {
    let output = Command::new(binary_path)
        .arg("--self-check")
        .output()
        .map_err(|e| {
            SecurityError::UpdateFailed(format!(
                "gagal menjalankan --self-check pada konektor baru: {e}"
            ))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(SecurityError::UpdateFailed(format!(
            "smoke test --self-check gagal (exit {:?}): {}",
            output.status.code(),
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).map_err(|e| {
        SecurityError::UpdateFailed(format!("output --self-check bukan JSON valid: {e}"))
    })?;
    if parsed.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err(SecurityError::UpdateFailed(
            "smoke test --self-check tidak mengembalikan ok=true.".to_string(),
        ));
    }
    Ok(())
}

fn ensure_parent_dir(path: &Path) -> Result<(), SecurityError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

fn atomic_write_bytes(target: &Path, data: &[u8]) -> Result<(), SecurityError> {
    let mut tmp_os = target.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);
    fs::write(&tmp_path, data)?;
    replace_file_atomically(&tmp_path, target)
}

fn replace_file_atomically(src: &Path, dst: &Path) -> Result<(), SecurityError> {
    if let Err(rename_err) = fs::rename(src, dst) {
        if let Err(copy_err) = fs::copy(src, dst) {
            return Err(SecurityError::Io(
                if copy_err.kind() != std::io::ErrorKind::Other {
                    copy_err
                } else {
                    rename_err
                },
            ));
        }
        let _ = fs::remove_file(src);
    }
    Ok(())
}
