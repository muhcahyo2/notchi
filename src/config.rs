use std::path::PathBuf;
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};
#[cfg(windows)]
use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn today_ymd_tuple() -> (i32, u32, u32) {
    #[cfg(windows)]
    unsafe {
        let st = GetLocalTime();
        (st.wYear as i32, st.wMonth as u32, st.wDay as u32)
    }
    #[cfg(unix)]
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32)
    }
}

pub fn today_ymd() -> String {
    let (y, m, d) = today_ymd_tuple();
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn current_hm() -> (u16, u16) {
    #[cfg(windows)]
    unsafe {
        let st = GetLocalTime();
        (st.wHour, st.wMinute)
    }
    #[cfg(unix)]
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (tm.tm_hour as u16, tm.tm_min as u16)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub minimal_pill: bool,
    pub hide_fullscreen: bool,
    pub chimes_enabled: bool,
    pub remember_clipboard: bool,
    pub remember_shelf: bool,
    pub hover_peek: bool,
    pub dnd_mode: bool,
    pub lang: String,
    pub theme: String,
    pub monitor_idx: u8,
    pub gemini_api_key: String,
    pub ai_provider: String,
    pub ai_model: String,
    pub ai_base_url: String,
    pub show_media: bool,
    pub show_focus: bool,
    pub show_water: bool,
    pub show_shelf: bool,
    pub show_ask: bool,
    pub show_quick_dock: bool,
    pub show_net_speed: bool,
    pub net_unit_bits: bool,
    pub todos: Vec<(bool, String)>,
    pub pinned_clips: Vec<String>,
    pub saved_clips: Vec<String>,
    pub saved_shelf: Vec<String>,
    pub notes: String,

    pub lyrics_enabled: bool,
    pub lyrics_offset_ms: i32,
    pub lyrics_lines: u8,
    pub opacity_pct: u8,
    pub font_size_px: u8,
    pub win_scale_pct: u8,
    pub pos_offset_x: i32,
    pub pos_offset_y: i32,

    pub pomo_focus_min: u32,
    pub pomo_short_min: u32,
    pub pomo_long_min: u32,
    pub focus_today_min: u32,
    pub focus_today_sessions: u32,
    pub focus_date: String,

    pub water_goal_ml: u32,
    pub water_bottle_ml: u32,
    pub water_ml_today: u32,
    pub water_bottle_rem_ml: u32,
    pub water_refills_today: u32,
    pub water_reminders: bool,
    pub water_interval_min: u32,
    pub water_start_hour: u8,
    pub water_end_hour: u8,
    pub water_date: String,
}

impl Default for Config {
    fn default() -> Self {
        let today = today_ymd();
        Self {
            minimal_pill: false,
            hide_fullscreen: true,
            chimes_enabled: true,
            remember_clipboard: false,
            remember_shelf: false,
            hover_peek: false,
            dnd_mode: false,
            lang: "en".to_string(),
            theme: "obsidian".to_string(),
            monitor_idx: 0,
            gemini_api_key: String::new(),
            ai_provider: "gemini".to_string(),
            ai_model: String::new(),
            ai_base_url: String::new(),
            show_media: true,
            show_focus: true,
            show_water: true,
            show_shelf: true,
            show_ask: true,
            show_quick_dock: true,
            show_net_speed: false,
            net_unit_bits: false,
            todos: Vec::new(),
            pinned_clips: Vec::new(),
            saved_clips: Vec::new(),
            saved_shelf: Vec::new(),
            notes: String::new(),

            lyrics_enabled: true,
            lyrics_offset_ms: 0,
            lyrics_lines: 3,
            opacity_pct: 95,
            font_size_px: 13,
            win_scale_pct: 100,
            pos_offset_x: 0,
            pos_offset_y: 0,

            pomo_focus_min: 25,
            pomo_short_min: 5,
            pomo_long_min: 15,
            focus_today_min: 0,
            focus_today_sessions: 0,
            focus_date: today.clone(),

            water_goal_ml: 2000,
            water_bottle_ml: 500,
            water_ml_today: 0,
            water_bottle_rem_ml: 500,
            water_refills_today: 0,
            water_reminders: true,
            water_interval_min: 0,
            water_start_hour: 8,
            water_end_hour: 22,
            water_date: today,
        }
    }
}

pub fn config_path() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Notchi").join("config.ini")
    }
    #[cfg(target_os = "macos")]
    {
        let base = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Library")
            .join("Application Support")
            .join("Notchi")
            .join("config.ini")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".config")
            });
        base.join("notchi").join("config.ini")
    }
}

fn esc_line(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\r', "")
        .replace('\n', "\\n")
}

fn unesc_line(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(o) => out.push(o),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Config {
    pub fn load() -> (Self, bool) {
        let path = config_path();
        let is_first_run = !path.exists();
        let mut cfg = match std::fs::read_to_string(&path) {
            Ok(s) => Self::from_ini(&s),
            Err(_) => Self::default(),
        };
        cfg.ensure_today();
        (cfg, is_first_run)
    }

    pub fn effective_water_interval_min(&self) -> u32 {
        if self.water_interval_min > 0 {
            return self.water_interval_min;
        }
        let s = self.water_start_hour as u32;
        let e = self.water_end_hour as u32;
        let span_hours = if s == e {
            24
        } else if s < e {
            e - s
        } else {
            24 - s + e
        };
        let drinks = (self.water_goal_ml / 250).max(1);
        ((span_hours * 60) / drinks).clamp(20, 120)
    }

    pub fn is_in_water_active_hours(&self, hour: u16) -> bool {
        let s = self.water_start_hour as u16;
        let e = self.water_end_hour as u16;
        if s == e {
            true
        } else if s < e {
            hour >= s && hour < e
        } else {
            hour >= s || hour < e
        }
    }

    pub fn ensure_today(&mut self) {
        let today = today_ymd();
        if self.focus_date != today {
            self.focus_date = today.clone();
            self.focus_today_min = 0;
            self.focus_today_sessions = 0;
        }
        if self.water_date != today {
            self.water_date = today;
            self.water_ml_today = 0;
            self.water_bottle_rem_ml = self.water_bottle_ml;
            self.water_refills_today = 0;
        }
    }

    pub fn enabled_tab_count(&self) -> usize {
        [
            self.show_media,
            self.show_focus,
            self.show_water,
            self.show_shelf,
            self.show_ask,
        ]
        .into_iter()
        .filter(|&v| v)
        .count()
    }

    pub fn ensure_at_least_one_tab(&mut self) {
        if self.enabled_tab_count() == 0 {
            self.show_media = true;
        }
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("ini.tmp");
        if std::fs::write(&tmp, self.to_ini()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn to_ini(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "minimal_pill={}\nhide_fullscreen={}\nchimes_enabled={}\nremember_clipboard={}\nremember_shelf={}\nhover_peek={}\ndnd_mode={}\nlang={}\nmonitor_idx={}\ngemini_api_key={}\nnotes={}\n",
            if self.minimal_pill { "1" } else { "0" },
            if self.hide_fullscreen { "1" } else { "0" },
            if self.chimes_enabled { "1" } else { "0" },
            if self.remember_clipboard { "1" } else { "0" },
            if self.remember_shelf { "1" } else { "0" },
            if self.hover_peek { "1" } else { "0" },
            if self.dnd_mode { "1" } else { "0" },
            self.lang,
            self.monitor_idx,
            self.gemini_api_key,
            esc_line(&self.notes)
        ));
        out.push_str(&format!(
            "lyrics_enabled={}\nlyrics_offset_ms={}\nlyrics_lines={}\nopacity_pct={}\nfont_size_px={}\nwin_scale_pct={}\npos_offset_x={}\npos_offset_y={}\ntheme={}\nai_provider={}\nai_model={}\nai_base_url={}\n",
            if self.lyrics_enabled { "1" } else { "0" },
            self.lyrics_offset_ms,
            self.lyrics_lines,
            self.opacity_pct,
            self.font_size_px,
            self.win_scale_pct,
            self.pos_offset_x,
            self.pos_offset_y,
            self.theme,
            self.ai_provider,
            self.ai_model,
            self.ai_base_url
        ));
        out.push_str(&format!(
            "show_media={}\nshow_focus={}\nshow_water={}\nshow_shelf={}\nshow_ask={}\nshow_quick_dock={}\nshow_net_speed={}\nnet_unit_bits={}\n",
            if self.show_media { "1" } else { "0" },
            if self.show_focus { "1" } else { "0" },
            if self.show_water { "1" } else { "0" },
            if self.show_shelf { "1" } else { "0" },
            if self.show_ask { "1" } else { "0" },
            if self.show_quick_dock { "1" } else { "0" },
            if self.show_net_speed { "1" } else { "0" },
            if self.net_unit_bits { "1" } else { "0" }
        ));
        out.push_str(&format!(
            "pomo_focus_min={}\npomo_short_min={}\npomo_long_min={}\nfocus_today_min={}\nfocus_today_sessions={}\nfocus_date={}\n",
            self.pomo_focus_min,
            self.pomo_short_min,
            self.pomo_long_min,
            self.focus_today_min,
            self.focus_today_sessions,
            self.focus_date
        ));
        out.push_str(&format!(
            "water_goal_ml={}\nwater_bottle_ml={}\nwater_ml_today={}\nwater_bottle_rem_ml={}\nwater_refills_today={}\nwater_reminders={}\nwater_interval_min={}\nwater_start_hour={}\nwater_end_hour={}\nwater_date={}\n",
            self.water_goal_ml,
            self.water_bottle_ml,
            self.water_ml_today,
            self.water_bottle_rem_ml,
            self.water_refills_today,
            if self.water_reminders { "1" } else { "0" },
            self.water_interval_min,
            self.water_start_hour,
            self.water_end_hour,
            self.water_date
        ));
        for (done, text) in &self.todos {
            let clean = text.replace(['\r', '\n'], " ");
            out.push_str(&format!("todo={}|{}\n", if *done { "1" } else { "0" }, clean));
        }
        for clip in self.pinned_clips.iter().take(8) {
            out.push_str(&format!("pinned_clip={}\n", esc_line(clip)));
        }
        if self.remember_clipboard {
            for clip in self.saved_clips.iter().take(15) {
                out.push_str(&format!("clip={}\n", esc_line(clip)));
            }
        }
        if self.remember_shelf {
            for sp in self.saved_shelf.iter().take(16) {
                out.push_str(&format!("shelf={}\n", esc_line(sp)));
            }
        }
        out
    }

    pub fn from_ini(s: &str) -> Self {
        let mut cfg = Self::default();
        for line in s.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "minimal_pill" => cfg.minimal_pill = v == "1" || v == "true",
                    "hide_fullscreen" => cfg.hide_fullscreen = v == "1" || v == "true",
                    "chimes_enabled" => cfg.chimes_enabled = v == "1" || v == "true",
                    "remember_clipboard" => cfg.remember_clipboard = v == "1" || v == "true",
                    "remember_shelf" => cfg.remember_shelf = v == "1" || v == "true",
                    "hover_peek" => cfg.hover_peek = v == "1" || v == "true",
                    "dnd_mode" => cfg.dnd_mode = v == "1" || v == "true",
                    "lang" => {
                        let code = v.to_ascii_lowercase();
                        if !code.is_empty() {
                            cfg.lang = code;
                        }
                    }
                    "monitor_idx" => cfg.monitor_idx = v.parse().unwrap_or(0),
                    "gemini_api_key" => cfg.gemini_api_key = v.to_string(),
                    "notes" => cfg.notes = unesc_line(v),
                    "lyrics_enabled" => cfg.lyrics_enabled = v == "1" || v == "true",
                    "lyrics_offset_ms" => cfg.lyrics_offset_ms = v.parse().unwrap_or(0),
                    "lyrics_lines" => {
                        let n: u8 = v.parse().unwrap_or(3);
                        cfg.lyrics_lines = if matches!(n, 1 | 2 | 3 | 5) { n } else { 3 };
                    }
                    "opacity_pct" => cfg.opacity_pct = v.parse().unwrap_or(95).clamp(40, 100),
                    "font_size_px" => cfg.font_size_px = v.parse().unwrap_or(13).clamp(10, 20),
                    "win_scale_pct" => cfg.win_scale_pct = v.parse().unwrap_or(100).clamp(75, 150),
                    "pos_offset_x" => cfg.pos_offset_x = v.parse().unwrap_or(0),
                    "pos_offset_y" => cfg.pos_offset_y = v.parse().unwrap_or(0),
                    "theme" => {
                        let t = v.to_ascii_lowercase();
                        if matches!(t.as_str(), "obsidian" | "adaptive" | "midnight" | "graphite") {
                            cfg.theme = t;
                        }
                    }
                    "ai_provider" => {
                        let p = v.to_ascii_lowercase();
                        if matches!(p.as_str(), "gemini" | "openai" | "groq" | "openrouter" | "ollama") {
                            cfg.ai_provider = p;
                        }
                    }
                    "ai_model" => cfg.ai_model = v.to_string(),
                    "ai_base_url" => cfg.ai_base_url = v.to_string(),
                    "show_media" => cfg.show_media = v == "1" || v == "true",
                    "show_focus" => cfg.show_focus = v == "1" || v == "true",
                    "show_water" => cfg.show_water = v == "1" || v == "true",
                    "show_shelf" => cfg.show_shelf = v == "1" || v == "true",
                    "show_ask" => cfg.show_ask = v == "1" || v == "true",
                    "show_quick_dock" => cfg.show_quick_dock = v == "1" || v == "true",
                    "show_net_speed" => cfg.show_net_speed = v == "1" || v == "true",
                    "net_unit_bits" => cfg.net_unit_bits = v == "1" || v == "true",
                    "pomo_focus_min" => cfg.pomo_focus_min = v.parse().unwrap_or(25).clamp(1, 90),
                    "pomo_short_min" => cfg.pomo_short_min = v.parse().unwrap_or(5).clamp(1, 30),
                    "pomo_long_min" => cfg.pomo_long_min = v.parse().unwrap_or(15).clamp(1, 60),
                    "focus_today_min" => cfg.focus_today_min = v.parse().unwrap_or(0),
                    "focus_today_sessions" => cfg.focus_today_sessions = v.parse().unwrap_or(0),
                    "focus_date" => cfg.focus_date = v.to_string(),
                    "water_goal_ml" => cfg.water_goal_ml = v.parse().unwrap_or(2000).clamp(500, 5000),
                    "water_bottle_ml" => cfg.water_bottle_ml = v.parse().unwrap_or(500).clamp(100, 2000),
                    "water_ml_today" => cfg.water_ml_today = v.parse().unwrap_or(0),
                    "water_bottle_rem_ml" => cfg.water_bottle_rem_ml = v.parse().unwrap_or(500),
                    "water_refills_today" => cfg.water_refills_today = v.parse().unwrap_or(0),
                    "water_reminders" => cfg.water_reminders = v == "1" || v == "true",
                    "water_interval_min" => cfg.water_interval_min = v.parse().unwrap_or(0),
                    "water_start_hour" => cfg.water_start_hour = v.parse().unwrap_or(8).min(23),
                    "water_end_hour" => cfg.water_end_hour = v.parse().unwrap_or(22).min(23),
                    "water_date" => cfg.water_date = v.to_string(),
                    "todo" => {
                        if let Some((d, txt)) = v.split_once('|') {
                            let done = d.trim() == "1";
                            let title = txt.trim().to_string();
                            if !title.is_empty() {
                                cfg.todos.push((done, title));
                            }
                        }
                    }
                    "pinned_clip" => {
                        let u = unesc_line(v);
                        if !u.is_empty() && cfg.pinned_clips.len() < 8 {
                            cfg.pinned_clips.push(u);
                        }
                    }
                    "clip" => {
                        let u = unesc_line(v);
                        if !u.is_empty() && cfg.saved_clips.len() < 15 {
                            cfg.saved_clips.push(u);
                        }
                    }
                    "shelf" => {
                        let u = unesc_line(v);
                        if !u.is_empty() && cfg.saved_shelf.len() < 16 {
                            cfg.saved_shelf.push(u);
                        }
                    }
                    _ => {}
                }
            }
        }
        cfg.ensure_at_least_one_tab();
        cfg
    }
}

#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "Notchi";

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(unix)]
fn unix_autostart_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("LaunchAgents")
            .join("com.notchi.app.plist")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".config")
            })
            .join("autostart")
            .join("notchi.desktop")
    }
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    unsafe {
        let mut hkey = HKEY::default();
        let sub = to_wide(RUN_SUBKEY);
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let val = to_wide(VALUE_NAME);
        let ok = RegQueryValueExW(hkey, PCWSTR(val.as_ptr()), None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
    #[cfg(unix)]
    {
        unix_autostart_path().exists()
    }
}

pub fn set_autostart(enable: bool) -> bool {
    #[cfg(windows)]
    unsafe {
        let mut hkey = HKEY::default();
        let sub = to_wide(RUN_SUBKEY);
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let val = to_wide(VALUE_NAME);
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.display());
                let wcmd = to_wide(&cmd);
                let bytes = std::slice::from_raw_parts(wcmd.as_ptr() as *const u8, wcmd.len() * 2);
                RegSetValueExW(hkey, PCWSTR(val.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            RegDeleteValueW(hkey, PCWSTR(val.as_ptr())).is_ok()
        };
        let _ = RegCloseKey(hkey);
        ok
    }
    #[cfg(unix)]
    {
        let path = unix_autostart_path();
        if enable {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let exe = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| "notchi".to_string());
            #[cfg(target_os = "macos")]
            let content = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>Label</key><string>com.notchi.app</string><key>ProgramArguments</key><array><string>{exe}</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
            );
            #[cfg(not(target_os = "macos"))]
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=Notchi\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(path, content).is_ok()
        } else {
            let _ = std::fs::remove_file(path);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_roundtrip() {
        let mut cfg = Config {
            theme: "adaptive".to_string(),
            ai_provider: "ollama".to_string(),
            ai_model: "llama3.2".to_string(),
            ai_base_url: "http://127.0.0.1:11434/v1/chat/completions".to_string(),
            show_media: true,
            show_focus: false,
            show_water: false,
            show_shelf: true,
            show_ask: true,
            show_quick_dock: false,
            show_net_speed: true,
            net_unit_bits: true,
            minimal_pill: true,
            hide_fullscreen: false,
            chimes_enabled: false,
            remember_clipboard: true,
            remember_shelf: true,
            hover_peek: true,
            dnd_mode: true,
            lang: "id".to_string(),
            monitor_idx: 1,
            gemini_api_key: "AIzaSyTestKey123".to_string(),
            todos: vec![
                (false, "Buy coffee".to_string()),
                (true, "Ship notchi".to_string()),
            ],
            pinned_clips: vec!["pinned\nsecret".to_string()],
            saved_clips: vec!["line1\nline2".to_string()],
            saved_shelf: vec![r"C:\Temp\demo.txt".to_string()],
            notes: "Note line 1\nNote line 2".to_string(),
            lyrics_enabled: false,
            lyrics_offset_ms: 600,
            lyrics_lines: 5,
            opacity_pct: 75,
            font_size_px: 15,
            win_scale_pct: 120,
            pos_offset_x: 120,
            pos_offset_y: 40,
            pomo_focus_min: 30,
            pomo_short_min: 5,
            pomo_long_min: 20,
            focus_today_min: 50,
            focus_today_sessions: 2,
            focus_date: "2026-11-27".to_string(),
            water_goal_ml: 2500,
            water_bottle_ml: 750,
            water_ml_today: 1000,
            water_bottle_rem_ml: 250,
            water_refills_today: 1,
            water_reminders: true,
            water_interval_min: 45,
            water_start_hour: 9,
            water_end_hour: 21,
            water_date: "2026-11-27".to_string(),
        };
        let ini = cfg.to_ini();
        let parsed = Config::from_ini(&ini);
        assert_eq!(cfg, parsed);

        cfg.todos.clear();
        let parsed2 = Config::from_ini(&cfg.to_ini());
        assert_eq!(cfg, parsed2);
    }

    #[test]
    fn water_schedule_helpers() {
        let mut cfg = Config::default();
        assert_eq!(cfg.effective_water_interval_min(), 105);
        assert!(cfg.is_in_water_active_hours(8));
        assert!(cfg.is_in_water_active_hours(21));
        assert!(!cfg.is_in_water_active_hours(22));
        cfg.water_interval_min = 45;
        assert_eq!(cfg.effective_water_interval_min(), 45);
        cfg.water_start_hour = 22;
        cfg.water_end_hour = 6;
        assert!(cfg.is_in_water_active_hours(23));
        assert!(cfg.is_in_water_active_hours(2));
        assert!(!cfg.is_in_water_active_hours(12));
    }
}
