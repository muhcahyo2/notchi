# Changelog

## [Unreleased] - 2026-11-30

### Added
- **Draggable window positioning**: Drag the notch/pill with left-click and hold to move it anywhere on the monitor; position (`pos_offset_x`, `pos_offset_y`) persists in config and clamps within monitor bounds.
- **Drag-to-resize window**: Drag the bottom-right corner (`IDC_SIZENWSE`) in Expanded mode to resize the notch (`75%`–`150%`), saved as `win_scale_pct`.
- **Custom font size (`px`)**: Added `font_size_px` (`11px`–`18px`, default `13px`) in `Config`, `Canvas::set_font_scale`, and Settings → General.
- **Scrollable Settings**: Added `WM_MOUSEWHEEL` scrolling (`scroll_y`) to the Settings window.

### Changed
- **Disabled hover-to-expand**: Hovering over the collapsed pill no longer auto-expands it (`TIMER_PEEK` removed from hover).
- **Hold/drag click handling**: Deferred `handle_click` to `WM_LBUTTONUP` when not dragging, so holding/dragging never accidentally opens or closes pill mode.
