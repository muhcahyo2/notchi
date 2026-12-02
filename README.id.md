<div align="center">

# Notchi

**Dynamic Island untuk Windows — hanya ~566 KB dalam Rust murni. Tanpa Electron.**

[English](README.md) | Bahasa Indonesia

[![Latest Release](https://img.shields.io/github/v/release/muhcahyo2/notchi?style=flat-square&color=38BDF8)](https://github.com/muhcahyo2/notchi/releases/latest)
[![Total Downloads](https://img.shields.io/github/downloads/muhcahyo2/notchi/total?style=flat-square&color=10B981)](https://github.com/muhcahyo2/notchi/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/muhcahyo2/notchi/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/muhcahyo2/notchi/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D6?style=flat-square&logo=windows)](https://github.com/muhcahyo2/notchi/releases/latest)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-~566%20KB-F59E0B?style=flat-square)](#kenapa-notchi)

**[Download Rilis Terbaru](https://github.com/muhcahyo2/notchi/releases/latest)** · **[Fitur](#fitur-utama)** · **[Pintasan](#pintasan-keyboard)** · **[Roadmap](ROADMAP.md)** · **[Dukung Notchi](#dukung-notchi)**

</div>

---

## Showcase

<!--
  TODO: Tambahkan GIF/MP4 demo 20-30 detik (60 FPS) di sini.
-->
> **Preview Demo Segera Hadir:** Rekam klip 20–30 detik (Media + Lirik, File Shelf drag-and-drop, OCR Snip, dan penggunaan RAM di Task Manager) lalu sematkan di sini.

---

## Kenapa Notchi?

Kebanyakan aplikasi notch/HUD desktop memakai Electron atau WebView2 yang memakan **80–200 MB disk** dan **150+ MB RAM** hanya untuk tampil di atas layar. Notchi dibangun dari nol dengan **Rust murni + Win32/WinRT native** (`windows` + `windows-core` saja).

| | Notchi | Utilitas Electron / WebView2 |
| :--- | :--- | :--- |
| **Ukuran Biner** | **~566 KB** (1 file `.exe` portable) | 80 – 200 MB |
| **Dependensi Runtime** | **Nol** (tanpa Electron, WebView2, atau .NET) | Chromium / Node.js / WebView2 |
| **Penggunaan RAM** | **Belasan/satuan MB** saat idle (`SetProcessWorkingSetSize`) | 120 – 300+ MB |
| **Privasi & Telemetri** | **100% lokal** (`%LOCALAPPDATA%\Notchi\config.ini`), hormati flag privasi password manager | Sering ada analitik/cloud |
| **Auto-Update** | **Bawaan** dengan verifikasi SHA-256 dari GitHub Releases | Framework updater berat |

---

## Fitur Utama

- **Media & Lirik Tersinkron:** Mendeteksi pemutaran media aktif (Spotify, browser, pemutar musik) via Windows SMTC (`Prev / Play-Pause / Next`, klik progress bar untuk seek, album art) dan menyinkronkan lirik LRC dari `lrclib.net`.
- **File Shelf & Clipboard Privat:** Tarik file masuk ke notch (maks. 16 item), auto-simpan screenshot clipboard ke Shelf, dan tarik keluar ke aplikasi lain via OLE drag-and-drop. Riwayat clipboard real-time (15 terbaru + 8 klip tersemat `★`) dengan perlindungan privasi password manager.
- **Tab Ask (Utilitas Offline + Gemini AI):** Tekan `Ctrl + Alt + Space` untuk kalkulator, persentase, tip/split-bill, konversi satuan & warna, kurs mata uang (`open.er-api.com`), timer cepat, web search, dan **Google Gemini AI** (`Ask`, `Translate`, `Grammar`, `Summarize` via `/key <GEMINI_API_KEY>`).
- **Quick Tools Dock & HUD Live:** Akses 1-klik ke **Screen OCR** (`Windows.Media.Ocr`), **Screenshot Snip**, **Color Picker (`#HEX`)**, **Mic Mute**, **Audio Output Switcher**, **Keep Awake**, dan **DND**. HUD otomatis untuk Volume, Caps Lock, Baterai, dan titik privasi Mic/Kamera.
- **Focus & Hidrasi:** Timer **Pomodoro**, **Stopwatch**, daftar **To-Do**, **Notes**, dan pengingat **Minum Air**.
- **Multi-Monitor & Multi-Bahasa:** Drag bebas lintas monitor dengan DPI scaling otomatis, *Minimal Pill*, *Hover to Peek*, sembunyi otomatis saat fullscreen, serta bahasa **English (`en`)**, **Indonesia (`id`)**, dan **Español (`es`)**.

---

## Instalasi

### Download Portable (Direkomendasikan)
1. Unduh `notchi.exe` atau `notchi-vX.Y.Z-windows-x64.zip` dari **[GitHub Releases](https://github.com/muhcahyo2/notchi/releases/latest)**.
2. Jalankan `notchi.exe` — langsung jalan tanpa installer.

> **Catatan Windows SmartScreen:** Karena biner open-source ini belum memiliki sertifikat code-signing, Windows SmartScreen mungkin muncul saat pertama kali dijalankan (*More info → Run anyway*). Kamu bisa memverifikasi integritas file dengan `checksums.sha256` di setiap rilis:
> ```powershell
> Get-FileHash .\notchi.exe -Algorithm SHA256
> ```

### Build dari Source
Membutuhkan Windows 10/11 dan [Rust & Cargo](https://www.rust-lang.org/tools/install) (edition 2021).

```powershell
cargo test --locked
cargo build --release --locked
```

---

## Pintasan Keyboard

| Shortcut | Aksi |
| :--- | :--- |
| `Ctrl + Alt + Space` | Buka / fokus tab **Ask** |
| `Ctrl + Alt + S` | **Screenshot Snip** |
| `Ctrl + Alt + T` | **Smart Screen OCR** |
| `Ctrl + Alt + P` | Sematkan jendela aktif (*Always on Top*) |
| `Ctrl + Alt + M` | Bisukan / aktifkan mikrofon |

---

## Dukung Notchi

Notchi **100% gratis dan open-source** (Lisensi MIT). Kamu bisa mendukung pengembangan lewat:
- **Beri Star** di repositori ini agar makin banyak pengguna Windows menemukannya.
- **Sponsor** melalui **[GitHub Sponsors](https://github.com/sponsors/muhcahyo2)**.
- **Kontribusi** kode atau terjemahan bahasa baru (lihat [CONTRIBUTING.md](CONTRIBUTING.md)).

---

## Lisensi

Dirilis di bawah [Lisensi MIT](LICENSE).
