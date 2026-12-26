# ADR-002: Pemilihan Framework GUI Desktop Rust

- **Status:** Disetujui — **`egui` / `eframe` (Pure Rust Minimalist Desktop UI)**
- **Tanggal:** 2026-12-25
- **Konteks Terkait:** [00-PROJECT-CHARTER.md](../00-PROJECT-CHARTER.md), [03-ARCHITECTURE-DESIGN.md](../03-ARCHITECTURE-DESIGN.md), [09-UI-UX-DESIGN-SYSTEM.md](../09-UI-UX-DESIGN-SYSTEM.md)

---

## 1. Konteks & Kebutuhan UI Proyek

Proyek **IoT TikTok LIVE Studio v2** membutuhkan antarmuka desktop Windows dengan karakteristik:
- Tema gelap studio profesional dengan aksen neon cyan (`#00F2EA`) & magenta (`#FF0050`).
- Layout multi-halaman persisten (Top Status Bar + 4 Tab + Bottom Navigation Bar).
- 2 panel terminal/log real-time berwarna (Tab Home & Serial Monitor) hingga 2.000 baris dengan auto-scroll tanpa lag saat puluhan event masuk per detik.
- Form CRUD dinamis (16 output + 32 aturan pemicu + checkbox target kombo) serta 5 dialog/popup interaktif (*Board Scanner*, *Event Simulator*, *Profile Tools*, *Wiring Guide*, *Digital Signature*).
- Splash screen animasi GIF (`image/splash.gif`) dengan fallback `logo.png`.
- Distribusi mudah berupa **1 file `.exe` Windows** yang cepat dibuka dan hemat RAM saat berjalan berdampingan dengan OBS Studio.

---

## 2. Perbandingan Opsi Framework GUI Rust

| Kriteria | Opsi A: **`egui` / `eframe`** *(Rekomendasi Pure Rust)* | Opsi B: **`Tauri v2`** *(Rekomendasi Web-Grade UI)* | Opsi C: **`iced`** | Opsi D: **`Slint`** |
|---|---|---|---|---|
| **Bahasa Utama** | **100% Rust** | Rust (Backend) + TS/HTML/CSS (Frontend) | 100% Rust | Rust + `.slint` DSL |
| **Ukuran `.exe` Windows** | **~10–16 MB** (single file murni) | ~8–15 MB (+ butuh WebView2 OS) | ~12–18 MB | ~10–15 MB |
| **Pemakaian RAM Idle** | **~25–45 MB** | ~80–140 MB (WebView2/Chromium process) | ~35–55 MB | ~25–40 MB |
| **Kecepatan Pengembangan Tooling & 5 Dialog** | **Sangat Cepat** (immediate mode, sedikit boilerplate) | Cepat (jika memakai React/Svelte + Tailwind) | Sedang (boilerplate Elm `Message` tinggi) | Sedang (belajar `.slint` DSL) |
| **Performa Log Real-Time 2.000 Baris** | **Sangat Tinggi** (`ScrollArea::show_rows` virtualized 60 FPS) | Tinggi (perlu virtual list JS) | Baik | Baik |
| **Animasi GIF & Styling Kustom** | Baik (`image` crate -> texture GPU; custom dark theme mudah) | **Terbaik** (CSS penuh, `<img>` GIF native) | Sedang | Sangat Baik |
| **Dependensi Runtime OS Windows** | **Nol** (GPU OpenGL/DX12/Vulkan atau fallback) | Memerlukan **Microsoft Edge WebView2** (sudah ada di Win 11 & sebagian besar Win 10) | Nol | Nol |
| **Lisensi** | MIT / Apache-2.0 | MIT / Apache-2.0 | MIT | GPLv3 atau Royalty-Free dengan syarat atribusi |

---

## 3. Analisis Rekomendasi

### Pilihan Utama yang Direkomendasikan: **Opsi A (`egui` / `eframe`)**
Alasan:
1. **100% Pure Rust** — sesuai penuh dengan tujuan user membangun kembali seluruh proyek dengan Rust tanpa memecah codebase ke Node.js/TypeScript/npm.
2. **RAM & CPU Paling Efisien** — krusial bagi streamer yang menjalankan OBS, game/kamera, dan kontroler ESP32 bersamaan.
3. **Single Portable `.exe` Tanpa Dependency Runtime** — identik dengan filosofi distribusi praktis `IoT Tiktok Live App v2.exe`.
4. **Cocok Sempurna untuk Dashboard IoT & Serial Monitor** — `egui` memang dirancang unggul untuk aplikasi kontrol real-time, inspector, dan terminal log berkecepatan tinggi.

### Alternatif Kuat jika Mengutamakan Estetika Web Modern: **Opsi B (`Tauri v2`)**
Dipilih **hanya jika** pemilik proyek menginginkan estetika UI ala aplikasi web modern (transisi CSS halus, tipografi/layout web kompleks) dan bersedia mengelola stack ganda (**Rust + TypeScript/Svelte/React**) serta ketergantungan WebView2.

---

## 4. Jaminan Isolasi Arsitektur

Apapun pilihan yang disetujui antara **Opsi A (`egui/eframe`)** atau **Opsi B (`Tauri v2`)**, **Fase 1 s/d Fase 4 (`iot-core`, `iot-esp32`, `iot-tiktok`, `iot-security`) 100% identik dan tidak terpengaruh sama sekali**, karena seluruh logika bisnis dan Tokio backend sepenuhnya terpisah dari `iot-app`.
