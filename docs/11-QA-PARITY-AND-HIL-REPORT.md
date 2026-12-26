# 11 — Laporan QA Paritas 24-Poin, Release Profiling & Panduan Uji Fisik (HIL)

Dokumen ini mencatat hasil resmi verifikasi kualitas **Fase 6 (End-to-End Integration, Parity QA & Soak Test)** dan **Fase 7 (Windows Packaging, Metadata PE & CI/CD)** untuk rilis produksi **`v3.0.0`** dari **Trinity Live Studio — Rust Edition *(Engineered by QHIRAN)***.

---

## 1. Hasil Automated Testing & Quality Gate (`v3.0.0`)

Seluruh 6 crate di dalam Cargo Workspace tunduk pada aturan kompilasi zero-unsafe & zero-panic (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`).

| Gerbang Kualitas | Perintah | Status | Detail Hasil |
|---|---|---|---|
| **Code Formatting** | `cargo fmt --all -- --check` | **PASS** | 100% sesuai `rustfmt.toml` |
| **Static Analysis** | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | **0 warning** di seluruh 6 crate & target test |
| **Automated Test Suite** | `cargo test --workspace` | **PASS (46 / 46)** | 0 gagal, 0 diabaikan |
| **Sidecar Release Smoke Test** | `target\release\trinity-tiktok-connector.exe --self-check` | **PASS** | `{"name":"trinity-tiktok-connector","ok":true,"protocol_schema":1,"version":"3.0.0"}` |
| **PowerShell Script Syntax** | `[System.Management.Automation.Language.Parser]::ParseFile` | **PASS** | `build_desktop.ps1`, `sign_app.ps1`, `create_codesign_cert.ps1` valid |
| **GitHub Actions YAML** | Strict `yaml.safe_load` | **PASS** | `ci_pipeline.yml` (3 jobs) & `connector_auto_release.yml` (1 job) valid |
| **Buku Panduan Klien (`.docx`)** | `generate_user_guide.py` + audit sterilisasi + inspeksi visual | **PASS** | Edisi 2.0, 14 halaman tanpa halaman kosong, `CLEAN_ZERO_LEAKS` |

### Rincian Cakupan 46 Automated Tests (Testing Pyramid)

| Crate / Suite | Jumlah Tes | Lapisan Testing | Cakupan Kunci |
|---|---:|---|---|
| `iot-core` (unit + `parity_tests`) | **16** | Unit + Migration | 19 GPIO aman & 15 pin terlarang, 16 relay & 32 aturan, `GiftStreakTracker` 2 mode, `RelayEventRateLimiter` (`IGNORE`/`EXTEND`/`QUEUE` + throttle 120 ms), Chaos/Starter presets, migrasi Python v2 `config.json` + `.v2.bak` & SQLite `streamers.db` |
| `iot-tiktok` (unit + `mock_protocol_tests`) | **10** | Unit + Contract/Mock | `is_live`, `SIGI_STATE`, fallback `/api-live/user/room/`, HTTP 429 `Retry-After`, WebSocket `im_enter_room` + `gzip` + 6 event Webcast + balasan `ack` |
| `iot-esp32` (`esp32_transport_tests` + `firmware_v3_integrity_tests`) | **8** | Integration + Static | 14 VID:PID scanner + hot-plug diff, USB 2-layer cut detection, UDP 4210 + TCP 4212 Auth + Heartbeat cut detection, failover USB → Wi-Fi, verifikasi statis 6 `.ino` FreeRTOS v3.0 (nol `delay()`, nol `readStringUntil`) |
| `iot-security` (`security_and_updater_tests` + `visual_assets_integrity_tests`) | **6** | Security + Integrity | Parsing sertifikat nyata `certs/qhiran_codesign.cer` RSA-4096, penolakan tampering 1-bit & file, Authenticode PE nyata, updater 2-lapis + rollback + reset, integritas `logo.png`/`logo.svg`/`app-icon.ico`/`splash.gif` |
| `iot-connector-bin` (`sidecar_ipc_tests`) | **2** | Process IPC | Proses nyata `trinity-tiktok-connector.exe` (`--self-check`, `--version`, NDJSON `ready`/`ping`/`reload_config`/`shutdown`) |
| `iot-app` (unit `splash` + `e2e_parity_and_soak_tests`) | **4** | E2E + Fault Injection + Soak | Dekode splash GIF & ikon tertanam; **E2E lengkap** TikTok mock WS → Streak → Chaos Preset → USB Direct → **cabut USB** → **failover otomatis ke Wi-Fi TCP**; **Soak Test 10.000 event / 60 menit** (memori `GiftStreakTracker` terikat & nol kebocoran); audit kesiapan rilis |

---

## 2. Profil Rilis Produksi Windows (`--release`, LTO + Strip)

Hasil kompilasi aktual melalui `.\scripts\build_desktop.ps1` pada profil `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`):

| Artefak Rilis | Lokasi | Ukuran Aktual | Target Piagam (`00-PROJECT-CHARTER`) | Status |
|---|---|---:|---:|---|
| **Aplikasi Desktop Utama** | `dist\TrinityLiveStudio-v3.0.0-win64\Trinity Live Studio.exe` | **11,09 MB** | ≤ 20 MB *(Python v2: ~65–90 MB)* | **MELAMPAUI TARGET** |
| **Sidecar Konektor TikTok** | `dist\TrinityLiveStudio-v3.0.0-win64\trinity-tiktok-connector.exe` | **3,75 MB** | ~3–5 MB (ADR-003) | **TERCAPAI** |
| **Bundel Rilis Lengkap (.zip)** | `dist\TrinityLiveStudio-v3.0.0-win64.zip` | **8,07 MB** | Portabel lengkap + Firmware + Panduan `.docx` | **TERCAPAI** |

### Verifikasi Metadata PE Windows (`VS_VERSION_INFO`)
Terverifikasi langsung melalui `Get-Item "Trinity Live Studio.exe" | Select-Object -ExpandProperty VersionInfo`:
- **`ProductName`:** `Trinity Live Studio (Engineered by QHIRAN)`
- **`CompanyName`:** `QHIRAN Studio`
- **`ProductVersion`:** `3.0.0`
- **`LegalCopyright`:** `Copyright (c) 2026 Muh. Qhiran. N (QHIRAN Studio). All rights reserved.`
- **`Icon`:** Multi-size `assets/app-icon.ico` (`16`–`256 px`) tertanam lewat `winresource` di `build.rs`.

---

## 3. Panduan Uji Fisik Hardware-in-the-Loop (HIL) & Soak Test 30+ Menit

Sebelum operasional panggung pertama di studio **Trinity Entertainment Agency**, jalankan daftar uji fisik berikut pada board ESP32 dan rig relay/solenoid 12V nyata:

| No | Skenario Uji Fisik (HIL) | Langkah Pelaksanaan | Kriteria Lulus (Pass) |
|---:|---|---|---|
| **HIL-1** | **Flash Firmware FreeRTOS v3.0** | Buka `firmware/ArduinoTiktokLive/ArduinoTiktokLive.ino` di Arduino IDE, pilih board ESP32, lalu Upload. | Kompilasi & upload bersih; Serial Monitor menampilkan banner v3.0.0 FreeRTOS Dual-Core. |
| **HIL-2** | **Mode Default `USB_DIRECT` (`WiFi OFF`)** | Colokkan kabel USB data → buka halaman **Perangkat ESP32** → `Scan USB Board` → Hubungkan (115200 bps) → pastikan mode **USB Wired Direct**. | Indikator hijau `USB Wired Direct`, latensi klik `Test Nyala` < 50 ms, suhu board dingin karena radio Wi-Fi nonaktif. |
| **HIL-3** | **Uji Beban Kombo Solenoid 12V** | Pastikan adaptor 12V rig terpisah dari USB PC. Buka **Aktuator & Kombo → Simulasi** → jalankan `200 Koin (Kombo Valve 2+3)` dan `1000+ Koin (Semua)` dengan tombol **Eksekusi Fisik**. | Seluruh solenoid menyala & mati presisi sesuai durasi tanpa ESP32 restart/brownout dan tanpa koneksi USB terputus. |
| **HIL-4** | **Fault Injection: Cabut Kabel USB** | Saat USB terhubung, cabut kabel USB secara mendadak. | Dalam ≤ 1 detik, aplikasi menampilkan notifikasi pemutusan USB (*2-Layer USB Cut Detection*) tanpa crash/freeze UI. |
| **HIL-5** | **Mode `HYBRID_FAILOVER` (USB → Wi-Fi)** | Aktifkan mode **Hybrid Auto-Failover**, sambungkan USB + Wi-Fi 2.4 GHz, lalu cabut kabel USB saat sedang memantau LIVE / menjalankan Simulator. | Perintah pemicu berikutnya langsung berpindah mulus ke jalur Wi-Fi TCP tanpa menghentikan sesi LIVE. |
| **HIL-6** | **Uji Stop Darurat (`STOP SEMUA`)** | Picu perangkat berdurasi panjang (mis. Sprayer 10 detik), lalu tekan tombol merah **STOP SEMUA** di header atas. | Seluruh channel fisik langsung padam seketika (< 100 ms) dan antrean dikosongkan. |
| **HIL-7** | **Soak Test Siaran LIVE Nyata (30+ Menit)** | Hubungkan aplikasi ke 1 room TikTok LIVE ramai selama minimal 30 menit (mode `USB_DIRECT`). Pantau Task Manager Windows. | Nol putus-sambung ESP32, penggunaan RAM stabil (~25–50 MB tanpa naik terus), UI tetap responsif 60 FPS. |

---

## 4. Checklist Aktivasi Code Signing & Zero-Touch Auto-Bot di Produksi

1. **Penandatanganan Lokal (Windows Developer PC):**
   - Letakkan sertifikat privat rahasia Anda di `certs\qhiran_codesign.pfx` (otomatis diabaikan `.gitignore` — **jangan pernah commit!**) atau buat baru dengan `.\scripts\create_codesign_cert.ps1`.
   - Jalankan satu perintah:
     ```powershell
     .\scripts\build_desktop.ps1 -SignPassword "PasswordPFXAnda"
     ```
   - Skrip otomatis menandatangani `certs\author_signature.json` (RSA-4096 + SHA-256), menandatangani Windows Authenticode pada `Trinity Live Studio.exe` & `trinity-tiktok-connector.exe`, serta menghasilkan arsip `.zip` siap kirim ke klien!
2. **Otomasi GitHub Actions CI/CD & Zero-Touch Connector Bot (ADR-003):**
   - Buka *Settings → Secrets and variables → Actions* di repositori GitHub Anda, lalu tambahkan 2 secret:
     - `CODESIGN_PFX_BASE64`: hasil `[Convert]::ToBase64String([IO.File]::ReadAllBytes("certs\qhiran_codesign.pfx"))`
     - `CODESIGN_PFX_PASSWORD`: password `.pfx` Anda
   - Push tag rilis (mis. `git tag v3.0.0; git push origin v3.0.0`) → `.github/workflows/ci_pipeline.yml` otomatis membangun, menandatangani, dan menerbitkan GitHub Release.
   - Setiap minggu (atau kapan pun `config/protocol_config.json` / `crates/iot-tiktok` diperbarui), `.github/workflows/connector_auto_release.yml` otomatis membangun, menjalankan `--self-check`, menandatangani RSA-4096, dan menerbitkan `connector_release.json` sehingga klien dapat memperbarui konektor dalam **1 klik** secara mandiri.
