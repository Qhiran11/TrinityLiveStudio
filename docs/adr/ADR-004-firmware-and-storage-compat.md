# ADR-004: Evolusi Firmware ESP32 (v2.0 Compat + v3.0 FreeRTOS Hybrid) & Penyimpanan Lokal

- **Status:** Disetujui (Diperbarui Selaras dengan ADR-005)
- **Tanggal:** 2026-12-25
- **Konteks Terkait:** [04-PROTOCOL-AND-DATA-COMPATIBILITY.md](../04-PROTOCOL-AND-DATA-COMPATIBILITY.md), [ADR-005](ADR-005-esp32-stability-hybrid-rtos.md)

---

## 1. Konteks

Proyek sumber `D:\Qhiran\Projek\TiktokLive` terdiri dari aplikasi desktop Python dan firmware ESP32 `ArduinoTiktokLive v2.0.0` (~1.950 baris C++ Arduino). Pengguna lama juga memiliki data di `%APPDATA%\IoTTikTokLive\config.json` & `streamers.db`. Di lapangan, firmware v2.0.0 mengalami kendala **putus-sambung jaringan Wi-Fi** saat mengontrol banyak solenoid valve/relay bersamaan (dianalisis tuntas di [ADR-005](ADR-005-esp32-stability-hybrid-rtos.md)).

---

## 2. Keputusan

### 2.1 Strategi Dual-Compatibility Firmware ESP32 (Arduino C++ FreeRTOS — Bukan Embedded Rust)
- **Tetap Berbasis Arduino IDE (C++ ESP32 Core):** Firmware **tidak** diubah ke Embedded Rust agar tetap 100% ramah upload bagi pengguna/teknisi studio lewat Arduino IDE standar.
- **Upgrade Terarah ke `ArduinoTiktokLive v3.0.0` (FreeRTOS Dual-Core Smart Hybrid):**
  - Memisahkan Core 1 (*Deterministic Relay Engine + Static Queue + Watchdog*) dan Core 0 (*USB Serial Task + On-Demand Wi-Fi TCP Task*).
  - Menambahkan dukungan **event TikTok LIVE penuh via USB Serial** dan perintah mode komunikasi `SET_COMM_MODE` (`USB_DIRECT` dengan `WiFi.mode(WIFI_OFF)`, `WIFI_ONLY`, dan `HYBRID_FAILOVER`).
- **100% Kompatibel Mundur dengan `ArduinoTiktokLive v2.0.0`:** Aplikasi Desktop Rust tetap dapat langsung bekerja dengan board ESP32 yang masih menjalankan firmware v2.0.0 lama (via Wi-Fi TCP & setup USB) tanpa memaksa flash ulang seketika.

### 2.2 Kompatibilitas Penuh Direktori & Skema Data `%APPDATA%\IoTTikTokLive\`
- **Keputusan:** Aplikasi Rust membaca dan menulis lokasi default yang sama (`%APPDATA%\IoTTikTokLive\config.json` dan `streamers.db`) menggunakan skema JSON dan SQLite yang **100% backward-compatible**, disertai *backup* otomatis satu kali (`config.json.v2.bak`) sebelum penyimpanan pertama dari versi Rust apabila terdapat field baru (seperti `esp32_comm_mode` dan `tiktok_provider`).
- **Alasan:** Memungkinkan perpindahan mulus dari versi Python ke versi Rust tanpa perlu menginput ulang 16 konfigurasi pin relay, 32 aturan kombo, maupun daftar akun streamer.
