# 08 — Strategi Branding Klien, Hak Cipta & Lisensi Profesional

Dokumen ini mengatur tata kelola identitas visual (**Trinity Entertainment Agency**) sekaligus perlindungan hak kekayaan intelektual (*Intellectual Property*), kredit pengembang, dan tanda tangan kriptografi milik pembuat asli (**Muh. Qhiran. N / QHIRAN Studio**).

---

## 1. Verifikasi Ejaan Nama Klien (`Trinity Entertainment Agency`)

Sebelum mengubah aset dan kode, dilakukan pengecekan ejaan bahasa Inggris baku dan penelusuran internet/media sosial:

- **Validasi Ejaan:** **`Trinity Entertainment Agency`** adalah ejaan bahasa Inggris baku yang **100% benar** (`Trinity` — bukan *Triniti*; `Entertainment` — menggunakan huruf `n` sebelum `m`, bukan *Entertaiment*; `Agency` — baku).
- **Temuan Penelusuran Internet & Media Sosial:**
  - Di Indonesia, entitas musik & manajemen artis besar yang dikenal publik adalah **Trinity Optima Production** / **Trinity Entertainment Group** (dengan divisi *Trinity Artist Management / TAM*, akun resmi `@trinityoptima`).
  - Secara internasional juga terdapat entitas serupa seperti *Trinity Entertainment and Media* (UK), *Trinity Entertainment* (India), dan *Trinity Group* (Thailand).
  - Tidak ditemukan variasi ejaan non-baku yang menjadi standar khusus agensi TikTok LIVE; sehingga penulisan resmi yang dipakai pada seluruh aset UI dan splash screen adalah **`Trinity Entertainment Agency`**.
  - *(Rekomendasi bisnis: pastikan klien memang pemegang nama brand/divisi operasional `Trinity Entertainment Agency` agar tidak menimbulkan konflik merek dagang dengan entitas lain).*

---

## 2. Pemisahan Profesional: Brand Klien vs Hak Cipta Pengembang

Dalam rekayasa perangkat lunak komersial (*White-Label / Custom-Branded Software*), pembuat asli tidak perlu menaruh namanya di tengah splash screen untuk membuktikan kepemilikan. Cara yang jauh lebih elegan, diterima klien, dan jauh lebih kuat secara hukum & teknis adalah **Model Atribusi 4-Lapisan**:

| Lapisan | Apa yang Ditampilkan | Pihak yang Menonjol | Tujuan |
|---|---|---|---|
| **1. Front-Facing Brand (Splash Screen, App Icon, Window Title, Header)** | Logo prismatik **Trinity** baru + teks **`TRINITY ENTERTAINMENT AGENCY`** + subjudul **`LIVE INTERACTIVE STUDIO`** | **Klien** (100% profesional & sesuai konteks entertainment/live broadcast) | Memenuhi kebutuhan branding klien secara premium saat aplikasi dibuka atau tampil di layar studio/OBS. |
| **2. Subtle Engineering Credit (Bawah Splash & Footer Sidebar)** | Teks halus, minimalis, low-contrast: **`Engineered by QHIRAN`** (ukuran kecil 10–11 px di sudut bawah) | **Pengembang** (elegan, standar industri seperti *"Powered by..."*) | Menjaga pengakuan profesional tanpa mengganggu estetika brand klien. |
| **3. Dialog "About, License & Digital Signature" (Tab Pengaturan)** | Menampilkan jelas:<br>• **Licensed Edition For:** `Trinity Entertainment Agency`<br>• **Original Creator & Lead Architect:** `Muh. Qhiran. N (QHIRAN Studio)`<br>• **Copyright:** `© 2026 Muh. Qhiran. N (QHIRAN Studio)`<br>• **License Type:** Hak Penggunaan Klien (Custom Branded Build) — Hak Cipta Kode Inti tetap milik QHIRAN.<br>• **Verifikasi Kriptografi RSA-4096 + Authenticode.** | **Pengembang + Transparansi Lisensi Klien** | Bukti resmi kepemilikan cipta & lisensi penggunaan yang jelas jika suatu saat terjadi sengketa atau redistribusi tidak sah. |
| **4. Lapisan Kriptografi & Metadata Biner Windows (`.exe`)** | • **Windows PE `VS_VERSION_INFO`** (Properties → Details): `CompanyName: QHIRAN Studio`, `Author: Muh. Qhiran. N (QHIRAN)`, `LegalCopyright: Copyright (c) 2026 Muh. Qhiran. N (QHIRAN Studio)`, `ProductName: Trinity Live Studio (Engineered by QHIRAN)`.<br>• **Windows Authenticode PE + RSA-4096 Manifest:** Tetap ditandatangani secara kriptografi dengan Private Key `certs/qhiran_codesign.pfx` (`CN=QHIRAN, O=QHIRAN Studio`). | **Pengembang (Tidak Bisa Dipalsukan)** | Mengubah 1 byte saja pada `.exe` atau memalsukan nama pembuat di metadata langsung membatalkan tanda tangan kriptografi (`HashMismatch`). |

---

## 3. Rekomendasi Model Lisensi Klien

Karena proyek versi Python sebelumnya menggunakan `MIT License` terbuka, untuk versi Rust yang dibangun khusus untuk klien (**Trinity Entertainment Agency**), disarankan memisahkan dua ketentuan di file `LICENSE` & `NOTICE`:

1. **Kepemilikan Kode Sumber & Arsitektur Inti (*Core IP*):** Tetap menjadi hak cipta penuh **Muh. Qhiran. N (QHIRAN Studio)**. Klien menerima **lisensi penggunaan operasional (*Non-Exclusive Commercial Usage License*)** untuk menjalankan aplikasi pada perangkat studio miliknya, **tanpa** hak menjual ulang kode sumber atau menghapus tanda tangan digital & atribusi *About/License* milik pembuat.
2. **Kepemilikan Nama & Aset Merek Klien:** Nama **Trinity Entertainment Agency** adalah milik klien dan digunakan pada build ini khusus atas permintaan klien.

---

## 4. Identitas Visual Baru (`assets/`)

Penggantian penuh dari identitas lama (*chip mikrokontroler + petir + teks QHIRAN*) menjadi identitas baru yang kontekstual terhadap dunia **Live Broadcast Entertainment & Precision Studio Control**:

| Berkas Aset | Spesifikasi | Fungsi |
|---|---|---|
| `assets/logo.png` | 1024×1024 px PNG, mark prismatik **Trinity** (3 pita geometris membentuk siluet tombol Play/Live + busur sinyal minimalis di atas dasar obsidian `#0B0F17`, **tanpa teks** agar tajam di ukuran kecil). | Logo header sidebar, dialog About, & fallback splash. |
| `assets/app-icon.ico` | Multi-size Windows Icon (`16, 24, 32, 48, 64, 128, 256 px`) hasil render langsung dari `assets/logo.png`. | Ikon executable `.exe`, Taskbar Windows, Alt-Tab, dan Titlebar. |
| `assets/splash.gif` | 640×400 px, 25 FPS (~3,4 detik), animasi halus & minimalis: aurora ambient obsidian → emblem Trinity muncul (*scale & glow*) + gelombang pulse broadcast → tipografi bersih **`TRINITY ENTERTAINMENT AGENCY`** + **`LIVE INTERACTIVE STUDIO`** → progress bar tipis elegan → kredit halus bawah **`Engineered by QHIRAN · Rust Edition`**. | Animasi pembuka saat aplikasi diluncurkan (mudah diganti tanpa recompile jika klien mengganti file eksternal). |
