#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
    DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, OUT_TT_PRECIS, SRCCOPY, TRANSPARENT,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

#[cfg(windows)]
const AC_SRC_OVER: u8 = 0;
#[cfg(windows)]
const AC_SRC_ALPHA: u8 = 1;

#[derive(Clone, Copy)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

#[cfg(windows)]
pub struct DibSurface {
    hdc: HDC,
    hbmp: HBITMAP,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

#[cfg(windows)]
impl DibSurface {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let mut s = Self {
                hdc,
                hbmp: HBITMAP::default(),
                bits: std::ptr::null_mut(),
                w: 0,
                h: 0,
            };
            s.resize(w.max(1), h.max(1));
            s
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if self.w == w && self.h == h && !self.bits.is_null() {
            return;
        }
        unsafe {
            if !self.hbmp.is_invalid() && self.hbmp.0 != std::ptr::null_mut() {
                let _ = DeleteObject(self.hbmp);
            }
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
            let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            if let Ok(hbmp) = CreateDIBSection(self.hdc, &bmi, DIB_RGB_COLORS, &mut ptr, None, 0) {
                SelectObject(self.hdc, hbmp);
                self.hbmp = hbmp;
                self.bits = ptr as *mut u8;
                self.w = w;
                self.h = h;
            }
        }
    }

    pub fn clear(&mut self) {
        if self.bits.is_null() {
            return;
        }
        unsafe {
            std::ptr::write_bytes(self.bits, 0, (self.w * self.h * 4) as usize);
        }
    }

    #[inline(always)]
    fn pixels_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }
}

#[cfg(windows)]
impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hbmp.is_invalid() && self.hbmp.0 != std::ptr::null_mut() {
                let _ = DeleteObject(self.hbmp);
            }
            if !self.hdc.is_invalid() && self.hdc.0 != std::ptr::null_mut() {
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

#[cfg(unix)]
pub struct DibSurface {
    buf: Vec<u8>,
    pub w: i32,
    pub h: i32,
}

#[cfg(unix)]
impl DibSurface {
    pub fn new(w: i32, h: i32) -> Self {
        let mut s = Self {
            buf: Vec::new(),
            w: 0,
            h: 0,
        };
        s.resize(w.max(1), h.max(1));
        s
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        let needed = (w as usize) * (h as usize) * 4;
        self.w = w;
        self.h = h;
        if self.buf.len() != needed {
            self.buf.resize(needed, 0);
        }
    }

    pub fn clear(&mut self) {
        self.buf.fill(0);
    }

    pub fn shrink_to_current(&mut self) {
        self.buf.shrink_to_fit();
    }

    #[inline(always)]
    fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.buf
    }

    #[inline(always)]
    pub fn pixels(&self) -> &[u8] {
        &self.buf
    }
}

pub struct Canvas {
    main: DibSurface,
    #[cfg(windows)]
    text_scratch: DibSurface,
    pub scale: f32,
    pub font_scale: f32,
    #[cfg(windows)]
    font_sm: HFONT,
    #[cfg(windows)]
    font_md: HFONT,
    #[cfg(windows)]
    font_md_bold: HFONT,
    #[cfg(windows)]
    font_lg_bold: HFONT,
    #[cfg(windows)]
    font_xl_bold: HFONT,
}

impl Canvas {
    #[cfg(test)]
    pub fn snapshot_bgra(&self) -> (i32, i32, Vec<u8>) {
        #[cfg(windows)]
        {
            let len = (self.main.w * self.main.h * 4).max(0) as usize;
            if self.main.bits.is_null() || len == 0 {
                return (0, 0, Vec::new());
            }
            let slice = unsafe { std::slice::from_raw_parts(self.main.bits, len) };
            (self.main.w, self.main.h, slice.to_vec())
        }
        #[cfg(unix)]
        {
            (self.main.w, self.main.h, self.main.buf.clone())
        }
    }

    #[cfg(unix)]
    pub fn pixels_bgra(&self) -> (&[u8], i32, i32) {
        (self.main.pixels(), self.main.w, self.main.h)
    }

    pub fn trim_memory(&mut self) {
        #[cfg(unix)]
        {
            self.main.shrink_to_current();
        }
    }

    pub fn new(w: i32, h: i32) -> Self {
        Self {
            main: DibSurface::new(w, h),
            #[cfg(windows)]
            text_scratch: DibSurface::new(w, 64),
            scale: 1.0,
            font_scale: 1.0,
            #[cfg(windows)]
            font_sm: make_font(13, false),
            #[cfg(windows)]
            font_md: make_font(15, false),
            #[cfg(windows)]
            font_md_bold: make_font(15, true),
            #[cfg(windows)]
            font_lg_bold: make_font(19, true),
            #[cfg(windows)]
            font_xl_bold: make_font(24, true),
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.75, 3.0);
        if (scale - self.scale).abs() < 0.02 {
            return;
        }
        self.scale = scale;
        self.rebuild_fonts();
    }

    pub fn set_font_scale(&mut self, font_scale: f32) {
        let font_scale = font_scale.clamp(0.75, 1.5);
        if (font_scale - self.font_scale).abs() < 0.02 {
            return;
        }
        self.font_scale = font_scale;
        self.rebuild_fonts();
    }

    fn rebuild_fonts(&mut self) {
        #[cfg(windows)]
        {
            unsafe {
                let _ = DeleteObject(self.font_sm);
                let _ = DeleteObject(self.font_md);
                let _ = DeleteObject(self.font_md_bold);
                let _ = DeleteObject(self.font_lg_bold);
                let _ = DeleteObject(self.font_xl_bold);
            }
            let s = self.scale * self.font_scale;
            let sc = |px: i32| ((px as f32) * s).round().max(8.0) as i32;
            self.font_sm = make_font(sc(13), false);
            self.font_md = make_font(sc(15), false);
            self.font_md_bold = make_font(sc(15), true);
            self.font_lg_bold = make_font(sc(19), true);
            self.font_xl_bold = make_font(sc(24), true);
        }
    }

    pub fn begin(&mut self, w: i32, h: i32) {
        let pw = ((w as f32) * self.scale).round().max(1.0) as i32;
        let ph = ((h as f32) * self.scale).round().max(1.0) as i32;
        self.main.resize(pw, ph);
        self.main.clear();
    }

    pub fn fill_rect_solid(&mut self, c: Color) {
        let buf = self.main.pixels_mut();
        for px in buf.chunks_exact_mut(4) {
            px[0] = c.b;
            px[1] = c.g;
            px[2] = c.r;
            px[3] = c.a;
        }
    }

    #[cfg(windows)]
    pub fn blit_to_hdc(&self, dst_hdc: HDC) {
        unsafe {
            let _ = BitBlt(
                dst_hdc,
                0,
                0,
                self.main.w,
                self.main.h,
                self.main.hdc,
                0,
                0,
                SRCCOPY,
            );
        }
    }

    #[inline(always)]
    fn blend_pixel(dst: &mut [u8], r: u8, g: u8, b: u8, cov_a: u8) {
        if cov_a == 0 {
            return;
        }
        let a = cov_a as u32;
        let inv_a = 255 - a;
        let sr = (r as u32 * a + 127) / 255;
        let sg = (g as u32 * a + 127) / 255;
        let sb = (b as u32 * a + 127) / 255;

        dst[0] = (sb + (dst[0] as u32 * inv_a + 127) / 255).min(255) as u8;
        dst[1] = (sg + (dst[1] as u32 * inv_a + 127) / 255).min(255) as u8;
        dst[2] = (sr + (dst[2] as u32 * inv_a + 127) / 255).min(255) as u8;
        dst[3] = (a + (dst[3] as u32 * inv_a + 127) / 255).min(255) as u8;
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.fill_rounded_rect_grad(x, y, w, h, r, c, c);
    }

    pub fn fill_rounded_rect_grad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        top_c: Color,
        bot_c: Color,
    ) {
        let s = self.scale;
        let (x, y, w, h, r) = (x * s, y * s, w * s, h * s, r * s);
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32 - 1).max(0);
        let y0 = (y.floor() as i32 - 1).max(0);
        let x1 = ((x + w).ceil() as i32 + 1).min(self.main.w);
        let y1 = ((y + h).ceil() as i32 + 1).min(self.main.h);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - r;
        let hy = h * 0.5 - r;
        let stride = self.main.w;
        let buf = self.main.pixels_mut();
        let inv_h = if h > 0.0 { 1.0 / h } else { 0.0 };

        for py in y0..y1 {
            let t = ((py as f32 + 0.5 - y) * inv_h).clamp(0.0, 1.0);
            let cr = (top_c.r as f32 + (bot_c.r as f32 - top_c.r as f32) * t) as u8;
            let cg = (top_c.g as f32 + (bot_c.g as f32 - top_c.g as f32) * t) as u8;
            let cb = (top_c.b as f32 + (bot_c.b as f32 - top_c.b as f32) * t) as u8;
            let ca = top_c.a as f32 + (bot_c.a as f32 - top_c.a as f32) * t;
            let dy = (py as f32 + 0.5 - cy).abs() - hy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
                    + dx.max(dy).min(0.0)
                    - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (cov * ca + 0.5) as u8;
                    let idx = ((py * stride + px) * 4) as usize;
                    Self::blend_pixel(&mut buf[idx..idx + 4], cr, cg, cb, a);
                }
            }
        }
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        c: Color,
    ) {
        let s = self.scale;
        let (x, y, w, h, r, thickness) = (x * s, y * s, w * s, h * s, r * s, thickness * s);
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32 - 1).max(0);
        let y0 = (y.floor() as i32 - 1).max(0);
        let x1 = ((x + w).ceil() as i32 + 1).min(self.main.w);
        let y1 = ((y + h).ceil() as i32 + 1).min(self.main.h);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - r;
        let hy = h * 0.5 - r;
        let half_t = thickness * 0.5;
        let stride = self.main.w;
        let buf = self.main.pixels_mut();

        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy).abs() - hy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
                    + dx.max(dy).min(0.0)
                    - r;
                let cov = (0.5 + half_t - dist.abs()).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (cov * c.a as f32 + 0.5) as u8;
                    let idx = ((py * stride + px) * 4) as usize;
                    Self::blend_pixel(&mut buf[idx..idx + 4], c.r, c.g, c.b, a);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        let s = self.scale;
        let (cx, cy, r) = (cx * s, cy * s, r * s);
        let x0 = ((cx - r).floor() as i32 - 1).max(0);
        let y0 = ((cy - r).floor() as i32 - 1).max(0);
        let x1 = ((cx + r).ceil() as i32 + 1).min(self.main.w);
        let y1 = ((cy + r).ceil() as i32 + 1).min(self.main.h);
        let stride = self.main.w;
        let buf = self.main.pixels_mut();

        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dist = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (cov * c.a as f32 + 0.5) as u8;
                    let idx = ((py * stride + px) * 4) as usize;
                    Self::blend_pixel(&mut buf[idx..idx + 4], c.r, c.g, c.b, a);
                }
            }
        }
    }

    pub fn draw_arc_ring(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        thickness: f32,
        progress: f32,
        track_c: Color,
        fill_c: Color,
    ) {
        let s = self.scale;
        let (cx, cy, r, thickness) = (cx * s, cy * s, r * s, thickness * s);
        let p = progress.clamp(0.0, 1.0);
        let half_t = thickness * 0.5;
        let outer = r + half_t + 1.0;
        let x0 = ((cx - outer).floor() as i32).max(0);
        let y0 = ((cy - outer).floor() as i32).max(0);
        let x1 = ((cx + outer).ceil() as i32).min(self.main.w);
        let y1 = ((cy + outer).ceil() as i32).min(self.main.h);
        let stride = self.main.w;
        let buf = self.main.pixels_mut();
        let tau = std::f32::consts::TAU;

        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dist = ((dx * dx + dy * dy).sqrt() - r).abs();
                let cov = (0.5 + half_t - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = ((py * stride + px) * 4) as usize;
                    // Track ring
                    let ta = (cov * track_c.a as f32 + 0.5) as u8;
                    Self::blend_pixel(&mut buf[idx..idx + 4], track_c.r, track_c.g, track_c.b, ta);

                    if p > 0.0 {
                        // Angle clockwise from 12 o'clock (0..1)
                        let mut ang = dx.atan2(-dy);
                        if ang < 0.0 {
                            ang += tau;
                        }
                        let frac = ang / tau;
                        if frac <= p {
                            let fa = (cov * fill_c.a as f32 + 0.5) as u8;
                            Self::blend_pixel(
                                &mut buf[idx..idx + 4],
                                fill_c.r,
                                fill_c.g,
                                fill_c.b,
                                fa,
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn draw_icon_play(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        let s = self.scale;
        let (cx, cy, size) = (cx * s, cy * s, size * s);
        let h = size * 0.5;
        let x_left = cx - h * 0.55;
        let x_right = cx + h * 0.75;
        let y0 = (cy - h).floor() as i32 - 1;
        let y1 = (cy + h).ceil() as i32 + 1;
        let x0 = x_left.floor() as i32 - 1;
        let x1 = x_right.ceil() as i32 + 1;
        let stride = self.main.w;
        let mh = self.main.h;
        let mw = self.main.w;
        let buf = self.main.pixels_mut();

        for py in y0.max(0)..y1.min(mh) {
            let dy = (py as f32 + 0.5 - cy).abs();
            for px in x0.max(0)..x1.min(mw) {
                let fx = px as f32 + 0.5;
                if fx >= x_left && fx <= x_right {
                    let t = (fx - x_left) / (x_right - x_left);
                    let max_dy = h * (1.0 - t);
                    let cov = (0.5 + max_dy - dy).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = (cov * c.a as f32 + 0.5) as u8;
                        let idx = ((py * stride + px) * 4) as usize;
                        Self::blend_pixel(&mut buf[idx..idx + 4], c.r, c.g, c.b, a);
                    }
                }
            }
        }
    }

    pub fn draw_icon_pause(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        let bw = (size * 0.24).max(2.5);
        let bh = size;
        let gap = size * 0.22;
        self.fill_rounded_rect(cx - gap * 0.5 - bw, cy - bh * 0.5, bw, bh, 1.2, c);
        self.fill_rounded_rect(cx + gap * 0.5, cy - bh * 0.5, bw, bh, 1.2, c);
    }

    pub fn draw_icon_prev(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.fill_rounded_rect(cx - size * 0.55, cy - size * 0.45, 2.2, size * 0.9, 1.0, c);
        // Left-pointing triangle
        let s = self.scale;
        let (cx, cy, size) = (cx * s, cy * s, size * s);
        let h = size * 0.42;
        let x_right = cx + size * 0.5;
        let x_left = cx - size * 0.28;
        let stride = self.main.w;
        let mh = self.main.h;
        let mw = self.main.w;
        let buf = self.main.pixels_mut();
        for py in ((cy - h).floor() as i32 - 1).max(0)..((cy + h).ceil() as i32 + 1).min(mh) {
            let dy = (py as f32 + 0.5 - cy).abs();
            for px in (x_left.floor() as i32 - 1).max(0)..(x_right.ceil() as i32 + 1).min(mw) {
                let fx = px as f32 + 0.5;
                if fx >= x_left && fx <= x_right {
                    let t = (x_right - fx) / (x_right - x_left);
                    let cov = (0.5 + h * (1.0 - t) - dy).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = (cov * c.a as f32 + 0.5) as u8;
                        let idx = ((py * stride + px) * 4) as usize;
                        Self::blend_pixel(&mut buf[idx..idx + 4], c.r, c.g, c.b, a);
                    }
                }
            }
        }
    }

    pub fn draw_icon_next(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.fill_rounded_rect(cx + size * 0.35, cy - size * 0.45, 2.2, size * 0.9, 1.0, c);
        self.draw_icon_play(cx - size * 0.15, cy, size * 0.85, c);
    }

    pub fn draw_icon_note(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        let r = (size * 0.22).max(2.0);
        self.fill_circle(cx - size * 0.2, cy + size * 0.28, r, c);
        self.fill_rounded_rect(cx - size * 0.04, cy - size * 0.42, 1.8, size * 0.72, 0.8, c);
        self.fill_rounded_rect(cx - size * 0.04, cy - size * 0.42, size * 0.42, 2.2, 0.8, c);
    }

    pub fn draw_icon_timer(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.draw_arc_ring(cx, cy + 0.5, size * 0.42, 1.6, 1.0, c, c);
        self.fill_rounded_rect(cx - 0.8, cy - size * 0.24, 1.6, size * 0.32, 0.7, c);
        self.fill_rounded_rect(cx - 0.5, cy + 0.2, size * 0.26, 1.6, 0.7, c);
    }

    pub fn draw_icon_drop(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        let r = size * 0.32;
        self.fill_circle(cx, cy + size * 0.16, r, c);
        let s = self.scale;
        let (cx, cy, size, r) = (cx * s, cy * s, size * s, r * s);
        let y_top = cy - size * 0.46;
        let y_bot = cy + size * 0.12;
        let stride = self.main.w;
        let mh = self.main.h;
        let mw = self.main.w;
        let buf = self.main.pixels_mut();
        for py in (y_top.floor() as i32 - 1).max(0)..(y_bot.ceil() as i32 + 1).min(mh) {
            let fy = py as f32 + 0.5;
            if fy >= y_top && fy <= y_bot {
                let t = (fy - y_top) / (y_bot - y_top);
                let hw = r * t;
                for px in ((cx - r).floor() as i32 - 1).max(0)..((cx + r).ceil() as i32 + 1).min(mw) {
                    let dx = (px as f32 + 0.5 - cx).abs();
                    let cov = (0.5 + hw - dx).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        let a = (cov * c.a as f32 + 0.5) as u8;
                        let idx = ((py * stride + px) * 4) as usize;
                        Self::blend_pixel(&mut buf[idx..idx + 4], c.r, c.g, c.b, a);
                    }
                }
            }
        }
    }

    pub fn draw_icon_folder(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        let w = size * 0.95;
        let h = size * 0.65;
        self.fill_rounded_rect(cx - w * 0.5, cy - h * 0.55, w * 0.44, h * 0.35, 1.2, c);
        self.fill_rounded_rect(cx - w * 0.5, cy - h * 0.32, w, h * 0.78, 1.8, c);
    }

    pub fn draw_icon_search(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.draw_arc_ring(
            cx - size * 0.12,
            cy - size * 0.12,
            size * 0.28,
            1.6,
            1.0,
            c,
            c,
        );
        for i in 0..5 {
            let t = i as f32 / 4.0;
            let x = cx + size * (0.10 + 0.30 * t);
            let y = cy + size * (0.10 + 0.30 * t);
            self.fill_circle(x, y, 0.9, c);
        }
    }

    pub fn draw_icon_download(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.fill_rounded_rect(cx - 0.9, cy - size * 0.38, 1.8, size * 0.50, 0.9, c);
        for i in 0..4 {
            let f = i as f32;
            self.fill_circle(cx - f * 0.9, cy + size * 0.12 - f * 0.85, 0.9, c);
            self.fill_circle(cx + f * 0.9, cy + size * 0.12 - f * 0.85, 0.9, c);
        }
        self.fill_rounded_rect(cx - size * 0.38, cy + size * 0.28, size * 0.76, 1.8, 0.9, c);
    }

    pub fn draw_icon_speaker(&mut self, cx: f32, cy: f32, size: f32, muted: bool, c: Color) {
        self.fill_rounded_rect(cx - size * 0.45, cy - size * 0.2, size * 0.28, size * 0.4, 1.0, c);
        self.fill_rounded_rect(cx - size * 0.22, cy - size * 0.36, size * 0.24, size * 0.72, 1.2, c);
        if muted {
            self.fill_rounded_rect(cx + size * 0.14, cy - size * 0.08, size * 0.34, 1.8, 0.8, Color::rgb(248, 113, 113));
        } else {
            self.fill_rounded_rect(cx + size * 0.16, cy - size * 0.22, 1.8, size * 0.44, 0.8, c);
            self.fill_rounded_rect(cx + size * 0.36, cy - size * 0.34, 1.8, size * 0.68, 0.8, c);
        }
    }

    pub fn draw_icon_gear(&mut self, cx: f32, cy: f32, size: f32, c: Color) {
        self.draw_arc_ring(cx, cy, size * 0.3, 1.8, 1.0, c, c);
        for i in 0..4 {
            let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
            let dx = ang.cos() * size * 0.42;
            let dy = ang.sin() * size * 0.42;
            self.fill_circle(cx + dx, cy + dy, 1.3, c);
            self.fill_circle(cx - dx, cy - dy, 1.3, c);
        }
    }

    pub fn draw_icon_battery(
        &mut self,
        cx: f32,
        cy: f32,
        size: f32,
        pct: u8,
        charging: bool,
        c: Color,
    ) {
        let w = size * 1.15;
        let h = size * 0.65;
        let x = cx - w * 0.5;
        let y = cy - h * 0.5;
        self.stroke_rounded_rect(x, y, w, h, 2.2, 1.4, c);
        self.fill_rounded_rect(x + w + 0.6, cy - h * 0.22, 1.8, h * 0.44, 0.8, c);
        let fill_max = w - 4.0;
        let fill_w = (fill_max * (pct.min(100) as f32 / 100.0)).max(2.0);
        let fc = if charging {
            Color::rgb(52, 211, 153)
        } else if pct <= 20 {
            Color::rgb(248, 113, 113)
        } else {
            c
        };
        self.fill_rounded_rect(x + 2.0, y + 2.0, fill_w, h - 4.0, 1.2, fc);
    }

    pub fn draw_icon_eq(&mut self, cx: f32, cy: f32, size: f32, tick: u8, c: Color) {
        let bw = 2.0;
        let gap = 1.8;
        let phases = [
            0.45 + 0.5 * ((tick as f32 * 0.8).sin().abs()),
            0.40 + 0.55 * (((tick as f32 * 0.8) + 1.4).sin().abs()),
            0.45 + 0.5 * (((tick as f32 * 0.8) + 2.7).sin().abs()),
        ];
        for (i, &amp) in phases.iter().enumerate() {
            let bh = (size * amp).max(3.0);
            let bx = cx - (bw * 1.5 + gap) + i as f32 * (bw + gap);
            self.fill_rounded_rect(bx, cy - bh * 0.5, bw, bh, 1.0, c);
        }
    }

    pub fn draw_bgra_bitmap(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        src_w: i32,
        src_h: i32,
        pixels: &[u8],
    ) {
        if pixels.len() < (src_w * src_h * 4) as usize || src_w <= 0 || src_h <= 0 {
            return;
        }
        let s = self.scale;
        let (x, y, w, h, r) = (x * s, y * s, w * s, h * s, r * s);
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32 - 1).max(0);
        let y0 = (y.floor() as i32 - 1).max(0);
        let x1 = ((x + w).ceil() as i32 + 1).min(self.main.w);
        let y1 = ((y + h).ceil() as i32 + 1).min(self.main.h);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - r;
        let hy = h * 0.5 - r;
        let stride = self.main.w;
        let buf = self.main.pixels_mut();

        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy).abs() - hy;
            let sy = (((py as f32 + 0.5 - y) / h) * src_h as f32)
                .floor()
                .clamp(0.0, (src_h - 1) as f32) as i32;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hx;
                let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
                    + dx.max(dy).min(0.0)
                    - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let sx = (((px as f32 + 0.5 - x) / w) * src_w as f32)
                        .floor()
                        .clamp(0.0, (src_w - 1) as f32) as i32;
                    let sidx = ((sy * src_w + sx) * 4) as usize;
                    let sa = pixels[sidx + 3];
                    let eff_a = ((cov * sa as f32) + 0.5) as u8;
                    if eff_a > 0 {
                        let b = pixels[sidx];
                        let g = pixels[sidx + 1];
                        let r_col = pixels[sidx + 2];
                        let didx = ((py * stride + px) * 4) as usize;
                        // Source is premultiplied BGRA; unpremultiply approximately or blend directly
                        let (ur, ug, ub) = if sa > 0 && sa < 255 {
                            (
                                ((r_col as u32 * 255) / sa as u32).min(255) as u8,
                                ((g as u32 * 255) / sa as u32).min(255) as u8,
                                ((b as u32 * 255) / sa as u32).min(255) as u8,
                            )
                        } else {
                            (r_col, g, b)
                        };
                        Self::blend_pixel(&mut buf[didx..didx + 4], ur, ug, ub, eff_a);
                    }
                }
            }
        }
    }

    pub fn draw_text_input(
        &mut self,
        text: &str,
        cursor_char: usize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: Color,
        caret_c: Color,
        show_caret: bool,
    ) {
        let chars: Vec<char> = text.chars().collect();
        let cur = cursor_char.min(chars.len());
        let max_px = ((w - 6) as f32 * self.scale).round() as i32;
        let mut start = 0usize;
        if max_px > 10 && cur > 0 {
            while start < cur {
                let slice: String = chars[start..cur].iter().collect();
                if self.measure_text_px(&slice, 0) <= max_px {
                    break;
                }
                start += 1;
            }
        }
        let visible: String = chars[start..].iter().collect();
        self.draw_text(&visible, x, y, w, h, c, 0, false);
        if show_caret {
            let prefix: String = chars[start..cur].iter().collect();
            let px_off = if prefix.is_empty() {
                0.0
            } else {
                self.measure_text_px(&prefix, 0) as f32 / self.scale
            };
            let cx = (x as f32 + px_off).min((x + w - 2) as f32);
            self.fill_rounded_rect(cx, (y + 6) as f32, 1.6, (h - 12).max(8) as f32, 0.8, caret_c);
        }
    }

    #[cfg(windows)]
    fn measure_text_px(&self, text: &str, size: u8) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let font = match size {
            0 => self.font_sm,
            2 => self.font_md_bold,
            3 => self.font_lg_bold,
            4 => self.font_xl_bold,
            _ => self.font_md,
        };
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 4000,
            bottom: 64,
        };
        unsafe {
            SelectObject(self.text_scratch.hdc, font);
            windows::Win32::Graphics::Gdi::DrawTextW(
                self.text_scratch.hdc,
                &mut wide,
                &mut rc,
                DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT,
            );
        }
        rc.right - rc.left
    }

    #[cfg(unix)]
    fn measure_text_px(&self, text: &str, size: u8) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let px_size = match size {
            0 => 11.5,
            2 | 1 => 13.0,
            3 => 16.5,
            _ => 21.0,
        } * (self.scale as f64)
            * (self.font_scale as f64);
        let bold = matches!(size, 2 | 3 | 4);
        unix_text::measure_text(text, px_size, bold)
    }

    pub fn draw_text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: Color,
        size: u8,
        wrap: bool,
    ) {
        self.draw_text_ex(text, x, y, w, h, c, size, wrap, false);
    }

    pub fn draw_text_centered(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: Color,
        size: u8,
    ) {
        self.draw_text_ex(text, x, y, w, h, c, size, false, true);
    }

    #[cfg(windows)]
    fn draw_text_ex(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: Color,
        size: u8,
        wrap: bool,
        center: bool,
    ) {
        let s = self.scale;
        let x = ((x as f32) * s).round() as i32;
        let y = ((y as f32) * s).round() as i32;
        let w = ((w as f32) * s).round() as i32;
        let h = ((h as f32) * s).round() as i32;
        if text.is_empty() || w <= 2 || h <= 2 {
            return;
        }
        let sw = w.min(self.main.w - x).max(1);
        let sh = h.min(self.main.h - y).max(1);
        if x >= self.main.w || y >= self.main.h || x + sw <= 0 || y + sh <= 0 {
            return;
        }

        self.text_scratch.resize(sw, sh);
        self.text_scratch.clear();

        let font = match size {
            0 => self.font_sm,
            2 => self.font_md_bold,
            3 => self.font_lg_bold,
            4 => self.font_xl_bold,
            _ => self.font_md,
        };

        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: sw,
            bottom: sh,
        };
        let align = if center { DT_CENTER } else { DT_LEFT };
        let flags = if wrap {
            align | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS
        } else {
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
        };

        unsafe {
            SelectObject(self.text_scratch.hdc, font);
            SetBkMode(self.text_scratch.hdc, TRANSPARENT);
            SetTextColor(self.text_scratch.hdc, COLORREF(0x00FFFFFF));
            let mut wslice = wide;
            windows::Win32::Graphics::Gdi::DrawTextW(
                self.text_scratch.hdc,
                &mut wslice,
                &mut rc,
                flags,
            );
        }

        let main_w = self.main.w;
        let main_h = self.main.h;
        let dst_buf = self.main.pixels_mut();
        let src_buf =
            unsafe { std::slice::from_raw_parts(self.text_scratch.bits, (sw * sh * 4) as usize) };

        for sy in 0..sh {
            let dy = y + sy;
            if dy < 0 || dy >= main_h {
                continue;
            }
            for sx in 0..sw {
                let dx = x + sx;
                if dx < 0 || dx >= main_w {
                    continue;
                }
                let sidx = ((sy * sw + sx) * 4) as usize;
                let lum = src_buf[sidx + 1];
                if lum > 0 {
                    let cov = ((lum as u32 * c.a as u32 + 127) / 255) as u8;
                    let didx = ((dy * main_w + dx) * 4) as usize;
                    Self::blend_pixel(&mut dst_buf[didx..didx + 4], c.r, c.g, c.b, cov);
                }
            }
        }
    }

    #[cfg(unix)]
    fn draw_text_ex(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: Color,
        size: u8,
        wrap: bool,
        center: bool,
    ) {
        let s = self.scale;
        let x = ((x as f32) * s).round() as i32;
        let y = ((y as f32) * s).round() as i32;
        let w = ((w as f32) * s).round() as i32;
        let h = ((h as f32) * s).round() as i32;
        if text.is_empty() || w <= 2 || h <= 2 {
            return;
        }
        let sw = w.min(self.main.w - x).max(1);
        let sh = h.min(self.main.h - y).max(1);
        if x >= self.main.w || y >= self.main.h || x + sw <= 0 || y + sh <= 0 {
            return;
        }
        let px_size = match size {
            0 => 11.5,
            2 | 1 => 13.0,
            3 => 16.5,
            _ => 21.0,
        } * (self.scale as f64)
            * (self.font_scale as f64);
        let bold = matches!(size, 2 | 3 | 4);

        let main_w = self.main.w;
        let main_h = self.main.h;
        let dst_buf = self.main.pixels_mut();
        unix_text::render_text(dst_buf, main_w, main_h, text, x, y, sw, sh, c, px_size, bold, wrap, center);
    }

    #[cfg(windows)]
    pub fn present(&self, hwnd: HWND, screen_x: i32, screen_y: i32) {
        unsafe {
            let pt_dst = POINT {
                x: screen_x,
                y: screen_y,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let sz = SIZE {
                cx: self.main.w,
                cy: self.main.h,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&pt_dst),
                Some(&sz),
                self.main.hdc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    #[cfg(unix)]
    pub fn present(&self, _hwnd: crate::sys::HWND, screen_x: i32, screen_y: i32) {
        #[cfg(target_os = "linux")]
        crate::linux_host::present_notch(self, screen_x, screen_y);
        #[cfg(not(target_os = "linux"))]
        let _ = (screen_x, screen_y);
    }
}

#[cfg(windows)]
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.font_sm);
            let _ = DeleteObject(self.font_md);
            let _ = DeleteObject(self.font_md_bold);
            let _ = DeleteObject(self.font_lg_bold);
            let _ = DeleteObject(self.font_xl_bold);
        }
    }
}

#[cfg(windows)]
fn make_font(height: i32, bold: bool) -> HFONT {
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 } as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_TT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            DEFAULT_PITCH.0 as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

#[cfg(unix)]
mod unix_text {
    use super::{Canvas, Color};
    use core::ffi::{c_char, c_double, c_int, c_uchar, c_void};
    use std::ffi::CString;
    use std::sync::OnceLock;

    #[repr(C)]
    #[derive(Default)]
    struct TextExtents {
        x_bearing: c_double,
        y_bearing: c_double,
        width: c_double,
        height: c_double,
        x_advance: c_double,
        y_advance: c_double,
    }

    struct CairoApi {
        image_surface_create_for_data:
            unsafe extern "C" fn(*mut c_uchar, c_int, c_int, c_int, c_int) -> *mut c_void,
        surface_destroy: unsafe extern "C" fn(*mut c_void),
        create: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        destroy: unsafe extern "C" fn(*mut c_void),
        select_font_face: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, c_int),
        set_font_size: unsafe extern "C" fn(*mut c_void, c_double),
        set_source_rgba: unsafe extern "C" fn(*mut c_void, c_double, c_double, c_double, c_double),
        text_extents: unsafe extern "C" fn(*mut c_void, *const c_char, *mut TextExtents),
        move_to: unsafe extern "C" fn(*mut c_void, c_double, c_double),
        show_text: unsafe extern "C" fn(*mut c_void, *const c_char),
    }

    unsafe impl Send for CairoApi {}
    unsafe impl Sync for CairoApi {}

    static CAIRO: OnceLock<Option<CairoApi>> = OnceLock::new();

    fn api() -> Option<&'static CairoApi> {
        CAIRO
            .get_or_init(|| unsafe {
                let candidates = [
                    b"libcairo.so.2\0".as_ptr(),
                    b"libcairo.2.dylib\0".as_ptr(),
                ];
                let mut handle = std::ptr::null_mut();
                for cand in candidates {
                    handle = libc::dlopen(cand as *const c_char, libc::RTLD_LAZY | libc::RTLD_LOCAL);
                    if !handle.is_null() {
                        break;
                    }
                }
                if handle.is_null() {
                    return None;
                }
                macro_rules! sym {
                    ($name:literal) => {{
                        let p = libc::dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char);
                        if p.is_null() {
                            return None;
                        }
                        std::mem::transmute(p)
                    }};
                }
                Some(CairoApi {
                    image_surface_create_for_data: sym!("cairo_image_surface_create_for_data"),
                    surface_destroy: sym!("cairo_surface_destroy"),
                    create: sym!("cairo_create"),
                    destroy: sym!("cairo_destroy"),
                    select_font_face: sym!("cairo_select_font_face"),
                    set_font_size: sym!("cairo_set_font_size"),
                    set_source_rgba: sym!("cairo_set_source_rgba"),
                    text_extents: sym!("cairo_text_extents"),
                    move_to: sym!("cairo_move_to"),
                    show_text: sym!("cairo_show_text"),
                })
            })
            .as_ref()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn measure_text(text: &str, px_size: f64, bold: bool) -> i32 {
        let Some(cairo) = api() else {
            return (text.chars().count() as i32) * 6;
        };
        let Ok(c_text) = CString::new(text.replace('\0', "")) else {
            return 0;
        };
        unsafe {
            let mut scratch = [0u8; 16];
            let surf = (cairo.image_surface_create_for_data)(scratch.as_mut_ptr(), 2, 4, 4, 4);
            if surf.is_null() {
                return 0;
            }
            let mut adv = 0.0;
            let cr = (cairo.create)(surf);
            if !cr.is_null() {
                (cairo.select_font_face)(
                    cr,
                    b"sans-serif\0".as_ptr() as *const c_char,
                    0,
                    if bold { 1 } else { 0 },
                );
                (cairo.set_font_size)(cr, px_size);
                let mut ext = TextExtents::default();
                (cairo.text_extents)(cr, c_text.as_ptr(), &mut ext);
                adv = ext.x_advance;
                (cairo.destroy)(cr);
            }
            (cairo.surface_destroy)(surf);
            adv.round() as i32
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_text(
        dst_buf: &mut [u8],
        main_w: i32,
        main_h: i32,
        text: &str,
        x: i32,
        y: i32,
        sw: i32,
        sh: i32,
        c: Color,
        px_size: f64,
        bold: bool,
        _wrap: bool,
        center: bool,
    ) {
        let Some(cairo) = api() else {
            fallback_tiny_text(dst_buf, main_w, main_h, text, x, y, sw, sh, c, center);
            return;
        };

        let mut scratch = vec![0u8; (sw as usize) * (sh as usize) * 4];
        let Ok(c_text) = CString::new(text.replace('\0', "")) else {
            return;
        };

        unsafe {
            // CAIRO_FORMAT_A8 = 2 (1 byte per pixel coverage, 4-byte aligned stride!)
            let stride = (sw + 3) & !3;
            scratch.resize((stride as usize) * (sh as usize), 0);
            let surf = (cairo.image_surface_create_for_data)(
                scratch.as_mut_ptr(),
                2, // CAIRO_FORMAT_A8
                sw,
                sh,
                stride,
            );
            if surf.is_null() {
                return;
            }
            let cr = (cairo.create)(surf);
            if !cr.is_null() {
                (cairo.select_font_face)(
                    cr,
                    b"sans-serif\0".as_ptr() as *const c_char,
                    0,
                    if bold { 1 } else { 0 },
                );
                (cairo.set_font_size)(cr, px_size);
                (cairo.set_source_rgba)(cr, 1.0, 1.0, 1.0, 1.0);

                let mut ext = TextExtents::default();
                (cairo.text_extents)(cr, c_text.as_ptr(), &mut ext);
                let tx = if center {
                    ((sw as f64 - ext.width) * 0.5 - ext.x_bearing).max(0.0)
                } else {
                    0.0
                };
                let ty = (sh as f64 + px_size * 0.76) * 0.5;
                (cairo.move_to)(cr, tx, ty);
                (cairo.show_text)(cr, c_text.as_ptr());
                (cairo.destroy)(cr);
            }
            (cairo.surface_destroy)(surf);

            for sy in 0..sh {
                let dy = y + sy;
                if dy < 0 || dy >= main_h {
                    continue;
                }
                let row_off = (sy * stride) as usize;
                for sx in 0..sw {
                    let dx = x + sx;
                    if dx < 0 || dx >= main_w {
                        continue;
                    }
                    let lum = scratch[row_off + sx as usize];
                    if lum > 0 {
                        let cov = ((lum as u32 * c.a as u32 + 127) / 255) as u8;
                        let didx = ((dy * main_w + dx) * 4) as usize;
                        Canvas::blend_pixel(&mut dst_buf[didx..didx + 4], c.r, c.g, c.b, cov);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fallback_tiny_text(
        dst_buf: &mut [u8],
        main_w: i32,
        main_h: i32,
        text: &str,
        x: i32,
        y: i32,
        sw: i32,
        sh: i32,
        c: Color,
        center: bool,
    ) {
        let count = text.chars().count() as i32;
        let total_w = count * 6;
        let start_x = if center { x + ((sw - total_w) / 2).max(0) } else { x };
        let cy = y + (sh / 2) - 3;
        for (i, ch) in text.chars().enumerate() {
            if ch.is_whitespace() {
                continue;
            }
            let gx = start_x + (i as i32) * 6;
            if gx + 4 > x + sw {
                break;
            }
            for py in 0..6 {
                let dy = cy + py;
                if dy < 0 || dy >= main_h {
                    continue;
                }
                for px in 0..4 {
                    let dx = gx + px;
                    if dx < 0 || dx >= main_w {
                        continue;
                    }
                    let didx = ((dy * main_w + dx) * 4) as usize;
                    Canvas::blend_pixel(&mut dst_buf[didx..didx + 4], c.r, c.g, c.b, c.a);
                }
            }
        }
    }
}

#[cfg(all(test, windows))]
pub fn save_bgra_png(path: &std::path::Path, w: i32, h: i32, bgra: &[u8]) -> bool {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapEncoder, BitmapPixelFormat};
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    if w <= 0 || h <= 0 || bgra.len() < (w * h * 4) as usize {
        return false;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(stream) = InMemoryRandomAccessStream::new() else {
        return false;
    };
    let Ok(enc_id) = BitmapEncoder::PngEncoderId() else {
        return false;
    };
    let Ok(enc_op) = BitmapEncoder::CreateAsync(enc_id, &stream) else {
        return false;
    };
    let Ok(enc) = enc_op.get() else {
        return false;
    };
    if enc
        .SetPixelData(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            w as u32,
            h as u32,
            96.0,
            96.0,
            bgra,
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
    if sz == 0 {
        return false;
    }
    let _ = stream.Seek(0);
    let Ok(reader) = DataReader::CreateDataReader(&stream) else {
        return false;
    };
    if reader.LoadAsync(sz as u32).ok().and_then(|op| op.get().ok()).is_none() {
        return false;
    }
    let mut png_bytes = vec![0u8; sz as usize];
    if reader.ReadBytes(&mut png_bytes).is_err() {
        return false;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, &png_bytes).is_ok()
}
