# ADR-003: Redesain Fitur Hot-Upgrade `TikTokLive` pada Biner Native Rust

- **Status:** Disetujui — Opsi B + Zero-Touch Scheduled GitHub Actions Auto-Bot (Klien 100% Mandiri)
- **Tanggal:** 2026-12-25
- **Konteks Terkait:** `utils/library_updater.py` (Proyek Sumber), [ADR-001](ADR-001-tiktok-live-rust-strategy.md)

---

## 1. Konteks & Perbedaan Fundamental Python vs Rust

Pada proyek Python, fitur unggulan **`utils/library_updater.py`** memungkinkan pengguna memperbarui `TikTokLive` langsung dari dalam `.exe` PyInstaller tanpa build ulang aplikasi:
- Memasang `ExternalLibFinder` di `sys.meta_path[0]`.
- Mengunduh `.whl` (bytecode/source Python) dari PyPI, memverifikasi SHA-256, mengekstrak ke `%APPDATA%\IoTTikTokLive\libs`, lalu menjalankan `hot_reload()` pada `sys.modules`.

**Realitas Teknis di Rust:**  
Rust dikompilasi *Ahead-of-Time (AOT)* menjadi kode mesin native Windows (`.exe`). Tidak ada interpreter, tidak ada `sys.meta_path`, dan tidak ada paket `.whl` yang dapat di-import secara dinamis di memori proses yang sama secara aman lintas versi ABI Rust (Rust tidak memiliki ABI dinamis `.dll` yang stabil).

---

## 2. Opsi Pengganti di Ekosistem Rust

### Opsi A — Full App Self-Updater Saja (Update Seluruh `.exe`)
- Aplikasi memeriksa GitHub Releases, mengunduh `.exe` baru, memverifikasi SHA-256 + tanda tangan RSA-4096, lalu mengganti executable saat restart.
- **Kelebihan:** Sangat sederhana, tidak perlu IPC antar proses.
- **Kekurangan:** Pengguna harus menutup & restart aplikasi utama saat ada patch kecil protokol TikTok.

### Opsi B — Arsitektur Hibrida 2-Lapis: Dynamic `protocol_config.json` + Sidecar Connector Binary (`iot-connector-bin`) *(DIREKOMENDASIKAN)*
- **Lapis 1 — Hot-Reload `protocol_config.json` (Tanpa Restart, Instan):**
  - Parameter protokol yang paling sering berubah (URL TikTok/EulerStream, daftar *User-Agent / Device Presets*, parameter query WS `version_code`, header, interval heartbeat WS) tidak di-hardcode mati, melainkan dapat ditimpa oleh `%APPDATA%\IoTTikTokLive\protocol_config.json` yang diverifikasi tanda tangan **RSA-4096** milik QHIRAN.
- **Lapis 2 — Hot-Upgrade Sidecar Binary `tiktok-connector.exe` (~3–5 MB, Tanpa Restart GUI Utama):**
  - Konektor `iot-tiktok` juga dikompilasi sebagai binary kecil mandiri (`iot-connector-bin`) yang berkomunikasi dengan GUI utama lewat **NDJSON over stdin/stdout** (stabil 100%, bebas masalah ABI Rust).
  - Biner bawaan disimpan di folder aplikasi (atau diekstrak sekali), sedangkan versi hasil upgrade disimpan di `%APPDATA%\IoTTikTokLive\connectors\active\tiktok-connector.exe` beserta `backup\` dan `connector_manifest.json`.
  - Saat pengguna menekan **Upgrade Sekarang** di tab Pengaturan:
    1. Periksa manifest rilis resmi (GitHub Releases JSON API).
    2. Unduh binary konektor baru, verifikasi **SHA-256** DAN **tanda tangan RSA-4096** menggunakan `certs/qhiran_codesign.cer` (jauh lebih aman daripada hanya cek SHA-256 PyPI!).
    3. Lakukan *atomic swap* ke `connectors/active/` dengan menyimpan versi lama di `connectors/backup/`.
    4. Jalankan uji smoke-test (`tiktok-connector.exe --self-check`) → jika gagal, **rollback otomatis**!
    5. Tombol **Reset Bawaan** menghapus override dan kembali ke konektor bawaan aplikasi.

### Opsi C — Plugin WebAssembly (WASM) untuk Konektor
- **Kekurangan:** Dukungan socket TLS/WebSocket penuh di dalam WASI masih menambah kompleksitas besar dibanding binary sidecar native, dan ukuran/kinerja tidak lebih baik untuk aplikasi desktop Windows.

---

## 3. Keputusan yang Diusulkan

Memilih **Opsi B (Hibrida: `protocol_config.json` + Sidecar Connector `iot-connector-bin` bertanda tangan RSA-4096)** — dengan catatan pada **Fase 1–5 awal**, `iot-tiktok` dapat dijalankan *in-process* terlebih dahulu agar pengembangan cepat, lalu diaktifkan mode sidecar IPC lewat trait `TikTokLiveProvider` yang sama di Fase 4/6 tanpa mengubah 1 baris pun kode GUI maupun `iot-core`.

## 4. Alur Otomasi Terhubung ke GitHub (Pengganti PyPI Auto-Publish)

Pada versi Python, pembuat `TikTokLive` menerbitkan `.whl` ke PyPI langsung dari GitHub mereka. Karena Rust dikompilasi *Ahead-of-Time* (crate di `crates.io` / GitHub berupa source `.rs`, bukan biner siap pakai di PC klien tanpa `cargo`), maka alur pembaruan di Rust dihubungkan langsung ke **GitHub Releases repositori ini** lewat GitHub Actions otomatis:

```mermaid
flowchart LR
    UP["Perubahan Protokol TikTok /\nUpdate Crate Upstream"]
    REPO["GitHub Repo Anda\n(protocol_config.json / iot-connector-bin)"]
    GHA["GitHub Actions\n(Build, Test & Sign RSA-4096\n~3 menit otomatis)"]
    REL["GitHub Releases\n(connector.exe ~4MB +\nprotocol_config.json + .sig)"]
    APP["Aplikasi Klien di Windows\n(1-Klik Cek & Upgrade di Pengaturan\nTanpa Restart GUI / Tanpa Install Ulang)"]

    UP --> REPO --> GHA --> REL --> APP
```

### Perbandingan Jujur: Python PyPI vs Rust GitHub-Connected Sidecar

| Aspek | Versi Python (`PyPI .whl`) | Versi Rust (`GitHub Releases Sidecar + Config`) |
|---|---|---|
| **Pengalaman Pengguna (1-Klik Upgrade Tanpa Install Ulang)** | Ya (via tab Pengaturan) | **Ya — identik 100%** (via tab Pengaturan, tanpa restart GUI) |
| **Perlu Compiler / Python di PC Klien?** | Tidak | **Tidak** |
| **Perubahan Kecil (URL / Header / UA / `version_code`)** | Menunggu rilis `.whl` upstream | **Instan** via `protocol_config.json` dari GitHub (tanpa kompilasi) |
| **Perubahan Besar (Protobuf / Handshake)** | Menunggu maintainer `TikTokLive` push ke PyPI | Push/klik *Run Workflow* di GitHub Actions → rilis `trinity-tiktok-connector.exe` (~4 MB) otomatis dalam ~3 menit |
| **Risiko *Breaking Change* Mendadak** | Tinggi (update upstream langsung masuk tanpa tes di app Anda) | **Sangat Rendah** (lulus CI test Anda dahulu sebelum rilis) |
| **Keamanan *Supply-Chain*** | Hanya cek SHA-256 PyPI | **SHA-256 + Tanda Tangan Kriptografi RSA-4096 milik QHIRAN** |

---

## 5. Keuntungan Keamanan Tambahan
Dibandingkan PyPI `.whl` di Python (di mana perubahan upstream tak terduga dapat langsung masuk), mekanisme sidecar Rust ini hanya menerima pembaruan yang **ditandatangani oleh Private Key RSA-4096 milik QHIRAN**, sehingga melindungi pengguna dari *supply-chain attack*.
