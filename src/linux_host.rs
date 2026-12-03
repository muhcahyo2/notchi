//! Ultra-lightweight Linux X11 host (`dlopen("libX11.so.6")`, zero external crates, < 2 MB idle RAM).

use crate::canvas::Canvas;
use crate::config::{self, Config};
use crate::sys::{self, HICON, HMONITOR, HWND, RECT};
use crate::{
    ai, app, audio, calc, edit_backspace, edit_delete, edit_insert, i18n, lyrics, media, ocr,
    updater, AppState, AskMode, FocusRightTab, HudKind, LyricsData, LyricsStatus, MediaCmd,
    NotchMode, PomoPhase, Tab, APP, TIMER_ANIM, TIMER_HUD, TIMER_LYRICS, TIMER_MINUTE, TIMER_PEEK,
    TIMER_POMO, TIMER_QUICK, TIMER_TRIM, TIMER_NET,
};
use core::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::OnceLock;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XVisualInfo {
    visual: *mut c_void,
    visualid: c_ulong,
    screen: c_int,
    depth: c_int,
    class: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    colormap_size: c_int,
    bits_per_rgb: c_int,
}

#[repr(C)]
struct XSetWindowAttributes {
    background_pixmap: c_ulong,
    background_pixel: c_ulong,
    border_pixmap: c_ulong,
    border_pixel: c_ulong,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    colormap: c_ulong,
    cursor: c_ulong,
}

#[repr(C)]
struct XImage {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *mut c_char,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
    obdata: *mut c_char,
    f: [*mut c_void; 6],
}

#[repr(C)]
#[derive(Clone, Copy)]
union XEvent {
    type_: c_int,
    xbutton: XButtonEvent,
    xmotion: XMotionEvent,
    xcrossing: XCrossingEvent,
    xkey: XKeyEvent,
    pad: [c_long; 24],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XButtonEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    button: c_uint,
    same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XMotionEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    is_hint: c_char,
    same_screen: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XCrossingEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    mode: c_int,
    detail: c_int,
    same_screen: c_int,
    focus: c_int,
    state: c_uint,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XKeyEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    root: c_ulong,
    subwindow: c_ulong,
    time: c_ulong,
    x: c_int,
    y: c_int,
    x_root: c_int,
    y_root: c_int,
    state: c_uint,
    keycode: c_uint,
    same_screen: c_int,
}

struct X11Api {
    open_display: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    default_screen: unsafe extern "C" fn(*mut c_void) -> c_int,
    root_window: unsafe extern "C" fn(*mut c_void, c_int) -> c_ulong,
    display_width: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    display_height: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    connection_number: unsafe extern "C" fn(*mut c_void) -> c_int,
    match_visual_info:
        unsafe extern "C" fn(*mut c_void, c_int, c_int, c_int, *mut XVisualInfo) -> c_int,
    create_colormap: unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_void, c_int) -> c_ulong,
    create_window: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_int,
        c_int,
        c_uint,
        c_uint,
        c_uint,
        c_int,
        c_uint,
        *mut c_void,
        c_ulong,
        *mut XSetWindowAttributes,
    ) -> c_ulong,
    create_gc: unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut c_void) -> *mut c_void,
    map_raised: unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int,
    move_resize_window:
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_uint, c_uint) -> c_int,
    init_image: unsafe extern "C" fn(*mut XImage) -> c_int,
    put_image: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_void,
        *mut XImage,
        c_int,
        c_int,
        c_int,
        c_int,
        c_uint,
        c_uint,
    ) -> c_int,
    intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
    change_property: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_ulong,
        c_int,
        c_int,
        *const c_uchar,
        c_int,
    ) -> c_int,
    pending: unsafe extern "C" fn(*mut c_void) -> c_int,
    next_event: unsafe extern "C" fn(*mut c_void, *mut XEvent) -> c_int,
    flush: unsafe extern "C" fn(*mut c_void) -> c_int,
    lookup_string: unsafe extern "C" fn(
        *mut XKeyEvent,
        *mut c_char,
        c_int,
        *mut c_ulong,
        *mut c_void,
    ) -> c_int,
}

unsafe impl Send for X11Api {}
unsafe impl Sync for X11Api {}

static X11: OnceLock<Option<X11Api>> = OnceLock::new();

struct HostState {
    dpy: *mut c_void,
    screen: c_int,
    win: c_ulong,
    gc: *mut c_void,
    visual: *mut c_void,
    depth: c_int,
    cur_rect: (i32, i32, i32, i32),
}

static mut HOST: Option<HostState> = None;

fn x11() -> Option<&'static X11Api> {
    X11.get_or_init(|| unsafe {
        let h = libc::dlopen(
            b"libX11.so.6\0".as_ptr() as *const c_char,
            libc::RTLD_LAZY | libc::RTLD_LOCAL,
        );
        if h.is_null() {
            return None;
        }
        macro_rules! sym {
            ($name:literal) => {{
                let p = libc::dlsym(h, concat!($name, "\0").as_ptr() as *const c_char);
                if p.is_null() {
                    return None;
                }
                std::mem::transmute(p)
            }};
        }
        Some(X11Api {
            open_display: sym!("XOpenDisplay"),
            default_screen: sym!("XDefaultScreen"),
            root_window: sym!("XRootWindow"),
            display_width: sym!("XDisplayWidth"),
            display_height: sym!("XDisplayHeight"),
            connection_number: sym!("XConnectionNumber"),
            match_visual_info: sym!("XMatchVisualInfo"),
            create_colormap: sym!("XCreateColormap"),
            create_window: sym!("XCreateWindow"),
            create_gc: sym!("XCreateGC"),
            map_raised: sym!("XMapRaised"),
            move_resize_window: sym!("XMoveResizeWindow"),
            init_image: sym!("XInitImage"),
            put_image: sym!("XPutImage"),
            intern_atom: sym!("XInternAtom"),
            change_property: sym!("XChangeProperty"),
            pending: sym!("XPending"),
            next_event: sym!("XNextEvent"),
            flush: sym!("XFlush"),
            lookup_string: sym!("XLookupString"),
        })
    })
    .as_ref()
}

pub fn enumerate_monitors() -> Vec<(Option<HMONITOR>, RECT)> {
    unsafe {
        if let (Some(api), Some(h)) = (x11(), (*std::ptr::addr_of!(HOST)).as_ref()) {
            let sw = (api.display_width)(h.dpy, h.screen).max(800);
            let sh = (api.display_height)(h.dpy, h.screen).max(600);
            return vec![(
                None,
                RECT {
                    left: 0,
                    top: 0,
                    right: sw,
                    bottom: sh,
                },
            )];
        }
    }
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

pub fn present_notch(canvas: &Canvas, sx: i32, sy: i32) {
    let Some(api) = x11() else { return };
    let (pixels, w, h) = canvas.pixels_bgra();
    if w <= 0 || h <= 0 || pixels.len() < (w * h * 4) as usize {
        return;
    }
    unsafe {
        let Some(host) = (*std::ptr::addr_of_mut!(HOST)).as_mut() else {
            return;
        };
        if host.cur_rect != (sx, sy, w, h) {
            host.cur_rect = (sx, sy, w, h);
            (api.move_resize_window)(host.dpy, host.win, sx, sy, w as c_uint, h as c_uint);
        }
        let mut ximg = XImage {
            width: w,
            height: h,
            xoffset: 0,
            format: 2, // ZPixmap
            data: pixels.as_ptr() as *mut c_char,
            byte_order: 0, // LSBFirst
            bitmap_unit: 32,
            bitmap_bit_order: 0,
            bitmap_pad: 32,
            depth: host.depth,
            bytes_per_line: w * 4,
            bits_per_pixel: 32,
            red_mask: 0x00ff_0000,
            green_mask: 0x0000_ff00,
            blue_mask: 0x0000_00ff,
            obdata: std::ptr::null_mut(),
            f: [std::ptr::null_mut(); 6],
        };
        (api.init_image)(&mut ximg);
        (api.put_image)(
            host.dpy,
            host.win,
            host.gc,
            &mut ximg,
            0,
            0,
            0,
            0,
            w as c_uint,
            h as c_uint,
        );
        (api.flush)(host.dpy);
    }
}

pub fn run() {
    let Some(api) = x11() else {
        eprintln!("notchi: libX11.so.6 not available or no DISPLAY");
        return;
    };
    unsafe {
        let dpy = (api.open_display)(std::ptr::null());
        if dpy.is_null() {
            eprintln!("notchi: cannot connect to X11 DISPLAY");
            return;
        }
        let screen = (api.default_screen)(dpy);
        let root = (api.root_window)(dpy, screen);

        let mut vinfo = XVisualInfo::default();
        if (api.match_visual_info)(dpy, screen, 32, 4, &mut vinfo) == 0 {
            eprintln!("notchi: 32-bit ARGB visual not supported by X server");
            return;
        }
        let cmap = (api.create_colormap)(dpy, root, vinfo.visual, 0);

        // KeyPressMask(1) | ButtonPressMask(4) | ButtonReleaseMask(8) | LeaveWindowMask(32) | PointerMotionMask(64) | ExposureMask(32768)
        let event_mask: c_long = 1 | 4 | 8 | 32 | 64 | 32768;
        let mut swa = XSetWindowAttributes {
            background_pixmap: 0,
            background_pixel: 0,
            border_pixmap: 0,
            border_pixel: 0,
            bit_gravity: 0,
            win_gravity: 0,
            backing_store: 0,
            backing_planes: 0,
            backing_pixel: 0,
            save_under: 0,
            event_mask,
            do_not_propagate_mask: 0,
            override_redirect: 1,
            colormap: cmap,
            cursor: 0,
        };
        // CWBackPixel(2) | CWBorderPixel(8) | CWOverrideRedirect(512) | CWEventMask(2048) | CWColormap(8192)
        let cw_mask: c_ulong = 2 | 8 | 512 | 2048 | 8192;
        let win = (api.create_window)(
            dpy,
            root,
            0,
            8,
            208,
            32,
            0,
            vinfo.depth,
            1, // InputOutput
            vinfo.visual,
            cw_mask,
            &mut swa,
        );
        let gc = (api.create_gc)(dpy, win, 0, std::ptr::null_mut());

        // Set EWMH dock/above/skip-taskbar hints
        let xa_atom: c_ulong = 4;
        let wm_type = (api.intern_atom)(dpy, b"_NET_WM_WINDOW_TYPE\0".as_ptr() as *const _, 0);
        let wm_dock = (api.intern_atom)(dpy, b"_NET_WM_WINDOW_TYPE_DOCK\0".as_ptr() as *const _, 0);
        (api.change_property)(
            dpy,
            win,
            wm_type,
            xa_atom,
            32,
            0,
            &wm_dock as *const c_ulong as *const c_uchar,
            1,
        );
        let wm_state = (api.intern_atom)(dpy, b"_NET_WM_STATE\0".as_ptr() as *const _, 0);
        let states = [
            (api.intern_atom)(dpy, b"_NET_WM_STATE_ABOVE\0".as_ptr() as *const _, 0),
            (api.intern_atom)(dpy, b"_NET_WM_STATE_STICKY\0".as_ptr() as *const _, 0),
            (api.intern_atom)(dpy, b"_NET_WM_STATE_SKIP_TASKBAR\0".as_ptr() as *const _, 0),
            (api.intern_atom)(dpy, b"_NET_WM_STATE_SKIP_PAGER\0".as_ptr() as *const _, 0),
        ];
        (api.change_property)(
            dpy,
            win,
            wm_state,
            xa_atom,
            32,
            0,
            states.as_ptr() as *const c_uchar,
            states.len() as c_int,
        );

        HOST = Some(HostState {
            dpy,
            screen,
            win,
            gc,
            visual: vinfo.visual,
            depth: vinfo.depth,
            cur_rect: (0, 8, 208, 32),
        });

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

        let hwnd = HWND(win as *mut c_void);
        let media_tx = media::start(win as usize);
        audio::start(win as usize);

        let state = Box::new(AppState {
            hwnd,
            canvas: Canvas::new(cw as i32, ch as i32),
            mode: NotchMode::Collapsed,
            tab: Tab::Media,
            cfg,
            cur_w: cw,
            cur_h: ch,
            target_w: cw,
            target_h: ch,
            animating: false,
            hover_x: -1,
            hover_y: -1,
            tracking_leave: false,
            peek_timer_on: false,
            media: media::get_state(),
            media_tx: Some(media_tx),
            lyrics: LyricsData::default(),
            lyrics_timer_on: false,
            net_sampler: crate::net::NetSampler::default(),
            net_timer_on: false,
            net_up_text: "↑ 0 B/s".to_string(),
            net_down_text: "↓ 0 B/s".to_string(),
            last_lyric_idx: None,
            lyric_anim: 1.0,
            lyrics_tick: 0,
            hud_kind: HudKind::Volume,
            toast_text: String::new(),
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
            last_ac_line: 1,
            low_batt_warned: false,
            power_pct: 100,
            power_charging: true,
            has_battery: false,
            cf_exclude_mon: 0,
            cf_can_history: 0,
            tray_icon: HICON::default(),
            taskbar_created_msg: 0,
            hidden_fs: false,
            mic_active: false,
            cam_active: false,
            caps_on: false,
            keep_awake: false,
            awake_rem_mins: 0,
            mic_muted: audio::get_mic_muted(),
            todo_scroll: 0,
            last_foreign_hwnd: HWND::default(),
            onboarding_step: 0,
        });
        APP = Some(state);

        (api.map_raised)(dpy, win);
        app().render();
        sys::set_timer(hwnd, TIMER_TRIM, 3000);
        sys::set_timer(hwnd, TIMER_MINUTE, 60_000);
        if is_first_run {
            app().onboarding_step = 1;
            app().set_mode(NotchMode::Expanded);
        }

        let x11_fd = (api.connection_number)(dpy);
        let wake_fd = sys::wake_read_fd();

        loop {
            while (api.pending)(dpy) > 0 {
                let mut ev = XEvent { pad: [0; 24] };
                (api.next_event)(dpy, &mut ev);
                handle_xevent(api, &mut ev);
            }

            for msg in sys::drain_wake_events() {
                if msg == 0xFFFF_FFFF {
                    return;
                }
                if msg != 0 {
                    handle_app_msg(msg);
                }
            }

            for tid in sys::poll_expired_timers() {
                handle_timer(tid);
            }

            let timeout = if (api.pending)(dpy) > 0 {
                0
            } else {
                sys::next_timer_timeout_ms()
            };
            let mut fds = [
                libc::pollfd {
                    fd: x11_fd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: wake_fd,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let _ = libc::poll(fds.as_mut_ptr(), 2, timeout);
        }
    }
}

unsafe fn handle_xevent(api: &X11Api, ev: &mut XEvent) {
    let st = app();
    let s = st.canvas.scale.max(0.01);
    match ev.type_ {
        12 => {
            // Expose
            st.render();
        }
        6 => {
            // MotionNotify
            let was_outside = st.hover_x < 0;
            st.hover_x = (ev.xmotion.x as f32 / s).round() as i32;
            st.hover_y = (ev.xmotion.y as f32 / s).round() as i32;
            if was_outside && st.mode == NotchMode::Collapsed && st.cfg.hover_peek && !st.peek_timer_on {
                st.peek_timer_on = true;
                sys::set_timer(st.hwnd, TIMER_PEEK, 160);
            }
            st.render();
        }
        8 => {
            // LeaveNotify
            st.hover_x = -1;
            st.hover_y = -1;
            if st.peek_timer_on {
                sys::kill_timer(st.hwnd, TIMER_PEEK);
                st.peek_timer_on = false;
            }
            st.render();
        }
        4 => {
            // ButtonPress
            let x = (ev.xbutton.x as f32 / s).round() as i32;
            let y = (ev.xbutton.y as f32 / s).round() as i32;
            match ev.xbutton.button {
                1 => {
                    st.win_drag_start = Some((
                        ev.xbutton.x_root,
                        ev.xbutton.y_root,
                        st.cfg.pos_offset_x,
                        st.cfg.pos_offset_y,
                    ));
                    st.win_dragging = false;
                }
                2 => {
                    if st.mode == NotchMode::Collapsed {
                        if let Some(tx) = &st.media_tx {
                            let _ = tx.send(MediaCmd::PlayPause);
                        }
                    }
                }
                3 => st.handle_click(x, y, true),
                4 => {
                    if st.mode == NotchMode::Collapsed {
                        audio::step_volume(4);
                        st.show_hud(HudKind::Volume, None);
                    }
                }
                5 => {
                    if st.mode == NotchMode::Collapsed {
                        audio::step_volume(-4);
                        st.show_hud(HudKind::Volume, None);
                    }
                }
                _ => {}
            }
        }
        5 => {
            // ButtonRelease
            if ev.xbutton.button == 1 && st.win_drag_start.take().is_some() {
                let x = (ev.xbutton.x as f32 / s).round() as i32;
                let y = (ev.xbutton.y as f32 / s).round() as i32;
                st.handle_click(x, y, false);
            }
        }
        2 => {
            // KeyPress
            let mut buf = [0i8; 32];
            let mut keysym: c_ulong = 0;
            let len = (api.lookup_string)(
                &mut ev.xkey,
                buf.as_mut_ptr(),
                buf.len() as c_int,
                &mut keysym,
                std::ptr::null_mut(),
            );
            let ctrl = (ev.xkey.state & 4) != 0;
            match keysym as u32 {
                0xff1b => st.set_mode(NotchMode::Collapsed), //XK_Escape
                0xff08 => {
                    // XK_BackSpace
                    if st.tab == Tab::Ask {
                        edit_backspace(&mut st.ask_input, &mut st.ask_cursor, ctrl);
                        st.render();
                    } else if st.tab == Tab::Focus && st.todo_adding {
                        edit_backspace(&mut st.todo_draft, &mut st.todo_cursor, ctrl);
                        st.render();
                    } else if st.tab == Tab::Focus && st.notes_editing {
                        edit_backspace(&mut st.cfg.notes, &mut st.notes_cursor, ctrl);
                        st.cfg.save();
                        st.render();
                    }
                }
                0xffff => {
                    // XK_Delete
                    if st.tab == Tab::Ask {
                        edit_delete(&mut st.ask_input, &mut st.ask_cursor);
                        st.render();
                    }
                }
                0xff0d | 0xff8d => {
                    // XK_Return
                    if st.tab == Tab::Ask {
                        st.run_ask_submit();
                    } else if st.tab == Tab::Focus && st.todo_adding {
                        let t = st.todo_draft.trim().to_string();
                        if !t.is_empty() {
                            st.cfg.todos.insert(0, (false, t));
                            st.cfg.save();
                        }
                        st.todo_adding = false;
                        st.todo_draft.clear();
                        st.todo_cursor = 0;
                        st.render();
                    }
                }
                _ if len > 0 => {
                    let bytes =
                        std::slice::from_raw_parts(buf.as_ptr() as *const u8, len as usize);
                    if let Ok(txt) = std::str::from_utf8(bytes) {
                        for ch in txt.chars().filter(|c| !c.is_control()) {
                            if st.tab == Tab::Ask {
                                edit_insert(&mut st.ask_input, &mut st.ask_cursor, ch);
                            } else if st.tab == Tab::Focus && st.todo_adding {
                                edit_insert(&mut st.todo_draft, &mut st.todo_cursor, ch);
                            } else if st.tab == Tab::Focus && st.notes_editing {
                                edit_insert(&mut st.cfg.notes, &mut st.notes_cursor, ch);
                                st.cfg.save();
                            }
                        }
                        st.render();
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn handle_timer(id: usize) {
    let st = app();
    match id {
        TIMER_ANIM => {
            let dw = st.target_w - st.cur_w;
            let dh = st.target_h - st.cur_h;
            st.lyric_anim = (st.lyric_anim + 0.16).min(1.0);
            if dw.abs() < 0.8 && dh.abs() < 0.8 && st.lyric_anim >= 0.999 {
                st.cur_w = st.target_w;
                st.cur_h = st.target_h;
                st.lyric_anim = 1.0;
                st.animating = false;
                sys::kill_timer(st.hwnd, TIMER_ANIM);
            } else {
                st.cur_w += dw * 0.38;
                st.cur_h += dh * 0.38;
            }
            st.render();
        }
        TIMER_HUD => {
            sys::kill_timer(st.hwnd, TIMER_HUD);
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
                st.render();
            }
        }
        TIMER_QUICK => {
            if st.quick_timer_secs > 0 {
                st.quick_timer_secs -= 1;
                if st.quick_timer_secs == 0 {
                    sys::kill_timer(st.hwnd, TIMER_QUICK);
                    st.chime();
                    let lbl = st.quick_timer_label.clone();
                    st.show_hud(HudKind::Toast, Some(format!("{} time's up!", lbl)));
                } else {
                    st.render();
                }
            }
        }
        TIMER_TRIM => {
            sys::kill_timer(st.hwnd, TIMER_TRIM);
            st.canvas.trim_memory();
            sys::trim_memory();
        }
        TIMER_NET => {
            if st.cfg.show_net_speed && !st.hidden_fs && st.sample_net_speed() {
                st.render();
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
            if changed || (st.mode == NotchMode::Expanded && st.tab == Tab::Media) {
                st.render();
            }
        }
        TIMER_MINUTE => {
            if st.mode == NotchMode::Collapsed && !st.show_collapsed_lyrics() {
                st.render();
            }
            if st.cfg.show_water && st.cfg.water_reminders {
                let (hh, _) = config::current_hm();
                if st.cfg.is_in_water_active_hours(hh) {
                    st.water_mins_since_rem += 1;
                    if st.water_mins_since_rem >= st.cfg.effective_water_interval_min() {
                        st.water_mins_since_rem = 0;
                        st.chime();
                        st.show_hud(HudKind::WaterAlert, None);
                    }
                }
            }
        }
        TIMER_PEEK => {
            sys::kill_timer(st.hwnd, TIMER_PEEK);
            st.peek_timer_on = false;
            if st.mode == NotchMode::Collapsed && st.cfg.hover_peek && st.hover_x >= 0 {
                st.set_mode(NotchMode::Expanded);
            }
        }
        _ => {}
    }
}

fn handle_app_msg(msg: u32) {
    let st = app();
    match msg {
        media::WM_APP_MEDIA => {
            st.media = media::get_state();
            let key = lyrics::make_track_key(&st.media.title, &st.media.artist);
            if st.cfg.lyrics_enabled && !st.media.title.is_empty() && st.lyrics.track_key != key {
                st.lyrics.track_key = key;
                st.lyrics.lines.clear();
                st.lyrics.status = LyricsStatus::Loading;
                lyrics::fetch_async(
                    st.hwnd.0 as usize,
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
        }
        lyrics::WM_APP_LYRICS => {
            st.lyrics = lyrics::get_data();
            st.sync_lyrics_timer();
            if st.mode == NotchMode::Collapsed {
                st.set_mode(NotchMode::Collapsed);
            } else {
                st.render();
            }
        }
        audio::WM_APP_VOLUME => st.show_hud(HudKind::Volume, None),
        ocr::WM_APP_TOAST => {
            if let Some(m) = ocr::take_toast() {
                st.show_hud(HudKind::Toast, Some(m));
            }
        }
        ai::WM_APP_AI_RESULT => {
            st.ask_loading = false;
            if let Some(res) = ai::take_result() {
                st.ask_answer = res;
            }
            st.render();
        }
        calc::WM_APP_RATES => {
            if st.mode == NotchMode::Expanded && st.tab == Tab::Ask {
                st.render();
            }
        }
        updater::WM_APP_UPDATE_READY => {
            if let Some(info) = updater::get_pending() {
                if st.mode != NotchMode::Expanded {
                    st.show_hud(
                        HudKind::UpdateReady,
                        Some(format!("Update v{}", info.version)),
                    );
                }
            }
        }
        _ => {}
    }
}
