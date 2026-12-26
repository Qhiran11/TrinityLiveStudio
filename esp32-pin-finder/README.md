# ESP32 Pin Finder — Interactive Relay Discovery Studio

Alat pendukung **mandiri (*standalone*)** untuk menguji pin GPIO ESP32 secara interaktif langsung dari gambar papan ESP32 (berbasis desain Figma SVG 38-pin) guna mengetahui pin mana saja yang terhubung ke modul relay pada perangkat klien, sekaligus mencatat hasilnya dalam bilah output **plain text** siap salin.

> **Catatan Isolasi Proyek:** Folder `esp32-pin-finder/` ini berdiri sendiri dan **tidak terhubung langsung** dengan workspace Rust utama (`crates/`). Aman untuk di-commit dan di-push ke GitHub bersama repositori utama.

---

## Fitur Utama

1. **Tampilan Papan ESP32 Interaktif (1:1 Figma SVG):**
   - Seluruh 38 pin (sisi kiri & kanan) dapat diklik langsung pada *solder pad* maupun label sampingnya.
   - **19 Pin Output Aman** (`GPIO 2, 4, 5, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 25, 26, 27, 32, 33`) siap diklik untuk memicu pulsa/toggle relay secara instan.
   - Pin berbahaya/non-output (`3V3`, `5V`, `GND`, `EN`, `VP/36`, `VN/39`, `34`, `35`, `SD0-SD3`, `CLK`, `CMD`, `TXD`, `RXD`, `0`) otomatis dilindungi agar ESP32 tidak *crash* atau memutus USB Serial.
2. **Mode Uji Lengkap & Aman:**
   - **Active-LOW** (default modul relay optocoupler biru) dan **Active-HIGH** (SSR / MOSFET / LED).
   - Mode **Pulse (Sekejap)** otomatis mati sendiri (50–15000 ms) atau **Toggle (ON/OFF Manual)**.
   - **Auto-Scan 19 Pin Aman** berurutan dengan tombol Jeda / Loncat / Berhenti.
   - Tombol darurat **`⏹ ALL OFF`** (shortcut `Esc`) dan **`Release Hi-Z`** (kembalikan semua pin ke `INPUT`).
3. **Pencatatan Manual + Bilah Output Plain Text Siap Salin:**
   - Anda sendiri yang memverifikasi secara visual/audio apakah ada relay yang berbunyi pada pin yang diklik, lalu klik **`✓ Ada Relay`** (isi Channel, Nama Perangkat, Catatan) atau **`✕ Kosong`**.
   - Bilah **Output Plain Text** selalu sinkron otomatis (dan tetap bisa diedit manual) dalam 4 pilihan format: **Ringkas**, **CSV**, **Arduino `#define`**, dan **JSON**, lengkap dengan tombol **`📋 Salin Plain Text`** dan **`⬇ Unduh`**.
   - Catatan tersimpan otomatis di `localStorage` browser agar tidak hilang saat halaman di-refresh.
4. **3 Mode Koneksi Tanpa Ribet:**
   - **USB Bridge (Python `server.py` + `pyserial`)** — mendeteksi port COM ESP32 otomatis dan berjalan di semua browser (Chrome, Edge, Firefox, Brave).
   - **Web Serial API** — koneksi USB langsung dari Chrome/Edge bahkan tanpa `pyserial`.
   - **Mode Simulasi** — langsung menguji seluruh alur UI & pencatatan tanpa perlu mencolok ESP32.

---

## Struktur Folder

```text
esp32-pin-finder/
├── start.bat                                   # Launcher 1-klik Windows (buka server + browser)
├── server.py                                   # Server lokal HTTP + jembatan USB Serial (Python 3)
├── requirements.txt                            # Dependensi opsional (pyserial)
├── firmware/
│   └── esp32_pin_finder/
│       └── esp32_pin_finder.ino                # Firmware Arduino standalone (nol library eksternal)
└── web/
    ├── index.html                              # Layout UI & desain Figma SVG ESP32
    ├── styles.css                              # Tema gelap Obsidian Hardware Studio
    └── app.js                                  # Logika komunikasi serial, interaksi board & output
```

---

## Cara Menggunakan

### Langkah 1 — Upload Firmware ke ESP32
1. Buka file [`firmware/esp32_pin_finder/esp32_pin_finder.ino`](firmware/esp32_pin_finder/esp32_pin_finder.ino) di **Arduino IDE**.
2. Tidak perlu install library tambahan (nol dependensi eksternal — cukup *Board Package ESP32* standar).
3. Pilih board ESP32 yang dipakai (**ESP32 Dev Module** untuk papan 38-pin pada desain SVG; firmware juga otomatis menyesuaikan whitelist jika dikompilasi untuk **ESP32-S3**), pilih port COM, lalu klik **Upload**.
4. Tutup *Serial Monitor* Arduino IDE setelah selesai upload agar port COM tidak terkunci.

### Langkah 2 — Jalankan UI Interaktif
- **Cara termudah (Windows):** Klik ganda [`start.bat`](start.bat). Browser akan otomatis terbuka di `http://127.0.0.1:8765`.
- **Lewat Terminal:**
  ```powershell
  cd esp32-pin-finder
  python server.py
  ```
- *(Opsional)* Jika `pyserial` belum terpasang dan ingin menggunakan mode **USB Bridge**:
  ```powershell
  pip install -r requirements.txt
  ```
  *(Tanpa `pyserial`, Anda tetap bisa langsung klik tab **Web Serial** di Chrome/Edge.)*

### Langkah 3 — Cari & Catat Pasangan Pin Relay
1. Pilih port COM ESP32 di bar atas lalu klik **Hubungkan** (atau pilih tab **Simulasi** untuk mencoba tanpa hardware).
2. Pastikan **Logika Modul Relay** sesuai (kebanyakan modul relay 4/8/16 channel memakai **Active-LOW**).
3. Klik salah satu dari 19 pin aman di gambar ESP32 (atau jalankan **Auto-Scan**).
4. Perhatikan/dengarkan relay mana yang menyala/berbunyi:
   - Jika ada relay → klik **`✓ Ada Relay`**, masukkan Channel & Nama Perangkat (atau klik *chip* preset cepat), lalu **Simpan**.
   - Jika tidak ada → klik **`✕ Kosong`** agar Anda tahu pin tersebut sudah selesai dicek.
5. Setelah selesai, pilih format di bilah **Output Plain Text** (`Ringkas` / `CSV` / `#define` / `JSON`) lalu tekan **`📋 Salin Plain Text`**.

---

## Referensi Protokol Serial (`115200 baud`, akhiran `\n`)

| Perintah (PC → ESP32) | Fungsi | Contoh Respon (ESP32 → PC) |
|---|---|---|
| `PING` | Cek konektivitas | `{"event":"pong"}` |
| `INFO` | Info chip & daftar pin aman | `{"event":"info","fw":"1.0.0","chip":"ESP32...","safe_pins":[...]}` |
| `PULSE <pin> <ms> <LOW\|HIGH>` | Nyalakan pin selama `<ms>` lalu mati otomatis | `{"event":"pin_state","pin":25,"on":true,"mode":"PULSE",...}` |
| `SET <pin> <ON\|OFF> <LOW\|HIGH>` | Nyalakan/matikan pin secara manual | `{"event":"pin_state","pin":25,"on":true,"mode":"TOGGLE",...}` |
| `ALL_OFF` | Matikan seluruh pin aktif segera | `{"event":"all_off","affected":1}` |
| `RELEASE` | Kembalikan semua pin ke mode `INPUT` (Hi-Z) | `{"event":"released","count":3}` |
| `STATUS` | Daftar pin yang sedang ON | `{"event":"status","active_pins":[25]}` |

---

## Catatan Pinout Board (ESP32 38-Pin vs ESP32-S3)

Desain Figma SVG yang ditampilkan menggunakan tata letak **ESP32 DevKit 38-Pin (ESP-WROOM-32)** (`VP/36`, `VN/39`, `34–35`, `32–33`, `25–27`, `12–19`, `21–23`, `4`, `5`, `2`, `0`, `SD0–SD3`, `CLK`, `CMD`) — identik dengan daftar 19 GPIO aman pada firmware utama proyek ini. Apabila suatu saat Anda menggunakan chip **ESP32-S3**, firmware `esp32_pin_finder.ino` sudah dilengkapi makro `#if defined(CONFIG_IDF_TARGET_ESP32S3)` sehingga tetap aman dikompilasi dan diuji.
