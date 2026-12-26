# 05 — Alur Kerja Pengembangan, Pengujian & CI/CD (Rust)

Dokumen ini menetapkan standar rekayasa harian (*Engineering Workflow*) untuk membangun, menguji, memaketkan, dan merilis **IoT TikTok LIVE Studio — Rust Edition**.

---

## 1. Prasyarat Lingkungan Pengembangan (Windows)

1. **Rust Toolchain (Stable):**
   - `rustup` dengan target `x86_64-pc-windows-msvc` (wajib *Visual Studio Build Tools — Desktop development with C++* untuk MSVC linker & kompilasi `rusqlite` bundled).
   - Komponen wajib: `rustfmt`, `clippy`.
   - Verifikasi lokal:
     ```powershell
     rustc --version
     cargo --version
     rustup component list --installed
     ```
   - *(Catatan lingkungan mesin pengembangan saat ini: pastikan environment variable `RUSTUP_HOME` / `CARGO_HOME` memiliki izin baca/tulis pada direktori `D:\APP\RUST\.rustup` bila menggunakan path kustom).*
2. **Git 2.40+** dan **PowerShell 5.1 / 7+**.
3. **Opsional (untuk uji fisik):** Board ESP32 ter-flash `ArduinoTiktokLive v2.0.0`, kabel USB data (driver CP210x/CH340), dan koneksi jaringan Wi-Fi 2.4 GHz.

---

## 2. Alur Kerja Git & Konvensi Commit

```mermaid
flowchart LR
    MAIN["main (stabil, selalu hijau)"]
    FEAT["feat/fase-X-nama-fitur"]
    PR["Pull Request + CI Check"]
    TAG["Tag SemVer (v3.0.0-alpha.1 / v3.0.0)"]
    REL["GitHub Release + Signed .exe"]

    MAIN --> FEAT
    FEAT --> PR
    PR -->|"fmt + clippy + test + build PASS"| MAIN
    MAIN --> TAG
    TAG --> REL
```

- **Penamaan Branch:**
  - `feat/<modul>` — fitur baru atau migrasi fase (mis. `feat/iot-core-relay-engine`, `feat/tiktok-native-webcast`)
  - `fix/<isu>` — perbaikan bug (mis. `fix/usb-ch340-cut-detection`)
  - `docs/<topik>` — pembaruan dokumentasi & ADR
  - `ci/<topik>` — perubahan pipeline build/release
- **Konvensi Commit (Conventional Commits):**
  - `feat(core): implement GiftStreakTracker with STREAK_TOTAL and INSTANT_UNIT modes`
  - `test(esp32): add mock TCP heartbeat cut-detection tests`
  - `docs(adr): finalize ADR-002 desktop GUI framework selection`
- **Keamanan Git:** Berkas `certs/*.pfx` **WAJIB** selalu tercantum di `.gitignore` dan diverifikasi otomatis lewat test `git check-ignore certs/qhiran_codesign.pfx` (mempertahankan standar keamanan dari proyek v2).

---

## 3. Siklus Kualitas Kode Lokal (*Pre-Commit Gate*)

Sebelum setiap commit atau Pull Request, jalankan rangkaian pengecekan wajib berikut:

```powershell
# 1. Cek format kode (rustfmt)
cargo fmt --all -- --check

# 2. Linting penuh dengan strict warnings (clippy)
cargo clippy --workspace --all-targets -- -D warnings

# 3. Jalankan seluruh unit & integration tests (zero-hardware)
cargo test --workspace

# 4. (Khusus build rilis Windows lokal)
cargo build --release --bin iot-tiktok-live-studio
```

### Aturan Kode Rust Wajib
- **Dilarang `unwrap()` / `expect()`** di kode produksi (`#![deny(clippy::unwrap_used)]` pada `iot-core`, `iot-esp32`, `iot-tiktok`, `iot-security`).
- **Dilarang operasi blocking di dalam Tokio async executor:** Semua panggilan `serialport`, `rusqlite`, atau operasi file besar harus berjalan melalui `tokio::task::spawn_blocking` atau dedicated OS thread.
- **Dilarang menyisipkan `println!` untuk log runtime:** Gunakan `tracing::{debug, info, warn, error}` agar terstruktur dan dapat dialirkan ke UI.
- **Sensitivitas Password:** Payload `CHANGE_WIFI` dan `AUTH_KEY` **tidak boleh** dicatat dalam plain-text ke log terminal maupun file log.

---

## 4. Strategi Pengujian Berlapis (Zero-Hardware CI)

Mempertahankan tradisi kuat 185+ automated test dari proyek Python, pengujian di Rust dibagi menjadi 4 lapisan:

| Lapisan Test | Lokasi | Alat / Teknik | Cakupan Paritas dari Proyek Python |
|---|---|---|---|
| **1. Unit Test Domain (`iot-core`)** | `crates/iot-core/src/**` & `tests/` | `cargo test`, `tempfile` | Validasi 19 pin aman & 15 pin terlarang, validasi 16 relay & 32 trigger rules, `GiftStreakTracker` (2 mode + expiry 45s), `RelayEventRateLimiter` (`IGNORE`/`EXTEND`/`QUEUE` + wire throttle 120ms + dry-run simulator), preset Chaos & Starter, export/import JSON, `AppConfig` merge, `StreamerDatabase` SQLite CRUD, `extract_username`. |
| **2. Mock Transport & Wire Test (`iot-esp32`)** | `crates/iot-esp32/tests/` | Local loopback `TcpListener` / `UdpSocket` + mock `SerialPortEnumerator` | Discovery UDP `ESP32_ANNOUNCE_V1`, handshake `AUTH`/`AUTH_RESULT` compact JSON, heartbeat `PING`/`PONG`, cut detection setelah `MAX_MISSED_HEARTBEATS=2` & fatal reset, `SET/GET/TEST/TRIGGER/STOP_ALL` relays, klasifikasi 14 VID:PID USB + pengurutan ESP32 di atas, parser 16 jenis baris serial ESP32. |
| **3. Protocol & Contract Test (`iot-tiktok`)** | `crates/iot-tiktok/tests/` | `wiremock` (mock HTTP TikTok/EulerStream) + sampel frame biner Protobuf (gzipped & uncompressed) | `is_live()` (status != 4 vs 4), parsing `SIGI_STATE` HTML & fallback API, dekode `WebcastPushFrame` + gzip + `ProtoMessageFetchResult` untuk 6 event (`Chat`, `Like`, `Gift` dengan streak, `Follow`, `Share`), penanganan error 429/403/offline, serta parallel `detect_live_from_db`. |
| **4. Security, Assets & Firmware Integrity (`iot-security`)** | `crates/iot-security/tests/` | File fixture `certs/` & `firmware/ArduinoTiktokLive/` | Verifikasi RSA-4096 PKCS#1 v1.5 + SHA-256, uji penolakan tampering 1-bit & tampering creator, validasi aset `logo.png`/`app-icon.ico`/`splash.gif`, verifikasi static integrity 6 file `.ino` (zero `delay()` di `RelayManager.ino`, kompatibilitas ArduinoJson v7, zero `Adafruit_NeoPixel`), serta proteksi `.gitignore` untuk `.pfx`. |
| **5. Hardware-in-the-Loop (Manual / Pra-Rilis)** | Checklist manual | ESP32 fisik + 1 sesi LIVE TikTok nyata | Verifikasi fisik cabut-colok kabel USB (*USB cut*), matikan daya ESP32 (*TCP cut*), `CHANGE_WIFI` + rollback, *Test Nyala* & *Kombo* fisik, dan 30 menit uji stabilitas LIVE nyata (RAM/CPU profiling). |

---

## 5. Pipeline Build, Packaging & CI/CD GitHub Actions

Alur `.github/workflows/ci_pipeline.yml` versi Rust terdiri dari 3 job otomatis (mengadopsi struktur teruji dari proyek Python):

1. **`check-and-test`** (Matrix `ubuntu-latest` & `windows-latest`, Rust `stable`):
   - `actions/checkout@v4` + `dtolnay/rust-toolchain@stable` (`components: rustfmt, clippy`) + `Swatinem/rust-cache@v2`.
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - Verifikasi keberadaan aset (`assets/logo.png`, `assets/app-icon.ico`, `assets/splash.gif`) dan firmware (`firmware/ArduinoTiktokLive/RelayManager.ino`).
2. **`build-windows`** (`windows-latest`, depends on `check-and-test`):
   - Jika GitHub Secrets `CODESIGN_PFX_BASE64` & `CODESIGN_PFX_PASSWORD` tersedia → tandatangani `certs/author_signature.json` terlebih dahulu.
   - `cargo build --release --workspace` (dengan `lto = "thin"`, `opt-level = 3`, `strip = "symbols"`, `codegen-units = 1`, `#![windows_subsystem = "windows"]`).
   - Tandatangani `target/release/IoT Tiktok Live App Rust.exe` dengan Windows Authenticode SHA-256 + RFC 3161 Timestamp via `scripts/sign_app.ps1`.
   - Validasi ukuran & metadata PE VersionInfo executable, lalu upload sebagai GitHub Actions Artifact.
3. **`release`** (Trigger tag `v*.*.*`):
   - Menerbitkan GitHub Release otomatis beserta lampiran `.exe` (dan jika memakai sidecar ADR-003, melampirkan pula arsip sidecar connector + file checksum `SHA256SUMS.txt` bertanda tangan).

### Skrip Build Lokal Satu Perintah (`scripts/build_desktop.ps1`)
```powershell
.\scripts\build_desktop.ps1                                 # Lint + Test + Release Build
.\scripts\build_desktop.ps1 -SignPassword "PasswordPFXAnda" # + RSA-4096 Manifest & Authenticode .exe
```
