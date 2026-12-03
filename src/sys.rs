//! Zero-crate cross-platform OS primitives (Win32 on Windows, `libc` on Unix).

#[cfg(unix)]
use std::sync::{Mutex, OnceLock};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(windows)]
pub use windows::Win32::Foundation::{HWND, RECT};
#[cfg(windows)]
pub use windows::Win32::Graphics::Gdi::HMONITOR;
#[cfg(windows)]
pub use windows::Win32::UI::WindowsAndMessaging::HICON;

#[cfg(unix)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HWND(pub *mut core::ffi::c_void);
#[cfg(unix)]
unsafe impl Send for HWND {}
#[cfg(unix)]
unsafe impl Sync for HWND {}

#[cfg(unix)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HMONITOR(pub *mut core::ffi::c_void);

#[cfg(unix)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HICON(pub *mut core::ffi::c_void);

#[cfg(unix)]
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub fn notify_ui(hwnd_raw: usize, msg: u32) {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            HWND(hwnd_raw as *mut _),
            msg,
            None,
            None,
        );
    }
    #[cfg(unix)]
    {
        let _ = hwnd_raw;
        unix_push_event(msg);
    }
}

pub fn random_bytes(buf: &mut [u8]) -> bool {
    #[cfg(windows)]
    unsafe {
        windows::Win32::Security::Cryptography::BCryptGenRandom(
            None,
            buf,
            windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
        .is_ok()
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            return f.read_exact(buf).is_ok();
        }
        false
    }
}

pub fn trim_memory() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
    #[cfg(target_os = "linux")]
    unsafe {
        libc::malloc_trim(0);
    }
}

pub fn chime() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION;
        let _ = MessageBeep(MB_ICONINFORMATION);
    }
    #[cfg(unix)]
    {
        let _ = std::io::Write::write_all(&mut std::io::stdout(), b"\x07");
    }
}

pub fn set_keep_awake(enable: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        let flags = if enable {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        let _ = SetThreadExecutionState(flags);
    }
    #[cfg(unix)]
    {
        let _ = enable;
    }
}

pub fn lock_workstation() {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::System::Shutdown::LockWorkStation();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("loginctl")
            .arg("lock-session")
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pmset")
            .arg("displaysleepnow")
            .spawn();
    }
}

pub fn set_timer(hwnd: HWND, id: usize, ms: u32) {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(hwnd, id, ms, None);
    }
    #[cfg(unix)]
    {
        let _ = hwnd;
        unix_set_timer(id, ms);
    }
}

pub fn kill_timer(hwnd: HWND, id: usize) {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, id);
    }
    #[cfg(unix)]
    {
        let _ = hwnd;
        unix_kill_timer(id);
    }
}

pub fn destroy_window(hwnd: HWND) {
    #[cfg(windows)]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
    }
    #[cfg(unix)]
    {
        let _ = hwnd;
        unix_push_event(0xFFFF_FFFF);
    }
}

#[cfg(unix)]
pub fn unix_http_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout_secs: u32,
) -> Result<Vec<u8>, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut cmd = Command::new("curl");
    cmd.arg("-sS")
        .arg("-L")
        .arg("--fail-with-body")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("-X")
        .arg(method)
        .arg("-A")
        .arg("Notchi/1.1");
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{}: {}", k, v));
    }
    if body.is_some() {
        cmd.arg("--data-binary").arg("@-");
        cmd.stdin(Stdio::piped());
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.arg(url);

    let mut child = cmd.spawn().map_err(|e| format!("curl spawn failed: {}", e))?;
    if let Some(b) = body {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b);
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl wait failed: {}", e))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let body_txt = String::from_utf8_lossy(&out.stdout);
        Err(if !err.trim().is_empty() {
            err.trim().to_string()
        } else {
            format!("HTTP request failed: {}", body_txt.trim())
        })
    }
}

// --- Unix self-pipe wakeup & lightweight timer wheel (0 crates, 0% idle CPU) ---

#[cfg(unix)]
struct UnixTimer {
    id: usize,
    interval: Duration,
    next_fire: Instant,
}

#[cfg(unix)]
static WAKE_PIPE: OnceLock<(i32, i32)> = OnceLock::new();
#[cfg(unix)]
static TIMERS: Mutex<Vec<UnixTimer>> = Mutex::new(Vec::new());

#[cfg(unix)]
fn ensure_pipe() -> (i32, i32) {
    *WAKE_PIPE.get_or_init(|| unsafe {
        let mut fds = [0i32; 2];
        if libc::pipe(fds.as_mut_ptr()) == 0 {
            for &fd in &fds {
                let flags = libc::fcntl(fd, libc::F_GETFL);
                let _ = libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
                let fd_flags = libc::fcntl(fd, libc::F_GETFD);
                let _ = libc::fcntl(fd, libc::F_SETFD, fd_flags | libc::FD_CLOEXEC);
            }
            (fds[0], fds[1])
        } else {
            (-1, -1)
        }
    })
}

#[cfg(unix)]
pub fn wake_read_fd() -> i32 {
    ensure_pipe().0
}

#[cfg(unix)]
pub fn unix_push_event(msg: u32) {
    let (_, wfd) = ensure_pipe();
    if wfd >= 0 {
        let bytes = msg.to_ne_bytes();
        unsafe {
            let _ = libc::write(wfd, bytes.as_ptr() as *const _, 4);
        }
    }
}

#[cfg(unix)]
pub fn drain_wake_events() -> Vec<u32> {
    let (rfd, _) = ensure_pipe();
    let mut out = Vec::new();
    if rfd < 0 {
        return out;
    }
    let mut buf = [0u8; 64];
    loop {
        let n = unsafe { libc::read(rfd, buf.as_mut_ptr() as *mut _, buf.len()) };
        if n < 4 {
            break;
        }
        for chunk in buf[..(n as usize & !3)].chunks_exact(4) {
            out.push(u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
    }
    out
}

#[cfg(unix)]
fn unix_set_timer(id: usize, ms: u32) {
    let dur = Duration::from_millis(ms.max(1) as u64);
    let next_fire = Instant::now() + dur;
    if let Ok(mut list) = TIMERS.lock() {
        if let Some(t) = list.iter_mut().find(|t| t.id == id) {
            t.interval = dur;
            t.next_fire = next_fire;
        } else {
            list.push(UnixTimer {
                id,
                interval: dur,
                next_fire,
            });
        }
    }
    unix_push_event(0);
}

#[cfg(unix)]
fn unix_kill_timer(id: usize) {
    if let Ok(mut list) = TIMERS.lock() {
        list.retain(|t| t.id != id);
    }
}

#[cfg(unix)]
pub fn poll_expired_timers() -> Vec<usize> {
    let now = Instant::now();
    let mut fired = Vec::new();
    if let Ok(mut list) = TIMERS.lock() {
        for t in list.iter_mut() {
            if now >= t.next_fire {
                fired.push(t.id);
                t.next_fire = now + t.interval;
            }
        }
    }
    fired
}

#[cfg(unix)]
pub fn next_timer_timeout_ms() -> i32 {
    let now = Instant::now();
    if let Ok(list) = TIMERS.lock() {
        if let Some(earliest) = list.iter().map(|t| t.next_fire).min() {
            if earliest <= now {
                return 0;
            }
            return earliest
                .duration_since(now)
                .as_millis()
                .min(60_000) as i32;
        }
    }
    -1
}
