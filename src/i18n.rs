use crate::config;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

include!(concat!(env!("OUT_DIR"), "/langs_builtin.rs"));

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum K {
    TabMedia,
    TabFocus,
    TabWater,
    TabShelf,
    TabAsk,

    TimeToDrink,
    TimeToRefill,
    Drank,
    Refilled,
    Snooze,
    Start,
    Pause,
    Close,
    SureBtn,

    NoActiveMedia,
    PlayAudioHint,
    LyricsOffHint,
    SyncedLyricsHint,
    LyricsNotAvail,

    TypeTaskHint,
    TypeNotesHint,
    GoalReached,
    StayHydrated,
    DrinkBtn,
    RefillBtn,
    ShelfFilesHeader,
    AskPlaceholder,
    AskReadyHint,
    AskPressEnter,

    SetGeneral,
    SetBehavior,
    SetLyrics,
    SetWater,
    SetGuide,

    SetAutostart,
    SetAutostartSub,
    SetMinimalSub,
    SetFullscreen,
    SetFullscreenSub,
    SetOpacity,
    SetOpacitySub,
    SetDisplay,
    SetDisplaySub,
    SetLanguage,
    SetLanguageSub,
    Primary,

    SetDnd,
    SetDndSub,
    SetHoverPeek,
    SetHoverPeekSub,
    SetChimes,
    SetChimesSub,
    SetRememberClip,
    SetRememberClipSub,
    SetRememberShelf,
    SetRememberShelfSub,

    SetLyricsSub,
    SetCollapsedLines,
    SetCollapsedLinesSub,
    SetTimingOffset,
    SetTimingOffsetSub,

    SetWaterRem,
    SetWaterRemSub,
    SetDailyGoal,
    SetDailyGoalSub,
    SetBottleSize,
    SetBottleSizeSub,
    SetWaterIntv,
    SetWaterIntvSub,

    TraySettings,
    TrayAsk,
    TrayShot,
    TrayPicker,
    TrayMic,
    TrayAudioOut,
    TrayAwake,
    TrayPin,
    TrayDnd,
    TrayWater,
    TrayExit,

    SetResetPos,
    SetResetPosSub,
    SetCheckUpdate,
}

const KEYS: &[(K, &str)] = &[
    (K::TabMedia, "tab.media"),
    (K::TabFocus, "tab.focus"),
    (K::TabWater, "tab.water"),
    (K::TabShelf, "tab.shelf"),
    (K::TabAsk, "tab.ask"),
    (K::TimeToDrink, "hud.drink"),
    (K::TimeToRefill, "hud.refill"),
    (K::Drank, "btn.drank"),
    (K::Refilled, "btn.refilled"),
    (K::Snooze, "btn.snooze"),
    (K::Start, "btn.start"),
    (K::Pause, "btn.pause"),
    (K::Close, "btn.close"),
    (K::SureBtn, "btn.sure"),
    (K::NoActiveMedia, "media.none"),
    (K::PlayAudioHint, "media.hint"),
    (K::LyricsOffHint, "lyrics.off"),
    (K::SyncedLyricsHint, "lyrics.hint"),
    (K::LyricsNotAvail, "lyrics.none"),
    (K::TypeTaskHint, "todo.hint"),
    (K::TypeNotesHint, "notes.hint"),
    (K::GoalReached, "water.reached"),
    (K::StayHydrated, "water.stay"),
    (K::DrinkBtn, "water.drink_btn"),
    (K::RefillBtn, "water.refill_btn"),
    (K::ShelfFilesHeader, "shelf.files"),
    (K::AskPlaceholder, "ask.placeholder"),
    (K::AskReadyHint, "ask.ready"),
    (K::AskPressEnter, "ask.enter"),
    (K::SetGeneral, "set.cat.general"),
    (K::SetBehavior, "set.cat.behavior"),
    (K::SetLyrics, "set.cat.lyrics"),
    (K::SetWater, "set.cat.water"),
    (K::SetGuide, "set.cat.guide"),
    (K::SetAutostart, "set.autostart"),
    (K::SetAutostartSub, "set.autostart_sub"),
    (K::SetMinimalSub, "set.minimal_sub"),
    (K::SetFullscreen, "set.fullscreen"),
    (K::SetFullscreenSub, "set.fullscreen_sub"),
    (K::SetOpacity, "set.opacity"),
    (K::SetOpacitySub, "set.opacity_sub"),
    (K::SetDisplay, "set.display"),
    (K::SetDisplaySub, "set.display_sub"),
    (K::SetLanguage, "set.language"),
    (K::SetLanguageSub, "set.language_sub"),
    (K::Primary, "set.primary"),
    (K::SetDnd, "set.dnd"),
    (K::SetDndSub, "set.dnd_sub"),
    (K::SetHoverPeek, "set.hover_peek"),
    (K::SetHoverPeekSub, "set.hover_peek_sub"),
    (K::SetChimes, "set.chimes"),
    (K::SetChimesSub, "set.chimes_sub"),
    (K::SetRememberClip, "set.rem_clip"),
    (K::SetRememberClipSub, "set.rem_clip_sub"),
    (K::SetRememberShelf, "set.rem_shelf"),
    (K::SetRememberShelfSub, "set.rem_shelf_sub"),
    (K::SetLyricsSub, "set.lyrics_sub"),
    (K::SetCollapsedLines, "set.lines"),
    (K::SetCollapsedLinesSub, "set.lines_sub"),
    (K::SetTimingOffset, "set.offset"),
    (K::SetTimingOffsetSub, "set.offset_sub"),
    (K::SetWaterRem, "set.water_rem"),
    (K::SetWaterRemSub, "set.water_rem_sub"),
    (K::SetDailyGoal, "set.goal"),
    (K::SetDailyGoalSub, "set.goal_sub"),
    (K::SetBottleSize, "set.bottle"),
    (K::SetBottleSizeSub, "set.bottle_sub"),
    (K::SetWaterIntv, "set.interval"),
    (K::SetWaterIntvSub, "set.interval_sub"),
    (K::TraySettings, "tray.settings"),
    (K::TrayAsk, "tray.ask"),
    (K::TrayShot, "tray.shot"),
    (K::TrayPicker, "tray.picker"),
    (K::TrayMic, "tray.mic"),
    (K::TrayAudioOut, "tray.audio_out"),
    (K::TrayAwake, "tray.awake"),
    (K::TrayPin, "tray.pin"),
    (K::TrayDnd, "tray.dnd"),
    (K::TrayWater, "tray.water"),
    (K::TrayExit, "tray.exit"),
    (K::SetResetPos, "set.reset_pos"),
    (K::SetResetPosSub, "set.reset_pos_sub"),
    (K::SetCheckUpdate, "set.check_update"),
];

struct LangState {
    name: String,
    strings: Vec<String>,
}

static STATE: RwLock<Option<LangState>> = RwLock::new(None);

fn exe_langs_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("langs")))
}

fn appdata_langs_dir() -> PathBuf {
    config::config_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("langs")
}

/// Returns directories checked for external `<code>.ini` language files,
/// ordered from base (portable beside `notchi.exe`) to override (AppData).
fn langs_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = exe_langs_dir() {
        dirs.push(d);
    }
    let app = appdata_langs_dir();
    if !dirs.contains(&app) {
        dirs.push(app);
    }
    dirs
}

pub fn parse_lang_ini(content: &str) -> (Option<String>, HashMap<&'static str, String>) {
    let mut name = None;
    let mut map = HashMap::new();
    for line in content.trim_start_matches('\u{FEFF}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if k == "_name" && !v.is_empty() {
                name = Some(v.to_string());
                continue;
            }
            if let Some(&(_, static_key)) = KEYS.iter().find(|d| d.1 == k) {
                if !v.is_empty() {
                    map.insert(static_key, v.to_string());
                }
            }
        }
    }
    (name, map)
}

fn builtin_raw(code: &str) -> Option<&'static str> {
    BUILTIN_LANGS
        .iter()
        .find(|&&(c, _)| c == code)
        .map(|&(_, raw)| raw)
}

fn apply_ini(content: &str, name_slot: &mut Option<String>, strings: &mut [String]) {
    let (n, map) = parse_lang_ini(content);
    if let Some(nm) = n {
        *name_slot = Some(nm);
    }
    for (idx, &(_, key_name)) in KEYS.iter().enumerate() {
        if let Some(val) = map.get(key_name) {
            strings[idx] = val.clone();
        }
    }
}

fn build_lang_state(code: &str) -> LangState {
    let code_low = {
        let c = code.trim().to_ascii_lowercase();
        if c.is_empty() { "en".into() } else { c }
    };

    let mut strings: Vec<String> = KEYS.iter().map(|&(_, k)| k.to_string()).collect();
    let mut display_name = None;

    // 1. Always populate English baseline first so any missing key falls back cleanly.
    if let Some(en_raw) = builtin_raw("en") {
        let mut en_name = None;
        apply_ini(en_raw, &mut en_name, &mut strings);
        if code_low == "en" {
            display_name = en_name;
        }
    }

    // 2. Apply compiled-in language (from nusa-lite/langs/*.ini) if not "en".
    if code_low != "en" {
        if let Some(raw) = builtin_raw(&code_low) {
            apply_ini(raw, &mut display_name, &mut strings);
        }
    }

    // 3. Apply external langs/*.ini files (<exe_dir>\langs\ first, then AppData).
    for dir in langs_search_dirs() {
        let path = dir.join(format!("{}.ini", code_low));
        if let Ok(content) = std::fs::read_to_string(&path) {
            apply_ini(&content, &mut display_name, &mut strings);
        }
    }

    let name = display_name.unwrap_or_else(|| code_low.to_ascii_uppercase());
    LangState { name, strings }
}

pub fn set_lang(code: &str) {
    let next = build_lang_state(code);
    if let Ok(mut g) = STATE.write() {
        *g = Some(next);
    }
}

pub fn tr(key: K) -> Cow<'static, str> {
    let idx = key as usize;
    if let Ok(g) = STATE.read() {
        if let Some(st) = g.as_ref() {
            if let Some(s) = st.strings.get(idx) {
                return Cow::Owned(s.clone());
            }
        }
    }
    // Lazy bootstrap before first set_lang call (if any).
    let init = build_lang_state("en");
    let out = init
        .strings
        .get(idx)
        .cloned()
        .unwrap_or_else(|| KEYS[idx].1.to_string());
    if let Ok(mut g) = STATE.write() {
        if g.is_none() {
            *g = Some(init);
        }
    }
    Cow::Owned(out)
}

pub fn current_name() -> String {
    if let Ok(g) = STATE.read() {
        if let Some(st) = g.as_ref() {
            return st.name.clone();
        }
    }
    "English".into()
}

pub fn available_langs() -> Vec<String> {
    let mut list: Vec<String> = BUILTIN_LANGS.iter().map(|&(c, _)| c.to_string()).collect();
    let mut extra = Vec::new();
    for dir in langs_search_dirs() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("ini") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        let c = stem.to_ascii_lowercase();
                        if !c.is_empty()
                            && !c.starts_with('_')
                            && c != "template"
                            && !list.contains(&c)
                            && !extra.contains(&c)
                        {
                            extra.push(c);
                        }
                    }
                }
            }
        }
    }
    extra.sort();
    list.extend(extra);
    list
}

pub fn cycle_lang(cur: &str) -> String {
    let all = available_langs();
    let cur_low = cur.trim().to_ascii_lowercase();
    if let Some(pos) = all.iter().position(|c| c == &cur_low) {
        all[(pos + 1) % all.len()].clone()
    } else {
        all.first().cloned().unwrap_or_else(|| "en".into())
    }
}

/// Ensures a `langs/` folder exists (preferring `<exe_dir>\langs\`, falling back to
/// `%LOCALAPPDATA%\Notchi\langs\` if read-only), writes `template.ini` from `en.ini`,
/// and returns that folder path so Settings can open it directly in Explorer.
pub fn export_template() -> PathBuf {
    let content = builtin_raw("en")
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            let mut s = String::from("_name=Custom Language\n");
            for &(_, k) in KEYS {
                s.push_str(&format!("{}={}\n", k, k));
            }
            s
        });

    for dir in langs_search_dirs() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let path = dir.join("template.ini");
            if std::fs::write(&path, &content).is_ok() {
                return dir;
            }
        }
    }
    appdata_langs_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_enum_matches_keys_table_and_all_builtin_langs_complete() {
        for (idx, &(k, ini_k)) in KEYS.iter().enumerate() {
            assert_eq!(k as usize, idx);
            assert!(!ini_k.is_empty());
        }
        assert!(BUILTIN_LANGS.len() >= 3);
        for &(code, raw) in BUILTIN_LANGS {
            let (name, map) = parse_lang_ini(raw);
            assert!(name.is_some(), "missing _name in {}.ini", code);
            for &(_, ini_k) in KEYS {
                assert!(map.contains_key(ini_k), "missing key '{}' in {}.ini", ini_k, code);
            }
        }
        set_lang("id");
        assert_eq!(tr(K::TabWater), "Air");
        assert_eq!(current_name(), "Indonesia");
        set_lang("es");
        assert_eq!(tr(K::TabWater), "Agua");
        assert_eq!(current_name(), "Español");
        set_lang("en");
        assert_eq!(tr(K::TabWater), "Water");
        assert_eq!(current_name(), "English");
    }

    #[test]
    fn parses_custom_lang_ini() {
        let ini = "\u{FEFF}# comment\n_name=Basa Jawa\ntab.water=Banyu\ntab.focus=Fokus\n";
        let (name, map) = parse_lang_ini(ini);
        assert_eq!(name.as_deref(), Some("Basa Jawa"));
        assert_eq!(map.get("tab.water").map(|s| s.as_str()), Some("Banyu"));

        let mut strings: Vec<String> = KEYS.iter().map(|&(_, k)| k.to_string()).collect();
        let mut nm = None;
        apply_ini(builtin_raw("en").unwrap(), &mut nm, &mut strings);
        apply_ini(ini, &mut nm, &mut strings);
        assert_eq!(nm.as_deref(), Some("Basa Jawa"));
        assert_eq!(strings[K::TabWater as usize], "Banyu");
        assert_eq!(strings[K::TabMedia as usize], "Media");
        assert_eq!(strings[K::DrinkBtn as usize], "+ Drink");
    }
}
