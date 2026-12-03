use std::sync::Mutex;
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};

pub const WM_APP_LYRICS: u32 = 0x8006;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LyricsStatus {
    Idle,
    Loading,
    Ready,
    NotFound,
}

#[derive(Clone, Debug)]
pub struct LyricsData {
    pub track_key: String,
    pub lines: Vec<(u64, String)>,
    pub status: LyricsStatus,
    pub is_synced: bool,
}

impl Default for LyricsData {
    fn default() -> Self {
        Self {
            track_key: String::new(),
            lines: Vec::new(),
            status: LyricsStatus::Idle,
            is_synced: false,
        }
    }
}

static LYRICS: Mutex<LyricsData> = Mutex::new(LyricsData {
    track_key: String::new(),
    lines: Vec::new(),
    status: LyricsStatus::Idle,
    is_synced: false,
});

static CACHE: Mutex<Vec<(String, Vec<(u64, String)>, bool)>> = Mutex::new(Vec::new());

pub fn get_data() -> LyricsData {
    LYRICS.lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn make_track_key(title: &str, artist: &str) -> String {
    format!("{}|{}", title.trim(), artist.trim())
}

pub fn fetch_async(hwnd_raw: usize, title: String, artist: String) {
    let key = make_track_key(&title, &artist);
    if key == "|" {
        return;
    }
    if let Ok(cache) = CACHE.lock() {
        if let Some((_, lines, is_synced)) = cache.iter().find(|(k, _, _)| k == &key) {
            if let Ok(mut g) = LYRICS.lock() {
                g.track_key = key;
                g.lines = lines.clone();
                g.is_synced = *is_synced;
                g.status = if lines.is_empty() {
                    LyricsStatus::NotFound
                } else {
                    LyricsStatus::Ready
                };
            }
            crate::sys::notify_ui(hwnd_raw, WM_APP_LYRICS);
            return;
        }
    }

    if let Ok(mut g) = LYRICS.lock() {
        if g.track_key == key && g.status != LyricsStatus::Idle {
            return;
        }
        g.track_key = key.clone();
        g.lines.clear();
        g.is_synced = false;
        g.status = LyricsStatus::Loading;
    }

    std::thread::spawn(move || {
        let (lines, is_synced) = fetch_from_lrclib(&title, &artist);
        if let Ok(mut cache) = CACHE.lock() {
            if cache.len() >= 16 {
                cache.remove(0);
            }
            cache.push((key.clone(), lines.clone(), is_synced));
        }
        if let Ok(mut g) = LYRICS.lock() {
            if g.track_key != key {
                return;
            }
            if lines.is_empty() {
                g.status = LyricsStatus::NotFound;
            } else {
                g.lines = lines;
                g.is_synced = is_synced;
                g.status = LyricsStatus::Ready;
            }
        }
        crate::sys::notify_ui(hwnd_raw, WM_APP_LYRICS);
    });
}

pub fn current_line_index(lines: &[(u64, String)], pos_ms: u64) -> Option<usize> {
    if lines.is_empty() {
        return None;
    }
    let idx = lines.partition_point(|(ts, _)| *ts <= pos_ms);
    if idx == 0 {
        None
    } else {
        Some(idx - 1)
    }
}

pub fn parse_lrc(lrc: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for raw_line in lrc.lines() {
        let mut s = raw_line.trim();
        let mut timestamps = Vec::new();
        while s.starts_with('[') {
            if let Some(end) = s.find(']') {
                let tag = &s[1..end];
                if let Some(ms) = parse_lrc_tag(tag) {
                    timestamps.push(ms);
                }
                s = s[end + 1..].trim_start();
            } else {
                break;
            }
        }
        let text = s.trim();
        if !timestamps.is_empty() && !text.is_empty() {
            for ts in timestamps {
                out.push((ts, text.to_string()));
            }
        }
    }
    out.sort_by_key(|(ts, _)| *ts);
    out
}

fn parse_lrc_tag(tag: &str) -> Option<u64> {
    let (mm_str, rest) = tag.split_once(':')?;
    let mm: u64 = mm_str.trim().parse().ok()?;
    let (ss_str, frac_str) = match rest.split_once('.') {
        Some((a, b)) => (a, b),
        None => (rest, "0"),
    };
    let ss: u64 = ss_str.trim().parse().ok()?;
    let frac_trim = frac_str.trim();
    let ms = match frac_trim.len() {
        0 => 0,
        1 => frac_trim.parse::<u64>().ok()? * 100,
        2 => frac_trim.parse::<u64>().ok()? * 10,
        _ => frac_trim[..3].parse::<u64>().ok()?,
    };
    Some(mm * 60_000 + ss * 1_000 + ms)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn parse_plain(plain: &str) -> Vec<(u64, String)> {
    plain
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .enumerate()
        .map(|(i, l)| (i as u64, l.to_string()))
        .collect()
}

fn fetch_from_lrclib(title: &str, artist: &str) -> (Vec<(u64, String)>, bool) {
    let path1 = format!(
        "/api/get?track_name={}&artist_name={}",
        url_encode(title),
        url_encode(artist)
    );
    let mut plain_fallback = Vec::new();
    if let Some(body) = http_get("lrclib.net", &path1) {
        if let Some(lrc) = extract_json_str(&body, "\"syncedLyrics\"") {
            let parsed = parse_lrc(&lrc);
            if !parsed.is_empty() {
                return (parsed, true);
            }
        }
        if let Some(plain) = extract_json_str(&body, "\"plainLyrics\"") {
            plain_fallback = parse_plain(&plain);
        }
    }
    let query = if artist.trim().is_empty() {
        title.to_string()
    } else {
        format!("{} {}", artist, title)
    };
    let path2 = format!("/api/search?q={}", url_encode(&query));
    if let Some(body) = http_get("lrclib.net", &path2) {
        if let Some(lrc) = extract_json_str(&body, "\"syncedLyrics\"") {
            let parsed = parse_lrc(&lrc);
            if !parsed.is_empty() {
                return (parsed, true);
            }
        }
        if plain_fallback.is_empty() {
            if let Some(plain) = extract_json_str(&body, "\"plainLyrics\"") {
                plain_fallback = parse_plain(&plain);
            }
        }
    }
    (plain_fallback, false)
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn http_get(host: &str, path: &str) -> Option<String> {
    let agent = to_wide(concat!("Notchi/", env!("CARGO_PKG_VERSION")));
    let whost = to_wide(host);
    let wverb = to_wide("GET");
    let wpath = to_wide(path);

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
        let _ = WinHttpSetTimeouts(req, 4000, 4000, 6000, 8000);
        let ok = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        if !ok {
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
        Some(String::from_utf8_lossy(&resp).into_owned())
    }
}

#[cfg(unix)]
fn http_get(host: &str, path: &str) -> Option<String> {
    let url = format!("https://{host}{path}");
    let bytes = crate::sys::unix_http_request("GET", &url, &[], None, 8).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn extract_json_str(s: &str, key: &str) -> Option<String> {
    let kidx = s.find(key)?;
    let rest = &s[kidx + key.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after[1..].chars();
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
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(code) = u16::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_and_finds_current_line() {
        let lrc = "[00:12.34] First line\n[00:15.500] Second line\n[00:20.00]\n";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], (12340, "First line".to_string()));
        assert_eq!(parsed[1], (15500, "Second line".to_string()));
        assert_eq!(current_line_index(&parsed, 5000), None);
        assert_eq!(current_line_index(&parsed, 12340), Some(0));
        assert_eq!(current_line_index(&parsed, 16000), Some(1));
    }

    #[test]
    fn extracts_synced_lyrics_json() {
        let json = r#"{"id":1,"syncedLyrics":"[00:01.00] Hello\n[00:05.00] World"}"#;
        let s = extract_json_str(json, "\"syncedLyrics\"").unwrap();
        assert_eq!(parse_lrc(&s).len(), 2);
    }
}
