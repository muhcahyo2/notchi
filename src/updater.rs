use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE,
    BCRYPT_SHA256_ALGORITHM,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_APP_UPDATE_READY: u32 = 0x800A;
pub const WM_APP_UPDATE_STATUS: u32 = 0x800C;
const GITHUB_REPO: &str = "muhcahyo2/notchi";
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
    unsafe {
        let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_UPDATE_STATUS, None, None);
    }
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
            unsafe {
                let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_UPDATE_READY, None, None);
            }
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
                unsafe {
                    let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_UPDATE_READY, None, None);
                }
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
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Notchi").join("update")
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
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, None, Default::default())
            .is_err()
        {
            return None;
        }
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let ok_create =
            BCryptCreateHash(alg, &mut hash, None, None, 0).is_ok();
        let mut digest = [0u8; 32];
        let ok_finish = ok_create
            && BCryptHashData(hash, data, 0).is_ok()
            && BCryptFinishHash(hash, &mut digest, 0).is_ok();
        if !hash.0.is_null() {
            let _ = BCryptDestroyHash(hash);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        if !ok_finish {
            return None;
        }
        let mut out = String::with_capacity(64);
        for b in digest {
            out.push_str(&format!("{:02x}", b));
        }
        Some(out)
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn split_https_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    match rest.find('/') {
        Some(idx) => Some((&rest[..idx], &rest[idx..])),
        None => Some((rest, "/")),
    }
}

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
