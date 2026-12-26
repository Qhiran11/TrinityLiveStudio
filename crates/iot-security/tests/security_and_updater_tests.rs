//! Pengujian kriptografi X.509 RSA-4096, deteksi tampering manifest/file, Authenticode PE,
//! proteksi `.gitignore` untuk `.pfx`, serta Zero-Touch Signed Connector Updater (ADR-003).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use base64::Engine;
use iot_security::{
    build_manifest_payload, canonicalize_json_payload, extract_rsa_public_key_from_der,
    sha256_bytes, sha256_file, verify_author_manifest, verify_pe_authenticode,
    verify_rsa_pkcs1_v15_sha256, AuthenticodeStatus, AuthorManifestEnvelope,
    ConnectorReleaseManifest, ConnectorStoragePaths, ConnectorUpdater, ManifestStatus,
    SecurityError,
};
use rsa::pkcs1::EncodeRsaPublicKey;
use rsa::pkcs1v15::SigningKey;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use tempfile::tempdir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

// =========================================================================
// Helper DER X.509 minimal untuk membentuk sertifikat uji dari kunci RSA ephemeral
// =========================================================================

fn der_tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = value.len();
    if len < 0x80 {
        out.push(len as u8);
    } else if len <= 0xFF {
        out.push(0x81);
        out.push(len as u8);
    } else {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push((len & 0xFF) as u8);
    }
    out.extend_from_slice(value);
    out
}

fn der_seq(children: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for c in children {
        body.extend_from_slice(c);
    }
    der_tlv(0x30, &body)
}

fn build_ephemeral_x509_der(
    pub_key: &rsa::RsaPublicKey,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // OID 1.2.840.113549.1.1.11 (sha256WithRSAEncryption) + NULL
    let sig_alg = der_seq(&[
        der_tlv(
            0x06,
            &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B],
        ),
        der_tlv(0x05, &[]),
    ]);
    // OID 1.2.840.113549.1.1.1 (rsaEncryption) + NULL
    let rsa_alg = der_seq(&[
        der_tlv(
            0x06,
            &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01],
        ),
        der_tlv(0x05, &[]),
    ]);

    // Name: CN=QHIRAN-TEST
    let cn_oid = der_tlv(0x06, &[0x55, 0x04, 0x03]);
    let cn_val = der_tlv(0x0C, b"QHIRAN-TEST");
    let rdn = der_tlv(0x31, &der_seq(&[cn_oid, cn_val]));
    let name = der_seq(&[rdn]);

    // Validity: UTCTime 2026-01-01 to 2035-01-01
    let validity = der_seq(&[
        der_tlv(0x17, b"260101000000Z"),
        der_tlv(0x17, b"350101000000Z"),
    ]);

    // SubjectPublicKeyInfo
    let pkcs1_pub = pub_key.to_pkcs1_der()?;
    let mut bit_string_body = vec![0x00];
    bit_string_body.extend_from_slice(pkcs1_pub.as_bytes());
    let spki = der_seq(&[rsa_alg, der_tlv(0x03, &bit_string_body)]);

    // TBSCertificate (v3)
    let version = der_tlv(0xA0, &der_tlv(0x02, &[0x02]));
    let serial = der_tlv(0x02, &[0x01]);
    let tbs = der_seq(&[
        version,
        serial,
        sig_alg.clone(),
        name.clone(),
        validity,
        name,
        spki,
    ]);

    let dummy_cert_sig = der_tlv(0x03, &[0x00, 0x01, 0x02, 0x03]);
    Ok(der_seq(&[tbs, sig_alg, dummy_cert_sig]))
}

fn sign_bytes_b64(priv_key: &RsaPrivateKey, data: &[u8]) -> String {
    let signing_key = SigningKey::<Sha256>::new(priv_key.clone());
    let sig = signing_key.sign(data);
    base64::engine::general_purpose::STANDARD.encode(sig.to_bytes())
}

// =========================================================================
// 1. Verifikasi Sertifikat Publik Nyata QHIRAN (RSA-4096) & Proteksi .pfx
// =========================================================================

#[test]
fn real_qhiran_public_certificate_parses_with_exact_thumbprints_and_no_pfx_present(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = workspace_root();
    let cer_path = root.join("certs").join("qhiran_codesign.cer");
    assert!(
        cer_path.is_file(),
        "certs/qhiran_codesign.cer wajib tersedia"
    );

    // Pastikan .gitignore melindungi private key .pfx dan tidak ada .pfx yang terlacak di Git
    // (serta pada lingkungan CI dilarang ada file .pfx di disk).
    let gitignore = fs::read_to_string(root.join(".gitignore"))?;
    assert!(gitignore.contains("certs/*.pfx"));

    if std::env::var_os("CI").is_some() {
        for entry in fs::read_dir(root.join("certs"))? {
            let path = entry?.path();
            assert_ne!(
                path.extension().and_then(|e| e.to_str()),
                Some("pfx"),
                "Private key .pfx DILARANG ada di repositori CI!"
            );
        }
    }
    if root.join(".git").exists() {
        let out = Command::new("git")
            .args(["ls-files", "certs/*.pfx"])
            .current_dir(&root)
            .output()?;
        let tracked = String::from_utf8_lossy(&out.stdout);
        assert!(
            tracked.trim().is_empty(),
            "Private key .pfx DILARANG pernah di-commit ke Git: {tracked}"
        );
    }

    let cer_bytes = fs::read(&cer_path)?;
    let info = extract_rsa_public_key_from_der(&cer_bytes)?;
    assert_eq!(info.key_bits, 4096);
    assert_eq!(info.exponent, 65_537);
    assert!(
        info.subject.contains("QHIRAN"),
        "Subject sertifikat wajib mencantumkan QHIRAN: {}",
        info.subject
    );

    // Validasi deterministik thumbprint SHA-1 & SHA-256 langsung terhadap byte DER sertifikat aktif
    // (sehingga rotasi/pembuatan ulang sertifikat resmi QHIRAN tidak mematahkan CI).
    let expected_sha1 = hex::encode_upper(Sha1::digest(&cer_bytes));
    let expected_sha256 = Sha256::digest(&cer_bytes)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":");
    assert_eq!(info.thumbprint_sha1, expected_sha1);
    assert_eq!(info.thumbprint_sha256, expected_sha256);

    Ok(())
}

// =========================================================================
// 2. Canonical JSON + Manifest RSA Verification + Tampering Detection
// =========================================================================

#[test]
fn canonical_json_and_manifest_signature_detect_all_tampering_vectors(
) -> Result<(), Box<dyn std::error::Error>> {
    // Uji kanonikalisasi: sort_keys + compact + ensure_ascii (identik Python)
    let sample = serde_json::json!({
        "z": 1,
        "a": "Halo — Trinity",
        "m": [true, null, {"b": 2, "a": 1}]
    });
    let canonical = String::from_utf8(canonicalize_json_payload(&sample))?;
    assert_eq!(
        canonical,
        r#"{"a":"Halo \u2014 Trinity","m":[true,null,{"a":1,"b":2}],"z":1}"#
    );

    // Bangun keypair + sertifikat uji + file terpantau
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, 2048)?;
    let pub_key = priv_key.to_public_key();
    let cer_der = build_ephemeral_x509_der(&pub_key)?;
    let cert_info = extract_rsa_public_key_from_der(&cer_der)?;

    let dir = tempdir()?;
    let cer_path = dir.path().join("test.cer");
    fs::write(&cer_path, &cer_der)?;

    let app_root = dir.path().join("app");
    fs::create_dir_all(&app_root)?;
    let core_file = app_root.join("logo.bin");
    fs::write(&core_file, b"trinity-studio-authentic-asset")?;

    let mut hashes = BTreeMap::new();
    hashes.insert("logo.bin".to_string(), sha256_file(&core_file)?);

    let payload = build_manifest_payload("Trinity Live Studio", "3.0.0", &cert_info, hashes);
    let canonical_bytes = canonicalize_json_payload(&payload);
    let sig_b64 = sign_bytes_b64(&priv_key, &canonical_bytes);

    let envelope = AuthorManifestEnvelope {
        signature_algorithm: "RSA-2048-PKCS1-v1_5-SHA256".to_string(),
        payload: payload.clone(),
        signature_b64: sig_b64.clone(),
    };
    let manifest_path = dir.path().join("author_signature.json");
    fs::write(&manifest_path, serde_json::to_string_pretty(&envelope)?)?;

    // 2A. Manifest valid -> status Valid
    let ok_res = verify_author_manifest(&cer_path, &manifest_path, true, Some(&app_root));
    assert!(ok_res.valid);
    assert_eq!(ok_res.status, ManifestStatus::Valid);
    assert_eq!(ok_res.signed_files_count, 1);
    assert!(ok_res.tampered_files.is_empty());

    // 2B. Balik 1 bit pada tanda tangan -> ditolak
    let mut flipped_sig = base64::engine::general_purpose::STANDARD.decode(&sig_b64)?;
    if let Some(last) = flipped_sig.last_mut() {
        *last ^= 0x01;
    }
    assert!(!verify_rsa_pkcs1_v15_sha256(
        &pub_key,
        &canonical_bytes,
        &flipped_sig
    ));

    // 2C. Ubah nama creator di payload -> InvalidSignature
    let mut tampered_env = envelope.clone();
    tampered_env.payload["creator"] = serde_json::json!("PENIPU");
    let tampered_path = dir.path().join("tampered_creator.json");
    fs::write(&tampered_path, serde_json::to_string(&tampered_env)?)?;
    let bad_creator = verify_author_manifest(&cer_path, &tampered_path, false, None);
    assert!(!bad_creator.valid);
    assert_eq!(bad_creator.status, ManifestStatus::InvalidSignature);

    // 2D. Modifikasi berkas di disk -> FilesTampered
    fs::write(&core_file, b"modified-by-attacker")?;
    let tampered_file_res =
        verify_author_manifest(&cer_path, &manifest_path, true, Some(&app_root));
    assert!(!tampered_file_res.valid);
    assert_eq!(tampered_file_res.status, ManifestStatus::FilesTampered);
    assert!(tampered_file_res
        .tampered_files
        .contains(&"logo.bin".to_string()));

    // 2E. Berkas hilang -> Missing
    let missing_res = verify_author_manifest(
        &dir.path().join("missing.cer"),
        &dir.path().join("missing.json"),
        false,
        None,
    );
    assert!(!missing_res.valid);
    assert_eq!(missing_res.status, ManifestStatus::Missing);

    // 2F. Authenticode PE check untuk file tidak ada & biner PE nyata (current test exe)
    let not_found_pe = verify_pe_authenticode(Some(&dir.path().join("missing.exe")));
    assert_eq!(not_found_pe.status, AuthenticodeStatus::NotFound);

    let real_pe = std::env::current_exe()?;
    let probe_pe = dir.path().join("unsigned_probe.exe");
    fs::copy(&real_pe, &probe_pe)?;
    let unsigned_pe = verify_pe_authenticode(Some(&probe_pe));
    assert_eq!(unsigned_pe.exe_sha256, sha256_file(&probe_pe)?);
    #[cfg(target_os = "windows")]
    assert_eq!(
        unsigned_pe.status,
        AuthenticodeStatus::Unsigned,
        "Expected Unsigned PE status, got: {unsigned_pe:?}"
    );

    Ok(())
}

// =========================================================================
// 3. Zero-Touch Signed Connector Updater (ADR-003): Check, Verify, Swap, Rollback & Reset
// =========================================================================

#[tokio::test]
async fn connector_updater_verifies_rsa_sha256_installs_rolls_back_and_resets(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, 2048)?;
    let pub_key = priv_key.to_public_key();
    let cer_der = build_ephemeral_x509_der(&pub_key)?;

    let server = MockServer::start().await;

    let new_cfg_bytes = br#"{"http_timeout_secs":25,"default_ping_interval_secs":12}"#;
    let new_cfg_sha = sha256_bytes(new_cfg_bytes);
    let new_cfg_sig = sign_bytes_b64(&priv_key, new_cfg_bytes);

    let fake_bin_v2 = b"SIGNED-CONNECTOR-BINARY-V3.1.0";
    let fake_bin_sha = sha256_bytes(fake_bin_v2);
    let fake_bin_sig = sign_bytes_b64(&priv_key, fake_bin_v2);

    let release_manifest = ConnectorReleaseManifest {
        schema_version: 1,
        version: "3.1.0".to_string(),
        release_notes: "Pembaruan dukungan protokol TikTok LIVE terbaru.".to_string(),
        published_at_utc: "2026-12-25 14:00:00 UTC".to_string(),
        connector_url: Some(format!("{}/downloads/connector.exe", server.uri())),
        connector_sha256: Some(fake_bin_sha.clone()),
        connector_sig_b64: Some(fake_bin_sig.clone()),
        protocol_config_url: Some(format!("{}/downloads/protocol_config.json", server.uri())),
        protocol_config_sha256: Some(new_cfg_sha),
        protocol_config_sig_b64: Some(new_cfg_sig),
    };

    Mock::given(method("GET"))
        .and(path("/release.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&release_manifest))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/downloads/protocol_config.json"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(new_cfg_bytes.to_vec()))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/downloads/connector.exe"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(fake_bin_v2.to_vec()))
        .mount(&server)
        .await;

    let dir = tempdir()?;
    let paths = ConnectorStoragePaths::from_base_dir(dir.path().to_path_buf());
    // Pasang biner v3.0.0 awal untuk menguji backup + rollback
    if let Some(p) = paths.active_binary_path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(&paths.active_binary_path, b"OLD-CONNECTOR-V3.0.0")?;

    let updater = ConnectorUpdater::new(
        paths.clone(),
        &cer_der,
        format!("{}/release.json", server.uri()),
    )?;

    // 3A. Cek pembaruan SemVer
    let check_older = updater.check_for_update("3.0.0-alpha.1").await?;
    assert!(check_older.update_available);
    assert_eq!(check_older.latest_version, "3.1.0");

    let check_same = updater.check_for_update("3.1.0").await?;
    assert!(!check_same.update_available);

    // 3B. Tolak payload dengan tanda tangan RSA palsu (supply-chain attack guard!)
    let mut forged_manifest = check_older.manifest.clone();
    forged_manifest.connector_sig_b64 =
        Some(base64::engine::general_purpose::STANDARD.encode(vec![0xAB; 256]));
    let forged_err = updater.download_and_install(&forged_manifest, false).await;
    assert!(matches!(
        forged_err,
        Err(SecurityError::InvalidSignature(_))
    ));
    // Pastikan biner aktif lama tidak tersentuh!
    assert_eq!(
        fs::read(&paths.active_binary_path)?,
        b"OLD-CONNECTOR-V3.0.0"
    );

    // 3C. Tolak payload dengan SHA-256 tidak cocok
    let mut bad_hash_manifest = check_older.manifest.clone();
    bad_hash_manifest.connector_sha256 = Some("00".repeat(32));
    let hash_err = updater
        .download_and_install(&bad_hash_manifest, false)
        .await;
    assert!(matches!(hash_err, Err(SecurityError::HashMismatch(_))));

    // 3D. Pasang rilis sah -> config + biner aktif terpasang & backup tersimpan
    let report = updater
        .download_and_install(&check_older.manifest, false)
        .await?;
    assert_eq!(report.installed_version, "3.1.0");
    assert!(report.updated_binary);
    assert!(report.updated_protocol_config);
    assert_eq!(fs::read(&paths.active_binary_path)?, fake_bin_v2);
    assert_eq!(
        fs::read(&paths.backup_binary_path)?,
        b"OLD-CONNECTOR-V3.0.0"
    );

    let eff_cfg = updater.load_effective_protocol_config();
    assert_eq!(eff_cfg.http_timeout_secs, 25);
    assert_eq!(eff_cfg.default_ping_interval_secs, 12);

    let state = updater
        .installed_state()
        .ok_or("expected installed connector state")?;
    assert_eq!(state.version, "3.1.0");
    assert_eq!(state.binary_sha256.as_deref(), Some(fake_bin_sha.as_str()));

    // 3E. Rollback ke versi cadangan
    assert!(updater.rollback()?);
    assert_eq!(
        fs::read(&paths.active_binary_path)?,
        b"OLD-CONNECTOR-V3.0.0"
    );

    // 3F. Reset ke bawaan aplikasi -> seluruh override dibersihkan
    updater.reset_to_bundled()?;
    assert!(!paths.active_binary_path.exists());
    assert!(!paths.protocol_config_path.exists());
    assert!(updater.installed_state().is_none());

    Ok(())
}

#[tokio::test]
async fn connector_updater_handles_404_no_release_yet_gracefully(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, 2048)?;
    let cer_der = build_ephemeral_x509_der(&priv_key.to_public_key())?;

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/missing_release.json"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let tmp = tempdir()?;
    let paths = ConnectorStoragePaths::from_base_dir(tmp.path().to_path_buf());
    let updater = ConnectorUpdater::new(
        paths,
        &cer_der,
        format!("{}/missing_release.json", server.uri()),
    )?;

    let check = updater.check_for_update("3.0.0").await?;
    assert!(!check.update_available);
    assert_eq!(check.current_version, "3.0.0");
    assert_eq!(check.latest_version, "3.0.0");
    assert!(
        check.release_notes.contains("Belum ada paket pembaruan"),
        "Pesan 404 harus ramah pengguna: {}",
        check.release_notes
    );

    Ok(())
}
