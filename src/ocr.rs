use std::sync::Mutex;

pub const WM_APP_TOAST: u32 = 0x8003;
pub const WM_APP_SHELF_IMAGE: u32 = 0x800B;

static TOAST_MSG: Mutex<Option<String>> = Mutex::new(None);
static SHELF_IMG_PATH: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub fn take_toast() -> Option<String> {
    TOAST_MSG.lock().ok().and_then(|mut g| g.take())
}

pub fn set_toast(hwnd_raw: usize, msg: String) {
    if let Ok(mut g) = TOAST_MSG.lock() {
        *g = Some(msg);
    }
    crate::sys::notify_ui(hwnd_raw, WM_APP_TOAST);
}

pub fn take_shelf_image() -> Option<std::path::PathBuf> {
    SHELF_IMG_PATH.lock().ok().and_then(|mut g| g.take())
}

#[cfg(windows)]
mod imp {
use super::*;
use windows::core::PCWSTR;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, FillRect, GetDC, GetPixel, Rectangle, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_SEMIBOLD, OUT_TT_PRECIS, PS_SOLID, SRCCOPY,
    TRANSPARENT,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, LoadCursorW, PostMessageW,
    RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, IDC_CROSS, LWA_ALPHA, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CF_UNICODETEXT: u32 = 13;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SnipMode {
    Ocr,
    Eyedropper,
    Screenshot,
}

struct ScreenSnap {
    w: i32,
    h: i32,
    bgra: Vec<u8>,
}

static EYEDROP_SNAP: Mutex<Option<ScreenSnap>> = Mutex::new(None);
static mut SNIP_HWND: HWND = HWND(std::ptr::null_mut());
static mut PARENT_HWND: usize = 0;
static mut SNIP_MODE: SnipMode = SnipMode::Ocr;
static mut DRAGGING: bool = false;
static mut START_PT: POINT = POINT { x: 0, y: 0 };
static mut CUR_PT: POINT = POINT { x: 0, y: 0 };
static mut VX: i32 = 0;
static mut VY: i32 = 0;

pub fn start_snip(parent_hwnd_raw: usize) {
    open_overlay(parent_hwnd_raw, SnipMode::Ocr);
}

pub fn start_eyedropper(parent_hwnd_raw: usize) {
    open_overlay(parent_hwnd_raw, SnipMode::Eyedropper);
}

pub fn start_screenshot(parent_hwnd_raw: usize) {
    open_overlay(parent_hwnd_raw, SnipMode::Screenshot);
}

fn capture_screen_bgra(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        if let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(mem_dc, hbmp);
            let _ = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY);
            std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
            SelectObject(mem_dc, old);
            let _ = DeleteObject(hbmp);
        }
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
    }
    pixels
}

fn open_overlay(parent_hwnd_raw: usize, mode: SnipMode) {
    unsafe {
        if !SNIP_HWND.0.is_null() {
            return;
        }
        PARENT_HWND = parent_hwnd_raw;
        SNIP_MODE = mode;
        VX = GetSystemMetrics(SM_XVIRTUALSCREEN);
        VY = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);

        if mode == SnipMode::Eyedropper && vw > 0 && vh > 0 && (vw as i64 * vh as i64) <= 16_777_216 {
            let bgra = capture_screen_bgra(VX, VY, vw, vh);
            if let Ok(mut g) = EYEDROP_SNAP.lock() {
                *g = Some(ScreenSnap { w: vw, h: vh, bgra });
            }
        } else if let Ok(mut g) = EYEDROP_SNAP.lock() {
            *g = None;
        }

        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls: Vec<u16> = "NotchiSnipOverlay\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(snip_wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            VX,
            VY,
            vw,
            vh,
            None,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        if !hwnd.0.is_null() {
            SNIP_HWND = hwnd;
            DRAGGING = false;
            let alpha = if mode == SnipMode::Eyedropper { 35 } else { 90 };
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

unsafe extern "system" fn snip_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                if let Ok(mut g) = EYEDROP_SNAP.lock() {
                    *g = None;
                }
                SNIP_HWND = HWND(std::ptr::null_mut());
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if SNIP_MODE == SnipMode::Eyedropper {
                let snap_rgb = EYEDROP_SNAP.lock().ok().and_then(|mut g| {
                    let s = g.take()?;
                    if x >= 0 && y >= 0 && x < s.w && y < s.h {
                        let idx = ((y * s.w + x) * 4) as usize;
                        Some((s.bgra[idx + 2], s.bgra[idx + 1], s.bgra[idx]))
                    } else {
                        None
                    }
                });
                let _ = ShowWindow(hwnd, SW_HIDE);
                SNIP_HWND = HWND(std::ptr::null_mut());
                let _ = DestroyWindow(hwnd);
                if let Some((r, g, b)) = snap_rgb {
                    let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
                    copy_to_clipboard(&hex);
                    set_toast(PARENT_HWND, format!("Color copied: {} ({},{},{})", hex, r, g, b));
                } else {
                    pick_color_at(PARENT_HWND, x + VX, y + VY);
                }
                return LRESULT(0);
            }
            START_PT = POINT { x, y };
            CUR_PT = START_PT;
            DRAGGING = true;
            windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if DRAGGING || SNIP_MODE == SnipMode::Eyedropper {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                CUR_PT = POINT { x, y };
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if DRAGGING {
                DRAGGING = false;
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                let x0 = START_PT.x.min(CUR_PT.x) + VX;
                let y0 = START_PT.y.min(CUR_PT.y) + VY;
                let w = (START_PT.x - CUR_PT.x).abs();
                let h = (START_PT.y - CUR_PT.y).abs();
                let _ = ShowWindow(hwnd, SW_HIDE);
                SNIP_HWND = HWND(std::ptr::null_mut());
                let _ = DestroyWindow(hwnd);
                if w >= 8 && h >= 8 {
                    match SNIP_MODE {
                        SnipMode::Ocr => run_ocr_on_rect(PARENT_HWND, x0, y0, w, h),
                        SnipMode::Screenshot => run_screenshot_on_rect(PARENT_HWND, x0, y0, w, h),
                        SnipMode::Eyedropper => {}
                    }
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
            let bg = CreateSolidBrush(COLORREF(0x00000000));
            FillRect(hdc, &rc, bg);
            let _ = DeleteObject(bg);

            // Instruction hint at top center of primary area
            let hint = match SNIP_MODE {
                SnipMode::Eyedropper => "Click any pixel to copy #HEX color  •  Esc to cancel",
                SnipMode::Screenshot => "Drag area to screenshot (copy + Shelf)  •  Esc to cancel",
                SnipMode::Ocr => "Drag area to copy text (OCR)  •  Esc to cancel",
            };
            let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            let font = CreateFontW(
                18,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_TT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                ANTIALIASED_QUALITY.0 as u32,
                DEFAULT_PITCH.0 as u32,
                PCWSTR(face.as_ptr()),
            );
            let old_f = SelectObject(hdc, font);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x00FFFFFF));
            let mut trc = RECT {
                left: 0,
                top: 48,
                right: rc.right,
                bottom: 84,
            };
            let mut whint: Vec<u16> = hint.encode_utf16().collect();
            windows::Win32::Graphics::Gdi::DrawTextW(
                hdc,
                &mut whint,
                &mut trc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, old_f);
            let _ = DeleteObject(font);

            if SNIP_MODE == SnipMode::Eyedropper {
                if let Ok(g) = EYEDROP_SNAP.lock() {
                    if let Some(s) = g.as_ref() {
                        if CUR_PT.x >= 0 && CUR_PT.y >= 0 && CUR_PT.x < s.w && CUR_PT.y < s.h {
                            let idx = ((CUR_PT.y * s.w + CUR_PT.x) * 4) as usize;
                            let r = s.bgra[idx + 2];
                            let g_c = s.bgra[idx + 1];
                            let b = s.bgra[idx];
                            let box_w = 176;
                            let box_h = 32;
                            let bx = (CUR_PT.x + 18).min(rc.right - box_w - 8).max(8);
                            let by = (CUR_PT.y + 18).min(rc.bottom - box_h - 8).max(8);
                            let bg_br = CreateSolidBrush(COLORREF(0x00181410));
                            let border_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00606060));
                            let op = SelectObject(hdc, border_pen);
                            let ob = SelectObject(hdc, bg_br);
                            let _ = Rectangle(hdc, bx, by, bx + box_w, by + box_h);
                            SelectObject(hdc, op);
                            SelectObject(hdc, ob);
                            let _ = DeleteObject(border_pen);
                            let _ = DeleteObject(bg_br);

                            let sw_rc = RECT {
                                left: bx + 6,
                                top: by + 6,
                                right: bx + 26,
                                bottom: by + 26,
                            };
                            let sw_br = CreateSolidBrush(COLORREF(
                                (r as u32) | ((g_c as u32) << 8) | ((b as u32) << 16),
                            ));
                            FillRect(hdc, &sw_rc, sw_br);
                            let _ = DeleteObject(sw_br);

                            let lbl = format!("#{:02X}{:02X}{:02X}  {},{},{}", r, g_c, b, r, g_c, b);
                            let mut wlbl: Vec<u16> = lbl.encode_utf16().collect();
                            let old_f2 = SelectObject(hdc, font);
                            SetBkMode(hdc, TRANSPARENT);
                            SetTextColor(hdc, COLORREF(0x00FFFFFF));
                            let mut lrc = RECT {
                                left: bx + 32,
                                top: by,
                                right: bx + box_w - 6,
                                bottom: by + box_h,
                            };
                            windows::Win32::Graphics::Gdi::DrawTextW(
                                hdc,
                                &mut wlbl,
                                &mut lrc,
                                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                            );
                            SelectObject(hdc, old_f2);
                        }
                    }
                }
            }

            if DRAGGING {
                let pen_c = if SNIP_MODE == SnipMode::Screenshot {
                    COLORREF(0x00F8BD38)
                } else {
                    COLORREF(0x00FFAA33)
                };
                let pen = CreatePen(PS_SOLID, 2, pen_c);
                let brush = CreateSolidBrush(COLORREF(0x00222222));
                let old_p = SelectObject(hdc, pen);
                let old_b = SelectObject(hdc, brush);
                let _ = Rectangle(
                    hdc,
                    START_PT.x.min(CUR_PT.x),
                    START_PT.y.min(CUR_PT.y),
                    START_PT.x.max(CUR_PT.x),
                    START_PT.y.max(CUR_PT.y),
                );
                SelectObject(hdc, old_p);
                SelectObject(hdc, old_b);
                let _ = DeleteObject(pen);
                let _ = DeleteObject(brush);
            }
            let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn pick_color_at(parent_raw: usize, x: i32, y: i32) {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y);
        ReleaseDC(None, dc);
        let r = c.0 & 0xFF;
        let g = (c.0 >> 8) & 0xFF;
        let b = (c.0 >> 16) & 0xFF;
        let hex = format!("#{:02X}{:02X}{:02X}", r, g, b);
        copy_to_clipboard(&hex);
        set_toast(parent_raw, format!("Color copied: {}", hex));
    }
}

fn run_screenshot_on_rect(parent_raw: usize, x: i32, y: i32, w: i32, h: i32) {
    const CF_DIB: u32 = 8;
    let pixels = capture_screen_bgra(x, y, w, h);
    let hdr_sz = std::mem::size_of::<BITMAPINFOHEADER>();
    let row_bytes = (w * 4) as usize;
    let total_sz = hdr_sz + row_bytes * (h as usize);

    let bih = BITMAPINFOHEADER {
        biSize: hdr_sz as u32,
        biWidth: w,
        biHeight: h, // positive = bottom-up DIB for maximum clipboard compatibility
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: (row_bytes * (h as usize)) as u32,
        ..Default::default()
    };

    unsafe {
        if OpenClipboard(None).is_ok() {
            let _ = EmptyClipboard();
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total_sz) {
                let ptr = GlobalLock(hmem) as *mut u8;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(
                        &bih as *const BITMAPINFOHEADER as *const u8,
                        ptr,
                        hdr_sz,
                    );
                    let dst_pixels = ptr.add(hdr_sz);
                    for row in 0..h as usize {
                        let src_row = (h as usize - 1) - row;
                        let s_off = src_row * row_bytes;
                        let d_off = row * row_bytes;
                        std::ptr::copy_nonoverlapping(
                            pixels.as_ptr().add(s_off),
                            dst_pixels.add(d_off),
                            row_bytes,
                        );
                        for col in 0..w as usize {
                            *dst_pixels.add(d_off + col * 4 + 3) = 255;
                        }
                    }
                    let _ = GlobalUnlock(hmem);
                    let _ = SetClipboardData(CF_DIB, windows::Win32::Foundation::HANDLE(hmem.0));
                }
            }
            let _ = CloseClipboard();
        }
    }
    set_toast(parent_raw, format!("Screenshot copied ({}x{})", w, h));
}

fn run_ocr_on_rect(parent_raw: usize, x: i32, y: i32, w: i32, h: i32) {
    let mut pixels = capture_screen_bgra(x, y, w, h);

    for px in pixels.chunks_exact_mut(4) {
        px[3] = 255;
    }

    std::thread::spawn(move || {
        let res = ocr_recognize(&pixels, w, h);
        match res {
            Ok(txt) if !txt.trim().is_empty() => {
                let clean = txt.trim().to_string();
                let count = clean.chars().count();
                copy_to_clipboard(&clean);
                set_toast(parent_raw, format!("OCR copied ({} chars)", count));
            }
            Ok(_) => set_toast(parent_raw, "OCR: no text found".into()),
            Err(e) => set_toast(parent_raw, format!("OCR error: {}", e)),
        }
    });
}

fn ocr_recognize(pixels: &[u8], w: i32, h: i32) -> Result<String, String> {
    let writer = DataWriter::new().map_err(|e| e.to_string())?;
    writer.WriteBytes(pixels).map_err(|e| e.to_string())?;
    let buf = writer.DetachBuffer().map_err(|e| e.to_string())?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Bgra8, w, h)
        .map_err(|e| e.to_string())?;
    let engine =
        OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| "No OCR language installed")?;
    let op = engine.RecognizeAsync(&bmp).map_err(|e| e.to_string())?;
    let result = op.get().map_err(|e| e.to_string())?;
    Ok(result.Text().map(|h| h.to_string()).unwrap_or_default())
}

/// Copies raw CF_DIB bytes from the already-opened clipboard and encodes them to PNG on a background thread.
pub fn spawn_clipboard_dib_to_png(hwnd_raw: usize, out_path: std::path::PathBuf) -> bool {
    const CF_DIB: u32 = 8;
    let dib_bytes = unsafe {
        let Ok(h) = windows::Win32::System::DataExchange::GetClipboardData(CF_DIB) else {
            return false;
        };
        let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(h.0)) as *const u8;
        if ptr.is_null() {
            return false;
        }
        let sz = windows::Win32::System::Memory::GlobalSize(windows::Win32::Foundation::HGLOBAL(h.0));
        if sz < std::mem::size_of::<BITMAPINFOHEADER>() || sz > 64 * 1024 * 1024 {
            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
            return false;
        }
        let slice = std::slice::from_raw_parts(ptr, sz);
        let copy = slice.to_vec();
        let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(h.0));
        copy
    };

    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            );
        }
        if encode_dib_bytes_to_png(&dib_bytes, &out_path) {
            if let Ok(mut g) = SHELF_IMG_PATH.lock() {
                *g = Some(out_path);
            }
            unsafe {
                let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_SHELF_IMAGE, None, None);
            }
        }
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    });
    true
}

fn encode_dib_bytes_to_png(dib: &[u8], out_path: &std::path::Path) -> bool {
    if dib.len() < std::mem::size_of::<BITMAPINFOHEADER>() {
        return false;
    }
    unsafe {
        let ptr = dib.as_ptr();
        let bih = &*(ptr as *const BITMAPINFOHEADER);
        let w = bih.biWidth;
        let h_raw = bih.biHeight;
        let bpp = bih.biBitCount;
        let comp = bih.biCompression;
        if w <= 0 || h_raw == 0 || (bpp != 24 && bpp != 32) || (comp != 0 && comp != 3) {
            return false;
        }
        let abs_h = h_raw.abs();
        let top_down = h_raw < 0;
        let header_sz = bih.biSize as usize
            + if comp == 3 && bih.biSize == 40 { 12 } else { 0 };
        let stride = (((w * bpp as i32) + 31) / 32) * 4;
        let needed = header_sz + (stride * abs_h) as usize;
        if dib.len() < needed {
            return false;
        }
        let src = ptr.add(header_sz);

        let mut bgra = vec![0u8; (w * abs_h * 4) as usize];
        for row in 0..abs_h {
            let src_row = if top_down { row } else { abs_h - 1 - row };
            let s_off = (src_row * stride) as usize;
            let d_off = (row * w * 4) as usize;
            for col in 0..w as usize {
                let bpp_bytes = if bpp == 32 { 4 } else { 3 };
                let si = s_off + col * bpp_bytes;
                let di = d_off + col * 4;
                bgra[di] = *src.add(si);
                bgra[di + 1] = *src.add(si + 1);
                bgra[di + 2] = *src.add(si + 2);
                bgra[di + 3] = 255;
            }
        }

        let Ok(stream) = windows::Storage::Streams::InMemoryRandomAccessStream::new() else {
            return false;
        };
        let Ok(enc_id) = windows::Graphics::Imaging::BitmapEncoder::PngEncoderId() else {
            return false;
        };
        let Ok(enc_op) = windows::Graphics::Imaging::BitmapEncoder::CreateAsync(enc_id, &stream) else {
            return false;
        };
        let Ok(enc) = enc_op.get() else {
            return false;
        };
        if enc
            .SetPixelData(
                BitmapPixelFormat::Bgra8,
                windows::Graphics::Imaging::BitmapAlphaMode::Ignore,
                w as u32,
                abs_h as u32,
                96.0,
                96.0,
                &bgra,
            )
            .is_err()
        {
            return false;
        }
        if enc.FlushAsync().ok().and_then(|op| op.get().ok()).is_none() {
            return false;
        }
        let Ok(sz) = stream.Size() else {
            return false;
        };
        if sz == 0 || sz > 25 * 1024 * 1024 {
            return false;
        }
        let _ = stream.Seek(0);
        let Ok(reader) = windows::Storage::Streams::DataReader::CreateDataReader(&stream) else {
            return false;
        };
        if reader.LoadAsync(sz as u32).ok().and_then(|op| op.get().ok()).is_none() {
            return false;
        }
        let mut png_bytes = vec![0u8; sz as usize];
        if reader.ReadBytes(&mut png_bytes).is_err() {
            return false;
        }
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(out_path, &png_bytes).is_ok()
    }
}

pub fn copy_to_clipboard(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(None).is_ok() {
            let _ = EmptyClipboard();
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
                let ptr = GlobalLock(hmem) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                    let _ = GlobalUnlock(hmem);
                    let _ = SetClipboardData(
                        CF_UNICODETEXT,
                        windows::Win32::Foundation::HANDLE(hmem.0),
                    );
                }
            }
            let _ = CloseClipboard();
        }
    }
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
mod imp {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub fn start_snip(parent_hwnd_raw: usize) {
        set_toast(parent_hwnd_raw, "Screen OCR: install tesseract/grim".into());
    }

    pub fn start_eyedropper(parent_hwnd_raw: usize) {
        set_toast(parent_hwnd_raw, "Color Picker: coming soon on Linux".into());
    }

    pub fn start_screenshot(parent_hwnd_raw: usize) {
        set_toast(parent_hwnd_raw, "Screenshot snip: coming soon on Linux".into());
    }

    pub fn spawn_clipboard_dib_to_png(_hwnd_raw: usize, _out_path: std::path::PathBuf) -> bool {
        false
    }

    pub fn copy_to_clipboard(text: &str) {
        #[cfg(target_os = "macos")]
        if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
            return;
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
                return;
            }
            if let Ok(mut child) = Command::new("xclip")
                .args(["-selection", "clipboard"])
                .stdin(Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
            }
        }
    }
}

#[cfg(unix)]
pub use imp::*;
