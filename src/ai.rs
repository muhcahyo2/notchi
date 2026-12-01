use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_APP_AI_RESULT: u32 = 0x8004;

static AI_RESULT: Mutex<Option<String>> = Mutex::new(None);

pub fn take_result() -> Option<String> {
    AI_RESULT.lock().ok().and_then(|mut g| g.take())
}

pub fn ask_gemini_async(hwnd_raw: usize, api_key: String, prompt: String) {
    std::thread::spawn(move || {
        let res = match call_gemini(&api_key, &prompt) {
            Ok(txt) => txt,
            Err(e) => format!("Error: {}", e),
        };
        if let Ok(mut g) = AI_RESULT.lock() {
            *g = Some(res);
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_AI_RESULT, None, None);
        }
    });
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn call_gemini(api_key: &str, prompt: &str) -> Result<String, String> {
    let body = format!(
        "{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}}]}}]}}",
        escape_json(prompt)
    );
    let agent = to_wide(concat!("Notchi/", env!("CARGO_PKG_VERSION")));
    let host = to_wide("generativelanguage.googleapis.com");
    let verb = to_wide("POST");
    let path = to_wide(&format!(
        "/v1beta/models/gemini-2.5-flash:generateContent?key={}",
        api_key.trim()
    ));
    let headers = to_wide("Content-Type: application/json\r\n");

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let conn = WinHttpConnect(session, PCWSTR(host.as_ptr()), 443, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }

        let _ = WinHttpSetTimeouts(req, 5000, 5000, 10000, 15000);
        let body_bytes = body.as_bytes();
        let sent = WinHttpSendRequest(
            req,
            Some(&headers[..headers.len() - 1]),
            Some(body_bytes.as_ptr() as *const _),
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        );
        if sent.is_err() || WinHttpReceiveResponse(req, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("Network request failed".into());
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

        let text = String::from_utf8_lossy(&resp);
        extract_gemini_text(&text).ok_or_else(|| {
            if let Some(msg) = extract_json_string_after(&text, "\"message\"") {
                msg
            } else {
                "Unexpected API response".into()
            }
        })
    }
}

pub fn extract_gemini_text(json: &str) -> Option<String> {
    let idx = json.find("\"candidates\"")?;
    extract_json_string_after(&json[idx..], "\"text\"")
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
    use super::extract_gemini_text;

    #[test]
    fn parses_gemini_response() {
        let sample = r#"{"candidates":[{"content":{"parts":[{"text":"Hello \"World\"!\nLine 2 \u0041"}]}}]}"#;
        assert_eq!(
            extract_gemini_text(sample),
            Some("Hello \"World\"!\nLine 2 A".to_string())
        );
    }
}
