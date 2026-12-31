# 09 — Sistem Desain UI/UX Minimalis & Elegan (Desktop Native Rust)

Dokumen ini menetapkan rancangan antarmuka baru untuk **Trinity Live Studio (Engineered by QHIRAN)** yang bertransformasi dari gaya *dashboard ramai dengan Bottom Nav Bar ala mobile* (versi Python CustomTkinter) menjadi **aplikasi desktop profesional yang minimalis, lega, cepat, dan mudah dipindai mata** layaknya standar aplikasi desktop modern (*Linear*, *OBS Studio*, *Raycast*, *VS Code*).

---

## 1. Keputusan Framework UI Final

Sesuai mandat untuk memprioritaskan **kinerja efisien, ringan, cepat, sekaligus tampilan elegan** serta **100% Pure Rust** (lihat [ADR-002](adr/ADR-002-desktop-gui-framework.md)):
- **Framework Dipilih:** **`egui` / `eframe` (Pure Rust + GPU `wgpu`/Glow)** dengan custom minimalist dark theme.
- **Tipografi Ter-embed:** Font modern sans-serif (**Inter / Plus Jakarta Sans**) untuk UI + monospace tajam (**JetBrains Mono**) untuk Console Log & Serial Monitor, di-embed langsung ke biner agar tampilan 100% konsisten di seluruh PC Windows.
- **Ikon Vektor Bersih:** Menggunakan ikon monokrom/line-art bersih (SVG/icon font seperti *Lucide/Phosphor*) alih-alih emoji warna-warni OS yang bentuknya tidak seragam antar versi Windows.

---

## 2. Prinsip Desain Minimalis (Perbaikan dari Versi Lama)

| Masalah di UI Lama (Python v2) | Solusi di UI Baru (Rust Minimalis) |
|---|---|
| *Bottom Navigation Bar* bergaya HP di bagian bawah menyita ruang vertikal. | **Left Navigation Sidebar ramping (210 px)** bergaya aplikasi desktop standar, dengan indikator aktif vertikal halus di sisi kiri. |
| Header terlalu tinggi + 2 pill besar + terlalu banyak border kotak bersarang (*nested boxes*). | **Layout Flat & Tenang:** Hierarki permukaan cukup 3 tingkat (*Canvas → Surface → Elevated*), batas garis tipis `1 px` beropasitas rendah, ruang kosong (*whitespace*) lega. |
| Hampir semua tombol berwarna terang mencolok (biru, hijau, cyan, merah, kuning) bersamaan. | **Aturan 1 Aksi Primer:** Hanya **1 tombol primer** berwarna aksen per panel (mis. `Mulai LIVE` atau `Simpan & Sinkron`); tombol sekunder memakai gaya netral *ghost/subtle*. |
| Input URL TikTok sangat panjang menumpuk dengan 4 tombol di satu baris. | **Bar Koneksi Terstruktur:** Input bersih dengan tombol terintegrasi + akses cepat daftar Streamer DB yang ringkas. |
| Jalur koneksi ESP32 terpecah (Wi-Fi di Home, USB di Change WiFi) sehingga membingungkan saat LIVE. | **Indikator Transport Terpadu di Sidebar** (`USB Direct · COM3` / `Wi-Fi · 192.168.1.50` / `Hybrid Active`) + 1 klik **Stop Darurat** yang selalu mudah dijangkau. |

---

## 3. Palet Warna, Tekstur & Hybrid Light/Dark Mode

Diselaraskan penuh dengan identitas logo resmi klien (**Trinity Rise Agency**) berlatar putih-emas melalui sistem tema **Hybrid Light/Dark** (default **Mode Terang: Ivory Atelier & Champagne Gold**, dengan sakelar 1-klik ke **Mode Gelap: Obsidian Velvet & Champagne Gold** di header atas dan halaman Pengaturan, tersimpan persisten di `config.json`):

- **Tekstur & Pencahayaan:** Tekstur mikro-grain linen/karbon `128×128` seamless GPU-tiled + pendaran radial Gaussian murni `256×256` (bebas cincin lingkaran tegas) + font natif Windows (`Segoe UI` + `Consolas`) bebas kotak kosong (`□`).
- **Notifikasi Popup Melayang (*Floating Overlay Toast*):** Dirender di lapisan `Order::Foreground` (pojok kanan atas di bawah header) dengan bayangan lembut, bilah aksen vertikal 4 px, tombol tutup vektor `×`, dan bilah hitung mundur — tidak pernah menggeser tata letak layar utama.

| Token | Mode Terang (*Ivory Atelier*, Default) | Mode Gelap (*Obsidian Velvet*) | Kegunaan |
|---|---|---|---|
| `bg_canvas` | `#F6F3EC` | `#0D0C0A` | Latar belakang utama window & splash screen |
| `bg_sidebar` / `bg_header` | `#FFFFFF` / `#FFFEFB` | `#12100E` | Panel navigasi kiri & top header |
| `bg_surface` | `#FFFFFF` | `#181512` | Kartu konten utama (elevasi bayangan lembut + kilau tepi atas `1 px`) |
| `bg_surface_hi` | `#FAF6EE` | `#1F1B16` | Kartu ringkas transport & daftar item |
| `bg_elevated` | `#F3EEE3` | `#221E19` | Kontrol sekunder, dropdown, tombol halus |
| `bg_terminal` | `#161411` | `#090807` | Konsol log aktivitas & Serial Monitor (gelap pekat di kedua mode agar warna log selalu tajam) |
| `border_subtle` | `#E3DBCD` | `#2B251E` | Garis pemisah tipis `1 px` |
| `border_gold_soft` | `#CFB47A` | `#52442D` | Garis tepi aksen emas (item aktif, dialog, hover) |
| `border_focus` | `#A6823B` | `#C9AC74` | Border input & kontrol saat fokus |
| `text_primary` | `#211C16` | `#F6F1E7` | Teks utama & judul |
| `text_secondary` | `#5E5548` | `#B7AD9B` | Subjudul & metadata |
| `text_muted` | `#8A7F6E` | `#7D7466` | Label kecil, timestamp, kredit halus |
| `brand_gold` / `brand_gold_btn` | `#AE8940` / `#B38D42` | `#DFC388` | Aksen primer identitas Trinity Rise & tombol primer |
| `brand_rose` | `#CC2F43` | `#E5485B` | Aksen sekunder rubi hangat (LIVE indicator, Gift/Kombo badge) |
| `status_ok` | `#148C60` | `#2CC28B` | Status tersambung / valid (Emerald Jade) |
| `status_warn` | `#B8790D` | `#EAB348` | Status menghubungkan / peringatan (Amber Gold) |
| `status_err` | `#C8313D` | `#DC4650` | Status terputus / Stop Darurat (Studio Crimson) |

---

## 4. Tata Letak Shell Aplikasi Desktop (1140×680 Default, Min 900×580)

```text
+---------------------------------------------------------------------------------------------------+
|  [Logo] TRINITY                  |  Live Monitor                            [● USB Direct: COM3]  |
|  ENTERTAINMENT AGENCY            |  Pantau siaran & teruskan ke aktuator    [■ Stop Darurat]      |
|  ------------------------------- |----------------------------------------------------------------|
|                                  |                                                                |
|  >  Live Monitor                 |  [ @username / pilih dari DB ▼ ]  [Cek LIVE]  [▶ Mulai LIVE]   |
|     Aktuator & Kombo             |                                                                |
|     Perangkat ESP32              |  +--------------+ +--------------+ +------------+ +----------+ |
|     Pengaturan                   |  | STATUS LIVE  | | TRANSPORT    | | AKTIVITAS  | | TERKIRIM | |
|                                  |  | Standby      | | USB · 1.2 ms | | 0          | | 0        | |
|                                  |  +--------------+ +--------------+ +------------+ +----------+ |
|                                  |                                                                |
|                                  |  +------------------------+ +--------------------------------+ |
|                                  |  | Akun Streamer (DB)     | | Aktivitas LIVE & Log Real-Time | |
|                                  |  |  ★ @host_utama    [>]  | | [Auto-scroll]       [Bersihkan]| |
|                                  |  |  • @host_kedua    [>]  | |--------------------------------| |
|                                  |  |  [+ Tambah] [Scan DB]  | | 19:21:02 [INFO] Studio siap.   | |
|                                  |  |------------------------| | 19:21:05 [USB ] ESP32 COM3 OK  | |
|  ------------------------------- |  | Filter Event Aktif     | | 19:21:14 [GIFT] Rose x5 -> V4  | |
|  TRANSPORT ESP32                 |  |  [x] Like   [x] Gift   | |                                | |
|  ● USB Direct (COM3)             |  |  [x] Follow [x] Share  | |                                | |
|  ○ Wi-Fi: Standby (OFF)          |  |  [ ] Komentar          | |                                | |
|                                  |  |  11 output · 14 aturan | |                                | |
|  Engineered by QHIRAN · v3.0     |  +------------------------+ +--------------------------------+ |
+---------------------------------------------------------------------------------------------------+
```

---

## 5. Rincian 4 Halaman Utama (Desktop-First Ergonomics)

1. **Halaman 1 — `Live Monitor` (Default):**
   - Bar aksi tunggal yang bersih: Combo/Input `@username` terintegrasi dengan DB, `Cek LIVE`, dan 1 tombol primer `▶ Mulai LIVE` (berubah menjadi `■ Berhenti` saat aktif).
   - 4 Metrik ringkas satu baris dengan indikator latensi transport (`USB · 1.2 ms` atau `Wi-Fi · -52 dBm`).
   - Kolom kiri ramping: Daftar akun DB (klik untuk pilih, tombol `Scan LIVE` paralel) + Filter 5 event.
   - Kolom kanan luas (*virtualized* `ScrollArea::show_rows`): Log berwarna real-time hingga 2.000 baris pada 60 FPS tanpa freeze.
2. **Halaman 2 — `Aktuator & Kombo` (No-Code 2-Lapisan):**
   - Header aksi bersih: Segmented switch `Output & Pin (0/16)` | `Aturan & Kombo (0/32)`, tombol sekunder `Simulasi`, `Profil & Preset`, `Baca ESP32`, dan 1 tombol primer `↑ Simpan & Sinkron`.
   - Split 60/40: Daftar kartu minimalis di kiri (pin badge, toggle aktif, tombol cepat `Test`, `Edit`, `Hapus`) + panel inspektor edit rapi di kanan.
   - Dialog bersih untuk `EventSimulator`, `ProfileTools` (Preset *Interactive Chaos* / *Starter*, Export/Import JSON, Mode *Gift Streak*), dan `Panduan Rangkaian`.
3. **Halaman 3 — `Perangkat ESP32` (Evolusi dari *Change WiFi*):**
   - **Pemilih Mode Koneksi ESP32 (Baru — sesuai ADR-005):** Pilihan elegan 3 mode: **`USB Wired Direct (Rekomendasi · Wi-Fi OFF)`**, **`Wi-Fi Wireless`**, atau **`Hybrid Auto-Failover`**.
   - Split 45/55: Kiri berisi USB Board Selector + `Scan Board` popup, Konfigurasi Wi-Fi (`CHANGE_WIFI` + `SCAN_WIFI` picker) & Ringkasan Telemetri Chip/Heap/Firmware; Kanan berisi **Serial Monitor Full-Height** berwarna + input + 4 pilihan *Line Ending* (`NL`, `CR`, `NL+CR`, `None`).
4. **Halaman 4 — `Pengaturan`:**
   - 3 Bagian terstruktur dalam layout 2 kolom bersih:
     - **Kiri:** Parameter Protokol ESP32 (`Device ID`, `Auth Key`, `mDNS`, port, heartbeat, auto-reconnect, otomasi startup) + pilihan **Provider TikTok LIVE** (`Native Webcast / EulerStream` + kolom opsional *EulerStream API Key*, atau `Zero-Sign-Server Adapter`).
     - **Kanan Atas:** Panel **Pembaruan Konektor TikTok LIVE** (versi aktif, status, progress bar, `Cek Pembaruan`, `Upgrade Konektor`, `Reset Bawaan`).
     - **Kanan Bawah:** Kartu **Tentang Aplikasi, Lisensi & Keaslian** menampilkan lisensi *Trinity Entertainment Agency*, atribusi pencipta *Muh. Qhiran. N (QHIRAN Studio)*, path penyimpanan, dan tombol **`Verifikasi Tanda Tangan Digital`** (RSA-4096 + Authenticode).

---

## 6. Spesifikasi Splash Screen Baru (`assets/splash.gif`)

- **Durasi & Kesan:** ~3,4 detik (minimal 1,8s agar langsung masuk aplikasi begitu backend siap — jauh lebih responsif dari versi Python yang butuh 6 detik ekstraksi PyInstaller dulu sebelum splash muncul!).
- **Komposisi Visual:**
  1. **0,0s – 0,8s:** Fade-in halus emblem emas **Trinity Rise** (transparan tanpa kotak putih) di atas latar bertekstur *Obsidian Velvet* (`#0D0C0A`) dengan pendaran studio emas sampanye hangat dan cincin orbital tipis.
  2. **0,8s – 1,8s:** Sapuan kilau metalik diagonal (*gold specular shimmer*) melintasi emblem disertai cincin denyut lembut; teks **`TRINITY RISE`** + **`AGENCY`** muncul dengan animasi slide-up & fade-in yang presisi, disusul garis emas halus dan subjudul **`LIVE INTERACTIVE STUDIO`**.
  3. **1,8s – 3,1s:** Progress bar ultra-tipis (tinggi 3 px, gradasi emas perunggu → sampanye bercahaya) melaju mulus dengan status `INITIALIZING STUDIO ENGINE` → `PREPARING HARDWARE BRIDGE` → `READY FOR BROADCAST`.
  4. **Kredit Bawah:** Teks kecil dan rapi **`Engineered by QHIRAN · Rust Edition`** selalu tampil elegan di bagian footer splash.
