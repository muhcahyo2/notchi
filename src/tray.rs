pub const WM_TRAY_ICON: u32 = 0x8005;
pub const ID_TRAY_SETTINGS: usize = 1000;
pub const ID_TRAY_ASK: usize = 1001;
pub const ID_TRAY_OCR: usize = 1002;
pub const ID_TRAY_LYRICS: usize = 1003;
pub const ID_TRAY_WATER: usize = 1004;
pub const ID_TRAY_MINIMAL: usize = 1005;
pub const ID_TRAY_FULLSCREEN: usize = 1006;
pub const ID_TRAY_AUTOSTART: usize = 1007;
pub const ID_TRAY_EXIT: usize = 1008;
pub const ID_TRAY_LYRICS_LINES: usize = 1009;
pub const ID_TRAY_OPACITY: usize = 1010;
pub const ID_TRAY_PICK: usize = 1011;
pub const ID_TRAY_DND: usize = 1012;
pub const ID_TRAY_LANG: usize = 1013;
pub const ID_TRAY_AUDIO_OUT: usize = 1014;
pub const ID_TRAY_MIC: usize = 1015;
pub const ID_TRAY_SHOT: usize = 1016;
pub const ID_TRAY_AWAKE: usize = 1017;
pub const ID_TRAY_PIN: usize = 1018;

#[cfg(windows)]
mod imp {
use super::*;
use crate::i18n::{self, K};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
};

pub fn create_tray_icon() -> HICON {
    let mut color_bits = [0u32; 16 * 16];
    let mut mask_bits = [0xFFFFu16; 16];
    for y in 4..12 {
        for x in 1..15 {
            let is_corner = (y == 4 || y == 11) && (x == 1 || x == 14);
            if !is_corner {
                color_bits[y * 16 + x] = 0xFF181A20;
                mask_bits[y] &= !(1 << (15 - x));
            }
        }
    }
    for y in 6..10 {
        for x in 4..7 {
            color_bits[y * 16 + x] = 0xFF38BDF8;
        }
    }
    unsafe {
        let h_color = CreateBitmap(16, 16, 1, 32, Some(color_bits.as_ptr() as *const _));
        let h_mask = CreateBitmap(16, 16, 1, 1, Some(mask_bits.as_ptr() as *const _));
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: h_mask,
            hbmColor: h_color,
        };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(h_color);
        let _ = DeleteObject(h_mask);
        icon
    }
}

pub fn add_tray(hwnd: HWND, icon: HICON) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: icon,
            ..Default::default()
        };
        let tip: Vec<u16> = "Notchi\0".encode_utf16().collect();
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn update_tip(hwnd: HWND, text: &str) {
    unsafe {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        let mut tip: Vec<u16> = text.encode_utf16().take(127).collect();
        tip.push(0);
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn remove_tray(hwnd: HWND, icon: HICON) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if !icon.is_invalid() && icon.0 != std::ptr::null_mut() {
            let _ = DestroyIcon(icon);
        }
    }
}

pub fn show_menu(
    hwnd: HWND,
    lyrics_on: bool,
    lyrics_lines: u8,
    opacity_pct: u8,
    water_on: bool,
    dnd_on: bool,
    keep_awake: bool,
    minimal: bool,
    hide_fs: bool,
    autostart: bool,
) {
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };
        let add = |id: usize, label: &str, checked: Option<bool>| {
            let w: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            let flags = match checked {
                Some(true) => MF_STRING | MF_CHECKED,
                Some(false) => MF_STRING | MF_UNCHECKED,
                None => MF_STRING,
            };
            let _ = AppendMenuW(hmenu, flags, id, PCWSTR(w.as_ptr()));
        };

        add(ID_TRAY_SETTINGS, &i18n::tr(K::TraySettings), None);
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        add(ID_TRAY_ASK, &i18n::tr(K::TrayAsk), None);
        add(ID_TRAY_OCR, "Smart OCR (Ctrl+Alt+T)", None);
        add(ID_TRAY_SHOT, &i18n::tr(K::TrayShot), None);
        add(ID_TRAY_PICK, &i18n::tr(K::TrayPicker), None);
        add(ID_TRAY_PIN, &i18n::tr(K::TrayPin), None);
        add(ID_TRAY_MIC, &i18n::tr(K::TrayMic), None);
        add(ID_TRAY_AUDIO_OUT, &i18n::tr(K::TrayAudioOut), None);
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        add(ID_TRAY_AWAKE, &i18n::tr(K::TrayAwake), Some(keep_awake));
        add(ID_TRAY_DND, &i18n::tr(K::TrayDnd), Some(dnd_on));
        add(ID_TRAY_LYRICS, "Synced Lyrics (LRCLIB)", Some(lyrics_on));
        add(
            ID_TRAY_LYRICS_LINES,
            &format!("Lyrics Lines: {} (click to cycle)", lyrics_lines),
            None,
        );
        add(
            ID_TRAY_OPACITY,
            &format!("Opacity: {}% (click to cycle)", opacity_pct),
            None,
        );
        add(ID_TRAY_WATER, &i18n::tr(K::TrayWater), Some(water_on));
        add(ID_TRAY_MINIMAL, "Minimal Pill", Some(minimal));
        add(ID_TRAY_FULLSCREEN, &i18n::tr(K::SetFullscreen), Some(hide_fs));
        add(
            ID_TRAY_LANG,
            &format!("{}: {}", i18n::tr(K::SetLanguage), i18n::current_name()),
            None,
        );
        add(ID_TRAY_AUTOSTART, &i18n::tr(K::SetAutostart), Some(autostart));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        add(ID_TRAY_EXIT, &i18n::tr(K::TrayExit), None);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(hmenu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(hmenu);
    }
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
mod imp {
    use crate::sys::{HICON, HWND};

    pub fn create_tray_icon() -> HICON {
        HICON::default()
    }
    pub fn add_tray(_hwnd: HWND, _icon: HICON) {}
    pub fn update_tip(_hwnd: HWND, _text: &str) {}
    pub fn remove_tray(_hwnd: HWND, _icon: HICON) {}
    #[allow(clippy::too_many_arguments)]
    pub fn show_menu(
        _hwnd: HWND,
        _lyrics_on: bool,
        _lyrics_lines: u8,
        _opacity_pct: u8,
        _water_on: bool,
        _dnd_on: bool,
        _keep_awake: bool,
        _minimal: bool,
        _hide_fs: bool,
        _autostart: bool,
    ) {
    }
}

#[cfg(unix)]
pub use imp::*;
