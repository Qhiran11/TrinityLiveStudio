# 02 — Analisis Dependensi Khusus Python & Matriks Pemetaan ke Rust

Bagian tersulit sekaligus paling menentukan dalam memigrasi **IoT TikTok LIVE Studio** ke Rust bukan terletak pada komunikasi ESP32 atau SQLite, melainkan pada **library khusus Python (`TikTokLive`)** serta fitur **hot-upgrade dinamis berbasis `.whl` PyPI**. Dokumen ini membedah secara teknis setiap dependensi Python dan memetakan padanan terbaiknya di ekosistem Rust.

---

## 1. Bedah Mendalam: Bagaimana Proyek Sumber Memakai `TikTokLive` (v7.0.1)

Hasil inspeksi langsung terhadap `views/live_monitor_view.py`, `utils/streamer_db.py`, dan source code aktual `TikTokLive v7.0.1` (`env\Lib\site-packages\TikTokLive\`) menunjukkan bahwa **aplikasi kita hanya memanfaatkan sebagian kecil yang sangat terdefinisi dari `TikTokLive`**, yaitu:

### 1.1 Permukaan API yang Dipakai Aplikasi (Surface Area)

| Operasi di Aplikasi | Pemanggilan Python Saat Ini | Protokol Aktual di Bawahnya (`TikTokLive v7.0.1`) |
|---|---|---|
| **1. Cek Status LIVE (`is_live`)** | `client.is_live()` (dipakai di `Cek LIVE`, `Deteksi LIVE` paralel SQLite DB, dan pra-cek `start_monitoring`) | `GET https://www.tiktok.com/api-live/user/room/?uniqueId=<u_id>&sourceType=54` → cek `data.liveRoom.status != 4`. Jika punya `room_id`: `GET https://webcast.tiktok.com/webcast/room/check_alive/?room_ids=<id>`. |
| **2. Resolusi `room_id`** | Internal saat `client.connect()` | Primer: `GET https://www.tiktok.com/@<unique_id>/live` → regex `<script id="SIGI_STATE" ...>(.*?)</script>` → `LiveRoom.liveRoomUserInfo.user.roomId`. Fallback: `GET /api-live/user/room/` → `data.user.roomId`. |
| **3. Handshake & Signed WebSocket URL** | Internal via `EulerApiSdk` (`fetch_webcast_url`) | Request ke Sign Server **`https://api.eulerstream.com`** (default tanpa API key atau opsional header `X-Api-Key`). Mengembalikan payload biner `ProtoMessageFetchResult` (berisi `push_server`, `cursor`, `route_params`) + header **`X-Set-TT-Cookie`** yang wajib diteruskan ke WebSocket. |
| **4. Koneksi WebSocket Webcast** | `WebcastWSClient` (`websockets` + subprotocol `echo-protocol`) | Bangun URI dari `push_server` + percent-encoded `route_params` + parameter web client + `&version_code=270000` + `compress=gzip`. Kirim header `Cookie` & `User-Agent`. **Kritis:** Nonaktifkan WS ping/pong timeout bawaan karena server TikTok tidak membalas ping standar WebSocket! |
| **5. Lifecycle Frame Webcast** | `WebcastConnect` & `WebcastWSClient` | (a) Decode biner sebagai `WebcastPushFrame` (Protobuf). (b) Frame awal: kirim `WebcastPushFrame(payload_type="im_enter_room", payload=WebcastImEnterRoomMessage)`. (c) Mulai loop heartbeat: kirim `WebcastPushFrame(payload_type="hb", payload=HeartBeatMessage(room_id, seq_id))` tiap 5–10 detik. (d) Abaikan frame non-`msg`. (e) Jika header frame punya `compress_type=gzip`, dekompresi payload lalu decode `ProtoMessageFetchResult`. (f) Jika `need_ack == true`, balas `WebcastPushFrame(payload_type="ack", log_id=..., payload=internal_ext)`. |
| **6. 6 Event yang Dipakai Aplikasi** | `ConnectEvent`, `CommentEvent`, `LikeEvent`, `GiftEvent`, `FollowEvent`, `ShareEvent` | Dari `ProtoMessageFetchResult.messages[]` (masing-masing punya `method` & `payload`):<br>• `WebcastChatMessage` → `user.{nickname, unique_id}`, `comment`<br>• `WebcastLikeMessage` → `user`, `count`<br>• `WebcastGiftMessage` → `user`, `gift.{id, name, diamond_count, gift_type}`, `gift_id`, `group_id`, `repeat_count`, `repeat_end` (menghitung `streaking`)<br>• `WebcastSocialMessage` → `user`, `common.display_text.key` / `action` untuk membedakan **Follow** vs **Share**. |

> **Insight Kunci:** Proyek kita **TIDAK** membutuhkan 60+ tipe event eksotis (LinkMic Battle, Live Shopping OEC, Envelope, Poll, Barrage, dsb.) yang sering menyebabkan *protobuf schema regression* di library besar. Aplikasi hanya memerlukan **1 jalur discovery HTTP + 1 jalur WebSocket + 8 struct Protobuf inti**!

---

## 2. Evaluasi Opsi Pengganti `TikTokLive` di Rust

| Opsi | Deskripsi | Kelebihan | Risiko / Kekurangan | Kelayakan |
|---|---|---|---|---|
| **Opsi 1: Crate Komunitas `piratetok-live-rs`** | Crate Rust aktif (v0.5.x di crates.io), *zero-signing-server*, `prost` hand-written tanpa `protoc`, mendukung Chat/Gift/Like/Follow/Share. | Cepat diintegrasikan; tidak bergantung pada kuota/rate-limit EulerStream; pure Rust; auto-reconnect bawaan. | Bergantung pada pemeliharaan pihak ketiga saat TikTok mengubah anti-bot/endpoint; perlu verifikasi field detail `streaking`/`group_id`/`is_live`. | **Sangat Baik** (sebagai *Secondary / Zero-Key Provider* atau *Primary* setelah PoC Fase 1) |
| **Opsi 2: Native Rust Webcast Engine (Custom `reqwest` + `tokio-tungstenite` + `prost` + `flate2`)** | Implementasi internal ringan meniru persis protokol `TikTokLive v7.0.1` (EulerStream Sign API + Webcast WS + hanya 8 struct protobuf minimal). | Kendali penuh 100%; paritas identik dengan v7.0.1; tidak rusak jika event lain berubah; mudah dikonfigurasi via `protocol_config.json`; mendukung API key EulerStream opsional. | Harus merawat sendiri perubahan endpoint TikTok/EulerStream; membutuhkan EulerStream (free tier ada rate limit jika dipakai terlalu sering). | **Terbaik sebagai Core Engine** |
| **Opsi 3: Crate `tiktok_live_connector_rust` / `tiktoklive`** | Wrapper komunitas Rust lain dengan dukungan EulerProvider / protobuf. | Sudah menyediakan struktur client & event enum. | Ekosistem lebih kecil & riwayat rilis lebih jarang dibanding Python/Node; risiko tertinggal saat protokol TikTok berubah. | Alternatif referensi saja |
| **Opsi 4: PyO3 / Python Sidecar Bridge** | Memanggil library `TikTokLive` Python asli via proses anak / FFI. | Paritas 100% langsung dengan `TikTokLive` PyPI. | Melanggar tujuan utama bebas runtime Python (ukuran kembali bengkak & kompleksitas bundling Python). | **Hanya sebagai Fallback Darurat Opsional** (jika pengguna sudah punya Python) |

### Kesimpulan Strategi TikTok LIVE (Detail di [ADR-001](adr/ADR-001-tiktok-live-rust-strategy.md))
Gunakan **Arsitektur Multi-Provider Berbasis Trait (`TikTokLiveProvider`)**:
- **Provider Utama:** `NativeWebcastProvider` (Rust murni: HTTP discovery + EulerStream Sign API + `tokio-tungstenite` + `flate2` + 8 struct `prost` minimal).
- **Provider Alternatif (Zero-Sign-Server):** Adapter opsional `PirateTokProvider` (`piratetok-live-rs`) yang dapat dipilih pengguna di Pengaturan bila EulerStream sedang limit atau offline.
- **Mekanisme Pembuktian Awal (PoC Gate):** Sebelum membangun UI penuh, **Fase 1 wajib memvalidasi kedua provider terhadap siaran LIVE TikTok nyata** untuk memastikan `is_live()`, `LikeEvent`, `GiftEvent` (termasuk `diamond_count`, `repeat_count`, `streaking`), `FollowEvent`, `ShareEvent`, dan `CommentEvent` bekerja akurat 100%.

---

## 3. Matriks Pemetaan Lengkap Semua Dependensi Python → Rust

| Modul / Library Python | Fungsi di Proyek Sumber | Padanan Crate Rust Rekomendasi | Catatan Implementasi & Kompatibilitas Windows |
|---|---|---|---|
| **`TikTokLive` + `TikTokLiveProto` + `EulerApiSdk`** | Cek LIVE, WebSocket Webcast, parsing Protobuf & signing | `reqwest` (rustls), `tokio-tungstenite` (rustls), `prost`, `flate2`, `url` (+ opsional `piratetok-live-rs`) | Pakai `rustls` agar bebas ketergantungan OpenSSL DLL di Windows. Semua dibungkus di crate `iot-tiktok`. |
| **`asyncio` + `threading` + `queue.Queue`** | Event loop async, worker thread, komunikasi thread-safe ke UI | `tokio` (multi-thread runtime), `tokio::sync::{mpsc, watch, Mutex}`, `tokio_util::sync::CancellationToken` | Jauh lebih bersih dan aman daripada campuran `threading` + `asyncio` + `Queue` Python. |
| **`CustomTkinter` (UI Desktop)** | 4 tab utama, 5 popup dialog, terminal log berwarna, theme dark studio | **Rekomendasi:** `eframe` / `egui` (+ `egui_extras`) atau **Alternatif:** `Tauri v2` (lihat [ADR-002](adr/ADR-002-desktop-gui-framework.md)) | Semua logika dipisahkan ke crate non-UI agar pilihan GUI fleksibel. Native file dialog via crate `rfd`. |
| **`Pillow` (`PIL`)** | Muat `logo.png`, ikon window, dekode frame animasi `splash.gif` | `image` (features: `png`, `gif`, `ico`) | Mendukung ekstraksi frame + delay GIF native, komposit alpha, dan resize Lanczos persis `splash_overlay.py`. |
| **`pyserial` + `serial.tools.list_ports`** | Scan port COM, baca VID/PID/manufacturer/serial number, serial I/O, USB cut detection | `serialport` (`4.x`) | Membaca Windows Registry secara native untuk `UsbPortInfo { vid, pid, manufacturer, product, serial_number }`. Reader jalan di dedicated OS thread (`tokio::task::spawn_blocking`) karena sifat blocking Win32 COM API. |
| **Python `socket` (mDNS + UDP + TCP)** | Resolve `.local`, UDP broadcast port 4210, TCP port 4212, `TCP_NODELAY`, `SO_KEEPALIVE` | `tokio::net::{TcpStream, UdpSocket}`, `socket2`, `mdns-sd` (pure Rust) | `mdns-sd` bekerja di Windows tanpa perlu instal Apple Bonjour SDK. Gunakan `tokio::net::lookup_host` sebagai fallback OS mDNS Windows 10/11 + `mdns-sd` browse `_tiktok-esp32._tcp.local.`. |
| **`sqlite3` (`streamers.db`)** | CRUD daftar akun streamer lokal | `rusqlite` (`features = ["bundled"]`) | Fitur `bundled` mengompilasi SQLite statis ke `.exe` (bebas `sqlite3.dll`), kompatibel biner 100% dengan file `streamers.db` versi Python. |
| **`json` + `pathlib` + `%APPDATA%`** | Persistensi `config.json` & ekspor/impor profil | `serde`, `serde_json`, `directories` | Resolusi `%APPDATA%\IoTTikTokLive` di Windows & `~/.config/iot_tiktok_live` di Linux identik dengan `utils/config.py`. |
| **`utils/library_updater.py` (PyPI `.whl` + `sys.meta_path`)** | Hot-upgrade konektor TikTok tanpa rebuild aplikasi | Redesain: **Protocol Config Hot-Reload** + **Sidecar Connector Binary Updater** (`reqwest`, `sha2`, `rsa`, `semver`, `zip`) | Rust tidak punya `sys.meta_path`. Solusi setara namun lebih aman dijelaskan rinci di [ADR-003](adr/ADR-003-hot-upgrade-in-rust.md). |
| **`utils/signature_verifier.py` (ASN.1 DER + RSA-4096 + Authenticode)** | Parse `.cer`, verifikasi RSA PKCS#1 v1.5 SHA-256, SHA-256 file, Windows PE Authenticode | `x509-parser`, `rsa` (`sha2` feature), `sha2`, `base64`, `hex`, + Win32 `windows-sys` (`WinVerifyTrust`) atau fallback PowerShell `Get-AuthenticodeSignature` | Mampu memverifikasi langsung file `certs/qhiran_codesign.cer` dan `certs/author_signature.json` eksisting milik QHIRAN. |
| **`datetime` / `time.monotonic`** | Format log `HH:MM:SS`, timestamp UTC, timer durasi/cooldown | `chrono` (UTC & local formatting), `std::time::Instant` (monotonic) | `Instant` menjamin perhitungan cooldown/streak tidak terpengaruh perubahan jam sistem. |
| **`re` + `urllib.parse`** | Ekstraksi username dari URL TikTok | `url` crate (tanpa regex berat) | Parsing URL standar RFC 3986 jauh lebih aman dan ketat. |
| **`PyInstaller` + `version_info.txt`** | Build 1 file `.exe` Windows + icon + PE VersionInfo | `cargo build --release` + `build.rs` (`winresource`) + `strip = true`, `lto = true` | Menghasilkan `.exe` Windows murni tanpa bootloader ekstraksi sementara. |
| **`pytest` + `unittest.mock` + `flake8`** | Automated tests & linting | `cargo test`, `tokio::test`, `mockall` / manual trait mocks, `wiremock`, `tempfile`, `cargo clippy`, `cargo fmt` | Seluruh pengujian tetap zero-hardware dan deterministik di CI. |

---

## 4. Strategi Pengelolaan Error & Observabilitas di Rust

Di proyek Python, error sering ditangani dengan `try/except Exception` dan `print(...)`. Di Rust, kita menaikkan standar kualitas:
- **Library Crates (`iot-core`, `iot-esp32`, `iot-tiktok`, `iot-security`):** Gunakan **`thiserror`** untuk mendefinisikan enum error terstruktur (mis. `RelayValidationError`, `Esp32TransportError`, `TikTokProviderError`, `SignatureError`).
- **Application Crate (`iot-app`):** Gunakan **`anyhow`** (hanya di layer orkestrasi tertinggi) serta **`tracing` + `tracing-subscriber`** agar seluruh log dapat mengalir serentak ke UI Console dan (opsional) file log diagnostik.
- **Zero Panic Policy:** Larangan keras penggunaan `.unwrap()` / `.expect()` pada jalur runtime produksi (jaringan, serial, parser JSON/Protobuf, file I/O). Ditegakkan melalui lint `clippy::unwrap_used` pada crate inti.
