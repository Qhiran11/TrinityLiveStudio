# ADR-005: Resolusi Bug Putus-Sambung ESP32 — Evaluasi 4 Opsi & Arsitektur Smart Hybrid FreeRTOS

- **Status:** Disetujui (Rekomendasi Optimal Berbasis Analisis Kode & Hardware)
- **Tanggal:** 2026-12-25
- **Konteks Terkait:** `ArduinoTiktokLive/*.ino`, `controllers/esp32_controller.py`, `Skema_Perbaikan_Relay_12V_ESP32_Valve.jpg`, [ADR-004](ADR-004-firmware-and-storage-compat.md)

---

## 1. Root Cause Analysis (RCA): Mengapa ESP32 Sebelumnya Sering Putus-Sambung?

Berdasarkan audit langsung terhadap firmware `ArduinoTiktokLive v2.0.0`, `controllers/esp32_controller.py`, serta skema rangkaian aktual (`Skema_Perbaikan_Relay_12V_ESP32_Valve.jpg` — ESP32 daya USB 5V + modul relay 12V SRD-12VDC + 4–7 solenoid valve 5/2 12V + Common GND), terdapat **5 akar masalah yang saling menumpuk**:

1. **Interferensi EMI & *Brownout* Radio Wi-Fi saat Kombo Relay/Solenoid Aktif:**
   - Radio Wi-Fi 2.4 GHz ESP32 membutuhkan lonjakan arus puncak **240–350 mA** saat transmisi paket.
   - Ketika beberapa solenoid valve 12V & koil relay menyala bersamaan, timbul riak tegangan (*voltage dip*) dan *ground bounce* pada jalur **Common GND**. Akibatnya, radio Wi-Fi mengalami *TX drop* / reset koneksi walaupun CPU ESP32 belum sempat reboot penuh.
2. **Operasi *Blocking* di `CommandManager.ino` & `connectWifi.ino` (Single-Loop Core 1):**
   - `client.readStringUntil('\n')` dengan `client.setTimeout(1000)` **memblokir seluruh `loop()` hingga 1 detik penuh** bila paket TCP terfragmentasi.
   - `connectWiFi()` di dalam `maintainWiFi()` menjalankan `while (WiFi.status() != WL_CONNECTED)` selama **15 detik penuh** (`delay(20)`), sehingga `updateRelays()` dan `handleSerialCommand()` ikut macet saat sinyal Wi-Fi berkedip.
3. **Fragmentasi Memori Heap (`SRAM`) pada ESP32:**
   - Penggunaan masif objek Arduino `String` dinamis + `DynamicJsonDocument(8192)` pada jalur penerimaan perintah berisiko memecah SRAM ESP32 saat ribuan event masuk terus-menerus selama siaran berjam-jam.
4. **Tabrakan *TCP Heartbeat* (`PING`/`PONG`) dengan Lalu Lintas Event LIVE:**
   - Di `esp32_controller.py`, soket TCP tunggal dipakai bersama oleh event LIVE dan watchdog `PING` (interval 3s, timeout 2s, `MAX_MISSED_HEARTBEATS = 2`). Gangguan Wi-Fi sesaat (2–4 detik) langsung memicu *Cut Detection* → *Disconnect* → *Auto-Reconnect* (4s) → berulang terus menerus (**siklus putus-sambung**).
5. **Keterbatasan Arsitektur Lama (Event LIVE Terkunci di Wi-Fi Saja):**
   - Pada skema fisik rig, **kabel USB 5V sudah tersambung terus** untuk memberi daya ke ESP32, tetapi versi Python v2 hanya memakai USB untuk *Change WiFi* & *Setup Relay*, sementara seluruh event TikTok LIVE dipaksa melewati Wi-Fi TCP.

---

## 2. Evaluasi Objektif 4 Opsi yang Ditawarkan

| Opsi | Arsitektur | Kelebihan | Kelemahan / Batasan | Skor Stabilitas Rig LIVE |
|---|---|---|---|---|
| **Opsi 1: FreeRTOS Dual-Core (Wi-Fi Tetap Utama)** | Pisah Core 0 (Wi-Fi/TCP/Serial) & Core 1 (Relay Engine + Queue) di ESP32. | Menghilangkan blocking CPU 100%, tidak ada lag relay saat reconnect Wi-Fi, mencegah heap fragmentation. | **Radio Wi-Fi tetap aktif & rentan EMI solenoid 12V / interferensi router 2.4 GHz.** | ★★★☆☆ (Lebih baik, tapi belum imun EMI Wi-Fi) |
| **Opsi 2: Full Wired USB-Serial (Hapus Wi-Fi Total)** | Komunikasi LIVE & manajemen 100% lewat kabel USB Serial (`WiFi.mode(WIFI_OFF)`). | **Stabilitas fisik tertinggi:** hemat arus ~200 mA, bebas 60–80 KB RAM Wi-Fi, latensi **< 2 ms**, nol isu router/subnet/firewall. | Hilang fleksibilitas bila suatu saat rig klien berjarak > 5 meter dari PC dan butuh nirkabel. | ★★★★★ (Sangat stabil, namun kurang fleksibel) |
| **Opsi 3: Full Wired USB-Serial Utama + Wi-Fi Tetap Aktif** | USB jadi jalur utama, namun stack Wi-Fi tetap menyala bersamaan di latar belakang. | Bisa pindah ke Wi-Fi kapan saja tanpa ubah mode. | Jika radio Wi-Fi tetap nyala terus di background, konsumsi daya & risiko *brownout* radio saat kombo valve tetap ada. | ★★★★☆ (Cukup baik, namun boros daya radio) |
| **Opsi 4: SMART HYBRID (FreeRTOS Dual-Core + USB-Wired Primary + Wi-Fi On-Demand/Failover)** *(REKOMENDASI OPTIMAL)* | **Gabungan terbaik ketiganya:** FreeRTOS Dual-Core di ESP32 + **Unified Transport** di Rust + **3 Mode Operasi yang bisa dipilih dari UI:** `USB Wired Direct (Wi-Fi OFF)`, `Wi-Fi Wireless`, dan `Hybrid Failover`. | **Menggabungkan stabilitas 5★ dari Opsi 2, performa real-time dari Opsi 1, dan fleksibilitas nirkabel dari Opsi 3!** Saat mode default **USB Wired Direct** aktif, radio Wi-Fi dimatikan total (`WIFI_OFF`) sehingga nol beban radio & nol putus-sambung; namun Wi-Fi tetap tersedia penuh bila pengguna butuh jarak jauh atau failover! | Membutuhkan pembaruan firmware ESP32 ke **v3.0 (FreeRTOS Hybrid)** — namun tetap dijaga **100% backward-compatible** dengan firmware v2.0.0 lama! | **★★★★★ (OPTIMAL)** |

---

## 3. Rancangan Teknis Opsi 4 (Smart Hybrid FreeRTOS)

### 3.1 Pembagian Dual-Core FreeRTOS di Firmware ESP32 v3.0

```mermaid
flowchart LR
    subgraph CORE0["ESP32 Core 0 — Communications & Protocol Core"]
        SER["SerialTask (USB 115200/921600)\nNon-blocking Ring Buffer\nSelalu Aktif"]
        WIFI["WifiTcpTask (mDNS/UDP/TCP)\nNon-blocking State Machine\nHANYA Aktif di Mode Wi-Fi / Hybrid"]
        NETMGR["Mode Controller\nWIFI_OFF saat USB-Direct!"]
    end

    subgraph QUEUE["FreeRTOS Inter-Core Channels (Static Memory, Zero String Heap)"]
        Q_CMD["xQueue: RelayCommandQueue (depth 32)"]
        Q_EVT["xQueue: ResponseQueue (depth 16)"]
    end

    subgraph CORE1["ESP32 Core 1 — Deterministic Real-Time Actuator Core"]
        RLY["RelayEngineTask (1ms tick)\n16 Channel + Non-Blocking Timer\nAnti-Spam IGNORE/EXTEND/QUEUE"]
        WDT["Hardware Watchdog + Safe Fail-OFF"]
    end

    SER --> Q_CMD
    WIFI --> Q_CMD
    Q_CMD --> RLY
    RLY --> Q_EVT
    Q_EVT --> SER
    Q_EVT --> WIFI
    RLY --> WDT
```

**Perbaikan Kunci di Firmware ESP32 v3.0 (Tetap Arduino IDE Friendly!):**
- ESP32 Arduino Core **sudah membawa FreeRTOS bawaan** (`xTaskCreatePinnedToCore`, `xQueueCreate`, `esp_task_wdt_reset`) — jadi tetap bisa di-upload dengan 1 klik lewat Arduino IDE tanpa toolchain rumit!
- **Eliminasi Total Blocking I/O:** Ganti `client.readStringUntil('\n')` dengan pembacaan byte-by-byte non-blocking ke buffer statis `char tcpBuf[8192]` dan `char serBuf[8192]`.
- **Eliminasi Blocking `connectWiFi()`:** Reconnect Wi-Fi menggunakan event/polling non-blocking (`WiFi.begin()` tanpa loop `while 15 detik`), sehingga Core 1 tidak pernah terganggu.
- **Kontrol Daya Radio Wi-Fi (`SET_COMM_MODE`):**
  - `USB_DIRECT` *(Default Rekomendasi)*: Panggil `WiFi.disconnect(true); WiFi.mode(WIFI_OFF);` → arus turun drastis, RAM ekstra ~70 KB, suhu board lebih dingin, komunikasi 100% lewat USB Serial (termasuk event `EVENT` & `TRIGGER_RELAYS` TikTok LIVE!).
  - `WIFI_ONLY`: Radio Wi-Fi aktif pada Core 0 (USB tetap bisa untuk konfigurasi & debug).
  - `HYBRID_FAILOVER`: USB & Wi-Fi aktif bersamaan dengan prioritas utama USB; bila kabel USB terputus, desktop otomatis mengalihkan pengiriman event ke Wi-Fi TCP dalam < 1 detik tanpa menghentikan sesi LIVE!

### 3.2 Unified Transport di Aplikasi Desktop Rust (`crates/iot-esp32`)

Pada aplikasi Rust, `LiveMonitor` dan `RelayManager` tidak lagi terikat langsung pada TCP saja, melainkan memanggil satu antarmuka **`Esp32TransportManager`**:
- **Jalur USB Direct (Prioritas #1):** Mendukung **SEMUA** perintah (termasuk `EVENT` & `TRIGGER_RELAYS` real-time saat TikTok LIVE, `PING`/`PONG` heartbeat ringan, `SET/GET/TEST/STOP_ALL_RELAYS`, `GET_INFO`, `CHANGE_WIFI`).
- **Jalur Wi-Fi TCP (Prioritas #2 / Wireless Mode):** Mendukung protokol identik (tetap 100% kompatibel dengan firmware v2.0.0 lama maupun v3.0).
- **Mode Auto-Failover:** Jika diaktifkan mode Hybrid, setiap pemutusan USB langsung memindahkan antrean perintah ke TCP Wi-Fi (dan sebaliknya) disertai notifikasi status yang tenang di sidebar UI.

### 3.3 Catatan Rekomendasi Hardware Pendamping (Pencegahan Brownout Fisik)
Selain perombakan software & FreeRTOS di atas, untuk rig dengan 4–11 solenoid valve 12V:
1. Gunakan **kabel USB data pendek berkualitas baik** (≤ 1,5–2m dengan *ferrite choke* untuk meredam EMI).
2. Pastikan **dioda flyback 1N4007** terpasang sedekat mungkin pada setiap koil solenoid 12V (seperti di skema perbaikan Anda).
3. Tambahkan **kapasitor elektrolit 470µF–1000µF + keramik 100nF** paralel pada pin `5V/VIN`–`GND` ESP32 untuk menyerap riak tegangan mikrodetik saat kombo seluruh valve menyala serentak.

---

## 4. Keputusan Final
Mengadopsi **Opsi 4 — Smart Hybrid FreeRTOS** dengan **Mode Default `USB Wired Direct (Wi-Fi OFF)`** untuk stabilitas maksimal bebas putus-sambung, sambil tetap mempertahankan dukungan **Wi-Fi Wireless** & **Hybrid Auto-Failover** secara penuh dan tetap kompatibel mundur dengan `ArduinoTiktokLive v2.0.0`.
