# Notchi Landing Page Design Direction

Dial: ENERGY 2 / RHYTHM 3 / MOTION 2

Design Read: Open-source Windows desktop utility product page for Windows power users, developers, and desk-setup enthusiasts, in a Dark-First Desktop Utility style grounded in Notchi's native Win32 palette (`#0A0C12` / `#10131B` + `#38BDF8` accent) with a working Light theme toggle.

## Brand Identity & Motif
- **Identity Motif:** The Notchi Pill (`999px` radius) with a single status dot (`#38BDF8` sky blue when active, `#FB923C` orange when mic muted, `#94A3B8` slate when idle). Pill radius is reserved exclusively for the Notch Pill itself; expanded panels and containers use `12px`, buttons and inputs use `8px`, and keyboard shortcut chips use `4px`.
- **Brand Mark:** Exact geometry from `build.rs` (dark rounded pill `#10131B`, border `#303848`, sky-blue indicator dot `#38BDF8`).

## Verified Color Palette (WCAG 2.x AA)
### Dark Theme (Default, `data-theme="dark"`)
- `--bg: #0A0C12` (canvas base, matches `src/main.rs` bottom gradient)
- `--surface: #10131B` (elevated surface, matches `src/main.rs` top notch surface)
- `--surface-2: #171C28` (secondary interactive fill)
- `--border: #5E6D87` (interactive borders, 3.55:1 on `#10131B`)
- `--divider: #242C3D` (non-interactive structural hairlines)
- `--text: #F1F5F9` (17.84:1 on bg, 16.95:1 on surface)
- `--text-muted: #94A3B8` (7.62:1 on bg, 7.24:1 on surface, 6.64:1 on surface-2)
- `--accent: #38BDF8` (9.13:1 on bg, 8.67:1 on surface)
- `--accent-ink: #06131D` (8.76:1 on `#38BDF8`)

### Light Theme (`data-theme="light"`)
- `--bg: #F6F7F9`
- `--surface: #FFFFFF`
- `--surface-2: #EBF0F5`
- `--border: #64748B` (4.76:1 on `#FFFFFF`)
- `--divider: #CBD5E1`
- `--text: #0F172A` (16.65:1 on bg, 17.85:1 on surface)
- `--text-muted: #475569` (7.07:1 on bg, 7.58:1 on surface, 6.61:1 on surface-2)
- `--accent: #0369A1` (5.54:1 on bg, 5.93:1 on surface)
- `--accent-ink: #FFFFFF` (5.93:1 on `#0369A1`)

## Typography
- **UI & Display:** `Plus Jakarta Sans` with `"Segoe UI Variable"`, `"Segoe UI"`, `sans-serif` fallback. Chosen for crisp geometric legibility that pairs naturally with Windows 11 desktop UI.
- **Technical Specs & Shortcuts:** `IBM Plex Mono` with `Consolas`, `monospace` fallback. Used strictly for binary sizes, SHA-256 commands, Cargo commands, and keyboard shortcut chips.

## One-Line Reasons (R-31)
- **Why Dark-First + Light Toggle:** Notchi is a desktop utility that sits on top of Windows; dark mode mirrors the native `#10131B` notch surface while the working light toggle lets users preview it on bright setups.
- **Why Asymmetric 2-Column Hero:** Places the interactive Notchi preview beside the core value proposition so visitors can test Media, Shelf, Ask, and HUD immediately above the fold.
- **Why Single Elevation Shadow (`#notch-stage`):** Only the interactive Notchi stage carries a subtle elevation shadow to separate the simulated desktop window from the page plane.
- **Why Editorial Bands Instead of Card Grids:** Capabilities are grouped by real workflow (Media & Shelf, Shortcuts & Commands, Quick Tools & Focus) using structural hairlines and asymmetric splits so every section has distinct rhythm.
- **Why `MOTION 2`:** Smooth scroll-reveal and notch tab/HUD transitions reinforce the physical feel of the desktop notch, gated behind `prefers-reduced-motion: no-preference`.
