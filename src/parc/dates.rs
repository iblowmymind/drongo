//! The dates of the museum's lists, and what they are off by.

use crate::time::DateTime;

const HOUR: i64 = 3600;
/// The first tape made under the daylight time law of 1987.
const TAPE_1987: u32 = 10_314;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A date such as `14-Jun-1986 09:15:50 PDT` as it reads, in Unix time,
/// and its zone's seconds east of Greenwich.  A year of two digits, as
/// PARC's DF files have, is of the 1900s.
pub fn stamp(day: &str, clock: &str, zone: &str) -> Option<(i64, i64)> {
    let east = match zone {
        "PST" => -8 * HOUR,
        "PDT" => -7 * HOUR,
        "GMT" | "UTC" => 0,
        _ => return None,
    };
    let mut d = day.split('-');
    let (day, month, year) = (d.next()?.parse().ok()?, d.next()?, d.next()?);
    let year = year.parse::<i32>().ok().map(|y| if year.len() == 2 { 1900 + y } else { y })?;
    let month = u32::try_from(MONTHS.iter().position(|m| *m == month)?).ok()? + 1;
    let mut c = clock.split(':').map(|n| n.parse::<u32>().ok());
    let at = DateTime { year, month, day, hour: c.next()??, minute: c.next()??, second: c.next()?? };
    // Not `DateTime::valid`: some of PARC's clocks were not set, and stood
    // in 1900.
    let real = (1..=DateTime::days_in_month(year, month)).contains(&day) && at.hour < 24 && at.minute < 60 && at.second < 60;
    (d.next().is_none() && c.next().is_none() && real).then(|| (at.unix_seconds() - east, east))
}

/// When a file was made.  The museum's dates are off in ways found by
/// comparing them with the 4,400 files that 500 of PARC's DF files date, and
/// the CDs' files with the same ones from tape:
///
/// - From tape, a PST date is an hour early, but right on later tapes from
///   the first Sunday of April, when daylight time started from 1987 on.
/// - On most CDs, the zone's hours were taken off twice.  What a dump file
///   on them unpacked to (a folder such as `X.dm!1_`) is as from tape.
///
/// `volume` and `folders` are in lower case.
pub fn made(day: &str, clock: &str, zone: &str, volume: &str, folders: &[String], tape: u32) -> Option<i64> {
    let (at, east) = stamp(day, clock, zone)?;
    let unpacked = folders.iter().any(|f| f.strip_suffix('_').and_then(|f| f.rsplit_once('!')).is_some_and(|(_, v)| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())));
    if volume == "_cdmiwok_01_" {
        return Some(at);
    }
    if volume.starts_with("_cd") && !unpacked {
        return Some(at - east);
    }
    if zone != "PST" {
        return Some(at);
    }
    let clock = at + east;
    let year = DateTime::from_unix(clock).year;
    // The first Sunday from 1 April, and the last to 31 October.
    let sunday = |month, day, hour, back: bool| {
        let start = DateTime { year, month, day, hour, minute: 0, second: 0 }.unix_seconds();
        // 1 January 1970 was a Thursday.
        let weekday = (start.div_euclid(24 * HOUR) + 4).rem_euclid(7);
        start + 24 * HOUR * if back { -weekday } else { (7 - weekday) % 7 }
    };
    let daylight = sunday(4, 1, 2, false)..sunday(10, 31, 1, true);
    Some(if tape >= TAPE_1987 && daylight.contains(&clock) { at } else { at + HOUR })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_museums_dates_are_put_right() {
        for (date, path, tape, right) in [
            ("28-Feb-1985 01:29:27 PST", "indigo/voice", 10110, "28-Feb-85 02:29:27 PST"),
            ("26-Aug-1986 15:07:17 PDT", "indigo/voice", 10230, "26-Aug-86 15:07:17 PDT"),
            // WrapDragoman.df!3 and Imager.df!1 have these.
            ("12-Apr-1985 13:32:36 PST", "indigo/voice", 10110, "12-Apr-85 14:32:36 PST"),
            ("15-Apr-1985 13:55:09 PST", "indigo/voice", 10322, "15-Apr-85 13:55:09 PST"),
            ("24-Aug-1982 09:36:50 PDT", "_cd8_/ifs", 0, "24-Aug-82 16:36:50 PDT"),
            ("23-Mar-1982 00:33:08 PST", "_cd8_/ifs", 0, "23-Mar-82 08:33:08 PST"),
            ("23-Mar-1982 07:33:08 PST", "_cd8_/ifs/x.dm!1_", 0, "23-Mar-82 08:33:08 PST"),
            ("25-Apr-1986 16:44:00 PST", "_cdmiwok_01_/cedarcommon2.0", 0, "25-Apr-86 16:44:00 PST"),
        ] {
            let parts = |d: &str| d.split(' ').map(String::from).collect::<Vec<_>>();
            let (d, r) = (parts(date), parts(right));
            let mut path = path.split('/').map(String::from);
            let (volume, folders) = (path.next().unwrap(), path.collect::<Vec<_>>());
            assert_eq!(made(&d[0], &d[1], &d[2], &volume, &folders, tape), stamp(&r[0], &r[1], &r[2]).map(|s| s.0), "{date} in {volume}");
        }
    }

    #[test]
    fn what_is_no_date_is_refused() {
        for (day, clock, zone) in [("31-Feb-1985", "1:00:00", "PST"), ("1-Foo-1985", "1:00:00", "PST"), ("1-Jan-1985", "25:00:00", "PST"), ("1-Jan-1985", "1:00", "PST"), ("1-Jan-1985", "1:00:00", "CET"), ("", "", "PST")] {
            assert_eq!(stamp(day, clock, zone), None, "{day} {clock} {zone}");
        }
    }
}
