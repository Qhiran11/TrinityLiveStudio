# 01 — Pemetaan Menyeluruh Proyek Sumber (`D:\Qhiran\Projek\TiktokLive`)

Dokumen ini merupakan hasil audit langsung terhadap **100% source code, firmware, pengujian, aset, dan pipeline build** dari proyek sumber `D:\Qhiran\Projek\TiktokLive` (*IoT TikTok LIVE Studio v2.0.0 — by QHIRAN*). Pemetaan ini menjadi dasar mutlak agar tidak ada satu pun fitur, edge-case, atau kontrak protokol yang terlewat saat di-clone ke Rust.

---

## 1. Profil Umum Proyek Sumber

- **Nama Aplikasi:** `IoT TikTok LIVE Studio v2` (`APP_VERSION = "2.0.0"`, `APP_CREATOR = "QHIRAN"`, `Organization = "QHIRAN Studio"`)
- **Runtime Utama:** Python 3.10 / 3.11 (terpasang di `env\`)
- **GUI Framework:** `customtkinter >= 5.2.2` (terpasang `6.0.0`) + `pillow >= 10.0.0` (terpasang `12.3.0`)
- **Konektor TikTok:** `TikTokLive >= 6.0.0` (terpasang aktual **`TikTokLive 7.0.1`**, `TikTokLiveProto 0.2.2`, `EulerApiSdk 0.1.0`, `betterproto2 0.9.1`, `httpx 0.28.1`, `websockets 16.1.1`, `websockets_proxy 0.1.3`, `pyee 13.0.1`)
- **Hardware I/O:** `pyserial >= 3.5` (USB Serial) + stdlib `socket` (mDNS, UDP, TCP)
- **Database & Config:** stdlib `sqlite3` (`streamers.db`) + JSON (`config.json`)
- **Packaging & Signing:** `PyInstaller >= 6.0.0` (`IoT Tiktok Live App.spec`, `version_info.txt`) + PowerShell Code Signing (`certs/qhiran_codesign.pfx/.cer`, `certs/author_signature.json`)
- **Firmware Hardware:** Arduino ESP32 (`ArduinoTiktokLive/*.ino`, v2.0.0, `ArduinoJson` v6/v7 compatible)

---

## 2. Inventaris Lengkap Berkas Sumber & Fungsinya

### 2.1 Entry Points & Konfigurasi Root

| Berkas Sumber | Ukuran | Baris | Tanggung Jawab Aktual | Target di Rust |
|---|---:|---:|---|---|
| `MainApp.py` | 14,6 KB | 425 | Bootstrap external libs, root window `App`, DPI-adaptive centering, Top Bar (logo + pill ESP32/USB), container 4 tab bertumpuk, `BottomNavBar`, `SplashOverlay`, startup library check (+2,5s) & auto-detect LIVE DB (+3,2s), shutdown terpusat. | `crates/iot-app` (`main.rs`, `app.rs`) |
| `changeWifiApp.py` | 0,8 KB | 34 | Runner mandiri khusus halaman `ChangeWifiApp`. | Opsional CLI flag `--mode=wifi` di binary utama |
| `requirements.txt` / `requirements-dev.txt` | 0,4 KB | 10 | Daftar dependensi runtime & dev Python. | `Cargo.toml` (workspace & per-crate) |
| `IoT Tiktok Live App.spec` | 1,8 KB | 75 | Konfigurasi PyInstaller `--onefile`, `console=False`, embed `image/`, `certs/`, icon, `version_info.txt`. | `Cargo.toml` (`[profile.release]`) + `build.rs` |
| `version_info.txt` | 1,3 KB | 43 | Metadata Windows PE `VSVersionInfo` (`QHIRAN Studio`, `2.0.0.0`). | `build.rs` (`winresource`) |
| `.flake8` & `pytest.ini` | 0,6 KB | — | Standar linting & test runner Python. | `clippy.toml`, `rustfmt.toml`, `cargo test` |
| `LICENSE`, `CHANGELOG.md`, `CONTRIBUTING.md`, `README.md` | 40,9 KB | — | Lisensi MIT, catatan rilis, panduan kontribusi, README. | Dipertahankan & disesuaikan untuk Rust |

### 2.2 Controller Layer (`controllers/`)

| Berkas Sumber | Baris | Komponen & Logika Kritis |
|---|---:|---|
| `controllers/esp32_controller.py` | 762 | Class `ESP32Controller`. Konstanta protokol (`ANNOUNCE_PORT=4210`, `TCP_PORT=4212`, `DEVICE_ID`, `MDNS_HOSTNAME`, `AUTH_KEY`, `ANNOUNCE_TYPE="ESP32_ANNOUNCE_V1"`). Penemuan 2-tahap: (1) `resolve_mdns()` (1s), (2) `wait_for_announcement()` UDP broadcast (5s). Koneksi TCP (`TCP_NODELAY=1`, timeout 2s) + autentikasi JSON `AUTH`/`AUTH_RESULT` (timeout 3s). Pengiriman: `send_command`, `send_json`, `send_event`, `send_trigger_relays` (fire-and-forget `ack:false`), `_tcp_request_json`, `set_relays`, `get_relays`, `test_relay`, `trigger_relays`, `stop_all_relays`. Heartbeat watchdog: `SO_KEEPALIVE`, `ping()` tiap 3s, timeout 2s, `MAX_MISSED_HEARTBEATS=2`, telemetri (`ip`, `ssid`, `rssi`, `firmware`), callback `on_disconnect` / `on_telemetry`. Sinkronisasi via `_connection_lock` & `_send_lock`. |
| `controllers/change_wifi_controller.py` | 605 | Class `ChangeWifiController`. Tabel `KNOWN_USB_CHIPS` (**14 pasangan VID:PID** untuk Espressif S2/S3/C3/C6, CP210x/2105/2108, CH340/9102/341, FT232R/2232/231X, PL2303) + 10 keyword fallback. `scan_boards()` mengurutkan ESP32 di atas. `is_port_present()` cek fisik OS. `connect()` buka serial + tunggu boot reset **1,5 detik** + flush buffer. Pengiriman: `send_command`, `send_raw` (4 mode *Line Ending*), `change_wifi` (validasi SSID 1–32 byte, password 0 atau 8–64 byte), `restart_device`, `request_device_info`, `ping_device`, `scan_wifi_networks`, `set_relays`, `get_relays`, `test_relay`, `trigger_relays`, `stop_all_relays`. Parser `parse_esp32_line()` menangani **10 prefix JSON** + 6 event teks. Reader thread + OS port presence check setiap 0,5s (*USB Cut Detection*). |

### 2.3 Utilities & Core Domain Layer (`utils/`)

| Berkas Sumber | Baris | Komponen & Logika Kritis |
|---|---:|---|
| `utils/relay_manager.py` | **1.418** | **Jantung logika bisnis IoT.** Konstanta batas (`MAX_RELAYS=16`, `MAX_TRIGGER_RULES=32`, durasi `50..300000 ms`, test `50..15000 ms`, cooldown `0..300000 ms`, `MAX_QUEUE_LIMIT=20`, `MAX_TRIGGER_VALUE=1000000`). Daftar `SAFE_ESP32_PINS` (19 pin aman terurut prioritas) & `FORBIDDEN_PIN_REASONS` (pin 0, 1, 3, 6–11, 34–39). Validasi & normalisasi entri relay (anti-duplikat pin/ID) dan aturan pemicu (`EXACT`, `MIN`, `RANGE`, `MULTIPLE`, `GIFT_NAME`; target `SELECTED`/`ALL`). Serialisasi wire ESP32 (`SET_RELAYS:`, `TEST_RELAY:`, `TRIGGER_RELAYS:`). Class **`GiftStreakTracker`** (mode `STREAK_TOTAL` & `INSTANT_UNIT`, expiry 45s, anti double-fire). Class **`RelayEventRateLimiter`** (evaluasi 2-mode: Trigger Rules modern & Legacy Relays fallback, `min_wire_interval_ms=120`, state machine `IGNORE`/`EXTEND`/`QUEUE`, plus `simulate_match()` dry-run). Builder template opsional: `build_interactive_chaos_preset()` (11 output + 14 aturan + 2 kombo) & `build_simple_starter_preset()` (2 output + 2 aturan). `export_profile_dict()` & `import_profile_dict()` (schema v2). |
| `utils/library_updater.py` | 710 | Engine **Hot-Upgrade `TikTokLive`**: `ExternalLibFinder(MetaPathFinder)` di `sys.meta_path[0]`, query PyPI JSON API, pemilihan wheel kompatibel, resolusi dependensi dalam whitelist `CORE_TIKTOK_PACKAGES`, download + verifikasi SHA-256, proteksi *ZipSlip*, staging & atomic swap + backup/rollback otomatis, `hot_reload()` membersihkan `sys.modules`, `rollback_to_bundled()`, `load_tiktok_runtime()`. **Catatan:** Berbasis mekanisme dinamis Python — perlu redesain arsitektural di Rust ([ADR-003](adr/ADR-003-hot-upgrade-in-rust.md)). |
| `utils/signature_verifier.py` | 575 | **Verifikasi Kriptografi 3-Lapisan** murni tanpa dependensi eksternal: parser ASN.1 DER untuk ekstrak RSA `(n, e)` & thumbprint SHA-1/SHA-256 dari `certs/qhiran_codesign.cer`; kanonikalisasi JSON (`sort_keys=True`, compact, ASCII); verifikasi constant-time RSA PKCS#1 v1.5 + SHA-256 (RFC 8017); verifikasi hash SHA-256 file inti (atau 3 aset bundled pada mode frozen); verifikasi Windows PE Authenticode via PowerShell `Get-AuthenticodeSignature`; CLI helper `--prepare-payload`, `--write-manifest`, `--verify-manifest-only`, `--verify`. |
| `utils/streamer_db.py` | 255 | Class `StreamerDatabase` (SQLite di `%APPDATA%\IoTTikTokLive\streamers.db` dengan 3 fallback). Skema tabel `streamers` (`id`, `username` UNIQUE, `label`, `is_default`, `auto_detect`, `last_live_at`, `created_at`). Operasi CRUD + urutan tampilan (`is_default DESC, last_live_at DESC, username ASC`). Fungsi `check_streamers_live()` & `detect_live_from_db()` memindai seluruh akun `auto_detect=1` secara paralel dengan `asyncio.gather`. |
| `utils/config.py` | 101 | Class `AppConfig` (JSON di `%APPDATA%\IoTTikTokLive\config.json` atau `~/.config/iot_tiktok_live/config.json`). 17 key `DEFAULT_CONFIG` dengan *deep merge* untuk nested dict (`forward_events`). |
| `utils/tiktok_utils.py` | 57 | `extract_username()` (mendukung `@user`, `user`, `https://www.tiktok.com/@user/live`, `tiktok.com`, `m.tiktok.com`), `event_user()` (`nickname` -> `unique_id` -> `"Pengguna"`), `format_time()` (`HH:MM:SS`). |
| `utils/resources.py` | 14 | `resource_path()` resolver path untuk mode source vs PyInstaller `_MEIPASS`. |

### 2.4 Presentation / View Layer (`views/`)

| Berkas Sumber | Baris | Fungsi UI & Interaksi |
|---|---:|---|
| `views/relay_manager_view.py` | **1.635** | Tab `⚡ Aktuator`: toolbar atas (indikator jalur aktif Wi-Fi/USB, `Stop Semua`, `Simulasi`, `Profil/Template`, `Baca ESP32`, `Simpan & Kirim ke ESP32`), sub-tab bar (`1. Output & Pin Relay` & `2. Aturan Pemicu & Kombo` + badge mode streak + `? Panduan`), workspace 2-kolom untuk masing-masing sub-tab (daftar kartu scrollable kiri + form edit/tambah kanan), sinkronisasi 2 arah USB/Wi-Fi, test output tunggal & test kombo, feedback bar bawah. |
| `views/live_monitor_view.py` | **1.421** | Tab `⌂ Home`: bar input streamer (`url_entry`, `+ Simpan DB`, `Cek LIVE`, `▶ Mulai`, `■ Berhenti`), 4 kartu KPI (`STATUS TIKTOK LIVE`, `ESP32 WIFI (TCP)`, `TOTAL AKTIVITAS`, `TERKIRIM KE AKTUATOR`), layout 2-kolom (sidebar scrollable: Koneksi ESP32 Wi-Fi + Stop Darurat, Akun Streamer DB + Deteksi LIVE, Filter Event 5 checkbox + hint aktuator; kanan: log berwarna maks. 2.000 baris + Auto-scroll + Bersihkan). Mengelola thread `asyncio` listener `TikTokLiveClient` untuk 6 event (`Connect`, `Comment`, `Like`, `Gift`, `Follow`, `Share`). |
| `views/change_wifi_view.py` | **1.187** | Tab `⇄ Change WiFi`: USB toolbar (dropdown board, `Scan USB Board`, refresh, baudrate 9 pilihan `9600..921600`, `Connect`/`Disconnect`), split 2-kolom (kiri scrollable: 3 mini-stat USB/SSID/IP, form Konfigurasi Wi-Fi + `Scan WiFi` + `Lihat` password + `Kirim WiFi`/`Restart`/`Ping USB`, kotak Informasi Perangkat; kanan full-height: Serial Monitor berwarna maks. 2.000 baris + badge `ONLINE/OFFLINE`, input serial + 4 pilihan *Line Ending* + `Kirim`). Hot-plug watcher 1.200 ms + popup picker hasil `SCAN_WIFI`. |
| `views/settings_view.py` | 712 | Tab `⚙ Pengaturan`: 2 kolom seimbang. Kiri scrollable + tombol pinned bawah (`Simpan Pengaturan`, `Reset Default`) berisi 6 field protokol ESP32 + 3 switch otomasi. Kanan atas: kartu **Hot-Upgrade TikTokLive** (badge sumber, versi aktif, versi PyPI, input versi target opsional, progress bar, tombol `Cek Pembaruan`, `Upgrade Sekarang`, `Reset Bawaan`). Kanan bawah: kartu Ringkasan Sistem & Penyimpanan + tombol `🔐 Tanda Tangan Digital`. |
| `views/relay_dialogs.py` | 519 | 2 dialog pendukung: `EventSimulatorDialog` (simulasi dry-run + chip uji cepat dari aturan aktif + tombol `⚡ Eksekusi ke ESP32`) & `ProfileToolsDialog` (muat template Chaos/Pemula, Export/Import profil JSON, ubah mode Gift Streak, buka panduan rangkaian) + konstanta `WIRING_GUIDE_TEXT`. |
| `views/board_scanner_dialog.py` | 276 | Dialog `BoardScannerDialog`: pemindai USB bergaya Arduino IDE dengan auto-scan 1.200 ms, badge `ESP32`/`USB`, metadata chip/VID:PID/manufaktur, tombol `Pilih` & `Hubungkan`. |
| `views/splash_overlay.py` | 250 | `SplashOverlay`: pemutar animasi `image/splash.gif` non-blocking (min 1,6s, maks 5,5s, auto-fit max 640×420, fade-out) dengan fallback aman ke `image/logo.png` atau glyph `⚡`. |
| `views/signature_dialog.py` | 201 | `DigitalSignatureDialog`: menjalankan verifikasi RSA-4096 + Authenticode di background thread, menampilkan banner status, laporan lengkap di textbox monospace, tombol `Verifikasi Ulang` & `Salin SHA-256`. |
| `views/bottom_nav.py` | 129 | `BottomNavBar`: status indikator kiri, 4 tab tengah (`⌂ Home`, `⚡ Aktuator`, `⇄ Change WiFi`, `⚙ Pengaturan`) dengan bar aksen cyan aktif, label versi kanan. |
| `views/theme.py` | 119 | Token warna tema gelap studio (37 warna, aksen `#00F2EA` cyan & `#FF0050` magenta), `LOG_LEVEL_COLORS` (14 kategori log), helper `create_summary_card()`. |

### 2.5 Firmware ESP32 (`ArduinoTiktokLive/`)

| Berkas Firmware | Baris | Fungsi |
|---|---:|---|
| `ArduinoTiktokLive.ino` | 208 | Entry sketch v2.0.0, macro kompatibilitas ArduinoJson v6/v7, konstanta identitas/port/timeout, buffer maks. `8192` byte, `setup()` (init relay OFF aman -> load WiFi -> connect -> network services) & `loop()` 100% non-blocking. |
| `RelayManager.ino` | 677 | Engine relay dinamis hingga 16 channel, whitelist 19 pin aman, proteksi glitch Active-LOW saat boot (`digitalWrite(OFF)` sebelum `pinMode(OUTPUT)`), persistensi NVS `Preferences` namespace `"relay-config"`, timer non-blocking `millis()` (0 `delay()`), dukungan `IGNORE`/`EXTEND`/`QUEUE`, `TEST_RELAY`, `TRIGGER_RELAYS` (`ids`/`pins`/`ALL`/`force`/`duration_ms`), `STOP_ALL_RELAYS`. |
| `CommandManager.ino` | 457 | Dispatcher perintah TCP (auth timeout 3s, `PING`/`PONG`, `STATUS`, `SET_RELAYS`, `GET_RELAYS`, `STOP_ALL_RELAYS`, `TRIGGER_RELAYS` dengan opsi `ack:false/true`, `TEST_RELAY`, JSON `EVENT` v2, serta teks event v1 `LIVE_TERDETEKSI`, `LIKE`, `GIFT`, `FOLLOW`, `SHARE`, `COMMENT`) dan dispatcher Serial (termasuk `CHANGE_WIFI` dengan log password disensor, `GET_INFO`, `SCAN_WIFI`, `RESTART`, `PING`). |
| `AutentikasiKonektifitas.ino` | 329 | `startNetworkServices()`, `stopNetworkServices()`, `startMDNS()` (`_tiktok-esp32._tcp`), `sendAnnouncement()` (UDP broadcast kalkulasi subnet mask setiap 500 ms), `acceptClient()`, `authenticateClient()`, `sendAuthResult()`. |
| `connectWifi.ino` | 192 | `loadWiFiCredentials()`, `saveWiFiCredentials()` (NVS namespace `"wifi-config"`), `connectWiFi()` (timeout 15s, output `WIFI_CONNECTED:<ip>` / `WIFI_ERROR:...`), `maintainWiFi()` (auto-reconnect tiap 5s menggunakan credential tersimpan). |
| `SerialAndWifiManager.ino` | 167 | `changeWiFi()` dengan validasi & rollback otomatis ke Wi-Fi lama jika gagal, `sendDeviceInfo()` (`DEVICE_INFO:<json>`), `sendWiFiScanResult()` (`WIFI_SCAN:<json_array>`, maks 12 SSID). |
| `TiktokCommand.ino` | 0 | Berkas kosong (legacy placeholder, tidak berisi kode). |

### 2.6 Aset, Sertifikat, Skrip & Pengujian

| Kategori | Daftar Berkas | Catatan Penting untuk Migrasi |
|---|---|---|
| **Aset Visual (`image/`)** | `logo.png` (433 KB), `app-icon.ico` (117 KB), `splash.gif` (665 KB) | Dapat disalin langsung ke repositori Rust (embed via `include_bytes!` / `build.rs` dengan opsi override file eksternal untuk `splash.gif`). |
| **Keamanan (`certs/`)** | `qhiran_codesign.cer` (publik), `author_signature.json` (manifest tertanda tangan), `qhiran_codesign.pfx` (**RAHASIA — gitignored**) | Sertifikat publik & private key yang sama **dapat langsung dipakai ulang** untuk menandatangani biner Rust! |
| **Skrip Build & Sign (`scripts/`)** | `build_desktop.ps1`, `sign_app.ps1`, `create_codesign_cert.ps1` | Diadaptasi untuk alur `cargo clippy` -> `cargo test` -> `cargo build --release` -> sign manifest & `.exe`. |
| **CI/CD (`.github/workflows/`)** | `ci_pipeline.yml` | 3 job: `lint-and-test` (Ubuntu + Windows), `build-windows`, `release` (tag `v*.*.*`). |
| **Test Suite (`tests/`)** | 13 file pytest: `test_change_wifi_controller.py`, `test_digital_signature.py`, `test_esp32_controller.py`, `test_esp32_heartbeat.py`, `test_event_user.py`, `test_extract_username.py`, `test_firmware_integrity.py`, `test_library_updater.py`, `test_relay_manager.py`, `test_splash_and_assets.py`, `test_streamer_db.py`, `test_usb_scanner.py`, `test_utils.py` | Seluruh skenario uji harus direplikasi ke unit test & integration test Rust (`cargo test`). |
| **Folder Non-Produksi (Tidak Di-clone)** | `env/`, `build/`, `dist/`, `__pycache__/`, `.pytest_cache/`, `.tiktok_libs/`, `debugging/tesPython1..3.py`, `Documentation/` (media/draft lama) | Tidak perlu disalin ke repo Rust; referensi desain diambil dari dokumentasi formal. |

---

## 3. Temuan Audit Kritis (Perbedaan antara Dokumentasi Lama vs Kode Aktual)

Selama audit source code, ditemukan **6 fitur penting yang sudah ada di kode aktual v2.0.0 tetapi belum tercermin penuh di `README.md` / `docs/ARCHITECTURE.md` lama**. Semuanya **wajib masuk** ke rencana clone Rust:

1. **Arsitektur Aktuator 2-Lapisan (16 Channel + 32 Trigger Rules & Kombo):** `README.md` lama menyebut "12 komponen", padahal `relay_manager.py` dan `RelayManager.ino` sudah mendukung **`MAX_RELAYS = 16`** ditambah lapisan kedua **`MAX_TRIGGER_RULES = 32`** dengan 5 mode pencocokan (`EXACT`, `MIN`, `RANGE`, `MULTIPLE`, `GIFT_NAME`) dan target `SELECTED` (kombo multi-channel) maupun `ALL`.
2. **Pelacak Gift Streak Anti Double-Fire (`GiftStreakTracker`):** Mendukung 2 mode (`STREAK_TOTAL` dan `INSTANT_UNIT`) dengan dedup berdasarkan `(user, gift_id, group_id)` dan expiry 45 detik agar gift beruntun di TikTok tidak memicu relay berulang kali secara keliru.
3. **Simulator Event & Manajemen Profil JSON (`views/relay_dialogs.py`):** Fitur dry-run pencocokan koin/like, uji cepat berbasis chip, eksekusi kombo langsung ke fisik ESP32, template *Interactive Chaos* (11 output + 14 aturan + 2 kombo) & *Starter*, serta Export/Import profil `.json` (schema v2).
4. **Stop Darurat (`STOP_ALL_RELAYS`) & Kombo Fire-and-Forget (`ack:false`):** Tombol stop darurat tersedia baik di Tab Home maupun Tab Aktuator, sedangkan pengiriman kombo saat LIVE menggunakan JSON `{"type":"TRIGGER_RELAYS",...,"ack":false}` agar tidak menabrak siklus `PING`/`PONG` TCP Heartbeat.
5. **Sistem Digital Signature 3-Lapisan (`utils/signature_verifier.py` & `views/signature_dialog.py`):** Sudah terintegrasi penuh di Tab Pengaturan dan pipeline CI/CD.
6. **Upgrade Internal `TikTokLive` ke v7.0.1:** Lingkungan aktual menggunakan `TikTokLive 7.0.1` + `EulerApiSdk 0.1.0` + `TikTokLiveProto 0.2.2` (v3 webcast schema), bukan lagi v6.x lama.

---

## 4. Peta Interaksi Antarkomponen Proyek Sumber

```mermaid
flowchart TB
    subgraph SHELL["MainApp.py (Application Shell)"]
        TOP["Top Status Bar (Logo + ESP32/USB Pills)"]
        NAV["BottomNavBar (4 Tabs)"]
        SPLASH["SplashOverlay (splash.gif)"]
    end

    subgraph VIEWS["Presentation Layer (views/)"]
        V_HOME["LiveMonitorView"]
        V_RELAY["RelayManagerView + RelayDialogs"]
        V_WIFI["ChangeWifiView + BoardScannerDialog"]
        V_SET["SettingsView + SignatureDialog"]
    end

    subgraph CORE["Domain & Utilities (utils/)"]
        U_CFG["AppConfig (config.json)"]
        U_DB["StreamerDatabase (streamers.db)"]
        U_RL["RelayManager + GiftStreakTracker + RateLimiter"]
        U_TT["TikTokUtils + LibraryUpdater"]
        U_SIG["SignatureVerifier (RSA-4096 + Authenticode)"]
    end

    subgraph CTRL["Transport Controllers (controllers/)"]
        C_ESP["ESP32Controller (mDNS/UDP/TCP + Heartbeat)"]
        C_USB["ChangeWifiController (USB Serial + Cut Watch)"]
    end

    subgraph EXT["External World"]
        TT["TikTok LIVE + EulerStream"]
        ESP["ESP32 ArduinoTiktokLive v2.0.0"]
    end

    SHELL --> VIEWS
    V_HOME --> U_DB
    V_HOME --> U_RL
    V_HOME --> U_TT
    V_HOME --> C_ESP
    V_RELAY --> U_RL
    V_RELAY --> U_CFG
    V_RELAY --> C_ESP
    V_RELAY --> C_USB
    V_WIFI --> C_USB
    V_SET --> U_CFG
    V_SET --> U_TT
    V_SET --> U_SIG
    V_SET --> C_ESP
    U_TT <--> TT
    U_DB <--> TT
    C_ESP <-->|"mDNS / UDP 4210 / TCP 4212"| ESP
    C_USB <-->|"USB Serial 115200 bps"| ESP
```
