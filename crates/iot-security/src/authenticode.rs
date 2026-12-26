//! Pemeriksaan tanda tangan digital Windows PE Authenticode (`.exe`)
//! serta laporan gabungan verifikasi keaslian aplikasi.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::manifest::{
    verify_author_manifest, ManifestStatus, ManifestVerificationResult, DEFAULT_CREATOR,
    DEFAULT_ORGANIZATION,
};
use crate::x509_rsa::{extract_rsa_public_key_from_der, sha256_file};

/// Status hasil verifikasi Windows PE Authenticode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthenticodeStatus {
    Valid,
    SelfSignedIntact,
    Unsigned,
    Tampered,
    UntrustedChain,
    NotFound,
    NonWindows,
    CheckError,
}

/// Laporan terstruktur pemeriksaan Windows PE Authenticode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthenticodeReport {
    pub checked: bool,
    pub status: AuthenticodeStatus,
    pub windows_status: String,
    pub message: String,
    pub signer_subject: String,
    pub signer_issuer: String,
    pub thumbprint_sha1: String,
    pub algorithm: String,
    pub timestamper: String,
    pub exe_path: String,
    pub exe_sha256: String,
}

/// Laporan lengkap gabungan: Manifest RSA-4096 + Windows Authenticode PE.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationSignatureReport {
    pub overall_valid: bool,
    pub manifest: ManifestVerificationResult,
    pub authenticode: AuthenticodeReport,
}

/// Memeriksa tanda tangan Windows Authenticode PE pada `exe_path` (atau `std::env::current_exe()` jika `None`).
pub fn verify_pe_authenticode(exe_path: Option<&Path>) -> AuthenticodeReport {
    let target_buf = match exe_path {
        Some(p) => p.to_path_buf(),
        None => match std::env::current_exe() {
            Ok(p) => p,
            Err(err) => {
                return AuthenticodeReport {
                    checked: false,
                    status: AuthenticodeStatus::CheckError,
                    windows_status: String::new(),
                    message: format!("Tidak dapat menentukan path executable aktif: {err}"),
                    signer_subject: String::new(),
                    signer_issuer: String::new(),
                    thumbprint_sha1: String::new(),
                    algorithm: String::new(),
                    timestamper: String::new(),
                    exe_path: String::new(),
                    exe_sha256: String::new(),
                };
            }
        },
    };

    if !target_buf.is_file() {
        return AuthenticodeReport {
            checked: false,
            status: AuthenticodeStatus::NotFound,
            windows_status: String::new(),
            message: format!("Executable tidak ditemukan: {}", target_buf.display()),
            signer_subject: String::new(),
            signer_issuer: String::new(),
            thumbprint_sha1: String::new(),
            algorithm: String::new(),
            timestamper: String::new(),
            exe_path: target_buf.display().to_string(),
            exe_sha256: String::new(),
        };
    }

    let exe_sha256 = sha256_file(&target_buf).unwrap_or_default();

    #[cfg(not(target_os = "windows"))]
    {
        AuthenticodeReport {
            checked: false,
            status: AuthenticodeStatus::NonWindows,
            windows_status: String::new(),
            message: "Verifikasi Windows Authenticode hanya tersedia di Windows.".to_string(),
            signer_subject: String::new(),
            signer_issuer: String::new(),
            thumbprint_sha1: String::new(),
            algorithm: String::new(),
            timestamper: String::new(),
            exe_path: target_buf.display().to_string(),
            exe_sha256,
        }
    }

    #[cfg(target_os = "windows")]
    {
        query_windows_authenticode(&target_buf, exe_sha256)
    }
}

#[cfg(target_os = "windows")]
fn query_windows_authenticode(target: &Path, exe_sha256: String) -> AuthenticodeReport {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ps_script = concat!(
        "$sig = Get-AuthenticodeSignature -LiteralPath $env:TRINITY_SIG_TARGET; ",
        "$obj = [ordered]@{",
        "status = [string]$sig.Status; ",
        "status_message = [string]$sig.StatusMessage; ",
        "signer_subject = if ($sig.SignerCertificate) { [string]$sig.SignerCertificate.Subject } else { '' }; ",
        "signer_issuer = if ($sig.SignerCertificate) { [string]$sig.SignerCertificate.Issuer } else { '' }; ",
        "thumbprint = if ($sig.SignerCertificate) { [string]$sig.SignerCertificate.Thumbprint } else { '' }; ",
        "algorithm = if ($sig.SignerCertificate) { [string]$sig.SignerCertificate.SignatureAlgorithm.FriendlyName } else { '' }; ",
        "timestamper = if ($sig.TimeStamperCertificate) { [string]$sig.TimeStamperCertificate.Subject } else { '' }",
        "}; $obj | ConvertTo-Json -Compress"
    );

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .env("TRINITY_SIG_TARGET", target.as_os_str())
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(proc_out) = output else {
        return AuthenticodeReport {
            checked: false,
            status: AuthenticodeStatus::CheckError,
            windows_status: String::new(),
            message: "Tidak dapat menjalankan pemeriksaan Authenticode Windows.".to_string(),
            signer_subject: String::new(),
            signer_issuer: String::new(),
            thumbprint_sha1: String::new(),
            algorithm: String::new(),
            timestamper: String::new(),
            exe_path: target.display().to_string(),
            exe_sha256,
        };
    };

    let stdout_str = String::from_utf8_lossy(&proc_out.stdout);
    let parsed: serde_json::Value = match serde_json::from_str(stdout_str.trim()) {
        Ok(v) => v,
        Err(err) => {
            return AuthenticodeReport {
                checked: false,
                status: AuthenticodeStatus::CheckError,
                windows_status: String::new(),
                message: format!("Gagal membaca output Authenticode: {err}"),
                signer_subject: String::new(),
                signer_issuer: String::new(),
                thumbprint_sha1: String::new(),
                algorithm: String::new(),
                timestamper: String::new(),
                exe_path: target.display().to_string(),
                exe_sha256,
            };
        }
    };

    let get_str = |k: &str| -> String {
        parsed
            .get(k)
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string()
    };

    let raw_status = get_str("status");
    let signer_subject = get_str("signer_subject");
    let signer_issuer = get_str("signer_issuer");
    let is_self_signed = !signer_subject.is_empty() && signer_subject == signer_issuer;

    let (status, message) = match raw_status.as_str() {
        "Valid" => (
            AuthenticodeStatus::Valid,
            "Tanda tangan Windows Authenticode VALID & terpercaya.".to_string(),
        ),
        "HashMismatch" => (
            AuthenticodeStatus::Tampered,
            "BAHAYA: File .exe telah dimodifikasi setelah ditandatangani (HashMismatch)!"
                .to_string(),
        ),
        "NotSigned" => (
            AuthenticodeStatus::Unsigned,
            "File .exe belum ditandatangani dengan Windows Authenticode.".to_string(),
        ),
        _ if is_self_signed => (
            AuthenticodeStatus::SelfSignedIntact,
            "Integritas biner .exe UTUH & ditandatangani oleh pembuat (Self-Signed).".to_string(),
        ),
        _ if signer_subject.is_empty() => (
            AuthenticodeStatus::Unsigned,
            "File .exe belum ditandatangani dengan Windows Authenticode.".to_string(),
        ),
        _ => {
            let msg = get_str("status_message");
            (
                AuthenticodeStatus::UntrustedChain,
                if msg.is_empty() {
                    format!("Status Authenticode: {raw_status}")
                } else {
                    msg
                },
            )
        }
    };

    AuthenticodeReport {
        checked: true,
        status,
        windows_status: raw_status,
        message,
        signer_subject,
        signer_issuer,
        thumbprint_sha1: get_str("thumbprint"),
        algorithm: get_str("algorithm"),
        timestamper: get_str("timestamper"),
        exe_path: target.display().to_string(),
        exe_sha256,
    }
}

/// Menjalankan verifikasi menyeluruh: Manifest Kriptografi RSA-SHA256 + Windows Authenticode PE.
pub fn verify_application_signature(
    cer_path: &Path,
    manifest_path: &Path,
    root_dir: Option<&Path>,
    exe_path: Option<&Path>,
) -> ApplicationSignatureReport {
    let manifest = verify_author_manifest(cer_path, manifest_path, root_dir.is_some(), root_dir);
    let authenticode = verify_pe_authenticode(exe_path);
    let overall_valid = manifest.valid && authenticode.status != AuthenticodeStatus::Tampered;
    ApplicationSignatureReport {
        overall_valid,
        manifest,
        authenticode,
    }
}

/// Verifikasi gabungan dengan dukungan penuh mode **Single-EXE Mandiri** (tanpa folder `certs/` di sebelah `.exe`).
///
/// Jika `cer_path` & `manifest_path` ada di disk, verifikasi penuh manifest RSA-4096 + hash berkas dijalankan.
/// Jika aplikasi dijalankan sebagai satu berkas `.exe` mandiri, sertifikat publik yang tertanam di biner
/// (`embedded_cer_der`) dicocokkan langsung terhadap tanda tangan Windows PE Authenticode.
pub fn verify_application_signature_with_embedded_cer(
    embedded_cer_der: &[u8],
    cer_path: &Path,
    manifest_path: &Path,
    root_dir: Option<&Path>,
    exe_path: Option<&Path>,
) -> ApplicationSignatureReport {
    if cer_path.is_file() && manifest_path.is_file() {
        return verify_application_signature(cer_path, manifest_path, root_dir, exe_path);
    }

    let authenticode = verify_pe_authenticode(exe_path);
    let Ok(cert_info) = extract_rsa_public_key_from_der(embedded_cer_der) else {
        return verify_application_signature(cer_path, manifest_path, root_dir, exe_path);
    };

    let pe_signed_intact = matches!(
        authenticode.status,
        AuthenticodeStatus::Valid | AuthenticodeStatus::SelfSignedIntact
    );
    let thumbprint_matches = !authenticode.thumbprint_sha1.is_empty()
        && authenticode
            .thumbprint_sha1
            .eq_ignore_ascii_case(&cert_info.thumbprint_sha1);

    let (valid, status, message) = if authenticode.status == AuthenticodeStatus::Tampered {
        (
            false,
            ManifestStatus::InvalidSignature,
            "PERINGATAN: Integritas biner .exe rusak (HashMismatch) setelah ditandatangani!"
                .to_string(),
        )
    } else if pe_signed_intact && thumbprint_matches {
        (
            true,
            ManifestStatus::Valid,
            format!(
                "Terverifikasi Asli (Mode Single-EXE Mandiri): Tanda tangan biner cocok 100% dengan sertifikat RSA-{} QHIRAN Studio.",
                cert_info.key_bits
            ),
        )
    } else if pe_signed_intact && !thumbprint_matches {
        (
            false,
            ManifestStatus::ThumbprintMismatch,
            "PERINGATAN: Sidik jari penandatangan .exe tidak cocok dengan sertifikat resmi QHIRAN Studio!"
                .to_string(),
        )
    } else {
        (
            false,
            ManifestStatus::Missing,
            "Mode Single-EXE: Sertifikat publik QHIRAN tertanam valid, namun biner .exe belum ditandatangani Authenticode."
                .to_string(),
        )
    };

    let manifest = ManifestVerificationResult {
        valid,
        status,
        message,
        creator: DEFAULT_CREATOR.to_string(),
        organization: DEFAULT_ORGANIZATION.to_string(),
        app_name: "Trinity Live Studio (Engineered by QHIRAN)".to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        key_bits: Some(cert_info.key_bits),
        cert_thumbprint_sha256: Some(cert_info.thumbprint_sha256),
        cert_thumbprint_sha1: Some(cert_info.thumbprint_sha1),
        signed_at_utc: None,
        algorithm: Some(format!("RSA-{}-PKCS1-v1_5-SHA256", cert_info.key_bits)),
        signed_files_count: 0,
        tampered_files: Vec::new(),
    };

    let overall_valid = manifest.valid && authenticode.status != AuthenticodeStatus::Tampered;
    ApplicationSignatureReport {
        overall_valid,
        manifest,
        authenticode,
    }
}
