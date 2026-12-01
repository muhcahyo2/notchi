# Notchi

**Bahasa:** Indonesia | [English](README.en.md)

**Living Notch untuk Windows** — aplikasi utilitas desktop ringan berbasis Rust dan Win32/WinRT native yang menghadirkan *interactive notch* di bagian atas layar untuk kontrol media, lirik tersinkron, fokus Pomodoro, pengingat minum, rak file & clipboard, OCR layar, color picker, kalkulator/konversi cepat, hingga asisten Gemini AI.

- **Versi:** `0.7.20`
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
- **File Shelf:** Tarik file masuk ke notch untuk disimpan sementara (maksimal 16 item) dan tarik keluar langsung ke aplikasi lain melalui OLE drag-and-drop (`src/drag.rs`).
- **Clipboard History:** Menyimpan hingga 15 riwayat teks terakhir secara real-time, dengan perlindungan privasi yang mengabaikan item rahasia dari password manager (`ExcludeClipboardContentFromMonitorProcessing` & `CanIncludeInClipboardHistory`).

### 5. Ask (Kalkulator, Konversi, Timer, Commands & Gemini AI)
Ketik langsung pada tab **Ask** lalu tekan `Enter` (klik kartu jawaban untuk menyalin):
- **Kalkulator & Persentase (Offline):** Operasi `+`, `-`, `*`/`x`, `/`, `%`, `^`, tanda kurung, `X% of Y`, dan `X% off Y` (`src/calc.rs`).
- **Konversi Satuan (Offline):** Suhu (`c`/`f`/`k`), panjang (`mm`, `cm`, `m`, `km`, `in`, `ft`, `yd`, `mi`), berat (`mg`, `g`, `kg`, `oz`, `lbs`), data (`b`, `kb`, `mb`, `gb`, `tb`), dan waktu (`s`, `min`, `h`, `d`).
- **Konversi Mata Uang:** Mengambil kurs terkini melalui `open.er-api.com` (contoh: `100 usd to idr`).
- **Timer Cepat:** `timer 10m`, `/timer 45s stretch`, atau `remind 1h meeting`.
- **Google Gemini AI (`gemini-2.5-flash`):** Mendukung mode **Ask**, **Translate** (ID/EN), **Grammar**, dan **Summarize** (`src/ai.rs`). Atur API key menggunakan perintah `/key <GEMINI_API_KEY>`.

#### Slash Commands di Tab Ask
| Perintah | Fungsi |
| --- | --- |
| `/ocr` | Memulai snip OCR layar |
| `/pick` | Memulai Color Picker (`#HEX`) |
| `/dnd` | Mengaktifkan / mematikan mode Do Not Disturb |
| `/water` | Mencatat minum air (+1 porsi) |
| `/pomo <menit>` | Memulai timer Pomodoro fokus (`1`–`90` menit) |
| `/timer <durasi> [label]` | Menjalankan quick timer (contoh: `/timer 45s stretch`) |
| `/key <API_KEY>` | Menyimpan Google Gemini API key |
| `/clear` | Menghapus daftar file Shelf & riwayat Clipboard |
| `/settings` | Membuka jendela Pengaturan |

### 6. HUD Live, OCR & Color Picker
- **HUD Otomatis:** Menampilkan indikator langsung saat volume sistem berubah (`src/audio.rs`), perubahan status daya/baterai, serta notifikasi Pomodoro & Air Minum.
- **Smart Screen OCR (`src/ocr.rs`):** Drag area layar untuk mengekstrak teks menggunakan `Windows.Media.Ocr.OcrEngine` dan langsung menyalinnya ke clipboard.
- **Color Picker (`#HEX`):** Ambil warna piksel di mana saja pada layar dan salin kode `#HEX` ke clipboard.

### 7. Kustomisasi, System Tray & Multi-Bahasa
- Mendukung mode *Minimal Pill*, *Hover to Peek*, sembunyi otomatis saat aplikasi/game *fullscreen*, pengaturan transparansi (`40%`–`100%`), ukuran font, skala jendela (`75%`–`150%`), drag bebas lintas monitor (dengan penyesuaian DPI otomatis), pemilihan monitor di Settings, dan *Autostart with Windows* (via Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- **Auto-Update Otomatis (`src/updater.rs`):** Memeriksa rilis terbaru di `https://github.com/muhcahyo2/notchi/releases`, memverifikasi SHA-256 (`checksums.sha256`), lalu menampilkan tombol **Restart** pada HUD (atau otomatis diterapkan saat aplikasi ditutup).
- Bahasa bawaan: **English (`en`)**, **Indonesia (`id`)**, dan **Español (`es`)** dari folder `langs/`. Anda juga dapat menambahkan terjemahan baru dengan menaruh file `<code>.ini` di folder `langs/` di sebelah aplikasi (atau merujuk template `langs/en.ini`).

---

## Pintasan Keyboard (Global Hotkeys)

| Shortcut | Aksi |
| --- | --- |
| `Ctrl + Alt + Space` | Membuka / fokus ke tab **Ask** |
| `Ctrl + Alt + T` | Menjalankan **Smart Screen OCR** |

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
