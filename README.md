<div align="center">
  <img src="assets/logo.png" alt="Trinity Live Studio Logo" width="128" />
  <h1>Trinity Live Studio — Rust Edition</h1>
  <p><strong>Live Interactive Studio untuk Trinity Entertainment Agency</strong><br />
  <em>Engineered by Muh. Qhiran. N (QHIRAN Studio)</em></p>

  <p>
    <img src="https://img.shields.io/badge/Version-v3.0.0-00E5D4?style=flat-square" alt="Version v3.0.0" />
    <img src="https://img.shields.io/badge/Rust-100%25%20Pure%20Rust-DEA584?style=flat-square&logo=rust" alt="100% Pure Rust" />
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-0078D4?style=flat-square&logo=windows" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Tests-48%2F48%20PASS-10B981?style=flat-square" alt="Tests Passing" />
    <img src="https://img.shields.io/badge/ESP32-Smart%20Hybrid%20FreeRTOS%20v3.0-E11D48?style=flat-square" alt="ESP32 FreeRTOS v3.0" />
  </p>
</div>

---

> **Status Proyek:** **Rilis Produksi `v3.0.0` SELESAI (Fase 0–7 · 100% Paritas 24/24)** — **48/48 automated tests PASS**, 0 warning (`clippy -D warnings`) · GUI Release **11,09 MB** · Sidecar **3,75 MB** · Bundel Portabel Windows **8,07 MB** · User Guide Klien **Edisi 2.0** (`CLEAN_ZERO_LEAKS`)  
> **Edisi Klien:** **Trinity Entertainment Agency** — *Live Interactive Studio*  
> **Pembuat & Pemilik Hak Cipta Kode Inti:** **Muh. Qhiran. N (QHIRAN Studio)**  
> **Repositori Resmi:** [github.com/Qhiran11/TrinityLiveStudio](https://github.com/Qhiran11/TrinityLiveStudio)

---

## Ringkasan Eksekutif

**Trinity Live Studio — Rust Edition** adalah aplikasi desktop Windows **100% Pure Rust** (`egui`/`eframe` + `tokio`) untuk menghubungkan interaksi penonton **TikTok LIVE** (*Gift, Like, Follow, Share, Comment*) ke perangkat fisik interaktif berbasis **ESP32** (solenoid valve, lampu sirene, mesin gelembung, pelontar bola, sprayer, hingga 16 channel relay & 32 aturan kombo).

### 4 Pilar Utama Arsitektur v3.0
1. **100% Pure Rust (Nol Runtime Python):** Konektor TikTok LIVE dibangun native di Rust (`reqwest` + `tokio-tungstenite` + `flate2` + `prost`) di balik trait `TikTokLiveProvider`, tanpa PyO3 maupun interpreter Python.
2. **Resolusi Permanen Bug ESP32 Putus-Sambung ([ADR-005](docs/adr/ADR-005-esp32-stability-hybrid-rtos.md)):** Firmware **Smart Hybrid FreeRTOS Dual-Core v3.0** (Core 1 khusus real-time 16 relay; Core 0 khusus komunikasi non-blocking) dengan **Mode Default `USB Wired Direct (Wi-Fi OFF)`** untuk latensi < 2 ms & bebas gangguan sinyal/brownout radio, sambil tetap mendukung penuh **Wi-Fi Wireless** dan **Hybrid Auto-Failover**.
3. **Branding Klien Elegan + Proteksi Hak Cipta Pengembang ([08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md)):** Tampilan depan menampilkan identitas visual **Trinity Entertainment Agency**, sementara hak cipta kode inti **QHIRAN Studio** dijaga profesional lewat 4 lapisan atribusi (footer halus `Engineered by QHIRAN`, dialog About/Lisensi, Windows PE `VS_VERSION_INFO`, serta tanda tangan kriptografi **RSA-4096 + Authenticode**).
4. **UI Desktop Minimalis & Ringan ([09-UI-UX-DESIGN-SYSTEM.md](docs/09-UI-UX-DESIGN-SYSTEM.md)):** Tata letak *Left Navigation Sidebar*, tema *Obsidian Studio Minimal*, single executable **11,09 MB**, RAM ringan, serta pembaruan konektor **Zero-Touch 1-klik** bertanda tangan RSA-4096 ([ADR-003](docs/adr/ADR-003-hot-upgrade-in-rust.md)).

---

## Struktur Cargo Workspace (`v3.0.0`)

| Crate / Komponen | Peran Utama | Status | Automated Tests & Hasil Rilis |
|---|---|---|---|
| `crates/iot-tiktok` | Konektor TikTok LIVE **100% Pure Rust** (Discovery, EulerStream Handshake, WebSocket Protobuf, 6 Event) | **Selesai** | 11/11 PASS (7 unit + 4 mock e2e) |
| `crates/iot-core` | Domain Engine Murni (19 GPIO Aman, 16 Relay / 32 Rules, `GiftStreakTracker`, Rate Limiter, Presets, Config v2/v3, SQLite) | **Selesai** | 16/16 PASS (3 unit + 13 parity tests) |
| `crates/iot-esp32` + `firmware/ArduinoTiktokLive` | Transport Smart Hybrid (`USB_DIRECT` / `WIFI_ONLY` / `HYBRID_FAILOVER`), Board Scanner, Heartbeat + Firmware FreeRTOS Dual-Core v3.0 | **Selesai** | 8/8 PASS (5 transport/failover + 3 firmware v3 integrity) |
| `crates/iot-security` (`trinity-sign-tool`) + `crates/iot-connector-bin` | Verifikasi RSA-4096 + Windows Authenticode, Zero-Touch Signed Updater, CLI Penandatanganan & Sidecar NDJSON | **Selesai** | 9/9 PASS · Sidecar rilis **3,75 MB** (`--self-check` PASS) |
| `crates/iot-app` (`Trinity Live Studio.exe`) | Aplikasi Desktop GUI Minimalis `egui`/`eframe` (4 Halaman + 5 Dialog + Splash Screen GIF) | **Selesai** | 4/4 PASS (splash + E2E failover + 60-min soak + audit) · GUI rilis **11,09 MB** |

---

## Perintah Build, Pengujian & Rilis (Windows)

```powershell
# 1. Quality Gate penuh (format, clippy strict -D warnings, dan 48 automated tests)
cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace

# 2. Build & kemas bundel rilis portabel Windows di dist\ (tanpa tanda tangan PFX)
.\scripts\build_desktop.ps1

# 3. Build, kemas & tandatangani RSA-4096 + Windows Authenticode (memakai PFX lokal rahasia)
.\scripts\build_desktop.ps1 -SignPassword "PasswordPFXAnda"
```

### Mengaktifkan Pembaruan Konektor Otomatis di GitHub Releases (Zero-Touch ADR-003)
1. Di repositori GitHub (`Settings → Secrets and variables → Actions`), tambahkan 2 secret:
   - `CODESIGN_PFX_BASE64`: isi Base64 dari `certs\qhiran_codesign.pfx` rahasia Anda.
   - `CODESIGN_PFX_PASSWORD`: password sertifikat `.pfx` Anda.
2. Jalankan workflow **Zero-Touch Connector Auto-Release Bot** (tab *Actions* → *Run workflow*) atau push tag `v3.0.0` agar GitHub menerbitkan `connector_release.json`, `trinity-tiktok-connector.exe`, dan `protocol_config.json` bertanda tangan RSA-4096.

---

## Peta Dokumentasi Teknis & Panduan Klien

| No | Dokumen | Fokus & Isi Utama |
|---|---|---|
| **Klien** | [Trinity_Live_Studio_User_Guide.docx](docs/client/Trinity_Live_Studio_User_Guide.docx) | **Buku Panduan Pengguna Resmi Klien (`.docx`, Edisi 2.0 — Rilis Final Studio, 14 halaman):** panduan fitur & operasional untuk kru **Trinity Entertainment Agency** (bebas istilah kode/framework, diperbarui via [scripts/generate_user_guide.py](scripts/generate_user_guide.py)). |
| **00** | [00-PROJECT-CHARTER.md](docs/00-PROJECT-CHARTER.md) | Piagam proyek: visi, alasan migrasi ke Rust, cakupan, target kualitas, dan kriteria keberhasilan. |
| **01** | [01-SOURCE-PROJECT-MAPPING.md](docs/01-SOURCE-PROJECT-MAPPING.md) | Pemetaan menyeluruh proyek referensi Python v2.0.0: inventaris file, arsitektur, matriks fitur, dan katalog test. |
| **02** | [02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md](docs/02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md) | Analisis mendalam dependensi Python → Rust (`TikTokLive`, Protobuf, `pyserial`, GUI, SQLite, & kriptografi). |
| **03** | [03-ARCHITECTURE-DESIGN.md](docs/03-ARCHITECTURE-DESIGN.md) | Perancangan arsitektur Rust multi-crate, konkurensi `tokio`, Unified `Esp32Transport`, dan *hot-upgrade*. |
| **04** | [04-PROTOCOL-AND-DATA-COMPATIBILITY.md](docs/04-PROTOCOL-AND-DATA-COMPATIBILITY.md) | Kontrak wire-level ESP32 (mDNS, UDP 4210, TCP 4212, USB Serial, `SET_COMM_MODE` v3.0), `config.json`, `streamers.db`, & RSA-4096. |
| **05** | [05-DEVELOPMENT-WORKFLOW.md](docs/05-DEVELOPMENT-WORKFLOW.md) | Alur kerja pengembangan, standar kualitas Rust, strategi mocking zero-hardware, & pipeline CI/CD GitHub Actions. |
| **06** | [06-CLONE-AND-MIGRATION-ROADMAP.md](docs/06-CLONE-AND-MIGRATION-ROADMAP.md) | Roadmap migrasi Fase 0–7 beserta **Master Checklist Paritas 24/24** (100% selesai). |
| **07** | [07-RISK-REGISTER-AND-MITIGATION.md](docs/07-RISK-REGISTER-AND-MITIGATION.md) | Register risiko teknis (protokol TikTok, rate-limit, EMI solenoid 12V, driver USB, SmartScreen) dan mitigasinya. |
| **08** | [08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md) | Strategi branding **Trinity Entertainment Agency** dan perlindungan hak cipta 4-lapisan **QHIRAN Studio**. |
| **09** | [09-UI-UX-DESIGN-SYSTEM.md](docs/09-UI-UX-DESIGN-SYSTEM.md) | Sistem desain UI minimalis desktop *Obsidian Studio* (`egui`/`eframe`) dan spesifikasi splash screen. |
| **10** | [10-IMPLEMENTATION-LOG.md](docs/10-IMPLEMENTATION-LOG.md) | Log implementasi & verifikasi teknis berjalan (*Living Record*) Fase 0–7. |
| **11** | [11-QA-PARITY-AND-HIL-REPORT.md](docs/11-QA-PARITY-AND-HIL-REPORT.md) | Laporan QA Paritas 24-Poin, hasil Release Profiling (`11,09 MB`), & panduan uji fisik rig 12V (*Hardware-in-the-Loop*). |
| **—** | [CHANGELOG.md](CHANGELOG.md) | Riwayat perubahan proyek terstruktur (*Keep a Changelog*) hingga rilis **`v3.0.0`**. |

### Architecture Decision Records (ADR)

| ADR | Judul Keputusan | Status |
|---|---|---|
| [ADR-001](docs/adr/ADR-001-tiktok-live-rust-strategy.md) | Strategi Pengganti Library Python `TikTokLive` di Rust (**100% Pure Rust**) | Disetujui |
| [ADR-002](docs/adr/ADR-002-desktop-gui-framework.md) | Pemilihan Framework GUI Desktop Rust (**`egui` / `eframe`** Minimalis & Ringan) | Disetujui |
| [ADR-003](docs/adr/ADR-003-hot-upgrade-in-rust.md) | Redesain Hot-Upgrade Konektor di Biner Native Rust (Dynamic Config + Signed Sidecar + Auto-Bot) | Disetujui |
| [ADR-004](docs/adr/ADR-004-firmware-and-storage-compat.md) | Dual-Compatibility Firmware ESP32 (v2.0 Compat + v3.0 FreeRTOS Hybrid) & Penyimpanan Lokal | Disetujui |
| [ADR-005](docs/adr/ADR-005-esp32-stability-hybrid-rtos.md) | Resolusi Bug Putus-Sambung ESP32 — **Smart Hybrid FreeRTOS Dual-Core + USB Wired Direct Primary** | Disetujui |

---

## Aset Identitas Visual (`assets/`)

- [assets/logo.png](assets/logo.png) — Logo prismatik **Trinity** (1024×1024 px)
- [assets/logo.svg](assets/logo.svg) — Master vektor skalabel logo **Trinity**
- [assets/app-icon.ico](assets/app-icon.ico) — Multi-size Windows Icon (`16`–`256 px`) tertanam pada `.exe`
- [assets/splash.gif](assets/splash.gif) — Animasi pembuka **Trinity Entertainment Agency — Live Interactive Studio**

---

## Lisensi & Kepemilikan

Hak cipta kode inti, arsitektur perangkat lunak, dan tanda tangan kriptografi milik **Muh. Qhiran. N (QHIRAN Studio)** sesuai ketentuan [LICENSE](LICENSE) dan [NOTICE](NOTICE). Edisi kustomisasi visual ini ditujukan khusus untuk **Trinity Entertainment Agency** ([08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md)).
