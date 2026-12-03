use std::time::Instant;

#[derive(Default)]
pub struct NetSampler {
    last_rx: u64,
    last_tx: u64,
    last_at: Option<Instant>,
    pub down_bps: u64,
    pub up_bps: u64,
    #[cfg(windows)]
    buf: Vec<u8>,
}

impl NetSampler {
    pub fn sample(&mut self) -> (u64, u64) {
        #[cfg(windows)]
        let cur = read_total_bytes_win(&mut self.buf);
        #[cfg(not(windows))]
        let cur = read_total_bytes();

        let Some((rx, tx)) = cur else {
            return (self.down_bps, self.up_bps);
        };
        let now = Instant::now();
        if let Some(prev) = self.last_at {
            let dt = now.duration_since(prev).as_secs_f64();
            if dt >= 0.2 {
                #[cfg(windows)]
                let (drx, dtx) = (
                    (rx as u32).wrapping_sub(self.last_rx as u32) as f64,
                    (tx as u32).wrapping_sub(self.last_tx as u32) as f64,
                );
                #[cfg(not(windows))]
                let (drx, dtx) = (
                    rx.saturating_sub(self.last_rx) as f64,
                    tx.saturating_sub(self.last_tx) as f64,
                );
                self.down_bps = (drx / dt).round() as u64;
                self.up_bps = (dtx / dt).round() as u64;
                self.last_rx = rx;
                self.last_tx = tx;
                self.last_at = Some(now);
            }
        } else {
            self.last_rx = rx;
            self.last_tx = tx;
            self.last_at = Some(now);
        }
        (self.down_bps, self.up_bps)
    }

    pub fn reset(&mut self) {
        self.last_at = None;
        self.down_bps = 0;
        self.up_bps = 0;
        #[cfg(windows)]
        {
            self.buf.clear();
            self.buf.shrink_to_fit();
        }
    }
}

/// Format bytes-per-second into a compact human-readable string (`0B`, `42K`, `3.4M`).
/// When `bits` is true, converts to bits/sec (`0b`, `42K`, `3.4M`).
pub fn format_speed(bytes_per_sec: u64, bits: bool) -> String {
    let val = if bits {
        bytes_per_sec.saturating_mul(8) as f64
    } else {
        bytes_per_sec as f64
    };
    let u0 = if bits { "b" } else { "B" };
    let k = if bits { 1000.0 } else { 1024.0 };
    if val < k {
        format!("{:.0}{}", val, u0)
    } else if val < k * k {
        let v = val / k;
        if v >= 10.0 {
            format!("{:.0}K", v)
        } else {
            format!("{:.1}K", v)
        }
    } else if val < k * k * k {
        let v = val / (k * k);
        if v >= 100.0 {
            format!("{:.0}M", v)
        } else {
            format!("{:.1}M", v)
        }
    } else {
        format!("{:.1}G", val / (k * k * k))
    }
}

#[cfg(windows)]
fn read_total_bytes_win(buf: &mut Vec<u8>) -> Option<(u64, u64)> {
    use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::{GetIfTable, MIB_IFTABLE};
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_OPER_STATUS_OPERATIONAL: i32 = 5;

    unsafe {
        if buf.len() < 4096 {
            buf.resize(4096, 0);
        }
        let mut size = buf.len() as u32;
        let mut ret = GetIfTable(Some(buf.as_mut_ptr() as *mut MIB_IFTABLE), &mut size, false);
        if ret == ERROR_INSUFFICIENT_BUFFER.0 {
            buf.resize(size as usize, 0);
            ret = GetIfTable(Some(buf.as_mut_ptr() as *mut MIB_IFTABLE), &mut size, false);
        }
        if ret != NO_ERROR.0 {
            return None;
        }
        let table = &*(buf.as_ptr() as *const MIB_IFTABLE);
        let count = table.dwNumEntries as usize;
        let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
        let mut rx: u32 = 0;
        let mut tx: u32 = 0;
        for row in rows {
            if row.dwType == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            if row.dwOperStatus.0 != IF_OPER_STATUS_OPERATIONAL {
                continue;
            }
            rx = rx.wrapping_add(row.dwInOctets);
            tx = tx.wrapping_add(row.dwOutOctets);
        }
        Some((rx as u64, tx as u64))
    }
}

#[cfg(target_os = "linux")]
fn read_total_bytes() -> Option<(u64, u64)> {
    let content = std::fs::read_to_string("/proc/net/dev").ok()?;
    let mut rx: u64 = 0;
    let mut tx: u64 = 0;
    for line in content.lines().skip(2) {
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        if iface.trim() == "lo" {
            continue;
        }
        let mut cols = rest.split_whitespace();
        let Some(r) = cols.next().and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        let Some(t) = cols.nth(7).and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        rx = rx.saturating_add(r);
        tx = tx.saturating_add(t);
    }
    Some((rx, tx))
}

#[cfg(target_os = "macos")]
fn read_total_bytes() -> Option<(u64, u64)> {
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 || ifap.is_null() {
            return None;
        }
        let mut rx: u64 = 0;
        let mut tx: u64 = 0;
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null()
                && (*ifa.ifa_addr).sa_family as i32 == libc::AF_LINK
                && (ifa.ifa_flags as i32 & libc::IFF_LOOPBACK) == 0
                && !ifa.ifa_data.is_null()
            {
                let data = &*(ifa.ifa_data as *const libc::if_data);
                rx = rx.saturating_add(data.ifi_ibytes as u64);
                tx = tx.saturating_add(data.ifi_obytes as u64);
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
        Some((rx, tx))
    }
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn read_total_bytes() -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_and_bits() {
        assert_eq!(format_speed(0, false), "0B");
        assert_eq!(format_speed(512, false), "512B");
        assert_eq!(format_speed(1536, false), "1.5K");
        assert_eq!(format_speed(250 * 1024, false), "250K");
        assert_eq!(format_speed(3 * 1024 * 1024 + 512 * 1024, false), "3.5M");

        assert_eq!(format_speed(0, true), "0b");
        assert_eq!(format_speed(125_000, true), "1.0M");
        assert_eq!(format_speed(12_500_000, true), "100M");
    }
}
