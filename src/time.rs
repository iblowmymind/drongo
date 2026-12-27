//! Calendar time on the host: dates and times without a time zone, the
//! host's offset from UTC, and signed calendar offsets that move a clock.
//! Shared by the servers' time service and the emulator's configuration.

/// A signed calendar offset: years and months move the date by calendar
/// (a day past the month's end becomes its last day), the rest by time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockOffset {
    pub years: i64,
    pub months: i64,
    pub days: i64,
    pub hours: i64,
    pub minutes: i64,
    pub seconds: i64,
}

impl ClockOffset {
    /// 28 years back: the same weekdays and leap years, before 2000 (what
    /// Darkstar calls Y2K compensation).
    pub const Y2K: ClockOffset = ClockOffset { years: -28, months: 0, days: 0, hours: 0, minutes: 0, seconds: 0 };

    pub fn is_zero(&self) -> bool {
        *self == ClockOffset::default()
    }

    pub fn apply(&self, unix: i64) -> i64 {
        let d = DateTime::from_unix(unix);
        let m = d.year as i64 * 12 + d.month as i64 - 1 + self.years * 12 + self.months;
        let (year, month) = (m.div_euclid(12).clamp(1, 9999) as i32, m.rem_euclid(12) as u32 + 1);
        let day = d.day.min(DateTime::days_in_month(year, month));
        let moved = DateTime { year, month, day, ..d }.unix_seconds();
        moved + self.days * 86_400 + self.hours * 3600 + self.minutes * 60 + self.seconds
    }

    /// The offset that brings a clock from one moment in Unix time to
    /// another, to the minute: two clocks nobody could tell apart need none.
    pub fn between(from: i64, to: i64) -> ClockOffset {
        let years = ClockOffset { years: i64::from(DateTime::from_unix(to).year) - i64::from(DateTime::from_unix(from).year), ..ClockOffset::default() };
        let rest = to - years.apply(from);
        if rest.abs() < 60 {
            return years;
        }
        ClockOffset { days: rest / 86_400, hours: rest % 86_400 / 3600, minutes: rest % 3600 / 60, seconds: rest % 60, ..years }
    }

    /// How far a clock that shows `unix` is moved, or None past what a
    /// Xerox time can say.
    pub fn shift(&self, unix: i64) -> Option<Shift> {
        const MOST: i64 = 1 << 32;
        if [self.years, self.months, self.days, self.hours, self.minutes, self.seconds].iter().any(|n| n.unsigned_abs() > MOST as u64) {
            return None;
        }
        let by = self.apply(unix) - unix;
        (by.abs() < MOST).then_some(Shift(by))
    }

    /// "-28y", "+1d -3h", "2mo"...: signed numbers with units y, mo, d, h, m, s.
    pub fn parse(s: &str) -> Option<ClockOffset> {
        let mut o = ClockOffset::default();
        let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        let b = t.as_bytes();
        let mut i = 0;
        if b.is_empty() {
            return None;
        }
        while i < b.len() {
            let start = i;
            if b[i] == b'+' || b[i] == b'-' {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let n: i64 = t[start..i].parse().ok()?;
            let u = i;
            while i < b.len() && b[i].is_ascii_alphabetic() {
                i += 1;
            }
            match &t[u..i] {
                "y" => o.years += n,
                "mo" => o.months += n,
                "d" => o.days += n,
                "h" => o.hours += n,
                "m" => o.minutes += n,
                "s" => o.seconds += n,
                _ => return None,
            }
        }
        Some(o)
    }
}

/// How many seconds one machine's clock is ahead of the server's (behind,
/// if fewer than none): every time told it goes `out` through this, and
/// every time it tells comes `back`.
///
/// It is one number of seconds for every date, so that each comes back as
/// it went and two keep their order.  A calendar offset would not do: a
/// year back from both the 28th and the 29th of February is the 28th.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shift(i64);

impl Shift {
    pub const NONE: Shift = Shift(0);

    /// Xerox times that say there is none, and not when: 0 is Filing's
    /// `nullTime`, and the other Pilot's `System.gmtEpoch`, 1 January 1968.
    const NEVER: [u32; 2] = [0, 0x7e05_9280];

    pub const fn seconds(seconds: i64) -> Shift {
        Shift(seconds)
    }

    pub const fn as_seconds(self) -> i64 {
        self.0
    }

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    /// The same distance the other way.
    pub const fn undone(self) -> Shift {
        Shift(-self.0)
    }

    /// A Xerox time (seconds since 1901) as the machine is told it.  One
    /// that is no time stays, and none becomes one: a time that would fall
    /// on such a value is moved once more, and `back` knows.
    pub fn out(self, xerox: u32) -> u32 {
        let by = self.0 as u32;
        if by == 0 || Shift::NEVER.contains(&xerox) {
            return xerox;
        }
        let mut t = xerox.wrapping_add(by);
        while Shift::NEVER.contains(&t) {
            t = t.wrapping_add(by);
        }
        t
    }

    /// A Xerox time the machine tells, as the server keeps it.
    pub fn back(self, xerox: u32) -> u32 {
        self.undone().out(xerox)
    }

    /// Unix time as the machine is told it.
    pub const fn unix_out(self, unix: i64) -> i64 {
        unix.saturating_add(self.0)
    }

    /// Unix time the machine tells, as the server keeps it.
    pub const fn unix_back(self, unix: i64) -> i64 {
        unix.saturating_sub(self.0)
    }
}

impl std::fmt::Display for ClockOffset {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.is_zero() {
            return write!(f, "0s");
        }
        let mut first = true;
        for (n, u) in [(self.years, "y"), (self.months, "mo"), (self.days, "d"), (self.hours, "h"), (self.minutes, "m"), (self.seconds, "s")] {
            if n != 0 {
                if !first {
                    write!(f, " ")?;
                }
                write!(f, "{n:+}{u}")?;
                first = false;
            }
        }
        Ok(())
    }
}

/// The host's local time at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostZone {
    /// Seconds east of Greenwich, daylight time counted in.
    pub east: i64,
    pub daylight: bool,
}

impl HostZone {
    pub const GMT: HostZone = HostZone { east: 0, daylight: false };

    /// The zone at a moment in Unix time (Greenwich's where the host
    /// cannot tell).
    pub fn at(unix: i64) -> HostZone {
        #[cfg(unix)]
        {
            #[repr(C)]
            struct Tm {
                sec: i32,
                min: i32,
                hour: i32,
                mday: i32,
                mon: i32,
                year: i32,
                wday: i32,
                yday: i32,
                isdst: i32,
                gmtoff: std::os::raw::c_long,
                zone: *const std::os::raw::c_char,
            }
            extern "C" {
                fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
            }
            // SAFETY: localtime_r fills the caller's struct and keeps no reference.
            unsafe {
                let mut tm: Tm = std::mem::zeroed();
                if !localtime_r(&unix, &mut tm).is_null() {
                    return HostZone { east: tm.gmtoff as i64, daylight: tm.isdst > 0 };
                }
            }
        }
        #[cfg(not(unix))]
        let _ = unix;
        HostZone::GMT
    }

    /// Seconds east of Greenwich without daylight time.
    pub fn standard(self) -> i64 {
        self.east - if self.daylight { 3600 } else { 0 }
    }

    /// The zone as Services writes it (`XTimeImpl`'s field 14): `PST` or
    /// `PDT` in North America, `GMT`, else hours east or west, `+3` or
    /// `-3:30`.
    pub fn name(self) -> String {
        let west = -self.standard() / 60;
        let kind = if self.daylight { 'D' } else { 'S' };
        match (west / 60, west % 60) {
            (hours @ 4..=10, 0) => format!("{}{kind}T", ["A", "E", "C", "M", "P", "Y", "H"][hours as usize - 4]),
            (3, 30) => format!("N{kind}T"),
            _ => {
                let m = self.east.abs() / 60;
                match (m, m % 60) {
                    (0, _) => "GMT".into(),
                    (_, 0) => format!("{}{}", if self.east < 0 { '-' } else { '+' }, m / 60),
                    (_, minutes) => format!("{}{}:{minutes:02}", if self.east < 0 { '-' } else { '+' }, m / 60),
                }
            }
        }
    }
}

/// The number of the day `unix` falls in, by the host's clock, days being
/// counted from `start` seconds past midnight to the next `start`.
pub fn day_from(start: i64, unix: i64) -> i64 {
    (unix + host_utc_offset() - start).div_euclid(86_400)
}

/// The host's offset from UTC now, in seconds (0 where it cannot be found).
pub fn host_utc_offset() -> i64 {
    HostZone::at(crate::store::now_unix()).east
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl DateTime {
    pub const fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Self {
        DateTime { year, month, day, hour, minute, second }
    }

    /// Days since 1970-01-01 of a civil date (proleptic Gregorian).
    fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
        let y = if m <= 2 { y - 1 } else { y } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = m as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn civil_from_days(z: i64) -> (i32, u32, u32) {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
    }

    pub fn unix_seconds(&self) -> i64 {
        Self::days_from_civil(self.year, self.month, self.day) * 86_400
            + (self.hour * 3600 + self.minute * 60 + self.second) as i64
    }

    pub fn from_unix(s: i64) -> DateTime {
        let (year, month, day) = Self::civil_from_days(s.div_euclid(86_400));
        let r = s.rem_euclid(86_400) as u32;
        DateTime { year, month, day, hour: r / 3600, minute: r / 60 % 60, second: r % 60 }
    }

    /// The host's local time.
    pub fn now() -> DateTime {
        use std::time::{SystemTime, UNIX_EPOCH};
        let s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        Self::from_unix(s as i64 + host_utc_offset())
    }

    pub fn valid(&self) -> bool {
        (1901..=2036).contains(&self.year)
            && (1..=12).contains(&self.month)
            && self.day >= 1
            && self.day <= Self::days_in_month(self.year, self.month)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
    }

    pub fn days_in_month(y: i32, m: u32) -> u32 {
        match m {
            2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Parse `YYYY-MM-DD`, `YYYY-MM-DD HH:MM[:SS]` (or with a `T`).
    pub fn parse(s: &str) -> Option<DateTime> {
        let s = s.trim();
        let (date, time) = match s.split_once([' ', 'T']) {
            Some((d, t)) => (d, Some(t.trim())),
            None => (s, None),
        };
        let mut d = date.split('-');
        let year = d.next()?.parse().ok()?;
        let month = d.next()?.parse().ok()?;
        let day = d.next()?.parse().ok()?;
        let (mut hour, mut minute, mut second) = (0, 0, 0);
        if let Some(t) = time {
            let mut p = t.split(':');
            hour = p.next()?.parse().ok()?;
            minute = p.next()?.parse().ok()?;
            second = p.next().map(|v| v.parse().ok()).unwrap_or(Some(0))?;
        }
        let dt = DateTime { year, month, day, hour, minute, second };
        dt.valid().then_some(dt)
    }

    pub fn date_string(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl std::fmt::Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02}", self.year, self.month, self.day, self.hour, self.minute, self.second)
    }
}

/// The Sunday (in days since 1970) on or before a day of the year, the days
/// counted as in a leap year (121 is always 30 April).
fn sunday_by(year: i32, day: u16) -> i64 {
    let of_leap_year = DateTime::from_unix((DateTime::days_from_civil(2000, 1, 1) + i64::from(day) - 1) * 86_400);
    let month_end = DateTime::days_in_month(year, of_leap_year.month);
    let day = DateTime::days_from_civil(year, of_leap_year.month, of_leap_year.day.min(month_end));
    day - (day + 4).rem_euclid(7)
}

/// The local time a time server gives with the time: the zone's offset
/// and the days of the year daylight time begins and ends (0: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    /// Minutes east of Greenwich (west is negative).
    pub east_minutes: i32,
    pub dst_start: u16,
    pub dst_end: u16,
}

impl Zone {
    /// Pacific time with daylight time from day 121 to 305, as Pup time
    /// servers at PARC gave it.
    pub const PACIFIC: Zone = Zone { east_minutes: -8 * 60, dst_start: 121, dst_end: 305 };

    /// `+1:00`, `-8`, `-3:30`; empty is the host's zone (without daylight
    /// time, which the host already counts in).
    pub fn parse(s: &str) -> Option<i32> {
        let s = s.trim();
        if s.is_empty() {
            return Some((host_utc_offset() / 60) as i32);
        }
        let (sign, rest) = match s.as_bytes()[0] {
            b'+' => (1, &s[1..]),
            b'-' => (-1, &s[1..]),
            _ => (1, s),
        };
        let (h, m) = rest.split_once(':').unwrap_or((rest, "0"));
        let (h, m): (i32, i32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
        ((0..=14).contains(&h) && (0..60).contains(&m)).then_some(sign * (h * 60 + m))
    }

    /// The local time of a UTC instant (both in seconds since 1970),
    /// daylight time counted in from 2:00 on its first Sunday to 2:00 on
    /// its last.
    pub fn local(self, unix: i64) -> i64 {
        let standard = unix + i64::from(self.east_minutes) * 60;
        let daylight = (1..=365).contains(&self.dst_start) && (1..=365).contains(&self.dst_end) && {
            let year = DateTime::from_unix(standard).year;
            let start = sunday_by(year, self.dst_start) * 86_400 + 2 * 3600;
            // It ends at 2:00 daylight time.
            let end = sunday_by(year, self.dst_end) * 86_400 + 3600;
            match start <= end {
                true => (start..end).contains(&standard),
                false => !(end..start).contains(&standard), // south of the equator
            }
        };
        standard + if daylight { 3600 } else { 0 }
    }

    /// West or east, hours and minutes, as time protocols send them.
    pub fn parts(self) -> (bool, u8, u8) {
        let east = self.east_minutes > 0;
        let m = self.east_minutes.unsigned_abs();
        (east, (m / 60) as u8, (m % 60) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shifted_time_comes_back_as_it_went_and_no_time_stays_none() {
        for by in [-28 * 365 * 86_400 - 7 * 86_400, 3600, -1, 1, 86_400 * 365 * 100, 1 << 31, (1 << 32) - 1] {
            let s = Shift::seconds(by);
            let near = |at: u32| (0..5).map(move |n| at.wrapping_sub(2).wrapping_add(n));
            let times = [0, 0x7e05_9280, 0xb880_0000, u32::MAX, (by as u32).wrapping_neg(), 0x7e05_9280u32.wrapping_sub(by as u32), by as u32, 0x7e05_9280u32.wrapping_add(by as u32)];
            for t in times.into_iter().flat_map(near) {
                assert_eq!(s.back(s.out(t)), t, "{by} {t:x}");
                assert_eq!(s.out(s.back(t)), t, "{by} {t:x}");
                assert_eq!(Shift::NEVER.contains(&s.out(t)), Shift::NEVER.contains(&t), "{by} {t:x}");
            }
        }
        assert_eq!(Shift::seconds(-10).out(1000), 990);
        assert_eq!(Shift::NONE.out(5), 5);
    }

    #[test]
    fn twenty_eight_years_are_as_long_whatever_the_day() {
        let at = |s: &str| ClockOffset::Y2K.shift(DateTime::parse(s).unwrap().unix_seconds()).unwrap();
        assert_eq!(at("2026-12-27 12:00:00"), at("2028-02-29 00:00:00"));
        assert_eq!(at("2026-12-27 12:00:00").as_seconds(), -10_227 * 86_400);
        assert_eq!(ClockOffset { years: i64::MAX, ..ClockOffset::default() }.shift(0), None);
        assert_eq!(ClockOffset { days: 60_000, ..ClockOffset::default() }.shift(0), None);
    }

    #[test]
    fn the_offset_between_two_clocks_brings_one_to_the_other_to_the_minute() {
        let utc = |s: &str| DateTime::parse(s).unwrap().unix_seconds();
        let now = utc("2026-12-25 13:41:36");
        for (there, says) in [("2026-12-25 13:42:10", "0s"), ("1997-12-25 13:41:20", "-29y"), ("1997-12-01 13:41:36", "-29y -24d"), ("2027-01-02 00:00:00", "+1y -357d -13h -41m -36s")] {
            let o = ClockOffset::between(now, utc(there));
            assert_eq!(o.to_string(), says);
            assert!((o.apply(now) - utc(there)).abs() < 60 && ClockOffset::parse(says) == Some(o));
        }
    }

    #[test]
    fn a_zones_local_time_counts_daylight_time_from_sunday_to_sunday() {
        let utc = |s: &str| DateTime::parse(s).unwrap().unix_seconds();
        let local = |zone: Zone, s: &str| DateTime::from_unix(zone.local(utc(s))).to_string();
        // 1986: last Sunday of April (27th) to the last of October (26th).
        assert_eq!(local(Zone::PACIFIC, "1986-04-27 09:59"), "1986-04-27 01:59:00");
        assert_eq!(local(Zone::PACIFIC, "1986-04-27 10:00"), "1986-04-27 03:00:00");
        assert_eq!(local(Zone::PACIFIC, "1986-10-26 08:59"), "1986-10-26 01:59:00");
        assert_eq!(local(Zone::PACIFIC, "1986-10-26 09:00"), "1986-10-26 01:00:00");
        let east = Zone { east_minutes: 180, dst_start: 0, dst_end: 0 };
        assert_eq!(local(east, "1986-07-01 22:30"), "1986-07-02 01:30:00", "no daylight time");
        let south = Zone { east_minutes: 600, dst_start: 305, dst_end: 90 };
        assert_eq!(local(south, "1986-01-10 00:00"), "1986-01-10 11:00:00");
        assert_eq!(local(south, "1986-07-10 00:00"), "1986-07-10 10:00:00");
    }
}
