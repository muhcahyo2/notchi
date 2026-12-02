# Notchi

**Language:** [Indonesia](README.md) | English

**Living Notch for Windows**: a lightweight desktop utility built with Rust and native Win32/WinRT APIs that brings an interactive notch to the top of your screen for media controls, synced lyrics, Pomodoro focus timers, hydration reminders, a file & clipboard shelf, screen OCR, color picker, quick calculator/conversions, and Gemini AI.

- **Version:** `1.0.0`
- **Package / Binary:** `notchi` (`notchi.exe`)
- **Platform:** Windows (Native Win32 + WinRT, no WebView or external GUI framework)

---

## Key Features

### 1. Media & Synced Lyrics
- Detects active media playback on Windows (Spotify, browsers, media players, etc.) via **Global System Media Transport Controls** (`src/media.rs`).
- Displays track title, artist, album art, play/pause status, playback controls (**Prev / Play-Pause / Next**), and direct seeking by clicking the progress bar.
- Automatically fetches and syncs lyrics from **`lrclib.net`** (`src/lyrics.rs`), with configurable collapsed line count (`1`, `2`, `3`, or `5` lines) and timing offset (`0`, `300`, `600`, `1000` ms).

### 2. Focus (Pomodoro, Stopwatch, To-Do & Notes)
- **Pomodoro** timer supporting `Focus`, `ShortBreak`, and `LongBreak` phases, plus **Stopwatch** mode and daily focus session/minute tracking.
- Interactive **To-Do** checklist and a **Notes** tab for quick notes saved automatically.

### 3. Water (Hydration Tracker)
- Tracks daily water intake (`ml`), bottle capacity, and refill count.
- Periodic drinking reminders during active hours (`water_start_hour`–`water_end_hour`) with quick **Drank**, **Refilled**, and **Snooze** actions.

### 4. Shelf (File Drop & Clipboard History)
- **File Shelf:** Drag and drop files onto the notch for quick staging (up to 16 items), auto-captures clipboard screenshots onto the Shelf (auto-cleaned on remove/clear), and drag them directly out into any app via OLE drag-and-drop (`src/drag.rs`).
- **Clipboard History & Pinned Clips:** Captures up to 15 recent text items in real time plus up to **8 pinned clips (`★`)** persisted in `config.ini`, while respecting password manager privacy exclusion formats (`ExcludeClipboardContentFromMonitorProcessing` & `CanIncludeInClipboardHistory`).

### 5. Ask (Calculator, Conversions, Timers, Utilities & Gemini AI)
Type directly in the **Ask** tab and press `Enter` (click the answer card to copy):
- **Calculator, Percentages, Tip & Split Bill (Offline):** Supports `+`, `-`, `*`/`x`, `/`, `%`, `^`, parentheses, thousand separators (`1,500,000`), `X% of Y`, `X% off Y`, `X% tip Y`, and `split <total> / <people>` (`src/calc.rs`).
- **Unit & Color Conversions (Offline):** Temperature (`c`/`f`/`k`), length (`mm`–`mi`), weight (`mg`–`lbs`), data (`b`–`tb`), time (`s`–`d`), volume (`ml`, `l`, `tsp`, `tbsp`, `cup`, `floz`, `gal`), speed (`ms`, `kmh`, `mph`, `knot`), area (`cm2`, `m2`, `km2`, `ft2`, `ha`, `acre`), and `#HEX` to `rgb()` / `hsl()`.
- **Currency Conversion:** Fetches live exchange rates via `open.er-api.com` (e.g., `100 usd to idr`).
- **Quick Web Search & URLs:** `? <query>` / `g <query>` (Google), `yt <query>` (YouTube), or paste any `https://...` URL.
- **Quick Timers:** `timer 10m`, `/timer 45s stretch`, or `remind 1h meeting`.
- **Google Gemini AI (`gemini-2.5-flash`):** Supports **Ask**, **Translate** (ID/EN), **Grammar**, and **Summarize** modes (`src/ai.rs`). Set your API key using `/key <GEMINI_API_KEY>`.

#### Ask Slash Commands
| Command | Action |
| --- | --- |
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

### 6. Quick Tools Dock, Live HUD, OCR & Screenshot
- **Quick Tools Dock:** One-click bottom bar in the expanded notch (**OCR**, **Shot**, **Color**, **Mic**, **Audio**, **Awake**, **DND**).
- **Automatic HUD & Privacy Dots:** Shows live alerts for system volume changes (`src/audio.rs`), Caps Lock ON/OFF, power/battery status, mic/camera privacy indicator dots on the pill, and Pomodoro & Water notifications.
- **Pill Gestures:** Scroll on the pill to adjust volume, middle-click to Play/Pause media, and right-click for the quick menu.
- **Smart Screen OCR & Screenshot Snip (`src/ocr.rs`):** Drag over any screen region to extract text (`Windows.Media.Ocr.OcrEngine`) or capture a screenshot straight to clipboard & Shelf.
- **Live Color Picker (`#HEX`):** Live pixel preview tooltip while hovering, click to copy `#HEX`.

### 7. Customization, System Tray & Multi-Language
- Supports *Minimal Pill* mode, *Hover to Peek*, auto-hide during fullscreen apps/games, opacity (`40%`–`100%`), font size, window scale (`75%`–`150%`), free cross-monitor drag positioning (with automatic per-monitor DPI scaling), monitor selection in Settings, and *Start with Windows* (via Registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- **Auto-Updater (`src/updater.rs`):** Checks for new releases at `https://github.com/muhcahyo2/notchi/releases`, verifies SHA-256 (`checksums.sha256`), and prompts **Restart** on the HUD (or applies automatically when exiting).
- Built-in languages: **English (`en`)**, **Indonesia (`id`)**, and **Español (`es`)** from `langs/`. You can also add custom translations by placing a `<code>.ini` file in the `langs/` folder next to the app (using `langs/en.ini` as a template).

---

## Keyboard Shortcuts (Global Hotkeys)

| Shortcut | Action |
| --- | --- |
| `Ctrl + Alt + Space` | Open / focus the **Ask** tab |
| `Ctrl + Alt + S` | Launch **Screenshot Snip** |
| `Ctrl + Alt + T` | Launch **Smart Screen OCR** |
| `Ctrl + Alt + P` | Toggle Always-on-Top for active window |
| `Ctrl + Alt + M` | Toggle default microphone mute |

---

## Building & Testing

### Prerequisites
- **OS:** Windows 10 / Windows 11
- **Toolchain:** [Rust & Cargo](https://www.rust-lang.org/tools/install) (edition 2021)
- **Optional:** Windows 10 SDK (`rc.exe`) so `build.rs` can embed the app icon and `VERSIONINFO` into `notchi.exe`.

### Commands
```powershell
# Run in debug mode
cargo run

# Release build (size-optimized in Cargo.toml)
cargo build --release

# Run unit tests
cargo test
```

The release executable is output to `target\release\notchi.exe`.

### Automated Releases (GitHub Releases)
The application version is managed from a single source in `Cargo.toml`:
1. Update `version` in `Cargo.toml` (e.g., `0.7.21`).
2. Commit your changes, then create and push a tag:
   ```powershell
   git tag v0.7.21
   git push origin main --tags
   ```
3. GitHub Actions (`.github/workflows/release.yml`) automatically runs `cargo test`, `cargo build --release`, and publishes `notchi.exe`, a portable `.zip` bundle, and `checksums.sha256` to GitHub Releases.

---

## Configuration & Data Storage

All preferences, Gemini API key, To-Do list, notes, daily Pomodoro & hydration progress, and Shelf/Clipboard history (when enabled) are stored at:

```text
%LOCALAPPDATA%\Notchi\config.ini
```

---

## Project Structure

```text
notchi/
├── .github/workflows/
│   └── release.yml   # Automated CI/CD build & GitHub Releases on tag v*
├── Cargo.toml        # `notchi` crate manifest, single version & Win32/WinRT features
├── build.rs          # Windows icon/resource generator & built-in lang embedding
├── langs/            # Built-in translation files (en.ini, id.ini, es.ini)
└── src/
    ├── main.rs       # Window loop, state management, notch UI, hotkeys & events
    ├── canvas.rs     # 2D GDI/DIB renderer & UpdateLayeredWindow
    ├── config.rs     # config.ini persistence & Windows Registry autostart
    ├── settings.rs   # Settings window & guide page
    ├── tray.rs       # System tray icon & context menu
    ├── i18n.rs       # Built-in & langs/*.ini localization loader
    ├── updater.rs    # GitHub Releases auto-updater + SHA-256 verification
    ├── media.rs      # Media controls & album thumbnail via WinRT SMTC
    ├── lyrics.rs     # LRC lyrics fetch & sync from lrclib.net
    ├── audio.rs      # System volume monitor (IAudioEndpointVolumeCallback)
    ├── drag.rs       # OLE drag-and-drop file export from Shelf
    ├── ocr.rs        # Screen snip OCR overlay (WinRT OcrEngine) & Color Picker
    ├── calc.rs       # Math parser, unit/currency converter & quick timer
    └── ai.rs         # Google Gemini API integration via WinHTTP
```
