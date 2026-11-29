use std::env;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, BufRead, Write};
use std::time::UNIX_EPOCH;

const VERSION: &str = "date (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: date [OPTION]... [+FORMAT]\n\
  or:  date [-u|--utc|--universal] [MMDDhhmm[[CC]YY][.ss]]\n\
Display the current time in the given FORMAT, or set the system date.\n\
\n\
  -d, --date=STRING     display time described by STRING, not 'now'\n\
      --rfc-3339=FMT    date, seconds or ns, using RFC 3339-like format\n\
  -r, --reference=FILE  display the last modification time of FILE\n\
  -R, --rfc-email       output date and time in RFC 5322 format\n\
  -u, --utc, --universal\n\
                        print or set Coordinated Universal Time (UTC)\n\
      --help            display this help and exit\n\
      --version         output version information and exit";

const DEFAULT_FORMAT: &str = "%a %b %e %H:%M:%S %Z %Y";

#[derive(Clone, Copy)]
struct DateTime {
    secs: i64,
    nanos: u32,
}

struct Config {
    format: Option<String>,
    date: Option<String>,
    file: Option<String>,
    reference: Option<String>,
    utc: bool,
}

fn prog_name() -> String {
    env::args()
        .next()
        .unwrap_or_else(|| "date".to_string())
}

fn short_name() -> String {
    std::path::Path::new(&prog_name())
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "date".to_string())
}

fn fail(message: &str) -> ! {
    eprintln!("{}: {}", short_name(), message);
    std::process::exit(1)
}

fn usage_error(message: &str) -> ! {
    eprintln!("{}: {}", short_name(), message);
    eprintln!("Try '{} --help' for more information.", prog_name());
    std::process::exit(1)
}

fn now() -> DateTime {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts);
    }
    DateTime {
        secs: ts.tv_sec as i64,
        nanos: ts.tv_nsec as u32,
    }
}

fn to_tm(dt: DateTime, utc: bool) -> libc::tm {
    let t = dt.secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        if utc {
            libc::gmtime_r(&t, &mut tm);
        } else {
            libc::localtime_r(&t, &mut tm);
        }
    }
    tm
}

fn nanos_digits(digits: &str) -> u32 {
    let padded = format!("{digits:0<9}");
    padded[..9].parse().unwrap_or(0)
}

fn split_fraction(s: &str) -> (String, u32) {
    if let Some(dot) = s.find('.') {
        let before = &s[..dot];
        // GNU only accepts a fractional part on a time-of-day (or on an
        // @epoch value, handled by parse_date).  "20200102.030405" is invalid.
        if before.contains(':') && before.chars().last().is_some_and(|c| c.is_ascii_digit()) {
            let after = &s[dot + 1..];
            let count = after.chars().take_while(|c| c.is_ascii_digit()).count();
            if count > 0 {
                let rest = &after[count..];
                return (
                    format!("{before}{rest}"),
                    nanos_digits(&after[..count]),
                );
            }
        }
    }
    (s.to_string(), 0)
}

fn strip_zone(s: &str) -> (String, Option<i64>) {
    let t = s.trim();
    if let Some(head) = t.strip_suffix('Z').or_else(|| t.strip_suffix('z')) {
        return (head.trim().to_string(), Some(0));
    }
    // Named UTC-equivalent zones are accepted after a date or date-time.
    if let Some(pos) = t.rfind(|c: char| c.is_whitespace()) {
        let head = &t[..pos];
        let name = &t[pos..];
        let zone_name = name.trim();
        if zone_name.eq_ignore_ascii_case("UTC")
            || zone_name.eq_ignore_ascii_case("GMT")
            || zone_name.eq_ignore_ascii_case("Z")
        {
            return (head.trim().to_string(), Some(0));
        }
    }
    let bytes = t.as_bytes();
    for i in (1..bytes.len()).rev() {
        if bytes[i] != b'+' && bytes[i] != b'-' {
            continue;
        }
        let head = &t[..i];
        // A hyphen inside a date (2020-01-02) is not a time-zone offset.
        if !head.contains(':')
            && !head.ends_with('T')
            && !head.chars().last().is_some_and(|c| c.is_whitespace())
        {
            continue;
        }
        let zone = &t[i + 1..];
        let compact: String = zone.chars().filter(|c| c.is_ascii_digit()).collect();
        if compact.len() != 2 && compact.len() != 4 {
            continue;
        }
        if !zone.chars().all(|c| c.is_ascii_digit() || c == ':') {
            continue;
        }
        let hh: i64 = match compact[..2].parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let mm: i64 = if compact.len() == 4 {
            match compact[2..].parse() {
                Ok(v) => v,
                Err(_) => continue,
            }
        } else {
            0
        };
        if hh > 23 || mm > 59 {
            continue;
        }
        let sign = if bytes[i] == b'-' { -1 } else { 1 };
        return (
            t[..i].trim().to_string(),
            Some(sign * (hh * 3600 + mm * 60)),
        );
    }
    (t.to_string(), None)
}

fn try_strptime(s: &str, pattern: &str) -> Option<libc::tm> {
    let c_s = CString::new(s.as_bytes()).ok()?;
    let c_pat = CString::new(pattern).ok()?;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_isdst = -1;
    let end = unsafe { libc::strptime(c_s.as_ptr(), c_pat.as_ptr(), &mut tm) };
    if end.is_null() {
        return None;
    }
    let rest = unsafe { CStr::from_ptr(end) }.to_string_lossy();
    if !rest.trim().is_empty() {
        return None;
    }
    if !valid_tm(&tm) {
        return None;
    }
    Some(tm)
}

fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        0 | 2 | 4 | 6 | 7 | 9 | 11 => 31,
        3 | 5 | 8 | 10 => 30,
        1 if is_leap_year(year) => 29,
        1 => 28,
        _ => 0,
    }
}

/// glibc's strptime happily normalizes an impossible date such as Feb 30;
/// GNU date rejects it, so validate the fields before converting to epoch.
fn valid_tm(tm: &libc::tm) -> bool {
    let year = (tm.tm_year + 1900) as i64;
    let month = tm.tm_mon as i64;
    (0..=11).contains(&month)
        && (1..=days_in_month(year, month)).contains(&(tm.tm_mday as i64))
        && (0..24).contains(&tm.tm_hour)
        && (0..60).contains(&tm.tm_min)
        && (0..60).contains(&tm.tm_sec)
}

/// Normalize a (year, zero-based month, day-of-month) triple.  An overflowing
/// day rolls into the following month, which is how GNU date handles both
/// "Jan 31 + 1 month" (Mar 2) and "Mar 31 - 1 month" (Mar 2).
fn normalize_ymd(year: i64, month: i64, day: i64) -> (i64, i64, i64) {
    let total = year * 12 + month;
    let mut y = total.div_euclid(12);
    let mut m = total.rem_euclid(12);
    let mut d = day;
    while d > days_in_month(y, m) {
        d -= days_in_month(y, m);
        m += 1;
        if m == 12 {
            m = 0;
            y += 1;
        }
    }
    while d < 1 {
        m -= 1;
        if m < 0 {
            m = 11;
            y -= 1;
        }
        d += days_in_month(y, m);
    }
    (y, m, d)
}

fn tm_to_epoch(mut tm: libc::tm, utc: bool, zone: Option<i64>) -> i64 {
    if utc || zone.is_some() {
        let gmtoff = tm.tm_gmtoff as i64;
        let t = unsafe { libc::timegm(&mut tm) } as i64;
        t - zone.unwrap_or(0) - if zone.is_some() { gmtoff } else { 0 }
    } else {
        (unsafe { libc::mktime(&mut tm) }) as i64
    }
}

fn parse_absolute(s: &str, utc: bool) -> Option<DateTime> {
    let (s, nanos) = split_fraction(s);
    let (s, zone) = strip_zone(&s);
    // RFC 822 places the zone name before the year, e.g.
    // "Thu Jan  2 03:04:05 UTC 2020".
    if zone.is_none() {
        let mut words: Vec<&str> = s.split_whitespace().collect();
        if let Some(at) = words.iter().position(|w| {
            w.eq_ignore_ascii_case("UTC")
                || w.eq_ignore_ascii_case("GMT")
                || w.eq_ignore_ascii_case("Z")
        }) {
            words.remove(at);
            return parse_absolute(&words.join(" "), utc).map(|dt| DateTime {
                secs: dt.secs,
                nanos: dt.nanos.max(nanos),
            });
        }
    }
    const PATTERNS: &[&str] = &[
        "%F %T",
        "%FT%T",
        "%F %R",
        "%FT%R",
        "%F",
        "%Y%m%d",
        "%m/%d/%Y",
        "%Y/%m/%d",
        "%b %e %Y",
        "%B %e %Y",
        "%e %b %Y",
        "%e %B %Y",
        "%b %e, %Y",
        "%B %e, %Y",
        "%b %e %T %Y",
        "%B %e %T %Y",
        "%e %b %T %Y",
        "%e %B %T %Y",
        "%a %b %e %T %Y",
        "%A %B %e %T %Y",
        "%a, %d %b %Y %T",
        "%A, %d %B %Y %T",
        "%a %b %e %T %Y %Z",
    ];
    for pattern in PATTERNS {
        if let Some(tm) = try_strptime(&s, pattern) {
            return Some(DateTime {
                secs: tm_to_epoch(tm, utc, zone),
                nanos,
            });
        }
    }
    None
}

#[derive(Clone, Copy)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Fortnight,
    Month,
    Year,
}

fn unit_kind(unit: &str) -> Option<Unit> {
    let lower = unit.to_ascii_lowercase();
    match lower.as_str() {
        "s" => return Some(Unit::Second),
        "m" => return Some(Unit::Minute),
        "h" => return Some(Unit::Hour),
        "d" => return Some(Unit::Day),
        "w" => return Some(Unit::Week),
        "y" => return Some(Unit::Year),
        _ => {}
    }
    let singular = lower.strip_suffix('s').unwrap_or(&lower);
    match singular {
        "second" | "sec" => Some(Unit::Second),
        "minute" | "min" => Some(Unit::Minute),
        "hour" | "hr" => Some(Unit::Hour),
        "day" => Some(Unit::Day),
        "week" => Some(Unit::Week),
        "fortnight" => Some(Unit::Fortnight),
        "month" => Some(Unit::Month),
        "year" => Some(Unit::Year),
        _ => None,
    }
}

fn unit_seconds(unit: Unit) -> i64 {
    match unit {
        Unit::Second => 1,
        Unit::Minute => 60,
        Unit::Hour => 3_600,
        Unit::Day => 86_400,
        Unit::Week => 604_800,
        Unit::Fortnight => 1_209_600,
        Unit::Month | Unit::Year => 0,
    }
}

/// Add months (or years expressed as months) while keeping the wall clock and
/// letting an overflowing day roll into the next month, as GNU date does.
fn add_calendar_months(dt: DateTime, months: i64, utc: bool) -> Option<DateTime> {
    let tm = to_tm(dt, utc);
    let (y, m, d) = normalize_ymd(
        (tm.tm_year + 1900) as i64,
        tm.tm_mon as i64 + months,
        tm.tm_mday as i64,
    );
    let mut adjusted = tm;
    adjusted.tm_year = (y - 1900) as i32;
    adjusted.tm_mon = m as i32;
    adjusted.tm_mday = d as i32;
    Some(DateTime {
        secs: tm_to_epoch(adjusted, utc, None),
        nanos: dt.nanos,
    })
}

fn add_unit(dt: DateTime, count: i64, unit: Unit, utc: bool) -> Option<DateTime> {
    match unit {
        Unit::Month => add_calendar_months(dt, count, utc),
        Unit::Year => add_calendar_months(dt, count * 12, utc),
        _ => Some(DateTime {
            secs: dt.secs.checked_add(count.checked_mul(unit_seconds(unit))?)?,
            nanos: dt.nanos,
        }),
    }
}

fn weekday_index(name: &str) -> Option<i64> {
    let n = name.to_ascii_lowercase();
    let names = [
        "sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday",
    ];
    names
        .iter()
        .position(|d| *d == n || (n.len() >= 3 && d.starts_with(&n)))
        .map(|i| i as i64)
}

fn midnight(dt: DateTime, utc: bool) -> DateTime {
    let mut tm = to_tm(dt, utc);
    tm.tm_hour = 0;
    tm.tm_min = 0;
    tm.tm_sec = 0;
    DateTime {
        secs: tm_to_epoch(tm, utc, None),
        nanos: 0,
    }
}

fn weekday_at(dt: DateTime, target: i64, direction: i64, utc: bool) -> DateTime {
    let current = to_tm(dt, utc).tm_wday as i64;
    let diff = if direction < 0 {
        -((current - target + 7) % 7)
    } else {
        (target - current + 7) % 7
    };
    midnight(
        DateTime {
            secs: dt.secs + diff * 86_400,
            nanos: dt.nanos,
        },
        utc,
    )
}

struct Clock {
    hour: i64,
    minute: i64,
    second: i64,
    nanos: u32,
}

/// Parse HH:MM[:SS[.frac]], a bare hour, and am/pm attached to either form.
fn parse_clock(tokens: &[&str], at: usize) -> Option<(Clock, usize)> {
    let token = tokens[at];
    let lower = token.to_ascii_lowercase();
    let (time, attached) = if let Some(rest) = lower.strip_suffix("am") {
        (rest, Some(false))
    } else if let Some(rest) = lower.strip_suffix("pm") {
        (rest, Some(true))
    } else {
        (token, None)
    };
    let (hour, minute, second, nanos) = if time.contains(':') {
        let parts: Vec<&str> = time.split(':').collect();
        if !(2..=3).contains(&parts.len()) {
            return None;
        }
        let hour: i64 = parts[0].parse().ok()?;
        let minute: i64 = parts[1].parse().ok()?;
        let (second, nanos) = if parts.len() == 3 {
            if let Some(dot) = parts[2].find('.') {
                (
                    parts[2][..dot].parse().ok()?,
                    nanos_digits(&parts[2][dot + 1..]),
                )
            } else {
                (parts[2].parse().ok()?, 0)
            }
        } else {
            (0, 0)
        };
        (hour, minute, second, nanos)
    } else {
        if time.is_empty() || time.len() > 2 || !time.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // "1 day" is a relative term, not 01:00.
        if attached.is_none()
            && at + 1 < tokens.len()
            && unit_kind(tokens[at + 1]).is_some()
        {
            return None;
        }
        (time.parse().ok()?, 0, 0, 0)
    };
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut meridiem = attached;
    let mut consumed = 1;
    if meridiem.is_none() && at + 1 < tokens.len() {
        match tokens[at + 1].to_ascii_lowercase().as_str() {
            "am" => {
                meridiem = Some(false);
                consumed = 2;
            }
            "pm" => {
                meridiem = Some(true);
                consumed = 2;
            }
            _ => {}
        }
    }
    let hour = match meridiem {
        Some(true) if hour < 12 => hour + 12,
        Some(false) if hour == 12 => 0,
        _ => hour,
    };
    Some((
        Clock {
            hour,
            minute,
            second,
            nanos,
        },
        consumed,
    ))
}

fn with_clock(dt: DateTime, clock: Clock, utc: bool) -> DateTime {
    let mut tm = to_tm(dt, utc);
    tm.tm_hour = clock.hour as i32;
    tm.tm_min = clock.minute as i32;
    tm.tm_sec = clock.second as i32;
    DateTime {
        secs: tm_to_epoch(tm, utc, None),
        nanos: clock.nanos,
    }
}

fn parse_relative(s: &str, base: DateTime, utc: bool, from_now: bool) -> Option<DateTime> {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut dt = base;
    let mut i = 0;
    let mut consumed = false;

    // Optional day word: now/today, yesterday/tomorrow, a weekday, or
    // next/last plus a weekday or unit.
    let first = tokens[i].to_ascii_lowercase();
    match first.as_str() {
        "now" | "today" => {
            i += 1;
            consumed = true;
        }
        "yesterday" | "tomorrow" => {
            dt = add_unit(
                dt,
                if first == "yesterday" { -1 } else { 1 },
                Unit::Day,
                utc,
            )?;
            i += 1;
            consumed = true;
        }
        _ => {
            if let Some(target) = weekday_index(&first) {
                dt = weekday_at(dt, target, 1, utc);
                i += 1;
                consumed = true;
            } else if first == "next" || first == "last" {
                if i + 1 >= tokens.len() {
                    return None;
                }
                let direction = if first == "next" { 1 } else { -1 };
                if let Some(target) = weekday_index(tokens[i + 1]) {
                    let same_weekday = to_tm(dt, utc).tm_wday as i64 == target;
                    dt = weekday_at(dt, target, direction, utc);
                    // With no explicit date, "next Sunday" on a Sunday means
                    // next week's Sunday (and "last Sunday" the previous one).
                    if from_now && same_weekday {
                        dt = add_unit(dt, direction, Unit::Week, utc)?;
                    }
                } else {
                    let unit = unit_kind(tokens[i + 1])?;
                    dt = add_unit(dt, direction, unit, utc)?;
                }
                i += 2;
                consumed = true;
            }
        }
    }

    // A clock time may follow the day word, or all of the relative terms.
    if i < tokens.len() {
        if let Some((clock, n)) = parse_clock(&tokens, i) {
            dt = with_clock(dt, clock, utc);
            i += n;
            consumed = true;
        }
    }

    while i < tokens.len() {
        // A clock time or trailing weekday terminates the relative terms.
        if parse_clock(&tokens, i).is_some() || weekday_index(tokens[i]).is_some() {
            break;
        }
        let mut sign = 1i64;
        if tokens[i] == "+" {
            sign = 1;
            i += 1;
        } else if tokens[i] == "-" {
            sign = -1;
            i += 1;
        }
        if i >= tokens.len() {
            return None;
        }
        let token = tokens[i];
        let (explicit_sign, digits) = if let Some(rest) = token.strip_prefix('+') {
            (1i64, rest)
        } else if let Some(rest) = token.strip_prefix('-') {
            (-1i64, rest)
        } else {
            (1i64, token)
        };
        let count: i64 = digits.parse().ok()?;
        sign *= explicit_sign;
        i += 1;
        if i >= tokens.len() {
            return None;
        }
        let unit = unit_kind(tokens[i])?;
        i += 1;
        // GNU applies "ago" to the immediately preceding term only:
        // "2 days 3 hours ago" == now + 2 days - 3 hours.
        if i < tokens.len() && tokens[i].eq_ignore_ascii_case("ago") {
            sign = -sign;
            i += 1;
        }
        dt = add_unit(dt, sign * count, unit, utc)?;
        consumed = true;
    }

    if i < tokens.len() {
        if let Some((clock, n)) = parse_clock(&tokens, i) {
            dt = with_clock(dt, clock, utc);
            i += n;
            consumed = true;
        }
    }
    if i < tokens.len() {
        if let Some(target) = weekday_index(tokens[i]) {
            dt = weekday_at(dt, target, 1, utc);
            i += 1;
            consumed = true;
        }
    }
    if i != tokens.len() || !consumed {
        return None;
    }
    Some(dt)
}

/// Handle strings such as "2020-03-01 yesterday" or "2020-03-01 2 days ago":
/// find the longest absolute-date prefix and apply the remaining relative
/// words to that instant instead of to the current time.
fn parse_absolute_with_relative(s: &str, utc: bool) -> Option<DateTime> {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    for split in (1..tokens.len()).rev() {
        let prefix = tokens[..split].join(" ");
        let suffix = tokens[split..].join(" ");
        if let Some(base) = parse_absolute(&prefix, utc) {
            if let Some(dt) = parse_relative(&suffix, base, utc, false) {
                return Some(dt);
            }
        }
    }
    None
}

fn parse_date(s: &str, utc: bool) -> Option<DateTime> {
    let s = s.trim();
    if let Some(epoch) = s.strip_prefix('@') {
        let (whole, frac) = match epoch.split_once('.') {
            Some((a, b)) => (a, b),
            None => (epoch, ""),
        };
        let secs: i64 = whole.parse().ok()?;
        return Some(DateTime {
            secs,
            nanos: nanos_digits(frac),
        });
    }
    let base = now();
    if let Some(dt) = parse_absolute(s, utc) {
        return Some(dt);
    }
    if let Some(dt) = parse_absolute_with_relative(s, utc) {
        return Some(dt);
    }
    parse_relative(s, base, utc, true)
}

fn reference_time(path: &str) -> io::Result<DateTime> {
    let modified = fs::metadata(path)?.modified()?;
    let duration = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(DateTime {
        secs: duration.as_secs() as i64,
        nanos: duration.subsec_nanos(),
    })
}

fn date_lines(path: &str) -> io::Result<Vec<String>> {
    let mut lines = Vec::new();
    if path == "-" {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            lines.push(line?);
        }
    } else {
        let file = fs::File::open(path)?;
        for line in io::BufReader::new(file).lines() {
            lines.push(line?);
        }
    }
    Ok(lines)
}

/// Map an --iso-8601 precision (or its GNU short form) to a strftime format.
fn iso_format(spec: &str) -> Option<&'static str> {
    match spec {
        "date" | "d" => Some("%Y-%m-%d"),
        "hours" | "h" => Some("%Y-%m-%dT%H%:z"),
        "minutes" | "m" => Some("%Y-%m-%dT%H:%M%:z"),
        "seconds" | "s" => Some("%Y-%m-%dT%H:%M:%S%:z"),
        "ns" | "n" => Some("%Y-%m-%dT%H:%M:%S,%N%:z"),
        _ => None,
    }
}

fn iso_usage_error(spec: &str) -> ! {
    eprintln!(
        "{}: invalid argument ‘{}’ for ‘--iso-8601’",
        short_name(),
        spec
    );
    eprintln!("Valid arguments are:");
    eprintln!("  - ‘hours’");
    eprintln!("  - ‘minutes’");
    eprintln!("  - ‘date’");
    eprintln!("  - ‘seconds’");
    eprintln!("  - ‘ns’");
    eprintln!("Try '{} --help' for more information.", prog_name());
    std::process::exit(1)
}

fn offset_string(tm: &libc::tm, colons: usize) -> String {
    let off = tm.tm_gmtoff as i64;
    let sign = if off < 0 { '-' } else { '+' };
    let abs = off.unsigned_abs();
    let h = abs / 3600;
    let m = (abs % 3600) / 60;
    let sec = abs % 60;
    match colons {
        1 => format!("{sign}{h:02}:{m:02}"),
        2 => format!("{sign}{h:02}:{m:02}:{sec:02}"),
        _ if m == 0 && sec == 0 => format!("{sign}{h:02}"),
        _ => format!("{sign}{h:02}:{m:02}"),
    }
}

/// Replace the GNU-only conversions that glibc's strftime does not handle.
fn expand_format(fmt: &str, tm: &libc::tm, nanos: u32, secs: i64, utc: bool) -> Vec<u8> {
    let bytes = fmt.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        if i >= bytes.len() {
            out.push(b'%');
            break;
        }
        if bytes[i] == b'%' {
            out.extend_from_slice(b"%%");
            i += 1;
            continue;
        }
        while i < bytes.len() && matches!(bytes[i], b'-' | b'_' | b'0' | b'^' | b'#') {
            i += 1;
        }
        let width_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let width = if i > width_start {
            std::str::from_utf8(&bytes[width_start..i])
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
        } else {
            None
        };
        if i < bytes.len() && matches!(bytes[i], b'E' | b'O') {
            i += 1;
        }
        let mut colons = 0;
        while i < bytes.len() && bytes[i] == b':' {
            colons += 1;
            i += 1;
        }
        if i >= bytes.len() {
            out.extend_from_slice(&bytes[start..i]);
            break;
        }
        let conv = bytes[i];
        i += 1;
        match conv {
            b'N' => {
                let digits = format!("{nanos:09}");
                let n = width.unwrap_or(9).clamp(1, 9);
                out.extend_from_slice(&digits.as_bytes()[..n]);
            }
            b'z' if colons > 0 => {
                out.extend_from_slice(offset_string(tm, colons).as_bytes());
            }
            // GNU-only %q: quarter of the year (1..4).  glibc has no %q.
            b'q' => {
                let quarter = tm.tm_mon / 3 + 1;
                match width {
                    Some(w) => out.extend_from_slice(format!("{quarter:0>w$}").as_bytes()),
                    None => out.extend_from_slice(quarter.to_string().as_bytes()),
                }
            }
            // GNU date's %s is the absolute Unix timestamp; glibc strftime
            // recomputes it from tm fields in local time, which shifts it by
            // the timezone offset when -u was used.
            b's' => {
                out.extend_from_slice(secs.to_string().as_bytes());
            }
            // gmtime_r reports the zone abbreviation as "GMT"; GNU date uses "UTC".
            b'Z' if utc => {
                out.extend_from_slice(b"UTC");
            }
            _ => out.extend_from_slice(&bytes[start..i]),
        }
    }
    out
}

fn format_time(fmt: &str, dt: DateTime, utc: bool) -> io::Result<Vec<u8>> {
    let tm = to_tm(dt, utc);
    let expanded = expand_format(fmt, &tm, dt.nanos, dt.secs, utc);
    let c_fmt = CString::new(expanded)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "format contains a NUL byte"))?;

    let mut size = std::cmp::max(128, c_fmt.as_bytes().len() * 4 + 32);
    loop {
        let mut buf = vec![0u8; size];
        let len = unsafe {
            libc::strftime(
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                c_fmt.as_ptr(),
                &tm,
            )
        };
        if len > 0 {
            buf.truncate(len);
            return Ok(buf);
        }
        if size >= 1 << 20 {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "date format produced no output",
            ));
        }
        size *= 2;
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut cfg = Config {
        format: None,
        date: None,
        file: None,
        reference: None,
        utc: false,
    };
    let mut rfc_email = false;
    let mut iso: Option<String> = None;
    let mut rfc3339: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--help" {
            println!("{}", HELP);
            return Ok(());
        }
        if arg == "--version" {
            println!("{}", VERSION);
            return Ok(());
        }
        if arg == "-u" || arg == "--utc" || arg == "--universal" {
            cfg.utc = true;
        } else if arg == "-R" || arg == "--rfc-email" {
            rfc_email = true;
        } else if arg == "-d" || arg == "--date" {
            i += 1;
            if i >= args.len() {
                usage_error("option requires an argument -- 'd'");
            }
            cfg.date = Some(args[i].clone());
        } else if let Some(value) = arg.strip_prefix("--date=") {
            cfg.date = Some(value.to_string());
        } else if arg == "-f" || arg == "--file" {
            i += 1;
            if i >= args.len() {
                usage_error("option requires an argument -- 'f'");
            }
            cfg.file = Some(args[i].clone());
        } else if let Some(value) = arg.strip_prefix("--file=") {
            cfg.file = Some(value.to_string());
        } else if arg == "-r" || arg == "--reference" {
            i += 1;
            if i >= args.len() {
                usage_error("option requires an argument -- 'r'");
            }
            cfg.reference = Some(args[i].clone());
        } else if let Some(value) = arg.strip_prefix("--reference=") {
            cfg.reference = Some(value.to_string());
        } else if arg == "-I" || arg == "--iso-8601" {
            iso = Some("date".to_string());
        } else if let Some(value) = arg.strip_prefix("-I") {
            iso = Some(if value.is_empty() {
                "date".to_string()
            } else {
                value.to_string()
            });
        } else if let Some(value) = arg.strip_prefix("--iso-8601=") {
            iso = Some(value.to_string());
        } else if let Some(value) = arg.strip_prefix("--rfc-3339=") {
            rfc3339 = Some(value.to_string());
        } else if arg.starts_with('+') {
            if cfg.format.is_some() {
                usage_error(&format!("extra operand '{}'", arg));
            }
            cfg.format = Some(arg[1..].to_string());
        } else if arg.starts_with('-') && arg.len() > 1 {
            usage_error(&format!("invalid option -- '{}'", arg.chars().nth(1).unwrap()));
        } else {
            fail(&format!("invalid date '{}'", arg));
        }
        i += 1;
    }

    if cfg.file.is_some() && (cfg.date.is_some() || cfg.reference.is_some()) {
        usage_error("the options to specify dates for printing are mutually exclusive");
    }

    let format = if let Some(fmt) = cfg.format {
        fmt
    } else if rfc_email {
        "%a, %d %b %Y %H:%M:%S %z".to_string()
    } else if let Some(kind) = iso {
        iso_format(&kind)
            .unwrap_or_else(|| iso_usage_error(&kind))
            .to_string()
    } else if let Some(kind) = rfc3339 {
        match kind.as_str() {
            "date" => "%Y-%m-%d %:z".to_string(),
            "seconds" => "%Y-%m-%d %H:%M:%S%:z".to_string(),
            "ns" => "%Y-%m-%d %H:%M:%S.%N%:z".to_string(),
            _ => usage_error(&format!("invalid argument '{}' for --rfc-3339", kind)),
        }
    } else {
        DEFAULT_FORMAT.to_string()
    };

    let mut stdout = io::stdout().lock();
    if let Some(path) = &cfg.file {
        let lines = match date_lines(path) {
            Ok(lines) => lines,
            Err(e) => fail(&format!("failed to get date from '{}': {}", path, e)),
        };
        for line in &lines {
            let dt = match parse_date(line, cfg.utc) {
                Some(dt) => dt,
                None => fail(&format!("invalid date '{}'", line)),
            };
            let output = format_time(&format, dt, cfg.utc)?;
            stdout.write_all(&output)?;
            stdout.write_all(b"\n")?;
        }
        return Ok(());
    }

    let dt = if let Some(path) = &cfg.reference {
        match reference_time(path) {
            Ok(dt) => dt,
            Err(e) => fail(&format!("failed to get date of '{}': {}", path, e)),
        }
    } else if let Some(date) = &cfg.date {
        match parse_date(date, cfg.utc) {
            Some(dt) => dt,
            None => fail(&format!("invalid date '{}'", date)),
        }
    } else {
        now()
    };

    let output = format_time(&format, dt, cfg.utc)?;
    stdout.write_all(&output)?;
    stdout.write_all(b"\n")?;
    Ok(())
}
