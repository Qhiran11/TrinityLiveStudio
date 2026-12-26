# 06 — Rencana Clone & Migrasi Bertahap ke Rust (Roadmap)

Dokumen ini memetakan **rencana eksekusi langkah demi langkah** dari kondisi kosong saat ini hingga tercapainya **paritas fitur 100%** dengan `D:\Qhiran\Projek\TiktokLive` (*IoT TikTok LIVE Studio v2.0.0*).

> **Prinsip Urutan Eksekusi (Risk-First Ordering):**  
> Bagian paling berisiko (**konektor TikTok LIVE di Rust**) dan fondasi paling krusial (**Core Domain & Protokol ESP32**) diselesaikan serta dibuktikan terlebih dahulu di Fase 1–3, **sebelum** menginvestasikan waktu besar pada pembangunan 4 tab GUI penuh.

---

## 1. Alur Fase Migrasi (End-to-End Pipeline)

```mermaid
flowchart LR
    F0["Fase 0: Perencanaan & ADR (Selesai)"]
    F1["Fase 1: Workspace + iot-tiktok (Selesai)"]
    F2["Fase 2: Core Domain Engine iot-core (Selesai)"]
    F3["Fase 3: Transport ESP32 + FreeRTOS v3.0 (Selesai)"]
    F4["Fase 4: Keamanan & Sidecar iot-security (Selesai)"]
    F5["Fase 5: Desktop GUI Minimalis egui (Selesai)"]
    F6["Fase 6: Integrasi Penuh, Parity QA & Soak Test (Selesai)"]
    F7["Fase 7: Packaging Windows, Signing & CI/CD v3.0.0 (Selesai)"]

    F0 --> F1 --> F2 --> F3 --> F4 --> F5 --> F6 --> F7
```

---

## 2. Rincian Work Breakdown Structure (WBS) & Definition of Done

### Fase 0 — Analisis Sumber & Penyusunan Dokumen Perencanaan *(STATUS: SELESAI)*
- **Output:** Seluruh dokumen `README.md`, `docs/00`–`09`, `docs/adr/ADR-001`–`005`, `.gitignore`, aset identitas visual baru (`assets/`), sertifikat publik `certs/qhiran_codesign.cer`, serta referensi `firmware/ArduinoTiktokLive/`.
- **Gerbang Keputusan (*Decision Gate 0*):** Seluruh keputusan arsitektur telah disetujui pengguna (`ADR-001` s/d `ADR-005`).

---

### Fase 1 — Bootstrap Cargo Workspace & Proof-of-Concept Konektor TikTok LIVE (`iot-tiktok`) *(STATUS: SELESAI — 10/10 TESTS PASS)*
**Tujuan:** Membuktikan secara empiris bahwa Rust mampu mengecek status LIVE dan menerima 6 event real-time TikTok LIVE dengan stabil — menghilangkan risiko terbesar di proyek sejak awal.

- **Status Verifikasi:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warning), `cargo test -p iot-tiktok` (**10/10 PASS**), serta live smoke test `tiktok_probe.exe tiktok --check-only` (**PASS**). Rincian lengkap tercatat di [10-IMPLEMENTATION-LOG.md](10-IMPLEMENTATION-LOG.md).

- **Tugas Utama:**
  1. Inisialisasi `Cargo.toml` workspace, `rustfmt.toml`, `clippy.toml`, serta menyalin aset `assets/` (`logo.png`, `app-icon.ico`, `splash.gif`), `certs/qhiran_codesign.cer`, dan referensi `firmware/ArduinoTiktokLive/`.
  2. Definisikan trait `TikTokLiveProvider` dan enum `TikTokEvent` di crate `iot-tiktok`.
  3. Implementasikan **Native Webcast Engine** (`discovery.rs` untuk `is_live` + `SIGI_STATE` + `/api-live/user/room/`, `signer.rs` untuk EulerStream API, `ws_session.rs` untuk `tokio-tungstenite` + gzip + `im_enter_room` + heartbeat `hb` + `ack`, dan `proto_min.rs` untuk 8 struct Protobuf).
  4. *(Opsional / Paralel)* Uji integrasi adapter `piratetok-live-rs` sebagai *Secondary Zero-Sign-Server Provider*.
  5. Buat binary CLI mini sementara (`examples/tiktok_probe.rs`) untuk uji nyata terhadap 1–2 room LIVE TikTok aktif.
  6. Tulis automated test berbasis `wiremock` & fixture payload Protobuf.
- **Definition of Done (DoD):**
  - `is_live()` akurat membedakan akun LIVE vs Offline vs Tidak Ditemukan.
  - CLI PoC berhasil menerima dan mencetak real-time `Connect`, `Comment`, `Like` (beserta `count`), `Gift` (beserta `gift_name`, `diamond_count`, `repeat_count`, `streaking`, `group_id`), `Follow`, dan `Share` minimal 15 menit tanpa putus/panic.
  - `cargo test -p iot-tiktok` & `cargo clippy` lulus 100%.

---

### Fase 2 — Core Domain Engine (`iot-core`) *(STATUS: SELESAI — 16/16 TESTS PASS)*
**Tujuan:** Meng-clone 100% logika bisnis inti dari `utils/` Python ke Rust dengan tipe data ketat dan paritas test penuh.

- **Status Verifikasi:** Seluruh 9 submodul (`gpio`, `relay`, `streak`, `rate_limiter`, `presets`, `config`, `streamer_db`, `tiktok_utils`, `error`) lulus `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warning), dan **16/16 automated tests PASS** (termasuk uji migrasi file Python v2 `config.json` + `.v2.bak` dan SQLite `streamers.db`). Rincian lengkap tercatat di [10-IMPLEMENTATION-LOG.md](10-IMPLEMENTATION-LOG.md).

- **Tugas Utama:**
  1. `gpio.rs`: Implementasi 19 `SAFE_ESP32_PINS` & 15 `FORBIDDEN_PIN_REASONS` + `validate_gpio_pin()`.
  2. `relay.rs`: Struct `RelayConfig`, `TriggerRule`, validasi batas (`MAX_RELAYS=16`, `MAX_TRIGGER_RULES=32`, anti-duplikat pin/ID), serta serialisasi perintah wire `SET_RELAYS:`, `TEST_RELAY:`, `TRIGGER_RELAYS:`.
  3. `streak.rs`: `GiftStreakTracker` (`STREAK_TOTAL` & `INSTANT_UNIT`, dedup key `(user, gift_id, group_id)`, expiry 45s).
  4. `rate_limiter.rs`: `RelayEventRateLimiter` lengkap (mode Trigger Rules 5 *match modes*, mode Legacy fallback, state machine `IGNORE`/`EXTEND`/`QUEUE`, wire throttle `120 ms`, dan `simulate_match()` dry-run).
  5. `presets.rs`: `build_interactive_chaos_preset()` (11 output + 14 aturan + 2 kombo), `build_simple_starter_preset()` (2 output + 2 aturan), serta `export_profile_json()` / `import_profile_json()` (schema v2).
  6. `config.rs`: `AppConfig` dengan kompatibilitas 100% file `config.json` v2 & *atomic save*.
  7. `streamer_db.rs`: `StreamerDatabase` (`rusqlite` bundled, kompatibel penuh dengan `streamers.db` v2) + fungsi async paralel `detect_live_from_db()`.
  8. `tiktok_utils.rs`: `extract_username()` (mendukung `@user`, URL `tiktok.com`/`www.tiktok.com`/`m.tiktok.com`) & `format_time()`.
- **Definition of Done (DoD):**
  - Seluruh skenario uji dari `test_relay_manager.py`, `test_streamer_db.py`, `test_utils.py`, `test_extract_username.py`, dan `test_event_user.py` terporting dan lulus 100% di `cargo test -p iot-core`.
  - File `config.json` dan `streamers.db` yang dibuat oleh versi Python dapat dibuka dan dibaca tanpa error oleh `iot-core`.

---

### Fase 3 — Transport Hardware & Jaringan ESP32 (`iot-esp32`) + Firmware FreeRTOS Hybrid v3.0 *(STATUS: SELESAI — 8/8 TESTS PASS + USER GUIDE DOCX)*
**Tujuan:** Meng-clone penuh `controllers/esp32_controller.py` & `controllers/change_wifi_controller.py` dalam arsitektur **Unified `Esp32TransportManager`** (USB Wired Direct Primary + Wi-Fi Wireless + Hybrid Auto-Failover) sekaligus menyediakan upgrade firmware **ESP32 FreeRTOS Dual-Core v3.0** ([ADR-005](adr/ADR-005-esp32-stability-hybrid-rtos.md)) tanpa memutus kompatibilitas dengan v2.0.0.

- **Status Verifikasi:** Seluruh modul `crates/iot-esp32` (`usb_scanner`, `protocol_parser`, `serial_client`, `wifi_client`, `heartbeat`, `transport`) dan upgrade firmware v3.0.0 lulus `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warning), serta **8/8 automated tests PASS** (termasuk uji failover otomatis USB → Wi-Fi & static integrity v3.0). Panduan Pengguna Klien `docs/client/Trinity_Live_Studio_User_Guide.docx` (14 halaman) telah diterbitkan dan terverifikasi `CLEAN_ZERO_LEAKS`. *(Uji fisik 30+ menit pada rig solenoid 12V dijadwalkan pada Fase 6 bersama aplikasi penuh).* Rincian tercatat di [10-IMPLEMENTATION-LOG.md](10-IMPLEMENTATION-LOG.md).

- **Tugas Utama:**
  1. `transport.rs`: Abstraksi `Esp32TransportManager` yang merutekan event LIVE, kombo `TRIGGER_RELAYS`, dan manajemen relay melalui **USB Serial (default terstabil)**, **Wi-Fi TCP**, atau **Hybrid Auto-Failover**.
  2. `wifi_client.rs` & `heartbeat.rs`: Discovery 2-tahap (`mdns-sd` + OS resolver 1s → UDP Broadcast 4210 5s), TCP 4212 (`TCP_NODELAY`, `SO_KEEPALIVE`), handshake `AUTH`/`AUTH_RESULT` compact JSON, semua perintah relay, *Heartbeat Watchdog* (`PING`/`PONG`), serta `Auto-Reconnect`.
  3. `usb_scanner.rs`: Enumerasi `serialport` + klasifikasi 14 pasangan VID:PID + 10 keyword fallback + pengurutan ESP32 di atas + diffing hot-plug (*added/removed*).
  4. `serial_client.rs` & `protocol_parser.rs`: Koneksi serial non-blocking (dukungan penuh event LIVE + `SET_COMM_MODE` v3.0 + parser 10+ prefix JSON & 6 event teks) + *OS Port Presence Watcher* 500 ms (*USB Cut Detection*).
  5. `firmware/ArduinoTiktokLive/`: Refactor non-blocking **FreeRTOS Dual-Core v3.0** (Core 1 = `RelayEngineTask` + `xQueue` statis + WDT; Core 0 = `SerialTask` + on-demand `WifiTcpTask` dengan `WiFi.mode(WIFI_OFF)` pada mode `USB_DIRECT`; nol `readStringUntil` blocking & nol loop reconnect 15s blocking).
  6. Automated tests berbasis loopback TCP/UDP server dan mock `SerialPortEnumerator`.
- **Definition of Done (DoD):**
  - Seluruh skenario dari `test_esp32_controller.py`, `test_esp32_heartbeat.py`, `test_change_wifi_controller.py`, dan `test_usb_scanner.py` + test failover USB↔WiFi lulus 100% di `cargo test -p iot-esp32`.
  - Uji fisik rig solenoid 12V pada mode `USB_DIRECT` (FreeRTOS v3.0) berjalan stabil 30+ menit tanpa satu pun putus-sambung.

---

### Fase 4 — Keamanan Kriptografi, Integritas Aset & Sidecar Updater (`iot-security` & `iot-connector-bin`) *(STATUS: SELESAI — 8/8 TESTS PASS + USER GUIDE v1.1)*
**Tujuan:** Meng-clone `utils/signature_verifier.py`, static integrity test aset visual, dan membangun pengganti modern `utils/library_updater.py` ([ADR-003](adr/ADR-003-hot-upgrade-in-rust.md)).

- **Status Verifikasi:** `crates/iot-security` (`x509_rsa`, `manifest`, `authenticode`, `updater`) dan `crates/iot-connector-bin` (`trinity-tiktok-connector.exe` NDJSON IPC + `--self-check`) lulus `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warning), dan **8/8 tests PASS** (termasuk verifikasi sertifikat nyata `certs/qhiran_codesign.cer` RSA-4096, deteksi tampering 1-bit/file, Authenticode PE nyata, updater + rollback + reset, visual asset integrity, dan IPC sidecar). Buku Panduan Klien diperbarui ke Edisi 1.1 (`CLEAN_ZERO_LEAKS`). Rincian tercatat di [10-IMPLEMENTATION-LOG.md](10-IMPLEMENTATION-LOG.md).

- **Tugas Utama:**
  1. `x509_rsa.rs` & `manifest.rs`: Parser X.509 DER `.cer`, ekstraksi thumbprint SHA-1/SHA-256, kanonikalisasi JSON, verifikasi RSA-4096 PKCS#1 v1.5 + SHA-256 (RFC 8017), dan pengecekan hash SHA-256 file/aset.
  2. `authenticode.rs`: Pemeriksaan Windows PE Authenticode pada `.exe` saat runtime.
  3. `updater.rs`: Implementasi mekanisme pembaruan konektor TikTok versi Rust (Dynamic `protocol_config.json` + Sidecar Connector / Binary Release Updater dengan verifikasi SHA-256 + RSA-4096 + atomic swap & rollback).
  4. Static integrity tests untuk `firmware/ArduinoTiktokLive/*.ino` dan aset `assets/*`.
- **Definition of Done (DoD):**
  - `iot-security` memverifikasi `certs/qhiran_codesign.cer` dengan benar, menolak tampering 1-bit & modifikasi payload.
  - Seluruh skenario dari `test_digital_signature.py`, `test_firmware_integrity.py`, `test_splash_and_assets.py`, dan test updater/rollback lulus 100%.

---

### Fase 5 — Implementasi Desktop GUI Minimalis 4 Halaman & 5 Dialog (`iot-app`) *(STATUS: SELESAI — 43/43 TESTS PASS + USER GUIDE v1.2)*
**Tujuan:** Membangun ulang seluruh pengalaman antarmuka Studio v2 dengan desain desktop minimalis *Obsidian Studio* (`#00F2EA` / `#FF0050`), *Left Navigation Sidebar*, responsif di semua DPI, dan non-blocking.

- **Status Verifikasi:** Seluruh 15 berkas `crates/iot-app` (`theme`, `splash`, `state`, `bridge`, `app`, 4 halaman, 5 dialog modal) lulus `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warning), `cargo test --workspace` (**43/43 PASS**), dan `cargo build -p iot-app` menghasilkan `target/debug/trinity-live-studio.exe`. Buku Panduan Klien diperbarui ke **Edisi 1.2** (14 halaman, `CLEAN_ZERO_LEAKS`). Rincian lengkap tercatat di [10-IMPLEMENTATION-LOG.md](10-IMPLEMENTATION-LOG.md).

- **Urutan Implementasi UI (Selesai Seluruh Sub-Milestone 5A–5E):**
  - **5A — App Shell, Theme & Splash:** Root window (min 900×580, default 1180×720), Top Header (pill status ESP32 USB & Wi-Fi clickable + Stop Darurat), *Left Navigation Sidebar* 220 px (logo Trinity + 4 menu halaman + kredit halus `Engineered by QHIRAN`), tema *Obsidian Studio Minimal*, pemutar animasi `splash.gif` + fallback `logo.png`, serta `bridge.rs` (channel UI ↔ Tokio).
  - **5B — Halaman `Live Monitor` (`home_view.rs`):** Streamer bar (`+ Simpan DB`, `Cek LIVE`, `Mulai`, `Berhenti`), 4 kartu KPI, panel Koneksi ESP32 USB/Wi-Fi/IP Manual + Stop Darurat, daftar Akun Streamer DB + `Scan LIVE` paralel, Filter Event 5 checkbox, dan console log berwarna maks. 2.000 baris + Auto-scroll + Bersihkan.
  - **5C — Halaman `Aktuator & Kombo` (`actuator_view.rs` & `actuator_dialogs.rs`):** Toolbar jalur aktif + `Stop Semua` + `Simulasi` + `Profil/Template` + `Baca ESP32` + `Simpan & Kirim`, sub-tab `Output & Pin Relay (0/16)` & `Aturan Pemicu & Kombo (0/32)`, `EventSimulatorDialog` (chip uji cepat + fire hardware), `ProfileToolsDialog` (Chaos/Starter presets, Export/Import JSON via `rfd`, mode Gift Streak), dan dialog `Panduan Rangkaian`.
  - **5D — Halaman `Perangkat ESP32` (`device_view.rs` & `board_scanner.rs`):** Pemilih 3 mode Smart Hybrid, toolbar USB (dropdown board, `Scan USB Board`, refresh, baudrate, Connect/Disconnect), `BoardScannerDialog` auto-scan 1.200 ms, form Ubah Wi-Fi + `Scan Wi-Fi` picker popup + `Lihat` password + `Restart`/`Ping USB`, panel Informasi Perangkat, dan full-height Serial Monitor berwarna + 4 mode *Line Ending*.
  - **5E — Halaman `Pengaturan` (`settings_view.rs` & `signature_dialog.rs`):** Form parameter protokol ESP32 + 3 switch otomasi + API Key opsional + Simpan/Reset, panel Pembaruan Konektor TikTok LIVE (cek update, progress, upgrade, rollback, reset bawaan), panel Ringkasan Sistem & Tentang/Lisensi, serta `DigitalSignatureDialog` (verifikasi ulang + salin SHA-256).
- **Definition of Done (DoD):**
  - Seluruh 4 halaman dan 5 dialog berfungsi penuh, tidak ada freeze UI saat operasi jaringan/serial, dan *graceful shutdown* menutup seluruh task, soket TCP, serta port COM dengan bersih.

---

### Fase 6 — Integrasi End-to-End, Parity QA 24-Poin & Panduan Uji Fisik Hardware *(STATUS: SELESAI — 46/46 TESTS PASS)*
- Seluruh 24 poin paritas diverifikasi lewat suite automated tests lintas seluruh crate (`crates/iot-app/tests/e2e_parity_and_soak_tests.rs`: E2E TikTok WS → Streak → Chaos Preset → USB Direct → Fault Injection cabut kabel USB → Wi-Fi TCP Failover).
- *Soak Test* 10.000 event selama simulasi 60 menit lulus dengan `GiftStreakTracker::active_entries()` terikat dan nol kebocoran memori.
- Uji migrasi data dari instalasi Python eksisting (`config.json` + `.v2.bak` dan `streamers.db`) lulus 100%.
- Checklist uji fisik *Hardware-in-the-Loop (HIL)* 7-skenario untuk rig ESP32 + solenoid 12V terdokumentasi lengkap di [11-QA-PARITY-AND-HIL-REPORT.md](11-QA-PARITY-AND-HIL-REPORT.md).

---

### Fase 7 — Packaging Windows, Code Signing & CI/CD Release *(STATUS: SELESAI — RILIS `v3.0.0`)*
- `crates/iot-app/build.rs` & `crates/iot-connector-bin/build.rs` (`winresource`) menanamkan `assets/app-icon.ico` dan PE `VS_VERSION_INFO` (`QHIRAN Studio`, `Trinity Live Studio (Engineered by QHIRAN)`, Copyright 2026) — terverifikasi langsung via Windows `VersionInfo`.
- Dibangun CLI penandatanganan 100% Pure Rust `trinity-sign-tool`, skrip `scripts/build_desktop.ps1`, `scripts/sign_app.ps1`, `scripts/create_codesign_cert.ps1`, `LICENSE`, `NOTICE`, `config/protocol_config.json`, serta 2 workflow GitHub Actions (`.github/workflows/ci_pipeline.yml` & `.github/workflows/connector_auto_release.yml`).
- Bundel rilis produksi Windows terkompilasi bersih: `dist/TrinityLiveStudio-v3.0.0-win64.zip` (**8,07 MB**), `Trinity Live Studio.exe` (**11,09 MB**), `trinity-tiktok-connector.exe` (**3,75 MB**, `--self-check` PASS), lengkap dengan Buku Panduan Klien **Edisi 2.0 (Rilis Final Studio)** (`CLEAN_ZERO_LEAKS`).

---

## 3. Master Checklist Verifikasi Paritas Fitur (Python v2 → Rust)

> **Keterangan Status:** `[x]` Selesai penuh (backend + GUI + rilis produksi `v3.0.0` lulus 46/46 automated tests; siap uji fisik HIL di studio sesuai [11-QA-PARITY-AND-HIL-REPORT.md](11-QA-PARITY-AND-HIL-REPORT.md)).

| No | Area | Fitur / Perilaku Wajib Sama | Fase | Status |
|---:|---|---|---|---|
| 1 | Shell | Top Bar / Header minimalis + pill status ESP32 USB/Wi-Fi clickable | 5A | `[x]` |
| 2 | Shell | Left Navigation Sidebar 4 halaman + state persisten antar perpindahan halaman | 5A | `[x]` |
| 3 | Shell | Splash Screen GIF (`splash.gif`) Trinity Entertainment Agency non-blocking + fallback `logo.png` | 5A | `[x]` |
| 4 | Home | Ekstraksi `@username` & URL TikTok (`www`/`m`/`tiktok.com`) | 2 / 5B | `[x]` |
| 5 | Home | Streamer DB SQLite (tambah, pilih, bintang default, hapus) + `Deteksi LIVE` paralel | 1–2 / 5B | `[x]` |
| 6 | Home | Monitor 6 event real-time (`Connect`, `Comment`, `Like`, `Gift`, `Follow`, `Share`) | 1 / 5B | `[x]` |
| 7 | Home | Gift Streak Tracker (`STREAK_TOTAL` & `INSTANT_UNIT`) anti double-fire | 2 / 5B | `[x]` |
| 8 | Home | Koneksi ESP32 Smart Hybrid (USB Direct Primary + Wi-Fi mDNS/UDP 4210/TCP 4212 & IP Manual) | 3 / 5B | `[x]` |
| 9 | Home | Heartbeat `PING`/`PONG` Cut Detection + telemetri RSSI + Auto-Reconnect & Hybrid Failover | 3 / 5B | `[x]` |
| 10 | Home | Stop Darurat (`STOP_ALL_RELAYS`) + Filter 5 event + Log berwarna 2.000 baris | 3 / 5B | `[x]` |
| 11 | Aktuator | CRUD hingga 16 channel output + dropdown 19 GPIO aman + tolak pin terlarang/duplikat | 2 / 5C | `[x]` |
| 12 | Aktuator | CRUD hingga 32 aturan pemicu (`EXACT`/`MIN`/`RANGE`/`MULTIPLE`/`GIFT_NAME`) + kombo `SELECTED`/`ALL` | 2 / 5C | `[x]` |
| 13 | Aktuator | Anti-spam `IGNORE`/`EXTEND`/`QUEUE` + wire burst throttle `120 ms` | 2 / 5C | `[x]` |
| 14 | Aktuator | Sinkronisasi 2 arah (`Simpan & Kirim`, `Baca ESP32`) otomatis via USB / Wi-Fi | 3 / 5C | `[x]` |
| 15 | Aktuator | Test Nyala tunggal, Test Pemicu/Kombo, dan Stop Semua | 3 / 5C | `[x]` |
| 16 | Aktuator | Simulator dry-run + chip cepat + eksekusi fisik, Preset Chaos/Starter, Export/Import JSON, Panduan | 2 / 5C | `[x]` |
| 17 | Perangkat | Scan USB Board (14 VID:PID + ESP32 di atas) + `BoardScannerDialog` live 1.2s | 3 / 5D | `[x]` |
| 18 | Perangkat | Koneksi Serial non-blocking (1.5s boot delay) + USB Cut Detection (I/O + OS presence 0.5s) | 3 / 5D | `[x]` |
| 19 | Perangkat | Ubah Wi-Fi (`CHANGE_WIFI`), `SCAN_WIFI` + picker popup, `GET_INFO`, `PING`, `RESTART` | 3 / 5D | `[x]` |
| 20 | Perangkat | Serial Monitor full-height berwarna + input manual + 4 mode Line Ending | 5D | `[x]` |
| 21 | Pengaturan | Simpan/Reset 6 parameter ESP32 + 3 switch otomasi + hot-apply ke controller | 2 / 5E | `[x]` |
| 22 | Pengaturan | Pembaruan konektor TikTok LIVE (Cek, Progress, Upgrade, Rollback) sesuai ADR-003 | 4 / 5E | `[x]` |
| 23 | Keamanan | Dialog & verifikasi RSA-4096 Manifest + Windows Authenticode PE + Salin SHA-256 | 4 / 5E | `[x]` |
| 24 | Distribusi | Single `.exe` Windows bertanda tangan + PE VersionInfo + CI/CD GitHub Actions | 7 | `[x]` |
