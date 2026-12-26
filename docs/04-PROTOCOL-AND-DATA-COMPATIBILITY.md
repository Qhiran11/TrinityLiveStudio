# 04 — Spesifikasi Kompatibilitas Protokol & Skema Data

Dokumen ini mengunci **kontrak wire-level** antara aplikasi desktop Rust dengan firmware **ESP32 `ArduinoTiktokLive v2.0.0`** serta **kontrak kompatibilitas berkas lokal** agar migrasi pengguna dari versi Python ke versi Rust berlangsung **100% mulus tanpa kehilangan data dan tanpa flash ulang ESP32**.

---

## 1. Kompatibilitas Protokol Wi-Fi ESP32

### 1.1 Parameter Default (Wajib Identik dengan `ArduinoTiktokLive.ino`)

| Parameter | Nilai Default | Tipe di Rust |
|---|---|---|
| `DEVICE_ID` | `"QHIRAN_TIKTOK_ESP32_01"` | `String` |
| `MDNS_HOSTNAME` | `"qhiran-tiktok-esp32.local"` | `String` |
| `MDNS_SERVICE_TYPE` | `"_tiktok-esp32._tcp.local."` | `&str` |
| `AUTH_KEY` | `"QHIRAN_TIKTOK_LOCAL_2026"` | `String` |
| `ANNOUNCE_PORT` (UDP) | `4210` | `u16` |
| `TCP_PORT` | `4212` | `u16` |
| `ANNOUNCE_TYPE` | `"ESP32_ANNOUNCE_V1"` | `&str` |
| `MAX_TCP_LINE_BYTES` | `8192` (firmware limit; baca respons max `4096..8192`) | `usize` |

### 1.2 Alur Discovery & Handshake TCP

1. **Tahap 1 — mDNS (Timeout 1,0 detik):**
   - Resolve hostname `qhiran-tiktok-esp32.local` (via OS resolver & `mdns-sd` browse `_tiktok-esp32._tcp.local.`).
   - Jika ditemukan IPv4, coba langsung `connect_tcp(ip, tcp_port)`.
2. **Tahap 2 — UDP Broadcast Fallback (Timeout 5,0 detik):**
   - Bind `0.0.0.0:<announce_port>` dengan `SO_REUSEADDR = true`.
   - Terima paket JSON (maks. 2048 byte):
     ```json
     {"type":"ESP32_ANNOUNCE_V1","device_id":"QHIRAN_TIKTOK_ESP32_01","hostname":"qhiran-tiktok-esp32.local","ip":"192.168.1.50","mac":"AA:BB:CC:DD:EE:FF","tcp_port":4212}
     ```
   - Validasi `type == "ESP32_ANNOUNCE_V1"` dan `device_id == config.device_id`. Gunakan IP pengirim soket (fallback ke field `"ip"`).
3. **Tahap 3 — TCP Connect & Autentikasi (TCP timeout 2,0 detik, Auth timeout 3,0 detik):**
   - Set `TCP_NODELAY = true`.
   - Kirim (compact JSON tanpa spasi + `\n`):
     ```json
     {"type":"AUTH","device_id":"QHIRAN_TIKTOK_ESP32_01","auth_key":"QHIRAN_TIKTOK_LOCAL_2026"}
     ```
     > **Catatan Kritis Firmware:** Lihat `AutentikasiKonektifitas.ino` baris 237–245: firmware mencocokkan substring eksak `"\"device_id\":\"..."` dan `"\"auth_key\":\"..."` **tanpa spasi setelah titik dua**! Oleh karena itu, `serde_json::to_string()` (compact) **WAJIB** digunakan — dilarang memakai `to_string_pretty()`.
   - Baca 1 baris JSON respons dan verifikasi: `type == "AUTH_RESULT"`, `success == true`, dan `device_id == config.device_id`.

### 1.3 Daftar Lengkap Perintah TCP (Rust ↔ ESP32)

| Aksi | Payload Dikirim (diakhiri `\n`) | Ekspektasi Respons ESP32 |
|---|---|---|
| **Heartbeat** | `{"type":"PING"}` | `{"type":"PONG","device_id":...,"firmware":...,"ip":...,"ssid":...,"rssi":...,"relay_count":...}` |
| **Status** | `{"type":"STATUS"}` | `{"type":"STATUS","connected":true,"authenticated":true,...}` |
| **Koneksi LIVE** | `LIVE_TERDETEKSI : <username>` | *(Fire-and-forget, tanpa balasan)* |
| **Event v2 (Legacy mode)** | `{"type":"EVENT","event":"GIFT","value":5,"user":"Ani"}` | *(Fire-and-forget, `user` dipotong maks. 40 char)* |
| **Kombo LIVE (Rule mode)** | `{"type":"TRIGGER_RELAYS","ids":["valve_2","valve_3"],"duration_ms":0,"force":false,"ack":false}` | *(Fire-and-forget karena `"ack":false` — tidak mengganggu Heartbeat!)* |
| **Simpan Konfig Relay** | `SET_RELAYS:{"relays":[...]}` | `{"type":"SET_RELAYS_RESULT","success":true,"count":N,"message":"..."}` |
| **Baca Konfig Relay** | `GET_RELAYS` | `{"type":"RELAYS_CONFIG","relays":[...]}` |
| **Test Relay Tunggal** | `TEST_RELAY:{"pin":16,"active_low":true,"duration_ms":1000}` | `{"type":"TEST_RELAY_RESULT","success":true,"pin":16,"duration_ms":1000,"message":"..."}` |
| **Uji Kombo (dengan ACK)** | `TRIGGER_RELAYS:{"ids":["ALL"],"duration_ms":0,"force":true}` | `{"type":"TRIGGER_RELAYS_RESULT","success":true,"triggered":N,"message":"..."}` |
| **Stop Darurat** | `STOP_ALL_RELAYS` | `{"type":"STOP_ALL_RESULT","success":true,"message":"..."}` |

> **Peringatan Format JSON untuk `CommandManager.ino`:** Firmware memeriksa beberapa perintah menggunakan `line.indexOf("\"type\":\"PING\"") >= 0`, `line.indexOf("\"type\":\"TRIGGER_RELAYS\"") >= 0`, `line.indexOf("\"ack\":true") >= 0`, dan `line.indexOf("\"type\":\"EVENT\"") >= 0`. Seluruh perintah JSON yang dikirim Rust **wajib** memakai compact JSON (`serde_json::to_string`) tanpa spasi ekstra di sekitar `:`.

---

## 2. Kompatibilitas Protokol USB Serial ESP32

- **Parameter Port:** 8N1, default `115200 bps` (pilihan UI: `9600`, `19200`, `38400`, `57600`, `74880`, `115200`, `230400`, `460800`, `921600`).
- **Boot Reset Delay:** Tunggu **1.500 ms** setelah membuka port serial, lalu bersihkan buffer input/output (identik dengan `ChangeWifiController.connect()`).
- **Mode Line Ending Serial Monitor:** `"No Line Ending"` (`""`), `"New Line"` (`"\n"`), `"Carriage Return"` (`"\r"`), `"Both NL & CR"` (`"\r\n"`).

### 2.1 Perintah Serial → ESP32
- `CHANGE_WIFI:{"ssid":"...","password":"..."}` (validasi SSID 1–32 byte UTF-8; password kosong atau 8–64 byte UTF-8)
- `GET_INFO`, `SCAN_WIFI`, `PING`, `RESTART`
- `SET_RELAYS:{"relays":[...]}`, `GET_RELAYS`, `TEST_RELAY:{...}`, `TRIGGER_RELAYS:{...}`, `STOP_ALL_RELAYS`
- **Ekstensi v3.0 Smart Hybrid FreeRTOS (lihat [ADR-005](adr/ADR-005-esp32-stability-hybrid-rtos.md)):**
  - `{"type":"EVENT","event":"GIFT","value":5,"user":"Ani"}` & `{"type":"TRIGGER_RELAYS","ids":[...],"duration_ms":0,"force":false,"ack":false}` — **kini didukung langsung lewat USB Serial** untuk mode `USB_DIRECT` latensi < 2 ms!
  - `SET_COMM_MODE:{"mode":"USB_DIRECT"}` (`USB_DIRECT` mematikan radio Wi-Fi dengan `WiFi.mode(WIFI_OFF)`, `WIFI_ONLY`, atau `HYBRID_FAILOVER`), disimpan di NVS `Preferences` dan dibalas `COMM_MODE_OK:{"mode":"...","wifi_radio":false}`.
  - `GET_COMM_MODE` → `COMM_MODE:{"mode":"USB_DIRECT","wifi_radio":false,"firmware":"3.0.0"}`.
  - *(Backward Compatibility: Jika board menjalankan firmware v2.0.0 lama dan mengembalikan `UNKNOWN_COMMAND` untuk `GET_COMM_MODE`, aplikasi Rust otomatis menandai board sebagai v2.0.0 dan tetap beroperasi mulus!)*

### 2.2 Tabel Parser Baris Respons ESP32 → Rust

| Prefix / Teks Eksak | Variant Enum Rust `Esp32SerialEvent` | Payload |
|---|---|---|
| `DEVICE_INFO:<json>` | `DeviceInfo(DeviceInfoPayload)` | chip, revision, cpu_mhz, free_heap, firmware, mac, wifi_connected, ssid, ip, rssi, relay_count, tcp_port, announce_port |
| `WIFI_SCAN:<json_array>` | `WifiScan(Vec<ScannedNetwork>)` | `[{ssid, rssi, open}]` |
| `RELAYS_CONFIG:<json>` | `RelaysConfig(RelaysConfigPayload)` | `{relays: [...]}` |
| `SET_RELAYS_OK:<json>` | `SetRelaysOk { count, saved }` | JSON |
| `SET_RELAYS_ERROR:<json>` | `SetRelaysError { message }` | JSON |
| `TEST_RELAY_OK:<json>` | `TestRelayOk { pin, duration_ms }` | JSON |
| `TEST_RELAY_ERROR:<json>` | `TestRelayError { message }` | JSON |
| `TRIGGER_RELAYS_OK:<json>` | `TriggerRelaysOk { triggered }` | JSON |
| `TRIGGER_RELAYS_ERROR:<json>` | `TriggerRelaysError { message }` | JSON |
| `STOP_ALL_OK:<json>` | `StopAllOk { stopped }` | JSON |
| `WIFI_CONNECTED:<ip>` | `WifiConnected(String)` | Alamat IP |
| `CHANGE_WIFI_OK` | `ChangeWifiOk` | — |
| `CHANGE_WIFI_FAILED:<reason>` | `ChangeWifiFailed(String)` | Alasan kegagalan |
| `WIFI_ERROR:<code>` | `WifiError(String)` | Kode error validasi |
| `PONG` | `Pong` | — |
| `RESTARTING` | `Restarting` | — |
| *(Lainnya / JSON rusak)* | `Log(String)` | Teks mentah untuk Serial Monitor |

### 2.3 Daftar 14 Chip USB VID:PID (`KNOWN_USB_CHIPS`)
Wajib dipertahankan identik:
- Espressif Native USB: `303A:1001`, `303A:0002`, `303A:0009`, `303A:80D1`, serta wildcard `VID == 0x303A`
- Silicon Labs CP210x: `10C4:EA60`, `10C4:EA70`, `10C4:EA71`
- WCH CH340/CH9102/CH341: `1A86:7523`, `1A86:55D4`, `1A86:5523`
- FTDI: `0403:6001`, `0403:6010`, `0403:6015`
- Prolific (non-ESP32): `067B:2303` (`is_esp32 = false`)
- Fallback keyword case-insensitive pada `description + manufacturer`: `esp32`, `espressif`, `cp210`, `silicon labs`, `ch340`, `ch9102`, `ch341`, `ft232`, `ftdi`, `usb-enhanced-serial`.

---

## 3. Kompatibilitas Skema Data Lokal

### 3.1 Lokasi Direktori Data Pengguna
- **Windows:** `%APPDATA%\IoTTikTokLive\`
- **Linux/macOS:** `~/.config/iot_tiktok_live/`
- Berkas yang dibaca/ditulis:
  - `config.json` — Konfigurasi aplikasi, daftar relay, dan daftar trigger rules
  - `streamers.db` — Database SQLite daftar akun streamer
  - `protocol_config.json` — *(Baru di Rust)* Override parameter protokol TikTok LIVE opsional
  - `connectors/` — *(Baru di Rust, opsional ADR-003)* Penyimpanan sidecar connector ter-upgrade

### 3.2 Skema `config.json` (100% Backward-Compatible dengan `utils/config.py`)

Semua field berikut menggunakan `#[serde(default)]` agar file `config.json` lama dari versi Python langsung terbaca tanpa error:

```json
{
  "device_id": "QHIRAN_TIKTOK_ESP32_01",
  "mdns_hostname": "qhiran-tiktok-esp32.local",
  "auth_key": "QHIRAN_TIKTOK_LOCAL_2026",
  "announce_port": 4210,
  "tcp_port": 4212,
  "heartbeat_interval": 3.0,
  "auto_reconnect": false,
  "auto_check_library_updates": true,
  "auto_detect_live_on_startup": false,
  "default_baudrate": "115200",
  "last_username": "",
  "last_manual_ip": "",
  "forward_events": {
    "comment": false,
    "like": true,
    "gift": true,
    "follow": true,
    "share": true
  },
  "gift_streak_mode": "STREAK_TOTAL",
  "relays": [],
  "trigger_rules": []
}
```
> **Field Opsional Tambahan Rust (dengan default aman):** `tiktok_provider` (`"native_euler"` / `"piratetok"`), `euler_api_key` (`""` — opsional jika user punya API key EulerStream sendiri).

### 3.3 Skema SQLite `streamers.db` (Identik 100% dengan `utils/streamer_db.py`)

```sql
CREATE TABLE IF NOT EXISTS streamers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT UNIQUE NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0,
    auto_detect INTEGER NOT NULL DEFAULT 1,
    last_live_at TEXT,
    created_at TEXT NOT NULL
);
```
Format timestamp: `"%Y-%m-%d %H:%M:%S UTC"` (`YYYY-MM-DD HH:MM:SS UTC`).  
Urutan query standar: `ORDER BY is_default DESC, COALESCE(last_live_at, '') DESC, username ASC`.

### 3.4 Skema Ekspor/Impor Profil JSON (`schema_version = 2`)
Identik dengan `export_profile_dict()` / `import_profile_dict()`:
```json
{
  "schema_version": 2,
  "gift_streak_mode": "STREAK_TOTAL",
  "relays": [ ... ],
  "trigger_rules": [ ... ]
}
```
Wire keys khusus saat mengirim ke ESP32 (`SET_RELAYS`): hanya 12 field (`id`, `name`, `pin`, `active_low`, `enabled`, `event`, `min_threshold`, `duration_ms`, `cooldown_ms`, `max_duration_ms`, `spam_mode`, `max_queue`) — field lokal `note` tidak ikut dikirim ke NVS ESP32 guna menghemat RAM/flash ESP32.

---

## 4. Kompatibilitas Kriptografi & Digital Signature (QHIRAN)

Aplikasi Rust **menggunakan sertifikat X.509 RSA-4096 yang sama** (`certs/qhiran_codesign.cer` dan `certs/qhiran_codesign.pfx`):
1. **Lapisan 1 — Windows PE Authenticode:** Biner `.exe` hasil `cargo build --release` ditandatangani dengan `scripts/sign_app.ps1` (SHA-256 + RFC 3161 Timestamp).
2. **Lapisan 2 — Windows PE VersionInfo (`build.rs`):** Menggunakan crate `winresource` untuk menyematkan `CompanyName: QHIRAN Studio`, `ProductName: IoT TikTok LIVE Studio v2 (Rust)`, `LegalCopyright`, `FileVersion`, serta `assets/app-icon.ico`.
3. **Lapisan 3 — Embedded RSA-4096 Author Manifest (`certs/author_signature.json`):**
   - Menggunakan kanonikalisasi JSON yang persis sama (`sort_keys`, compact tanpa spasi, ASCII-escaped) dan verifikasi RSA PKCS#1 v1.5 + SHA-256 (RFC 8017) terhadap public key di `certs/qhiran_codesign.cer`.
   - Pada build release, manifest dan `.cer` di-embed ke dalam executable (via `include_bytes!`) atau disandingkan terverifikasi agar tidak mudah dimodifikasi.
