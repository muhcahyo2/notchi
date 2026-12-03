#![windows_subsystem = "windows"]
#![cfg_attr(not(windows), allow(dead_code))]

mod ai;
mod audio;
mod calc;
mod canvas;
mod config;
mod drag;
mod i18n;
#[cfg(target_os = "linux")]
mod linux_host;
mod lyrics;
mod media;
mod net;
mod ocr;
mod settings;
mod sys;
mod tray;
mod updater;

use canvas::{Canvas, Color};
use config::Config;
use i18n::K;
use lyrics::{LyricsData, LyricsStatus};
use media::{MediaCmd, MediaState, ART_SIZE};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use sys::{HICON, HMONITOR, HWND, RECT};

#[cfg(unix)]
#[derive(Clone, Copy)]
struct LPARAM(pub isize);

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
#[cfg(windows)]
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener,
};
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
#[cfg(windows)]
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
#[cfg(windows)]
use windows::Win32::System::Threading::CreateMutexW;
#[cfg(windows)]
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
#[cfg(windows)]
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, TrackMouseEvent, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
    TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE,
    VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB,
};
#[cfg(windows)]
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, SHQueryUserNotificationState, ShellExecuteW,
    HDROP, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW, GetForegroundWindow,
    GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextW, IsWindow,
    KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongW, SetWindowPos, ShowWindow, TranslateMessage,
    EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, MSG, SM_CXSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, WINEVENT_OUTOFCONTEXT, WM_ACTIVATE,
    WM_CHAR, WM_CLIPBOARDUPDATE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DROPFILES, WM_HOTKEY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZE, WS_POPUP, WS_THICKFRAME,
};

const HOTKEY_ASK: i32 = 1;
const HOTKEY_OCR: i32 = 2;
const HOTKEY_MIC: i32 = 3;
const HOTKEY_PIN: i32 = 4;
const HOTKEY_SHOT: i32 = 5;

const TIMER_ANIM: usize = 1;
const TIMER_HUD: usize = 2;
const TIMER_POMO: usize = 3;
const TIMER_TRIM: usize = 4;
const TIMER_LYRICS: usize = 5;
const TIMER_MINUTE: usize = 6;
const TIMER_PEEK: usize = 7;
const TIMER_QUICK: usize = 8;
const TIMER_CAPS: usize = 9;
const TIMER_NET: usize = 10;

const CF_UNICODETEXT: u32 = 13;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_APMPOWERSTATUSCHANGE: usize = 0x000A;
const WM_DPICHANGED: u32 = 0x02E0;
const WA_INACTIVE: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NotchMode {
    Collapsed,
    Hud,
    Expanded,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Media,
    Focus,
    Water,
    Shelf,
    Ask,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HudKind {
    Volume,
    Toast,
    WaterAlert,
    PomoAlert,
    PowerAlert,
    UpdateReady,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PomoPhase {
    Focus,
    ShortBreak,
    LongBreak,
    Stopwatch,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusRightTab {
    Todo,
    Notes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AskMode {
    Ask,
    Translate,
    Grammar,
    Summarize,
}

struct AppState {
    hwnd: HWND,
    canvas: Canvas,
    cfg: Config,
    mode: NotchMode,
    tab: Tab,
    hud_kind: HudKind,
    toast_text: String,

    cur_w: f32,
    cur_h: f32,
    target_w: f32,
    target_h: f32,
    animating: bool,
    hover_x: i32,
    hover_y: i32,
    tracking_leave: bool,
    peek_timer_on: bool,
    lyrics_tick: u8,

    media_tx: Option<Sender<MediaCmd>>,
    media: MediaState,
    lyrics: LyricsData,
    lyrics_timer_on: bool,
    net_sampler: net::NetSampler,
    net_timer_on: bool,
    net_up_text: String,
    net_down_text: String,
    last_lyric_idx: Option<usize>,
    lyric_anim: f32,

    shelf_files: Vec<PathBuf>,
    clip_history: VecDeque<String>,
    shelf_file_scroll: usize,
    shelf_clip_scroll: usize,
    drag_pending: Option<(usize, i32, i32)>,
    win_drag_start: Option<(i32, i32, i32, i32)>,
    win_dragging: bool,
    win_resize_start: Option<(i32, i32, u8)>,
    win_resizing: bool,

    pomo_running: bool,
    pomo_phase: PomoPhase,
    pomo_secs: u32,
    pomo_total_secs: u32,
    quick_timer_secs: u32,
    quick_timer_label: String,
    focus_right: FocusRightTab,

    water_mins_since_rem: u32,
    water_snooze_mins: u32,
    water_reset_confirm: bool,

    todo_adding: bool,
    todo_draft: String,
    todo_cursor: usize,

    notes_editing: bool,
    notes_cursor: usize,

    ask_input: String,
    ask_cursor: usize,
    ask_sel_all: bool,
    ask_answer: String,
    ask_loading: bool,
    ask_mode: AskMode,

    last_ac_line: u8,
    low_batt_warned: bool,
    power_pct: u8,
    power_charging: bool,
    has_battery: bool,

    cf_exclude_mon: u32,
    cf_can_history: u32,

    tray_icon: HICON,
    taskbar_created_msg: u32,
    hidden_fs: bool,
    mic_active: bool,
    cam_active: bool,
    caps_on: bool,
    keep_awake: bool,
    awake_rem_mins: u32,
    mic_muted: bool,
    todo_scroll: usize,
    last_foreign_hwnd: HWND,
    onboarding_step: u8,
}

static mut APP: Option<Box<AppState>> = None;
static mut MAIN_HWND: HWND = HWND(std::ptr::null_mut());

fn app() -> &'static mut AppState {
    unsafe { (*std::ptr::addr_of_mut!(APP)).as_mut().unwrap() }
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn byte_idx_of_char(s: &str, cidx: usize) -> usize {
    s.char_indices()
        .nth(cidx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn edit_insert(s: &mut String, cur: &mut usize, ch: char) {
    let c = (*cur).min(char_len(s));
    let bi = byte_idx_of_char(s, c);
    s.insert(bi, ch);
    *cur = c + 1;
}

fn edit_insert_str(s: &mut String, cur: &mut usize, ins: &str) {
    let c = (*cur).min(char_len(s));
    let bi = byte_idx_of_char(s, c);
    s.insert_str(bi, ins);
    *cur = c + char_len(ins);
}

fn edit_backspace(s: &mut String, cur: &mut usize, ctrl: bool) {
    let mut c = (*cur).min(char_len(s));
    if c == 0 {
        return;
    }
    if ctrl {
        let chars: Vec<char> = s.chars().collect();
        let mut target = c;
        while target > 0 && chars[target - 1] == ' ' {
            target -= 1;
        }
        while target > 0 && chars[target - 1] != ' ' {
            target -= 1;
        }
        let b0 = byte_idx_of_char(s, target);
        let b1 = byte_idx_of_char(s, c);
        s.replace_range(b0..b1, "");
        *cur = target;
    } else {
        c -= 1;
        let b0 = byte_idx_of_char(s, c);
        let b1 = byte_idx_of_char(s, c + 1);
        s.replace_range(b0..b1, "");
        *cur = c;
    }
}

fn edit_delete(s: &mut String, cur: &mut usize) {
    let c = (*cur).min(char_len(s));
    if c < char_len(s) {
        let b0 = byte_idx_of_char(s, c);
        let b1 = byte_idx_of_char(s, c + 1);
        s.replace_range(b0..b1, "");
    }
}

impl AppState {
    fn chime(&self) {
        if self.cfg.chimes_enabled && !self.cfg.dnd_mode {
            sys::chime();
        }
    }

    fn compute_window_pos(&self, w: i32, h: i32, s: f32) -> (i32, i32, i32, i32) {
        let monitors = enumerate_monitors();
        self.compute_window_pos_with(&monitors, w, h, s)
    }

    fn compute_window_pos_with(
        &self,
        monitors: &[(Option<HMONITOR>, RECT)],
        w: i32,
        h: i32,
        s: f32,
    ) -> (i32, i32, i32, i32) {
        let (_, anchor_mon) = pick_target_monitor(monitors, self.cfg.monitor_idx);
        let pw = (w as f32 * s).round() as i32;
        let ph = (h as f32 * s).round() as i32;
        let base_x = anchor_mon.left + ((anchor_mon.right - anchor_mon.left) - pw) / 2;
        let base_y = anchor_mon.top + (8.0 * s).round() as i32;
        let rects: Vec<RECT> = monitors.iter().map(|(_, r)| *r).collect();
        let (sx, sy) = clamp_to_monitors(
            &rects,
            base_x + self.cfg.pos_offset_x,
            base_y + self.cfg.pos_offset_y,
            pw,
            ph,
        );
        (sx, sy, base_x, base_y)
    }

    fn finish_window_drag(&mut self) {
        self.win_dragging = false;
        self.win_drag_start = None;
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
        let w = self.cur_w.round().max(100.0) as i32;
        let h = self.cur_h.round().max(22.0) as i32;
        let (sx, sy, base_x, base_y) = self.compute_window_pos(w, h, self.canvas.scale);
        self.cfg.pos_offset_x = sx - base_x;
        self.cfg.pos_offset_y = sy - base_y;
        self.cfg.save();
    }

    fn sync_monitor_dpi(&mut self) {
        let monitors = enumerate_monitors();
        self.sync_monitor_dpi_with(&monitors);
    }

    fn sync_monitor_dpi_with(&mut self, monitors: &[(Option<HMONITOR>, RECT)]) {
        #[cfg(not(windows))]
        {
            let _ = monitors;
            self.canvas.set_scale(self.cfg.win_scale_pct as f32 / 100.0);
        }
        #[cfg(windows)]
        {
            let w = self.cur_w.round().max(100.0) as i32;
            let h = self.cur_h.round().max(22.0) as i32;
            let s = self.canvas.scale.max(0.01);
            let (sx, sy, _, _) = self.compute_window_pos_with(monitors, w, h, s);
            let pw = (w as f32 * s).round() as i32;
            let ph = (h as f32 * s).round() as i32;
            unsafe {
                let hmon = MonitorFromPoint(
                    windows::Win32::Foundation::POINT {
                        x: sx + pw / 2,
                        y: sy + ph / 2,
                    },
                    MONITOR_DEFAULTTONEAREST,
                );
                let mut dx = 96u32;
                let mut dy = 96u32;
                if !hmon.0.is_null()
                    && GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok()
                    && dx >= 96
                {
                    self.canvas
                        .set_scale((dx as f32 / 96.0) * (self.cfg.win_scale_pct as f32 / 100.0));
                    return;
                }
                let dpi = GetDpiForWindow(self.hwnd);
                if dpi >= 96 {
                    self.canvas
                        .set_scale((dpi as f32 / 96.0) * (self.cfg.win_scale_pct as f32 / 100.0));
                }
            }
        }
    }

    fn show_collapsed_lyrics(&self) -> bool {
        self.cfg.lyrics_enabled
            && self.media.is_playing
            && self.lyrics.status == LyricsStatus::Ready
            && self.lyrics.is_synced
    }

    fn collapsed_size(&self) -> (f32, f32) {
        let (mut w, h) = if self.show_collapsed_lyrics() {
            match self.cfg.lyrics_lines {
                1 => (280.0, 36.0),
                2 => (280.0, 56.0),
                5 => (300.0, 114.0),
                _ => (280.0, 76.0),
            }
        } else if self.cfg.minimal_pill {
            (140.0, 26.0)
        } else {
            (208.0, 32.0)
        };
        if self.cfg.show_net_speed {
            w += 58.0;
        }
        (w, h)
    }

    fn expanded_height(&self) -> f32 {
        if self.onboarding_step > 0 || self.cfg.show_quick_dock {
            282.0
        } else {
            240.0
        }
    }

    fn visible_tabs(&self) -> Vec<(Tab, String, i32)> {
        let mut out = Vec::new();
        let all = [
            (self.cfg.show_media, Tab::Media, i18n::tr(K::TabMedia).into_owned()),
            (self.cfg.show_focus, Tab::Focus, i18n::tr(K::TabFocus).into_owned()),
            (self.cfg.show_water, Tab::Water, i18n::tr(K::TabWater).into_owned()),
            (self.cfg.show_shelf, Tab::Shelf, i18n::tr(K::TabShelf).into_owned()),
            (self.cfg.show_ask, Tab::Ask, i18n::tr(K::TabAsk).into_owned()),
        ];
        for (enabled, t, name) in all {
            if enabled {
                let tx = 14 + (out.len() as i32) * 76;
                out.push((t, name, tx));
            }
        }
        if out.is_empty() {
            out.push((Tab::Media, i18n::tr(K::TabMedia).into_owned(), 14));
        }
        out
    }

    fn ensure_valid_tab(&mut self) {
        let vis = self.visible_tabs();
        if !vis.iter().any(|(t, _, _)| *t == self.tab) {
            self.tab = vis[0].0;
        }
    }

    fn set_mode(&mut self, mode: NotchMode) {
        self.mode = mode;
        let (tw, th) = match mode {
            NotchMode::Collapsed => self.collapsed_size(),
            NotchMode::Hud => {
                let (mut w, h) = match self.hud_kind {
                    HudKind::WaterAlert | HudKind::UpdateReady => (320.0, 50.0),
                    HudKind::PomoAlert => (300.0, 50.0),
                    HudKind::PowerAlert => (230.0, 38.0),
                    _ => (240.0, 38.0),
                };
                if self.cfg.show_net_speed {
                    w += 58.0;
                }
                (w, h)
            }
            NotchMode::Expanded => (
                if self.cfg.show_net_speed { 522.0 } else { 468.0 },
                self.expanded_height(),
            ),
        };
        self.target_w = tw;
        self.target_h = th;

        if mode != NotchMode::Expanded {
            self.todo_adding = false;
            self.notes_editing = false;
            self.drag_pending = None;
            self.set_no_activate(true);
        }
        if mode == NotchMode::Collapsed {
            sys::set_timer(self.hwnd, TIMER_TRIM, 3000);
        } else {
            sys::kill_timer(self.hwnd, TIMER_TRIM);
        }
        self.sync_lyrics_timer();
        self.start_anim();
    }

    fn set_no_activate(&self, no_act: bool) {
        #[cfg(not(windows))]
        let _ = no_act;
        #[cfg(windows)]
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let next = if no_act {
                ex | WS_EX_NOACTIVATE.0
            } else {
                ex & !WS_EX_NOACTIVATE.0
            };
            if next != ex {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, next as i32);
            }
            if !no_act {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }

    fn start_anim(&mut self) {
        if !self.animating {
            self.animating = true;
            sys::set_timer(self.hwnd, TIMER_ANIM, 16);
        }
    }

    fn sync_lyrics_timer(&mut self) {
        let should_run = self.show_collapsed_lyrics()
            && (self.mode == NotchMode::Collapsed
                || (self.mode == NotchMode::Expanded && self.tab == Tab::Media));
        if should_run && !self.lyrics_timer_on {
            self.lyrics_timer_on = true;
            sys::set_timer(self.hwnd, TIMER_LYRICS, 250);
        } else if !should_run && self.lyrics_timer_on {
            self.lyrics_timer_on = false;
            sys::kill_timer(self.hwnd, TIMER_LYRICS);
        }
    }

    fn sync_net_timer(&mut self) {
        let should_run = self.cfg.show_net_speed && !self.hidden_fs;
        if should_run && !self.net_timer_on {
            self.net_timer_on = true;
            self.net_sampler.reset();
            self.sample_net_speed();
            sys::set_timer(self.hwnd, TIMER_NET, 1000);
        } else if !should_run && self.net_timer_on {
            self.net_timer_on = false;
            sys::kill_timer(self.hwnd, TIMER_NET);
        }
    }

    fn sample_net_speed(&mut self) -> bool {
        let (down, up) = self.net_sampler.sample();
        let new_up = format!("↑{}", net::format_speed(up, self.cfg.net_unit_bits));
        let new_down = format!("↓{}", net::format_speed(down, self.cfg.net_unit_bits));
        if new_up != self.net_up_text || new_down != self.net_down_text {
            self.net_up_text = new_up;
            self.net_down_text = new_down;
            true
        } else {
            false
        }
    }

    fn draw_net_speed_badge(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.canvas.fill_rounded_rect(
            x as f32,
            (y + 4) as f32,
            1.0,
            (h - 8).max(8) as f32,
            0.5,
            Color::rgba(255, 255, 255, 28),
        );
        let up_txt = self.net_up_text.clone();
        let down_txt = self.net_down_text.clone();
        let half = (h / 2).max(11);
        self.canvas.draw_text(
            &up_txt,
            x + 6,
            y,
            w - 8,
            half,
            Color::rgb(52, 211, 153),
            0,
            false,
        );
        self.canvas.draw_text(
            &down_txt,
            x + 6,
            y + half - 1,
            w - 8,
            half,
            Color::rgb(56, 189, 248),
            0,
            false,
        );
    }

    fn show_hud(&mut self, kind: HudKind, msg: Option<String>) {
        if self.cfg.dnd_mode && matches!(kind, HudKind::WaterAlert | HudKind::PomoAlert) {
            return;
        }
        if self.mode == NotchMode::Expanded
            && matches!(kind, HudKind::Volume | HudKind::Toast | HudKind::PowerAlert)
        {
            if let Some(m) = msg {
                self.toast_text = m;
            }
            self.render();
            return;
        }
        self.hud_kind = kind;
        if let Some(m) = msg {
            self.toast_text = m;
        }
        self.set_mode(NotchMode::Hud);
        let timeout = match kind {
            HudKind::WaterAlert | HudKind::PomoAlert => 15000,
            HudKind::UpdateReady => 20000,
            _ => 1800,
        };
        sys::set_timer(self.hwnd, TIMER_HUD, timeout);
    }

    fn set_pomo_phase(&mut self, phase: PomoPhase) {
        self.pomo_running = false;
        sys::kill_timer(self.hwnd, TIMER_POMO);
        self.pomo_phase = phase;
        let mins = match phase {
            PomoPhase::Focus => self.cfg.pomo_focus_min,
            PomoPhase::ShortBreak => self.cfg.pomo_short_min,
            PomoPhase::LongBreak => self.cfg.pomo_long_min,
            PomoPhase::Stopwatch => 0,
        };
        self.pomo_total_secs = mins * 60;
        self.pomo_secs = if phase == PomoPhase::Stopwatch {
            0
        } else {
            self.pomo_total_secs
        };
    }

    fn record_drink(&mut self) {
        self.cfg.ensure_today();
        let sip = if self.cfg.water_bottle_rem_ml > 0 {
            self.cfg.water_bottle_rem_ml.min(250)
        } else {
            250
        };
        self.cfg.water_ml_today += sip;
        self.cfg.water_bottle_rem_ml = self.cfg.water_bottle_rem_ml.saturating_sub(sip);
        self.water_mins_since_rem = 0;
        self.water_snooze_mins = 0;
        self.cfg.save();
    }

    fn record_refill(&mut self) {
        self.cfg.ensure_today();
        self.cfg.water_bottle_rem_ml = self.cfg.water_bottle_ml;
        self.cfg.water_refills_today += 1;
        self.water_mins_since_rem = 0;
        self.water_snooze_mins = 0;
        self.cfg.save();
    }

    fn active_lyric_index(&self) -> Option<usize> {
        if !self.cfg.lyrics_enabled || self.lyrics.status != LyricsStatus::Ready {
            return None;
        }
        if !self.lyrics.is_synced {
            return if self.lyrics.lines.is_empty() {
                None
            } else {
                Some(0)
            };
        }
        let pos = self.media.estimated_position_ms() as i64 + self.cfg.lyrics_offset_ms as i64;
        lyrics::current_line_index(&self.lyrics.lines, pos.max(0) as u64)
    }

    fn is_hover(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.hover_x >= x && self.hover_x <= x + w && self.hover_y >= y && self.hover_y <= y + h
    }

    fn set_keep_awake(&mut self, enable: bool, mins: u32) {
        self.keep_awake = enable;
        self.awake_rem_mins = if enable { mins } else { 0 };
        sys::set_keep_awake(enable);
    }

    fn combined_clips(&self) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = self
            .cfg
            .pinned_clips
            .iter()
            .map(|s| (true, s.clone()))
            .collect();
        for c in &self.clip_history {
            if !self.cfg.pinned_clips.contains(c) {
                out.push((false, c.clone()));
            }
        }
        out
    }

    fn render(&mut self) {
        if self.hidden_fs {
            return;
        }
        let w = self.cur_w.round().max(100.0) as i32;
        let h = self.cur_h.round().max(22.0) as i32;

        let monitors = enumerate_monitors();
        self.sync_monitor_dpi_with(&monitors);
        self.render_to_canvas(w, h);

        let (sx, sy, _, _) = self.compute_window_pos_with(&monitors, w, h, self.canvas.scale);
        self.canvas.present(self.hwnd, sx, sy);
        #[cfg(windows)]
        unsafe {
            ensure_topmost(self.hwnd);
        }
    }

    fn render_to_canvas(&mut self, w: i32, h: i32) {
        self.canvas
            .set_font_scale((self.cfg.font_size_px as f32) / 13.0);
        self.canvas.begin(w, h);
        let bg_a = ((245u32 * self.cfg.opacity_pct as u32) / 100).clamp(60, 250) as u8;
        let bot_a = ((248u32 * self.cfg.opacity_pct as u32) / 100).clamp(64, 252) as u8;
        let hov_coll = self.mode == NotchMode::Collapsed && self.hover_x >= 0;
        let border_a = if hov_coll {
            90
        } else {
            ((34u32 * self.cfg.opacity_pct as u32) / 100).clamp(14, 40) as u8
        };
        let (base_top, base_bot) = match self.cfg.theme.as_str() {
            "midnight" => ((14u8, 22u8, 38u8), (9u8, 14u8, 24u8)),
            "graphite" => ((24u8, 24u8, 28u8), (15u8, 15u8, 18u8)),
            "adaptive" => {
                if let Some((ar, ag, ab)) =
                    self.media.art.as_deref().and_then(sample_album_art_rgb)
                {
                    let blend = |b: u8, t: u8| -> u8 {
                        ((b as u16 * 84 + t as u16 * 16) / 100) as u8
                    };
                    (
                        (blend(16, ar), blend(19, ag), blend(27, ab)),
                        (blend(10, ar), blend(12, ag), blend(18, ab)),
                    )
                } else {
                    ((16, 19, 27), (10, 12, 18))
                }
            }
            _ => ((16, 19, 27), (10, 12, 18)),
        };
        let top_bg = Color::rgba(base_top.0, base_top.1, base_top.2, bg_a);
        let bot_bg = Color::rgba(base_bot.0, base_bot.1, base_bot.2, bot_a);
        let border = if hov_coll {
            Color::rgba(125, 211, 252, border_a)
        } else if self.cfg.theme == "adaptive" {
            if let Some((ar, ag, ab)) = self.media.art.as_deref().and_then(sample_album_art_rgb) {
                Color::rgba(ar, ag, ab, border_a.saturating_add(16))
            } else {
                Color::rgba(255, 255, 255, border_a)
            }
        } else {
            Color::rgba(255, 255, 255, border_a)
        };
        let r = if self.mode == NotchMode::Expanded {
            20.0
        } else if self.mode == NotchMode::Collapsed && self.show_collapsed_lyrics() {
            18.0
        } else {
            (h as f32) * 0.5
        };

        self.canvas
            .fill_rounded_rect_grad(0.0, 0.0, w as f32, h as f32, r, top_bg, bot_bg);
        self.canvas
            .stroke_rounded_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, r, 1.0, border);

        match self.mode {
            NotchMode::Collapsed => self.draw_collapsed(w, h),
            NotchMode::Hud => self.draw_hud(w, h),
            NotchMode::Expanded => self.draw_expanded(w, h),
        }
    }

    fn draw_lyrics_lines(&mut self, x: i32, y: i32, w: i32, line_count: u8) {
        let cur = self.active_lyric_index();
        let ease = 1.0 - (1.0 - self.lyric_anim).powi(3);
        let slide_y = ((1.0 - ease) * 12.0).round() as i32;
        let act_a = (110.0 + 145.0 * ease).clamp(0.0, 255.0) as u8;
        let dim_a = (90.0 + 130.0 * ease).clamp(0.0, 255.0) as u8;

        let line_at = |offset: isize| -> String {
            let idx = match cur {
                Some(i) => (i as isize) + offset,
                None => offset,
            };
            if idx < 0 {
                String::new()
            } else {
                self.lyrics
                    .lines
                    .get(idx as usize)
                    .map(|l| l.1.clone())
                    .unwrap_or_default()
            }
        };

        let offsets: &[isize] = match line_count {
            1 => &[0],
            2 => &[0, 1],
            5 => &[-2, -1, 0, 1, 2],
            _ => &[-1, 0, 1],
        };
        let step = if line_count == 5 { 20 } else { 22 };
        for (row, &off) in offsets.iter().enumerate() {
            let txt = if off == 0 && cur.is_none() {
                "♪ ...".to_string()
            } else {
                line_at(off)
            };
            let is_act = off == 0;
            let c = if is_act {
                Color::rgba(224, 242, 254, act_a)
            } else {
                Color::rgba(148, 163, 184, dim_a)
            };
            let sz = if is_act { 2 } else { 0 };
            let ly = y + (row as i32) * step + slide_y;
            self.canvas.draw_text_centered(&txt, x, ly, w, 20, c, sz);
        }
    }

    fn draw_collapsed(&mut self, w: i32, h: i32) {
        let net_on = self.cfg.show_net_speed;
        let cw = if net_on { (w - 58).max(80) } else { w };
        if net_on {
            self.draw_net_speed_badge(w - 58, 2, 54, h - 4);
        }
        let w = cw;
        if self.show_collapsed_lyrics() && h >= 32 {
            let y0 = if self.cfg.lyrics_lines == 1 { 8 } else { 6 };
            self.draw_lyrics_lines(12, y0, w - 24, self.cfg.lyrics_lines);
            return;
        }

        if self.media.is_playing {
            self.canvas.draw_icon_eq(
                17.0,
                h as f32 * 0.5,
                10.0,
                self.lyrics_tick,
                Color::rgb(56, 189, 248),
            );
        } else if self.pomo_running || self.quick_timer_secs > 0 {
            self.canvas
                .draw_icon_timer(17.0, h as f32 * 0.5, 11.0, Color::rgb(251, 146, 60));
        } else {
            self.canvas
                .fill_circle(16.0, h as f32 * 0.5, 4.0, Color::rgba(148, 163, 184, 180));
        }

        if self.media.has_session && !self.media.title.is_empty() {
            let t = self.media.title.clone();
            self.canvas
                .draw_text(&t, 28, 0, w - 38, h, Color::rgb(241, 245, 249), 0, false);
            if self.media.duration_ms > 0 {
                let frac = (self.media.estimated_position_ms() as f32
                    / self.media.duration_ms as f32)
                    .clamp(0.0, 1.0);
                let bw = ((w - 28) as f32 * frac).max(4.0);
                self.canvas.fill_rounded_rect(
                    14.0,
                    h as f32 - 3.0,
                    bw,
                    2.0,
                    1.0,
                    Color::rgba(56, 189, 248, 170),
                );
            }
        } else if self.pomo_running {
            let txt = format!("{:02}:{:02}", self.pomo_secs / 60, self.pomo_secs % 60);
            self.canvas
                .draw_text(&txt, 28, 0, w - 38, h, Color::rgb(253, 186, 116), 0, false);
        } else if self.quick_timer_secs > 0 {
            let txt = format!(
                "{} {:02}:{:02}",
                self.quick_timer_label,
                self.quick_timer_secs / 60,
                self.quick_timer_secs % 60
            );
            self.canvas
                .draw_text(&txt, 28, 0, w - 38, h, Color::rgb(110, 231, 183), 0, false);
        } else {
            self.canvas
                .draw_text("Notchi", 26, 0, 50, h, Color::rgb(241, 245, 249), 0, false);
            if !self.cfg.minimal_pill {
                if self.cfg.dnd_mode {
                    self.canvas.draw_text(
                        "DND",
                        72,
                        0,
                        32,
                        h,
                        Color::rgb(251, 146, 60),
                        0,
                        false,
                    );
                } else if self.has_battery {
                    self.canvas.draw_icon_battery(
                        w as f32 - 64.0,
                        h as f32 * 0.5,
                        12.0,
                        self.power_pct,
                        self.power_charging,
                        Color::rgb(148, 163, 184),
                    );
                }
                let (hh, mm) = config::current_hm();
                self.canvas.draw_text(
                    &format!("{:02}:{:02}", hh, mm),
                    w - 46,
                    0,
                    38,
                    h,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
            }
        }

        // Dynamic Island style privacy indicator dots (orange = mic, green = camera)
        let mut dot_x = w as f32 - 8.0;
        if self.cam_active {
            self.canvas
                .fill_circle(dot_x, 8.0, 3.0, Color::rgb(52, 211, 153));
            dot_x -= 8.0;
        }
        if self.mic_active {
            self.canvas
                .fill_circle(dot_x, 8.0, 3.0, Color::rgb(251, 146, 60));
        }
        if self.keep_awake {
            self.canvas
                .fill_circle(w as f32 - 8.0, h as f32 - 8.0, 2.5, Color::rgb(251, 146, 60));
        }
    }

    fn draw_hud(&mut self, w: i32, h: i32) {
        let net_on = self.cfg.show_net_speed;
        let cw = if net_on { (w - 58).max(120) } else { w };
        if net_on {
            self.draw_net_speed_badge(w - 58, 4, 54, h - 8);
        }
        let w = cw;
        match self.hud_kind {
            HudKind::Volume => {
                let (vol, muted) = audio::get_volume();
                self.canvas.draw_icon_speaker(
                    22.0,
                    h as f32 * 0.5,
                    14.0,
                    muted || vol == 0,
                    Color::rgb(56, 189, 248),
                );
                let bar_x = 42.0;
                let bar_w = (w - 90) as f32;
                let bar_y = (h as f32 - 6.0) * 0.5;
                self.canvas.fill_rounded_rect(
                    bar_x,
                    bar_y,
                    bar_w,
                    6.0,
                    3.0,
                    Color::rgba(255, 255, 255, 35),
                );
                let fill_w = (bar_w * (vol as f32 / 100.0)).max(4.0);
                let fill_c = if muted {
                    Color::rgb(248, 113, 113)
                } else {
                    Color::rgb(56, 189, 248)
                };
                self.canvas
                    .fill_rounded_rect(bar_x, bar_y, fill_w, 6.0, 3.0, fill_c);
                self.canvas.draw_text(
                    &format!("{}%", vol),
                    w - 42,
                    0,
                    36,
                    h,
                    Color::rgb(226, 232, 240),
                    0,
                    false,
                );
            }
            HudKind::Toast => {
                self.canvas
                    .fill_circle(16.0, h as f32 * 0.5, 4.0, Color::rgb(52, 211, 153));
                self.canvas.draw_text(
                    &self.toast_text.clone(),
                    28,
                    0,
                    w - 38,
                    h,
                    Color::rgb(241, 245, 249),
                    0,
                    false,
                );
            }
            HudKind::WaterAlert => {
                self.canvas
                    .draw_icon_drop(18.0, h as f32 * 0.5, 13.0, Color::rgb(56, 189, 248));
                let empty = self.cfg.water_bottle_rem_ml == 0;
                let title = if empty {
                    i18n::tr(K::TimeToRefill)
                } else {
                    i18n::tr(K::TimeToDrink)
                };
                self.canvas
                    .draw_text(&title, 30, 0, 126, h, Color::rgb(241, 245, 249), 2, false);
                self.canvas.fill_rounded_rect(
                    162.0,
                    11.0,
                    68.0,
                    28.0,
                    9.0,
                    Color::rgba(56, 189, 248, if self.is_hover(162, 11, 68, 28) { 75 } else { 55 }),
                );
                let btn_lbl = if empty {
                    i18n::tr(K::Refilled)
                } else {
                    i18n::tr(K::Drank)
                };
                self.canvas.draw_text_centered(
                    &btn_lbl,
                    162,
                    11,
                    68,
                    28,
                    Color::rgb(125, 211, 252),
                    0,
                );
                self.canvas.fill_rounded_rect(
                    238.0,
                    11.0,
                    68.0,
                    28.0,
                    9.0,
                    Color::rgba(255, 255, 255, if self.is_hover(238, 11, 68, 28) { 35 } else { 22 }),
                );
                self.canvas.draw_text_centered(
                    &i18n::tr(K::Snooze),
                    238,
                    11,
                    68,
                    28,
                    Color::rgb(203, 213, 225),
                    0,
                );
            }
            HudKind::PomoAlert => {
                self.canvas
                    .draw_icon_timer(18.0, h as f32 * 0.5, 13.0, Color::rgb(251, 146, 60));
                let msg = self.toast_text.clone();
                self.canvas
                    .draw_text(&msg, 30, 0, 128, h, Color::rgb(241, 245, 249), 2, false);
                self.canvas.fill_rounded_rect(
                    164.0,
                    11.0,
                    58.0,
                    28.0,
                    9.0,
                    Color::rgba(251, 146, 60, if self.is_hover(164, 11, 58, 28) { 75 } else { 55 }),
                );
                self.canvas.draw_text_centered(
                    &i18n::tr(K::Start),
                    164,
                    11,
                    58,
                    28,
                    Color::rgb(253, 186, 116),
                    0,
                );
                self.canvas.fill_rounded_rect(
                    228.0,
                    11.0,
                    58.0,
                    28.0,
                    9.0,
                    Color::rgba(255, 255, 255, if self.is_hover(228, 11, 58, 28) { 35 } else { 22 }),
                );
                self.canvas.draw_text_centered(
                    &i18n::tr(K::Close),
                    228,
                    11,
                    58,
                    28,
                    Color::rgb(203, 213, 225),
                    0,
                );
            }
            HudKind::PowerAlert => {
                let c = if self.power_charging {
                    Color::rgb(52, 211, 153)
                } else if self.power_pct <= 20 {
                    Color::rgb(248, 113, 113)
                } else {
                    Color::rgb(203, 213, 225)
                };
                self.canvas.draw_icon_battery(
                    22.0,
                    h as f32 * 0.5,
                    14.0,
                    self.power_pct,
                    self.power_charging,
                    c,
                );
                let msg = self.toast_text.clone();
                self.canvas
                    .draw_text(&msg, 40, 0, w - 50, h, Color::rgb(241, 245, 249), 2, false);
            }
            HudKind::UpdateReady => {
                self.canvas
                    .draw_icon_download(18.0, h as f32 * 0.5, 13.0, Color::rgb(52, 211, 153));
                let msg = self.toast_text.clone();
                self.canvas
                    .draw_text(&msg, 34, 8, 134, 18, Color::rgb(241, 245, 249), 2, false);
                self.canvas.draw_text(
                    "Ready on restart",
                    34,
                    25,
                    134,
                    16,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
                self.canvas.fill_rounded_rect(
                    174.0,
                    11.0,
                    64.0,
                    28.0,
                    9.0,
                    Color::rgba(52, 211, 153, if self.is_hover(174, 11, 64, 28) { 80 } else { 55 }),
                );
                self.canvas.draw_text_centered(
                    "Restart",
                    174,
                    11,
                    64,
                    28,
                    Color::rgb(167, 243, 208),
                    0,
                );
                self.canvas.fill_rounded_rect(
                    244.0,
                    11.0,
                    62.0,
                    28.0,
                    9.0,
                    Color::rgba(255, 255, 255, if self.is_hover(244, 11, 62, 28) { 35 } else { 22 }),
                );
                self.canvas.draw_text_centered(
                    "Later",
                    244,
                    11,
                    62,
                    28,
                    Color::rgb(203, 213, 225),
                    0,
                );
            }
        }
    }

    fn draw_onboarding_wizard(&mut self, w: i32, _h: i32) {
        let step = self.onboarding_step;
        let title = if step == 1 {
            "Welcome to Notchi"
        } else {
            "Choose Visible Features"
        };
        let step_lbl = if step == 1 { "Step 1 / 2" } else { "Step 2 / 2" };
        self.canvas
            .draw_text(title, 18, 12, 240, 24, Color::rgb(241, 245, 249), 2, false);
        self.canvas.fill_rounded_rect(
            (w - 116) as f32,
            12.0,
            72.0,
            22.0,
            8.0,
            Color::rgba(56, 189, 248, 40),
        );
        self.canvas.draw_text_centered(
            step_lbl,
            w - 116,
            12,
            72,
            22,
            Color::rgb(125, 211, 252),
            0,
        );
        if self.is_hover(w - 36, 10, 24, 24) {
            self.canvas.fill_rounded_rect(
                (w - 36) as f32,
                10.0,
                24.0,
                24.0,
                7.0,
                Color::rgba(248, 113, 113, 38),
            );
        }
        self.canvas
            .draw_text_centered("×", w - 36, 10, 24, 24, Color::rgb(148, 163, 184), 1);

        if step == 1 {
            self.canvas.draw_text(
                "Quick Preset",
                18,
                40,
                140,
                16,
                Color::rgb(148, 163, 184),
                0,
                false,
            );
            let presets = [
                ("All-in-One", "All 5 tabs + Dock", 16, self.cfg.show_water && self.cfg.show_focus && self.cfg.show_ask && self.cfg.show_quick_dock),
                ("Minimal Media", "Media + Shelf only", 164, self.cfg.show_media && self.cfg.show_shelf && !self.cfg.show_focus && !self.cfg.show_water && !self.cfg.show_ask),
                ("Focus & Dev", "No Water tracker", 312, self.cfg.show_media && self.cfg.show_focus && self.cfg.show_shelf && self.cfg.show_ask && !self.cfg.show_water),
            ];
            for (name, sub, px, active) in presets {
                let hov = self.is_hover(px, 58, 140, 48);
                let bg = if active {
                    Color::rgba(56, 189, 248, 42)
                } else {
                    Color::rgba(255, 255, 255, if hov { 22 } else { 12 })
                };
                self.canvas.fill_rounded_rect(px as f32, 58.0, 140.0, 48.0, 10.0, bg);
                if active {
                    self.canvas.stroke_rounded_rect(px as f32, 58.0, 140.0, 48.0, 10.0, 1.0, Color::rgba(56, 189, 248, 170));
                }
                self.canvas.draw_text_centered(name, px, 63, 140, 20, if active { Color::rgb(125, 211, 252) } else { Color::rgb(241, 245, 249) }, 2);
                self.canvas.draw_text_centered(sub, px, 83, 140, 16, Color::rgb(148, 163, 184), 0);
            }

            self.canvas.draw_text("Language", 18, 114, 140, 16, Color::rgb(148, 163, 184), 0, false);
            let langs = [("en", "English", 16), ("id", "Indonesia", 164), ("es", "Español", 312)];
            for (code, lbl, lx) in langs {
                let active = self.cfg.lang == code;
                let hov = self.is_hover(lx, 132, 140, 32);
                let bg = if active { Color::rgba(56, 189, 248, 45) } else { Color::rgba(255, 255, 255, if hov { 22 } else { 12 }) };
                self.canvas.fill_rounded_rect(lx as f32, 132.0, 140.0, 32.0, 8.0, bg);
                self.canvas.draw_text_centered(lbl, lx, 132, 140, 32, if active { Color::rgb(125, 211, 252) } else { Color::rgb(226, 232, 240) }, 0);
            }

            self.canvas.draw_text("Notch Theme", 18, 172, 140, 16, Color::rgb(148, 163, 184), 0, false);
            let themes = [("obsidian", "Obsidian", 16), ("adaptive", "Adaptive", 126), ("midnight", "Midnight", 236), ("graphite", "Graphite", 346)];
            for (code, lbl, tx) in themes {
                let active = self.cfg.theme == code;
                let hov = self.is_hover(tx, 190, 106, 32);
                let bg = if active { Color::rgba(56, 189, 248, 45) } else { Color::rgba(255, 255, 255, if hov { 22 } else { 12 }) };
                self.canvas.fill_rounded_rect(tx as f32, 190.0, 106.0, 32.0, 8.0, bg);
                self.canvas.draw_text_centered(lbl, tx, 190, 106, 32, if active { Color::rgb(125, 211, 252) } else { Color::rgb(226, 232, 240) }, 0);
            }

            self.canvas.fill_rounded_rect(16.0, 238.0, 76.0, 30.0, 8.0, Color::rgba(255, 255, 255, if self.is_hover(16, 238, 76, 30) { 26 } else { 14 }));
            self.canvas.draw_text_centered("Skip", 16, 238, 76, 30, Color::rgb(203, 213, 225), 0);
            self.canvas.fill_rounded_rect(306.0, 238.0, 146.0, 30.0, 8.0, Color::rgba(56, 189, 248, if self.is_hover(306, 238, 146, 30) { 80 } else { 58 }));
            self.canvas.draw_text_centered("Next: Modules ->", 306, 238, 146, 30, Color::rgb(125, 211, 252), 2);
        } else {
            let modules = [
                ("Media & Lyrics", "SMTC + lrclib.net", self.cfg.show_media, 16, 52),
                ("Focus & To-Do", "Pomodoro + Notes", self.cfg.show_focus, 238, 52),
                ("Water Tracker", "Hydration reminders", self.cfg.show_water, 16, 110),
                ("Shelf & Clipboard", "Drag files + history", self.cfg.show_shelf, 238, 110),
                ("Ask & AI", "Calc, units, Gemini/Ollama", self.cfg.show_ask, 16, 168),
                ("Quick Tools Dock", "OCR, Shot, Color, Mic", self.cfg.show_quick_dock, 238, 168),
            ];
            for (name, sub, on, mx, my) in modules {
                let hov = self.is_hover(mx, my, 214, 50);
                let bg = if on { Color::rgba(56, 189, 248, if hov { 48 } else { 32 }) } else { Color::rgba(255, 255, 255, if hov { 20 } else { 10 }) };
                self.canvas.fill_rounded_rect(mx as f32, my as f32, 214.0, 50.0, 10.0, bg);
                self.canvas.draw_text(name, mx + 12, my + 7, 142, 18, Color::rgb(241, 245, 249), 2, false);
                self.canvas.draw_text(sub, mx + 12, my + 26, 142, 16, Color::rgb(148, 163, 184), 0, false);
                self.canvas.draw_text_centered(
                    if on { "ON" } else { "OFF" },
                    mx + 162,
                    my + 13,
                    40,
                    24,
                    if on { Color::rgb(56, 189, 248) } else { Color::rgb(148, 163, 184) },
                    2,
                );
            }

            self.canvas.fill_rounded_rect(16.0, 238.0, 76.0, 30.0, 8.0, Color::rgba(255, 255, 255, if self.is_hover(16, 238, 76, 30) { 26 } else { 14 }));
            self.canvas.draw_text_centered("<- Back", 16, 238, 76, 30, Color::rgb(203, 213, 225), 0);
            let auto_on = config::is_autostart_enabled();
            self.canvas.fill_rounded_rect(104.0, 238.0, 166.0, 30.0, 8.0, Color::rgba(255, 255, 255, if self.is_hover(104, 238, 166, 30) { 26 } else { 14 }));
            self.canvas.draw_text_centered(
                if auto_on { "Autostart: ON" } else { "Autostart: OFF" },
                104,
                238,
                166,
                30,
                if auto_on { Color::rgb(125, 211, 252) } else { Color::rgb(203, 213, 225) },
                0,
            );
            self.canvas.fill_rounded_rect(342.0, 238.0, 110.0, 30.0, 8.0, Color::rgba(56, 189, 248, if self.is_hover(342, 238, 110, 30) { 80 } else { 58 }));
            self.canvas.draw_text_centered("Finish", 342, 238, 110, 30, Color::rgb(125, 211, 252), 2);
        }
    }

    fn handle_onboarding_click(&mut self, x: i32, y: i32) {
        let w = self.cur_w.round() as i32;
        if y < 38 && x >= w - 36 {
            self.onboarding_step = 0;
            self.cfg.ensure_at_least_one_tab();
            self.cfg.save();
            self.ensure_valid_tab();
            self.set_mode(NotchMode::Collapsed);
            return;
        }
        if self.onboarding_step == 1 {
            if (58..=106).contains(&y) {
                if (16..=156).contains(&x) {
                    self.cfg.show_media = true;
                    self.cfg.show_focus = true;
                    self.cfg.show_water = true;
                    self.cfg.show_shelf = true;
                    self.cfg.show_ask = true;
                    self.cfg.show_quick_dock = true;
                } else if (164..=304).contains(&x) {
                    self.cfg.show_media = true;
                    self.cfg.show_focus = false;
                    self.cfg.show_water = false;
                    self.cfg.show_shelf = true;
                    self.cfg.show_ask = false;
                    self.cfg.show_quick_dock = false;
                } else if (312..=452).contains(&x) {
                    self.cfg.show_media = true;
                    self.cfg.show_focus = true;
                    self.cfg.show_water = false;
                    self.cfg.show_shelf = true;
                    self.cfg.show_ask = true;
                    self.cfg.show_quick_dock = true;
                }
                self.render();
            } else if (132..=164).contains(&y) {
                let next_lang = if (16..=156).contains(&x) {
                    Some("en")
                } else if (164..=304).contains(&x) {
                    Some("id")
                } else if (312..=452).contains(&x) {
                    Some("es")
                } else {
                    None
                };
                if let Some(l) = next_lang {
                    self.cfg.lang = l.to_string();
                    i18n::set_lang(l);
                    self.render();
                }
            } else if (190..=222).contains(&y) {
                let next_theme = if (16..=122).contains(&x) {
                    Some("obsidian")
                } else if (126..=232).contains(&x) {
                    Some("adaptive")
                } else if (236..=342).contains(&x) {
                    Some("midnight")
                } else if (346..=452).contains(&x) {
                    Some("graphite")
                } else {
                    None
                };
                if let Some(t) = next_theme {
                    self.cfg.theme = t.to_string();
                    self.render();
                }
            } else if (238..=268).contains(&y) {
                if (16..=92).contains(&x) {
                    self.onboarding_step = 0;
                    self.cfg.ensure_at_least_one_tab();
                    self.cfg.save();
                    self.ensure_valid_tab();
                    self.set_mode(NotchMode::Collapsed);
                } else if (306..=452).contains(&x) {
                    self.onboarding_step = 2;
                    self.render();
                }
            }
        } else {
            if (52..=102).contains(&y) {
                if (16..=230).contains(&x) && (!self.cfg.show_media || self.cfg.enabled_tab_count() > 1) {
                    self.cfg.show_media = !self.cfg.show_media;
                } else if (238..=452).contains(&x) && (!self.cfg.show_focus || self.cfg.enabled_tab_count() > 1) {
                    self.cfg.show_focus = !self.cfg.show_focus;
                }
                self.render();
            } else if (110..=160).contains(&y) {
                if (16..=230).contains(&x) && (!self.cfg.show_water || self.cfg.enabled_tab_count() > 1) {
                    self.cfg.show_water = !self.cfg.show_water;
                } else if (238..=452).contains(&x) && (!self.cfg.show_shelf || self.cfg.enabled_tab_count() > 1) {
                    self.cfg.show_shelf = !self.cfg.show_shelf;
                }
                self.render();
            } else if (168..=218).contains(&y) {
                if (16..=230).contains(&x) && (!self.cfg.show_ask || self.cfg.enabled_tab_count() > 1) {
                    self.cfg.show_ask = !self.cfg.show_ask;
                } else if (238..=452).contains(&x) {
                    self.cfg.show_quick_dock = !self.cfg.show_quick_dock;
                }
                self.render();
            } else if (238..=268).contains(&y) {
                if (16..=92).contains(&x) {
                    self.onboarding_step = 1;
                    self.render();
                } else if (104..=270).contains(&x) {
                    let cur = config::is_autostart_enabled();
                    config::set_autostart(!cur);
                    self.render();
                } else if (342..=452).contains(&x) {
                    self.onboarding_step = 0;
                    self.cfg.ensure_at_least_one_tab();
                    self.cfg.save();
                    self.ensure_valid_tab();
                    self.set_mode(NotchMode::Expanded);
                }
            }
        }
    }

    fn draw_expanded(&mut self, w: i32, h: i32) {
        if self.onboarding_step > 0 {
            self.draw_onboarding_wizard(w, h);
            return;
        }
        let tabs = self.visible_tabs();
        for (t, name, tx) in tabs {
            let active = self.tab == t;
            let hov = self.is_hover(tx, 10, 70, 24);
            if active {
                self.canvas.fill_rounded_rect(
                    tx as f32,
                    10.0,
                    70.0,
                    24.0,
                    9.0,
                    Color::rgba(56, 189, 248, 45),
                );
                self.canvas.stroke_rounded_rect(
                    tx as f32,
                    10.0,
                    70.0,
                    24.0,
                    9.0,
                    1.0,
                    Color::rgba(125, 211, 252, 160),
                );
            } else if hov {
                self.canvas.fill_rounded_rect(
                    tx as f32,
                    10.0,
                    70.0,
                    24.0,
                    9.0,
                    Color::rgba(255, 255, 255, 18),
                );
            }
            let tc = if active {
                Color::rgb(56, 189, 248)
            } else {
                Color::rgb(148, 163, 184)
            };
            match t {
                Tab::Media => self.canvas.draw_icon_note(tx as f32 + 13.0, 22.0, 10.0, tc),
                Tab::Focus => self.canvas.draw_icon_timer(tx as f32 + 13.0, 22.0, 10.0, tc),
                Tab::Water => self.canvas.draw_icon_drop(tx as f32 + 13.0, 22.0, 10.0, tc),
                Tab::Shelf => self.canvas.draw_icon_folder(tx as f32 + 13.0, 22.0, 10.0, tc),
                Tab::Ask => self.canvas.draw_icon_search(tx as f32 + 13.0, 22.0, 10.0, tc),
            }
            self.canvas.draw_text(&name, tx + 22, 10, 46, 24, tc, 0, false);
        }
        if self.cfg.show_net_speed {
            self.draw_net_speed_badge(w - 126, 8, 54, 28);
        }
        if self.is_hover(w - 68, 10, 30, 24) {
            self.canvas.fill_rounded_rect(
                (w - 68) as f32,
                10.0,
                30.0,
                24.0,
                7.0,
                Color::rgba(255, 255, 255, 18),
            );
        }
        self.canvas
            .draw_icon_gear(w as f32 - 53.0, 22.0, 12.0, Color::rgb(148, 163, 184));
        if self.is_hover(w - 36, 10, 24, 24) {
            self.canvas.fill_rounded_rect(
                (w - 36) as f32,
                10.0,
                24.0,
                24.0,
                7.0,
                Color::rgba(248, 113, 113, 38),
            );
        }
        self.canvas
            .draw_text_centered("×", w - 36, 10, 24, 24, Color::rgb(148, 163, 184), 1);

        match self.tab {
            Tab::Media => self.draw_tab_media(w, h),
            Tab::Focus => self.draw_tab_focus(w, h),
            Tab::Water => self.draw_tab_water(w, h),
            Tab::Shelf => self.draw_tab_shelf(w, h),
            Tab::Ask => self.draw_tab_ask(w, h),
        }

        // Quick Tools Dock (y = 244..272)
        if !self.cfg.show_quick_dock {
            return;
        }
        let mic_lbl = if self.mic_muted { "Mic Off" } else { "Mic" };
        let tools: [(&str, bool, Color); 7] = [
            ("OCR", false, Color::rgb(203, 213, 225)),
            ("Shot", false, Color::rgb(203, 213, 225)),
            ("Color", false, Color::rgb(203, 213, 225)),
            (mic_lbl, self.mic_muted, Color::rgb(252, 165, 165)),
            ("Audio", false, Color::rgb(203, 213, 225)),
            ("Awake", self.keep_awake, Color::rgb(253, 186, 116)),
            ("DND", self.cfg.dnd_mode, Color::rgb(253, 186, 116)),
        ];
        for (i, (lbl, active, act_fg)) in tools.iter().enumerate() {
            let tx = 16 + (i as i32) * 63;
            let hov = self.is_hover(tx, 244, 58, 28);
            let bg = if *active {
                Color::rgba(act_fg.r, act_fg.g, act_fg.b, if hov { 65 } else { 42 })
            } else {
                Color::rgba(255, 255, 255, if hov { 28 } else { 12 })
            };
            let fg = if *active {
                *act_fg
            } else {
                Color::rgb(203, 213, 225)
            };
            self.canvas.fill_rounded_rect(tx as f32, 244.0, 58.0, 28.0, 8.0, bg);
            self.canvas.draw_text_centered(lbl, tx, 244, 58, 28, fg, 0);
        }
    }

    fn draw_tab_media(&mut self, w: i32, _h: i32) {
        self.canvas.fill_rounded_rect(
            14.0,
            42.0,
            w as f32 - 28.0,
            60.0,
            12.0,
            Color::rgba(255, 255, 255, 12),
        );
        let has_art = self.media.art.is_some();
        if let Some(pixels) = self.media.art.clone() {
            self.canvas.draw_bgra_bitmap(
                22.0,
                49.0,
                44.0,
                44.0,
                8.0,
                ART_SIZE as i32,
                ART_SIZE as i32,
                &pixels,
            );
        }
        let tx = if has_art { 74 } else { 26 };
        let title = if self.media.title.is_empty() {
            i18n::tr(K::NoActiveMedia).into_owned()
        } else {
            self.media.title.clone()
        };
        let artist = if self.media.artist.is_empty() {
            i18n::tr(K::PlayAudioHint).into_owned()
        } else {
            self.media.artist.clone()
        };
        self.canvas
            .draw_text(&title, tx, 46, w - tx - 24, 22, Color::rgb(248, 250, 252), 2, false);
        let artist_w = if self.media.duration_ms > 0 {
            w - tx - 104
        } else {
            w - tx - 24
        };
        self.canvas
            .draw_text(&artist, tx, 68, artist_w, 18, Color::rgb(148, 163, 184), 0, false);
        if self.media.duration_ms > 0 {
            let p = self.media.estimated_position_ms() / 1000;
            let d = self.media.duration_ms / 1000;
            let tm = format!("{}:{:02} / {}:{:02}", p / 60, p % 60, d / 60, d % 60);
            self.canvas
                .draw_text(&tm, w - 100, 68, 76, 18, Color::rgb(148, 163, 184), 0, false);
        }

        let bar_x = tx as f32;
        let bar_w = (w - tx - 24) as f32;
        self.canvas
            .fill_rounded_rect(bar_x, 93.0, bar_w, 3.0, 1.5, Color::rgba(255, 255, 255, 25));
        if self.media.duration_ms > 0 {
            let frac = (self.media.estimated_position_ms() as f32 / self.media.duration_ms as f32)
                .clamp(0.0, 1.0);
            self.canvas.fill_rounded_rect(
                bar_x,
                93.0,
                (bar_w * frac).max(3.0),
                3.0,
                1.5,
                Color::rgb(56, 189, 248),
            );
        }

        self.canvas.fill_rounded_rect(
            14.0,
            108.0,
            w as f32 - 28.0,
            84.0,
            12.0,
            Color::rgba(255, 255, 255, 8),
        );
        if !self.cfg.lyrics_enabled {
            self.canvas.draw_text_centered(
                &i18n::tr(K::LyricsOffHint),
                20,
                108,
                w - 40,
                84,
                Color::rgb(148, 163, 184),
                0,
            );
        } else if !self.media.has_session || self.media.title.is_empty() {
            self.canvas.draw_text_centered(
                &i18n::tr(K::SyncedLyricsHint),
                20,
                108,
                w - 40,
                84,
                Color::rgb(148, 163, 184),
                0,
            );
        } else {
            match self.lyrics.status {
                LyricsStatus::Loading => {
                    self.canvas.draw_text_centered(
                        "Loading lyrics from LRCLIB...",
                        20,
                        108,
                        w - 40,
                        84,
                        Color::rgb(148, 163, 184),
                        0,
                    );
                }
                LyricsStatus::NotFound | LyricsStatus::Idle => {
                    self.canvas.draw_text_centered(
                        &i18n::tr(K::LyricsNotAvail),
                        20,
                        108,
                        w - 40,
                        84,
                        Color::rgb(148, 163, 184),
                        0,
                    );
                }
                LyricsStatus::Ready => {
                    self.draw_lyrics_lines(20, 116, w - 40, 3);
                }
            }
        }

        // Bottom controls
        let hp = self.is_hover(172, 204, 32, 32);
        self.canvas.fill_circle(
            188.0,
            220.0,
            15.0,
            Color::rgba(255, 255, 255, if hp { 34 } else { 18 }),
        );
        self.canvas
            .draw_icon_prev(188.0, 220.0, 10.0, Color::rgb(226, 232, 240));

        let hpl = self.is_hover(216, 202, 36, 36);
        self.canvas.fill_circle(
            234.0,
            220.0,
            17.0,
            Color::rgba(56, 189, 248, if hpl { 80 } else { 55 }),
        );
        if self.media.is_playing {
            self.canvas
                .draw_icon_pause(234.0, 220.0, 11.0, Color::rgb(125, 211, 252));
        } else {
            self.canvas
                .draw_icon_play(234.0, 220.0, 11.0, Color::rgb(125, 211, 252));
        }

        let hn = self.is_hover(264, 204, 32, 32);
        self.canvas.fill_circle(
            280.0,
            220.0,
            15.0,
            Color::rgba(255, 255, 255, if hn { 34 } else { 18 }),
        );
        self.canvas
            .draw_icon_next(280.0, 220.0, 10.0, Color::rgb(226, 232, 240));

        let lyr_lbl = if self.cfg.lyrics_enabled {
            "Lyrics: ON"
        } else {
            "Lyrics: OFF"
        };
        self.canvas.fill_rounded_rect(
            14.0,
            207.0,
            74.0,
            26.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(14, 207, 74, 26) { 30 } else { 16 }),
        );
        self.canvas
            .draw_text_centered(lyr_lbl, 14, 207, 74, 26, Color::rgb(203, 213, 225), 0);

        let lines_lbl = format!("Lines: {}", self.cfg.lyrics_lines);
        self.canvas.fill_rounded_rect(
            94.0,
            207.0,
            60.0,
            26.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(94, 207, 60, 26) { 30 } else { 16 }),
        );
        self.canvas
            .draw_text_centered(&lines_lbl, 94, 207, 60, 26, Color::rgb(203, 213, 225), 0);

        let opac_lbl = format!("Opac: {}%", self.cfg.opacity_pct);
        self.canvas.fill_rounded_rect(
            314.0,
            207.0,
            68.0,
            26.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(314, 207, 68, 26) { 30 } else { 16 }),
        );
        self.canvas
            .draw_text_centered(&opac_lbl, 314, 207, 68, 26, Color::rgb(203, 213, 225), 0);

        let off_lbl = match self.cfg.lyrics_offset_ms {
            0 => "Sync: 0s",
            300 => "Sync: +.3s",
            600 => "Sync: +.6s",
            _ => "Sync: +1s",
        };
        self.canvas.fill_rounded_rect(
            388.0,
            207.0,
            66.0,
            26.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(388, 207, 66, 26) { 30 } else { 16 }),
        );
        self.canvas
            .draw_text_centered(off_lbl, 388, 207, 66, 26, Color::rgb(203, 213, 225), 0);
    }

    fn draw_tab_focus(&mut self, w: i32, _h: i32) {
        self.canvas.fill_rounded_rect(
            14.0,
            42.0,
            210.0,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );

        let modes = [
            (PomoPhase::Focus, "Focus", 20, 48),
            (PomoPhase::ShortBreak, "Short", 70, 46),
            (PomoPhase::LongBreak, "Long", 118, 46),
            (PomoPhase::Stopwatch, "Watch", 166, 52),
        ];
        for (ph, lbl, mx, mw) in modes {
            let act = self.pomo_phase == ph;
            self.canvas.fill_rounded_rect(
                mx as f32,
                50.0,
                mw as f32,
                22.0,
                7.0,
                if act {
                    Color::rgba(251, 146, 60, 50)
                } else {
                    Color::rgba(255, 255, 255, if self.is_hover(mx, 50, mw, 22) { 22 } else { 12 })
                },
            );
            self.canvas.draw_text_centered(
                lbl,
                mx,
                50,
                mw,
                22,
                if act {
                    Color::rgb(253, 186, 116)
                } else {
                    Color::rgb(148, 163, 184)
                },
                0,
            );
        }

        let prog = if self.pomo_phase == PomoPhase::Stopwatch {
            (self.pomo_secs % 60) as f32 / 60.0
        } else if self.pomo_total_secs > 0 {
            1.0 - (self.pomo_secs as f32 / self.pomo_total_secs as f32)
        } else {
            0.0
        };
        let ring_c = match self.pomo_phase {
            PomoPhase::Focus => Color::rgb(251, 146, 60),
            _ => Color::rgb(52, 211, 153),
        };
        self.canvas.draw_arc_ring(
            119.0,
            122.0,
            38.0,
            5.0,
            prog,
            Color::rgba(255, 255, 255, 24),
            ring_c,
        );
        let time_str = format!("{:02}:{:02}", self.pomo_secs / 60, self.pomo_secs % 60);
        self.canvas
            .draw_text_centered(&time_str, 74, 108, 90, 28, Color::rgb(248, 250, 252), 3);

        if !self.pomo_running && self.pomo_phase != PomoPhase::Stopwatch {
            self.canvas.fill_rounded_rect(
                24.0,
                110.0,
                24.0,
                24.0,
                7.0,
                Color::rgba(255, 255, 255, if self.is_hover(24, 110, 24, 24) { 30 } else { 16 }),
            );
            self.canvas
                .draw_text_centered("-", 24, 110, 24, 24, Color::rgb(203, 213, 225), 1);
            self.canvas.fill_rounded_rect(
                190.0,
                110.0,
                24.0,
                24.0,
                7.0,
                Color::rgba(255, 255, 255, if self.is_hover(190, 110, 24, 24) { 30 } else { 16 }),
            );
            self.canvas
                .draw_text_centered("+", 190, 110, 24, 24, Color::rgb(203, 213, 225), 1);
        }

        self.canvas.fill_rounded_rect(
            26.0,
            174.0,
            90.0,
            28.0,
            8.0,
            Color::rgba(251, 146, 60, if self.is_hover(26, 174, 90, 28) { 70 } else { 50 }),
        );
        let pomo_btn = i18n::tr(if self.pomo_running { K::Pause } else { K::Start });
        self.canvas.draw_text_centered(
            &pomo_btn,
            26,
            174,
            90,
            28,
            Color::rgb(253, 186, 116),
            0,
        );
        self.canvas.fill_rounded_rect(
            124.0,
            174.0,
            88.0,
            28.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(124, 174, 88, 28) { 30 } else { 18 }),
        );
        self.canvas
            .draw_text_centered("Reset", 124, 174, 88, 28, Color::rgb(203, 213, 225), 0);

        let stats = if self.quick_timer_secs > 0 {
            format!(
                "{}: {:02}:{:02}",
                self.quick_timer_label,
                self.quick_timer_secs / 60,
                self.quick_timer_secs % 60
            )
        } else {
            format!(
                "Focus today: {}m ({}x)",
                self.cfg.focus_today_min, self.cfg.focus_today_sessions
            )
        };
        self.canvas
            .draw_text_centered(&stats, 20, 210, 198, 18, Color::rgb(148, 163, 184), 0);

        // Right card: To-Do | Notes
        let rx = 234;
        let rw = w - rx - 14;
        self.canvas.fill_rounded_rect(
            rx as f32,
            42.0,
            rw as f32,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );

        let todo_act = self.focus_right == FocusRightTab::Todo;
        self.canvas.fill_rounded_rect(
            (rx + 8) as f32,
            48.0,
            56.0,
            22.0,
            7.0,
            if todo_act {
                Color::rgba(56, 189, 248, 45)
            } else {
                Color::rgba(255, 255, 255, 12)
            },
        );
        self.canvas.draw_text_centered(
            "To-Do",
            rx + 8,
            48,
            56,
            22,
            if todo_act {
                Color::rgb(125, 211, 252)
            } else {
                Color::rgb(148, 163, 184)
            },
            0,
        );
        self.canvas.fill_rounded_rect(
            (rx + 68) as f32,
            48.0,
            56.0,
            22.0,
            7.0,
            if !todo_act {
                Color::rgba(56, 189, 248, 45)
            } else {
                Color::rgba(255, 255, 255, 12)
            },
        );
        self.canvas.draw_text_centered(
            "Notes",
            rx + 68,
            48,
            56,
            22,
            if !todo_act {
                Color::rgb(125, 211, 252)
            } else {
                Color::rgb(148, 163, 184)
            },
            0,
        );

        if todo_act {
            if self.cfg.todos.iter().any(|(d, _)| *d) {
                self.canvas.draw_text(
                    "Clear",
                    w - 86,
                    48,
                    32,
                    22,
                    Color::rgb(148, 163, 184),
                    0,
                    false,
                );
            }
            self.canvas.fill_rounded_rect(
                (w - 50) as f32,
                48.0,
                28.0,
                22.0,
                7.0,
                Color::rgba(56, 189, 248, if self.is_hover(w - 50, 48, 28, 22) { 65 } else { 45 }),
            );
            self.canvas
                .draw_text_centered("+", w - 50, 48, 28, 22, Color::rgb(125, 211, 252), 1);

            if self.todo_adding {
                self.canvas.fill_rounded_rect(
                    (rx + 10) as f32,
                    76.0,
                    (rw - 20) as f32,
                    26.0,
                    7.0,
                    Color::rgba(255, 255, 255, 24),
                );
                self.canvas.stroke_rounded_rect(
                    (rx + 10) as f32,
                    76.0,
                    (rw - 20) as f32,
                    26.0,
                    7.0,
                    1.0,
                    Color::rgba(125, 211, 252, 160),
                );
                if self.todo_draft.is_empty() {
                    self.canvas.draw_text(
                        &i18n::tr(K::TypeTaskHint),
                        rx + 16,
                        76,
                        rw - 32,
                        26,
                        Color::rgb(148, 163, 184),
                        0,
                        false,
                    );
                } else {
                    self.canvas.draw_text_input(
                        &self.todo_draft.clone(),
                        self.todo_cursor,
                        rx + 16,
                        76,
                        rw - 32,
                        26,
                        Color::rgb(248, 250, 252),
                        Color::rgb(56, 189, 248),
                        true,
                    );
                }
            }

            let start_y = if self.todo_adding { 110 } else { 80 };
            let max_items = if self.todo_adding { 4 } else { 5 };
            if self.cfg.todos.is_empty() && !self.todo_adding {
                self.canvas.draw_text_centered(
                    "No tasks yet.\nClick + to add a task.",
                    rx + 12,
                    118,
                    rw - 24,
                    60,
                    Color::rgb(148, 163, 184),
                    0,
                );
            }
            let t_off = self.todo_scroll.min(self.cfg.todos.len().saturating_sub(max_items));
            for i in 0..max_items {
                if let Some((done, title)) = self.cfg.todos.get(i + t_off) {
                    let y = start_y + i as i32 * 28;
                    let prefix = if *done { "[x] " } else { "[ ] " };
                    let c = if *done {
                        Color::rgb(148, 163, 184)
                    } else {
                        Color::rgb(226, 232, 240)
                    };
                    self.canvas.draw_text(
                        &format!("{}{}", prefix, title),
                        rx + 12,
                        y,
                        rw - 24,
                        24,
                        c,
                        0,
                        false,
                    );
                }
            }
        } else {
            // Scratchpad Notes
            self.canvas.fill_rounded_rect(
                (w - 58) as f32,
                48.0,
                36.0,
                22.0,
                7.0,
                Color::rgba(255, 255, 255, 16),
            );
            self.canvas
                .draw_text_centered("Copy", w - 58, 48, 36, 22, Color::rgb(203, 213, 225), 0);

            self.canvas.fill_rounded_rect(
                (rx + 10) as f32,
                78.0,
                (rw - 20) as f32,
                148.0,
                10.0,
                Color::rgba(
                    255,
                    255,
                    255,
                    if self.notes_editing { 22 } else { 12 },
                ),
            );
            if self.notes_editing {
                self.canvas.stroke_rounded_rect(
                    (rx + 10) as f32,
                    78.0,
                    (rw - 20) as f32,
                    148.0,
                    10.0,
                    1.0,
                    Color::rgba(125, 211, 252, 160),
                );
            }
            if self.cfg.notes.is_empty() && !self.notes_editing {
                self.canvas.draw_text(
                    &i18n::tr(K::TypeNotesHint),
                    rx + 18,
                    86,
                    rw - 36,
                    132,
                    Color::rgb(148, 163, 184),
                    0,
                    true,
                );
            } else {
                let mut disp = self.cfg.notes.clone();
                if self.notes_editing {
                    let bi = byte_idx_of_char(&disp, self.notes_cursor.min(char_len(&disp)));
                    disp.insert(bi, '|');
                }
                self.canvas.draw_text(
                    &disp,
                    rx + 18,
                    86,
                    rw - 36,
                    132,
                    Color::rgb(226, 232, 240),
                    0,
                    true,
                );
            }
        }
    }

    fn draw_tab_water(&mut self, w: i32, _h: i32) {
        self.canvas.fill_rounded_rect(
            14.0,
            42.0,
            180.0,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );
        let pct = if self.cfg.water_goal_ml > 0 {
            (self.cfg.water_ml_today as f32 / self.cfg.water_goal_ml as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.canvas.draw_arc_ring(
            104.0,
            116.0,
            46.0,
            7.0,
            pct,
            Color::rgba(255, 255, 255, 22),
            Color::rgb(56, 189, 248),
        );
        self.canvas.draw_text_centered(
            &format!("{}%", (pct * 100.0).round() as u32),
            54,
            102,
            100,
            28,
            Color::rgb(248, 250, 252),
            3,
        );
        self.canvas.draw_text_centered(
            &format!("{} / {} ml", self.cfg.water_ml_today, self.cfg.water_goal_ml),
            24,
            174,
            160,
            20,
            Color::rgb(148, 163, 184),
            0,
        );
        let status = if self.cfg.water_ml_today >= self.cfg.water_goal_ml {
            i18n::tr(K::GoalReached)
        } else {
            i18n::tr(K::StayHydrated)
        };
        self.canvas
            .draw_text_centered(&status, 24, 198, 160, 18, Color::rgb(56, 189, 248), 0);

        let rx = 206;
        let rw = w - rx - 14;
        self.canvas.fill_rounded_rect(
            rx as f32,
            42.0,
            rw as f32,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );

        let bottle_lbl = format!(
            "Bottle: {} / {} ml  •  {} refills",
            self.cfg.water_bottle_rem_ml, self.cfg.water_bottle_ml, self.cfg.water_refills_today
        );
        self.canvas.draw_text(
            &bottle_lbl,
            rx + 14,
            52,
            rw - 28,
            20,
            Color::rgb(226, 232, 240),
            0,
            false,
        );

        let b_w = (rw - 28) as f32;
        self.canvas.fill_rounded_rect(
            (rx + 14) as f32,
            78.0,
            b_w,
            8.0,
            4.0,
            Color::rgba(255, 255, 255, 22),
        );
        let b_frac = if self.cfg.water_bottle_ml > 0 {
            (self.cfg.water_bottle_rem_ml as f32 / self.cfg.water_bottle_ml as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if b_frac > 0.0 {
            self.canvas.fill_rounded_rect(
                (rx + 14) as f32,
                78.0,
                (b_w * b_frac).max(4.0),
                8.0,
                4.0,
                Color::rgb(56, 189, 248),
            );
        }

        let bw = (rw - 36) / 2;
        self.canvas.fill_rounded_rect(
            (rx + 14) as f32,
            98.0,
            bw as f32,
            34.0,
            10.0,
            Color::rgba(56, 189, 248, if self.is_hover(rx + 14, 98, bw, 34) { 75 } else { 55 }),
        );
        self.canvas.draw_text_centered(
            &i18n::tr(K::DrinkBtn),
            rx + 14,
            98,
            bw,
            34,
            Color::rgb(125, 211, 252),
            2,
        );

        self.canvas.fill_rounded_rect(
            (rx + 22 + bw) as f32,
            98.0,
            bw as f32,
            34.0,
            10.0,
            Color::rgba(52, 211, 153, if self.is_hover(rx + 22 + bw, 98, bw, 34) { 65 } else { 45 }),
        );
        self.canvas.draw_text_centered(
            &i18n::tr(K::RefillBtn),
            rx + 22 + bw,
            98,
            bw,
            34,
            Color::rgb(110, 231, 183),
            2,
        );

        let goal_lbl = format!("Goal: {:.1}L", self.cfg.water_goal_ml as f32 / 1000.0);
        self.canvas.fill_rounded_rect(
            (rx + 14) as f32,
            146.0,
            bw as f32,
            28.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(rx + 14, 146, bw, 28) { 28 } else { 16 }),
        );
        self.canvas.draw_text_centered(
            &goal_lbl,
            rx + 14,
            146,
            bw,
            28,
            Color::rgb(203, 213, 225),
            0,
        );

        let bot_lbl = format!("Bottle: {}ml", self.cfg.water_bottle_ml);
        self.canvas.fill_rounded_rect(
            (rx + 22 + bw) as f32,
            146.0,
            bw as f32,
            28.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(rx + 22 + bw, 146, bw, 28) { 28 } else { 16 }),
        );
        self.canvas.draw_text_centered(
            &bot_lbl,
            rx + 22 + bw,
            146,
            bw,
            28,
            Color::rgb(203, 213, 225),
            0,
        );

        let rem_lbl = if self.cfg.water_reminders {
            "Remind: ON"
        } else {
            "Remind: OFF"
        };
        self.canvas.fill_rounded_rect(
            (rx + 14) as f32,
            184.0,
            bw as f32,
            28.0,
            8.0,
            Color::rgba(255, 255, 255, if self.is_hover(rx + 14, 184, bw, 28) { 28 } else { 16 }),
        );
        self.canvas.draw_text_centered(
            rem_lbl,
            rx + 14,
            184,
            bw,
            28,
            Color::rgb(203, 213, 225),
            0,
        );

        let rst_bg = if self.water_reset_confirm {
            Color::rgba(248, 113, 113, 55)
        } else {
            Color::rgba(255, 255, 255, if self.is_hover(rx + 22 + bw, 184, bw, 28) { 28 } else { 16 })
        };
        let rst_fg = if self.water_reset_confirm {
            Color::rgb(252, 165, 165)
        } else {
            Color::rgb(203, 213, 225)
        };
        let rst_lbl = if self.water_reset_confirm {
            i18n::tr(K::SureBtn)
        } else {
            std::borrow::Cow::Borrowed("Reset")
        };
        self.canvas
            .fill_rounded_rect((rx + 22 + bw) as f32, 184.0, bw as f32, 28.0, 8.0, rst_bg);
        self.canvas
            .draw_text_centered(&rst_lbl, rx + 22 + bw, 184, bw, 28, rst_fg, 0);
    }

    fn draw_tab_shelf(&mut self, w: i32, _h: i32) {
        self.canvas.fill_rounded_rect(
            14.0,
            42.0,
            208.0,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );
        self.canvas.fill_rounded_rect(
            232.0,
            42.0,
            w as f32 - 246.0,
            196.0,
            14.0,
            Color::rgba(255, 255, 255, 10),
        );
        self.canvas.draw_text(
            &i18n::tr(K::ShelfFilesHeader),
            24,
            48,
            145,
            20,
            Color::rgb(148, 163, 184),
            0,
            false,
        );
        self.canvas
            .draw_text("Clear", 174, 48, 40, 20, Color::rgb(148, 163, 184), 0, false);
        self.canvas.draw_text(
            "Clipboard History",
            242,
            48,
            145,
            20,
            Color::rgb(148, 163, 184),
            0,
            false,
        );
        self.canvas
            .draw_text("Clear", w - 58, 48, 40, 20, Color::rgb(148, 163, 184), 0, false);

        let clips = self.combined_clips();
        if self.shelf_files.is_empty() {
            self.canvas.draw_text_centered(
                "Drop files here or press\nCtrl+Alt+S for screenshot",
                22,
                118,
                192,
                60,
                Color::rgb(148, 163, 184),
                0,
            );
        }
        if clips.is_empty() {
            self.canvas.draw_text_centered(
                "Copied text appears here.\nClick star to pin.",
                240,
                118,
                w - 262,
                60,
                Color::rgb(148, 163, 184),
                0,
            );
        }
        let f_off = self.shelf_file_scroll.min(self.shelf_files.len().saturating_sub(4));
        let c_off = self.shelf_clip_scroll.min(clips.len().saturating_sub(4));
        for i in 0..4 {
            let y = 74 + i as i32 * 36;
            if let Some(p) = self.shelf_files.get(i + f_off) {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let hov = self.is_hover(22, y, 192, 28);
                self.canvas.fill_rounded_rect(
                    22.0,
                    y as f32,
                    192.0,
                    28.0,
                    7.0,
                    Color::rgba(255, 255, 255, if hov { 28 } else { 16 }),
                );
                self.canvas
                    .draw_text(&name, 28, y, 180, 28, Color::rgb(226, 232, 240), 0, false);
            }
            if let Some((is_pinned, c)) = clips.get(i + c_off) {
                let preview = c.replace(['\r', '\n'], " ");
                let hov = self.is_hover(240, y, w - 286, 28);
                let bg = if *is_pinned {
                    Color::rgba(251, 146, 60, if hov { 38 } else { 22 })
                } else {
                    Color::rgba(255, 255, 255, if hov { 28 } else { 16 })
                };
                self.canvas.fill_rounded_rect(
                    240.0,
                    y as f32,
                    w as f32 - 262.0,
                    28.0,
                    7.0,
                    bg,
                );
                self.canvas.draw_text(
                    &preview,
                    246,
                    y,
                    w - 294,
                    28,
                    Color::rgb(226, 232, 240),
                    0,
                    false,
                );
                let pin_c = if *is_pinned {
                    Color::rgb(253, 186, 116)
                } else if self.is_hover(w - 44, y, 22, 28) {
                    Color::rgb(226, 232, 240)
                } else {
                    Color::rgb(148, 163, 184)
                };
                self.canvas.draw_text_centered(
                    if *is_pinned { "★" } else { "☆" },
                    w - 44,
                    y,
                    22,
                    28,
                    pin_c,
                    0,
                );
            }
        }
    }

    fn draw_tab_ask(&mut self, w: i32, _h: i32) {
        self.canvas.fill_rounded_rect(
            14.0,
            44.0,
            w as f32 - 74.0,
            30.0,
            9.0,
            Color::rgba(255, 255, 255, if self.ask_sel_all { 36 } else { 20 }),
        );
        self.canvas.stroke_rounded_rect(
            14.0,
            44.0,
            w as f32 - 74.0,
            30.0,
            9.0,
            1.0,
            Color::rgba(125, 211, 252, 160),
        );
        if self.ask_input.is_empty() {
            self.canvas.draw_text(
                &i18n::tr(K::AskPlaceholder),
                22,
                44,
                w - 90,
                30,
                Color::rgb(148, 163, 184),
                0,
                false,
            );
        } else {
            self.canvas.draw_text_input(
                &self.ask_input.clone(),
                self.ask_cursor,
                22,
                44,
                w - 90,
                30,
                Color::rgb(248, 250, 252),
                Color::rgb(56, 189, 248),
                true,
            );
        }

        self.canvas.fill_rounded_rect(
            w as f32 - 54.0,
            44.0,
            40.0,
            30.0,
            9.0,
            Color::rgba(56, 189, 248, if self.is_hover(w - 54, 44, 40, 30) { 55 } else { 36 }),
        );
        self.canvas
            .draw_text_centered("+Clip", w - 54, 44, 40, 30, Color::rgb(125, 211, 252), 0);

        let modes = [
            (AskMode::Ask, "Ask", 14, 58),
            (AskMode::Translate, "Translate", 78, 80),
            (AskMode::Grammar, "Grammar", 164, 78),
            (AskMode::Summarize, "Summarize", 248, 86),
        ];
        for (m, lbl, mx, mw) in modes {
            let act = self.ask_mode == m;
            self.canvas.fill_rounded_rect(
                mx as f32,
                80.0,
                mw as f32,
                22.0,
                7.0,
                if act {
                    Color::rgba(56, 189, 248, 48)
                } else {
                    Color::rgba(255, 255, 255, if self.is_hover(mx, 80, mw, 22) { 24 } else { 14 })
                },
            );
            self.canvas.draw_text_centered(
                lbl,
                mx,
                80,
                mw,
                22,
                if act {
                    Color::rgb(125, 211, 252)
                } else {
                    Color::rgb(148, 163, 184)
                },
                0,
            );
        }
        if !self.ask_input.is_empty() || !self.ask_answer.is_empty() {
            self.canvas.fill_rounded_rect(
                w as f32 - 62.0,
                80.0,
                48.0,
                22.0,
                7.0,
                Color::rgba(255, 255, 255, if self.is_hover(w - 62, 80, 48, 22) { 24 } else { 14 }),
            );
            self.canvas
                .draw_text_centered("Clear", w - 62, 80, 48, 22, Color::rgb(148, 163, 184), 0);
        }

        self.canvas.fill_rounded_rect(
            14.0,
            108.0,
            w as f32 - 28.0,
            130.0,
            12.0,
            Color::rgba(255, 255, 255, 10),
        );
        let ans = if let Some((secs, lbl)) = calc::parse_quick_timer(&self.ask_input) {
            format!("Press Enter to start {} ({}s)", lbl, secs)
        } else if let Some((kind, _)) = calc::parse_web_action(&self.ask_input) {
            format!("Press Enter to open {}", kind)
        } else if let Some(u) = calc::eval_utility_preview(&self.ask_input) {
            u
        } else {
            match calc::eval_ext(&self.ask_input, self.hwnd.0 as usize) {
                Some(calc::EvalOutcome::Ready(m)) => format!("= {}", m),
                Some(calc::EvalOutcome::NeedRates) => "Fetching live exchange rates...".to_string(),
                None if self.ask_loading => "Thinking...".to_string(),
                None if !self.ask_answer.is_empty() => self.ask_answer.clone(),
                None if self.ask_input.trim().starts_with('/') => {
                    calc::suggest_commands(&self.ask_input)
                        .unwrap_or_else(|| i18n::tr(K::AskPressEnter).into_owned())
                }
                None if self.cfg.gemini_api_key.is_empty() => {
                    i18n::tr(K::AskReadyHint).into_owned()
                }
                None => i18n::tr(K::AskPressEnter).into_owned(),
            }
        };

        self.canvas.draw_text(
            &ans,
            24,
            116,
            w - 48,
            114,
            Color::rgb(203, 213, 225),
            0,
            true,
        );
    }

    fn handle_click(&mut self, x: i32, y: i32, right: bool) {
        if self.mode == NotchMode::Hud {
            match self.hud_kind {
                HudKind::WaterAlert => {
                    if (162..=230).contains(&x) && (11..=39).contains(&y) {
                        if self.cfg.water_bottle_rem_ml == 0 {
                            self.record_refill();
                        } else {
                            self.record_drink();
                        }
                        self.set_mode(NotchMode::Collapsed);
                    } else if (238..=306).contains(&x) && (11..=39).contains(&y) {
                        self.water_snooze_mins = 15;
                        self.set_mode(NotchMode::Collapsed);
                    } else {
                        self.tab = Tab::Water;
                        self.set_mode(NotchMode::Expanded);
                    }
                    return;
                }
                HudKind::PomoAlert => {
                    if (164..=222).contains(&x) && (11..=39).contains(&y) {
                        self.pomo_running = true;
                        sys::set_timer(self.hwnd, TIMER_POMO, 1000);
                        self.set_mode(NotchMode::Collapsed);
                    } else {
                        self.set_mode(NotchMode::Collapsed);
                    }
                    return;
                }
                HudKind::UpdateReady => {
                    if (174..=238).contains(&x) && (11..=39).contains(&y) {
                        updater::apply_staged_update(true);
                        sys::destroy_window(self.hwnd);
                    } else {
                        self.set_mode(NotchMode::Collapsed);
                    }
                    return;
                }
                _ => {
                    if !right {
                        self.set_mode(NotchMode::Expanded);
                    }
                    return;
                }
            }
        }
        if self.mode != NotchMode::Expanded {
            if right {
                tray::show_menu(
                    self.hwnd,
                    self.cfg.lyrics_enabled,
                    self.cfg.lyrics_lines,
                    self.cfg.opacity_pct,
                    self.cfg.water_reminders,
                    self.cfg.dnd_mode,
                    self.keep_awake,
                    self.cfg.minimal_pill,
                    self.cfg.hide_fullscreen,
                    config::is_autostart_enabled(),
                );
            } else {
                self.set_mode(NotchMode::Expanded);
            }
            return;
        }

        let w = self.cur_w.round() as i32;
        if self.onboarding_step > 0 {
            self.handle_onboarding_click(x, y);
            return;
        }
        if y < 38 {
            if x >= w - 36 {
                self.set_mode(NotchMode::Collapsed);
                return;
            }
            if x >= w - 70 {
                settings::open(self.hwnd.0 as usize, self.cfg.clone());
                return;
            }
            let next_tab = self
                .visible_tabs()
                .into_iter()
                .find(|(_, _, tx)| (*tx..=*tx + 70).contains(&x))
                .map(|(t, _, _)| t);
            if let Some(t) = next_tab {
                self.tab = t;
                self.todo_adding = false;
                self.notes_editing = false;
                self.water_reset_confirm = false;
                self.set_no_activate(t != Tab::Ask);
                self.sync_lyrics_timer();
                self.render();
            }
            return;
        }

        // Quick Tools Dock (y = 244..272)
        if self.cfg.show_quick_dock && (244..=272).contains(&y) {
            for i in 0..7 {
                let tx = 16 + i * 63;
                if (tx..=tx + 58).contains(&x) {
                    match i {
                        0 => {
                            self.set_mode(NotchMode::Collapsed);
                            ocr::start_snip(self.hwnd.0 as usize);
                        }
                        1 => {
                            self.set_mode(NotchMode::Collapsed);
                            ocr::start_screenshot(self.hwnd.0 as usize);
                        }
                        2 => {
                            self.set_mode(NotchMode::Collapsed);
                            ocr::start_eyedropper(self.hwnd.0 as usize);
                        }
                        3 => {
                            if let Some(muted) = audio::toggle_mic_mute() {
                                self.mic_muted = muted;
                                self.show_hud(
                                    HudKind::Toast,
                                    Some(if muted { "Mic: Muted" } else { "Mic: Live" }.into()),
                                );
                            }
                        }
                        4 => {
                            if let Some(name) = audio::cycle_audio_output() {
                                self.show_hud(HudKind::Toast, Some(format!("Audio: {}", name)));
                            } else {
                                self.show_hud(HudKind::Toast, Some("Only 1 audio output".into()));
                            }
                        }
                        5 => {
                            let next = !self.keep_awake;
                            self.set_keep_awake(next, 0);
                            self.show_hud(
                                HudKind::Toast,
                                Some(if next { "Keep Awake: ON" } else { "Keep Awake: OFF" }.into()),
                            );
                        }
                        6 => {
                            self.cfg.dnd_mode = !self.cfg.dnd_mode;
                            self.cfg.save();
                            self.render();
                        }
                        _ => {}
                    }
                    return;
                }
            }
            return;
        }

        match self.tab {
            Tab::Media => {
                let bar_x = if self.media.art.is_some() { 74 } else { 26 };
                if (86..=100).contains(&y)
                    && (bar_x..=w - 24).contains(&x)
                    && self.media.duration_ms > 0
                {
                    let frac = ((x - bar_x) as f32 / (w - bar_x - 24) as f32).clamp(0.0, 1.0);
                    let target_ms = (frac * self.media.duration_ms as f32) as u64;
                    if let Some(tx) = &self.media_tx {
                        let _ = tx.send(MediaCmd::Seek(target_ms));
                    }
                } else if (202..=238).contains(&y) {
                    if (172..=204).contains(&x) {
                        if let Some(tx) = &self.media_tx {
                            let _ = tx.send(MediaCmd::Prev);
                        }
                    } else if (216..=252).contains(&x) {
                        if let Some(tx) = &self.media_tx {
                            let _ = tx.send(MediaCmd::PlayPause);
                        }
                    } else if (264..=296).contains(&x) {
                        if let Some(tx) = &self.media_tx {
                            let _ = tx.send(MediaCmd::Next);
                        }
                    } else if (14..=88).contains(&x) {
                        self.cfg.lyrics_enabled = !self.cfg.lyrics_enabled;
                        self.cfg.save();
                        self.sync_lyrics_timer();
                        self.render();
                    } else if (94..=154).contains(&x) {
                        self.cfg.lyrics_lines = match self.cfg.lyrics_lines {
                            1 => 2,
                            2 => 3,
                            3 => 5,
                            _ => 1,
                        };
                        self.cfg.save();
                        self.render();
                    } else if (314..=382).contains(&x) {
                        self.cfg.opacity_pct = match self.cfg.opacity_pct {
                            40 => 60,
                            60 => 75,
                            75 => 90,
                            90 => 100,
                            _ => 40,
                        };
                        self.cfg.save();
                        self.render();
                    } else if x >= 388 {
                        self.cfg.lyrics_offset_ms = match self.cfg.lyrics_offset_ms {
                            0 => 300,
                            300 => 600,
                            600 => 1000,
                            _ => 0,
                        };
                        self.cfg.save();
                        self.render();
                    }
                }
            }
            Tab::Focus => {
                if x < 226 {
                    if (50..=72).contains(&y) {
                        if (20..=68).contains(&x) {
                            self.set_pomo_phase(PomoPhase::Focus);
                        } else if (70..=116).contains(&x) {
                            self.set_pomo_phase(PomoPhase::ShortBreak);
                        } else if (118..=164).contains(&x) {
                            self.set_pomo_phase(PomoPhase::LongBreak);
                        } else if (166..=218).contains(&x) {
                            self.set_pomo_phase(PomoPhase::Stopwatch);
                        }
                        self.render();
                    } else if !self.pomo_running
                        && self.pomo_phase != PomoPhase::Stopwatch
                        && (110..=134).contains(&y)
                    {
                        let delta: i32 = if (24..=48).contains(&x) {
                            -5
                        } else if (190..=214).contains(&x) {
                            5
                        } else {
                            0
                        };
                        if delta != 0 {
                            match self.pomo_phase {
                                PomoPhase::Focus => {
                                    self.cfg.pomo_focus_min =
                                        (self.cfg.pomo_focus_min as i32 + delta).clamp(5, 90) as u32;
                                }
                                PomoPhase::ShortBreak => {
                                    self.cfg.pomo_short_min =
                                        (self.cfg.pomo_short_min as i32 + delta / 5).clamp(1, 30)
                                            as u32;
                                }
                                PomoPhase::LongBreak => {
                                    self.cfg.pomo_long_min =
                                        (self.cfg.pomo_long_min as i32 + delta).clamp(5, 60) as u32;
                                }
                                PomoPhase::Stopwatch => {}
                            }
                            self.cfg.save();
                            self.set_pomo_phase(self.pomo_phase);
                            self.render();
                        }
                    } else if (174..=202).contains(&y) {
                        if (26..=116).contains(&x) {
                            self.pomo_running = !self.pomo_running;
                            if self.pomo_running {
                                sys::set_timer(self.hwnd, TIMER_POMO, 1000);
                            } else {
                                sys::kill_timer(self.hwnd, TIMER_POMO);
                            }
                            self.render();
                        } else if (124..=212).contains(&x) {
                            self.set_pomo_phase(self.pomo_phase);
                            self.render();
                        }
                    }
                } else {
                    let rx = 234;
                    if (48..=70).contains(&y) {
                        if (rx + 8..=rx + 64).contains(&x) {
                            self.focus_right = FocusRightTab::Todo;
                            self.notes_editing = false;
                            self.set_no_activate(true);
                            self.render();
                            return;
                        } else if (rx + 68..=rx + 124).contains(&x) {
                            self.focus_right = FocusRightTab::Notes;
                            self.todo_adding = false;
                            self.render();
                            return;
                        }
                    }
                    if self.focus_right == FocusRightTab::Todo {
                        if (48..=70).contains(&y) && (w - 86..=w - 54).contains(&x) {
                            self.cfg.todos.retain(|(done, _)| !*done);
                            self.cfg.save();
                            self.render();
                        } else if (48..=70).contains(&y) && x >= w - 52 {
                            self.todo_adding = !self.todo_adding;
                            self.todo_draft.clear();
                            self.todo_cursor = 0;
                            self.set_no_activate(!self.todo_adding);
                            self.render();
                        } else if y >= 80 {
                            let start_y = if self.todo_adding { 110 } else { 80 };
                            let max_items = if self.todo_adding { 4 } else { 5 };
                            let t_off = self.todo_scroll.min(self.cfg.todos.len().saturating_sub(max_items));
                            if y >= start_y {
                                let idx = ((y - start_y) / 28) as usize + t_off;
                                if idx < self.cfg.todos.len() {
                                    if right {
                                        self.cfg.todos.remove(idx);
                                    } else {
                                        self.cfg.todos[idx].0 = !self.cfg.todos[idx].0;
                                    }
                                    self.cfg.save();
                                    self.render();
                                }
                            }
                        }
                    } else if (48..=70).contains(&y) && x >= w - 58 {
                        if !self.cfg.notes.is_empty() {
                            ocr::copy_to_clipboard(&self.cfg.notes);
                            self.show_hud(HudKind::Toast, Some("Notes copied".into()));
                        }
                    } else if y >= 78 {
                        self.notes_editing = true;
                        self.notes_cursor = char_len(&self.cfg.notes);
                        self.set_no_activate(false);
                        self.render();
                    }
                }
            }
            Tab::Water => {
                let rx = 206;
                let rw = w - rx - 14;
                let bw = (rw - 36) / 2;
                let left_btn = x >= rx + 14 && x <= rx + 14 + bw;
                let right_btn = x >= rx + 22 + bw && x <= rx + 22 + bw * 2;
                if (98..=132).contains(&y) {
                    self.water_reset_confirm = false;
                    if left_btn {
                        self.record_drink();
                        self.render();
                    } else if right_btn {
                        self.record_refill();
                        self.render();
                    }
                } else if (146..=174).contains(&y) {
                    self.water_reset_confirm = false;
                    if left_btn {
                        self.cfg.water_goal_ml = match self.cfg.water_goal_ml {
                            1500 => 2000,
                            2000 => 2500,
                            2500 => 3000,
                            _ => 1500,
                        };
                        self.cfg.save();
                        self.render();
                    } else if right_btn {
                        self.cfg.water_bottle_ml = match self.cfg.water_bottle_ml {
                            250 => 350,
                            350 => 500,
                            500 => 750,
                            _ => 250,
                        };
                        self.cfg.water_bottle_rem_ml =
                            self.cfg.water_bottle_rem_ml.min(self.cfg.water_bottle_ml);
                        self.cfg.save();
                        self.render();
                    }
                } else if (184..=212).contains(&y) {
                    if left_btn {
                        self.water_reset_confirm = false;
                        self.cfg.water_reminders = !self.cfg.water_reminders;
                        self.cfg.save();
                        self.render();
                    } else if right_btn {
                        if self.water_reset_confirm {
                            self.water_reset_confirm = false;
                            self.cfg.water_ml_today = 0;
                            self.cfg.water_bottle_rem_ml = self.cfg.water_bottle_ml;
                            self.cfg.water_refills_today = 0;
                            self.water_mins_since_rem = 0;
                            self.water_snooze_mins = 0;
                            self.cfg.save();
                        } else {
                            self.water_reset_confirm = true;
                        }
                        self.render();
                    }
                }
            }
            Tab::Shelf => {
                if (48..=68).contains(&y) {
                    if (174..=216).contains(&x) {
                        for p in self.shelf_files.drain(..) {
                            delete_if_shelf_cache(&p);
                        }
                        self.shelf_file_scroll = 0;
                        if self.cfg.remember_shelf {
                            self.cfg.saved_shelf.clear();
                            self.cfg.save();
                        }
                        self.render();
                    } else if x >= w - 62 {
                        self.clip_history.clear();
                        self.shelf_clip_scroll = 0;
                        if self.cfg.remember_clipboard {
                            self.cfg.saved_clips.clear();
                            self.cfg.save();
                        }
                        self.render();
                    }
                    return;
                }
                if y >= 74 {
                    let row = ((y - 74) / 36) as usize;
                    let clips = self.combined_clips();
                    let f_off = self.shelf_file_scroll.min(self.shelf_files.len().saturating_sub(4));
                    let c_off = self.shelf_clip_scroll.min(clips.len().saturating_sub(4));
                    let f_idx = row + f_off;
                    let c_idx = row + c_off;
                    if x < 224 && f_idx < self.shelf_files.len() {
                        if right {
                            let removed = self.shelf_files.remove(f_idx);
                            delete_if_shelf_cache(&removed);
                            if self.cfg.remember_shelf {
                                self.cfg.saved_shelf = self
                                    .shelf_files
                                    .iter()
                                    .map(|p| p.to_string_lossy().to_string())
                                    .collect();
                                self.cfg.save();
                            }
                            self.render();
                        } else {
                            self.drag_pending = Some((f_idx, x, y));
                        }
                    } else if x >= 232 && c_idx < clips.len() {
                        let (is_pinned, txt) = clips[c_idx].clone();
                        if x >= w - 44 && !right {
                            if is_pinned {
                                self.cfg.pinned_clips.retain(|s| s != &txt);
                            } else if self.cfg.pinned_clips.len() < 8 {
                                self.cfg.pinned_clips.insert(0, txt);
                            } else {
                                self.show_hud(HudKind::Toast, Some("Max 8 pinned clips reached".into()));
                                return;
                            }
                            self.cfg.save();
                            self.render();
                        } else if right {
                            if is_pinned {
                                self.cfg.pinned_clips.retain(|s| s != &txt);
                                self.cfg.save();
                            } else {
                                self.clip_history.retain(|s| s != &txt);
                                if self.cfg.remember_clipboard {
                                    self.cfg.saved_clips =
                                        self.clip_history.iter().take(15).cloned().collect();
                                    self.cfg.save();
                                }
                            }
                            self.render();
                        } else {
                            ocr::copy_to_clipboard(&txt);
                            self.show_hud(HudKind::Toast, Some("Copied from history".into()));
                        }
                    }
                }
            }
            Tab::Ask => {
                if (44..=74).contains(&y) && x >= w - 54 {
                    if let Some(txt) = read_clipboard_text() {
                        self.ask_sel_all = false;
                        edit_insert_str(&mut self.ask_input, &mut self.ask_cursor, &txt);
                        self.render();
                    }
                } else if (80..=102).contains(&y) {
                    if (14..=72).contains(&x) {
                        self.ask_mode = AskMode::Ask;
                    } else if (78..=158).contains(&x) {
                        self.ask_mode = AskMode::Translate;
                    } else if (164..=242).contains(&x) {
                        self.ask_mode = AskMode::Grammar;
                    } else if (248..=334).contains(&x) {
                        self.ask_mode = AskMode::Summarize;
                    } else if x >= w - 62 {
                        self.ask_input.clear();
                        self.ask_cursor = 0;
                        self.ask_sel_all = false;
                        self.ask_answer.clear();
                    }
                    self.render();
                } else if y >= 108 && !self.ask_answer.is_empty() {
                    ocr::copy_to_clipboard(&self.ask_answer);
                    self.ask_answer = format!("[Copied] {}", self.ask_answer);
                    self.render();
                }
            }
        }
    }

    fn run_ask_submit(&mut self) {
        let q = self.ask_input.trim().to_string();
        if q.is_empty() {
            return;
        }
        let low = q.to_ascii_lowercase();
        if low == "/ocr" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.set_mode(NotchMode::Collapsed);
            ocr::start_snip(self.hwnd.0 as usize);
            return;
        }
        if low == "/shot" || low == "/snip" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.set_mode(NotchMode::Collapsed);
            ocr::start_screenshot(self.hwnd.0 as usize);
            return;
        }
        if low == "/pin" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            let target = self.last_foreign_hwnd;
            self.set_mode(NotchMode::Collapsed);
            if let Some((title, pinned)) = toggle_pin_window(target) {
                let msg = if pinned {
                    format!("Pinned: {}", title)
                } else {
                    format!("Unpinned: {}", title)
                };
                self.show_hud(HudKind::Toast, Some(msg));
            } else {
                self.show_hud(HudKind::Toast, Some("No active window to pin".into()));
            }
            return;
        }
        if low == "/awake" || low == "/caffeine" || low.starts_with("/awake ") {
            self.ask_input.clear();
            self.ask_cursor = 0;
            if low == "/awake off" {
                self.set_keep_awake(false, 0);
                self.ask_answer = "Keep Awake: OFF".into();
            } else if let Some(arg) = low.strip_prefix("/awake ") {
                if let Some(mins) = calc::parse_duration_mins(arg) {
                    self.set_keep_awake(true, mins);
                    self.ask_answer = format!("Keep Awake: ON ({}m)", mins);
                } else {
                    let next = !self.keep_awake;
                    self.set_keep_awake(next, 0);
                    self.ask_answer = if next { "Keep Awake: ON".into() } else { "Keep Awake: OFF".into() };
                }
            } else {
                let next = !self.keep_awake;
                self.set_keep_awake(next, 0);
                self.ask_answer = if next { "Keep Awake: ON".into() } else { "Keep Awake: OFF".into() };
            }
            self.render();
            return;
        }
        if low == "/mic" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            if let Some(muted) = audio::toggle_mic_mute() {
                self.mic_muted = muted;
                self.ask_answer = if muted { "Mic: Muted".into() } else { "Mic: Live".into() };
            }
            self.render();
            return;
        }
        if low == "/lock" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.set_mode(NotchMode::Collapsed);
            sys::lock_workstation();
            return;
        }
        if low == "/help" || low == "/?" {
            self.ask_answer = calc::suggest_commands("/help").unwrap_or_default();
            self.render();
            return;
        }
        if low == "/pick" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.set_mode(NotchMode::Collapsed);
            ocr::start_eyedropper(self.hwnd.0 as usize);
            return;
        }
        if low == "/dnd" {
            self.cfg.dnd_mode = !self.cfg.dnd_mode;
            self.cfg.save();
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = if self.cfg.dnd_mode {
                "Do Not Disturb: ON".into()
            } else {
                "Do Not Disturb: OFF".into()
            };
            self.render();
            return;
        }
        if low == "/water" {
            self.record_drink();
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = format!(
                "Water: {} / {} ml",
                self.cfg.water_ml_today, self.cfg.water_goal_ml
            );
            self.render();
            return;
        }
        if low == "/settings" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            settings::open(self.hwnd.0 as usize, self.cfg.clone());
            return;
        }
        if low == "/clear" {
            self.shelf_files.clear();
            self.clip_history.clear();
            self.cfg.saved_clips.clear();
            self.cfg.saved_shelf.clear();
            self.cfg.save();
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = "Cleared Shelf & Clipboard history.".into();
            self.render();
            return;
        }
        if let Some(arg) = low.strip_prefix("/pomo ") {
            if let Ok(mins) = arg.trim().parse::<u32>() {
                self.cfg.pomo_focus_min = mins.clamp(1, 90);
                self.cfg.save();
                self.set_pomo_phase(PomoPhase::Focus);
                self.pomo_running = true;
                sys::set_timer(self.hwnd, TIMER_POMO, 1000);
                self.ask_input.clear();
                self.ask_cursor = 0;
                self.ask_answer = format!("Started {}m Focus timer.", self.cfg.pomo_focus_min);
                self.render();
                return;
            }
        }
        if let Some((secs, lbl)) = calc::parse_quick_timer(&q) {
            self.quick_timer_secs = secs;
            self.quick_timer_label = lbl.clone();
            sys::set_timer(self.hwnd, TIMER_QUICK, 1000);
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = format!("Quick timer started: {} ({}s)", lbl, secs);
            self.render();
            return;
        }
        if let Some(key) = q.strip_prefix("/key ") {
            self.cfg.gemini_api_key = key.trim().to_string();
            self.cfg.save();
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = "API key saved.".into();
            self.render();
            return;
        }
        if let Some(prov) = q.strip_prefix("/provider ") {
            let p = prov.trim().to_ascii_lowercase();
            if matches!(p.as_str(), "gemini" | "openai" | "groq" | "openrouter" | "ollama") {
                self.cfg.ai_provider = p.clone();
                self.cfg.save();
                self.ask_input.clear();
                self.ask_cursor = 0;
                self.ask_answer = format!(
                    "AI provider set to {} (default: {}).",
                    p,
                    ai::default_model_for(&p)
                );
            } else {
                self.ask_answer =
                    "Providers: gemini, openai, groq, openrouter, ollama.".into();
            }
            self.render();
            return;
        }
        if let Some(mdl) = q.strip_prefix("/model ") {
            let m = mdl.trim();
            self.cfg.ai_model = if m.eq_ignore_ascii_case("default") {
                String::new()
            } else {
                m.to_string()
            };
            self.cfg.save();
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.ask_answer = if self.cfg.ai_model.is_empty() {
                format!(
                    "Model reset to default ({}).",
                    ai::default_model_for(&self.cfg.ai_provider)
                )
            } else {
                format!("AI model set to {}.", self.cfg.ai_model)
            };
            self.render();
            return;
        }
        if q.eq_ignore_ascii_case("/tour") {
            self.ask_input.clear();
            self.ask_cursor = 0;
            self.onboarding_step = 1;
            self.set_mode(NotchMode::Expanded);
            return;
        }
        if let Some(res) = calc::eval_utility(&q) {
            ocr::copy_to_clipboard(&res);
            self.ask_answer = format!("Copied: {}", res);
            self.render();
            return;
        }
        if low == "/audio" {
            self.ask_input.clear();
            self.ask_cursor = 0;
            if let Some(name) = audio::cycle_audio_output() {
                self.ask_answer = format!("Audio: {}", name);
            } else {
                self.ask_answer = "Only 1 active audio output.".into();
            }
            self.render();
            return;
        }
        if let Some((_kind, url)) = calc::parse_web_action(&q) {
            self.ask_input.clear();
            self.ask_cursor = 0;
            open_shell(&url);
            self.set_mode(NotchMode::Collapsed);
            return;
        }
        if let Some(calc::EvalOutcome::Ready(res)) = calc::eval_ext(&q, self.hwnd.0 as usize) {
            ocr::copy_to_clipboard(&res);
            self.ask_answer = format!("Copied: {}", res);
            self.render();
            return;
        }
        if !ai::provider_requires_key(&self.cfg.ai_provider) || !self.cfg.gemini_api_key.is_empty() {
            let full_prompt = match self.ask_mode {
                AskMode::Ask => q,
                AskMode::Translate => format!(
                    "Detect the language. If Indonesian, translate to natural English; otherwise translate to natural Indonesian. Return only the translation:\n{}",
                    q
                ),
                AskMode::Grammar => format!(
                    "Fix grammar, spelling, and clarity concisely while preserving meaning and language. Return only the improved text:\n{}",
                    q
                ),
                AskMode::Summarize => format!(
                    "Summarize concisely in 3 short bullet points:\n{}",
                    q
                ),
            };
            self.ask_loading = true;
            self.ask_answer.clear();
            self.render();
            ai::ask_async(
                self.hwnd.0 as usize,
                ai::AiRequest {
                    provider: self.cfg.ai_provider.clone(),
                    api_key: self.cfg.gemini_api_key.clone(),
                    model: self.cfg.ai_model.clone(),
                    base_url: self.cfg.ai_base_url.clone(),
                    prompt: full_prompt,
                },
            );
        } else {
            self.ask_answer =
                "No API key set. Run /key YOUR_API_KEY, /provider ollama, or /help.".into();
            self.render();
        }
    }
}

#[cfg(windows)]
fn enumerate_monitors() -> Vec<(Option<HMONITOR>, RECT)> {
    unsafe extern "system" fn cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let vec = &mut *(data.0 as *mut Vec<(Option<HMONITOR>, RECT)>);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            vec.push((Some(hmon), mi.rcMonitor));
        }
        BOOL(1)
    }
    let mut list: Vec<(Option<HMONITOR>, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(cb),
            LPARAM(&mut list as *mut Vec<(Option<HMONITOR>, RECT)> as isize),
        );
    }
    if list.is_empty() {
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        list.push((
            None,
            RECT {
                left: 0,
                top: 0,
                right: sw.max(800),
                bottom: 1080,
            },
        ));
    }
    list
}

#[cfg(not(windows))]
fn enumerate_monitors() -> Vec<(Option<HMONITOR>, RECT)> {
    #[cfg(target_os = "linux")]
    return linux_host::enumerate_monitors();
    #[cfg(not(target_os = "linux"))]
    vec![(
        None,
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
    )]
}

fn pick_target_monitor(list: &[(Option<HMONITOR>, RECT)], idx: u8) -> (Option<HMONITOR>, RECT) {
    list.get(idx as usize)
        .copied()
        .unwrap_or_else(|| list[0])
}

fn merge_span_at(spans: &mut Vec<(i32, i32)>, point: i32, fallback: (i32, i32)) -> (i32, i32) {
    if spans.is_empty() {
        return fallback;
    }
    spans.sort_unstable_by_key(|&(a, b)| (a, b));
    let mut cur = spans[0];
    for &(a, b) in &spans[1..] {
        if a <= cur.1 {
            cur.1 = cur.1.max(b);
        } else {
            if point >= cur.0 && point < cur.1 {
                return cur;
            }
            cur = (a, b);
        }
    }
    if point >= cur.0 && point < cur.1 {
        cur
    } else {
        fallback
    }
}

/// Clamps `(raw_x, raw_y)` to the active monitor layout while allowing straddling across adjacent monitors.
fn clamp_to_monitors(monitors: &[RECT], raw_x: i32, raw_y: i32, pw: i32, ph: i32) -> (i32, i32) {
    if monitors.is_empty() {
        return (raw_x, raw_y);
    }
    let cx = raw_x + pw / 2;
    let cy = raw_y + ph / 2;
    let near = *monitors
        .iter()
        .min_by_key(|m| {
            let dx = (cx - cx.clamp(m.left, (m.right - 1).max(m.left))) as i64;
            let dy = (cy - cy.clamp(m.top, (m.bottom - 1).max(m.top))) as i64;
            dx * dx + dy * dy
        })
        .unwrap();

    let near_cx = cx.clamp(near.left, (near.right - 1).max(near.left));
    let near_cy = cy.clamp(near.top, (near.bottom - 1).max(near.top));

    let mut h_spans: Vec<(i32, i32)> = monitors
        .iter()
        .filter(|m| m.top <= near_cy && near_cy < m.bottom)
        .map(|m| (m.left, m.right))
        .collect();
    let (min_x, max_right) = merge_span_at(&mut h_spans, near_cx, (near.left, near.right));
    let sx = raw_x.clamp(min_x, (max_right - pw).max(min_x));

    let sx_mid = sx + pw / 2;
    let mut v_spans: Vec<(i32, i32)> = monitors
        .iter()
        .filter(|m| m.left <= sx_mid && sx_mid < m.right)
        .map(|m| (m.top, m.bottom))
        .collect();
    let (min_y, max_bottom) = merge_span_at(&mut v_spans, near_cy, (near.top, near.bottom));
    let sy = raw_y.clamp(min_y, (max_bottom - ph).max(min_y));

    (sx, sy)
}

fn shelf_cache_dir() -> PathBuf {
    config::config_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("shelf")
}

fn delete_if_shelf_cache(p: &std::path::Path) {
    let dir = shelf_cache_dir();
    if p.parent() == Some(dir.as_path()) {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(not(windows))]
fn toggle_pin_window(_target: HWND) -> Option<(String, bool)> {
    None
}

#[cfg(windows)]
fn toggle_pin_window(target: HWND) -> Option<(String, bool)> {
    unsafe {
        if target.0.is_null() || !IsWindow(target).as_bool() {
            return None;
        }
        let mut cls = [0u16; 64];
        let clen = GetClassNameW(target, &mut cls) as usize;
        if clen > 0 {
            let cname = String::from_utf16_lossy(&cls[..clen]);
            if matches!(
                cname.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotchiWindow"
            ) {
                return None;
            }
        }
        let ex = GetWindowLongW(target, GWL_EXSTYLE) as u32;
        let is_top = (ex & WS_EX_TOPMOST.0) != 0;
        let next_top = !is_top;
        let insert_after = if next_top {
            HWND_TOPMOST
        } else {
            windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            target,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(target, &mut buf) as usize;
        let raw = if len > 0 {
            String::from_utf16_lossy(&buf[..len])
        } else {
            "Window".to_string()
        };
        let short: String = raw.chars().take(24).collect();
        Some((short, next_top))
    }
}

fn open_shell(target: &str) {
    #[cfg(windows)]
    {
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR(op.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOW,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(target).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

#[cfg(windows)]
unsafe fn ensure_topmost(hwnd: HWND) {
    let _ = SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}

#[cfg(windows)]
unsafe fn is_real_fullscreen(hwnd: HWND) -> bool {
    if let Ok(state) = SHQueryUserNotificationState() {
        if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
            return true;
        }
        if state != QUNS_BUSY {
            return false;
        }
    } else {
        return false;
    }

    let mut cls = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut cls) as usize;
    if len > 0 {
        let name = String::from_utf16_lossy(&cls[..len]);
        if matches!(
            name.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        ) {
            return false;
        }
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    if (style & (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_MAXIMIZE.0)) != 0 {
        return false;
    }
    let mut rc = RECT::default();
    if GetWindowRect(hwnd, &mut rc).is_err() {
        return false;
    }
    let hmon = MonitorFromPoint(
        windows::Win32::Foundation::POINT {
            x: (rc.left + rc.right) / 2,
            y: (rc.top + rc.bottom) / 2,
        },
        MONITOR_DEFAULTTOPRIMARY,
    );
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
        return false;
    }
    rc.left <= mi.rcMonitor.left
        && rc.top <= mi.rcMonitor.top
        && rc.right >= mi.rcMonitor.right
        && rc.bottom >= mi.rcMonitor.bottom
}

#[cfg(windows)]
unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_obj: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let st = app();
    if hwnd == st.hwnd || hwnd.0.is_null() {
        return;
    }
    st.last_foreign_hwnd = hwnd;
    if st.cfg.hide_fullscreen {
        let is_fs = is_real_fullscreen(hwnd);
        if is_fs != st.hidden_fs {
            st.hidden_fs = is_fs;
            if is_fs {
                let _ = ShowWindow(st.hwnd, SW_HIDE);
            } else {
                ensure_topmost(st.hwnd);
                st.render();
            }
        }
    }
    if !st.hidden_fs {
        ensure_topmost(st.hwnd);
    }
}

#[cfg(windows)]
fn is_clipboard_sensitive(cf_excl: u32, cf_hist: u32) -> bool {
    unsafe {
        if cf_excl != 0 && IsClipboardFormatAvailable(cf_excl).is_ok() {
            return true;
        }
        if cf_hist != 0 && IsClipboardFormatAvailable(cf_hist).is_ok() {
            if let Ok(h) = GetClipboardData(cf_hist) {
                let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u32;
                if !ptr.is_null() {
                    let allow = *ptr;
                    let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
                    if allow == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(not(windows))]
fn read_clipboard_text() -> Option<String> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("pbpaste").output().ok()?;
        return out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned());
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(out) = Command::new("wl-paste").arg("--no-newline").output() {
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).into_owned());
            }
        }
        if let Ok(out) = Command::new("xclip")
            .args(["-o", "-selection", "clipboard"])
            .output()
        {
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).into_owned());
            }
        }
        None
    }
}

#[cfg(windows)]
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
                while *ptr.add(len) != 0 && len < 4096 {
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

fn lparam_to_logical(lparam: LPARAM, scale: f32) -> (i32, i32) {
    let s = scale.max(0.01);
    let x = (((lparam.0 & 0xFFFF) as i16 as i32) as f32 / s).round() as i32;
    let y = ((((lparam.0 >> 16) & 0xFFFF) as i16 as i32) as f32 / s).round() as i32;
    (x, y)
}

#[cfg(windows)]
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if unsafe { (*std::ptr::addr_of!(APP)).is_some() }
        && msg == app().taskbar_created_msg
        && msg != 0
    {
        let st = app();
        tray::add_tray(hwnd, st.tray_icon);
        return LRESULT(0);
    }

    match msg {
        WM_CREATE => {
            let _ = AddClipboardFormatListener(hwnd);
            DragAcceptFiles(hwnd, true);
            let _ = RegisterHotKey(hwnd, HOTKEY_ASK, MOD_CONTROL | MOD_ALT, VK_SPACE.0 as u32);
            let _ = RegisterHotKey(hwnd, HOTKEY_OCR, MOD_CONTROL | MOD_ALT, b'T' as u32);
            let _ = RegisterHotKey(hwnd, HOTKEY_MIC, MOD_CONTROL | MOD_ALT, b'M' as u32);
            let _ = RegisterHotKey(hwnd, HOTKEY_PIN, MOD_CONTROL | MOD_ALT, b'P' as u32);
            let _ = RegisterHotKey(hwnd, HOTKEY_SHOT, MOD_CONTROL | MOD_ALT, b'S' as u32);
            LRESULT(0)
        }
        WM_DESTROY => {
            let st = app();
            if st.keep_awake {
                st.set_keep_awake(false, 0);
            }
            let _ = RemoveClipboardFormatListener(hwnd);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ASK);
            let _ = UnregisterHotKey(hwnd, HOTKEY_OCR);
            let _ = UnregisterHotKey(hwnd, HOTKEY_MIC);
            let _ = UnregisterHotKey(hwnd, HOTKEY_PIN);
            let _ = UnregisterHotKey(hwnd, HOTKEY_SHOT);
            tray::remove_tray(hwnd, st.tray_icon);
            updater::apply_staged_update(false);
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_HOTKEY => {
            let st = app();
            match wparam.0 as i32 {
                HOTKEY_ASK => {
                    st.onboarding_step = 0;
                    if st.cfg.show_ask {
                        st.tab = Tab::Ask;
                    } else {
                        st.ensure_valid_tab();
                    }
                    st.set_mode(NotchMode::Expanded);
                    st.set_no_activate(st.tab != Tab::Ask);
                    st.render();
                }
                HOTKEY_OCR => {
                    ocr::start_snip(hwnd.0 as usize);
                }
                HOTKEY_MIC => {
                    if let Some(muted) = audio::toggle_mic_mute() {
                        st.mic_muted = muted;
                        st.show_hud(
                            HudKind::Toast,
                            Some(if muted { "Mic: Muted" } else { "Mic: Live" }.into()),
                        );
                    }
                }
                HOTKEY_PIN => {
                    let fg = GetForegroundWindow();
                    let target = if fg == st.hwnd || fg.0.is_null() {
                        st.last_foreign_hwnd
                    } else {
                        fg
                    };
                    if let Some((title, pinned)) = toggle_pin_window(target) {
                        let msg = if pinned {
                            format!("Pinned: {}", title)
                        } else {
                            format!("Unpinned: {}", title)
                        };
                        st.show_hud(HudKind::Toast, Some(msg));
                    } else {
                        st.show_hud(HudKind::Toast, Some("No active window to pin".into()));
                    }
                }
                HOTKEY_SHOT => {
                    ocr::start_screenshot(hwnd.0 as usize);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let st = app();
            match wparam.0 {
                TIMER_ANIM => {
                    let dw = st.target_w - st.cur_w;
                    let dh = st.target_h - st.cur_h;
                    st.lyric_anim = (st.lyric_anim + 0.16).min(1.0);
                    if dw.abs() < 0.8 && dh.abs() < 0.8 && st.lyric_anim >= 0.999 {
                        st.cur_w = st.target_w;
                        st.cur_h = st.target_h;
                        st.lyric_anim = 1.0;
                        st.animating = false;
                        let _ = KillTimer(hwnd, TIMER_ANIM);
                    } else {
                        st.cur_w += dw * 0.38;
                        st.cur_h += dh * 0.38;
                    }
                    st.render();
                }
                TIMER_HUD => {
                    let _ = KillTimer(hwnd, TIMER_HUD);
                    if st.mode == NotchMode::Hud {
                        st.set_mode(NotchMode::Collapsed);
                    }
                }
                TIMER_POMO => {
                    if st.pomo_running {
                        if st.pomo_phase == PomoPhase::Stopwatch {
                            st.pomo_secs += 1;
                        } else if st.pomo_secs > 0 {
                            st.pomo_secs -= 1;
                        } else {
                            let finished = st.pomo_phase;
                            if finished == PomoPhase::Focus {
                                st.cfg.ensure_today();
                                st.cfg.focus_today_min += st.cfg.pomo_focus_min;
                                st.cfg.focus_today_sessions += 1;
                                st.cfg.save();
                                let next = if st.cfg.focus_today_sessions % 4 == 0 {
                                    PomoPhase::LongBreak
                                } else {
                                    PomoPhase::ShortBreak
                                };
                                st.set_pomo_phase(next);
                                st.show_hud(HudKind::PomoAlert, Some("Focus done!".into()));
                            } else {
                                st.set_pomo_phase(PomoPhase::Focus);
                                st.show_hud(HudKind::PomoAlert, Some("Break over!".into()));
                            }
                            st.chime();
                        }
                        if st.mode == NotchMode::Collapsed
                            || (st.mode == NotchMode::Expanded && st.tab == Tab::Focus)
                        {
                            st.render();
                        }
                    }
                }
                TIMER_QUICK => {
                    if st.quick_timer_secs > 0 {
                        st.quick_timer_secs -= 1;
                        if st.quick_timer_secs == 0 {
                            let _ = KillTimer(hwnd, TIMER_QUICK);
                            st.chime();
                            let lbl = st.quick_timer_label.clone();
                            st.show_hud(HudKind::Toast, Some(format!("{} time's up!", lbl)));
                        } else if st.mode == NotchMode::Collapsed
                            || (st.mode == NotchMode::Expanded && st.tab == Tab::Focus)
                        {
                            st.render();
                        }
                    } else {
                        let _ = KillTimer(hwnd, TIMER_QUICK);
                    }
                }
                TIMER_TRIM => {
                    let _ = KillTimer(hwnd, TIMER_TRIM);
                    st.canvas.trim_memory();
                    sys::trim_memory();
                }
                TIMER_NET => {
                    if st.cfg.show_net_speed && !st.hidden_fs && st.sample_net_speed() {
                        st.render();
                    }
                }
                TIMER_CAPS => {
                    let caps = (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0;
                    if caps != st.caps_on {
                        st.caps_on = caps;
                        st.show_hud(
                            HudKind::Toast,
                            Some(if caps { "Caps Lock: ON" } else { "Caps Lock: OFF" }.into()),
                        );
                    }
                    static mut PRIV_TICK: u8 = 0;
                    PRIV_TICK = PRIV_TICK.wrapping_add(1);
                    if PRIV_TICK % 13 == 0 && !st.hidden_fs && st.mode == NotchMode::Collapsed {
                        let (mic, cam) = audio::get_privacy_state();
                        if mic != st.mic_active || cam != st.cam_active {
                            st.mic_active = mic;
                            st.cam_active = cam;
                            st.render();
                        }
                    }
                }
                TIMER_LYRICS => {
                    let cur = st.active_lyric_index();
                    let changed = cur != st.last_lyric_idx;
                    if changed {
                        st.last_lyric_idx = cur;
                        st.lyric_anim = 0.0;
                        st.start_anim();
                    }
                    st.lyrics_tick = st.lyrics_tick.wrapping_add(1);
                    if changed && st.mode == NotchMode::Collapsed {
                        st.render();
                    } else if st.mode == NotchMode::Expanded
                        && st.tab == Tab::Media
                        && (changed || st.lyrics_tick % 4 == 0)
                    {
                        st.render();
                    }
                }
                TIMER_MINUTE => {
                    // 1-minute tick: refresh collapsed clock + check awake timer + water schedule
                    if st.keep_awake && st.awake_rem_mins > 0 {
                        st.awake_rem_mins -= 1;
                        if st.awake_rem_mins == 0 {
                            st.set_keep_awake(false, 0);
                            st.show_hud(HudKind::Toast, Some("Keep Awake ended".into()));
                        }
                    }
                    if st.mode == NotchMode::Collapsed && !st.show_collapsed_lyrics() {
                        st.render();
                    }
                    if st.cfg.show_water && st.cfg.water_reminders {
                        let (hh, _) = config::current_hm();
                        if st.cfg.is_in_water_active_hours(hh) {
                            if st.water_snooze_mins > 0 {
                                st.water_snooze_mins -= 1;
                                if st.water_snooze_mins == 0 {
                                    st.chime();
                                    st.show_hud(HudKind::WaterAlert, None);
                                }
                            } else {
                                st.water_mins_since_rem += 1;
                                if st.water_mins_since_rem >= st.cfg.effective_water_interval_min() {
                                    st.water_mins_since_rem = 0;
                                    st.chime();
                                    st.show_hud(HudKind::WaterAlert, None);
                                }
                            }
                        }
                    }
                }
                TIMER_PEEK => {
                    let _ = KillTimer(hwnd, TIMER_PEEK);
                    st.peek_timer_on = false;
                    if st.mode == NotchMode::Collapsed && st.cfg.hover_peek && st.hover_x >= 0 {
                        st.set_mode(NotchMode::Expanded);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let st = app();
            let (x, y) = lparam_to_logical(lparam, st.canvas.scale);
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) };
            let cw = st.cur_w.round() as i32;
            let ch = st.cur_h.round() as i32;
            if st.mode == NotchMode::Expanded && x >= cw - 14 && y >= ch - 14 {
                st.win_resize_start = Some((pt.x, pt.y, st.cfg.win_scale_pct));
                st.win_resizing = true;
                unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                }
            } else {
                st.win_drag_start = Some((pt.x, pt.y, st.cfg.pos_offset_x, st.cfg.pos_offset_y));
                st.win_dragging = false;
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let st = app();
            if st.win_resizing {
                st.win_resizing = false;
                st.win_resize_start = None;
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
                st.cfg.save();
                return LRESULT(0);
            }
            if st.win_dragging {
                st.finish_window_drag();
                return LRESULT(0);
            }
            if st.win_drag_start.take().is_some() {
                let (x, y) = lparam_to_logical(lparam, st.canvas.scale);
                st.handle_click(x, y, false);
            }
            if let Some((f_idx, _, _)) = st.drag_pending.take() {
                if let Some(p) = st.shelf_files.get(f_idx) {
                    let path = p.to_string_lossy().to_string();
                    open_shell(&path);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let st = app();
            let (x, y) = lparam_to_logical(lparam, st.canvas.scale);
            st.handle_click(x, y, true);
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let st = app();
            if st.mode == NotchMode::Collapsed {
                if let Some(tx) = &st.media_tx {
                    let _ = tx.send(MediaCmd::PlayPause);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let st = app();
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
            let was_outside = st.hover_x < 0;
            let (x, y) = lparam_to_logical(lparam, st.canvas.scale);
            st.hover_x = x;
            st.hover_y = y;

            if let Some((rx0, ry0, start_pct)) = st.win_resize_start {
                if (wparam.0 & 0x0001) == 0 {
                    st.win_resizing = false;
                    st.win_resize_start = None;
                    unsafe {
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                    }
                    st.cfg.save();
                } else {
                    let mut pt = windows::Win32::Foundation::POINT::default();
                    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) };
                    let delta = (pt.x - rx0) + (pt.y - ry0);
                    let new_pct = ((start_pct as f32) + (delta as f32 * 0.25))
                        .round()
                        .clamp(75.0, 150.0) as u8;
                    if new_pct != st.cfg.win_scale_pct {
                        st.cfg.win_scale_pct = new_pct;
                        st.render();
                    }
                    return LRESULT(0);
                }
            }

            if let Some((sx0, sy0, ox0, oy0)) = st.win_drag_start {
                if (wparam.0 & 0x0001) == 0 {
                    if st.win_dragging {
                        st.finish_window_drag();
                    } else {
                        st.win_drag_start = None;
                    }
                } else {
                    let mut pt = windows::Win32::Foundation::POINT::default();
                    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) };
                    let dx = pt.x - sx0;
                    let dy = pt.y - sy0;
                    if !st.win_dragging && (dx.abs() > 5 || dy.abs() > 5) {
                        st.win_dragging = true;
                        unsafe {
                            windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
                        }
                    }
                    if st.win_dragging {
                        st.cfg.pos_offset_x = ox0 + dx;
                        st.cfg.pos_offset_y = oy0 + dy;
                        st.render();
                        return LRESULT(0);
                    }
                }
            }

            if let Some((f_idx, dx0, dy0)) = st.drag_pending {
                if (x - dx0).abs() > 5 || (y - dy0).abs() > 5 {
                    st.drag_pending = None;
                    if let Some(p) = st.shelf_files.get(f_idx) {
                        let path = p.to_string_lossy().to_string();
                        drag::start_file_drag(&path);
                    }
                    return LRESULT(0);
                }
            }

            if st.mode == NotchMode::Collapsed {
                if let Ok(hc) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(hc);
                }
                if st.cfg.hover_peek && !st.peek_timer_on {
                    st.peek_timer_on = true;
                    let _ = SetTimer(hwnd, TIMER_PEEK, 350, None);
                }
                if was_outside {
                    st.render();
                }
            } else if st.mode == NotchMode::Expanded {
                let cw = st.cur_w.round() as i32;
                let ch = st.cur_h.round() as i32;
                if x >= cw - 14 && y >= ch - 14 {
                    if let Ok(hc) = LoadCursorW(None, windows::Win32::UI::WindowsAndMessaging::IDC_SIZENWSE) {
                        SetCursor(hc);
                    }
                } else {
                    let todo_valid = st.tab == Tab::Focus
                        && st.focus_right == FocusRightTab::Todo
                        && x >= 242
                        && {
                            let start_y = if st.todo_adding { 110 } else { 80 };
                            let max_items = if st.todo_adding { 4 } else { 5 };
                            let t_off = st.todo_scroll.min(st.cfg.todos.len().saturating_sub(max_items));
                            y >= start_y
                                && ((y - start_y) / 28) >= 0
                                && (((y - start_y) / 28) as usize + t_off) < st.cfg.todos.len()
                        };
                    let shelf_valid = st.tab == Tab::Shelf
                        && (((48..=68).contains(&y) && ((174..=216).contains(&x) || x >= cw - 62))
                            || (y >= 74 && {
                                let row = ((y - 74) / 36) as usize;
                                let clips = st.combined_clips();
                                let f_off = st.shelf_file_scroll.min(st.shelf_files.len().saturating_sub(4));
                                let c_off = st.shelf_clip_scroll.min(clips.len().saturating_sub(4));
                                (x < 224 && row + f_off < st.shelf_files.len())
                                    || (x >= 232 && row + c_off < clips.len())
                            }));
                    let over_click = (y < 38 && ((14..=388).contains(&x) || x >= cw - 68))
                        || ((244..=272).contains(&y) && (16..=452).contains(&x))
                        || (st.tab == Tab::Media
                            && (((202..=236).contains(&y) && (14..=454).contains(&x))
                                || ((86..=100).contains(&y) && st.media.duration_ms > 0)))
                        || (st.tab == Tab::Focus
                            && (((50..=72).contains(&y) && (20..=218).contains(&x))
                                || (!st.pomo_running
                                    && st.pomo_phase != PomoPhase::Stopwatch
                                    && (110..=134).contains(&y)
                                    && ((24..=48).contains(&x) || (190..=214).contains(&x)))
                                || ((174..=202).contains(&y) && (26..=212).contains(&x))
                                || ((48..=70).contains(&y) && x >= 242)
                                || todo_valid
                                || (st.focus_right == FocusRightTab::Notes
                                    && x >= 242
                                    && (78..=226).contains(&y))))
                        || (st.tab == Tab::Water && x >= 220 && (98..=212).contains(&y))
                        || shelf_valid
                        || (st.tab == Tab::Ask
                            && (((44..=74).contains(&y) && x >= cw - 54)
                                || ((80..=102).contains(&y) && (14..=cw - 14).contains(&x))
                                || ((108..=238).contains(&y) && !st.ask_answer.is_empty())));
                    if let Ok(hc) = LoadCursorW(None, if over_click { IDC_HAND } else { IDC_ARROW }) {
                        SetCursor(hc);
                    }
                }
                st.render();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let st = app();
            st.tracking_leave = false;
            st.hover_x = -1;
            st.hover_y = -1;
            st.drag_pending = None;
            if st.peek_timer_on {
                st.peek_timer_on = false;
                let _ = KillTimer(hwnd, TIMER_PEEK);
            }
            st.render();
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let st = app();
            let delta = ((wparam.0 >> 16) as i16) as i32;
            if st.mode == NotchMode::Collapsed || (st.mode == NotchMode::Hud && st.hud_kind == HudKind::Volume) {
                if delta != 0 {
                    audio::step_volume(if delta > 0 { 4 } else { -4 });
                }
            } else if st.mode == NotchMode::Expanded && st.tab == Tab::Focus && st.hover_x >= 234 {
                let max_items = if st.todo_adding { 4 } else { 5 };
                let max_off = st.cfg.todos.len().saturating_sub(max_items);
                if delta < 0 {
                    st.todo_scroll = (st.todo_scroll + 1).min(max_off);
                } else {
                    st.todo_scroll = st.todo_scroll.saturating_sub(1);
                }
                st.render();
            } else if st.mode == NotchMode::Expanded && st.tab == Tab::Shelf {
                let step_down = delta < 0;
                if st.hover_x < 224 {
                    let max_off = st.shelf_files.len().saturating_sub(4);
                    if step_down {
                        st.shelf_file_scroll = (st.shelf_file_scroll + 1).min(max_off);
                    } else {
                        st.shelf_file_scroll = st.shelf_file_scroll.saturating_sub(1);
                    }
                } else {
                    let max_off = st.combined_clips().len().saturating_sub(4);
                    if step_down {
                        st.shelf_clip_scroll = (st.shelf_clip_scroll + 1).min(max_off);
                    } else {
                        st.shelf_clip_scroll = st.shelf_clip_scroll.saturating_sub(1);
                    }
                }
                st.render();
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32;
            if active == WA_INACTIVE {
                let st = app();
                if st.mode == NotchMode::Expanded
                    && (st.tab == Tab::Ask || st.todo_adding || st.notes_editing)
                {
                    st.set_mode(NotchMode::Collapsed);
                }
            }
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
            let st = app();
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; len as usize + 1];
                    DragQueryFileW(hdrop, i, Some(&mut buf));
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    st.shelf_files.insert(0, PathBuf::from(path));
                    if st.shelf_files.len() > 16 {
                        if let Some(old) = st.shelf_files.pop() {
                            delete_if_shelf_cache(&old);
                        }
                    }
                }
            }
            DragFinish(hdrop);
            if st.cfg.remember_shelf {
                st.cfg.saved_shelf = st
                    .shelf_files
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                st.cfg.save();
            }
            st.tab = Tab::Shelf;
            st.set_mode(NotchMode::Expanded);
            LRESULT(0)
        }
        WM_CLIPBOARDUPDATE => {
            let st = app();
            if OpenClipboard(None).is_ok() {
                if !is_clipboard_sensitive(st.cf_exclude_mon, st.cf_can_history) {
                    if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
                        let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u16;
                        if !ptr.is_null() {
                            let mut len = 0usize;
                            while *ptr.add(len) != 0 && len < 4096 {
                                len += 1;
                            }
                            let txt =
                                String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
                            let trim = txt.trim().to_string();
                            if !trim.is_empty() && st.clip_history.front() != Some(&trim) {
                                st.clip_history.push_front(trim);
                                if st.clip_history.len() > 20 {
                                    st.clip_history.pop_back();
                                }
                                if st.cfg.remember_clipboard {
                                    st.cfg.saved_clips =
                                        st.clip_history.iter().take(15).cloned().collect();
                                    st.cfg.save();
                                }
                            }
                        }
                    } else if IsClipboardFormatAvailable(8).is_ok() {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let base = std::env::var_os("LOCALAPPDATA")
                            .map(PathBuf::from)
                            .unwrap_or_else(|| PathBuf::from("."));
                        let img_path = base.join("Notchi").join("shelf").join(format!("clip_{}.png", ts));
                        let _ = ocr::spawn_clipboard_dib_to_png(hwnd.0 as usize, img_path);
                    }
                }
                let _ = CloseClipboard();
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let st = app();
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                st.set_mode(NotchMode::Collapsed);
                return LRESULT(0);
            }
            if st.mode != NotchMode::Expanded {
                return LRESULT(0);
            }
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let is_ask = st.tab == Tab::Ask;
            let is_todo = st.tab == Tab::Focus && st.focus_right == FocusRightTab::Todo && st.todo_adding;
            let is_notes = st.tab == Tab::Focus && st.focus_right == FocusRightTab::Notes && st.notes_editing;
            let typing = is_ask || is_todo || is_notes;

            if (ctrl || !typing) && (b'1' as u16..=b'5' as u16).contains(&vk) {
                let tabs = [Tab::Media, Tab::Focus, Tab::Water, Tab::Shelf, Tab::Ask];
                let next_tab = tabs[(vk - b'1' as u16) as usize];
                st.tab = next_tab;
                st.todo_adding = false;
                st.notes_editing = false;
                st.water_reset_confirm = false;
                st.set_no_activate(next_tab != Tab::Ask);
                st.sync_lyrics_timer();
                st.render();
                return LRESULT(0);
            }
            if vk == VK_TAB.0 && (ctrl || !typing) {
                let tabs = [Tab::Media, Tab::Focus, Tab::Water, Tab::Shelf, Tab::Ask];
                let cur = tabs.iter().position(|&t| t == st.tab).unwrap_or(0);
                let next_tab = tabs[(cur + 1) % tabs.len()];
                st.tab = next_tab;
                st.todo_adding = false;
                st.notes_editing = false;
                st.water_reset_confirm = false;
                st.set_no_activate(next_tab != Tab::Ask);
                st.sync_lyrics_timer();
                st.render();
                return LRESULT(0);
            }
            if !typing {
                return LRESULT(0);
            }

            if ctrl && vk == b'A' as u16 && is_ask {
                st.ask_sel_all = true;
                st.ask_cursor = char_len(&st.ask_input);
                st.render();
                return LRESULT(0);
            }
            if ctrl && vk == b'V' as u16 {
                if let Some(txt) = read_clipboard_text() {
                    if is_ask {
                        if st.ask_sel_all {
                            st.ask_input.clear();
                            st.ask_cursor = 0;
                            st.ask_sel_all = false;
                        }
                        edit_insert_str(&mut st.ask_input, &mut st.ask_cursor, &txt);
                    } else if is_todo {
                        edit_insert_str(&mut st.todo_draft, &mut st.todo_cursor, &txt);
                    } else if is_notes {
                        edit_insert_str(&mut st.cfg.notes, &mut st.notes_cursor, &txt);
                        st.cfg.save();
                    }
                    st.render();
                }
                return LRESULT(0);
            }
            if ctrl && vk == b'U' as u16 {
                if is_ask {
                    st.ask_input.clear();
                    st.ask_cursor = 0;
                    st.ask_sel_all = false;
                } else if is_todo {
                    st.todo_draft.clear();
                    st.todo_cursor = 0;
                } else if is_notes {
                    st.cfg.notes.clear();
                    st.notes_cursor = 0;
                    st.cfg.save();
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_LEFT.0 {
                st.ask_sel_all = false;
                if is_ask {
                    st.ask_cursor = st.ask_cursor.saturating_sub(1);
                } else if is_todo {
                    st.todo_cursor = st.todo_cursor.saturating_sub(1);
                } else if is_notes {
                    st.notes_cursor = st.notes_cursor.saturating_sub(1);
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_RIGHT.0 {
                st.ask_sel_all = false;
                if is_ask {
                    st.ask_cursor = (st.ask_cursor + 1).min(char_len(&st.ask_input));
                } else if is_todo {
                    st.todo_cursor = (st.todo_cursor + 1).min(char_len(&st.todo_draft));
                } else if is_notes {
                    st.notes_cursor = (st.notes_cursor + 1).min(char_len(&st.cfg.notes));
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_HOME.0 {
                st.ask_sel_all = false;
                if is_ask {
                    st.ask_cursor = 0;
                } else if is_todo {
                    st.todo_cursor = 0;
                } else if is_notes {
                    st.notes_cursor = 0;
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_END.0 {
                st.ask_sel_all = false;
                if is_ask {
                    st.ask_cursor = char_len(&st.ask_input);
                } else if is_todo {
                    st.todo_cursor = char_len(&st.todo_draft);
                } else if is_notes {
                    st.notes_cursor = char_len(&st.cfg.notes);
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_BACK.0 {
                if is_ask {
                    if st.ask_sel_all {
                        st.ask_input.clear();
                        st.ask_cursor = 0;
                        st.ask_sel_all = false;
                    } else {
                        edit_backspace(&mut st.ask_input, &mut st.ask_cursor, ctrl);
                    }
                } else if is_todo {
                    edit_backspace(&mut st.todo_draft, &mut st.todo_cursor, ctrl);
                } else if is_notes {
                    edit_backspace(&mut st.cfg.notes, &mut st.notes_cursor, ctrl);
                    st.cfg.save();
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_DELETE.0 {
                if is_ask {
                    if st.ask_sel_all {
                        st.ask_input.clear();
                        st.ask_cursor = 0;
                        st.ask_sel_all = false;
                    } else {
                        edit_delete(&mut st.ask_input, &mut st.ask_cursor);
                    }
                } else if is_todo {
                    edit_delete(&mut st.todo_draft, &mut st.todo_cursor);
                } else if is_notes {
                    edit_delete(&mut st.cfg.notes, &mut st.notes_cursor);
                    st.cfg.save();
                }
                st.render();
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 {
                if is_todo {
                    let t = st.todo_draft.trim().to_string();
                    if !t.is_empty() {
                        st.cfg.todos.insert(0, (false, t));
                        st.cfg.save();
                    }
                    st.todo_adding = false;
                    st.todo_draft.clear();
                    st.todo_cursor = 0;
                    st.set_no_activate(true);
                    st.render();
                } else if is_notes {
                    edit_insert(&mut st.cfg.notes, &mut st.notes_cursor, '\n');
                    st.cfg.save();
                    st.render();
                } else if is_ask {
                    st.ask_sel_all = false;
                    st.run_ask_submit();
                }
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let st = app();
            if st.mode == NotchMode::Expanded {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if !ch.is_control() {
                        if st.tab == Tab::Ask {
                            if st.ask_sel_all {
                                st.ask_input.clear();
                                st.ask_cursor = 0;
                                st.ask_sel_all = false;
                            }
                            edit_insert(&mut st.ask_input, &mut st.ask_cursor, ch);
                            st.render();
                        } else if st.tab == Tab::Focus
                            && st.focus_right == FocusRightTab::Todo
                            && st.todo_adding
                        {
                            edit_insert(&mut st.todo_draft, &mut st.todo_cursor, ch);
                            st.render();
                        } else if st.tab == Tab::Focus
                            && st.focus_right == FocusRightTab::Notes
                            && st.notes_editing
                        {
                            edit_insert(&mut st.cfg.notes, &mut st.notes_cursor, ch);
                            st.cfg.save();
                            st.render();
                        }
                    }
                }
            }
            LRESULT(0)
        }
        tray::WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONDOWN {
                let st = app();
                tray::show_menu(
                    hwnd,
                    st.cfg.lyrics_enabled,
                    st.cfg.lyrics_lines,
                    st.cfg.opacity_pct,
                    st.cfg.water_reminders,
                    st.cfg.dnd_mode,
                    st.keep_awake,
                    st.cfg.minimal_pill,
                    st.cfg.hide_fullscreen,
                    config::is_autostart_enabled(),
                );
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let st = app();
            match id {
                tray::ID_TRAY_SETTINGS => {
                    settings::open(hwnd.0 as usize, st.cfg.clone());
                }
                tray::ID_TRAY_ASK => {
                    st.tab = Tab::Ask;
                    st.set_mode(NotchMode::Expanded);
                    st.set_no_activate(false);
                }
                tray::ID_TRAY_OCR => ocr::start_snip(hwnd.0 as usize),
                tray::ID_TRAY_SHOT => ocr::start_screenshot(hwnd.0 as usize),
                tray::ID_TRAY_PICK => ocr::start_eyedropper(hwnd.0 as usize),
                tray::ID_TRAY_PIN => {
                    if let Some((title, pinned)) = toggle_pin_window(st.last_foreign_hwnd) {
                        let msg = if pinned {
                            format!("Pinned: {}", title)
                        } else {
                            format!("Unpinned: {}", title)
                        };
                        st.show_hud(HudKind::Toast, Some(msg));
                    } else {
                        st.show_hud(HudKind::Toast, Some("No active window to pin".into()));
                    }
                }
                tray::ID_TRAY_MIC => {
                    if let Some(muted) = audio::toggle_mic_mute() {
                        st.mic_muted = muted;
                        st.show_hud(
                            HudKind::Toast,
                            Some(if muted { "Mic: Muted" } else { "Mic: Live" }.into()),
                        );
                    }
                }
                tray::ID_TRAY_AUDIO_OUT => {
                    if let Some(name) = audio::cycle_audio_output() {
                        st.show_hud(HudKind::Toast, Some(format!("Audio: {}", name)));
                    } else {
                        st.show_hud(HudKind::Toast, Some("Only 1 audio output".into()));
                    }
                }
                tray::ID_TRAY_AWAKE => {
                    let next = !st.keep_awake;
                    st.set_keep_awake(next, 0);
                    st.show_hud(
                        HudKind::Toast,
                        Some(if next { "Keep Awake: ON" } else { "Keep Awake: OFF" }.into()),
                    );
                }
                tray::ID_TRAY_DND => {
                    st.cfg.dnd_mode = !st.cfg.dnd_mode;
                    st.cfg.save();
                    st.render();
                }
                tray::ID_TRAY_LANG => {
                    st.cfg.lang = i18n::cycle_lang(&st.cfg.lang);
                    i18n::set_lang(&st.cfg.lang);
                    st.cfg.save();
                    st.render();
                }
                tray::ID_TRAY_LYRICS => {
                    st.cfg.lyrics_enabled = !st.cfg.lyrics_enabled;
                    st.cfg.save();
                    st.sync_lyrics_timer();
                    if st.mode == NotchMode::Collapsed {
                        st.set_mode(NotchMode::Collapsed);
                    } else {
                        st.render();
                    }
                }
                tray::ID_TRAY_LYRICS_LINES => {
                    st.cfg.lyrics_lines = match self_cycle_lines(st.cfg.lyrics_lines) {
                        n => n,
                    };
                    st.cfg.save();
                    if st.mode == NotchMode::Collapsed {
                        st.set_mode(NotchMode::Collapsed);
                    } else {
                        st.render();
                    }
                }
                tray::ID_TRAY_OPACITY => {
                    st.cfg.opacity_pct = match st.cfg.opacity_pct {
                        40 => 60,
                        60 => 75,
                        75 => 90,
                        90 => 100,
                        _ => 40,
                    };
                    st.cfg.save();
                    st.render();
                }
                tray::ID_TRAY_WATER => {
                    st.cfg.water_reminders = !st.cfg.water_reminders;
                    st.cfg.save();
                }
                tray::ID_TRAY_MINIMAL => {
                    st.cfg.minimal_pill = !st.cfg.minimal_pill;
                    st.cfg.save();
                    if st.mode == NotchMode::Collapsed {
                        st.set_mode(NotchMode::Collapsed);
                    }
                }
                tray::ID_TRAY_FULLSCREEN => {
                    st.cfg.hide_fullscreen = !st.cfg.hide_fullscreen;
                    st.cfg.save();
                    if !st.cfg.hide_fullscreen && st.hidden_fs {
                        st.hidden_fs = false;
                        ensure_topmost(hwnd);
                        st.render();
                    }
                }
                tray::ID_TRAY_AUTOSTART => {
                    let cur = config::is_autostart_enabled();
                    config::set_autostart(!cur);
                }
                tray::ID_TRAY_EXIT => {
                    let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        media::WM_APP_MEDIA => {
            let st = app();
            st.media = media::get_state();
            if st.media.has_session && !st.media.title.is_empty() {
                tray::update_tip(hwnd, &format!("Notchi: {}", st.media.title));
            } else {
                tray::update_tip(hwnd, "Notchi");
            }
            let key = lyrics::make_track_key(&st.media.title, &st.media.artist);
            if st.cfg.lyrics_enabled && !st.media.title.is_empty() && st.lyrics.track_key != key {
                st.lyrics.track_key = key;
                st.lyrics.lines.clear();
                st.lyrics.status = LyricsStatus::Loading;
                lyrics::fetch_async(
                    hwnd.0 as usize,
                    st.media.title.clone(),
                    st.media.artist.clone(),
                );
            }
            st.sync_lyrics_timer();
            if st.mode == NotchMode::Collapsed {
                st.set_mode(NotchMode::Collapsed);
            } else {
                st.render();
            }
            LRESULT(0)
        }
        lyrics::WM_APP_LYRICS => {
            let st = app();
            st.lyrics = lyrics::get_data();
            st.sync_lyrics_timer();
            if st.mode == NotchMode::Collapsed {
                st.set_mode(NotchMode::Collapsed);
            } else {
                st.render();
            }
            LRESULT(0)
        }
        audio::WM_APP_VOLUME => {
            app().show_hud(HudKind::Volume, None);
            LRESULT(0)
        }
        ocr::WM_APP_TOAST => {
            if let Some(msg) = ocr::take_toast() {
                app().show_hud(HudKind::Toast, Some(msg));
            }
            LRESULT(0)
        }
        ocr::WM_APP_SHELF_IMAGE => {
            if let Some(img_path) = ocr::take_shelf_image() {
                let st = app();
                st.shelf_files.insert(0, img_path);
                if st.shelf_files.len() > 16 {
                    if let Some(old) = st.shelf_files.pop() {
                        delete_if_shelf_cache(&old);
                    }
                }
                if st.cfg.remember_shelf {
                    st.cfg.saved_shelf = st
                        .shelf_files
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    st.cfg.save();
                }
                if st.mode == NotchMode::Expanded && st.tab == Tab::Shelf {
                    st.render();
                }
            }
            LRESULT(0)
        }
        ai::WM_APP_AI_RESULT => {
            let st = app();
            st.ask_loading = false;
            if let Some(res) = ai::take_result() {
                st.ask_answer = res;
            }
            st.render();
            LRESULT(0)
        }
        calc::WM_APP_RATES => {
            let st = app();
            if st.mode == NotchMode::Expanded && st.tab == Tab::Ask {
                st.render();
            }
            LRESULT(0)
        }
        updater::WM_APP_UPDATE_READY => {
            if let Some(info) = updater::get_pending() {
                let st = app();
                if st.mode != NotchMode::Expanded {
                    st.show_hud(
                        HudKind::UpdateReady,
                        Some(format!("Update v{}", info.version)),
                    );
                }
            }
            settings::refresh();
            LRESULT(0)
        }
        updater::WM_APP_UPDATE_STATUS => {
            settings::refresh();
            LRESULT(0)
        }
        settings::WM_APP_SETTINGS_CHANGED => {
            if let Some(new_cfg) = settings::take_updated_config() {
                let st = app();
                st.cfg = new_cfg;
                st.cfg.ensure_at_least_one_tab();
                st.ensure_valid_tab();
                st.sync_monitor_dpi();
                if st.mode == NotchMode::Expanded {
                    st.set_mode(NotchMode::Expanded);
                }
                if !st.pomo_running {
                    st.set_pomo_phase(st.pomo_phase);
                }
                st.sync_lyrics_timer();
                st.sync_net_timer();
                if st.mode == NotchMode::Collapsed {
                    st.set_mode(NotchMode::Collapsed);
                } else {
                    st.render();
                }
            }
            LRESULT(0)
        }
        settings::WM_APP_WATER_TEST => {
            app().show_hud(HudKind::WaterAlert, None);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            if dpi >= 96 {
                let st = app();
                st.canvas.set_scale((dpi as f32 / 96.0) * (st.cfg.win_scale_pct as f32 / 100.0));
                st.render();
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wparam.0 == PBT_APMPOWERSTATUSCHANGE {
                let st = app();
                let mut sps = SYSTEM_POWER_STATUS::default();
                if GetSystemPowerStatus(&mut sps).is_ok() {
                    let has_bat = sps.BatteryFlag != 128 && sps.BatteryLifePercent <= 100;
                    st.has_battery = has_bat;
                    if has_bat {
                        st.power_pct = sps.BatteryLifePercent;
                        st.power_charging = sps.ACLineStatus == 1;
                        let ac_changed = sps.ACLineStatus != st.last_ac_line;
                        st.last_ac_line = sps.ACLineStatus;
                        if ac_changed {
                            st.low_batt_warned = false;
                            let txt = if st.power_charging {
                                format!("Charging • {}%", st.power_pct)
                            } else {
                                format!("On Battery • {}%", st.power_pct)
                            };
                            st.show_hud(HudKind::PowerAlert, Some(txt));
                        } else if !st.power_charging && st.power_pct <= 20 && !st.low_batt_warned {
                            st.low_batt_warned = true;
                            st.show_hud(
                                HudKind::PowerAlert,
                                Some(format!("Low Battery • {}%", st.power_pct)),
                            );
                        }
                    }
                }
            }
            LRESULT(1)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn self_cycle_lines(cur: u8) -> u8 {
    match cur {
        1 => 2,
        2 => 3,
        3 => 5,
        _ => 1,
    }
}

#[cfg(target_os = "linux")]
fn main() {
    linux_host::run();
}

#[cfg(all(unix, not(target_os = "linux")))]
fn main() {
    let (_cfg, _) = Config::load();
}

#[cfg(windows)]
fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mtx_name: Vec<u16> = "Local\\Notchi.SingleInstance\0".encode_utf16().collect();
        let _mtx = CreateMutexW(None, true, PCWSTR(mtx_name.as_ptr()));
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            return;
        }
        let _ = OleInitialize(None);

        let (cfg, is_first_run) = Config::load();
        i18n::set_lang(&cfg.lang);
        let (cw, ch) = if cfg.minimal_pill {
            (140.0, 26.0)
        } else {
            (208.0, 32.0)
        };
        let pomo_secs = cfg.pomo_focus_min * 60;
        let saved_clips: VecDeque<String> = if cfg.remember_clipboard {
            cfg.saved_clips.iter().cloned().collect()
        } else {
            VecDeque::new()
        };
        let saved_shelf: Vec<PathBuf> = if cfg.remember_shelf {
            cfg.saved_shelf
                .iter()
                .map(PathBuf::from)
                .filter(|p| p.exists())
                .collect()
        } else {
            Vec::new()
        };
        if let Ok(rd) = std::fs::read_dir(shelf_cache_dir()) {
            for ent in rd.flatten() {
                let p = ent.path();
                if !saved_shelf.contains(&p) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }

        let mut sps = SYSTEM_POWER_STATUS::default();
        let (has_battery, power_pct, power_charging, last_ac_line) =
            if GetSystemPowerStatus(&mut sps).is_ok()
                && sps.BatteryFlag != 128
                && sps.BatteryLifePercent <= 100
            {
                (
                    true,
                    sps.BatteryLifePercent,
                    sps.ACLineStatus == 1,
                    sps.ACLineStatus,
                )
            } else {
                (false, 100, true, 1)
            };

        let excl_w: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing\0"
            .encode_utf16()
            .collect();
        let hist_w: Vec<u16> = "CanIncludeInClipboardHistory\0".encode_utf16().collect();
        let cf_exclude_mon = RegisterClipboardFormatW(PCWSTR(excl_w.as_ptr()));
        let cf_can_history = RegisterClipboardFormatW(PCWSTR(hist_w.as_ptr()));

        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls: Vec<u16> = "NotchiWindow\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let taskbar_msg_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr()));

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            cw as i32,
            ch as i32,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        if hwnd.0.is_null() {
            OleUninitialize();
            return;
        }
        MAIN_HWND = hwnd;

        let tray_icon = tray::create_tray_icon();
        tray::add_tray(hwnd, tray_icon);

        let media_tx = media::start(hwnd.0 as usize);
        audio::start(hwnd.0 as usize);
        updater::start_check(hwnd.0 as usize);

        let state = Box::new(AppState {
            hwnd,
            canvas: Canvas::new(468, 282),
            cfg,
            mode: NotchMode::Collapsed,
            tab: Tab::Media,
            hud_kind: HudKind::Volume,
            toast_text: String::new(),
            cur_w: cw,
            cur_h: ch,
            target_w: cw,
            target_h: ch,
            animating: false,
            hover_x: -1,
            hover_y: -1,
            tracking_leave: false,
            peek_timer_on: false,
            lyrics_tick: 0,
            media_tx: Some(media_tx),
            media: MediaState::default(),
            lyrics: LyricsData::default(),
            lyrics_timer_on: false,
            net_sampler: net::NetSampler::default(),
            net_timer_on: false,
            net_up_text: "↑ 0 B/s".to_string(),
            net_down_text: "↓ 0 B/s".to_string(),
            last_lyric_idx: None,
            lyric_anim: 1.0,
            shelf_files: saved_shelf,
            clip_history: saved_clips,
            shelf_file_scroll: 0,
            shelf_clip_scroll: 0,
            drag_pending: None,
            win_drag_start: None,
            win_dragging: false,
            win_resize_start: None,
            win_resizing: false,
            pomo_running: false,
            pomo_phase: PomoPhase::Focus,
            pomo_secs,
            pomo_total_secs: pomo_secs,
            quick_timer_secs: 0,
            quick_timer_label: String::new(),
            focus_right: FocusRightTab::Todo,
            water_mins_since_rem: 0,
            water_snooze_mins: 0,
            water_reset_confirm: false,
            todo_adding: false,
            todo_draft: String::new(),
            todo_cursor: 0,
            notes_editing: false,
            notes_cursor: 0,
            ask_input: String::new(),
            ask_cursor: 0,
            ask_sel_all: false,
            ask_answer: String::new(),
            ask_loading: false,
            ask_mode: AskMode::Ask,
            last_ac_line,
            low_batt_warned: false,
            power_pct,
            power_charging,
            has_battery,
            cf_exclude_mon,
            cf_can_history,
            tray_icon,
            taskbar_created_msg,
            hidden_fs: false,
            mic_active: false,
            cam_active: false,
            caps_on: (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0,
            keep_awake: false,
            awake_rem_mins: 0,
            mic_muted: audio::get_mic_muted(),
            todo_scroll: 0,
            last_foreign_hwnd: HWND(std::ptr::null_mut()),
            onboarding_step: 0,
        });
        APP = Some(state);

        app().sync_monitor_dpi();
        app().render();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetTimer(hwnd, TIMER_TRIM, 3000, None);
        let _ = SetTimer(hwnd, TIMER_MINUTE, 60_000, None);
        let _ = SetTimer(hwnd, TIMER_CAPS, 350, None);
        app().sync_net_timer();
        if is_first_run {
            app().onboarding_step = 1;
            app().set_mode(NotchMode::Expanded);
        }

        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !hook.is_invalid() {
            let _ = UnhookWinEvent(hook);
        }
        OleUninitialize();
    }
}

fn sample_album_art_rgb(art: &[u8]) -> Option<(u8, u8, u8)> {
    let mut r_sum: u64 = 0;
    let mut g_sum: u64 = 0;
    let mut b_sum: u64 = 0;
    let mut count: u64 = 0;
    for px in art.chunks_exact(4).step_by(4) {
        if px[3] > 32 {
            b_sum += px[0] as u64;
            g_sum += px[1] as u64;
            r_sum += px[2] as u64;
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        Some(((r_sum / count) as u8, (g_sum / count) as u8, (b_sum / count) as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lparam_to_logical_handles_downscale_and_upscale() {
        let pack = |x: i16, y: i16| -> LPARAM {
            LPARAM((((y as u16 as usize) << 16) | (x as u16 as usize)) as isize)
        };

        assert_eq!(lparam_to_logical(pack(150, 75), 0.75), (200, 100));
        assert_eq!(lparam_to_logical(pack(200, 100), 1.0), (200, 100));
        assert_eq!(lparam_to_logical(pack(300, 150), 1.5), (200, 100));
        assert_eq!(lparam_to_logical(pack(-15, -30), 0.75), (-20, -40));
    }

    #[test]
    fn clamp_to_monitors_allows_straddling_and_recovers_disconnected() {
        let m1 = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let m2 = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        let m2_offset = RECT { left: 1920, top: 200, right: 3840, bottom: 1280 };

        // Straddles seam between m1 and m2
        assert_eq!(clamp_to_monitors(&[m1, m2], 1850, 8, 220, 32), (1850, 8));
        // Outer right edge clamps to m2
        assert_eq!(clamp_to_monitors(&[m1, m2], 3900, 8, 220, 32), (3620, 8));
        // Staggered m2: y=10 is above m2, so notch cannot slide into dead space above m2
        assert_eq!(clamp_to_monitors(&[m1, m2_offset], 1850, 10, 220, 32), (1700, 10));
        // Disconnected m2: stored position at x=2500 snaps cleanly back to m1
        assert_eq!(clamp_to_monitors(&[m1], 2500, 8, 220, 32), (1700, 8));
    }

    #[test]
    fn album_art_sampler_extracts_average_tint() {
        let mut bgra = Vec::with_capacity(16 * 4);
        for _ in 0..16 {
            bgra.extend_from_slice(&[200, 120, 40, 255]);
        }
        assert_eq!(sample_album_art_rgb(&bgra), Some((40, 120, 200)));
        assert_eq!(sample_album_art_rgb(&[0, 0, 0, 0]), None);
    }

    #[test]
    #[ignore]
    #[cfg(windows)]
    fn export_real_app_screenshots() {
        i18n::set_lang("en");
        let scale = 2.0f32;
        let mut cfg = Config::default();
        cfg.lang = "en".to_string();
        cfg.todos = vec![
            (true, "Ship Notchi v1.0.0 release".to_string()),
            (false, "Record 60fps Windows demo".to_string()),
            (false, "Submit Winget manifest".to_string()),
        ];
        cfg.pinned_clips = vec!["cargo build --release --locked".to_string()];

        // 44x44 BGRA album art gradient
        let mut art = vec![0u8; (ART_SIZE * ART_SIZE * 4) as usize];
        for y in 0..ART_SIZE {
            for x in 0..ART_SIZE {
                let idx = ((y * ART_SIZE + x) * 4) as usize;
                let fx = x as f32 / ART_SIZE as f32;
                let fy = y as f32 / ART_SIZE as f32;
                art[idx] = (180.0 - fy * 90.0) as u8;     // B
                art[idx + 1] = (110.0 + fx * 80.0) as u8; // G
                art[idx + 2] = (30.0 + fx * 60.0) as u8;  // R
                art[idx + 3] = 255;                       // A
            }
        }

        let mut canvas = Canvas::new((468.0 * scale) as i32, (282.0 * scale) as i32);
        canvas.set_scale(scale);

        let mut st = AppState {
            hwnd: HWND(std::ptr::null_mut()),
            canvas,
            cfg,
            mode: NotchMode::Expanded,
            tab: Tab::Media,
            hud_kind: HudKind::Volume,
            toast_text: String::new(),
            cur_w: 468.0,
            cur_h: 282.0,
            target_w: 468.0,
            target_h: 282.0,
            animating: false,
            hover_x: -1,
            hover_y: -1,
            tracking_leave: false,
            peek_timer_on: false,
            lyrics_tick: 0,
            media_tx: None,
            media: MediaState {
                title: "Midnight City".to_string(),
                artist: "M83".to_string(),
                is_playing: true,
                has_session: true,
                position_ms: 72_000,
                duration_ms: 243_000,
                updated_at: Some(std::time::Instant::now()),
                art: Some(art),
            },
            lyrics: LyricsData {
                track_key: "midnight city|m83".to_string(),
                lines: vec![
                    (65_000, "Waiting in a car".to_string()),
                    (70_000, "Waiting for a ride in the dark".to_string()),
                    (76_000, "The night city grows".to_string()),
                ],
                status: LyricsStatus::Ready,
                is_synced: true,
            },
            lyrics_timer_on: false,
            net_sampler: net::NetSampler::default(),
            net_timer_on: false,
            net_up_text: "↑ 0 B/s".to_string(),
            net_down_text: "↓ 0 B/s".to_string(),
            last_lyric_idx: Some(1),
            lyric_anim: 1.0,
            shelf_files: vec![
                PathBuf::from("screenshot_1042.png"),
                PathBuf::from("release-notes.md"),
                PathBuf::from("notchi-v1.0.0.zip"),
            ],
            clip_history: VecDeque::from(vec![
                "Get-FileHash .\\notchi.exe -Algorithm SHA256".to_string(),
                "https://github.com/muhcahyo2/notchi".to_string(),
            ]),
            shelf_file_scroll: 0,
            shelf_clip_scroll: 0,
            drag_pending: None,
            win_drag_start: None,
            win_dragging: false,
            win_resize_start: None,
            win_resizing: false,
            pomo_running: false,
            pomo_phase: PomoPhase::Focus,
            pomo_secs: 25 * 60,
            pomo_total_secs: 25 * 60,
            quick_timer_secs: 0,
            quick_timer_label: String::new(),
            focus_right: FocusRightTab::Todo,
            water_mins_since_rem: 0,
            water_snooze_mins: 0,
            water_reset_confirm: false,
            todo_adding: false,
            todo_draft: String::new(),
            todo_cursor: 0,
            notes_editing: false,
            notes_cursor: 0,
            ask_input: "15% off 240".to_string(),
            ask_cursor: 11,
            ask_sel_all: false,
            ask_answer: "204".to_string(),
            ask_loading: false,
            ask_mode: AskMode::Ask,
            last_ac_line: 1,
            low_batt_warned: false,
            power_pct: 92,
            power_charging: true,
            has_battery: true,
            cf_exclude_mon: 0,
            cf_can_history: 0,
            tray_icon: HICON::default(),
            taskbar_created_msg: 0,
            hidden_fs: false,
            mic_active: false,
            cam_active: false,
            caps_on: false,
            keep_awake: true,
            awake_rem_mins: 30,
            mic_muted: false,
            todo_scroll: 0,
            last_foreign_hwnd: HWND(std::ptr::null_mut()),
            onboarding_step: 0,
        };

        let out_dir = PathBuf::from("web").join("public").join("images");

        // 1. Collapsed pill with synced lyrics (280x76 @ 2x)
        st.mode = NotchMode::Collapsed;
        st.render_to_canvas(280, 76);
        let (w, h, b) = st.canvas.snapshot_bgra();
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-pill.png"), w, h, &b));

        // 2. Expanded Media & Synced Lyrics (468x282 @ 2x)
        st.mode = NotchMode::Expanded;
        st.tab = Tab::Media;
        st.render_to_canvas(468, 282);
        let (w, h, b) = st.canvas.snapshot_bgra();
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-media.png"), w, h, &b));

        // 3. Expanded Shelf & Clipboard (468x282 @ 2x)
        st.tab = Tab::Shelf;
        st.render_to_canvas(468, 282);
        let (w, h, b) = st.canvas.snapshot_bgra();
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-shelf.png"), w, h, &b));

        // 4. Expanded Ask (468x282 @ 2x)
        st.tab = Tab::Ask;
        st.render_to_canvas(468, 282);
        let (w, h, b) = st.canvas.snapshot_bgra();
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-ask.png"), w, h, &b));

        // 5. Expanded Focus (468x282 @ 2x)
        st.tab = Tab::Focus;
        st.render_to_canvas(468, 282);
        let (w, h, b) = st.canvas.snapshot_bgra();
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-focus.png"), w, h, &b));

        // 6. Native Settings (560x456 @ 2x)
        let (sw, sh, sb) = settings::render_snapshot_bgra(scale);
        assert!(canvas::save_bgra_png(&out_dir.join("notchi-settings.png"), sw, sh, &sb));
    }
}
