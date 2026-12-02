# Notchi

**Bahasa:** Indonesia | [English](README.en.md)

**Living Notch untuk Windows**: aplikasi utilitas desktop ringan berbasis Rust dan Win32/WinRT native yang menghadirkan *interactive notch* di bagian atas layar untuk kontrol media, lirik tersinkron, fokus Pomodoro, pengingat minum, rak file & clipboard, OCR layar, color picker, kalkulator/konversi cepat, hingga asisten Gemini AI.

- **Versi:** `1.0.0`
- **Package / Binary:** `notchi` (`notchi.exe`)
- **Platform:** Windows (Native Win32 + WinRT, tanpa WebView/framework GUI eksternal)

---

## Fitur Utama

### 1. Media & Lirik Tersinkron
- Mendeteksi pemutaran media aktif di Windows (Spotify, browser, pemutar musik, dll.) melalui **Global System Media Transport Controls** (`src/media.rs`).
- Menampilkan judul lagu, artis, *album art*, status putar/jeda, tombol kontrol (**Prev / Play-Pause / Next**), serta *seek* langsung dengan mengklik *progress bar*.
- Mengambil dan menyinkronkan lirik secara otomatis dari **`lrclib.net`** (`src/lyrics.rs`), dengan pengaturan jumlah baris saat *collapsed* (`1`, `2`, `3`, atau `5` baris) dan penyesuaian offset waktu (`0`, `300`, `600`, `1000` ms).

### 2. Focus (Pomodoro, Stopwatch, To-Do & Catatan)
- Timer **Pomodoro** dengan fase `Focus`, `ShortBreak`, `LongBreak`, serta mode **Stopwatch** dan pelacakan sesi/menit fokus harian.
- Daftar **To-Do** interaktif dan tab **Notes** untuk catatan cepat yang tersimpan otomatis.

### 3. Water (Pelacak Hidrasi)
- Mencatat asupan air harian (`ml`), kapasitas botol minum, dan jumlah isi ulang (*refill*).
- Pengingat minum berkala pada rentang jam aktif (`water_start_hour`–`water_end_hour`) dengan tombol cepat **Drank**, **Refilled**, dan **Snooze**.

### 4. Shelf (Rak File & Riwayat Clipboard)
- **File Shelf:** Tarik file masuk ke notch untuk disimpan sementara (maksimal 16 item), otomatis menyimpan *screenshot* clipboard ke Shelf (dibersihkan otomatis saat dihapus/clear), dan tarik keluar langsung ke aplikasi lain melalui OLE drag-and-drop (`src/drag.rs`).
- **Clipboard History & Pinned Clips:** Menyimpan hingga 15 riwayat teks terakhir secara real-time plus hingga **8 klip tersemat (`★`)** yang tetap tersimpan di `config.ini`, dengan perlindungan privasi yang mengabaikan item rahasia dari password manager (`ExcludeClipboardContentFromMonitorProcessing` & `CanIncludeInClipboardHistory`).

### 5. Ask (Kalkulator, Konversi, Timer, Utilitas & Gemini AI)
Ketik langsung pada tab **Ask** lalu tekan `Enter` (klik kartu jawaban untuk menyalin):
- **Kalkulator, Persentase, Tip & Split Bill (Offline):** Operasi `+`, `-`, `*`/`x`, `/`, `%`, `^`, tanda kurung, pemisah ribuan (`1,500,000`), `X% of Y`, `X% off Y`, `X% tip Y`, dan `split <total> / <orang>` (`src/calc.rs`).
- **Konversi Satuan & Warna (Offline):** Suhu (`c`/`f`/`k`), panjang (`mm`–`mi`), berat (`mg`–`lbs`), data (`b`–`tb`), waktu (`s`–`d`), volume (`ml`, `l`, `tsp`, `tbsp`, `cup`, `floz`, `gal`), kecepatan (`ms`, `kmh`, `mph`, `knot`), luas (`cm2`, `m2`, `km2`, `ft2`, `ha`, `acre`), serta inspeksi `#HEX` ke `rgb()` / `hsl()`.
- **Konversi Mata Uang:** Mengambil kurs terkini melalui `open.er-api.com` (contoh: `100 usd to idr`).
- **Quick Web Search & URL:** `? <query>` / `g <query>` (Google), `yt <query>` (YouTube), atau tempel URL `https://...`.
- **Timer Cepat:** `timer 10m`, `/timer 45s stretch`, atau `remind 1h meeting`.
- **Google Gemini AI (`gemini-2.5-flash`):** Mendukung mode **Ask**, **Translate** (ID/EN), **Grammar**, dan **Summarize** (`src/ai.rs`). Atur API key menggunakan perintah `/key <GEMINI_API_KEY>`.

#### Slash Commands di Tab Ask
| Perintah | Fungsi |
| --- | --- |
| `/ocr` | Memulai snip OCR layar |
| `/shot` | Screenshot snip area layar (copy ke clipboard + Shelf) |
| `/pick` | Memulai Color Picker (`#HEX` dengan preview langsung) |
| `/pin` | Sematkan / lepas jendela aktif agar selalu di atas (*Always on Top*) |
| `/awake [30m]` | Mengaktifkan / mematikan mode **Keep Awake (Caffeine)** |
| `/pass [16]` | Membuat kata sandi acak kuat (CSPRNG, `8`–`64` karakter) |
| `/mic` | Membisukan / mengaktifkan mikrofon |
| `/audio` | Mengganti perangkat output audio aktif |
| `/dnd` | Mengaktifkan / mematikan mode Do Not Disturb |
| `/lock` | Mengunci PC Windows (`LockWorkStation`) |
| `/water` | Mencatat minum air (+1 porsi) |
| `/pomo <menit>` | Memulai timer Pomodoro fokus (`1`–`90` menit) |
| `/timer <durasi> [label]` | Menjalankan quick timer (contoh: `/timer 45s stretch`) |
| `/date` & `/days YYYY-MM-DD` | Info tanggal hari ini & hitung mundur hari |
| `/uuid`, `/b64`, `/b64d`, `/time`, `/len` | Utilitas developer offline |
| `/upper`, `/lower`, `/title` | Konversi huruf besar/kecil/judul |
| `/key <API_KEY>` | Menyimpan Google Gemini API key |
| `/clear` | Menghapus daftar file Shelf & riwayat Clipboard |
| `/settings` | Membuka jendela Pengaturan |
| `/help` | Menampilkan daftar perintah |

### 6. Quick Tools Dock, HUD Live, OCR & Screenshot
- **Quick Tools Dock:** Baris tombol cepat di bagian bawah notch yang diperluas (**OCR**, **Shot**, **Color**, **Mic**, **Audio**, **Awake**, **DND**).
- **HUD Otomatis & Indikator Privasi:** Menampilkan indikator langsung saat volume sistem berubah (`src/audio.rs`), Caps Lock ON/OFF, status daya/baterai, titik privasi mikrofon/kamera pada pill, serta notifikasi Pomodoro & Air Minum.
- **Gestur Pill:** *Scroll* pada pill untuk mengatur volume, *Middle-click* untuk Play/Pause media, dan *Right-click* untuk membuka menu cepat.
- **Smart Screen OCR & Screenshot Snip (`src/ocr.rs`):** Drag area layar untuk mengekstrak teks (`Windows.Media.Ocr.OcrEngine`) atau mengambil screenshot langsung ke clipboard & Shelf.
- **Live Color Picker (`#HEX`):** Preview warna piksel secara langsung saat kursor bergerak, lalu klik untuk menyalin kode `#HEX`.

### 7. Kustomisasi, System Tray & Multi-Bahasa
- Mendukung mode *Minimal Pill*, *Hover to Peek*, sembunyi otomatis saat aplikasi/game *fullscreen*, pengaturan transparansi (`40%`–`100%`), ukuran font, skala jendela (`75%`–`150%`), drag bebas lintas monitor (dengan penyesuaian DPI otomatis), pemilihan monitor di Settings, dan *Autostart with Windows* (via Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- **Auto-Update Otomatis (`src/updater.rs`):** Memeriksa rilis terbaru di `https://github.com/muhcahyo2/notchi/releases`, memverifikasi SHA-256 (`checksums.sha256`), lalu menampilkan tombol **Restart** pada HUD (atau otomatis diterapkan saat aplikasi ditutup).
- Bahasa bawaan: **English (`en`)**, **Indonesia (`id`)**, dan **Español (`es`)** dari folder `langs/`. Anda juga dapat menambahkan terjemahan baru dengan menaruh file `<code>.ini` di folder `langs/` di sebelah aplikasi (atau merujuk template `langs/en.ini`).

---

## Pintasan Keyboard (Global Hotkeys)

| Shortcut | Aksi |
| --- | --- |
| `Ctrl + Alt + Space` | Membuka / fokus ke tab **Ask** |
| `Ctrl + Alt + S` | Menjalankan **Screenshot Snip** |
| `Ctrl + Alt + T` | Menjalankan **Smart Screen OCR** |
| `Ctrl + Alt + P` | Sematkan / lepas jendela aktif (*Always on Top*) |
| `Ctrl + Alt + M` | Bisukan / aktifkan mikrofon |

---

## Build & Pengujian

### Prasyarat
- **OS:** Windows 10 / Windows 11
- **Toolchain:** [Rust & Cargo](https://www.rust-lang.org/tools/install) (edition 2021)
- **Opsional:** Windows 10 SDK (`rc.exe`) agar `build.rs` dapat menyematkan ikon aplikasi dan `VERSIONINFO` ke dalam `notchi.exe`.

### Perintah
```powershell
# Jalankan dalam mode debug
cargo run

# Build rilis (ukuran biner dioptimalkan di Cargo.toml)
cargo build --release

# Jalankan unit test
cargo test
```

Hasil build rilis tersedia di `target\release\notchi.exe`.

### Rilis Otomatis (GitHub Releases)
Versi aplikasi dikelola terpusat di `Cargo.toml`:
1. Ubah `version` di `Cargo.toml` (mis. `0.7.21`).
2. Commit perubahan, lalu buat dan push tag:
   ```powershell
   git tag v0.7.21
   git push origin main --tags
   ```
3. GitHub Actions (`.github/workflows/release.yml`) akan otomatis menjalankan `cargo test`, `cargo build --release`, dan mem-publish `notchi.exe`, paket `.zip` portable, serta `checksums.sha256` ke GitHub Releases.

---

## Konfigurasi & Penyimpanan Data

Semua preferensi, API key Gemini, daftar To-Do, catatan, progres harian Pomodoro & air minum, serta riwayat Shelf/Clipboard (jika diaktifkan) disimpan di:

```text
%LOCALAPPDATA%\Notchi\config.ini
```

---

## Struktur Proyek

```text
notchi/
├── .github/workflows/
│   └── release.yml   # CI/CD otomatis build & publish GitHub Releases pada tag v*
├── Cargo.toml        # Konfigurasi crate `notchi`, versi tunggal & fitur Win32/WinRT
├── build.rs          # Generator ikon/resource Windows & embed bahasa bawaan
├── langs/            # File terjemahan bawaan (en.ini, id.ini, es.ini)
└── src/
    ├── main.rs       # Window loop, manajemen state, UI notch, hotkey & event
    ├── canvas.rs     # Renderer 2D GDI/DIB & UpdateLayeredWindow
    ├── config.rs     # Load/save config.ini & Windows Registry autostart
    ├── settings.rs   # Jendela Settings & halaman panduan
    ├── tray.rs       # System tray icon & menu konteks
    ├── i18n.rs       # Loader bahasa bawaan & folder langs/*.ini
    ├── updater.rs    # Auto-updater GitHub Releases + verifikasi SHA-256
    ├── media.rs      # Kontrol media & thumbnail album via WinRT SMTC
    ├── lyrics.rs     # Fetch & sinkronisasi lirik LRC dari lrclib.net
    ├── audio.rs      # Pemantau volume sistem (IAudioEndpointVolumeCallback)
    ├── drag.rs       # OLE drag-and-drop file keluar dari Shelf
    ├── ocr.rs        # Overlay screen snip OCR (WinRT OcrEngine) & Color Picker
    ├── calc.rs       # Parser matematika, konversi satuan/kurs & quick timer
    └── ai.rs         # Integrasi Google Gemini API via WinHTTP
```
