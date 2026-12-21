//! Numbers, dates and addresses as the Services Executive writes them.
//!
//! Network and processor numbers are decimal in groups of three digits
//! joined by hyphens, never fewer than two groups: network 105 is
//! `0-105`, 8056 is `8-056`, processor 2852132141 is `2-852-132-141`.
//! A host address is `network.processor.socket` in that form.  Dates are
//! `6-Apr-87 14:01:51`.

use crate::time::DateTime;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut groups: Vec<String> = Vec::new();
    let mut end = digits.len();
    while end > 3 {
        groups.push(digits[end - 3..end].to_string());
        end -= 3;
    }
    groups.push(digits[..end].to_string());
    if groups.len() == 1 {
        groups[0] = format!("{n:03}");
        groups.push("0".into());
    }
    groups.reverse();
    groups.join("-")
}

/// A number typed as `8-056`, `8056`, or hexadecimal with an `H`
/// (`1F80H`), as the Executive takes them.
pub fn parse_number(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(h) = s.strip_suffix(['h', 'H']) {
        return u64::from_str_radix(h, 16).ok();
    }
    let groups: Vec<&str> = s.split('-').collect();
    if groups.iter().any(|g| g.is_empty() || !g.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    if groups.len() > 1 && groups[1..].iter().any(|g| g.len() != 3) {
        return None;
    }
    groups.concat().parse().ok()
}

/// A network address as the Formatting Print Service takes one:
/// `network.host.`, each number decimal (in groups of three digits joined
/// by hyphens, or not), octal with a `B` or hexadecimal with an `H`, the
/// final period optional (Print Service 10.0, Changing the Target Print
/// Service).
pub fn parse_address(text: &str) -> Option<(u32, [u8; 6])> {
    let t = text.trim();
    let t = t.strip_suffix('.').unwrap_or(t);
    let (net, host) = t.split_once('.')?;
    let number = |p: &str| -> Option<u64> {
        let p = p.trim();
        if let Some(h) = p.strip_suffix(['h', 'H']) {
            // A hexadecimal number starts with a numeral.
            return if h.starts_with(|c: char| c.is_ascii_digit()) { u64::from_str_radix(h.trim(), 16).ok() } else { None };
        }
        if let Some(d) = p.strip_suffix(['d', 'D']) {
            return d.trim().parse().ok();
        }
        if let Some(o) = p.strip_suffix(['b', 'B']) {
            return u64::from_str_radix(o.trim(), 8).ok();
        }
        let groups: Vec<&str> = p.split('-').collect();
        if groups.iter().any(|g| g.is_empty() || g.len() > 3 && groups.len() > 1 || !g.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        groups.iter().try_fold(0u64, |n, g| n.checked_mul(1000)?.checked_add(g.parse().ok()?))
    };
    let net = u32::try_from(number(net)?).ok()?;
    let host = number(host)?;
    if host >> 48 != 0 {
        return None;
    }
    let b = host.to_be_bytes();
    Some((net, [b[2], b[3], b[4], b[5], b[6], b[7]]))
}

pub fn processor(b: [u8; 6]) -> String {
    number(b.iter().fold(0u64, |n, &x| n << 8 | u64::from(x)))
}

pub fn host_address(net: u32, host: [u8; 6], socket: u16) -> String {
    format!("{}.{}.{}", number(u64::from(net)), processor(host), number(u64::from(socket)))
}

/// `6-Apr-87 14:01:51`.
pub fn date(t: DateTime) -> String {
    format!("{}-{}-{:02} {:02}:{:02}:{:02}", t.day, MONTHS[t.month as usize - 1], t.year.rem_euclid(100), t.hour, t.minute, t.second)
}

/// A moment as [`date`] writes it, in the server's local time.
pub fn local_date(unix: i64) -> String {
    date(DateTime::from_unix(unix + crate::time::host_utc_offset()))
}

/// A line of the server log, as Show Server Log and drongo's own output
/// show it, without its time.  Machines on the network word some messages,
/// so control characters (line ends, terminal escapes) become spaces: an
/// event is always one line.
pub fn event(source: &str, message: &str) -> String {
    let text: String = format!("{source}: {message}").chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.trim_end().to_string()
}

/// A line of the server log with its time.
pub fn log_line(unix: i64, source: &str, message: &str) -> String {
    format!("{}  {}", local_date(unix), event(source, message))
}

const FULL_MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// `December 5, 1984 13:23:11`, as file listings show a file's date.
pub fn long_date(t: DateTime) -> String {
    format!("{} {}, {} {:02}:{:02}:{:02}", FULL_MONTHS[t.month as usize - 1], t.day, t.year, t.hour, t.minute, t.second)
}

/// A file listing's line: the name, then its date in a column.
pub fn file_line(name: &str, unix: i64) -> String {
    let t = DateTime::from_unix(unix + crate::time::host_utc_offset());
    format!("{name:<32}{}", long_date(t))
}

/// A length of time: `hh:mm:ss`, after the days if any.
pub fn duration(seconds: i64) -> String {
    let s = seconds.max(0);
    let (d, h, m, x) = (s / 86_400, s / 3600 % 24, s / 60 % 60, s % 60);
    match d {
        0 => format!("{h:02}:{m:02}:{x:02}"),
        1 => format!("1 day {h:02}:{m:02}:{x:02}"),
        _ => format!("{d} days {h:02}:{m:02}:{x:02}"),
    }
}

/// Show Time's line: the time, and its zone as an offset from GMT.
pub fn show_time(t: DateTime, offset_seconds: i64) -> String {
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let m = offset_seconds.unsigned_abs() / 60;
    format!("{}   (offset from GMT: {} {} hours {} minutes)", date(t), sign, m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_in_hyphenated_groups_of_three_as_the_manuals_show() {
        assert_eq!(number(105), "0-105");
        assert_eq!(number(35), "0-035");
        assert_eq!(number(8056), "8-056");
        assert_eq!(number(2_852_132_141), "2-852-132-141");
        assert_eq!(host_address(35, [0, 0, 0xa8, 0x18, 0x34, 0x5e], 15), "0-035.2-820-158-558.0-015");
    }

    #[test]
    fn typed_numbers_are_read_in_any_of_the_executive_forms() {
        assert_eq!(parse_number("0-105"), Some(105));
        assert_eq!(parse_number("2-852-132-141"), Some(2_852_132_141));
        assert_eq!(parse_number("1F80H"), Some(0x1f80));
        assert_eq!(parse_number("12-34"), None);
        assert_eq!(parse_number("x"), None);
    }

    #[test]
    fn dates_are_day_month_year_and_show_time_gives_the_zone() {
        let t = DateTime::new(1987, 4, 6, 14, 1, 51);
        assert_eq!(date(t), "6-Apr-87 14:01:51");
        assert_eq!(duration(3 * 86_400 + 4 * 3600 + 5 * 60 + 6), "3 days 04:05:06");
        assert_eq!(duration(59), "00:00:59");
        assert_eq!(show_time(t, -8 * 3600), "6-Apr-87 14:01:51   (offset from GMT: - 8 hours 0 minutes)");
    }
}
