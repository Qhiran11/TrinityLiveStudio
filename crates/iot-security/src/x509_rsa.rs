//! Parsing sertifikat X.509 DER, kanonikalisasi JSON deterministik,
//! dan verifikasi kriptografi RSA PKCS#1 v1.5 + SHA-256 (RFC 8017).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use rsa::pkcs1::DecodeRsaPublicKey;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::signature::Verifier;
use rsa::traits::PublicKeyParts;
use rsa::RsaPublicKey;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use x509_parser::prelude::{FromDer, X509Certificate};

use crate::error::SecurityError;

/// Metadata & kunci publik RSA hasil ekstraksi sertifikat X.509 DER (`.cer`).
#[derive(Debug, Clone)]
pub struct CertificatePublicInfo {
    pub public_key: RsaPublicKey,
    pub key_bits: usize,
    pub exponent: u64,
    pub subject: String,
    pub issuer: String,
    pub valid_from: String,
    pub valid_to: String,
    pub thumbprint_sha256: String,
    pub thumbprint_sha1: String,
}

/// Mengekstrak kunci publik RSA, ukuran bit, metadata subject/issuer, dan thumbprint SHA-256/SHA-1
/// langsung dari byte mentah sertifikat X.509 DER (`certs/qhiran_codesign.cer`).
pub fn extract_rsa_public_key_from_der(
    cer_bytes: &[u8],
) -> Result<CertificatePublicInfo, SecurityError> {
    let (_, cert) = X509Certificate::from_der(cer_bytes)
        .map_err(|e| SecurityError::InvalidCertificate(format!("gagal parse DER X.509: {e}")))?;

    let spki_bit_bytes = cert.public_key().subject_public_key.as_ref();
    let public_key = RsaPublicKey::from_pkcs1_der(spki_bit_bytes).map_err(|e| {
        SecurityError::InvalidPublicKey(format!(
            "SubjectPublicKeyInfo bukan RSAPublicKey valid: {e}"
        ))
    })?;

    let key_bits = public_key.n().bits();
    let exponent = public_key
        .e()
        .to_bytes_be()
        .into_iter()
        .fold(0_u64, |acc, b| (acc << 8) | u64::from(b));

    let sha256_hex = hex::encode_upper(Sha256::digest(cer_bytes));
    let thumbprint_sha256 = format_colon_hex(&sha256_hex);
    let thumbprint_sha1 = hex::encode_upper(Sha1::digest(cer_bytes));

    let valid_from = cert
        .validity()
        .not_before
        .to_rfc2822()
        .unwrap_or_else(|_| cert.validity().not_before.to_string());
    let valid_to = cert
        .validity()
        .not_after
        .to_rfc2822()
        .unwrap_or_else(|_| cert.validity().not_after.to_string());

    Ok(CertificatePublicInfo {
        public_key,
        key_bits,
        exponent,
        subject: cert.subject().to_string(),
        issuer: cert.issuer().to_string(),
        valid_from,
        valid_to,
        thumbprint_sha256,
        thumbprint_sha1,
    })
}

fn format_colon_hex(upper_hex: &str) -> String {
    let mut out = String::with_capacity(upper_hex.len() + upper_hex.len() / 2);
    for (idx, chunk) in upper_hex.as_bytes().chunks(2).enumerate() {
        if idx > 0 {
            out.push(':');
        }
        if let Ok(s) = std::str::from_utf8(chunk) {
            out.push_str(s);
        }
    }
    out
}

/// Memverifikasi tanda tangan RSA PKCS#1 v1.5 + SHA-256 (RFC 8017) terhadap `payload_bytes`.
pub fn verify_rsa_pkcs1_v15_sha256(
    public_key: &RsaPublicKey,
    payload_bytes: &[u8],
    signature_bytes: &[u8],
) -> bool {
    let Ok(sig) = Signature::try_from(signature_bytes) else {
        return false;
    };
    let verifying_key = VerifyingKey::<Sha256>::new(public_key.clone());
    verifying_key.verify(payload_bytes, &sig).is_ok()
}

/// Mengonversi [`serde_json::Value`] menjadi JSON kanonikal deterministik yang **identik byte-per-byte**
/// dengan `json.dumps(payload, sort_keys=True, separators=(",", ":"), ensure_ascii=True)` di Python.
pub fn canonicalize_json_payload(value: &serde_json::Value) -> Vec<u8> {
    let mut out = String::new();
    write_canonical_value(value, &mut out);
    out.into_bytes()
}

fn write_canonical_value(value: &serde_json::Value, out: &mut String) {
    match value {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_json::Value::Number(n) => out.push_str(&n.to_string()),
        serde_json::Value::String(s) => write_ascii_escaped_json_string(s, out),
        serde_json::Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out);
            }
            out.push(']');
        }
        serde_json::Value::Object(map) => {
            let sorted: BTreeMap<&String, &serde_json::Value> = map.iter().collect();
            out.push('{');
            for (i, (k, v)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_ascii_escaped_json_string(k, out);
                out.push(':');
                write_canonical_value(v, out);
            }
            out.push('}');
        }
    }
}

fn write_ascii_escaped_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c if c.is_ascii() => out.push(c),
            c => {
                let mut utf16 = [0_u16; 2];
                for unit in c.encode_utf16(&mut utf16) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

/// Menghitung hash SHA-256 heksadesimal huruf besar dari irisan byte.
pub fn sha256_bytes(data: &[u8]) -> String {
    hex::encode_upper(Sha256::digest(data))
}

/// Menghitung hash SHA-256 heksadesimal huruf besar sebuah berkas secara streaming (64 KB chunk).
pub fn sha256_file(path: &Path) -> Result<String, SecurityError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode_upper(hasher.finalize()))
}
