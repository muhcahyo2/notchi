#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
use std::sync::Mutex;
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

pub const WM_APP_UPDATE_READY: u32 = 0x800A;
pub const WM_APP_UPDATE_STATUS: u32 = 0x800C;
const GITHUB_REPO: &str = "muhcahyo2/notchi";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub staged_path: PathBuf,
}

enum CheckOutcome {
    UpToDate,
    Staged(UpdateInfo),
    Failed,
}

static PENDING_UPDATE: Mutex<Option<UpdateInfo>> = Mutex::new(None);
static CHECK_STARTED: Mutex<bool> = Mutex::new(false);
static CHECK_BUSY: Mutex<bool> = Mutex::new(false);
static UPDATE_STATUS: Mutex<Option<String>> = Mutex::new(None);

pub fn get_pending() -> Option<UpdateInfo> {
    PENDING_UPDATE.lock().ok().and_then(|g| g.clone())
}

pub fn get_status() -> Option<String> {
    UPDATE_STATUS.lock().ok().and_then(|g| g.clone())
}

fn set_status(hwnd_raw: usize, msg: String) {
    if let Ok(mut g) = UPDATE_STATUS.lock() {
        *g = Some(msg);
    }
    crate::sys::notify_ui(hwnd_raw, WM_APP_UPDATE_STATUS);
}

pub fn start_check(hwnd_raw: usize) {
    if let Ok(mut started) = CHECK_STARTED.lock() {
        if *started {
            return;
        }
        *started = true;
    }
    std::thread::spawn(move || {
        // Delay briefly so startup UI & media listeners initialize first
        std::thread::sleep(std::time::Duration::from_secs(3));
        if let CheckOutcome::Staged(info) = check_and_stage() {
            if let Ok(mut g) = PENDING_UPDATE.lock() {
                *g = Some(info);
            }
            crate::sys::notify_ui(hwnd_raw, WM_APP_UPDATE_READY);
        }
    });
}

pub fn check_now_async(hwnd_raw: usize) {
    if get_pending().is_some() {
        return;
    }
    if let Ok(mut busy) = CHECK_BUSY.lock() {
        if *busy {
            return;
        }
        *busy = true;
    }
    set_status(hwnd_raw, "Checking for updates...".to_string());
    std::thread::spawn(move || {
        match check_and_stage() {
            CheckOutcome::Staged(info) => {
                let ver = info.version.clone();
                if let Ok(mut g) = PENDING_UPDATE.lock() {
                    *g = Some(info);
                }
                set_status(hwnd_raw, format!("Update v{} ready!", ver));
                crate::sys::notify_ui(hwnd_raw, WM_APP_UPDATE_READY);
            }
            CheckOutcome::UpToDate => {
                set_status(
                    hwnd_raw,
                    format!("Up to date (v{})", env!("CARGO_PKG_VERSION")),
                );
            }
            CheckOutcome::Failed => {
                set_status(hwnd_raw, "Update check failed (offline)".to_string());
            }
        }
        if let Ok(mut busy) = CHECK_BUSY.lock() {
            *busy = false;
        }
    });
}

fn update_dir() -> PathBuf {
    crate::config::config_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("update")
}

fn check_and_stage() -> CheckOutcome {
    let api_url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        GITHUB_REPO
    );
    let Some(body_bytes) = http_get_https(&api_url, Some("Accept: application/vnd.github+json\r\n")) else {
        return CheckOutcome::Failed;
    };
    let json = String::from_utf8_lossy(&body_bytes);

    let Some((tag, exe_url, sha_url)) = parse_latest_release(&json) else {
        return CheckOutcome::Failed;
    };
    if !is_newer_version(env!("CARGO_PKG_VERSION"), &tag) {
        return CheckOutcome::UpToDate;
    }

    let Some(exe_bytes) = http_get_https(&exe_url, None) else {
        return CheckOutcome::Failed;
    };
    if exe_bytes.len() < 100_000 || &exe_bytes[..2] != b"MZ" {
        return CheckOutcome::Failed;
    }

    if let Some(s_url) = sha_url {
        let Some(sha_bytes) = http_get_https(&s_url, None) else {
            return CheckOutcome::Failed;
        };
        let sha_text = String::from_utf8_lossy(&sha_bytes);
        let Some(expected) = parse_sha256_for(&sha_text, "notchi.exe") else {
            return CheckOutcome::Failed;
        };
        let Some(actual) = sha256_hex(&exe_bytes) else {
            return CheckOutcome::Failed;
        };
        if !actual.eq_ignore_ascii_case(&expected) {
            return CheckOutcome::Failed;
        }
    }

    let dir = update_dir();
    let _ = std::fs::create_dir_all(&dir);
    let staged_path = dir.join("notchi.exe.staging");
    if std::fs::write(&staged_path, &exe_bytes).is_err() {
        return CheckOutcome::Failed;
    }

    let clean_ver = tag.trim().trim_start_matches(['v', 'V']).to_string();
    CheckOutcome::Staged(UpdateInfo {
        version: clean_ver,
        staged_path,
    })
}

/// Applies the staged update after this process exits, optionally relaunching Notchi.
#[cfg(not(windows))]
pub fn apply_staged_update(_relaunch: bool) -> bool {
    false
}

/// Applies the staged update after this process exits, optionally relaunching Notchi.
#[cfg(windows)]
pub fn apply_staged_update(relaunch: bool) -> bool {
    let info = match PENDING_UPDATE.lock().ok().and_then(|mut g| g.take()) {
        Some(i) => i,
        None => return false,
    };
    if !info.staged_path.exists() {
        return false;
    }
    let Ok(cur_exe) = std::env::current_exe() else {
        return false;
    };
    let dir = update_dir();
    let _ = std::fs::create_dir_all(&dir);
    let script_path = dir.join("apply_update.cmd");

    let staged_s = info.staged_path.to_string_lossy().replace('"', "");
    let target_s = cur_exe.to_string_lossy().replace('"', "");
    let relaunch_line = if relaunch {
        format!("start \"\" \"{}\"\r\n", target_s)
    } else {
        String::new()
    };

    let script = format!(
        "@echo off\r\n\
         set \"SRC={staged_s}\"\r\n\
         set \"DST={target_s}\"\r\n\
         for /L %%i in (1,1,20) do (\r\n\
           move /Y \"%SRC%\" \"%DST%\" >nul 2>&1\r\n\
           if not exist \"%SRC%\" goto :done\r\n\
           ping -n 2 127.0.0.1 >nul\r\n\
         )\r\n\
         :done\r\n\
         {relaunch_line}\
         del \"%~f0\" >nul 2>&1\r\n"
    );

    if std::fs::write(&script_path, script).is_err() {
        return false;
    }
    Command::new("cmd.exe")
        .args(["/C", &script_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let maj = parts.next()?.parse::<u32>().ok()?;
    let min = parts.next()?.parse::<u32>().ok()?;
    let pat = parts.next()?.parse::<u32>().ok()?;
    Some((maj, min, pat))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn parse_latest_release(json: &str) -> Option<(String, String, Option<String>)> {
    let tag = extract_json_string_after(json, "\"tag_name\"")?;
    let assets_idx = json.find("\"assets\"")?;
    let assets_slice = &json[assets_idx..];

    let exe_url = find_asset_url(assets_slice, "notchi.exe")?;
    let sha_url = find_asset_url(assets_slice, "checksums.sha256");
    Some((tag, exe_url, sha_url))
}

fn find_asset_url(assets_json: &str, target_name: &str) -> Option<String> {
    let mut pos = 0usize;
    let needle = format!("\"name\":\"{}\"", target_name);
    let needle_spaced = format!("\"name\": \"{}\"", target_name);
    while let Some(rel) = assets_json[pos..]
        .find(&needle)
        .or_else(|| assets_json[pos..].find(&needle_spaced))
    {
        let start = pos + rel;
        let window_end = (start + 2048).min(assets_json.len());
        if let Some(url) =
            extract_json_string_after(&assets_json[start..window_end], "\"browser_download_url\"")
        {
            return Some(url);
        }
        pos = start + 6;
    }
    None
}

pub fn parse_sha256_for(text: &str, filename: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name.eq_ignore_ascii_case(filename)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn extract_json_string_after(s: &str, key: &str) -> Option<String> {
    let kidx = s.find(key)?;
    let rest = &s[kidx + key.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after_colon[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

fn sha256_hex(data: &[u8]) -> Option<String> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (st, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *st = st.wrapping_add(add);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{:08x}", word));
    }
    Some(out)
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn split_https_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    match rest.find('/') {
        Some(idx) => Some((&rest[..idx], &rest[idx..])),
        None => Some((rest, "/")),
    }
}

#[cfg(windows)]
fn http_get_https(url: &str, extra_headers: Option<&str>) -> Option<Vec<u8>> {
    let (host, path) = split_https_url(url)?;
    let agent = to_wide(concat!("Notchi/", env!("CARGO_PKG_VERSION")));
    let whost = to_wide(host);
    let wverb = to_wide("GET");
    let wpath = to_wide(path);
    let wheaders = extra_headers.map(to_wide);

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return None;
        }
        let conn = WinHttpConnect(session, PCWSTR(whost.as_ptr()), 443, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
        }
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(wverb.as_ptr()),
            PCWSTR(wpath.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let _ = WinHttpSetTimeouts(req, 5000, 5000, 10000, 30000);
        let hdr_slice = wheaders.as_ref().map(|h| &h[..h.len() - 1]);
        let ok = WinHttpSendRequest(req, hdr_slice, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        if !ok {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .is_err()
            || status != 200
        {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let mut resp = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            if resp.len() + avail as usize > 20 * 1024 * 1024 {
                resp.clear();
                break;
            }
            let mut buf = vec![0u8; avail as usize];
            let mut read = 0u32;
            if WinHttpReadData(req, buf.as_mut_ptr() as *mut _, avail, &mut read).is_err()
                || read == 0
            {
                break;
            }
            resp.extend_from_slice(&buf[..read as usize]);
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);
        if resp.is_empty() {
            None
        } else {
            Some(resp)
        }
    }
}

#[cfg(unix)]
fn http_get_https(url: &str, extra_headers: Option<&str>) -> Option<Vec<u8>> {
    let mut hdrs = Vec::new();
    if let Some(raw) = extra_headers {
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once(':') {
                hdrs.push((k.trim(), v.trim()));
            }
        }
    }
    crate::sys::unix_http_request("GET", url, &hdrs, None, 30).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.7.20", "v0.7.21"));
        assert!(is_newer_version("0.7.20", "0.8.0"));
        assert!(is_newer_version("0.8.0", "v1.0.0"));
        assert!(!is_newer_version("1.0.0", "v1.0.0"));
        assert!(!is_newer_version("0.7.20", "v0.7.20"));
        assert!(!is_newer_version("0.7.20", "v0.7.19"));
    }

    #[test]
    fn parses_github_release_and_checksums() {
        let json = r#"{
            "tag_name": "v0.7.21",
            "assets": [
                {"name": "notchi-v0.7.21-windows-x64.zip", "browser_download_url": "https://github.com/muhcahyo2/notchi/releases/download/v0.7.21/notchi.zip"},
                {"name": "notchi.exe", "browser_download_url": "https://github.com/muhcahyo2/notchi/releases/download/v0.7.21/notchi.exe"},
                {"name": "checksums.sha256", "browser_download_url": "https://github.com/muhcahyo2/notchi/releases/download/v0.7.21/checksums.sha256"}
            ]
        }"#;
        let (tag, exe, sha) = parse_latest_release(json).unwrap();
        assert_eq!(tag, "v0.7.21");
        assert!(exe.ends_with("/notchi.exe"));
        assert!(sha.unwrap().ends_with("/checksums.sha256"));

        let sums = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  notchi.exe\n";
        assert_eq!(
            parse_sha256_for(sums, "notchi.exe"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string())
        );
    }

    #[test]
    fn sha256_hashes_known_input() {
        assert_eq!(
            sha256_hex(b"abc"),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_string())
        );
    }
}
