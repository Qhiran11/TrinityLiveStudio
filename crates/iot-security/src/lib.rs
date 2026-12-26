//! # `iot-security` — Keamanan Kriptografi, Verifikasi Integritas & Zero-Touch Connector Updater
//!
//! Crate keamanan untuk **Trinity Live Studio *(Engineered by QHIRAN)***:
//! - [`x509_rsa`]: Parsing sertifikat X.509 DER (`certs/qhiran_codesign.cer`), ekstraksi kunci publik RSA,
//!   kanonikalisasi JSON deterministik (paritas 100% Python `ensure_ascii=True, sort_keys=True`),
//!   dan verifikasi RSA PKCS#1 v1.5 + SHA-256 (RFC 8017).
//! - [`manifest`]: Verifikasi manifest pembuat (`author_signature.json`) & integritas SHA-256 berkas inti.
//! - [`authenticode`]: Pemeriksaan tanda tangan Windows Authenticode PE (`.exe`).
//! - [`updater`]: Pembaruan konektor mandiri 2-lapis sesuai **ADR-003** (`protocol_config.json` hot-reload
//!   + Sidecar Binary `trinity-tiktok-connector.exe` bertanda tangan RSA-4096 + atomic swap & auto-rollback).

pub mod authenticode;
pub mod error;
pub mod manifest;
pub mod updater;
pub mod x509_rsa;

pub use authenticode::{
    verify_application_signature, verify_application_signature_with_embedded_cer,
    verify_pe_authenticode, ApplicationSignatureReport, AuthenticodeReport, AuthenticodeStatus,
};
pub use error::SecurityError;
pub use manifest::{
    build_manifest_payload, verify_author_manifest, AuthorManifestEnvelope, ManifestStatus,
    ManifestVerificationResult,
};
pub use updater::{
    ConnectorReleaseManifest, ConnectorStoragePaths, ConnectorUpdater, InstalledConnectorState,
    UpdateCheckResult, UpdateInstallReport,
};
pub use x509_rsa::{
    canonicalize_json_payload, extract_rsa_public_key_from_der, sha256_bytes, sha256_file,
    verify_rsa_pkcs1_v15_sha256, CertificatePublicInfo,
};
