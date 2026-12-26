# ADR-001: Strategi Pengganti Library Khusus Python `TikTokLive` di Rust

- **Status:** Disetujui (100% Pure Rust — Tanpa Runtime Python)
- **Tanggal:** 2026-12-25
- **Konteks Terkait:** [02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md](../02-PYTHON-TO-RUST-DEPENDENCY-MATRIX.md), [ADR-003](ADR-003-hot-upgrade-in-rust.md)

> **Klarifikasi Penting:** Pendekatan ini **100% Pure Rust** — **BUKAN** membungkus library Python `TikTokLive` di dalam Rust (tidak memakai PyO3, tidak membutuhkan Python terinstal, dan tidak mem-bundle interpreter Python). Rust berkomunikasi langsung ke protokol jaringan HTTP/WebSocket/Protobuf yang sama dengan menggunakan crate native Rust (`reqwest`, `tokio-tungstenite`, `flate2`, `prost`).

---

## 1. Konteks & Permasalahan

Pada proyek sumber (`D:\Qhiran\Projek\TiktokLive`), seluruh pembacaan status LIVE dan streaming event bergantung pada ekosistem Python **`TikTokLive v7.0.1`** (`TikTokLiveProto v0.2.2`, `EulerApiSdk v0.1.0`, `betterproto2`, `httpx`, `websockets`). Protokol TikTok LIVE tidak resmi, menggunakan WebSocket biner berenkapsulasi Protobuf + kompresi Gzip, serta memerlukan mekanisme penandatanganan/cookie sesi agar tidak diblokir.

Di ekosistem Rust, crate pihak ketiga untuk TikTok LIVE (`piratetok-live-rs`, `tiktok_live_connector_rust`, `tiktoklive`) memiliki komunitas yang lebih kecil dibandingkan `TikTokLive` (Python) dan `tiktok-live-connector` (Node.js), sehingga mengikat seluruh aplikasi langsung ke satu crate pihak ketiga saja sangat berisiko.

---

## 2. Opsi yang Dipertimbangkan

### Opsi A — Bergantung Langsung ke Satu Crate Komunitas (`piratetok-live-rs` / `tiktok_live_connector_rust`)
- **Pro:** Cepat dipasang di awal.
- **Kontra:** Jika maintainer crate terlambat memperbarui saat TikTok mengubah endpoint/protobuf, seluruh aplikasi kita lumpuh dan kita tidak punya kendali langsung.

### Opsi B — Membangun Native Rust Webcast Engine Minimal + Abstraksi Trait Multi-Provider *(DIREKOMENDASIKAN)*
- **Konsep:**
  1. Definisikan trait internal `TikTokLiveProvider` dengan enum event minimal (`Connected`, `Comment`, `Like`, `Gift`, `Follow`, `Share`, `StreamEnded`, `Disconnected`).
  2. Bangun **`NativeWebcastProvider`** dalam Rust murni (`reqwest` + `tokio-tungstenite` + `flate2` + `prost`) yang mereplikasi secara persis alur `TikTokLive v7.0.1` yang sudah kita audit:
     - `is_live()` & `room_id`: `/api-live/user/room/` + HTML `SIGI_STATE` + `/webcast/room/check_alive/`.
     - Handshake WS: EulerStream API (`https://api.eulerstream.com`, mendukung anonymous & opsional `X-Api-Key`) → `X-Set-TT-Cookie` + `ProtoMessageFetchResult`.
     - Webcast WS: `echo-protocol`, `compress=gzip`, `im_enter_room`, `hb` loop 5–10s, `ack` frame, disable WS ping timeout.
     - Protobuf minimal: **hanya 8 struct inti** (`WebcastPushFrame`, `PushHeader`, `ProtoMessageFetchResult`, `BaseProtoMessage`, `WebcastImEnterRoomMessage`, `HeartBeatMessage`, plus `WebcastChatMessage`, `WebcastLikeMessage`, `WebcastGiftMessage`, `WebcastSocialMessage`).
  3. Tambahkan **`PirateTokProvider`** (opsional di balik feature flag Cargo `provider-piratetok`) sebagai provider kedua *zero-signing-server* bila EulerStream mengalami rate limit.
- **Pro:** 100% kendali kode, bebas ketergantungan Python, imun terhadap perubahan schema 50+ event TikTok yang tidak kita pakai, mudah diuji via `wiremock`, dan fleksibel berpindah provider.
- **Kontra:** Memerlukan pengujian PoC awal di Fase 1 untuk memastikan field wire Protobuf `WebcastGiftMessage` (`diamond_count`, `repeat_count`, `repeat_end`, `group_id`) dan `WebcastSocialMessage` (Follow vs Share) akurat 100%.

### Opsi C — Menggunakan Python Sidecar (`TikTokLive` asli via subprocess/PyO3)
- **Pro:** Kompatibilitas langsung dengan `TikTokLive` PyPI.
- **Kontra:** Menghancurkan manfaat utama migrasi ke Rust (wajib menyertakan/memasang runtime Python ~40–60 MB, startup lambat, kompleksitas distribusi tinggi). Hanya cocok sebagai *escape hatch* opsional jika pengguna secara sadar mengaktifkan mode eksternal.

---

## 3. Keputusan yang Diusulkan

Memilih **Opsi B (Trait `TikTokLiveProvider` + `NativeWebcastProvider` sebagai Utama + `PirateTokProvider` sebagai Alternatif Opsional)**, dengan kewajiban lolos **PoC Gate Fase 1** terhadap siaran LIVE TikTok nyata sebelum masuk ke pembangunan UI penuh.

## 4. Konsekuensi
- Memerlukan pemeliharaan ringan atas 8 struct Protobuf inti jika TikTok melakukan perubahan besar.
- Risiko pemeliharaan dimitigasi lebih lanjut melalui eksternalisasi `protocol_config.json` dan arsitektur pembaruan konektor di [ADR-003](ADR-003-hot-upgrade-in-rust.md).
