# 03 — Perancangan Arsitektur Sistem (Rust Edition)

Dokumen ini merancang arsitektur perangkat lunak **IoT TikTok LIVE Studio — Rust Edition** dengan prinsip **Clean Modular Architecture (Cargo Workspace)**, *compile-time safety*, konkurensi asinkron berbasis `tokio`, serta isolasi penuh antara logika domain, protokol TikTok, transport ESP32, dan layer GUI.

---

## 1. Struktur Cargo Workspace (Multi-Crate)

Memecah aplikasi menjadi beberapa crate dalam satu Cargo Workspace memberikan 4 keuntungan besar: (1) waktu kompilasi inkremental jauh lebih cepat, (2) batas dependensi ketat — core IoT tidak pernah bergantung pada GUI, (3) pengujian unit & integrasi lebih bersih, dan (4) memudahkan pemisahan *sidecar connector* bila dipilih pada [ADR-003](adr/ADR-003-hot-upgrade-in-rust.md).

```text
TiktokLiveAppRustVersion/
├── Cargo.toml                         # Workspace manifest + shared dependencies & release profile
├── rustfmt.toml                       # Aturan format kode konsisten
├── clippy.toml                        # Aturan linting ketat
├── .github/workflows/ci_pipeline.yml  # CI/CD: fmt, clippy, test, build Windows .exe & release
├── docs/                              # Seluruh dokumen perencanaan, protokol & ADR
├── assets/                            # logo.png, app-icon.ico, splash.gif (disalin dari proyek v2)
├── certs/                             # qhiran_codesign.cer, author_signature.json (.pfx gitignored!)
├── firmware/
│   └── ArduinoTiktokLive/             # Firmware ESP32 v2.0.0 referensi (teruji static integrity)
├── scripts/
│   ├── build_desktop.ps1              # Lint + test + cargo build --release + code signing
│   ├── sign_app.ps1                   # Penandatanganan manifest RSA-4096 & Authenticode .exe
│   └── create_codesign_cert.ps1       # Pembuatan sertifikat X.509 RSA-4096
└── crates/
    ├── iot-core/                      # Pure Domain Logic (zero UI, zero network)
    │   └── src/
    │       ├── config.rs              # AppConfig (JSON %APPDATA%\IoTTikTokLive\config.json)
    │       ├── gpio.rs                # SAFE_ESP32_PINS (19 pin) & FORBIDDEN_PIN_REASONS
    │       ├── relay.rs               # RelayConfig, TriggerRule, validasi & serialisasi wire ESP32
    │       ├── streak.rs              # GiftStreakTracker (STREAK_TOTAL & INSTANT_UNIT)
    │       ├── rate_limiter.rs        # RelayEventRateLimiter (Rules + Legacy + Dry-Run Simulator)
    │       ├── presets.rs             # Interactive Chaos (11+14) & Starter (2+2) + Export/Import JSON
    │       ├── streamer_db.rs         # StreamerDatabase (rusqlite bundled, skema tabel streamers)
    │       └── tiktok_utils.rs        # extract_username(), format_time(), normalisasi user
    ├── iot-esp32/                     # Hardware & Network Transport Layer (Unified Smart Hybrid — ADR-005)
    │   └── src/
    │       ├── transport.rs           # Unified Esp32TransportManager (USB Direct / Wi-Fi / Hybrid Failover)
    │       ├── wifi_client.rs         # Esp32WifiController (mDNS + UDP 4210 + TCP 4212 + Auth)
    │       ├── heartbeat.rs           # Watchdog PING/PONG (USB & TCP) + Cut Detection + Auto-Reconnect
    │       ├── usb_scanner.rs         # Klasifikasi 14 VID:PID chip ESP32 + hot-plug diffing
    │       ├── serial_client.rs       # Esp32SerialController (115200/921600 bps, LIVE events, cut watch 0.5s)
    │       └── protocol_parser.rs     # Parser 10+ JSON prefix & event teks respons ESP32 (v2.0 & v3.0)
    ├── iot-tiktok/                    # Isolated TikTok LIVE Connector Abstraction
    │   └── src/
    │       ├── provider.rs            # Trait TikTokLiveProvider & TikTokEvent enum terstandarisasi
    │       ├── protocol_config.rs     # Dynamic protocol_config.json (URL, UA presets, WS params)
    │       ├── native_webcast/        # Native Rust Engine (HTTP discovery + EulerStream + WS + Prost)
    │       │   ├── discovery.rs       # fetch_is_live(), SIGI_STATE HTML & /api-live/user/room/
    │       │   ├── signer.rs          # EulerStream Sign API client (anonymous & optional X-Api-Key)
    │       │   ├── ws_session.rs      # tokio-tungstenite, gzip, im_enter_room, hb loop, ack
    │       │   └── proto_min.rs       # 8 struct Prost minimal (PushFrame, FetchResult, Chat/Like/Gift/Social)
    │       ├── piratetok_adapter.rs   # Optional feature-gated adapter (piratetok-live-rs)
    │       └── sidecar_client.rs      # Optional IPC client jika memakai sidecar connector binary
    ├── iot-security/                  # Cryptography, Code Signing & Connector Updater
    │   └── src/
    │       ├── x509_rsa.rs            # Parse .cer X.509 DER & verify RSA PKCS#1 v1.5 SHA-256
    │       ├── manifest.rs            # Canonical JSON, SHA-256 core files, verify_author_manifest()
    │       ├── authenticode.rs        # Verifikasi Windows Authenticode PE (.exe)
    │       └── updater.rs             # Verifikasi rilis/sidecar SHA-256 + RSA + atomic swap & rollback
    ├── iot-connector-bin/             # (Opsional sesuai ADR-003) Standalone CLI/Sidecar TikTok Connector
    │   └── src/main.rs                # NDJSON over stdin/stdout, bisa di-hot-upgrade terpisah
    └── iot-app/                       # Desktop GUI Application Shell & Views
        ├── build.rs                   # Embed app-icon.ico & PE VS_VERSION_INFO Windows
        └── src/
            ├── main.rs                # Entry point, Tokio runtime init, single-window launch
            ├── app.rs                 # AppShell: Top Bar (pills), 4 Tabs, BottomNav, Shutdown
            ├── bridge.rs              # Async Command/Event channels antara UI & Tokio backend
            ├── theme.rs               # 37 token warna Studio v2 & 14 warna level log
            ├── splash.rs              # Pemutar animasi splash.gif + fallback logo.png
            └── views/
                ├── home_view.rs       # Live Monitor, Streamer DB, ESP32 Wi-Fi, Filter, Log
                ├── actuator_view.rs   # Sub-tab Output (16) & Rules/Kombo (32) + Sync/Test/Stop
                ├── actuator_dialogs.rs# EventSimulatorDialog, ProfileToolsDialog, WiringGuide
                ├── wifi_view.rs       # Change WiFi, Device Info, Full-Height Serial Monitor
                ├── board_scanner.rs   # BoardScannerDialog bergaya Arduino IDE
                ├── settings_view.rs   # Pengaturan Protokol, Updater Konektor, Ringkasan Sistem
                └── signature_dialog.rs# DigitalSignatureDialog (RSA-4096 + Authenticode)
```

---

## 2. Diagram Dependensi Crate & Arsitektur Lapisan

```mermaid
flowchart TB
    APP["iot-app (Desktop GUI Shell & 4 Tabs)"]
    SEC["iot-security (RSA-4096, Authenticode, Updater)"]
    TT["iot-tiktok (TikTokLiveProvider Trait & Engines)"]
    ESP["iot-esp32 (mDNS, UDP, TCP Heartbeat, USB Serial)"]
    CORE["iot-core (Config, SQLite DB, Relay/Rule Engine, Streak, Rate Limiter)"]
    CONN["iot-connector-bin (Optional Sidecar Binary)"]

    APP --> CORE
    APP --> ESP
    APP --> TT
    APP --> SEC
    ESP --> CORE
    TT --> CORE
    SEC --> CORE
    CONN --> TT
    APP -.->|"NDJSON IPC (ADR-003)"| CONN
```

**Aturan Dependensi Ketat:**
- `iot-core` **tidak boleh** bergantung pada `iot-esp32`, `iot-tiktok`, `iot-security`, maupun `iot-app`.
- `iot-esp32` dan `iot-tiktok` tidak saling mengenal; orkestrasi *Event TikTok → GiftStreak → RateLimiter → ESP32 TCP* dilakukan pada **Runtime Coordinator** di lapisan aplikasi (di dalam Tokio task, **bukan** di UI render thread!).

---

## 3. Model Konkurensi & Jalur Event Latensi Rendah (Peningkatan Besar dari Python)

Pada versi Python, event dari `TikTokLiveClient` masih harus berpindah antar thread dan memperbarui UI melalui polling `100 ms`. Pada arsitektur Rust:

```mermaid
sequenceDiagram
    participant TT as TikTok Webcast WS
    participant ORK as Tokio Event Coordinator
    participant ENG as GiftStreak + RateLimiter
    participant ESP as ESP32 TCP Task (Port 4212)
    participant UI as GUI Thread (60 FPS)

    TT->>ORK: TikTokEvent::Gift (Protobuf decoded)
    ORK->>ENG: process_gift() & should_forward()
    alt Event Lolos Filter & Aturan Cocok
        ENG-->>ORK: Dispatch(ids, duration_ms, rule_name)
        ORK->>ESP: mpsc::send(TriggerRelays ack=false) [< 1 ms]
        ESP-->>ORK: SentOk / CutDetected
    end
    ORK->>UI: UiEvent::ActivityLog + KpiUpdate (non-blocking channel)
    Note over UI: UI langsung redraw tanpa pernah memblokir jalur ESP32!
```

### Keunggulan Arsitektur Konkurensi Tokio Ini:
1. **Jalur Panas (*Hot Path*) Terpisah dari UI:** Pemrosesan `GiftStreakTracker` → `RelayEventRateLimiter` → `TcpStream::write_all` berjalan sepenuhnya di Tokio multi-threaded runtime dengan latensi **< 5 ms**, walaupun UI sedang sibuk merender ribuan baris log atau memutar dialog.
2. **Pembatalan Bersih (*Structured Concurrency*):** Setiap sesi aktif (Listener TikTok, Heartbeat ESP32, Reader USB Serial, Auto-Detect DB) dikontrol oleh `CancellationToken`. Saat user menekan *Berhenti* atau menutup window (`on_close`), seluruh task dibatalkan secara deterministik tanpa *zombie thread* atau kebocoran soket.
3. **Sinkronisasi TCP Aman Tanpa Deadlock:** Komunikasi soket TCP ESP32 dikelola oleh **Actor Task tunggal** (`Esp32TcpActor`) yang menerima perintah melalui `mpsc::channel<Esp32Command>` (dengan `oneshot::Sender` untuk perintah request-response seperti `PING`, `SET_RELAYS`, `GET_RELAYS`, `TEST_RELAY`, `TRIGGER_RELAYS`, `STOP_ALL_RELAYS`, serta pesan *fire-and-forget* untuk `EVENT` & `TRIGGER_RELAYS ack=false`). Pola Actor ini menghilangkan kerumitan manual double-lock (`_connection_lock` + `_send_lock`) dari versi Python!

---

## 4. Kontrak Trait Inti (Abstraksi Modular & Mockable)

Seluruh interaksi dengan dunia luar didefinisikan sebagai *trait* agar 100% dapat diuji dengan *mock* pada `cargo test`:

```rust
// crates/iot-tiktok/src/provider.rs
#[derive(Debug, Clone)]
pub enum TikTokEvent {
    Connected { unique_id: String, room_id: u64 },
    Comment { user: String, comment: String },
    Like { user: String, count: u32 },
    Gift {
        user: String,
        gift_id: u64,
        gift_name: String,
        diamond_count: u32,
        repeat_count: u32,
        streaking: bool,
        group_id: u64,
    },
    Follow { user: String },
    Share { user: String },
    StreamEnded,
    Disconnected { reason: String },
}

#[async_trait::async_trait]
pub trait TikTokLiveProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    async fn is_live(&self, unique_id: &str) -> Result<bool, TikTokError>;
    async fn connect(
        &self,
        unique_id: &str,
        tx: tokio::sync::mpsc::Sender<TikTokEvent>,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<(), TikTokError>;
}
```

```rust
// crates/iot-esp32/src/usb_scanner.rs
pub trait SerialPortEnumerator: Send + Sync {
    fn available_ports(&self) -> Result<Vec<RawPortInfo>, SerialError>;
}
```

---

## 5. Desain Mekanisme Deteksi Pemutusan (*Cut Detection*)

### 5.1 Mode Wi-Fi TCP (`iot-esp32::heartbeat`)
- Mengaktifkan `SO_KEEPALIVE` via `socket2` dan `TCP_NODELAY = true` pada `TcpStream`.
- Timer periodik `tokio::time::interval` (default `3.0` detik, dapat diubah `1.0–60.0` detik di Pengaturan) mengirim `Esp32Command::Ping` ke `Esp32TcpActor`.
- Timeout tunggu respons `PONG`/`STATUS`: `2.0` detik.
- Klasifikasi kegagalan:
  - **Fatal** (`EOF`, `ConnectionReset`, `BrokenPipe`, `io::Error` tulis/baca) → putus instan (`missed` langsung terpicu).
  - **Non-fatal** (timeout baca / JSON tidak sesuai) → inkremen `missed`; jika `missed >= 2` (`MAX_MISSED_HEARTBEATS`) → putus koneksi dan emit `Esp32State::CutDetected(reason)`.
- Jika `auto_reconnect == true`, jadwalkan `tokio::time::sleep(4s)` lalu panggil ulang `discover_and_connect()`.

### 5.2 Mode USB Serial (`iot-esp32::serial_client`)
- Berjalan pada dedicated blocking thread (`std::thread` / `spawn_blocking`) dengan read timeout `250–500 ms` agar responsif terhadap `CancellationToken`.
- **Deteksi berlapis identik dengan versi Python:**
  1. Error I/O langsung saat `read()`/`write()` (`BrokenPipe`, `PermissionDenied`, `UnexpectedEof`, Win32 error 22/31/1167).
  2. **OS Port Presence Watcher** tiap `500 ms` memeriksa `serialport::available_ports()` (mencegah driver CH340/CP210x tertentu yang diam/mengembalikan 0 byte saat kabel dicabut).
  3. **UI Hot-Plug Watcher** tiap `1.200 ms` menyegarkan dropdown board & `BoardScannerDialog`, dan memicu `UsbCutDetected` jika port aktif hilang dari daftar OS.

---

## 6. Desain State Management & Persistency UI

- Seluruh 4 halaman (`Home`, `Aktuator`, `Change WiFi`, `Pengaturan`) mempertahankan state-nya selama aplikasi berjalan; perpindahan tab **tidak** mereset log LIVE, koneksi TCP ESP32, maupun koneksi USB Serial.
- Buffer log pada Tab Home dan Serial Monitor memakai `VecDeque<LogEntry>` dengan batas keras **`MAX_LOG_LINES = 2000`** (*ring buffer* $O(1)$ pop-front) — menghilangkan overhead operasi penghapusan baris teks pada Tkinter.
- Penyimpanan `config.json` menggunakan pola **atomic write** (tulis ke `config.json.tmp` lalu `rename`) sehingga konfigurasi tidak korup jika listrik padam saat streaming berlangsung.
