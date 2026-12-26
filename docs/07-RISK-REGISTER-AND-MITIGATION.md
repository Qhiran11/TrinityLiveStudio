# 07 — Risk Register & Rencana Mitigasi Teknis

Dokumen ini mengidentifikasi seluruh risiko teknis utama dalam perombakan **IoT TikTok LIVE Studio** dari Python ke Rust, beserta tingkat keparahan, sinyal peringatan dini, dan rencana kontingensi yang konkret.

---

## 1. Matriks Risiko Utama

| ID | Risiko | Probabilitas | Dampak | Tingkat | Pemilik / Mitigasi Utama |
|---|---|---:|---:|---|---|
| **R-01** | **Perubahan mendadak protokol TikTok Webcast / anti-bot / skema Protobuf** memutus konektor Rust | **Tinggi** | **Kritis** | **KRITIS** | Abstraksi `TikTokLiveProvider` ([ADR-001](adr/ADR-001-tiktok-live-rust-strategy.md)), hanya decode 8 pesan protobuf inti, eksternalisasi `protocol_config.json`, plus mekanisme *sidecar hot-upgrade* ([ADR-003](adr/ADR-003-hot-upgrade-in-rust.md)). |
| **R-02** | **Rate Limit / HTTP 429 pada EulerStream Sign API** (mode anonymous tanpa API key) | **Tinggi** | **Tinggi** | **TINGGI** | (a) Sediakan kolom opsional **EulerStream API Key** di Pengaturan; (b) sediakan provider alternatif *zero-sign-server* (`piratetok-live-rs`) sebagai fallback; (c) lakukan `is_live()` langsung ke endpoint HTTP TikTok tanpa membebani Sign Server. |
| **R-03** | **Hilangnya kemampuan hot-upgrade `.whl` Python** membuat perbaikan protokol lambat sampai ke pengguna | **Sedang** | **Tinggi** | **TINGGI** | Redesain ke **Sidecar Connector Binary (`iot-connector-bin`) + Protocol Config Hot-Reload** dengan verifikasi SHA-256 + RSA-4096 ([ADR-003](adr/ADR-003-hot-upgrade-in-rust.md)). |
| **R-04** | **Ketidakcocokan format JSON ke `ArduinoTiktokLive v2.0.0`** (mis. pretty-print atau spasi ekstra merusak `indexOf()` di `CommandManager.ino` / `AutentikasiKonektifitas.ino`) | **Sedang** | **Tinggi** | **TINGGI** | Wajib gunakan `serde_json::to_string()` compact tanpa spasi; kunci dengan *contract test* yang mencocokkan persis string ekspektasi firmware `.ino` (termasuk `"type":"AUTH"`, `"type":"PING"`, `"ack":false`). |
| **R-05** | **Driver USB Serial Windows (CH340/CP210x) tidak melempar I/O error saat kabel dicabut** | **Sedang** | **Sedang** | **SEDANG** | Pertahankan **deteksi putus 2-lapis** persis versi Python: error I/O reader + *OS Port Presence Watcher* (`serialport::available_ports()` tiap 500 ms). |
| **R-05B** | **EMI & *Brownout* Solenoid Valve 12V menyebabkan ESP32 putus-sambung saat kombo aktif** | **Tinggi** | **Kritis** | **KRITIS** | **Diselesaikan secara arsitektural di [ADR-005](adr/ADR-005-esp32-stability-hybrid-rtos.md):** Firmware FreeRTOS Dual-Core v3.0 + Mode Default `USB_DIRECT` (`WiFi.mode(WIFI_OFF)` menghemat ~200 mA puncak) + rekomendasi decoupling 470µF/100nF & kabel USB pendek ber-ferrite. |
| **R-06** | **Kegagalan resolusi mDNS `.local` pada jaringan Windows tertentu** (firewall / isolasi AP / tanpa Bonjour) | **Sedang** | **Sedang** | **SEDANG** | Pertahankan alur 3 lapis: (1) OS resolver + pure-Rust `mdns-sd` (1s) → (2) UDP Broadcast fallback port `4210` (5s) → (3) input **IP Manual**. |
| **R-07** | **Perbedaan rendering DPI, font emoji/simbol (`⚡`, `⌂`, `⇄`, `⚙`), atau performa UI pada framework GUI Rust** | **Sedang** | **Sedang** | **SEDANG** | Uji awal layout 2-kolom & font icon (sebaiknya embed font SVG/icon atau subset icon font alih-alih mengandalkan glyph emoji OS) di Fase 5A pada DPI 100%, 125%, dan 150%. |
| **R-08** | **Kompilasi lintas crate & setup MSVC/Rustup lokal** (`D:\APP\RUST\.rustup` access/permission atau missing C++ Build Tools) | **Rendah–Sedang** | **Sedang** | **SEDANG** | Verifikasi toolchain MSVC + `RUSTUP_HOME` sejak Fase 1 Step 1; gunakan `rustls` (bebas OpenSSL C) dan `rusqlite` `bundled` (bebas `sqlite3.dll`). |
| **R-09** | **Ketidakcocokan verifikasi RSA-4096 Manifest antara kanonikalisasi JSON Python vs Rust** | **Sedang** | **Sedang** | **SEDANG** | Gunakan kanonikalisasi deterministik identik (`BTreeMap` key sorting, compact JSON, ASCII escape) dan uji *golden vector test* menggunakan `certs/qhiran_codesign.cer` & `certs/author_signature.json` asli dari repo Python. |
| **R-10** | **False Positive Antivirus / Windows SmartScreen pada biner Rust baru** | **Sedang** | **Sedang** | **SEDANG** | Pertahankan **Authenticode SHA-256 + RFC 3161 Timestamp** + metadata PE `VS_VERSION_INFO` lengkap di `build.rs` + publikasi hash SHA-256 rilis di GitHub Releases. |

---

## 2. Rencana Kontingensi Khusus untuk Risiko Kritis (R-01 & R-02)

Karena risiko terbesar proyek berada pada konektor TikTok LIVE, diterapkan **Strategi Pertahanan 3-Lapis (*Defense in Depth*)**:

```mermaid
flowchart TD
    APP["IoT TikTok LIVE Studio (Rust Core & UI)"]
    TRAIT["Trait: TikTokLiveProvider"]
    L1["Lapis 1 (Utama): Native Rust Webcast Engine\n(HTTP Discovery + EulerStream API + WS + 8 Prost Structs)"]
    L2["Lapis 2 (Alternatif): Zero-Sign-Server Adapter\n(piratetok-live-rs / Direct Webcast)"]
    L3["Lapis 3 (Darurat): External Protocol Config / Sidecar Update\n(Update tanpa rebuild GUI, atau Python Bridge opsional)"]

    APP --> TRAIT
    TRAIT --> L1
    TRAIT --> L2
    TRAIT -.-> L3
```

1. **Jika TikTok mengubah header/parameter query/URL:** Perbarui hanya `protocol_config.json` (bisa diunduh otomatis dari rilis config resmi) → pulih dalam hitungan menit tanpa kompilasi ulang.
2. **Jika EulerStream limit 429 atau down:** Pengguna cukup beralih di tab Pengaturan ke provider alternatif (*Zero-Sign-Server*) atau memasukkan EulerStream API key pribadi.
3. **Jika TikTok mengubah format wire Protobuf Webcast secara radikal:** Rilis pembaruan hanya pada `iot-connector-bin` (~4 MB, ditandatangani RSA-4096) → tombol **Upgrade Konektor** di tab Pengaturan mengunduh, memverifikasi, dan melakukan *hot-swap* proses konektor tanpa memaksa pengguna menginstal ulang aplikasi utama.

---

## 3. Gerbang Peringatan Dini (*Go / No-Go Gates*)

- **Gate 1 (Akhir Fase 1 — PoC TikTok LIVE):** Jika `NativeWebcastProvider` dan/atau `PirateTokProvider` tidak mampu menerima 6 event secara stabil selama 15 menit uji LIVE nyata, **STOP** masuk Fase 5 UI — perbaiki dulu engine protokol di Fase 1.
- **Gate 2 (Akhir Fase 3 — Uji Wire ESP32):** Jika payload JSON Rust ditolak oleh `ArduinoTiktokLive v2.0.0` fisik atau gagal *cut detection*, perbaiki protokol di `iot-esp32` sebelum integrasi UI.
- **Gate 3 (Akhir Fase 6 — Parity QA):** Rilis v1 Rust hanya diizinkan naik ke Fase 7 apabila seluruh 24 item pada *Master Checklist Verifikasi Paritas* di [06-CLONE-AND-MIGRATION-ROADMAP.md](06-CLONE-AND-MIGRATION-ROADMAP.md) berstatus lulus.
