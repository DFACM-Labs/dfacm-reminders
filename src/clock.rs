//! UTC seconds on disk, local civil time in the interface. Win32 supplies time zone rules.
use std::{
    ptr::null,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::*,
};
const EPOCH: i64 = 11_644_473_600;
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn encode(s: &SYSTEMTIME) -> Option<i64> {
    unsafe {
        let mut ft = std::mem::zeroed::<FILETIME>();
        if SystemTimeToFileTime(s, &mut ft) == 0 {
            return None;
        }
        Some(
            (((u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)) / 10_000_000)
                as i64
                - EPOCH,
        )
    }
}
fn utc(t: i64) -> Option<SYSTEMTIME> {
    unsafe {
        let n = u64::try_from(t.checked_add(EPOCH)?)
            .ok()?
            .checked_mul(10_000_000)?;
        let ft = FILETIME {
            dwLowDateTime: n as u32,
            dwHighDateTime: (n >> 32) as u32,
        };
        let mut s = std::mem::zeroed::<SYSTEMTIME>();
        (FileTimeToSystemTime(&ft, &mut s) != 0).then_some(s)
    }
}
fn local(t: i64) -> Option<SYSTEMTIME> {
    unsafe {
        let s = utc(t)?;
        let mut v = std::mem::zeroed::<SYSTEMTIME>();
        (SystemTimeToTzSpecificLocalTimeEx(null(), &s, &mut v) != 0).then_some(v)
    }
}
fn digits(p: &str) -> Option<u16> {
    if !p.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    p.parse().ok()
}
fn parts(s: &str) -> Option<SYSTEMTIME> {
    if !s.is_ascii()
        || s.len() < 16
        || &s[4..5] != "-"
        || &s[7..8] != "-"
        || !matches!(&s[10..11], "T" | " ")
        || &s[13..14] != ":"
    {
        return None;
    }
    let d = SYSTEMTIME {
        wYear: digits(&s[..4])?,
        wMonth: digits(&s[5..7])?,
        wDay: digits(&s[8..10])?,
        wHour: digits(&s[11..13])?,
        wMinute: digits(&s[14..16])?,
        wSecond: 0,
        wMilliseconds: 0,
        wDayOfWeek: 0,
    };
    encode(&d)?;
    Some(d)
}
pub fn iso(s: &str) -> Option<i64> {
    let mut d = parts(s)?;
    if s.len() < 20 || &s[16..17] != ":" {
        return None;
    }
    d.wSecond = digits(&s[17..19])?;
    let rest = &s[19..];
    let zone = if let Some(frac) = rest.strip_prefix('.') {
        let tail = frac.trim_start_matches(|ch: char| ch.is_ascii_digit());
        if tail.len() == frac.len() {
            return None;
        }
        tail
    } else {
        rest
    };
    let offset = if zone == "Z" {
        0
    } else {
        if zone.len() != 6 || &zone[3..4] != ":" || !matches!(&zone[0..1], "+" | "-") {
            return None;
        }
        let h = digits(&zone[1..3])?;
        let m = digits(&zone[4..])?;
        if h > 23 || m > 59 {
            return None;
        }
        i64::from(h * 60 + m) * 60 * if zone.starts_with('-') { -1 } else { 1 }
    };
    Some(encode(&d)? - offset)
}
pub fn parse_input(input: &str, base: i64) -> Option<i64> {
    let mut s = input.trim().replace('：', ":");
    if s.len() == 4 && s.as_bytes().get(1) == Some(&b':') {
        s.insert(0, '0');
    }
    let raw = if s.len() == 5 {
        format!("{} {}", input_string(base).get(..10)?, s)
    } else {
        s.clone()
    };
    if raw.len() != 16 {
        return None;
    }
    let mut d = parts(&raw)?;
    if s.len() == 5 && encode(&d)? <= encode(&local(base)?)? {
        d = utc(encode(&d)? + 86400)?;
    }
    let mut result = unsafe { std::mem::zeroed::<SYSTEMTIME>() };
    if unsafe { TzSpecificLocalTimeToSystemTimeEx(null(), &d, &mut result) } == 0 {
        return None;
    }
    let instant = encode(&result)?;
    if encode(&local(instant)?)? != encode(&d)? || instant <= base {
        return None;
    }
    Some(instant)
}
pub fn input_string(t: i64) -> String {
    local(t).map_or_else(String::new, |s| {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute
        )
    })
}
pub fn label(t: i64, now: i64) -> String {
    let (Some(s), Some(d)) = (local(t), local(now)) else {
        return "时间无效".into();
    };
    let time = format!("{:02}:{:02}", s.wHour, s.wMinute);
    if (s.wYear, s.wMonth, s.wDay) == (d.wYear, d.wMonth, d.wDay) {
        time
    } else if s.wYear == d.wYear {
        format!("{}/{} {time}", s.wMonth, s.wDay)
    } else {
        format!("{:02}/{}/{} {time}", s.wYear % 100, s.wMonth, s.wDay)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_offsets() {
        let a = iso("2026-12-26T22:35:00+08:00").unwrap();
        assert_eq!(Some(a), iso("2026-12-26T14:35:00.000Z"));
        assert_eq!(Some(a), iso("2026-12-26T09:35:00-05:00"));
    }
    #[test]
    fn reject_bad_times() {
        for s in [
            "中文日期",
            "2026-02-29T22:00:00Z",
            "2026-12-31T00:00:00+08:92",
            "2026-01-01T02:10:00",
            "2026-01-01T25:10:00Z",
        ] {
            assert_eq!(iso(s), None);
        }
    }
    #[test]
    fn short_hour_and_full_width_colon() {
        let base = iso("2026-12-26T15:00:00Z").unwrap();
        let expected = parse_input("09:08", base).unwrap();
        assert_eq!(parse_input("9：08", base), Some(expected));
        assert_eq!(parse_input("25:70", base), None);
    }
    #[test]
    fn local_round_trip() {
        let a = iso("2026-12-26T15:00:00Z").unwrap();
        assert_eq!(parse_input(&input_string(a + 3600), a), Some(a + 3600));
        assert_eq!(parse_input(&input_string(a - 3600), a), None);
        assert_eq!(parse_input(&input_string(a)[11..], a), Some(a + 86400));
    }
}
