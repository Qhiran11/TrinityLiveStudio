# Changelog

Seluruh perubahan penting pada proyek **Trinity Live Studio — Rust Edition *(Engineered by QHIRAN)*** dicatat di berkas ini mengikuti format [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/) dan [Semantic Versioning](https://semver.org/).

---

## [3.0.0] — 2026-12-26 *(Rilis Produksi Perdana — 100% Pure Rust)*

### Added

#### Fase 0 — Perencanaan Teknis, ADR & Identitas Visual Baru
- Menyusun paket lengkap dokumentasi arsitektur dan migrasi (`docs/00` s/d `docs/09`) serta 5 Architecture Decision Records (`ADR-001` s/d `ADR-005`).
- Memverifikasi ejaan merek klien **Trinity Entertainment Agency** dan menetapkan kebijakan atribusi 4-lapisan untuk kepemilikan kode inti **Muh. Qhiran. N (QHIRAN Studio)**.
- Membuat ulang aset visual beresolusi tinggi: `assets/logo.svg`, `assets/logo.png` (1024×1024 px, 4× supersampled), `assets/app-icon.ico` (multi-size 16–256 px), dan `assets/splash.gif` (640×400 px, 25 FPS, 2-pass palette).
- Menyalin sertifikat publik `certs/qhiran_codesign.cer` (tanpa `.pfx`, dilindungi `.gitignore`) dan 6 berkas aktif firmware referensi `firmware/ArduinoTiktokLive/*.ino`.

#### Fase 1 — Bootstrap Cargo Workspace & `crates/iot-tiktok` (100% Pure Rust)
- Menginisialisasi Cargo Workspace (`Cargo.toml`, `rustfmt.toml`, `clippy.toml`) dengan kebijakan zero-panic & zero-unsafe ketat (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`).
- Membangun crate `crates/iot-tiktok` sebagai konektor TikTok LIVE **100% Pure Rust** di balik trait `TikTokLiveProvider`:
  - `discovery.rs`: `is_live()`, ekstraksi `SIGI_STATE` HTML, fallback `/api-live/user/room/`, `check_alive`, dan pengecekan paralel `check_many_live()`.
  - `signer.rs`: Klien handshake EulerStream (`/webcast/fetch`), propagasi `X-Set-TT-Cookie`, dukungan opsional `X-Api-Key`, dan pemetaan rate-limit HTTP 429 (`Retry-After`).
  - `ws_session.rs`: Koneksi `tokio-tungstenite` (`echo-protocol`), frame awal `im_enter_room`, heartbeat `hb`, dekompresi `gzip`, balasan `ack`, dan propagasi 6 event utama (`Comment`, `Like`, `Gift`, `Follow`, `Share`, `StreamEnded`).
  - `proto_min.rs`: 8 model struct Protobuf v3 (`prost`) terverifikasi terhadap tag wire `TikTokLiveProto v3`.
  - `protocol_config.rs`: Konfigurasi protokol dinamis siap hot-reload sesuai `ADR-003`.
- Menambahkan CLI Proof-of-Concept `examples/tiktok_probe.rs` serta test integrasi zero-internet (`wiremock` + mock WebSocket server).

#### Fase 2 — Core Domain Engine (`crates/iot-core`)
- Membangun crate domain murni `crates/iot-core` (zero UI, zero network) dengan paritas 100% terhadap `utils/` versi Python v2.0.0:
  - `gpio.rs`: Whitelist 19 `SAFE_ESP32_PINS` dan 15 `FORBIDDEN_PIN_REASONS` beserta `validate_gpio_pin()`.
  - `relay.rs`: Skema 2-lapisan (`RelayConfig` maks. 16 channel, `TriggerRule` maks. 32 aturan/kombo), enum case-insensitive JSON (`EventType`, `SpamMode`, `MatchMode`, `TargetMode`, `GiftStreakMode`, `Esp32CommMode`), validasi konflik pin/ID, serta serialisasi compact JSON wire (`SET_RELAYS:`, `TEST_RELAY:`, `TRIGGER_RELAYS:`) tanpa spasi berlebih dan membuang field lokal `note` dari payload wire.
  - `streak.rs`: `GiftStreakTracker` anti double-fire (`STREAK_TOTAL` & `INSTANT_UNIT`, dedup key `(user, gift_id, group_id)`, expiry 45 detik).
  - `rate_limiter.rs`: `RelayEventRateLimiter` mendukung 5 mode pencocokan (`EXACT`, `MIN`, `RANGE`, `MULTIPLE`, `GIFT_NAME`), mode legacy fallback, state machine anti-spam (`IGNORE`, `EXTEND`, `QUEUE`), wire burst throttle 120 ms, dan dry-run `simulate_match()`.
  - `presets.rs`: Template opsional *Interactive Chaos* (11 output + 14 aturan termasuk 2 kombo) dan *Starter* (2 output + 2 aturan), serta Export/Import `ProfileDocument` JSON v2.
  - `config.rs`: `AppConfig` persisten backward-compatible `%APPDATA%\IoTTikTokLive\config.json` dengan field aditif v3 (`esp32_comm_mode` default `USB_DIRECT`, `tiktok_provider`, `euler_api_key`, `last_serial_port`), penyimpanan atomik (`.tmp` + rename), dan cadangan otomatis satu kali `config.json.v2.bak` saat migrasi dari konfigurasi Python v2.
  - `streamer_db.rs`: `StreamerDatabase` (`rusqlite` bundled, thread-safe `Mutex<Connection>`, skema tabel `streamers` identik Python v2) lengkap dengan CRUD dan pencatatan laporan `record_live_check_results()`.
  - `tiktok_utils.rs`: `extract_username()` (mendukung `@handle`, `tiktok.com`, `www.tiktok.com`, `m.tiktok.com`) dan `format_time()` (`HH:MM:SS`).
- Menambahkan suite pengujian paritas lengkap `crates/iot-core/tests/parity_tests.rs` termasuk uji kompatibilitas langsung terhadap file `config.json` dan `streamers.db` peninggalan Python v2.
- Menambahkan log implementasi teknis berjalan `docs/10-IMPLEMENTATION-LOG.md`.

#### Fase 3 — Transport Hardware/Jaringan ESP32 (`crates/iot-esp32`), Firmware FreeRTOS v3.0 & Buku Panduan Klien (`.docx`)
- Membangun crate `crates/iot-esp32` sesuai **ADR-005 (Smart Hybrid FreeRTOS)** dengan kompatibilitas mundur 100% terhadap firmware v2.0.0:
  - `usb_scanner.rs`: Pemindai USB-Serial bergaya Arduino IDE (14 pasangan VID:PID chip ESP32, 10 keyword fallback, pengurutan ESP32 di posisi teratas, dan hot-plug diffing `added`/`removed`).
  - `protocol_parser.rs`: Parser seluruh prefix respons serial v2.0 & ekstensi v3.0 (`COMM_MODE_OK`, `COMM_MODE_ERROR`, `PONG:{...}`), validasi kredensial Wi-Fi WPA/WPA2, serta serialisasi perintah compact JSON.
  - `serial_client.rs`: Klien USB Serial non-blocking (`SerialStream` + `SerialConnector` mockable) dengan dukungan penuh event LIVE real-time melalui USB Direct + **2-layer USB Cut Detection** (kesalahan I/O + pemeriksaan keberadaan port OS tiap 500 ms).
  - `wifi_client.rs` & `heartbeat.rs`: Discovery 2-tahap (OS mDNS + `mdns-sd` → UDP Broadcast 4210 `ESP32_ANNOUNCE_V1`), TCP 4212 (`TCP_NODELAY`, `SO_KEEPALIVE`), handshake `AUTH`/`AUTH_RESULT` compact JSON, seluruh perintah relay, dan watchdog heartbeat `PING`/`PONG` asinkron (`MAX_MISSED_HEARTBEATS = 2`).
  - `transport.rs`: Unified `Esp32TransportManager` (`USB_DIRECT` default terstabil, `WIFI_ONLY`, dan `HYBRID_FAILOVER` otomatis USB ↔ Wi-Fi < 1 ms tanpa memutus sesi LIVE).
- Memutakhirkan firmware `firmware/ArduinoTiktokLive/` ke **v3.0.0 (Smart Hybrid FreeRTOS Dual-Core)** yang tetap 100% ramah Arduino IDE:
  - **Core 1 (`relayEngineTask`):** Engine 16 relay deterministik non-blocking (`xQueue` statis, nol `delay()`, nol churn `String`, hardware watchdog `esp_task_wdt`).
  - **Core 0 (`commProtocolTask`):** Pembaca USB Serial & TCP berbasis buffer statis non-blocking (**nol `readStringUntil`**), state machine reconnect Wi-Fi non-blocking, serta `WiFi.mode(WIFI_OFF)` otomatis saat mode default `USB_DIRECT`.
- Menambahkan pengujian zero-hardware `esp32_transport_tests.rs` (5 integration/failover tests) dan `firmware_v3_integrity_tests.rs` (3 static integrity tests).
- Menerbitkan **Buku Panduan Pengguna Resmi Klien (`.docx`)**: `docs/client/Trinity_Live_Studio_User_Guide.docx` (14 halaman, 9 bab operasional, desain profesional *Obsidian Studio*, 100% bebas istilah kode/framework/kredensial sensitif) beserta generator terkelola `scripts/generate_user_guide.py` untuk pembaruan otomatis pada setiap fase berikutnya.

#### Fase 4 — Keamanan Kriptografi, Verifikasi Aset & Sidecar Updater (`crates/iot-security` & `crates/iot-connector-bin`)
- Membangun crate `crates/iot-security` dengan verifikasi kriptografi penuh:
  - `x509_rsa.rs`: Parser sertifikat X.509 DER (`certs/qhiran_codesign.cer`), ekstraksi kunci publik RSA-4096 + thumbprint SHA-1/SHA-256, kanonikalisasi JSON deterministik (paritas byte-per-byte Python `sort_keys=True, ensure_ascii=True`), serta verifikasi RSA PKCS#1 v1.5 + SHA-256 (RFC 8017).
  - `manifest.rs`: Verifikasi manifest pembuat `author_signature.json` + pengecekan hash SHA-256 berkas inti & deteksi tampering (1-bit signature flip, perubahan creator, modifikasi file, thumbprint mismatch).
  - `authenticode.rs`: Verifikasi tanda tangan Windows PE Authenticode (`.exe`) dan laporan gabungan `verify_application_signature()`.
  - `updater.rs`: Zero-Touch Signed Connector Updater 2-lapis sesuai **ADR-003** (hot-reload `protocol_config.json` + pembaruan sidecar binary bertanda tangan RSA-4096 & SHA-256, smoke test `--self-check`, atomic swap, `rollback()`, dan `reset_to_bundled()`).
- Membangun crate binary `crates/iot-connector-bin` (`trinity-tiktok-connector.exe`) dengan dukungan `--self-check`, `--version`, `--config`, `--check-live`, dan daemon NDJSON over stdin/stdout (`ready`, `ping`, `check_live`, `check_many_live`, `connect`, `disconnect`, `reload_config`, `shutdown`).
- Menambahkan 8 automated tests baru (`security_and_updater_tests.rs`, `visual_assets_integrity_tests.rs`, dan `sidecar_ipc_tests.rs`).
- Memperbarui **Buku Panduan Pengguna Resmi Klien** ke **Edisi 1.1** (`docs/client/Trinity_Live_Studio_User_Guide.docx`, tetap 14 halaman & `CLEAN_ZERO_LEAKS`): menambahkan penjelasan uji kelayakan & pemulihan 2-tingkat pembaruan mandiri serta tabel 3 status pemeriksaan keaslian aplikasi di Bab 8.

#### Fase 5 — Aplikasi Desktop GUI Minimalis `egui`/`eframe` (`crates/iot-app`) & Buku Panduan Klien Edisi 1.2
- Membangun aplikasi desktop grafis **100% Pure Rust** (`crates/iot-app` → `trinity-live-studio.exe`) di atas `eframe`/`egui 0.31` (GPU `glow`) dan dialog berkas asli Windows (`rfd 0.15`):
  - `theme.rs` & `app.rs`: Sistem desain *Obsidian Studio Minimal* (palet gelap kontras tinggi, aksen prismatik cyan `#00F2EA` & magenta `#FF0050`), **Left Navigation Sidebar** 220 px (logo Trinity, 4 menu halaman, indikator koneksi, dan kredit halus `Engineered by QHIRAN · v3.0`), Top Header (status pill ESP32 USB/Wi-Fi + Stop Darurat cepat), serta notifikasi toast non-blocking.
  - `splash.rs`: Pemutar animasi pembuka `assets/splash.gif` non-blocking (tertanam langsung di biner dengan dukungan override eksternal & fallback `assets/logo.png`) serta ikon jendela multi-ukuran.
  - `bridge.rs` & `state.rs`: Koordinator Tokio multi-thread terpisah penuh dari UI thread (`UiCommand` / `UiEvent`), menghubungkan `TikTokLiveProvider` → `GiftStreakTracker` → `RelayEventRateLimiter` → `Esp32TransportManager`, USB Serial Monitor real-time, Heartbeat Wi-Fi, verifikasi RSA-4096/Authenticode, Zero-Touch Updater, serta *graceful shutdown* + penyimpanan konfigurasi atomik saat ditutup.
  - 4 halaman fungsional penuh (`views/home_view.rs`, `views/actuator_view.rs`, `views/device_view.rs`, `views/settings_view.rs`) dan 5 dialog modular (`views/actuator_dialogs.rs` untuk Simulator, Profil/Template & Panduan Rangkaian; `views/board_scanner.rs` auto-scan USB 1,2 detik; `views/signature_dialog.rs` untuk verifikasi Tanda Tangan Digital & salin SHA-256).
- Menambahkan unit test `splash::tests::embedded_splash_and_logo_decode_cleanly_and_fit_preserves_ratio` (total workspace **43/43 tests PASS**, `clippy -D warnings` 0 warning).
- Memperbarui **Buku Panduan Pengguna Resmi Klien** ke **Edisi 1.2** (`docs/client/Trinity_Live_Studio_User_Guide.docx`, tetap 14 halaman tanpa halaman kosong & lolos `SENSITIVE_AUDIT: CLEAN_ZERO_LEAKS`): menyelaraskan seluruh nama tombol, label halaman, dialog, dan alur kerja dengan antarmuka desktop Fase 5.

#### Fase 6 — Integrasi End-to-End, Parity QA 24-Poin & Soak Test (`crates/iot-app/tests/`)
- Menambahkan suite pengujian E2E, Fault Injection, dan Soak/Stress `crates/iot-app/tests/e2e_parity_and_soak_tests.rs` (total workspace **46/46 tests PASS**, 0 warning):
  - **Pipeline E2E Penuh:** Mock TikTok WebSocket (`iot-tiktok`) → `GiftStreakTracker` anti double-fire → `RelayEventRateLimiter` (Preset Chaos 11+14) → `Esp32TransportManager` (`HybridFailover`: USB Direct → simulasi cabut kabel USB mendadak → auto-failover ke Wi-Fi TCP tanpa memutus LIVE).
  - **60-Minute High-Volume Soak Test:** 10.000 event LIVE beruntun memverifikasi memori `GiftStreakTracker` tetap terikat (`active_entries()` bersih total setelah window expiry 45 detik) dan anti-spam rate limiter aktif penuh.
  - **Release Readiness Audit:** Verifikasi migrasi Python v2 `config.json` + `.v2.bak` & `streamers.db`, sertifikat nyata RSA-4096, proteksi `.gitignore` untuk `.pfx`, 6 berkas firmware v3.0, 4 aset branding, serta seluruh skrip rilis & workflow CI/CD.
- Menambahkan method diagnostik `GiftStreakTracker::active_entries()` di `crates/iot-core/src/streak.rs`.
- Menerbitkan laporan QA & panduan uji fisik rig 12V: `docs/11-QA-PARITY-AND-HIL-REPORT.md`.

#### Fase 7 — Packaging Windows, PE Metadata, Pure-Rust Signing & GitHub Actions CI/CD
- Mempromosikan versi workspace menjadi **`3.0.0`** dan menanamkan ikon multi-size `assets/app-icon.ico` + Windows PE `VS_VERSION_INFO` (`QHIRAN Studio`, `Trinity Live Studio (Engineered by QHIRAN)`, Copyright 2026) via `winresource` di `crates/iot-app/build.rs` dan `crates/iot-connector-bin/build.rs`.
- Membangun CLI penandatanganan 100% Pure Rust (nol Python) `trinity-sign-tool` (`crates/iot-security/src/bin/trinity_sign_tool.rs`) untuk payload manifest kanonikal, verifikasi SHA-256 + RSA-4096, serta pembuatan `connector_release.json`.
- Menyusun paket rilis & skrip operasional Windows: `scripts/build_desktop.ps1`, `scripts/sign_app.ps1`, `scripts/create_codesign_cert.ps1`, `config/protocol_config.json`, `LICENSE`, dan `NOTICE`.
- Menyusun 2 pipeline otomatisasi GitHub Actions: `.github/workflows/ci_pipeline.yml` (Quality Gate Linux+Windows, Release Build & GitHub Release) serta `.github/workflows/connector_auto_release.yml` (**Zero-Touch Connector Auto-Bot ADR-003**).
- Memverifikasi kompilasi rilis produksi Windows (`dist/TrinityLiveStudio-v3.0.0-win64.zip` = **8,07 MB**, `Trinity Live Studio.exe` = **11,09 MB**, `trinity-tiktok-connector.exe` = **3,75 MB**, `--self-check` PASS, PE `VS_VERSION_INFO` terverifikasi).
- Menerbitkan **Buku Panduan Pengguna Resmi Klien — Edisi 2.0 (Rilis Final Studio)** (`docs/client/Trinity_Live_Studio_User_Guide.docx`, 14 halaman rapi tanpa halaman kosong, lolos `SENSITIVE_AUDIT: CLEAN_ZERO_LEAKS`, dibundel langsung di dalam arsip rilis Windows).

### Fixed
- Membersihkan korupsi byte UTF-16LE (`\x00`) di akhir `README.md` menjadi UTF-8 murni serta menyempurnakan tampilan halaman depan repositori GitHub `Qhiran11/TrinityLiveStudio`.
- Memperbaiki URL manifest rilis konektor di `crates/iot-app/src/bridge.rs` ke `https://github.com/Qhiran11/TrinityLiveStudio/releases/latest/download/connector_release.json` (+ dukungan env override `TRINITY_UPDATE_URL`).
- Menangani respons HTTP `404 Not Found` (saat belum ada paket rilis konektor di GitHub Releases) dan error koneksi secara ramah di `crates/iot-security/src/updater.rs` serta warna status akurat di `settings_view.rs` (+ test baru `connector_updater_handles_404_no_release_yet_gracefully`).
- Memperbaiki handshake WebSocket Webcast TikTok LIVE di `crates/iot-tiktok` (`SubProtocol error: Server sent no subprotocol`): mengosongkan default `ws_subprotocol` + menambahkan fallback otomatis bila server Webcast tidak meng-echo `Sec-WebSocket-Protocol`, serta menambahkan deduplikasi `msg_id` (ring-buffer 512 ID) agar pesan riwayat awal tidak tampil/terpicu ganda (+ test `ws_connect_falls_back_cleanly_when_server_omits_subprotocol_header`, total **48/48 tests PASS**, terverifikasi langsung pada room TikTok LIVE aktif).
