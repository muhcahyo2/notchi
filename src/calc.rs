use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_APP_RATES: u32 = 0x8009;

static RATES: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);
static RATES_LOADING: Mutex<bool> = Mutex::new(false);

pub enum EvalOutcome {
    Ready(String),
    NeedRates,
}

#[cfg(test)]
pub fn eval(input: &str) -> Option<String> {
    match eval_ext(input, 0) {
        Some(EvalOutcome::Ready(s)) => Some(s),
        _ => None,
    }
}

pub fn parse_quick_timer(input: &str) -> Option<(u32, String)> {
    let t = input.trim();
    let lower = t.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("/timer ") {
        r.trim()
    } else if let Some(r) = lower.strip_prefix("timer ") {
        r.trim()
    } else if let Some(r) = lower.strip_prefix("remind ") {
        r.trim()
    } else {
        return None;
    };
    let mut parts = rest.splitn(2, char::is_whitespace);
    let dur_tok = parts.next()?.trim();
    let label = parts.next().unwrap_or("Timer").trim();
    let label = if label.is_empty() { "Timer" } else { label };
    let (num_s, mult) = if let Some(n) = dur_tok.strip_suffix('s') {
        (n, 1u32)
    } else if let Some(n) = dur_tok.strip_suffix('m') {
        (n, 60u32)
    } else if let Some(n) = dur_tok.strip_suffix('h') {
        (n, 3600u32)
    } else {
        (dur_tok, 60u32)
    };
    let val: u32 = num_s.parse().ok()?;
    if val == 0 {
        return None;
    }
    Some(((val.saturating_mul(mult)).min(86_400), label.to_string()))
}

pub fn eval_utility(input: &str) -> Option<String> {
    let t = input.trim();
    let lower = t.to_ascii_lowercase();
    if lower == "/uuid" {
        return Some(gen_uuid_v4());
    }
    if lower == "/pass" {
        return Some(gen_password(16));
    }
    if let Some(arg) = lower.strip_prefix("/pass ") {
        let len = arg.trim().parse::<usize>().ok()?.clamp(8, 64);
        return Some(gen_password(len));
    }
    if lower == "/date" {
        return Some(current_date_info());
    }
    if let Some(arg) = lower.strip_prefix("/days ") {
        let (y, m, d) = local_ymd();
        return days_between_ymd(y, m, d, arg.trim());
    }
    if let Some(arg) = t.strip_prefix("/upper ").or_else(|| t.strip_prefix("/UPPER ")) {
        return Some(arg.to_uppercase());
    }
    if let Some(arg) = t.strip_prefix("/lower ").or_else(|| t.strip_prefix("/LOWER ")) {
        return Some(arg.to_lowercase());
    }
    if let Some(arg) = t.strip_prefix("/title ").or_else(|| t.strip_prefix("/TITLE ")) {
        return Some(to_title_case(arg));
    }
    if let Some(arg) = t.strip_prefix("/b64d ").or_else(|| t.strip_prefix("/B64D ")) {
        return base64_decode(arg.trim()).and_then(|b| String::from_utf8(b).ok());
    }
    if let Some(arg) = t.strip_prefix("/b64 ").or_else(|| t.strip_prefix("/B64 ")) {
        return Some(base64_encode(arg.as_bytes()));
    }
    if lower == "/time" {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        return Some(format!("{} ({} UTC)", secs, format_unix_utc(secs)));
    }
    if let Some(arg) = lower.strip_prefix("/time ") {
        let raw = arg.trim().parse::<i64>().ok()?;
        let secs = if raw.abs() >= 10_000_000_000 {
            raw / 1000
        } else {
            raw
        };
        return Some(format!("{} UTC", format_unix_utc(secs)));
    }
    if let Some(arg) = t.strip_prefix("/len ").or_else(|| t.strip_prefix("/LEN ")) {
        let chars = arg.chars().count();
        let words = arg.split_whitespace().count();
        let bytes = arg.len();
        return Some(format!("{} chars | {} words | {} bytes", chars, words, bytes));
    }
    None
}

pub fn eval_utility_preview(input: &str) -> Option<String> {
    let t = input.trim();
    let lower = t.to_ascii_lowercase();
    if lower == "/uuid" || lower == "/pass" || lower.starts_with("/pass ") {
        return Some("Press Enter to generate & copy".to_string());
    }
    eval_utility(input)
}

pub fn parse_duration_mins(arg: &str) -> Option<u32> {
    let s = arg.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let (num_s, mult) = if let Some(n) = s.strip_suffix('h') {
        (n.trim(), 60u32)
    } else if let Some(n) = s.strip_suffix('m') {
        (n.trim(), 1u32)
    } else {
        (s.as_str(), 1u32)
    };
    let v: u32 = num_s.parse().ok()?;
    if v == 0 {
        return None;
    }
    Some(v.saturating_mul(mult).clamp(1, 1440))
}

pub fn parse_web_action(input: &str) -> Option<(String, String)> {
    let t = input.trim();
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://")) && !t.contains(' ') {
        return Some(("Open URL".to_string(), t.to_string()));
    }
    if let Some(q) = t.strip_prefix("? ") {
        let q = q.trim();
        if !q.is_empty() {
            return Some((
                "Google Search".to_string(),
                format!("https://www.google.com/search?q={}", percent_encode(q)),
            ));
        }
    }
    if let Some(q) = t.strip_prefix("g ").or_else(|| t.strip_prefix("G ")) {
        let q = q.trim();
        if !q.is_empty() {
            return Some((
                "Google Search".to_string(),
                format!("https://www.google.com/search?q={}", percent_encode(q)),
            ));
        }
    }
    if let Some(q) = t.strip_prefix("yt ").or_else(|| t.strip_prefix("YT ")) {
        let q = q.trim();
        if !q.is_empty() {
            return Some((
                "YouTube Search".to_string(),
                format!(
                    "https://www.youtube.com/results?search_query={}",
                    percent_encode(q)
                ),
            ));
        }
    }
    None
}

pub fn suggest_commands(input: &str) -> Option<String> {
    let t = input.trim();
    if !t.starts_with('/') {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    const CMDS: &[(&str, &str)] = &[
        ("/ocr", "Screen OCR snip"),
        ("/shot", "Screenshot snip (copy + Shelf)"),
        ("/pick", "Color Picker (#HEX)"),
        ("/pin", "Pin active window on top"),
        ("/awake [30m]", "Keep Awake (Caffeine)"),
        ("/pass [16]", "Generate strong password"),
        ("/timer 10m", "Quick countdown timer"),
        ("/pomo 25", "Start Pomodoro focus"),
        ("/water", "Log water intake"),
        ("/mic", "Toggle microphone mute"),
        ("/audio", "Switch audio output"),
        ("/dnd", "Toggle Do Not Disturb"),
        ("/lock", "Lock Windows PC"),
        ("/date", "Today's date & day of year"),
        ("/days YYYY-MM-DD", "Days until/since date"),
        ("/uuid", "Generate UUID v4"),
        ("/b64 <txt>", "Base64 encode (/b64d decode)"),
        ("/time [unix]", "Unix timestamp <-> UTC"),
        ("/len <txt>", "Count chars, words, bytes"),
        ("/upper /lower /title", "Convert text case"),
        ("/clear", "Clear Shelf & Clipboard"),
        ("/settings", "Open Settings"),
        ("/key <KEY>", "Set Gemini API key"),
    ];
    let show_all = lower == "/" || lower == "/help" || lower == "/?";
    let tok = lower.split_whitespace().next().unwrap_or("/");
    let mut lines = Vec::new();
    for &(cmd, desc) in CMDS {
        if show_all || cmd.starts_with(tok) {
            lines.push(format!("{}: {}", cmd, desc));
            if lines.len() >= 6 {
                break;
            }
        }
    }
    if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n"))
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn to_title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut new_word = true;
    for ch in s.chars() {
        if ch.is_whitespace() {
            new_word = true;
            out.push(ch);
        } else if new_word {
            for uc in ch.to_uppercase() {
                out.push(uc);
            }
            new_word = false;
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

fn random_bytes(buf: &mut [u8]) {
    let ok = unsafe {
        windows::Win32::Security::Cryptography::BCryptGenRandom(
            None,
            buf,
            windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
        .is_ok()
    };
    if !ok {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, byte) in buf.iter_mut().enumerate() {
            *byte = ((nanos >> ((i % 16) * 8)) as u8).wrapping_add((i as u8).wrapping_mul(37));
        }
    }
}

fn gen_password(len: usize) -> String {
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const DIGIT: &[u8] = b"23456789";
    const SYM: &[u8] = b"!@#$%^&*-_+";
    const ALL: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_+";

    let len = len.clamp(8, 64);
    let mut rnd = vec![0u8; len * 2];
    random_bytes(&mut rnd);

    let mut chars = Vec::with_capacity(len);
    chars.push(UPPER[rnd[0] as usize % UPPER.len()] as char);
    chars.push(LOWER[rnd[1] as usize % LOWER.len()] as char);
    chars.push(DIGIT[rnd[2] as usize % DIGIT.len()] as char);
    chars.push(SYM[rnd[3] as usize % SYM.len()] as char);
    for i in 4..len {
        chars.push(ALL[rnd[i] as usize % ALL.len()] as char);
    }
    for i in (1..len).rev() {
        let j = rnd[len + i] as usize % (i + 1);
        chars.swap(i, j);
    }
    chars.into_iter().collect()
}

fn local_ymd() -> (i32, u32, u32) {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        (st.wYear as i32, st.wMonth as u32, st.wDay as u32)
    }
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn current_date_info() -> String {
    let (y, m, d) = local_ymd();
    let days = days_from_civil(y, m, d);
    let jan1 = days_from_civil(y, 1, 1);
    let doy = days - jan1 + 1;
    let wd_idx = (days + 4).rem_euclid(7) as usize;
    const WDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    format!("{}, {:04}-{:02}-{:02} (Day {})", WDAYS[wd_idx], y, m, d, doy)
}

pub fn days_between_ymd(from_y: i32, from_m: u32, from_d: u32, to_str: &str) -> Option<String> {
    let mut parts = to_str.trim().split('-');
    let ty: i32 = parts.next()?.parse().ok()?;
    let tm: u32 = parts.next()?.parse().ok()?;
    let td: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&tm) || !(1..=31).contains(&td) {
        return None;
    }
    let d1 = days_from_civil(from_y, from_m, from_d);
    let d2 = days_from_civil(ty, tm, td);
    let diff = d2 - d1;
    Some(if diff == 0 {
        "Today!".to_string()
    } else if diff == 1 {
        "1 day left".to_string()
    } else if diff > 1 {
        format!("{} days left", diff)
    } else if diff == -1 {
        "1 day ago".to_string()
    } else {
        format!("{} days ago", -diff)
    })
}

fn gen_uuid_v4() -> String {
    let mut b = [0u8; 16];
    let ok = unsafe {
        windows::Win32::Security::Cryptography::BCryptGenRandom(
            None,
            &mut b,
            windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
        .is_ok()
    };
    if !ok {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, byte) in b.iter_mut().enumerate() {
            *byte = ((nanos >> ((i % 16) * 8)) as u8).wrapping_add(i as u8 * 37);
        }
    }
    b[6] = (b[6] & 0x0F) | 0x40;
    b[8] = (b[8] & 0x3F) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn base64_encode(input: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TBL[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks(4) {
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        let v2 = if p2 { 0 } else { val(chunk[2])? };
        let v3 = if p3 { 0 } else { val(chunk[3])? };
        let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((n >> 16) & 0xFF) as u8);
        if !p2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !p3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

fn format_unix_utc(secs: i64) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let yr = y + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", yr, m, d, hh, mm, ss)
}

fn strip_thousand_commas(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    for (i, &b) in bytes.iter().enumerate() {
        if b == b','
            && i > 0
            && i + 1 < bytes.len()
            && bytes[i - 1].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
        {
            continue;
        }
        out.push(b as char);
    }
    out
}

fn eval_hex_color(s: &str) -> Option<String> {
    let hex = s.strip_prefix('#')?;
    let (r, g, b) = if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
        (r, g, b)
    } else if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        (r, g, b)
    } else {
        return None;
    };
    let rf = r as f64 / 255.0;
    let gf = g as f64 / 255.0;
    let bf = b as f64 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    let (h, sat) = if (max - min).abs() < 1e-9 {
        (0.0, 0.0)
    } else {
        let d = max - min;
        let s_val = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h_val = if (max - rf).abs() < 1e-9 {
            (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
        } else if (max - gf).abs() < 1e-9 {
            (bf - rf) / d + 2.0
        } else {
            (rf - gf) / d + 4.0
        };
        h_val /= 6.0;
        (h_val * 360.0, s_val * 100.0)
    };
    Some(format!(
        "rgb({}, {}, {}) | hsl({}, {}%, {}%)",
        r,
        g,
        b,
        h.round() as i32,
        sat.round() as i32,
        (l * 100.0).round() as i32
    ))
}

pub fn eval_ext(input: &str, hwnd_raw: usize) -> Option<EvalOutcome> {
    let raw_trimmed = input.trim();
    if raw_trimmed.is_empty() {
        return None;
    }
    if let Some(hex_info) = eval_hex_color(raw_trimmed) {
        return Some(EvalOutcome::Ready(hex_info));
    }

    let cleaned = strip_thousand_commas(raw_trimmed);
    let trimmed = cleaned.trim();
    let lower = trimmed.to_ascii_lowercase();

    // 1) "X% of Y"
    if let Some(idx) = lower.find("% of ") {
        let lhs = trimmed[..idx].trim().parse::<f64>().ok()?;
        let rhs = trimmed[idx + 5..].trim().parse::<f64>().ok()?;
        return format_num((lhs / 100.0) * rhs).map(EvalOutcome::Ready);
    }

    // 2) "X% off Y" (discount)
    if let Some(idx) = lower.find("% off ") {
        let pct = trimmed[..idx].trim().parse::<f64>().ok()?;
        let price = trimmed[idx + 6..].trim().parse::<f64>().ok()?;
        let save = (pct / 100.0) * price;
        let final_p = price - save;
        let f_str = format_num(final_p)?;
        let s_str = format_num(save)?;
        return Some(EvalOutcome::Ready(format!("{} (save {})", f_str, s_str)));
    }

    // 2b) "X% tip Y"
    if let Some(idx) = lower.find("% tip ") {
        let pct = trimmed[..idx].trim().parse::<f64>().ok()?;
        let bill = trimmed[idx + 6..].trim().parse::<f64>().ok()?;
        let tip = (pct / 100.0) * bill;
        let total = bill + tip;
        let t_str = format_num(total)?;
        let tip_str = format_num(tip)?;
        return Some(EvalOutcome::Ready(format!("{} (tip {})", t_str, tip_str)));
    }

    // 2c) "split <total> / <people>" or "split <total> <people>"
    if let Some(rest) = lower.strip_prefix("split ") {
        let rest = rest.trim();
        let (a, b) = if let Some((l, r)) = rest.split_once('/') {
            (l.trim(), r.trim())
        } else {
            let mut parts = rest.split_whitespace();
            (parts.next()?, parts.next()?)
        };
        let total = a.parse::<f64>().ok()?;
        let people = b.parse::<f64>().ok()?;
        if people > 0.0 {
            let each = format_num(total / people)?;
            return Some(EvalOutcome::Ready(format!("{} each", each)));
        }
        return None;
    }

    // 3) Unit or Currency conversion: "<num> <from> to/in <to>" or "<num><from> to <to>"
    if let Some(res) = eval_conversion(&lower, hwnd_raw) {
        return res;
    }

    // 4) Standard math expression
    if !trimmed
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')'))
    {
        return None;
    }
    let tokens = tokenize(trimmed)?;
    if tokens.len() <= 1 {
        return None;
    }
    let mut p = Parser {
        tokens: &tokens,
        pos: 0,
    };
    let val = p.parse_expr()?;
    if p.pos != tokens.len() || !val.is_finite() {
        return None;
    }
    format_num(val).map(EvalOutcome::Ready)
}

fn eval_conversion(lower: &str, hwnd_raw: usize) -> Option<Option<EvalOutcome>> {
    let (lhs_raw, rhs_raw) = if let Some((a, b)) = lower.split_once(" to ") {
        (a.trim(), b.trim())
    } else if let Some((a, b)) = lower.split_once(" in ") {
        (a.trim(), b.trim())
    } else {
        return None;
    };
    if lhs_raw.is_empty() || rhs_raw.is_empty() || rhs_raw.contains(' ') {
        return None;
    }

    // Split numeric prefix and unit suffix in lhs_raw
    let split_at = lhs_raw
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-' && c != '+')
        .unwrap_or(lhs_raw.len());
    let num_str = lhs_raw[..split_at].trim();
    let from_unit = lhs_raw[split_at..].trim();
    if num_str.is_empty() || from_unit.is_empty() {
        return None;
    }
    let val: f64 = num_str.parse().ok()?;

    if let Some(out) = convert_unit(val, from_unit, rhs_raw) {
        return Some(Some(EvalOutcome::Ready(out)));
    }

    // Currency check (3-letter ISO codes)
    let fc = from_unit.to_ascii_uppercase();
    let tc = rhs_raw.to_ascii_uppercase();
    if fc.len() == 3
        && tc.len() == 3
        && fc.chars().all(|c| c.is_ascii_alphabetic())
        && tc.chars().all(|c| c.is_ascii_alphabetic())
    {
        if let Ok(guard) = RATES.lock() {
            if let Some(map) = guard.as_ref() {
                if let (Some(&rf), Some(&rt)) = (map.get(&fc), map.get(&tc)) {
                    let converted = (val / rf) * rt;
                    let formatted = if tc == "IDR" || tc == "JPY" || tc == "KRW" || tc == "VND" {
                        format_thousands(converted.round() as i64)
                    } else {
                        format!("{:.2}", converted)
                    };
                    return Some(Some(EvalOutcome::Ready(format!("{} {}", formatted, tc))));
                }
                return Some(None);
            }
        }
        if hwnd_raw != 0 {
            fetch_rates_async(hwnd_raw);
            return Some(Some(EvalOutcome::NeedRates));
        }
    }
    None
}

fn format_thousands(n: i64) -> String {
    let neg = n < 0;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        out.push('-');
    }
    out.chars().rev().collect()
}

fn convert_unit(val: f64, from: &str, to: &str) -> Option<String> {
    // Temperature
    let temp = match (from, to) {
        ("c" | "celsius", "f" | "fahrenheit") => Some((val * 9.0 / 5.0 + 32.0, "°F")),
        ("f" | "fahrenheit", "c" | "celsius") => Some(((val - 32.0) * 5.0 / 9.0, "°C")),
        ("c" | "celsius", "k" | "kelvin") => Some((val + 273.15, "K")),
        ("k" | "kelvin", "c" | "celsius") => Some((val - 273.15, "°C")),
        ("f" | "fahrenheit", "k" | "kelvin") => Some(((val - 32.0) * 5.0 / 9.0 + 273.15, "K")),
        ("k" | "kelvin", "f" | "fahrenheit") => Some(((val - 273.15) * 9.0 / 5.0 + 32.0, "°F")),
        _ => None,
    };
    if let Some((v, sym)) = temp {
        return format_num(v).map(|s| format!("{} {}", s, sym));
    }

    // Length (base: meter)
    let len_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "mm" => Some((0.001, "mm")),
            "cm" => Some((0.01, "cm")),
            "m" | "meter" | "meters" => Some((1.0, "m")),
            "km" => Some((1000.0, "km")),
            "in" | "inch" | "inches" => Some((0.0254, "in")),
            "ft" | "foot" | "feet" => Some((0.3048, "ft")),
            "yd" | "yard" | "yards" => Some((0.9144, "yd")),
            "mi" | "mile" | "miles" => Some((1609.344, "mi")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (len_factor(from), len_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Weight (base: gram)
    let wt_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "mg" => Some((0.001, "mg")),
            "g" | "gram" | "grams" => Some((1.0, "g")),
            "kg" => Some((1000.0, "kg")),
            "oz" => Some((28.349523125, "oz")),
            "lb" | "lbs" => Some((453.59237, "lbs")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (wt_factor(from), wt_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Data (base: byte, 1024-step)
    let data_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "b" | "byte" | "bytes" => Some((1.0, "B")),
            "kb" => Some((1024.0, "KB")),
            "mb" => Some((1024.0 * 1024.0, "MB")),
            "gb" => Some((1024.0 * 1024.0 * 1024.0, "GB")),
            "tb" => Some((1024.0 * 1024.0 * 1024.0 * 1024.0, "TB")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (data_factor(from), data_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Time (base: second)
    let time_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "s" | "sec" | "secs" => Some((1.0, "s")),
            "min" | "mins" => Some((60.0, "min")),
            "h" | "hr" | "hrs" | "hour" | "hours" => Some((3600.0, "h")),
            "d" | "day" | "days" => Some((86400.0, "d")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (time_factor(from), time_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Volume (base: ml)
    let vol_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "ml" => Some((1.0, "ml")),
            "l" | "liter" | "liters" => Some((1000.0, "L")),
            "tsp" => Some((4.92892, "tsp")),
            "tbsp" => Some((14.7868, "tbsp")),
            "cup" | "cups" => Some((240.0, "cups")),
            "floz" => Some((29.5735, "fl oz")),
            "gal" | "gallon" | "gallons" => Some((3785.41, "gal")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (vol_factor(from), vol_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Speed (base: m/s)
    let spd_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "ms" | "m/s" => Some((1.0, "m/s")),
            "kmh" | "kph" => Some((1.0 / 3.6, "km/h")),
            "mph" => Some((0.44704, "mph")),
            "knot" | "knots" => Some((0.514444, "knots")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (spd_factor(from), spd_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    // Area (base: m2)
    let area_factor = |u: &str| -> Option<(f64, &'static str)> {
        match u {
            "cm2" => Some((0.0001, "cm²")),
            "m2" | "sqm" => Some((1.0, "m²")),
            "km2" | "sqkm" => Some((1_000_000.0, "km²")),
            "ft2" | "sqft" => Some((0.092903, "ft²")),
            "ha" | "hectare" | "hectares" => Some((10_000.0, "ha")),
            "acre" | "acres" => Some((4046.86, "acres")),
            _ => None,
        }
    };
    if let (Some((f1, _)), Some((f2, sym))) = (area_factor(from), area_factor(to)) {
        return format_num(val * f1 / f2).map(|s| format!("{} {}", s, sym));
    }

    None
}

fn fetch_rates_async(hwnd_raw: usize) {
    if let Ok(mut loading) = RATES_LOADING.lock() {
        if *loading {
            return;
        }
        *loading = true;
    }
    std::thread::spawn(move || {
        if let Some(body) = http_get_rates() {
            if let Some(map) = parse_rates_json(&body) {
                if let Ok(mut g) = RATES.lock() {
                    *g = Some(map);
                }
            }
        }
        if let Ok(mut loading) = RATES_LOADING.lock() {
            *loading = false;
        }
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_RATES, None, None);
        }
    });
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn http_get_rates() -> Option<String> {
    let agent = to_wide(concat!("Notchi/", env!("CARGO_PKG_VERSION")));
    let host = to_wide("open.er-api.com");
    let verb = to_wide("GET");
    let path = to_wide("/v6/latest/USD");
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
        let conn = WinHttpConnect(session, PCWSTR(host.as_ptr()), 443, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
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
            return None;
        }
        let _ = WinHttpSetTimeouts(req, 5000, 5000, 8000, 10000);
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

pub fn parse_rates_json(json: &str) -> Option<HashMap<String, f64>> {
    let idx = json.find("\"rates\"")?;
    let brace = json[idx..].find('{')?;
    let rest = &json[idx + brace + 1..];
    let end = rest.find('}')?;
    let body = &rest[..end];
    let mut map = HashMap::new();
    for pair in body.split(',') {
        if let Some((k, v)) = pair.split_once(':') {
            let code = k.trim().trim_matches('"').to_ascii_uppercase();
            if let Ok(rate) = v.trim().parse::<f64>() {
                map.insert(code, rate);
            }
        }
    }
    if map.is_empty() {
        None
    } else {
        Some(map)
    }
}

fn format_num(v: f64) -> Option<String> {
    if !v.is_finite() {
        return None;
    }
    let rounded = v.round();
    if (v - rounded).abs() < 1e-9 && rounded.abs() < 1e15 {
        return Some(format!("{}", rounded as i64));
    }
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    Some(s.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Pow,
    LParen,
    RParen,
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_digit() || b == b'.' {
            let start = i;
            let mut seen_dot = b == b'.';
            i += 1;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num: f64 = s[start..i].parse().ok()?;
            out.push(Tok::Num(num));
            continue;
        }
        let tok = match b {
            b'+' => Tok::Plus,
            b'-' => Tok::Minus,
            b'*' | b'x' | b'X' => Tok::Mul,
            b'/' => Tok::Div,
            b'%' => Tok::Mod,
            b'^' => Tok::Pow,
            b'(' => Tok::LParen,
            b')' => Tok::RParen,
            _ => return None,
        };
        out.push(tok);
        i += 1;
    }
    Some(out)
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<Tok> {
        self.tokens.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut val = self.parse_term()?;
        while let Some(t) = self.peek() {
            match t {
                Tok::Plus => {
                    self.pos += 1;
                    val += self.parse_term()?;
                }
                Tok::Minus => {
                    self.pos += 1;
                    val -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(val)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut val = self.parse_power()?;
        while let Some(t) = self.peek() {
            match t {
                Tok::Mul => {
                    self.pos += 1;
                    val *= self.parse_power()?;
                }
                Tok::Div => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    val /= rhs;
                }
                Tok::Mod => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs == 0.0 {
                        return None;
                    }
                    val %= rhs;
                }
                _ => break,
            }
        }
        Some(val)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Pow)) {
            self.pos += 1;
            let exp = self.parse_power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Minus) => {
                self.pos += 1;
                Some(-self.parse_unary()?)
            }
            Some(Tok::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.peek()? {
            Tok::Num(n) => {
                self.pos += 1;
                Some(n)
            }
            Tok::LParen => {
                self.pos += 1;
                let v = self.parse_expr()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return None;
                }
                self.pos += 1;
                Some(v)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_ops_and_precedence() {
        assert_eq!(eval("2 + 3 * 4"), Some("14".into()));
        assert_eq!(eval("(2 + 3) * 4"), Some("20".into()));
        assert_eq!(eval("2 ^ 3 ^ 2"), Some("512".into()));
        assert_eq!(eval("10 / 4"), Some("2.5".into()));
        assert_eq!(eval("-3 + 7"), Some("4".into()));
        assert_eq!(eval("15% of 200"), Some("30".into()));
        assert_eq!(eval("20% off 1000"), Some("800 (save 200)".into()));
    }

    #[test]
    fn unit_conversions() {
        assert_eq!(eval("100 c to f"), Some("212 °F".into()));
        assert_eq!(eval("10 km to m"), Some("10000 m".into()));
        assert_eq!(eval("1 gb to mb"), Some("1024 MB".into()));
        assert_eq!(eval("2 kg to g"), Some("2000 g".into()));
        assert_eq!(eval("2.5 h to min"), Some("150 min".into()));
    }

    #[test]
    fn quick_timer_parsing() {
        assert_eq!(parse_quick_timer("timer 10m"), Some((600, "Timer".into())));
        assert_eq!(
            parse_quick_timer("/timer 45s stretch"),
            Some((45, "stretch".into()))
        );
        assert_eq!(
            parse_quick_timer("remind 1h meeting"),
            Some((3600, "meeting".into()))
        );
        assert_eq!(parse_quick_timer("hello"), None);
    }

    #[test]
    fn parses_rates_and_rejects_non_math() {
        let sample = r#"{"result":"success","rates":{"USD":1,"IDR":16000,"EUR":0.92}}"#;
        let m = parse_rates_json(sample).unwrap();
        assert_eq!(m.get("IDR"), Some(&16000.0));
        assert_eq!(eval("hello world"), None);
        assert_eq!(eval("42"), None);
        assert_eq!(eval("1 / 0"), None);
    }

    #[test]
    fn offline_ask_utilities() {
        let u = eval_utility("/uuid").unwrap();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert_eq!(eval_utility("/b64 hello").as_deref(), Some("aGVsbG8="));
        assert_eq!(eval_utility("/b64d aGVsbG8=").as_deref(), Some("hello"));
        assert_eq!(eval_utility("/time 0").as_deref(), Some("1970-01-01 00:00:00 UTC"));
        assert_eq!(
            eval_utility("/len hello world").as_deref(),
            Some("11 chars | 2 words | 11 bytes")
        );
    }

    #[test]
    fn v1_everyday_ask_utilities() {
        assert_eq!(eval("1,000 + 2,500"), Some("3500".into()));
        assert_eq!(eval("20% off 1,500,000"), Some("1200000 (save 300000)".into()));
        assert_eq!(eval("15% tip 200"), Some("230 (tip 30)".into()));
        assert_eq!(eval("split 150000 / 3"), Some("50000 each".into()));
        assert_eq!(eval("split 100 4"), Some("25 each".into()));
        assert_eq!(
            eval("#38BDF8"),
            Some("rgb(56, 189, 248) | hsl(198, 93%, 60%)".into())
        );

        assert_eq!(eval("1 l to ml"), Some("1000 ml".into()));
        assert_eq!(eval("100 kmh to mph"), Some("62.1371 mph".into()));
        assert_eq!(eval("2 ha to m2"), Some("20000 m²".into()));

        let pw = eval_utility("/pass 20").unwrap();
        assert_eq!(pw.len(), 20);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.chars().any(|c| "!@#$%^&*-_+".contains(c)));

        assert_eq!(days_between_ymd(2026, 12, 2, "2026-12-31").as_deref(), Some("29 days left"));
        assert_eq!(days_between_ymd(2026, 12, 2, "2026-12-02").as_deref(), Some("Today!"));
        assert_eq!(days_between_ymd(2026, 12, 2, "2026-11-27").as_deref(), Some("5 days ago"));

        assert_eq!(eval_utility("/upper hello").as_deref(), Some("HELLO"));
        assert_eq!(eval_utility("/lower HeLLo").as_deref(), Some("hello"));
        assert_eq!(eval_utility("/title hello world").as_deref(), Some("Hello World"));

        assert_eq!(
            parse_web_action("? rust lang"),
            Some(("Google Search".into(), "https://www.google.com/search?q=rust+lang".into()))
        );
        assert_eq!(
            parse_web_action("yt lofi beats"),
            Some(("YouTube Search".into(), "https://www.youtube.com/results?search_query=lofi+beats".into()))
        );
        assert_eq!(
            parse_web_action("https://github.com/muhcahyo2/notchi"),
            Some(("Open URL".into(), "https://github.com/muhcahyo2/notchi".into()))
        );

        assert!(suggest_commands("/").unwrap().contains("/ocr"));
        assert!(suggest_commands("/pa").unwrap().contains("/pass"));
        assert_eq!(parse_duration_mins("30m"), Some(30));
        assert_eq!(parse_duration_mins("2h"), Some(120));
    }
}
