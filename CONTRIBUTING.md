# Contributing to Notchi

Thank you for considering contributing to **Notchi**!

## Core Engineering Philosophy
Notchi's superpower is being **~566 KB** with **zero external runtime dependencies**:
1. **Pure Rust + Win32/WinRT only** (`windows` and `windows-core` crates). Please do not add heavy crates, WebView, or async runtimes unless strictly necessary and discussed first.
2. **Privacy-first:** Everything stays local (`%LOCALAPPDATA%\Notchi\config.ini`). No telemetry, and always respect clipboard exclusion flags.
3. **Zero-friction UX:** Keep the notch responsive, DPI-aware across monitors, and unobtrusive during fullscreen apps/games.

## Local Development
Prerequisites: Windows 10/11 and [Rust & Cargo](https://www.rust-lang.org/tools/install) (edition 2021).

```powershell
# Run unit tests
cargo test --locked

# Run in debug mode
cargo run

# Build size-optimized release binary
cargo build --release --locked
```

## Adding a Translation (5 Minutes)
1. Copy `langs/en.ini` to `langs/<code>.ini` (e.g., `langs/ja.ini`, `langs/de.ini`).
2. Translate the values on the right side of `=`, keeping placeholders like `{}` intact.
3. Run `cargo test --locked` — the test `key_enum_matches_keys_table_and_all_builtin_langs_complete` automatically verifies that every required key is present.
4. Open a Pull Request!
