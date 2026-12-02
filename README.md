<div align="center">

# Notchi

**Dynamic Island for Windows — in ~566 KB of pure Rust. Zero Electron.**

English | [Bahasa Indonesia](README.id.md)

[![Latest Release](https://img.shields.io/github/v/release/muhcahyo2/notchi?style=flat-square&color=38BDF8)](https://github.com/muhcahyo2/notchi/releases/latest)
[![Total Downloads](https://img.shields.io/github/downloads/muhcahyo2/notchi/total?style=flat-square&color=10B981)](https://github.com/muhcahyo2/notchi/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/muhcahyo2/notchi/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/muhcahyo2/notchi/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D6?style=flat-square&logo=windows)](https://github.com/muhcahyo2/notchi/releases/latest)
[![Binary Size](https://img.shields.io/badge/Binary%20Size-~566%20KB-F59E0B?style=flat-square)](#why-notchi)

**[Download Latest Release](https://github.com/muhcahyo2/notchi/releases/latest)** · **[Features](#features)** · **[Shortcuts](#keyboard-shortcuts)** · **[Roadmap](ROADMAP.md)** · **[Sponsor / Support](#support-notchi)**

</div>

---

## Showcase

<!--
  TODO: Drop a 20-30s 60fps demo GIF/MP4 here (e.g. `assets/demo.gif` or drag-and-drop an MP4 on GitHub)
  Recommended sequence:
  1. Spotify playing + synced lyrics scrolling in the notch
  2. Dragging a file onto the notch Shelf & dragging it out
  3. Quick Screen OCR / Screenshot Snip + Volume HUD
  4. Task Manager showing ~566 KB binary & single-digit MB RAM
-->
> **Demo Preview Coming Soon:** Record a 20–30s clip of Notchi in action (Media + Lyrics, File Shelf drag-and-drop, OCR Snip, and Task Manager RAM usage) and embed it here!

---

## Why Notchi?

Most desktop notch/HUD utilities bundle Electron or WebView2, eating **80–200 MB of disk** and **150+ MB of RAM** just to sit at the top of your screen. Notchi is built from scratch in **pure Rust + native Win32/WinRT** (`windows` + `windows-core` only).

| | Notchi | Typical Electron / WebView2 Utilities |
| :--- | :--- | :--- |
| **Binary Size** | **~566 KB** (single portable `.exe`) | 80 – 200 MB |
| **Runtime Dependencies** | **Zero** (no Electron, no WebView2, no .NET) | Chromium / Node.js / WebView2 |
| **Memory Footprint** | **Single-digit MB** idle (active working-set trim) | 120 – 300+ MB |
| **Privacy & Telemetry** | **100% local** (`%LOCALAPPDATA%\Notchi\config.ini`), password-manager clipboard exclusion | Often includes analytics/cloud sync |
| **Auto-Update** | **Built-in** SHA-256 verified GitHub Releases updater | Heavy updater frameworks |

---

## Features

- **Media & Synced Lyrics:** Detects active playback (Spotify, browsers, players) via Windows SMTC (`Prev / Play-Pause / Next`, clickable seek bar, album art) and syncs LRC lyrics from `lrclib.net` with configurable line count & timing offset.
- **File Shelf & Private Clipboard:** Drag files onto the notch (up to 16 items), auto-capture clipboard screenshots, and drag them out into any app via OLE drag-and-drop. Includes real-time clipboard history (15 recent + 8 pinned `★` clips) while respecting password-manager exclusion flags.
- **Ask Bar (Offline Utilities + Gemini AI):** Press `Ctrl + Alt + Space` for instant math, percentages, tip/split-bill, unit & color conversions, live currency rates (`open.er-api.com`), quick timers, web search, and **Google Gemini AI** (`Ask`, `Translate`, `Grammar`, `Summarize` via `/key <GEMINI_API_KEY>`).
- **Quick Tools Dock & Live HUD:** One-click **Screen OCR** (`Windows.Media.Ocr`), **Screenshot Snip**, **Live Color Picker (`#HEX`)**, **Mic Mute**, **Audio Output Switcher**, **Keep Awake**, and **DND**. Automatic HUD alerts for Volume, Caps Lock, Power/Battery, and Mic/Camera privacy dots.
- **Focus & Hydration:** Built-in **Pomodoro** (`Focus`, `ShortBreak`, `LongBreak`), **Stopwatch**, **To-Do** checklist, **Notes**, and **Water Tracker** reminders.
- **Multi-Monitor & i18n:** Cross-monitor drag with per-monitor DPI scaling, *Minimal Pill*, *Hover to Peek*, fullscreen auto-hide, and built-in **English (`en`)**, **Indonesia (`id`)**, and **Español (`es`)** (plus custom `langs/<code>.ini`).

<details>
<summary><strong>Full Ask Slash Commands Reference</strong></summary>

| Command | Action |
| :--- | :--- |
| `/ocr` | Start screen OCR snip |
| `/shot` | Start Screenshot snip (copy to clipboard + Shelf) |
| `/pick` | Start live Color Picker (`#HEX`) |
| `/pin` | Toggle Always-on-Top for the active window |
| `/awake [30m]` | Toggle **Keep Awake (Caffeine)** |
| `/pass [16]` | Generate a strong CSPRNG password (`8`–`64` chars) |
| `/mic` | Toggle default microphone mute |
| `/audio` | Switch active audio output device |
| `/dnd` | Toggle Do Not Disturb mode |
| `/lock` | Lock Windows PC (`LockWorkStation`) |
| `/water` | Log a water drink |
| `/pomo <minutes>` | Start a Pomodoro focus timer (`1`–`90` minutes) |
| `/timer <duration> [label]` | Start a quick timer (e.g., `/timer 45s stretch`) |
| `/date` & `/days YYYY-MM-DD` | Today's date info & day countdown |
| `/uuid`, `/b64`, `/b64d`, `/time`, `/len` | Offline developer utilities |
| `/upper`, `/lower`, `/title` | Text case conversion |
| `/key <API_KEY>` | Save Google Gemini API key |
| `/clear` | Clear Shelf files & Clipboard history |
| `/settings` | Open the Settings window |
| `/help` | Show command cheat sheet |

</details>

---

## Installation

### Portable Download (Recommended)
1. Download `notchi.exe` or `notchi-vX.Y.Z-windows-x64.zip` from **[GitHub Releases](https://github.com/muhcahyo2/notchi/releases/latest)**.
2. Run `notchi.exe` — no installer required.

> **Note on Windows SmartScreen:** Because Notchi is an independent open-source binary not yet code-signed, Windows SmartScreen may show a prompt on first launch (*More info → Run anyway*). You can verify the binary integrity against `checksums.sha256` in each release:
> ```powershell
> Get-FileHash .\notchi.exe -Algorithm SHA256
> ```
> Signed **Winget / MSIX / Microsoft Store** packages are planned on the [Roadmap](ROADMAP.md).

### Build from Source
Requires Windows 10/11 and [Rust & Cargo](https://www.rust-lang.org/tools/install) (edition 2021). Optional: Windows 10 SDK (`rc.exe`) for embedding the app icon and `VERSIONINFO`.

```powershell
cargo test --locked
cargo build --release --locked
```

The optimized binary is output to `target\release\notchi.exe`.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Alt + Space` | Open / focus the **Ask** tab |
| `Ctrl + Alt + S` | Launch **Screenshot Snip** |
| `Ctrl + Alt + T` | Launch **Smart Screen OCR** |
| `Ctrl + Alt + P` | Toggle Always-on-Top for active window |
| `Ctrl + Alt + M` | Toggle default microphone mute |

*Pill gestures:* **Scroll** on the pill to adjust volume · **Middle-click** to Play/Pause · **Right-click** for the quick menu.

---

## Contributing & Translations

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) first — we keep Notchi lean (`< 1 MB`, pure Win32/WinRT, zero heavy crates).

Want Notchi in your language? Adding a translation takes 5 minutes: copy `langs/en.ini` to `langs/<code>.ini`, translate the values, and run `cargo test` (our test suite automatically verifies completeness).

---

## Support Notchi

Notchi is **100% free and open source** under the MIT License. If it saves you time or makes your Windows desktop feel alive:

- **Star this repository** — it helps other Windows & Rust users discover Notchi.
- **Sponsor development** via **[GitHub Sponsors](https://github.com/sponsors/muhcahyo2)** (coming soon: an optional paid Microsoft Store convenience release to fund code-signing certificates and ongoing development).

---

## License

Licensed under the [MIT License](LICENSE).
