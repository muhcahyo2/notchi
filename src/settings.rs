#[cfg(windows)]
use crate::canvas::{Canvas, Color};
use crate::config::{self, Config};
#[cfg(windows)]
use crate::i18n::{self, K};
use std::sync::Mutex;

pub const WM_APP_SETTINGS_CHANGED: u32 = 0x8007;
pub const WM_APP_WATER_TEST: u32 = 0x8008;

static UPDATED_CFG: Mutex<Option<Config>> = Mutex::new(None);

pub fn take_updated_config() -> Option<Config> {
    UPDATED_CFG.lock().ok().and_then(|mut g| g.take())
}

#[cfg(windows)]
mod imp {
use super::*;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, EnumDisplayMonitors, InvalidateRect, HDC, HMONITOR, PAINTSTRUCT,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_UP,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetSystemMetrics, LoadCursorW,
    PostMessageW, RegisterClassW, SetCursor, SetForegroundWindow, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, IDC_ARROW, IDC_HAND, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_DESTROY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const CF_UNICODETEXT: u32 = 13;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Category {
    General,
    Behavior,
    Lyrics,
    Pomodoro,
    Water,
    AskAi,
    Modules,
    About,
}

struct SettingsState {
    parent_hwnd: usize,
    canvas: Canvas,
    cfg: Config,
    cat: Category,
    water_reset_confirm: bool,
    hover_x: i32,
    hover_y: i32,
    scroll_y: i32,
    tracking_leave: bool,
    status_note: String,
}

static mut SETTINGS_HWND: HWND = HWND(std::ptr::null_mut());
static mut SETTINGS_STATE: Option<Box<SettingsState>> = None;

pub fn refresh() {
    unsafe {
        if !SETTINGS_HWND.0.is_null() {
            let _ = InvalidateRect(SETTINGS_HWND, None, false);
        }
    }
}

pub fn open(parent_hwnd_raw: usize, cfg: Config) {
    unsafe {
        if !SETTINGS_HWND.0.is_null() {
            let _ = ShowWindow(SETTINGS_HWND, SW_SHOW);
            let _ = SetForegroundWindow(SETTINGS_HWND);
            return;
        }
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls: Vec<u16> = "NotchiSettings\0".encode_utf16().collect();
        let title: Vec<u16> = "Notchi Settings\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let dpi = GetDpiForWindow(HWND(parent_hwnd_raw as *mut _));
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        let w = (560.0 * scale).round() as i32;
        let h = (456.0 * scale).round() as i32;
        let sx = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let sy = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;

        let mut canvas = Canvas::new(w, h);
        canvas.set_scale(scale);

        SETTINGS_STATE = Some(Box::new(SettingsState {
            parent_hwnd: parent_hwnd_raw,
            canvas,
            cfg,
            cat: Category::General,
            water_reset_confirm: false,
            hover_x: -1,
            hover_y: -1,
            scroll_y: 0,
            tracking_leave: false,
            status_note: String::new(),
        }));

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            sx,
            sy,
            w,
            h,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        if !hwnd.0.is_null() {
            SETTINGS_HWND = hwnd;
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        } else {
            SETTINGS_STATE = None;
        }
    }
}

impl SettingsState {
    fn notify_parent(&self, hwnd: HWND) {
        i18n::set_lang(&self.cfg.lang);
        self.cfg.save();
        if let Ok(mut g) = UPDATED_CFG.lock() {
            *g = Some(self.cfg.clone());
        }
        unsafe {
            let _ = PostMessageW(
                HWND(self.parent_hwnd as *mut _),
                WM_APP_SETTINGS_CHANGED,
                None,
                None,
            );
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    fn is_hover(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.hover_x >= x && self.hover_x <= x + w && self.hover_y >= y && self.hover_y <= y + h
    }

    fn draw_toggle(&mut self, x: i32, y: i32, on: bool) {
        let bg = if on {
            Color::rgb(56, 189, 248)
        } else {
            Color::rgba(255, 255, 255, 34)
        };
        self.canvas
            .fill_rounded_rect(x as f32, y as f32, 38.0, 20.0, 10.0, bg);
        let kx = if on { x as f32 + 28.0 } else { x as f32 + 10.0 };
        self.canvas
            .fill_circle(kx, y as f32 + 10.0, 7.0, Color::rgb(248, 250, 252));
    }

    fn draw_row_toggle(&mut self, y: i32, title: &str, sub: &str, on: bool) {
        let y = y - self.scroll_y;
        let a = if self.is_hover(162, y, 368, 48) { 20 } else { 12 };
        self.canvas
            .fill_rounded_rect(162.0, y as f32, 368.0, 48.0, 10.0, Color::rgba(255, 255, 255, a));
        self.canvas
            .draw_text(title, 176, y + 5, 280, 18, Color::rgb(241, 245, 249), 2, false);
        self.canvas
            .draw_text(sub, 176, y + 24, 280, 17, Color::rgb(148, 163, 184), 0, false);
        self.draw_toggle(478, y + 14, on);
    }

    fn draw_row_pill(&mut self, y: i32, title: &str, sub: &str, val: &str) {
        let y = y - self.scroll_y;
        let hov = self.is_hover(162, y, 368, 48);
        self.canvas.fill_rounded_rect(
            162.0,
            y as f32,
            368.0,
            48.0,
            10.0,
            Color::rgba(255, 255, 255, if hov { 20 } else { 12 }),
        );
        self.canvas
            .draw_text(title, 176, y + 5, 246, 18, Color::rgb(241, 245, 249), 2, false);
        self.canvas
            .draw_text(sub, 176, y + 24, 246, 17, Color::rgb(148, 163, 184), 0, false);
        self.canvas.fill_rounded_rect(
            428.0,
            (y + 11) as f32,
            90.0,
            26.0,
            8.0,
            Color::rgba(56, 189, 248, if hov { 60 } else { 42 }),
        );
        self.canvas.draw_text_centered(
            val,
            428,
            y + 11,
            90,
            26,
            Color::rgb(125, 211, 252),
            0,
        );
    }

    fn max_scroll(&self) -> i32 {
        match self.cat {
            Category::General => 180,
            Category::Modules => 120,
            _ => 0,
        }
    }

    fn draw_row_stepper(&mut self, y: i32, title: &str, val: &str) {
        let y = y - self.scroll_y;
        self.canvas.fill_rounded_rect(
            162.0,
            y as f32,
            368.0,
            44.0,
            10.0,
            Color::rgba(255, 255, 255, 12),
        );
        self.canvas
            .draw_text(title, 176, y + 11, 220, 22, Color::rgb(241, 245, 249), 1, false);
        let h_minus = self.is_hover(410, y + 9, 26, 26);
        self.canvas.fill_rounded_rect(
            410.0,
            (y + 9) as f32,
            26.0,
            26.0,
            7.0,
            Color::rgba(255, 255, 255, if h_minus { 36 } else { 20 }),
        );
        self.canvas
            .draw_text_centered("-", 410, y + 9, 26, 26, Color::rgb(226, 232, 240), 1);
        self.canvas
            .draw_text_centered(val, 438, y + 9, 52, 26, Color::rgb(248, 250, 252), 2);
        let h_plus = self.is_hover(492, y + 9, 26, 26);
        self.canvas.fill_rounded_rect(
            492.0,
            (y + 9) as f32,
            26.0,
            26.0,
            7.0,
            Color::rgba(255, 255, 255, if h_plus { 36 } else { 20 }),
        );
        self.canvas
            .draw_text_centered("+", 492, y + 9, 26, 26, Color::rgb(226, 232, 240), 1);
    }

    fn render(&mut self, logical_w: i32, logical_h: i32) {
        self.canvas.begin(logical_w, logical_h);
        self.canvas.fill_rect_solid(Color::rgb(12, 14, 20));
        self.canvas.fill_rounded_rect(
            10.0,
            10.0,
            140.0,
            (logical_h - 20) as f32,
            12.0,
            Color::rgba(255, 255, 255, 8),
        );

        let cats = [
            (Category::General, i18n::tr(K::SetGeneral).into_owned(), 20),
            (Category::Behavior, i18n::tr(K::SetBehavior).into_owned(), 58),
            (Category::Lyrics, i18n::tr(K::SetLyrics).into_owned(), 96),
            (Category::Pomodoro, "Pomodoro".to_string(), 134),
            (Category::Water, i18n::tr(K::SetWater).into_owned(), 172),
            (Category::AskAi, "Ask AI".to_string(), 210),
            (Category::Modules, "Modules".to_string(), 248),
            (Category::About, i18n::tr(K::SetGuide).into_owned(), 286),
        ];
        for (c, lbl, cy) in cats {
            let act = self.cat == c;
            let hov = self.is_hover(18, cy, 124, 30);
            if act {
                self.canvas.fill_rounded_rect(
                    18.0,
                    cy as f32,
                    124.0,
                    30.0,
                    8.0,
                    Color::rgba(56, 189, 248, 45),
                );
            } else if hov {
                self.canvas.fill_rounded_rect(
                    18.0,
                    cy as f32,
                    124.0,
                    30.0,
                    8.0,
                    Color::rgba(255, 255, 255, 16),
                );
            }
            let ic = if act {
                Color::rgb(125, 211, 252)
            } else {
                Color::rgb(148, 163, 184)
            };
            match c {
                Category::General => self.canvas.draw_icon_gear(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::Behavior => self.canvas.draw_icon_speaker(32.0, cy as f32 + 15.0, 11.0, self.cfg.dnd_mode, ic),
                Category::Lyrics => self.canvas.draw_icon_note(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::Pomodoro => self.canvas.draw_icon_timer(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::Water => self.canvas.draw_icon_drop(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::AskAi => self.canvas.draw_icon_search(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::Modules => self.canvas.draw_icon_gear(32.0, cy as f32 + 15.0, 11.0, ic),
                Category::About => self.canvas.draw_icon_folder(32.0, cy as f32 + 15.0, 11.0, ic),
            }
            self.canvas.draw_text(&lbl, 46, cy, 88, 30, ic, 1, false);
        }

        self.canvas.draw_text(
            concat!("Notchi ", env!("CARGO_PKG_VERSION")),
            24,
            logical_h - 34,
            110,
            20,
            Color::rgb(148, 163, 184),
            0,
            false,
        );

        match self.cat {
            Category::General => {
                self.draw_row_toggle(
                    16,
                    &i18n::tr(K::SetAutostart),
                    &i18n::tr(K::SetAutostartSub),
                    config::is_autostart_enabled(),
                );
                self.draw_row_toggle(
                    72,
                    "Minimal Pill",
                    &i18n::tr(K::SetMinimalSub),
                    self.cfg.minimal_pill,
                );
                self.draw_row_toggle(
                    128,
                    &i18n::tr(K::SetFullscreen),
                    &i18n::tr(K::SetFullscreenSub),
                    self.cfg.hide_fullscreen,
                );
                self.draw_row_pill(
                    184,
                    &i18n::tr(K::SetOpacity),
                    &i18n::tr(K::SetOpacitySub),
                    &format!("{}%", self.cfg.opacity_pct),
                );
                let disp = if self.cfg.monitor_idx == 0 {
                    i18n::tr(K::Primary).into_owned()
                } else {
                    format!("Display {}", self.cfg.monitor_idx + 1)
                };
                self.draw_row_pill(
                    240,
                    &i18n::tr(K::SetDisplay),
                    &i18n::tr(K::SetDisplaySub),
                    &disp,
                );
                self.draw_row_pill(
                    296,
                    &i18n::tr(K::SetLanguage),
                    &i18n::tr(K::SetLanguageSub),
                    &i18n::current_name(),
                );
                self.draw_row_pill(
                    352,
                    "Font Size",
                    "Scale text size across the notch",
                    &format!("{}px", self.cfg.font_size_px),
                );
                self.draw_row_pill(
                    408,
                    "Window Size",
                    "Scale overall notch dimensions",
                    &format!("{}%", self.cfg.win_scale_pct),
                );
                self.draw_row_pill(
                    464,
                    &i18n::tr(K::SetResetPos),
                    &i18n::tr(K::SetResetPosSub),
                    "Reset",
                );
                let theme_lbl = match self.cfg.theme.as_str() {
                    "adaptive" => "Adaptive",
                    "midnight" => "Midnight",
                    "graphite" => "Graphite",
                    _ => "Obsidian",
                };
                self.draw_row_pill(
                    520,
                    "Notch Theme",
                    "Adaptive tints from active album art",
                    theme_lbl,
                );
            }
            Category::Behavior => {
                self.draw_row_toggle(
                    16,
                    &i18n::tr(K::SetDnd),
                    &i18n::tr(K::SetDndSub),
                    self.cfg.dnd_mode,
                );
                self.draw_row_toggle(
                    72,
                    &i18n::tr(K::SetHoverPeek),
                    &i18n::tr(K::SetHoverPeekSub),
                    self.cfg.hover_peek,
                );
                self.draw_row_toggle(
                    128,
                    &i18n::tr(K::SetChimes),
                    &i18n::tr(K::SetChimesSub),
                    self.cfg.chimes_enabled,
                );
                self.draw_row_toggle(
                    184,
                    &i18n::tr(K::SetRememberClip),
                    &i18n::tr(K::SetRememberClipSub),
                    self.cfg.remember_clipboard,
                );
                self.draw_row_toggle(
                    240,
                    &i18n::tr(K::SetRememberShelf),
                    &i18n::tr(K::SetRememberShelfSub),
                    self.cfg.remember_shelf,
                );
            }
            Category::Lyrics => {
                self.draw_row_toggle(
                    16,
                    "Synced Lyrics (LRCLIB)",
                    &i18n::tr(K::SetLyricsSub),
                    self.cfg.lyrics_enabled,
                );
                self.draw_row_pill(
                    72,
                    &i18n::tr(K::SetCollapsedLines),
                    &i18n::tr(K::SetCollapsedLinesSub),
                    &format!("{} lines", self.cfg.lyrics_lines),
                );
                let off = match self.cfg.lyrics_offset_ms {
                    0 => "0s",
                    300 => "+0.3s",
                    600 => "+0.6s",
                    _ => "+1.0s",
                };
                self.draw_row_pill(
                    128,
                    &i18n::tr(K::SetTimingOffset),
                    &i18n::tr(K::SetTimingOffsetSub),
                    off,
                );
            }
            Category::Pomodoro => {
                self.draw_row_stepper(16, "Focus Duration", &format!("{}m", self.cfg.pomo_focus_min));
                self.draw_row_stepper(68, "Short Break", &format!("{}m", self.cfg.pomo_short_min));
                self.draw_row_stepper(120, "Long Break", &format!("{}m", self.cfg.pomo_long_min));
                self.draw_row_pill(
                    172,
                    "Focus Today",
                    &format!(
                        "{} min ({} sessions)",
                        self.cfg.focus_today_min, self.cfg.focus_today_sessions
                    ),
                    "Reset",
                );
            }
            Category::Water => {
                self.draw_row_toggle(
                    16,
                    &i18n::tr(K::SetWaterRem),
                    &i18n::tr(K::SetWaterRemSub),
                    self.cfg.water_reminders,
                );
                self.draw_row_pill(
                    70,
                    &i18n::tr(K::SetDailyGoal),
                    &i18n::tr(K::SetDailyGoalSub),
                    &format!("{:.1} L", self.cfg.water_goal_ml as f32 / 1000.0),
                );
                self.draw_row_pill(
                    124,
                    &i18n::tr(K::SetBottleSize),
                    &i18n::tr(K::SetBottleSizeSub),
                    &format!("{} ml", self.cfg.water_bottle_ml),
                );
                let intv = if self.cfg.water_interval_min == 0 {
                    format!("Auto ({}m)", self.cfg.effective_water_interval_min())
                } else {
                    format!("Every {}m", self.cfg.water_interval_min)
                };
                self.draw_row_pill(
                    178,
                    &i18n::tr(K::SetWaterIntv),
                    &i18n::tr(K::SetWaterIntvSub),
                    &intv,
                );
                self.draw_row_stepper(232, "Active From", &format!("{:02}:00", self.cfg.water_start_hour));
                self.draw_row_stepper(284, "Active Until", &format!("{:02}:00", self.cfg.water_end_hour));

                self.canvas.fill_rounded_rect(
                    162.0,
                    342.0,
                    178.0,
                    30.0,
                    8.0,
                    Color::rgba(56, 189, 248, if self.is_hover(162, 342, 178, 30) { 60 } else { 42 }),
                );
                self.canvas.draw_text_centered(
                    "Test Alert",
                    162,
                    342,
                    178,
                    30,
                    Color::rgb(125, 211, 252),
                    0,
                );
                let (rbg, rfg, rlbl) = if self.water_reset_confirm {
                    (
                        Color::rgba(248, 113, 113, 55),
                        Color::rgb(252, 165, 165),
                        "Sure? Reset",
                    )
                } else {
                    (
                        Color::rgba(255, 255, 255, if self.is_hover(352, 342, 178, 30) { 28 } else { 16 }),
                        Color::rgb(203, 213, 225),
                        "Reset Today",
                    )
                };
                self.canvas
                    .fill_rounded_rect(352.0, 342.0, 178.0, 30.0, 8.0, rbg);
                self.canvas
                    .draw_text_centered(rlbl, 352, 342, 178, 30, rfg, 0);
            }
            Category::AskAi => {
                let prov_lbl = match self.cfg.ai_provider.as_str() {
                    "openai" => "OpenAI",
                    "groq" => "Groq",
                    "openrouter" => "OpenRouter",
                    "ollama" => "Ollama",
                    _ => "Gemini",
                };
                self.draw_row_pill(
                    16,
                    "AI Provider",
                    &format!("Default model: {}", crate::ai::default_model_for(&self.cfg.ai_provider)),
                    prov_lbl,
                );
                let key_disp = if !crate::ai::provider_requires_key(&self.cfg.ai_provider) {
                    "Not required (Local)".to_string()
                } else if self.cfg.gemini_api_key.is_empty() {
                    "Not set".to_string()
                } else {
                    let k = &self.cfg.gemini_api_key;
                    if k.len() > 8 {
                        format!("{}...{}", &k[..4], &k[k.len() - 4..])
                    } else {
                        "Set".to_string()
                    }
                };
                self.draw_row_pill(72, "API Key", &key_disp, "Paste Key");
                let mdl_disp = if self.cfg.ai_model.is_empty() {
                    format!("Default ({})", crate::ai::default_model_for(&self.cfg.ai_provider))
                } else {
                    self.cfg.ai_model.clone()
                };
                let mdl_btn = if self.cfg.ai_model.is_empty() { "Paste" } else { "Reset" };
                self.draw_row_pill(128, "Custom Model", &mdl_disp, mdl_btn);
                self.draw_row_pill(184, "Remove API Key", "Clear stored API key", "Remove");
                self.canvas.fill_rounded_rect(
                    162.0,
                    244.0,
                    368.0,
                    120.0,
                    10.0,
                    Color::rgba(255, 255, 255, 10),
                );
                self.canvas.draw_text(
                    "Smart Calc, Units, Currency & Commands",
                    176,
                    252,
                    340,
                    20,
                    Color::rgb(241, 245, 249),
                    2,
                    false,
                );
                self.canvas.draw_text(
                    "Try: 20% off 1,500,000  |  100 usd to idr  |  #38BDF8  |  ? rust",
                    176,
                    276,
                    340,
                    20,
                    Color::rgb(125, 211, 252),
                    0,
                    false,
                );
                self.canvas.draw_text(
                    "Slash: /shot  /ocr  /pick  /pin  /provider  /model  /tour  /help",
                    176,
                    302,
                    340,
                    20,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
                self.canvas.draw_text(
                    "AI: Gemini, OpenAI, Groq, OpenRouter & Local Ollama",
                    176,
                    328,
                    340,
                    20,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
            }
            Category::Modules => {
                self.draw_row_toggle(16, "Media & Synced Lyrics", "SMTC controls + lrclib.net", self.cfg.show_media);
                self.draw_row_toggle(72, "Focus (Pomodoro, To-Do)", "Timer, Stopwatch, To-Do & Notes", self.cfg.show_focus);
                self.draw_row_toggle(128, "Water Tracker", "Hydration log & reminders", self.cfg.show_water);
                self.draw_row_toggle(184, "File Shelf & Clipboard", "Drag files + clipboard history", self.cfg.show_shelf);
                self.draw_row_toggle(240, "Ask (Calc, Units, AI)", "Offline math, /commands & AI", self.cfg.show_ask);
                self.draw_row_toggle(296, "Quick Tools Dock", "Bottom bar: OCR, Shot, Color, Mic", self.cfg.show_quick_dock);
                self.draw_row_toggle(352, "Network Speed (↑/↓)", "Always show live upload & download speed", self.cfg.show_net_speed);
                self.draw_row_pill(
                    408,
                    "Speed Unit",
                    "Choose B/s (KB/s, MB/s) or bps (Mbps)",
                    if self.cfg.net_unit_bits { "bps" } else { "B/s" },
                );
                self.canvas.draw_text(
                    "At least one main tab stays enabled. Run /tour in Ask to reopen setup.",
                    166,
                    466 - self.scroll_y,
                    364,
                    22,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
            }
            Category::About => {
                self.canvas.fill_rounded_rect(
                    162.0,
                    16.0,
                    368.0,
                    268.0,
                    12.0,
                    Color::rgba(255, 255, 255, 10),
                );
                self.canvas.draw_text(
                    concat!("Notchi ", env!("CARGO_PKG_VERSION"), " | Living Notch for Windows"),
                    178,
                    28,
                    336,
                    24,
                    Color::rgb(248, 250, 252),
                    2,
                    false,
                );
                let tips = [
                    "• Click Notch: Quick Tools, Media, Focus, Water, Shelf, Ask",
                    "• Ctrl + Alt + Space: Ask AI, Calc, Currency & /commands",
                    "• Ctrl + Alt + S / T: Screenshot Snip / Smart Screen OCR",
                    "• Ctrl + Alt + P / M: Pin Window on Top / Toggle Mic Mute",
                    "• Shelf: Pin clips (★), drag files out, auto-save screenshots",
                    "• Pill Gestures: Scroll = Volume, Middle-click = Play/Pause",
                    "• Custom Langs: Drop <code>.ini into langs\\ folder",
                ];
                for (i, line) in tips.iter().enumerate() {
                    self.canvas.draw_text(
                        line,
                        178,
                        64 + i as i32 * 28,
                        336,
                        22,
                        Color::rgb(203, 213, 225),
                        0,
                        false,
                    );
                }

                self.canvas.fill_rounded_rect(
                    162.0,
                    298.0,
                    178.0,
                    32.0,
                    8.0,
                    Color::rgba(56, 189, 248, if self.is_hover(162, 298, 178, 32) { 60 } else { 42 }),
                );
                self.canvas.draw_text_centered(
                    "Open Config Folder",
                    162,
                    298,
                    178,
                    32,
                    Color::rgb(125, 211, 252),
                    0,
                );
                self.canvas.fill_rounded_rect(
                    352.0,
                    298.0,
                    178.0,
                    32.0,
                    8.0,
                    Color::rgba(255, 255, 255, if self.is_hover(352, 298, 178, 32) { 28 } else { 16 }),
                );
                self.canvas.draw_text_centered(
                    "Open langs/ (+Template)",
                    352,
                    298,
                    178,
                    32,
                    Color::rgb(203, 213, 225),
                    0,
                );

                if let Some(info) = crate::updater::get_pending() {
                    self.canvas.fill_rounded_rect(
                        162.0,
                        340.0,
                        368.0,
                        32.0,
                        8.0,
                        Color::rgba(52, 211, 153, if self.is_hover(162, 340, 368, 32) { 68 } else { 46 }),
                    );
                    self.canvas.draw_text_centered(
                        &format!("Restart to Update -> v{}", info.version),
                        162,
                        340,
                        368,
                        32,
                        Color::rgb(167, 243, 208),
                        0,
                    );
                } else {
                    self.canvas.fill_rounded_rect(
                        162.0,
                        340.0,
                        178.0,
                        32.0,
                        8.0,
                        Color::rgba(255, 255, 255, if self.is_hover(162, 340, 178, 32) { 28 } else { 16 }),
                    );
                    self.canvas.draw_text_centered(
                        &i18n::tr(K::SetCheckUpdate),
                        162,
                        340,
                        178,
                        32,
                        Color::rgb(203, 213, 225),
                        0,
                    );
                    let note = crate::updater::get_status()
                        .unwrap_or_else(|| self.status_note.clone());
                    if !note.is_empty() {
                        self.canvas.draw_text(
                            &note,
                            352,
                            346,
                            180,
                            22,
                            Color::rgb(125, 211, 252),
                            0,
                            false,
                        );
                    }
                }
                self.canvas.fill_rounded_rect(
                    162.0,
                    382.0,
                    178.0,
                    32.0,
                    8.0,
                    Color::rgba(255, 255, 255, if self.is_hover(162, 382, 178, 32) { 28 } else { 16 }),
                );
                self.canvas.draw_text_centered(
                    "Star on GitHub",
                    162,
                    382,
                    178,
                    32,
                    Color::rgb(203, 213, 225),
                    0,
                );
                self.canvas.fill_rounded_rect(
                    352.0,
                    382.0,
                    178.0,
                    32.0,
                    8.0,
                    Color::rgba(56, 189, 248, if self.is_hover(352, 382, 178, 32) { 60 } else { 42 }),
                );
                self.canvas.draw_text_centered(
                    "Sponsor Notchi",
                    352,
                    382,
                    178,
                    32,
                    Color::rgb(125, 211, 252),
                    0,
                );
            }
        }
    }

    fn is_over_interactive(&self) -> bool {
        let x = self.hover_x;
        let y = self.hover_y;
        if x < 152 {
            return (18..=142).contains(&x)
                && ((20..=50).contains(&y)
                    || (58..=88).contains(&y)
                    || (96..=126).contains(&y)
                    || (134..=164).contains(&y)
                    || (172..=202).contains(&y)
                    || (210..=240).contains(&y)
                    || (248..=278).contains(&y)
                    || (286..=316).contains(&y));
        }
        let sy = y + self.scroll_y;
        match self.cat {
            Category::General => {
                (162..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (72..=120).contains(&sy)
                        || (128..=176).contains(&sy)
                        || (184..=232).contains(&sy)
                        || (240..=288).contains(&sy)
                        || (296..=344).contains(&sy)
                        || (352..=400).contains(&sy)
                        || (408..=456).contains(&sy)
                        || (464..=512).contains(&sy)
                        || (520..=568).contains(&sy))
            }
            Category::Behavior => {
                (162..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (72..=120).contains(&sy)
                        || (128..=176).contains(&sy)
                        || (184..=232).contains(&sy)
                        || (240..=288).contains(&sy))
            }
            Category::Lyrics => {
                (162..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (72..=120).contains(&sy)
                        || (128..=176).contains(&sy))
            }
            Category::Pomodoro => {
                (((410..=436).contains(&x) || (492..=518).contains(&x))
                    && ((16..=60).contains(&sy)
                        || (68..=112).contains(&sy)
                        || (120..=164).contains(&sy)))
                    || ((172..=220).contains(&sy) && x >= 428 && x <= 530)
            }
            Category::Water => {
                ((162..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (70..=118).contains(&sy)
                        || (124..=172).contains(&sy)
                        || (178..=226).contains(&sy)))
                    || (((410..=436).contains(&x) || (492..=518).contains(&x))
                        && ((232..=276).contains(&sy) || (284..=328).contains(&sy)))
                    || ((342..=372).contains(&sy)
                        && ((162..=340).contains(&x) || (352..=530).contains(&x)))
            }
            Category::AskAi => {
                (428..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (72..=120).contains(&sy)
                        || (128..=176).contains(&sy)
                        || (184..=232).contains(&sy))
            }
            Category::Modules => {
                (428..=530).contains(&x)
                    && ((16..=64).contains(&sy)
                        || (72..=120).contains(&sy)
                        || (128..=176).contains(&sy)
                        || (184..=232).contains(&sy)
                        || (240..=288).contains(&sy)
                        || (296..=344).contains(&sy)
                        || (352..=400).contains(&sy)
                        || (408..=456).contains(&sy))
            }
            Category::About => {
                ((298..=330).contains(&sy)
                    && ((162..=340).contains(&x) || (352..=530).contains(&x)))
                    || ((340..=372).contains(&sy)
                        && (if crate::updater::get_pending().is_some() {
                            (162..=530).contains(&x)
                        } else {
                            (162..=340).contains(&x)
                        }))
                    || ((382..=414).contains(&sy)
                        && ((162..=340).contains(&x) || (352..=530).contains(&x)))
            }
        }
    }

    fn handle_click(&mut self, hwnd: HWND, x: i32, y: i32) {
        if x < 152 {
            let next = if (20..=50).contains(&y) {
                Some(Category::General)
            } else if (58..=88).contains(&y) {
                Some(Category::Behavior)
            } else if (96..=126).contains(&y) {
                Some(Category::Lyrics)
            } else if (134..=164).contains(&y) {
                Some(Category::Pomodoro)
            } else if (172..=202).contains(&y) {
                Some(Category::Water)
            } else if (210..=240).contains(&y) {
                Some(Category::AskAi)
            } else if (248..=278).contains(&y) {
                Some(Category::Modules)
            } else if (286..=316).contains(&y) {
                Some(Category::About)
            } else {
                None
            };
            if let Some(c) = next {
                self.cat = c;
                self.scroll_y = 0;
                self.water_reset_confirm = false;
                unsafe {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            return;
        }

        let y = y + self.scroll_y;
        match self.cat {
            Category::General => {
                if (16..=64).contains(&y) {
                    let cur = config::is_autostart_enabled();
                    config::set_autostart(!cur);
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                } else if (72..=120).contains(&y) {
                    self.cfg.minimal_pill = !self.cfg.minimal_pill;
                    self.notify_parent(hwnd);
                } else if (128..=176).contains(&y) {
                    self.cfg.hide_fullscreen = !self.cfg.hide_fullscreen;
                    self.notify_parent(hwnd);
                } else if (184..=232).contains(&y) {
                    self.cfg.opacity_pct = match self.cfg.opacity_pct {
                        40 => 60,
                        60 => 75,
                        75 => 90,
                        90 => 100,
                        _ => 40,
                    };
                    self.notify_parent(hwnd);
                } else if (240..=288).contains(&y) {
                    let count = count_monitors().max(1);
                    self.cfg.monitor_idx = (self.cfg.monitor_idx + 1) % count;
                    self.cfg.pos_offset_x = 0;
                    self.cfg.pos_offset_y = 0;
                    self.notify_parent(hwnd);
                } else if (296..=344).contains(&y) {
                    self.cfg.lang = i18n::cycle_lang(&self.cfg.lang);
                    self.notify_parent(hwnd);
                } else if (352..=400).contains(&y) {
                    self.cfg.font_size_px = match self.cfg.font_size_px {
                        11 => 12,
                        12 => 13,
                        13 => 14,
                        14 => 15,
                        15 => 16,
                        16 => 18,
                        _ => 11,
                    };
                    self.notify_parent(hwnd);
                } else if (408..=456).contains(&y) {
                    self.cfg.win_scale_pct = match self.cfg.win_scale_pct {
                        80 => 90,
                        90 => 100,
                        100 => 115,
                        115 => 130,
                        130 => 150,
                        _ => 80,
                    };
                    self.notify_parent(hwnd);
                } else if (464..=512).contains(&y) {
                    self.cfg.pos_offset_x = 0;
                    self.cfg.pos_offset_y = 0;
                    self.notify_parent(hwnd);
                } else if (520..=568).contains(&y) {
                    self.cfg.theme = match self.cfg.theme.as_str() {
                        "obsidian" => "adaptive",
                        "adaptive" => "midnight",
                        "midnight" => "graphite",
                        _ => "obsidian",
                    }
                    .to_string();
                    self.notify_parent(hwnd);
                }
            }
            Category::Behavior => {
                if (16..=64).contains(&y) {
                    self.cfg.dnd_mode = !self.cfg.dnd_mode;
                    self.notify_parent(hwnd);
                } else if (72..=120).contains(&y) {
                    self.cfg.hover_peek = !self.cfg.hover_peek;
                    self.notify_parent(hwnd);
                } else if (128..=176).contains(&y) {
                    self.cfg.chimes_enabled = !self.cfg.chimes_enabled;
                    self.notify_parent(hwnd);
                } else if (184..=232).contains(&y) {
                    self.cfg.remember_clipboard = !self.cfg.remember_clipboard;
                    if !self.cfg.remember_clipboard {
                        self.cfg.saved_clips.clear();
                    }
                    self.notify_parent(hwnd);
                } else if (240..=288).contains(&y) {
                    self.cfg.remember_shelf = !self.cfg.remember_shelf;
                    if !self.cfg.remember_shelf {
                        self.cfg.saved_shelf.clear();
                    }
                    self.notify_parent(hwnd);
                }
            }
            Category::Lyrics => {
                if (16..=64).contains(&y) {
                    self.cfg.lyrics_enabled = !self.cfg.lyrics_enabled;
                    self.notify_parent(hwnd);
                } else if (72..=120).contains(&y) {
                    self.cfg.lyrics_lines = match self.cfg.lyrics_lines {
                        1 => 2,
                        2 => 3,
                        3 => 5,
                        _ => 1,
                    };
                    self.notify_parent(hwnd);
                } else if (128..=176).contains(&y) {
                    self.cfg.lyrics_offset_ms = match self.cfg.lyrics_offset_ms {
                        0 => 300,
                        300 => 600,
                        600 => 1000,
                        _ => 0,
                    };
                    self.notify_parent(hwnd);
                }
            }
            Category::Pomodoro => {
                let delta = if (410..=436).contains(&x) {
                    -1
                } else if (492..=518).contains(&x) {
                    1
                } else {
                    0
                };
                if delta != 0 {
                    if (16..=60).contains(&y) {
                        self.cfg.pomo_focus_min =
                            (self.cfg.pomo_focus_min as i32 + delta * 5).clamp(5, 90) as u32;
                        self.notify_parent(hwnd);
                    } else if (68..=112).contains(&y) {
                        self.cfg.pomo_short_min =
                            (self.cfg.pomo_short_min as i32 + delta).clamp(1, 30) as u32;
                        self.notify_parent(hwnd);
                    } else if (120..=164).contains(&y) {
                        self.cfg.pomo_long_min =
                            (self.cfg.pomo_long_min as i32 + delta * 5).clamp(5, 60) as u32;
                        self.notify_parent(hwnd);
                    }
                } else if (172..=220).contains(&y) && x >= 428 {
                    self.cfg.focus_today_min = 0;
                    self.cfg.focus_today_sessions = 0;
                    self.notify_parent(hwnd);
                }
            }
            Category::Water => {
                if (16..=64).contains(&y) {
                    self.cfg.water_reminders = !self.cfg.water_reminders;
                    self.notify_parent(hwnd);
                } else if (70..=118).contains(&y) {
                    self.cfg.water_goal_ml = match self.cfg.water_goal_ml {
                        1500 => 2000,
                        2000 => 2500,
                        2500 => 3000,
                        _ => 1500,
                    };
                    self.notify_parent(hwnd);
                } else if (124..=172).contains(&y) {
                    self.cfg.water_bottle_ml = match self.cfg.water_bottle_ml {
                        250 => 350,
                        350 => 500,
                        500 => 750,
                        _ => 250,
                    };
                    self.cfg.water_bottle_rem_ml =
                        self.cfg.water_bottle_rem_ml.min(self.cfg.water_bottle_ml);
                    self.notify_parent(hwnd);
                } else if (178..=226).contains(&y) {
                    self.cfg.water_interval_min = match self.cfg.water_interval_min {
                        0 => 30,
                        30 => 45,
                        45 => 60,
                        60 => 90,
                        _ => 0,
                    };
                    self.notify_parent(hwnd);
                } else if (232..=276).contains(&y) {
                    let delta = if (410..=436).contains(&x) {
                        -1i32
                    } else if (492..=518).contains(&x) {
                        1i32
                    } else {
                        0
                    };
                    if delta != 0 {
                        self.cfg.water_start_hour =
                            (self.cfg.water_start_hour as i32 + delta).rem_euclid(24) as u8;
                        self.notify_parent(hwnd);
                    }
                } else if (284..=328).contains(&y) {
                    let delta = if (410..=436).contains(&x) {
                        -1i32
                    } else if (492..=518).contains(&x) {
                        1i32
                    } else {
                        0
                    };
                    if delta != 0 {
                        self.cfg.water_end_hour =
                            (self.cfg.water_end_hour as i32 + delta).rem_euclid(24) as u8;
                        self.notify_parent(hwnd);
                    }
                } else if (342..=372).contains(&y) {
                    if (162..=340).contains(&x) {
                        unsafe {
                            let _ = PostMessageW(
                                HWND(self.parent_hwnd as *mut _),
                                WM_APP_WATER_TEST,
                                None,
                                None,
                            );
                        }
                    } else if (352..=530).contains(&x) {
                        if self.water_reset_confirm {
                            self.water_reset_confirm = false;
                            self.cfg.water_ml_today = 0;
                            self.cfg.water_bottle_rem_ml = self.cfg.water_bottle_ml;
                            self.cfg.water_refills_today = 0;
                            self.notify_parent(hwnd);
                        } else {
                            self.water_reset_confirm = true;
                            unsafe {
                                let _ = InvalidateRect(hwnd, None, false);
                            }
                        }
                    }
                }
            }
            Category::AskAi => {
                if (16..=64).contains(&y) && x >= 428 {
                    self.cfg.ai_provider = match self.cfg.ai_provider.as_str() {
                        "gemini" => "openai",
                        "openai" => "groq",
                        "groq" => "openrouter",
                        "openrouter" => "ollama",
                        _ => "gemini",
                    }
                    .to_string();
                    self.notify_parent(hwnd);
                } else if (72..=120).contains(&y) && x >= 428 {
                    if let Some(txt) = read_clipboard_text() {
                        let k = txt.trim().to_string();
                        if !k.is_empty() {
                            self.cfg.gemini_api_key = k;
                            self.notify_parent(hwnd);
                        }
                    }
                } else if (128..=176).contains(&y) && x >= 428 {
                    if !self.cfg.ai_model.is_empty() {
                        self.cfg.ai_model.clear();
                        self.notify_parent(hwnd);
                    } else if let Some(txt) = read_clipboard_text() {
                        let m = txt.trim().to_string();
                        if !m.is_empty() {
                            self.cfg.ai_model = m;
                            self.notify_parent(hwnd);
                        }
                    }
                } else if (184..=232).contains(&y) && x >= 428 {
                    self.cfg.gemini_api_key.clear();
                    self.notify_parent(hwnd);
                }
            }
            Category::Modules => {
                if (16..=64).contains(&y) {
                    if !self.cfg.show_media || self.cfg.enabled_tab_count() > 1 {
                        self.cfg.show_media = !self.cfg.show_media;
                        self.notify_parent(hwnd);
                    }
                } else if (72..=120).contains(&y) {
                    if !self.cfg.show_focus || self.cfg.enabled_tab_count() > 1 {
                        self.cfg.show_focus = !self.cfg.show_focus;
                        self.notify_parent(hwnd);
                    }
                } else if (128..=176).contains(&y) {
                    if !self.cfg.show_water || self.cfg.enabled_tab_count() > 1 {
                        self.cfg.show_water = !self.cfg.show_water;
                        self.notify_parent(hwnd);
                    }
                } else if (184..=232).contains(&y) {
                    if !self.cfg.show_shelf || self.cfg.enabled_tab_count() > 1 {
                        self.cfg.show_shelf = !self.cfg.show_shelf;
                        self.notify_parent(hwnd);
                    }
                } else if (240..=288).contains(&y) {
                    if !self.cfg.show_ask || self.cfg.enabled_tab_count() > 1 {
                        self.cfg.show_ask = !self.cfg.show_ask;
                        self.notify_parent(hwnd);
                    }
                } else if (296..=344).contains(&y) {
                    self.cfg.show_quick_dock = !self.cfg.show_quick_dock;
                    self.notify_parent(hwnd);
                } else if (352..=400).contains(&y) {
                    self.cfg.show_net_speed = !self.cfg.show_net_speed;
                    self.notify_parent(hwnd);
                } else if (408..=456).contains(&y) {
                    self.cfg.net_unit_bits = !self.cfg.net_unit_bits;
                    self.notify_parent(hwnd);
                }
            }
            Category::About => {
                if (298..=330).contains(&y) {
                    if (162..=340).contains(&x) {
                        let p = config::config_path();
                        if let Some(dir) = p.parent() {
                            let _ = std::fs::create_dir_all(dir);
                            shell_open(&dir.to_string_lossy());
                        }
                    } else if (352..=530).contains(&x) {
                        let dir = i18n::export_template();
                        self.status_note = format!("Saved template.ini in {}", dir.display());
                        shell_open(&dir.to_string_lossy());
                        unsafe {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                    }
                } else if (340..=372).contains(&y) && (162..=530).contains(&x) {
                    if crate::updater::get_pending().is_some() {
                        if crate::updater::apply_staged_update(true) {
                            unsafe {
                                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(
                                    HWND(self.parent_hwnd as *mut _),
                                );
                            }
                        }
                    } else if (162..=340).contains(&x) {
                        crate::updater::check_now_async(self.parent_hwnd);
                    }
                } else if (382..=414).contains(&y) {
                    if (162..=340).contains(&x) {
                        shell_open("https://github.com/muhcahyo2/notchi");
                    } else if (352..=530).contains(&x) {
                        shell_open("https://github.com/sponsors/muhcahyo2");
                    }
                }
            }
        }
    }
}

fn shell_open(target: &str) {
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let f: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(f.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}

fn count_monitors() -> u8 {
    unsafe extern "system" fn cb(
        _hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let cnt = &mut *(data.0 as *mut u8);
        *cnt = cnt.saturating_add(1);
        BOOL(1)
    }
    let mut count = 0u8;
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut count as *mut u8 as isize));
    }
    count
}

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let mut res = None;
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
            let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 512 {
                    len += 1;
                }
                res = Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)));
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
            }
        }
        let _ = CloseClipboard();
        res
    }
}

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let pw = (rc.right - rc.left).max(1);
            let ph = (rc.bottom - rc.top).max(1);
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                let s = st.canvas.scale.max(0.01);
                let lw = (pw as f32 / s).round() as i32;
                let lh = (ph as f32 / s).round() as i32;
                st.render(lw, lh);
                st.canvas.blit_to_hdc(hdc);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                if !st.tracking_leave {
                    st.tracking_leave = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                let s = st.canvas.scale.max(0.01);
                st.hover_x = (px as f32 / s).round() as i32;
                st.hover_y = (py as f32 / s).round() as i32;
                let over_btn = st.is_over_interactive();
                let cur_id = if over_btn { IDC_HAND } else { IDC_ARROW };
                if let Ok(hc) = LoadCursorW(None, cur_id) {
                    SetCursor(hc);
                }
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                st.tracking_leave = false;
                st.hover_x = -1;
                st.hover_y = -1;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as i32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                let s = st.canvas.scale.max(0.01);
                let lx = (px as f32 / s).round() as i32;
                let ly = (py as f32 / s).round() as i32;
                st.handle_click(hwnd, lx, ly);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                let step = if delta < 0 { 36 } else { -36 };
                let max_s = st.max_scroll();
                st.scroll_y = (st.scroll_y + step).clamp(0, max_s);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if let Some(st) = (*std::ptr::addr_of_mut!(SETTINGS_STATE)).as_mut() {
                let order = [
                    Category::General,
                    Category::Behavior,
                    Category::Lyrics,
                    Category::Pomodoro,
                    Category::Water,
                    Category::AskAi,
                    Category::Modules,
                    Category::About,
                ];
                let cur = order.iter().position(|&c| c == st.cat).unwrap_or(0);
                let next = if vk == VK_DOWN.0 {
                    Some(order[(cur + 1) % order.len()])
                } else if vk == VK_UP.0 {
                    Some(order[(cur + order.len() - 1) % order.len()])
                } else if (b'1' as u16..=b'8' as u16).contains(&vk) {
                    Some(order[(vk - b'1' as u16) as usize])
                } else {
                    None
                };
                if let Some(c) = next {
                    st.cat = c;
                    st.scroll_y = 0;
                    st.water_reset_confirm = false;
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            SETTINGS_HWND = HWND(std::ptr::null_mut());
            SETTINGS_STATE = None;
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
pub fn render_snapshot_bgra(scale: f32) -> (i32, i32, Vec<u8>) {
    let mut cfg = Config::default();
    cfg.lang = "en".to_string();
    let w = (560.0 * scale).round() as i32;
    let h = (456.0 * scale).round() as i32;
    let mut canvas = Canvas::new(w, h);
    canvas.set_scale(scale);
    let mut st = SettingsState {
        parent_hwnd: 0,
        canvas,
        cfg,
        cat: Category::General,
        water_reset_confirm: false,
        hover_x: -1,
        hover_y: -1,
        scroll_y: 0,
        tracking_leave: false,
        status_note: String::new(),
    };
    st.render(560, 456);
    st.canvas.snapshot_bgra()
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
mod imp {
    use super::*;

    pub fn refresh() {}

    pub fn open(_parent_hwnd_raw: usize, cfg: Config) {
        cfg.save();
        let path = config::config_path();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&path).spawn();
        #[cfg(not(target_os = "macos"))]
        let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
    }
}

#[cfg(unix)]
pub use imp::*;
