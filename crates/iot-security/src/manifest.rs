//! Verifikasi manifest identitas pembuat (`certs/author_signature.json`) dan integritas SHA-256 berkas inti.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::error::SecurityError;
use crate::x509_rsa::{
    canonicalize_json_payload, extract_rsa_public_key_from_der, sha256_file,
    verify_rsa_pkcs1_v15_sha256, CertificatePublicInfo,
};

pub const DEFAULT_CREATOR: &str = "Muh. Qhiran. N (QHIRAN)";
pub const DEFAULT_ORGANIZATION: &str = "QHIRAN Studio";

/// Amplop JSON manifest bertanda tangan (kompatibel 100% dengan `certs/author_signature.json` v2/v3).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorManifestEnvelope {
    pub signature_algorithm: String,
    pub payload: serde_json::Value,
    pub signature_b64: String,
}

/// Status hasil verifikasi manifest kriptografi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManifestStatus {
    Valid,
    Missing,
    Corrupt,
    InvalidSignature,
    ThumbprintMismatch,
    FilesTampered,
}

/// Hasil terstruktur verifikasi manifest pembuat RSA + SHA-256.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestVerificationResult {
    pub valid: bool,
    pub status: ManifestStatus,
    pub message: String,
    pub creator: String,
    pub organization: String,
    pub app_name: String,
    pub app_version: String,
    pub key_bits: Option<usize>,
    pub cert_thumbprint_sha256: Option<String>,
    pub cert_thumbprint_sha1: Option<String>,
    pub signed_at_utc: Option<String>,
    pub algorithm: Option<String>,
    pub signed_files_count: usize,
    pub tampered_files: Vec<String>,
}

/// Menyusun objek payload manifest identitas pembuat + hash SHA-256 berkas untuk ditandatangani.
pub fn build_manifest_payload(
    app_name: &str,
    app_version: &str,
    cert: &CertificatePublicInfo,
    files_sha256: BTreeMap<String, String>,
) -> serde_json::Value {
    serde_json::json!({
        "schema_version": 1,
        "app_name": app_name,
        "app_version": app_version,
        "creator": DEFAULT_CREATOR,
        "organization": DEFAULT_ORGANIZATION,
        "certificate": {
            "subject": cert.subject,
            "issuer": cert.issuer,
            "thumbprint_sha1": cert.thumbprint_sha1.to_uppercase(),
            "thumbprint_sha256": cert.thumbprint_sha256.to_uppercase(),
            "valid_from": cert.valid_from,
            "valid_to": cert.valid_to,
        },
        "signed_at_utc": Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        "files_sha256": files_sha256,
    })
}

/// Memverifikasi keaslian manifest bertanda tangan RSA + SHA-256 menggunakan sertifikat publik `.cer`
/// serta (opsional) memeriksa integritas SHA-256 seluruh berkas yang tercatat di `files_sha256`.
pub fn verify_author_manifest(
    cer_path: &Path,
    manifest_path: &Path,
    check_files: bool,
    root_dir: Option<&Path>,
) -> ManifestVerificationResult {
    if !cer_path.is_file() || !manifest_path.is_file() {
        return ManifestVerificationResult {
            valid: false,
            status: ManifestStatus::Missing,
            message: "Berkas sertifikat publik (.cer) atau manifest tanda tangan belum ditemukan."
                .to_string(),
            creator: DEFAULT_CREATOR.to_string(),
            organization: DEFAULT_ORGANIZATION.to_string(),
            app_name: String::new(),
            app_version: String::new(),
            key_bits: None,
            cert_thumbprint_sha256: None,
            cert_thumbprint_sha1: None,
            signed_at_utc: None,
            algorithm: None,
            signed_files_count: 0,
            tampered_files: Vec::new(),
        };
    }

    let parsed = (|| -> Result<(crate::x509_rsa::CertificatePublicInfo, AuthorManifestEnvelope, Vec<u8>), SecurityError> {
        let cer_bytes = fs::read(cer_path)?;
        let pub_info = extract_rsa_public_key_from_der(&cer_bytes)?;
        let manifest_text = fs::read_to_string(manifest_path)?;
        let envelope: AuthorManifestEnvelope = serde_json::from_str(&manifest_text)?;
        if !envelope.payload.is_object() || envelope.signature_b64.trim().is_empty() {
            return Err(SecurityError::InvalidSignature(
                "Struktur manifest tidak lengkap.".to_string(),
            ));
        }
        let sig_bytes = base64::engine::general_purpose::STANDARD
            .decode(envelope.signature_b64.trim())?;
        Ok((pub_info, envelope, sig_bytes))
    })();

    let (pub_info, envelope, sig_bytes) = match parsed {
        Ok(v) => v,
        Err(err) => {
            return ManifestVerificationResult {
                valid: false,
                status: ManifestStatus::Corrupt,
                message: format!("Gagal membaca sertifikat atau manifest: {err}"),
                creator: DEFAULT_CREATOR.to_string(),
                organization: DEFAULT_ORGANIZATION.to_string(),
                app_name: String::new(),
                app_version: String::new(),
                key_bits: None,
                cert_thumbprint_sha256: None,
                cert_thumbprint_sha1: None,
                signed_at_utc: None,
                algorithm: None,
                signed_files_count: 0,
                tampered_files: Vec::new(),
            };
        }
    };

    let creator = envelope
        .payload
        .get("creator")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?")
        .to_string();
    let organization = envelope
        .payload
        .get("organization")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(DEFAULT_ORGANIZATION)
        .to_string();
    let app_name = envelope
        .payload
        .get("app_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    let app_version = envelope
        .payload
        .get("app_version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    let signed_at_utc = envelope
        .payload
        .get("signed_at_utc")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string);

    let canonical = canonicalize_json_payload(&envelope.payload);
    if !verify_rsa_pkcs1_v15_sha256(&pub_info.public_key, &canonical, &sig_bytes) {
        return ManifestVerificationResult {
            valid: false,
            status: ManifestStatus::InvalidSignature,
            message:
                "PERINGATAN: Tanda tangan kriptografi RSA-SHA256 TIDAK SAH (manifest dimodifikasi)!"
                    .to_string(),
            creator,
            organization,
            app_name,
            app_version,
            key_bits: Some(pub_info.key_bits),
            cert_thumbprint_sha256: Some(pub_info.thumbprint_sha256),
            cert_thumbprint_sha1: Some(pub_info.thumbprint_sha1),
            signed_at_utc,
            algorithm: Some(envelope.signature_algorithm),
            signed_files_count: 0,
            tampered_files: Vec::new(),
        };
    }

    let manifest_fp256 = envelope
        .payload
        .get("certificate")
        .and_then(|c| c.get("thumbprint_sha256"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_uppercase();
    if manifest_fp256 != pub_info.thumbprint_sha256 {
        return ManifestVerificationResult {
            valid: false,
            status: ManifestStatus::ThumbprintMismatch,
            message:
                "PERINGATAN: Sidik jari sertifikat tidak cocok dengan manifest bertanda tangan!"
                    .to_string(),
            creator,
            organization,
            app_name,
            app_version,
            key_bits: Some(pub_info.key_bits),
            cert_thumbprint_sha256: Some(pub_info.thumbprint_sha256),
            cert_thumbprint_sha1: Some(pub_info.thumbprint_sha1),
            signed_at_utc,
            algorithm: Some(envelope.signature_algorithm),
            signed_files_count: 0,
            tampered_files: Vec::new(),
        };
    }

    let files_map = envelope
        .payload
        .get("files_sha256")
        .and_then(serde_json::Value::as_object);
    let signed_files_count = files_map.map_or(0, serde_json::Map::len);

    let mut tampered = Vec::new();
    if check_files {
        if let (Some(map), Some(base_dir)) = (files_map, root_dir) {
            for (rel_path, expected_val) in map {
                let Some(expected_hash) = expected_val.as_str() else {
                    continue;
                };
                let candidate = base_dir.join(rel_path);
                if !candidate.is_file() {
                    tampered.push(format!("{rel_path} (hilang)"));
                    continue;
                }
                match sha256_file(&candidate) {
                    Ok(actual) if actual == expected_hash.to_uppercase() => {}
                    _ => tampered.push(rel_path.clone()),
                }
            }
        }
    }

    if !tampered.is_empty() {
        return ManifestVerificationResult {
            valid: false,
            status: ManifestStatus::FilesTampered,
            message: format!(
                "PERINGATAN: {} berkas tidak sesuai hash bertanda tangan!",
                tampered.len()
            ),
            creator,
            organization,
            app_name,
            app_version,
            key_bits: Some(pub_info.key_bits),
            cert_thumbprint_sha256: Some(pub_info.thumbprint_sha256),
            cert_thumbprint_sha1: Some(pub_info.thumbprint_sha1),
            signed_at_utc,
            algorithm: Some(envelope.signature_algorithm),
            signed_files_count,
            tampered_files: tampered,
        };
    }

    ManifestVerificationResult {
        valid: true,
        status: ManifestStatus::Valid,
        message: format!(
            "Tanda tangan kriptografi RSA-{} + SHA-256 VALID.",
            pub_info.key_bits
        ),
        creator,
        organization,
        app_name,
        app_version,
        key_bits: Some(pub_info.key_bits),
        cert_thumbprint_sha256: Some(pub_info.thumbprint_sha256),
        cert_thumbprint_sha1: Some(pub_info.thumbprint_sha1),
        signed_at_utc,
        algorithm: Some(envelope.signature_algorithm),
        signed_files_count,
        tampered_files: Vec::new(),
    }
}
