# 00 — Project Charter: Perombakan Framework ke Rust

| Atribut | Nilai |
|---|---|
| **Nama Produk (Edisi Klien)** | **Trinity Live Studio** — *by Trinity Entertainment Agency* (Rust Edition) |
| **Pemilik Hak Cipta & Arsitek Kode** | **Muh. Qhiran. N (QHIRAN Studio)** |
| **Proyek Referensi (Baseline)** | `D:\Qhiran\Projek\TiktokLive` (v2.0.0 — Python 3.10 + CustomTkinter + Arduino ESP32) |
| **Workspace Target** | `d:\Qhiran\Projek\TiktokLiveAppRustVersion` |
| **Fase Saat Ini** | Fase 0 — Analisis Sumber, Perancangan Arsitektur, Aset Branding & Rencana Migrasi |
| **Lisensi & Atribusi** | Custom Branded Client Build — Hak Cipta Kode Inti milik QHIRAN Studio ([08-BRANDING-IP-AND-LICENSING.md](08-BRANDING-IP-AND-LICENSING.md)) |

---

## 1. Latar Belakang & Tujuan Bisnis

**IoT TikTok LIVE Studio v2** telah berkembang menjadi aplikasi desktop no-code yang matang untuk menghubungkan event siaran langsung TikTok LIVE (*Like, Gift, Follow, Share, Comment*) ke hingga **16 channel aktuator/relay ESP32** secara real-time, lengkap dengan aturan koin/kombo, pelacak *gift streak*, database streamer SQLite, konfigurasi Wi-Fi via USB, *cut detection*, pembaruan library, serta verifikasi tanda tangan digital RSA-4096 + Authenticode.

Seiring pertumbuhan fitur, arsitektur berbasis **Python + CustomTkinter + PyInstaller** menghadapi beberapa keterbatasan struktural:
1. **Ukuran distribusi & waktu startup:** Bundle PyInstaller `--onefile` harus mengekstrak interpreter Python, Tcl/Tk, Pillow, dan library pihak ketiga ke folder sementara (`_MEIPASS`) setiap kali dibuka, menghasilkan ukuran `.exe` besar (~45–80 MB) dan waktu mulai yang lebih lambat.
2. **Model konkurensi & keselamatan memori:** Aplikasi saat ini harus menjembatani *main thread* Tkinter (single-threaded), `asyncio` event loop di thread terpisah untuk `TikTokLiveClient`, thread watchdog TCP, thread reader serial, serta polling `after(100ms)` melalui `queue.Queue`. Risiko *race condition*, *deadlock* lock manual, atau kebocoran thread meningkat seiring kompleksitas.
3. **Konsumsi sumber daya saat LIVE ramai:** Pada siaran dengan ratusan event Like/Gift per detik, pemrosesan Python + rendering widget `CTkTextbox` dapat membebani CPU/RAM streamer yang bersamaan menjalankan OBS Studio.
4. **Pemeliharaan skala besar:** Skema konfigurasi berbasis `dict` dinamis di Python rentan terhadap kesalahan tipe data saat runtime meskipun sudah dijaga oleh 185+ unit test.

**Tujuan Utama Perombakan ke Rust:**
Membangun ulang (*clean-room faithful clone & architectural upgrade*) seluruh aplikasi desktop **IoT TikTok LIVE Studio v2** menggunakan **Rust**, guna menghasilkan biner native Windows yang jauh lebih ringan, cepat, aman secara tipe & memori (*compile-time memory & concurrency safety*), hemat CPU/RAM untuk streamer, namun tetap mempertahankan **100% paritas fitur** dan **100% kompatibilitas** dengan perangkat keras ESP32 serta berkas data pengguna eksisting.

---

## 2. Prinsip Utama Perombakan

1. **Parity First, Enhance Second:** Seluruh fitur v2 pada proyek Python harus terpetakan dan memiliki verifikasi paritas 1-lawan-1 sebelum menambahkan fitur baru di luar cakupan.
2. **Protocol-Isolated TikTok Layer:** Karena library utama `TikTokLive` bersifat khusus Python dan protokol TikTok sering berubah, komponen TikTok LIVE wajib dikapsulasi di balik abstraksi *trait* agar dapat diganti, diuji dengan *mock*, atau diperbarui tanpa menyentuh core IoT maupun UI.
3. **Zero Hardware Breakage:** Firmware ESP32 `ArduinoTiktokLive v2.0.0` yang sudah berjalan di lapangan **tidak boleh rusak atau dipaksa berubah protokol**. Aplikasi Rust harus berbicara persis menggunakan spesifikasi mDNS, UDP 4210, TCP 4212, dan USB Serial 115200 bps yang sama.
4. **Seamless Data Migration:** Pengguna versi Python dapat langsung membuka aplikasi versi Rust dengan `config.json`, `streamers.db`, profil JSON ekspor/impor, dan sertifikat `qhiran_codesign.cer` yang kompatibel.
5. **Test-First & Zero-Hardware CI:** Seluruh logika bisnis (validasi GPIO, aturan pemicu, *gift streak*, *rate limiter*, parser serial/TCP, SQLite CRUD, verifikasi RSA-4096) wajib dapat diuji otomatis via `cargo test` tanpa memerlukan ESP32 fisik maupun koneksi internet ke TikTok.

---

## 3. Cakupan Proyek (Scope)

### 3.1 Termasuk dalam Cakupan (*In-Scope*)
- Seluruh 4 halaman utama aplikasi desktop:
  1. **Tab Home (`TikTok LIVE Monitor`)**: input/ekstraksi username & URL, Streamer DB (SQLite) + auto-deteksi LIVE paralel, koneksi ESP32 Wi-Fi (mDNS/UDP/TCP/IP manual), *TCP Heartbeat Cut Detection* & Auto-Reconnect, *Stop Darurat*, filter event, *Gift Streak Tracker*, *Rate Limiter*, KPI cards, dan console log berwarna.
  2. **Tab Aktuator (`Relay & Trigger Manager No-Code`)**: manajemen 2-lapisan — hingga 16 channel output GPIO aman + hingga 32 aturan pemicu/kombo (`EXACT`, `MIN`, `RANGE`, `MULTIPLE`, `GIFT_NAME`, target `SELECTED`/`ALL`), preset (*Interactive Chaos* 11 output + 14 aturan & *Starter* 2 output), Import/Export JSON profil, mode Gift Streak, *Event Simulator* (dry-run & fire hardware), sinkronisasi dua arah (USB/Wi-Fi), *Test Nyala*, *Stop Semua*, dan *Panduan Rangkaian*.
  3. **Tab Change WiFi (`USB Board Scanner & Serial Monitor`)**: pemindaian port USB + klasifikasi 14 VID/PID chip ESP32 + hot-plug watcher, dialog *Board Scanner* live, koneksi serial non-blocking + *USB Cut Detection* berlapis, ubah Wi-Fi (`CHANGE_WIFI`), *Scan Wi-Fi Sekitar* (`SCAN_WIFI`) + picker dialog, *Info Perangkat* (`GET_INFO`), `PING`, `RESTART`, dan Serial Monitor full-height dengan pilihan *Line Ending*.
  4. **Tab Pengaturan (`Settings, Updater & Digital Signature`)**: konfigurasi parameter protokol ESP32 & otomasi, manajemen pembaruan konektor TikTok LIVE (pengganti *hot-upgrade* versi Rust), ringkasan path sistem, serta dialog verifikasi **Tanda Tangan Digital** (Manifest RSA-4096 + Windows Authenticode PE).
- Shell aplikasi: Top Global Status Bar (logo + pill status ESP32 WiFi & USB), Bottom Navigation Bar 4 tab, Splash Screen animasi GIF (`image/splash.gif`) dengan fallback `image/logo.png`, serta *graceful shutdown* terpusat.
- Build & Packaging Windows: single executable `.exe` dengan embedded icon (`app-icon.ico`) dan PE `VS_VERSION_INFO`, skrip build & signing (`scripts/`), serta pipeline CI/CD GitHub Actions.
- Kompatibilitas & penyertaan salinan/referensi firmware `ArduinoTiktokLive v2.0.0` beserta static integrity test terhadap firmware tersebut.

### 3.2 Di Luar Cakupan Awal (*Out-of-Scope* untuk Release v1 Rust)
- Penulisan ulang firmware ESP32 dari Arduino C++ ke Embedded Rust (`esp-hal` / `esp-idf-hal`) — dicatat sebagai inisiatif terpisah (*Future Phase*) agar fokus dan stabilitas hardware tetap terjaga.
- Aplikasi mobile (Android/iOS) atau antarmuka web jarak jauh (*cloud relay*).
- Pembelian sertifikat CA komersial (arsitektur tetap disiapkan *drop-in ready* untuk `.pfx` CA komersial seperti versi Python).

---

## 4. Target Metrik Kualitas & Performa (Success Criteria)

| Dimensi | Baseline Python v2.0.0 | Target Rust Edition |
|---|---|---|
| **Paritas Fungsional** | 100% (Acuan) | **100%** seluruh fitur inti & protokol terverifikasi |
| **Kompatibilitas Firmware ESP32** | ArduinoTiktokLive v2.0.0 | **100% kompatibel** tanpa perlu flash ulang ESP32 |
| **Ukuran Executable Windows (`.exe`)** | ~45–80 MB (PyInstaller onefile) | **≤ 20 MB** (target ideal 8–16 MB untuk native GUI) |
| **Cold Startup Time (ke Splash/UI)** | ~2,5–5 detik (ekstraksi `_MEIPASS`) | **< 500 ms** (tanpa ekstraksi runtime) |
| **Pemakaian RAM Idle / LIVE** | ~90–160 MB | **< 45 MB** (native GUI) |
| **Latensi Event → Paket TCP ESP32** | ~10–30 ms (Python + queue 100ms UI) | **< 5 ms** (jalur backend async `tokio` langsung tanpa lewat UI loop) |
| **Automated Test Coverage (Core)** | 13 file pytest (~185+ test) | **100% paritas skenario test** di `cargo test` + 0 warning `cargo clippy` |
| **Verifikasi Keamanan** | RSA-4096 Manifest + PE Authenticode | **Identik & kompatibel** dengan sertifikat `qhiran_codesign.cer/.pfx` |

---

## 5. Pemangku Kepentingan & Pengambilan Keputusan

- **Product Owner / Author:** QHIRAN — menyetujui arah keputusan ADR (khususnya pilihan GUI framework di ADR-002 dan strategi konektor TikTok LIVE di ADR-001/ADR-003) sebelum fase penulisan kode dimulai.
- **Engineering / Implementation Team (AI + Developer):** mengeksekusi rencana migrasi secara bertahap dari Fase 1 hingga Fase 7 sesuai spesifikasi teknis pada dokumen `01` s/d `07`.
