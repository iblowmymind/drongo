//! Numbers, dates and addresses as the Services Executive writes them.
//!
//! Network and processor numbers are decimal in groups of three digits
//! joined by hyphens, never fewer than two groups: network 105 is
//! `0-105`, 8056 is `8-056`, processor 2852132141 is `2-852-132-141`;
//! only nought is a bare `0` (Services 11.2 `XFormatImpl`).
//! A host address is `network.processor.socket` in that form.  Dates are
//! `06-Apr-87 14:01:51 PST`.

use crate::time::{DateTime, HostZone, Shift};
use std::cell::Cell;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

pub fn number(n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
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

/// Where a typed address points; a part left out is this server's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Address { net: Option<u32>, host: Option<[u8; 6]> },
    /// A name for the Clearinghouse, on another network than its entry
    /// says if one is typed.
    Named { net: Option<u32>, name: String },
}

/// Which part of a typed address is no number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misplaced {
    Network,
    Host,
    Socket,
}

/// How one part of a typed address is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Nothing,
    /// `*`, everywhere: all ones.
    All,
    Number { base: u64 },
    Name,
}

impl Part {
    /// Digits alone are octal, or decimal with an 8 or a 9 among them; a
    /// hyphen makes them decimal and a capital A to F hexadecimal; a last
    /// `B`, `D` or `H` says which outright.
    fn of(s: &str) -> Part {
        const OCTAL: u64 = 8;
        const DECIMAL: u64 = 10;
        const HEX: u64 = 16;
        if s.is_empty() {
            return Part::Nothing;
        }
        if s == "*" {
            return Part::All;
        }
        let mut base = 0;
        for (i, c) in s.chars().enumerate() {
            let last = i + 1 == s.len();
            base = match c {
                '0'..='7' => base.max(OCTAL),
                '8' | '9' => base.max(DECIMAL),
                '-' => DECIMAL,
                'A' | 'C' | 'E' | 'F' => HEX,
                'B' | 'b' if base > OCTAL => base,
                'B' | 'b' if last => OCTAL,
                'D' | 'd' if base > DECIMAL => base,
                'D' | 'd' if last => DECIMAL,
                'B' | 'b' | 'D' | 'd' => HEX,
                'H' | 'h' if last => HEX,
                _ => return Part::Name,
            };
        }
        if base == HEX && !s.starts_with(|c: char| c.is_ascii_digit()) {
            return Part::Name;
        }
        Part::Number { base }
    }

    /// Its value, when that has no more than `bits` bits; None for a part
    /// left out.
    fn value(self, s: &str, bits: u32) -> Result<Option<u64>, ()> {
        let base = match self {
            Part::Nothing => return Ok(None),
            Part::All => return Ok(Some((1 << bits) - 1)),
            Part::Name => return Err(()),
            Part::Number { base } => base,
        };
        // The letter that names the base goes; a B or D ending a
        // hexadecimal number is one of its digits.
        let digits = match s.chars().last() {
            Some(c) if c.is_ascii_digit() || base == 16 && matches!(c, 'A'..='F') => s,
            _ => &s[..s.len() - 1],
        };
        digits
            .bytes()
            .filter(|&b| b != b'-')
            .try_fold(0u64, |n, b| {
                let d = char::from(b).to_digit(16).map(u64::from).filter(|&d| d < base)?;
                n.checked_mul(base)?.checked_add(d).filter(|n| n >> bits == 0)
            })
            .map(Some)
            .ok_or(())
    }
}

/// A place on the network as the Diagnostics commands take one: a name, a
/// processor number, `network.processor.socket` with any part left out, or
/// `network.name`; `#` parts them as well as a period (Services 11.2
/// `NSAddressTranslationImpl`, which drops the high digits of a number too
/// large, where Drongo refuses it).
pub fn place(typed: &str) -> Result<Place, Misplaced> {
    const SEPARATORS: [char; 2] = ['.', '#'];
    let whole = || Place::Named { net: None, name: typed.to_string() };
    let of_host = |net: Option<u32>, s: &str| match Part::of(s) {
        Part::Name => Ok(Place::Named { net, name: s.to_string() }),
        p => match p.value(s, 48) {
            Ok(n) => Ok(Place::Address { net, host: n.map(|n| {
                let [_, _, host @ ..] = n.to_be_bytes();
                host
            }) }),
            Err(()) => Err(Misplaced::Host),
        },
    };
    let network = |s: &str| Part::of(s).value(s, 32).map(|n| n.and_then(|n| u32::try_from(n).ok())).map_err(|()| Misplaced::Network);
    let socket = |s: &str| Part::of(s).value(s, 16).map_err(|()| Misplaced::Socket);
    let Some((first, rest)) = typed.split_once(SEPARATORS) else { return of_host(None, typed) };
    let Some((middle, last)) = rest.rsplit_once(SEPARATORS) else {
        return match (Part::of(first), Part::of(rest)) {
            (Part::Name, Part::Name) => Ok(whole()),
            (Part::Name, _) => socket(rest).and_then(|_| of_host(None, first)),
            (_, Part::Name) => of_host(network(first)?, rest),
            // Two numbers: which of the three they are can't be told.
            _ => Err(Misplaced::Host),
        };
    };
    if [first, middle, last].iter().all(|s| Part::of(s) == Part::Name) {
        return Ok(whole());
    }
    let net = network(first)?;
    socket(last)?;
    of_host(net, middle)
}

pub fn processor(b: [u8; 6]) -> String {
    number(b.iter().fold(0u64, |n, &x| n << 8 | u64::from(x)))
}

pub fn host_address(net: u32, host: [u8; 6], socket: u16) -> String {
    format!("{}.{}", net_and_host(net, host), number(u64::from(socket)))
}

pub fn net_and_host(net: u32, host: [u8; 6]) -> String {
    format!("{}.{}", number(u64::from(net)), processor(host))
}

/// `06-Apr-87 8:01:51 PST`: Services 11.2's template for a date and time
/// (`XFormatImpl` 31 with `<02>-<6>-<4> <8>:<9>:<10> <14>`).  Its manuals'
/// screens, older, have no zone and no nought before the day.
pub fn date(t: DateTime, zone: HostZone) -> String {
    format!("{} {}", zoneless(t), zone.name())
}

/// The same without its zone, for a date that is a value to edit.
pub fn zoneless(t: DateTime) -> String {
    format!("{:02}-{}-{:02} {}:{:02}:{:02}", t.day, MONTHS[t.month as usize - 1], t.year.rem_euclid(100), t.hour, t.minute, t.second)
}

thread_local! {
    /// How far the clock of the machine these dates are for is from the
    /// server's (`chs::workstation::Workaround::ClockOffset`).
    static CLOCK: Cell<Shift> = const { Cell::new(Shift::NONE) };
}

/// Do `work`, writing its dates for a machine whose clock is that far from
/// the server's: those on a terminal it opened, or in what it is sent.
pub fn for_clock<T>(clock: Shift, work: impl FnOnce() -> T) -> T {
    struct Was(Shift);
    impl Drop for Was {
        fn drop(&mut self) {
            CLOCK.set(self.0);
        }
    }
    let _was = Was(CLOCK.replace(clock));
    work()
}

/// The clock dates are written for here (`for_clock`).
pub fn clock() -> Shift {
    CLOCK.get()
}

/// A moment as [`date`] writes it, in the server's local time then, by the
/// clock of the machine it is for.
pub fn local_date(unix: i64) -> String {
    kept_date(clock().unix_out(unix))
}

/// The same by the server's own clock, for what the server keeps: its
/// logs, and the names of files it writes.
pub fn kept_date(unix: i64) -> String {
    let zone = HostZone::at(unix);
    date(DateTime::from_unix(unix + zone.east), zone)
}

/// A moment as the machine these dates are for has it, in local time.
pub fn local(unix: i64) -> DateTime {
    let unix = clock().unix_out(unix);
    DateTime::from_unix(unix + HostZone::at(unix).east)
}

/// ` 6-Apr-87  8:01:51 PST`: a local date as Pilot writes it (`Time.Append`,
/// `Format`'s full form), with blanks for the noughts.
pub fn pilot_date(unix: i64) -> String {
    format!("{} {}", pilot_zoneless(unix), HostZone::at(clock().unix_out(unix)).name())
}

/// The same without its zone.
pub fn pilot_zoneless(unix: i64) -> String {
    let t = local(unix);
    format!("{:>2}-{}-{:02} {:>2}:{:02}:{:02}", t.day, MONTHS[t.month as usize - 1], t.year.rem_euclid(100), t.hour, t.minute, t.second)
}

/// A moment's time of day alone, `8:01:51` (the template `<8>:<9>:<10>`).
pub fn local_clock(unix: i64) -> String {
    let t = local(unix);
    format!("{}:{:02}:{:02}", t.hour, t.minute, t.second)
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

/// A file listing's line: the name, then its date at column 35
/// (SCSFileMgmtImpl entry 60).
pub fn file_line(name: &str, unix: i64) -> String {
    let mut line = name.to_string();
    super::fs::to_column(&mut line, 35);
    line + &local_date(unix)
}

/// The smallest unit a length of time is told in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finest {
    Minutes,
    Seconds,
}

/// A length of time in words, from its largest unit that isn't zero down
/// (Services 11.2 MsgOpsDImpl).
pub fn elapsed(seconds: i64, finest: Finest) -> String {
    let s = seconds.max(0);
    let mut parts: Vec<String> = Vec::new();
    for (n, unit) in [(s / 604_800, "weeks"), (s / 86_400 % 7, "days"), (s / 3600 % 24, "hours"), (s / 60 % 60, "minutes")] {
        let last = unit == "minutes" && finest == Finest::Minutes;
        if n != 0 || !parts.is_empty() || last {
            parts.push(format!("{n} {unit}"));
        }
    }
    let told = parts.join(", ");
    match finest {
        Finest::Minutes => told,
        Finest::Seconds if told.is_empty() => format!("{} seconds", s % 60),
        Finest::Seconds => format!("{told} {} seconds", s % 60),
    }
}

/// How long a service has been up: hours, however many, and minutes and
/// seconds.
pub fn uptime(seconds: i64) -> String {
    let s = seconds.max(0);
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Show Time's line: the time, and its zone's offset from GMT, daylight
/// time left out.
pub fn show_time(t: DateTime, zone: HostZone) -> String {
    let sign = if zone.standard() < 0 { '-' } else { '+' };
    let m = zone.standard().unsigned_abs() / 60;
    format!("{}   (offset from GMT: {} {} hours {} minutes)", date(t, zone), sign, m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_for_the_clock_of_whoever_reads_them_and_what_is_kept_is_not() {
        let t = 1_766_800_000;
        let real = local_date(t);
        let by = Shift::seconds(-10_227 * 86_400);
        for_clock(by, || {
            assert_eq!(local_date(t), kept_date(t - 10_227 * 86_400));
            assert_eq!(kept_date(t), real);
            assert!(pilot_date(t).contains("-97 ") && real.contains("-25 "), "{real}");
            for_clock(Shift::NONE, || assert_eq!(local_date(t), real));
            assert_eq!(clock(), by);
        });
        assert_eq!(local_date(t), real);
    }

    #[test]
    fn a_length_of_time_is_told_in_words_from_its_largest_unit() {
        let long = 9 * 86_400 + 4 * 3600 + 5 * 60 + 6;
        assert_eq!(elapsed(long, Finest::Seconds), "1 weeks, 2 days, 4 hours, 5 minutes 6 seconds");
        assert_eq!(elapsed(long, Finest::Minutes), "1 weeks, 2 days, 4 hours, 5 minutes");
        assert_eq!(elapsed(3606, Finest::Seconds), "1 hours, 0 minutes 6 seconds");
        assert_eq!(elapsed(59, Finest::Seconds), "59 seconds");
        assert_eq!(elapsed(59, Finest::Minutes), "0 minutes");
        assert_eq!(uptime(long), "220:05:06");
    }

    #[test]
    fn numbers_are_written_in_hyphenated_groups_of_three_as_the_manuals_show() {
        assert_eq!(number(105), "0-105");
        assert_eq!(number(35), "0-035");
        assert_eq!(number(8056), "8-056");
        assert_eq!(number(1), "0-001");
        assert_eq!(number(0), "0");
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
    fn a_place_is_typed_as_an_address_in_any_base_or_as_a_name() {
        let at = |net: u32, host: u64| {
            let [_, _, host @ ..] = host.to_be_bytes();
            Ok(Place::Address { net: Some(net), host: Some(host) })
        };
        let named = |net, name: &str| Ok(Place::Named { net, name: name.into() });
        // The help text's examples.
        assert_eq!(place("0-065.2-852-457-127."), at(65, 2_852_457_127));
        assert_eq!(place("74B.25200004562B."), at(0o74, 0o25_200_004_562));
        assert_eq!(place("3CH.0AA000011H."), at(0x3C, 0xAA00_0011));
        assert_eq!(place("65D.2AA60B179H."), at(65, 0x2_AA60_B179));
        // Digits alone are octal unless one of them can't be.
        assert_eq!(place("74.25200004562."), at(0o74, 0o25_200_004_562));
        assert_eq!(place("78#0AB#7"), at(78, 0xAB));
        // A part left out is this server's.
        assert_eq!(place("17"), Ok(Place::Address { net: None, host: Some([0, 0, 0, 0, 0, 0o17]) }));
        assert_eq!(place("..1"), Ok(Place::Address { net: None, host: None }));
        assert_eq!(place("*.*."), at(u32::MAX, 0xFFFF_FFFF_FFFF));
        assert_eq!(place("Ajax:Acme South"), named(None, "Ajax:Acme South"));
        assert_eq!(place("Fred.Smith"), named(None, "Fred.Smith"));
        assert_eq!(place("AB"), named(None, "AB"), "a hexadecimal number starts with a numeral");
        assert_eq!(place("0-065.Ajax"), named(Some(65), "Ajax"));
        assert_eq!(place("Ajax.0-005"), named(None, "Ajax"));
        // Two numbers may be any two of the three.
        assert_eq!(place("0-065.2-852-457-127"), Err(Misplaced::Host));
        assert_eq!(place("Ajax.1.2"), Err(Misplaced::Network));
        assert_eq!(place("1.2.Ajax"), Err(Misplaced::Socket));
        assert_eq!(place("40000000000.1."), Err(Misplaced::Network), "more than 32 bits");
    }

    #[test]
    fn dates_have_their_zone_and_show_time_gives_its_offset_without_daylight_time() {
        let t = DateTime::new(1987, 4, 6, 8, 1, 51);
        let pacific = HostZone { east: -7 * 3600, daylight: true };
        assert_eq!(date(t, HostZone::GMT), "06-Apr-87 8:01:51 GMT");
        assert_eq!(show_time(t, pacific), "06-Apr-87 8:01:51 PDT   (offset from GMT: - 8 hours 0 minutes)");
        for (minutes, daylight, name) in [(-300, false, "EST"), (-210, false, "NST"), (-150, true, "NDT"), (60, false, "+1"), (120, true, "+2"), (330, false, "+5:30"), (-180, false, "-3"), (60, true, "+1")] {
            let zone = HostZone { east: minutes * 60, daylight };
            assert_eq!(zone.name(), name);
            let read = crate::xtime::parse(&date(t, zone), 0);
            assert_eq!(read, Some(t.unix_seconds() - zone.east), "a date shown is a date an answer may have: {name}");
        }
    }
}
