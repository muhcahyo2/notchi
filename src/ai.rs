use std::sync::Mutex;
#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};

pub const WM_APP_AI_RESULT: u32 = 0x8004;

static AI_RESULT: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Debug)]
pub struct AiRequest {
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub prompt: String,
}

pub fn take_result() -> Option<String> {
    AI_RESULT.lock().ok().and_then(|mut g| g.take())
}

pub fn default_model_for(provider: &str) -> &'static str {
    match provider {
        "openai" => "gpt-4o-mini",
        "groq" => "llama-3.3-70b-versatile",
        "openrouter" => "google/gemini-2.0-flash-001",
        "ollama" => "llama3.2",
        _ => "gemini-2.5-flash",
    }
}

pub fn default_endpoint_for(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1/chat/completions",
        "groq" => "https://api.groq.com/openai/v1/chat/completions",
        "openrouter" => "https://openrouter.ai/api/v1/chat/completions",
        "ollama" => "http://127.0.0.1:11434/v1/chat/completions",
        _ => "",
    }
}

pub fn provider_requires_key(provider: &str) -> bool {
    provider != "ollama"
}

pub fn ask_async(hwnd_raw: usize, req: AiRequest) {
    std::thread::spawn(move || {
        let res = match call_provider(&req) {
            Ok(txt) => txt,
            Err(e) => format!("Error: {}", e),
        };
        if let Ok(mut g) = AI_RESULT.lock() {
            *g = Some(res);
        }
        crate::sys::notify_ui(hwnd_raw, WM_APP_AI_RESULT);
    });
}

#[cfg(windows)]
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

pub fn parse_http_url(url: &str) -> Option<(bool, String, u16, String)> {
    let trimmed = url.trim();
    let (is_https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return None;
    }
    let (host, port) = if let Some((h, p_str)) = authority.rsplit_once(':') {
        if let Ok(p) = p_str.parse::<u16>() {
            (h.to_string(), p)
        } else {
            (authority.to_string(), if is_https { 443 } else { 80 })
        }
    } else {
        (authority.to_string(), if is_https { 443 } else { 80 })
    };
    Some((is_https, host, port, path.to_string()))
}

fn call_provider(req: &AiRequest) -> Result<String, String> {
    let provider = req.provider.trim().to_ascii_lowercase();
    let model = if req.model.trim().is_empty() {
        default_model_for(&provider).to_string()
    } else {
        req.model.trim().to_string()
    };

    if provider == "gemini" || provider.is_empty() {
        let body = format!(
            "{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}}]}}]}}",
            escape_json(&req.prompt)
        );
        let path = format!(
            "/v1beta/models/{}:generateContent?key={}",
            model,
            req.api_key.trim()
        );
        let text = post_json(
            true,
            "generativelanguage.googleapis.com",
            443,
            &path,
            "Content-Type: application/json\r\n",
            &body,
        )?;
        extract_gemini_text(&text).ok_or_else(|| {
            extract_json_string_after(&text, "\"message\"")
                .unwrap_or_else(|| "Unexpected Gemini response".into())
        })
    } else {
        let endpoint = if req.base_url.trim().is_empty() {
            default_endpoint_for(&provider).to_string()
        } else {
            req.base_url.trim().to_string()
        };
        let (is_https, host, port, path) =
            parse_http_url(&endpoint).ok_or_else(|| "Invalid AI endpoint URL".to_string())?;
        let body = format!(
            "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
            escape_json(&model),
            escape_json(&req.prompt)
        );
        let mut headers = String::from("Content-Type: application/json\r\n");
        let key = req.api_key.trim();
        if !key.is_empty() {
            headers.push_str(&format!("Authorization: Bearer {}\r\n", key));
        }
        if provider == "openrouter" {
            headers.push_str("HTTP-Referer: https://github.com/muhcahyo2/notchi\r\nX-Title: Notchi\r\n");
        }
        let text = post_json(is_https, &host, port, &path, &headers, &body)?;
        extract_openai_text(&text).ok_or_else(|| {
            extract_json_string_after(&text, "\"message\"")
                .unwrap_or_else(|| "Unexpected AI response".into())
        })
    }
}

#[cfg(windows)]
fn post_json(
    is_https: bool,
    host: &str,
    port: u16,
    path: &str,
    headers_str: &str,
    body: &str,
) -> Result<String, String> {
    let agent = to_wide(concat!("Notchi/", env!("CARGO_PKG_VERSION")));
    let whost = to_wide(host);
    let verb = to_wide("POST");
    let wpath = to_wide(path);
    let headers = to_wide(headers_str);
    let flags = if is_https {
        WINHTTP_FLAG_SECURE
    } else {
        windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
    };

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
        let conn = WinHttpConnect(session, PCWSTR(whost.as_ptr()), port, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wpath.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }

        let _ = WinHttpSetTimeouts(req, 5000, 5000, 10000, 20000);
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

        Ok(String::from_utf8_lossy(&resp).into_owned())
    }
}

#[cfg(unix)]
fn post_json(
    is_https: bool,
    host: &str,
    port: u16,
    path: &str,
    headers_str: &str,
    body: &str,
) -> Result<String, String> {
    let scheme = if is_https { "https" } else { "http" };
    let url = format!("{scheme}://{host}:{port}{path}");
    let mut hdrs = Vec::new();
    for line in headers_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            hdrs.push((k.trim(), v.trim()));
        }
    }
    let bytes = crate::sys::unix_http_request("POST", &url, &hdrs, Some(body.as_bytes()), 20)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn extract_gemini_text(json: &str) -> Option<String> {
    let idx = json.find("\"candidates\"")?;
    extract_json_string_after(&json[idx..], "\"text\"")
}

pub fn extract_openai_text(json: &str) -> Option<String> {
    let idx = json.find("\"choices\"")?;
    let msg_idx = json[idx..].find("\"message\"")?;
    extract_json_string_after(&json[idx + msg_idx..], "\"content\"")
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
    use super::*;

    #[test]
    fn parses_gemini_response() {
        let sample = r#"{"candidates":[{"content":{"parts":[{"text":"Hello \"World\"!\nLine 2 \u0041"}]}}]}"#;
        assert_eq!(
            extract_gemini_text(sample),
            Some("Hello \"World\"!\nLine 2 A".to_string())
        );
    }

    #[test]
    fn parses_openai_response() {
        let sample = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"Rust is fast."}}]}"#;
        assert_eq!(extract_openai_text(sample), Some("Rust is fast.".to_string()));
    }

    #[test]
    fn parses_http_and_https_urls() {
        assert_eq!(
            parse_http_url("http://127.0.0.1:11434/v1/chat/completions"),
            Some((false, "127.0.0.1".to_string(), 11434, "/v1/chat/completions".to_string()))
        );
        assert_eq!(
            parse_http_url("https://api.openai.com/v1/chat/completions"),
            Some((true, "api.openai.com".to_string(), 443, "/v1/chat/completions".to_string()))
        );
    }

    #[test]
    fn provider_defaults_and_key_rules() {
        assert_eq!(default_model_for("gemini"), "gemini-2.5-flash");
        assert_eq!(default_model_for("ollama"), "llama3.2");
        assert!(!provider_requires_key("ollama"));
        assert!(provider_requires_key("openai"));
    }
}
