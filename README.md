# Trinity Live Studio — Rust Edition *(Engineered by QHIRAN)*

> **Status Proyek:** **Rilis Produksi `v3.0.0` SELESAI (Fase 0–7 · 100% Paritas 24/24)** — **46/46 automated tests PASS**, 0 warning · GUI Release **11,09 MB** · Sidecar **3,75 MB** · Bundel Portabel Windows **8,07 MB** · User Guide Klien **Edisi 2.0** (`CLEAN_ZERO_LEAKS`)  
> **Edisi Klien:** **Trinity Entertainment Agency** — *Live Interactive Studio*  
> **Pembuat & Pemilik Hak Cipta Kode Inti:** **Muh. Qhiran. N (QHIRAN Studio)**  
> **Proyek Referensi (Sumber Clone):** `D:\Qhiran\Projek\TiktokLive` (*IoT TikTok LIVE Studio v2.0.0 — Python/CustomTkinter + ESP32 Arduino*)  
> **Target Rewrite:** Aplikasi Desktop **100% Pure Rust** (Nol Runtime Python) + Firmware ESP32 **Smart Hybrid FreeRTOS v3.0** (tetap kompatibel mundur dengan v2.0.0)

---

## Ringkasan Eksekutif

Repositori ini merupakan rumah baru untuk perombakan total (*ground-up rewrite*) aplikasi desktop **IoT TikTok LIVE Studio v2** menjadi **Trinity Live Studio — Rust Edition** dengan arsitektur **100% Pure Rust** (`egui`/`eframe` + `tokio`), desain antarmuka desktop **minimalis & elegan**, serta perbaikan fundamental atas masalah koneksi ESP32 putus-sambung.

4 Pilar Utama Perombakan:
1. **100% Pure Rust (BUKAN Python Dibungkus Rust):** Konektor TikTok LIVE dibangun langsung di Rust (`reqwest` + `tokio-tungstenite` + `flate2` + `prost` 8 struct inti + opsi fallback `piratetok-live-rs`) di balik trait `TikTokLiveProvider`, tanpa PyO3 maupun interpreter Python.
2. **Resolusi Permanen Bug ESP32 Putus-Sambung ([ADR-005](docs/adr/ADR-005-esp32-stability-hybrid-rtos.md)):** Arsitektur **Smart Hybrid FreeRTOS Dual-Core** (Core 1 khusus real-time 16 relay; Core 0 khusus komunikasi) dengan **Mode Default `USB Wired Direct (Wi-Fi OFF)`** untuk latensi < 2 ms & bebas EMI/brownout radio, sambil tetap menyediakan mode **Wi-Fi Wireless** dan **Hybrid Auto-Failover** secara penuh.
3. **Branding Klien Elegan + Proteksi Hak Cipta Pengembang ([08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md)):** Splash screen, logo prismatik baru, dan tampilan depan menampilkan **Trinity Entertainment Agency**, sementara hak cipta & kepemilikan kode **QHIRAN Studio** dijaga profesional melalui atribusi halus (`Engineered by QHIRAN`), dialog Lisensi/About, Windows PE `VS_VERSION_INFO`, serta tanda tangan kriptografi **RSA-4096 + Authenticode**.
4. **UI Desktop Minimalis & Cepat ([09-UI-UX-DESIGN-SYSTEM.md](docs/09-UI-UX-DESIGN-SYSTEM.md)):** Meninggalkan *bottom nav bar* gaya mobile menuju **Left Sidebar minimalis**, *Obsidian Studio theme*, single portable `.exe` (~10–16 MB), RAM ringan (~25–45 MB), dan startup < 500 ms.

---

## Peta Dokumentasi Perencanaan Teknis

Seluruh dokumen tahap awal perencanaan disusun berurutan agar dapat menjadi acuan tunggal (*Single Source of Truth*) sebelum penulisan kode dimulai:

| No | Dokumen | Fokus & Isi Utama |
|---|---|---|
| **00** | [00-PROJECT-CHARTER.md](docs/00-PROJECT-CHARTER.md) | Piagam proyek: visi, alasan migrasi ke Rust, cakupan (*in-scope* / *out-of-scope*), target kualitas, dan kriteria keberhasilan. |
| **01** | [01-SOURCE-PROJECT-MAPPING.md](docs/01-SOURCE-PROJECT-MAPPING.md) | **Pemetaan menyeluruh proyek sumber** (`D:\Qhiran\Projek\TiktokLive`): inventaris 100% file, arsitektur aktual, matriks fitur, katalog test, dan audit celah dokumentasi lama. |
| **02** | [02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md](docs/02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md) | **Analisis khusus dependensi Python → Rust**: bedah mendalam `TikTokLive v7.0.1` + `EulerApiSdk` + Protobuf, perbandingan crate Rust, serta pemetaan `pyserial`, `CustomTkinter`, `sqlite3`, `Pillow`, dan `signature_verifier`. |
| **03** | [03-ARCHITECTURE-DESIGN.md](docs/03-ARCHITECTURE-DESIGN.md) | Perancangan arsitektur Rust berbasis **Cargo Workspace multi-crate**, model konkurensi `tokio`, Unified `Esp32Transport` (USB + Wi-Fi + Hybrid), *cut detection* berlapis, dan desain ulang *hot-upgrade*. |
| **04** | [04-PROTOCOL-AND-DATA-COMPATIBILITY.md](docs/04-PROTOCOL-AND-DATA-COMPATIBILITY.md) | Kontrak wire-level ESP32 (mDNS, UDP 4210, TCP 4212, USB Serial 115200/921600 bps, mode `SET_COMM_MODE` v3.0), skema `config.json`, `streamers.db`, profil JSON, serta skema Digital Signature RSA-4096 + Authenticode. |
| **05** | [05-DEVELOPMENT-WORKFLOW.md](docs/05-DEVELOPMENT-WORKFLOW.md) | Alur kerja pengembangan: Git branching, standar kualitas Rust (`clippy`, `rustfmt`, `cargo test`), strategi mocking zero-hardware, pipeline CI/CD GitHub Actions, build `.exe`, & code signing. |
| **06** | [06-CLONE-AND-MIGRATION-ROADMAP.md](docs/06-CLONE-AND-MIGRATION-ROADMAP.md) | **Rencana Clone & Migrasi Bertahap** (Fase 0 s/d Fase 7): WBS, urutan implementasi, *Definition of Done*, serta *Parity Verification Checklist* 1-lawan-1 terhadap versi Python. |
| **07** | [07-RISK-REGISTER-AND-MITIGATION.md](docs/07-RISK-REGISTER-AND-MITIGATION.md) | Register risiko teknis (perubahan protokol TikTok, rate-limit EulerStream, EMI solenoid ESP32, driver USB Windows, SmartScreen/Authenticode) lengkap dengan rencana kontingensi. |
| **08** | [08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md) | **Branding Klien & Perlindungan Hak Cipta:** verifikasi ejaan **Trinity Entertainment Agency**, model atribusi 4-lapisan untuk hak cipta **QHIRAN**, skema lisensi klien, dan spesifikasi aset visual baru. |
| **09** | [09-UI-UX-DESIGN-SYSTEM.md](docs/09-UI-UX-DESIGN-SYSTEM.md) | **Sistem Desain UI Minimalis Desktop (`egui`/`eframe`):** tata letak *Left Navigation Sidebar*, palet *Obsidian Studio*, wireframe 4 halaman, dan spesifikasi splash screen baru. |
| **10** | [10-IMPLEMENTATION-LOG.md](docs/10-IMPLEMENTATION-LOG.md) | **Log Implementasi & Verifikasi Teknis (*Living Record*):** catatan progres lengkap Fase 0–7, hasil `fmt`/`clippy`/`cargo test` (46/46), profil rilis, serta temuan rekayasa. |
| **11** | [11-QA-PARITY-AND-HIL-REPORT.md](docs/11-QA-PARITY-AND-HIL-REPORT.md) | **Laporan QA Paritas 24-Poin, Release Profiling & Panduan Uji Fisik (HIL):** hasil automated E2E/soak tests, ukuran biner rilis (`11,09 MB`), verifikasi PE `VS_VERSION_INFO`, serta checklist 7-skenario uji fisik rig 12V & aktivasi code signing. |
| **—** | [CHANGELOG.md](CHANGELOG.md) | Riwayat perubahan proyek terstruktur (*Keep a Changelog*) hingga rilis **`v3.0.0`**. |
| **Klien** | [Trinity_Live_Studio_User_Guide.docx](docs/client/Trinity_Live_Studio_User_Guide.docx) | **Buku Panduan Pengguna Resmi Klien (`.docx`, Edisi 2.0 — Rilis Final Studio, 14 halaman):** panduan fitur & operasional penuh untuk kru **Trinity Entertainment Agency** (bebas istilah kode/framework, selalu diperbarui via [scripts/generate_user_guide.py](scripts/generate_user_guide.py)). |

### Progres Implementasi Cargo Workspace (`v3.0.0` — 100% Selesai)

| Crate / Komponen | Fase | Status | Automated Tests & Hasil Rilis |
|---|---|---|---|
| `crates/iot-tiktok` | Fase 1 | **Selesai** | 10/10 PASS (7 unit + 3 mock e2e) |
| `crates/iot-core` | Fase 2 | **Selesai** | 16/16 PASS (3 unit + 13 parity tests) |
| `crates/iot-esp32` + Firmware FreeRTOS v3.0 | Fase 3 | **Selesai** | 8/8 PASS (5 transport/failover + 3 firmware v3 integrity) |
| `crates/iot-security` (`trinity-sign-tool`) + `crates/iot-connector-bin` | Fase 4 & 7 | **Selesai** | 8/8 PASS · Sidecar rilis **3,75 MB** (`--self-check` PASS) |
| `crates/iot-app` (`egui`/`eframe` GUI — `Trinity Live Studio.exe`) | Fase 5–7 | **Selesai** | 4/4 PASS (splash + E2E failover + 60-min soak + audit) · GUI rilis **11,09 MB** |

### Perintah Build, Uji & Rilis Produksi Lokal (Windows)

```powershell
# 1. Quality Gate penuh (format, clippy strict, dan 46 automated tests)
cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace

# 2. Build & kemas bundel rilis portabel Windows di dist\ (tanpa PFX)
.\scripts\build_desktop.ps1

# 3. Build, kemas & tandatangani RSA-4096 + Windows Authenticode (memakai PFX lokal rahasia)
.\scripts\build_desktop.ps1 -SignPassword "PasswordPFXAnda"
```

### Architecture Decision Records (ADR)

| ADR | Judul Keputusan | Status |
|---|---|---|
| [ADR-001](docs/adr/ADR-001-tiktok-live-rust-strategy.md) | Strategi Pengganti Library Python `TikTokLive` di Rust (**100% Pure Rust** — Native Webcast + Fallback Adapter) | Disetujui |
| [ADR-002](docs/adr/ADR-002-desktop-gui-framework.md) | Pemilihan Framework GUI Desktop Rust (**`egui` / `eframe`** Minimalis & Ringan) | Disetujui |
| [ADR-003](docs/adr/ADR-003-hot-upgrade-in-rust.md) | Redesain Fitur Hot-Upgrade `TikTokLive` di Biner Native Rust (Dynamic Config + Signed Sidecar Connector) | Disetujui |
| [ADR-004](docs/adr/ADR-004-firmware-and-storage-compat.md) | Dual-Compatibility Firmware ESP32 (v2.0 Compat + v3.0 FreeRTOS Hybrid) & Penyimpanan Lokal | Disetujui |
| [ADR-005](docs/adr/ADR-005-esp32-stability-hybrid-rtos.md) | Resolusi Bug Putus-Sambung ESP32 — **Smart Hybrid FreeRTOS Dual-Core + USB Wired Direct Primary** | Disetujui |

---

## Aset Identitas Visual Baru (`assets/`)

- [assets/logo.png](assets/logo.png) — Logo prismatik baru **Trinity** (1024×1024 px, clean icon mark tanpa teks agar tajam di segala ukuran)
- [assets/logo.svg](assets/logo.svg) — Master vektor skalabel logo **Trinity**
- [assets/app-icon.ico](assets/app-icon.ico) — Multi-size Windows Icon (`16`–`256 px`) untuk executable `.exe` & taskbar
- [assets/splash.gif](assets/splash.gif) — Animasi pembuka baru **Trinity Entertainment Agency — Live Interactive Studio** dengan kredit halus `Engineered by QHIRAN`

---

## Lisensi & Kepemilikan

Hak cipta kode inti, arsitektur perangkat lunak, dan tanda tangan kriptografi tetap milik **Muh. Qhiran. N (QHIRAN Studio)**. Edisi kustomisasi visual ini ditujukan untuk **Trinity Entertainment Agency** sesuai ketentuan pada [08-BRANDING-IP-AND-LICENSING.md](docs/08-BRANDING-IP-AND-LICENSING.md).
#   T r i n i t y L i v e S t u d i o  
 