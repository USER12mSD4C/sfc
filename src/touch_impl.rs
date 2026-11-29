// src/touch_impl.rs
use std::env;
use std::ffi::CString;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::os::unix::io::AsRawFd;
use std::process::ExitCode;
use std::time::SystemTime;

const VERSION: &str = "touch (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: touch [OPTION]... FILE...\n\
Update the access and modification times of each FILE to the current time.\n\
\n\
  -a                     change only the access time\n\
  -c, --no-create        do not create any files\n\
  -d, --date=STRING      parse STRING and use it instead of current time\n\
  -h, --no-dereference   affect each symbolic link instead of any referenced file\n\
  -m                     change only the modification time\n\
  -r, --reference=FILE   use this file's times instead of current time\n\
  -t STAMP               use [[CC]YY]MMDDhhmm[.ss] instead of current time\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    access: bool,
    modification: bool,
    no_create: bool,
    no_dereference: bool,
    reference: Option<String>,
    timestamp: Option<String>,
    date_string: Option<String>,
    files: Vec<String>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        access: false,
        modification: false,
        no_create: false,
        no_dereference: false,
        reference: None,
        timestamp: None,
        date_string: None,
        files: Vec::new(),
    };

    let mut args = env::args().skip(1);
    let mut end_of_opts = false;

    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" {
                end_of_opts = true;
                continue;
            }
            if arg == "--help" {
                println!("{}", HELP);
                std::process::exit(0);
            }
            if arg == "--version" {
                println!("{}", VERSION);
                std::process::exit(0);
            }

            if arg.starts_with("--date=") {
                opts.date_string = Some(arg[7..].to_string());
                continue;
            }
            if arg == "--no-create" {
                opts.no_create = true;
                continue;
            }
            if arg == "--no-dereference" {
                opts.no_dereference = true;
                continue;
            }
            if arg == "--reference" {
                opts.reference = Some(
                    args.next()
                        .ok_or("option '--reference' requires an argument")?,
                );
                continue;
            }
            if arg.starts_with("--reference=") {
                opts.reference = Some(arg[12..].to_string());
                continue;
            }

            if arg == "-r" {
                opts.reference = Some(
                    args.next()
                        .ok_or("option requires an argument -- 'r'")?,
                );
                continue;
            }
            if arg == "-t" {
                opts.timestamp = Some(
                    args.next()
                        .ok_or("option requires an argument -- 't'")?,
                );
                continue;
            }
            if arg == "-d" {
                opts.date_string = Some(
                    args.next()
                        .ok_or("option requires an argument -- 'd'")?,
                );
                continue;
            }

            for c in arg.chars().skip(1) {
                match c {
                    'a' => opts.access = true,
                    'm' => opts.modification = true,
                    'c' => opts.no_create = true,
                    'h' => opts.no_dereference = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.files.push(arg);
        }
    }

    if opts.files.is_empty() {
        return Err("missing file operand".into());
    }
    Ok(opts)
}

fn invalid_date(s: &str) -> String {
    format!("invalid date format '{}'", s)
}

// Rust appends " (os error N)" to io::Error::to_string(); GNU coreutils do not.
fn gnu_io_error(e: &io::Error) -> String {
    let text = e.to_string();
    match text.rfind(" (os error ") {
        Some(pos) if text.ends_with(')') => text[..pos].to_string(),
        _ => text,
    }
}

fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    }
}

// -t uses [[CC]YY]MMDDhhmm[.ss]. GNU maps two-digit years 69..99 to 19xx
// and 00..68 to 20xx, and rejects out-of-range rather than normalizing them
// through mktime.
fn parse_timestamp(s: &str) -> Result<DateTime, String> {
    let (datetime_part, sec_part, has_fraction) = if let Some(dot) = s.find('.') {
        (&s[..dot], &s[dot + 1..], true)
    } else {
        (s, "0", false)
    };

    let len = datetime_part.len();
    let year_field = match len {
        8 => None,
        10 => Some(&datetime_part[0..2]),
        12 => Some(&datetime_part[0..4]),
        _ => return Err(invalid_date(s)),
    };
    if has_fraction && !(sec_part.len() == 2 && sec_part.bytes().all(|b| b.is_ascii_digit())) {
        return Err(invalid_date(s));
    }

    let month = &datetime_part[len - 8..len - 6];
    let day = &datetime_part[len - 6..len - 4];
    let hour = &datetime_part[len - 4..len - 2];
    let minute = &datetime_part[len - 2..len];

    let month: i32 = month.parse().map_err(|_| invalid_date(s))?;
    let day: i32 = day.parse().map_err(|_| invalid_date(s))?;
    let hour: i32 = hour.parse().map_err(|_| invalid_date(s))?;
    let minute: i32 = minute.parse().map_err(|_| invalid_date(s))?;
    let sec: i32 = sec_part.parse().map_err(|_| invalid_date(s))?;

    let year = if let Some(y) = year_field {
        let y: i32 = y.parse().map_err(|_| invalid_date(s))?;
        if len == 10 {
            if y >= 69 {
                1900 + y
            } else {
                2000 + y
            }
        } else {
            y
        }
    } else {
        let now = SystemTime::now();
        let duration = now.duration_since(std::time::UNIX_EPOCH).unwrap();
        let secs = duration.as_secs();
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe {
            libc::localtime_r(&(secs as libc::time_t), &mut tm);
        }
        tm.tm_year + 1900
    };

    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || sec > 59
    {
        return Err(invalid_date(s));
    }

    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    tm.tm_sec = sec;
    tm.tm_min = minute;
    tm.tm_hour = hour;
    tm.tm_mday = day;
    tm.tm_mon = month - 1;
    tm.tm_year = year - 1900;
    tm.tm_isdst = -1;

    let timestamp = unsafe { libc::mktime(&mut tm) };
    if timestamp == -1 {
        return Err(invalid_date(s));
    }
    Ok(DateTime {
        secs: timestamp as i64,
        nanos: 0,
    })
}

#[derive(Clone, Copy)]
struct DateTime {
    secs: i64,
    nanos: i64,
}

fn now_dt() -> DateTime {
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts);
    }
    DateTime {
        secs: ts.tv_sec as i64,
        nanos: ts.tv_nsec as i64,
    }
}

fn to_tm_local(dt: DateTime) -> libc::tm {
    let t = dt.secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::localtime_r(&t, &mut tm);
    }
    tm
}

fn midnight_local(dt: DateTime) -> DateTime {
    let mut tm = to_tm_local(dt);
    tm.tm_hour = 0;
    tm.tm_min = 0;
    tm.tm_sec = 0;
    tm.tm_isdst = -1;
    DateTime {
        secs: unsafe { libc::mktime(&mut tm) } as i64,
        nanos: 0,
    }
}

fn weekday_index(name: &str) -> Option<i64> {
    let n = name.to_ascii_lowercase();
    let names = [
        "sunday",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
    ];
    names.iter().position(|d| *d == n).map(|i| i as i64)
}

fn nanos_digits(digits: &str) -> i64 {
    let mut n: i64 = 0;
    let mut count = 0;
    for b in digits.bytes().take(9) {
        if !b.is_ascii_digit() {
            break;
        }
        n = n * 10 + (b - b'0') as i64;
        count += 1;
    }
    while count < 9 {
        n *= 10;
        count += 1;
    }
    n
}

fn split_fraction(s: &str) -> (String, i64) {
    if let Some(dot) = s.find('.') {
        let before = &s[..dot];
        if before.chars().last().is_some_and(|c| c.is_ascii_digit()) {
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
    let lower = t.to_ascii_lowercase();
    for suf in [" utc", " gmt"] {
        if lower.ends_with(suf) {
            return (t[..t.len() - suf.len()].trim().to_string(), Some(0));
        }
    }
    if lower == "utc" || lower == "gmt" {
        return (String::new(), Some(0));
    }
    let bytes = t.as_bytes();
    for i in (1..bytes.len()).rev() {
        if bytes[i] != b'+' && bytes[i] != b'-' {
            continue;
        }
        let head = &t[..i];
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
    let rest = unsafe { std::ffi::CStr::from_ptr(end) }.to_string_lossy();
    if !rest.trim().is_empty() {
        return None;
    }
    Some(tm)
}

fn tm_to_epoch(mut tm: libc::tm, zone: Option<i64>) -> i64 {
    if let Some(z) = zone {
        let gmtoff = tm.tm_gmtoff as i64;
        let t = unsafe { libc::timegm(&mut tm) } as i64;
        t - z - gmtoff
    } else {
        tm.tm_isdst = -1;
        (unsafe { libc::mktime(&mut tm) }) as i64
    }
}

fn parse_absolute(s: &str) -> Option<DateTime> {
    let (s, nanos) = split_fraction(s);
    let (s, zone) = strip_zone(&s);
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
        "%b %e %T %Y",
        "%B %e %T %Y",
        "%e %b %T %Y",
        "%e %B %T %Y",
        "%a %b %e %T %Y",
        "%A %B %e %T %Y",
    ];
    for pattern in PATTERNS {
        if let Some(tm) = try_strptime(&s, pattern) {
            let secs = tm_to_epoch(tm, zone);
            if secs != -1 || s == "1970-01-01 00:00:00" {
                return Some(DateTime { secs, nanos });
            }
        }
    }
    None
}

fn unit_seconds(unit: &str, base: DateTime) -> Option<i64> {
    let mut u = unit.to_ascii_lowercase();
    if let Some(head) = u.strip_suffix('s') {
        u = head.to_string();
    }
    match u.as_str() {
        "second" | "sec" => Some(1),
        "minute" | "min" => Some(60),
        "hour" | "hr" => Some(3600),
        "day" => Some(86_400),
        "week" => Some(604_800),
        "month" => {
            let tm = to_tm_local(base);
            let year = tm.tm_year + 1900;
            let month = tm.tm_mon + 1;
            let (y, m) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            let next = parse_absolute(&format!("{y:04}-{m:02}-01"))?.secs;
            Some(next - base.secs)
        }
        "year" => {
            let tm = to_tm_local(base);
            let next = parse_absolute(&format!("{:04}-01-01", tm.tm_year + 1901))?.secs;
            Some(next - base.secs)
        }
        _ => None,
    }
}

fn parse_relative(s: &str, base: DateTime) -> Option<DateTime> {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let first = tokens[0].to_ascii_lowercase();

    if tokens.len() == 1 {
        if first == "now" || first == "today" {
            return Some(base);
        }
        if first == "yesterday" {
            return Some(DateTime {
                secs: base.secs - 86_400,
                nanos: base.nanos,
            });
        }
        if first == "tomorrow" {
            return Some(DateTime {
                secs: base.secs + 86_400,
                nanos: base.nanos,
            });
        }
        if let Some(target) = weekday_index(&first) {
            let tm = to_tm_local(base);
            let diff = (target - tm.tm_wday as i64 + 7) % 7;
            let day = DateTime {
                secs: base.secs + diff * 86_400,
                nanos: 0,
            };
            return Some(midnight_local(day));
        }
    }

    if tokens.len() == 2 {
        if let Some(target) = weekday_index(tokens[1]) {
            let tm = to_tm_local(base);
            let diff = if first == "next" {
                let mut d = (target - tm.tm_wday as i64 + 7) % 7;
                if d == 0 {
                    d = 7;
                }
                d
            } else if first == "last" {
                let mut d = -((tm.tm_wday as i64 - target + 7) % 7);
                if d == 0 {
                    d = -7;
                }
                d
            } else if first == "this" {
                (target - tm.tm_wday as i64 + 7) % 7
            } else {
                return None;
            };
            let day = DateTime {
                secs: base.secs + diff * 86_400,
                nanos: 0,
            };
            return Some(midnight_local(day));
        }
    }

    // N unit ago/hence, or +N unit / -N unit
    let mut total = 0i64;
    let mut negate = false;
    let mut saw = false;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        if token.eq_ignore_ascii_case("ago") {
            negate = true;
            i += 1;
            continue;
        }
        if token.eq_ignore_ascii_case("hence") {
            i += 1;
            continue;
        }
        let (sign, number) = if let Some(rest) = token.strip_prefix('+') {
            (1i64, rest)
        } else if let Some(rest) = token.strip_prefix('-') {
            (-1i64, rest)
        } else {
            (1i64, token)
        };
        let count: i64 = match number.parse() {
            Ok(n) => n,
            Err(_) => return None,
        };
        i += 1;
        if i >= tokens.len() {
            return None;
        }
        let unit = match unit_seconds(tokens[i], base) {
            Some(u) => u,
            None => return None,
        };
        i += 1;
        total += sign * count * unit;
        saw = true;
    }
    if !saw {
        return None;
    }
    if negate {
        total = -total;
    }
    Some(DateTime {
        secs: base.secs + total,
        nanos: base.nanos,
    })
}

// A signed numeric token after a time is a timezone offset for GNU's date
// parser: "2020-01-02 03:04:05 +1 day" means 02:04:05 UTC plus one day.
fn timezone_token_seconds(token: &str) -> Option<i64> {
    let bytes = token.as_bytes();
    if bytes.len() < 2 || (bytes[0] != b'+' && bytes[0] != b'-') {
        return None;
    }
    let body = &token[1..];
    if !body.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let digits: String = body.chars().filter(|c| c.is_ascii_digit()).collect();
    let (hh, mm) = match digits.len() {
        1 => (digits.parse::<i64>().ok()?, 0),
        2 => (digits[..2].parse::<i64>().ok()?, 0),
        4 => (
            digits[..2].parse::<i64>().ok()?,
            digits[2..].parse::<i64>().ok()?,
        ),
        _ => return None,
    };
    if hh > 23 || mm > 59 {
        return None;
    }
    let sign = if bytes[0] == b'-' { -1 } else { 1 };
    Some(sign * (hh * 3600 + mm * 60))
}

fn parse_date_string(s: &str) -> Result<DateTime, String> {
    let s = s.trim();
    if let Some(epoch) = s.strip_prefix('@') {
        let (whole, mut nanos) = split_fraction(epoch);
        let mut secs: i64 = whole.parse().map_err(|_| invalid_date(s))?;
        // GNU normalizes negative fractional epochs to floor seconds plus a
        // positive nanosecond remainder: @-1.25 is -2 sec + 750 ms.
        if whole.starts_with('-') && nanos > 0 {
            secs -= 1;
            nanos = 1_000_000_000 - nanos;
        }
        return Ok(DateTime { secs, nanos });
    }

    let base = now_dt();
    if let Some(dt) = parse_absolute(s) {
        return Ok(dt);
    }
    if let Some(dt) = parse_relative(s, base) {
        return Ok(dt);
    }

    // Combination: absolute prefix + relative suffix, e.g. "2020-03-01 yesterday"
    let tokens: Vec<&str> = s.split_whitespace().collect();
    for split in 1..tokens.len() {
        let prefix = tokens[..split].join(" ");
        let suffix = tokens[split..].join(" ");
        if let Some(abs) = parse_absolute(&prefix) {
            if prefix.contains(':') {
                let parts: Vec<&str> = suffix.split_whitespace().collect();
                if parts.len() >= 2 {
                    if let Some(zone) = timezone_token_seconds(parts[0]) {
                        let shifted = DateTime {
                            secs: abs.secs - zone,
                            nanos: abs.nanos,
                        };
                        let rest = parts[1..].join(" ");
                        let expanded = if rest.split_whitespace().count() == 1
                            && unit_seconds(&rest, shifted).is_some()
                        {
                            format!("1 {}", rest)
                        } else {
                            rest
                        };
                        if let Some(dt) = parse_relative(&expanded, shifted) {
                            return Ok(dt);
                        }
                    }
                }
            }
            if let Some(dt) = parse_relative(&suffix, abs) {
                return Ok(dt);
            }
        }
    }

    Err(invalid_date(s))
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("touch: {}", e);
            eprintln!("Try 'touch --help' for more information.");
            return ExitCode::from(1);
        }
    };

    let (atime, mtime): (DateTime, DateTime) = if let Some(ref r) = opts.reference {
        match fs::metadata(r) {
            Ok(meta) => (
                DateTime {
                    secs: meta.atime(),
                    nanos: meta.atime_nsec(),
                },
                DateTime {
                    secs: meta.mtime(),
                    nanos: meta.mtime_nsec(),
                },
            ),
            Err(e) => {
                eprintln!(
                    "touch: failed to get attributes of '{}': {}",
                    r,
                    gnu_io_error(&e)
                );
                return ExitCode::from(1);
            }
        }
    } else if let Some(ref t) = opts.timestamp {
        match parse_timestamp(t) {
            Ok(dt) => (dt, dt),
            Err(e) => {
                eprintln!("touch: {}", e);
                return ExitCode::from(1);
            }
        }
    } else if let Some(ref d) = opts.date_string {
        match parse_date_string(d) {
            Ok(dt) => (dt, dt),
            Err(e) => {
                eprintln!("touch: {}", e);
                return ExitCode::from(1);
            }
        }
    } else {
        let now = SystemTime::now();
        let duration = now.duration_since(std::time::UNIX_EPOCH).unwrap();
        (
            DateTime {
                secs: duration.as_secs() as i64,
                nanos: duration.subsec_nanos() as i64,
            },
            DateTime {
                secs: duration.as_secs() as i64,
                nanos: duration.subsec_nanos() as i64,
            },
        )
    };

    let mut had_error = false;

    for file in &opts.files {
        let meta = if opts.no_dereference {
            fs::symlink_metadata(file)
        } else {
            fs::metadata(file)
        };

        let should_create = !opts.no_create;

        if meta.is_err() && !should_create {
            continue;
        }

        if meta.is_err() && opts.no_dereference {
            eprintln!("touch: setting times of '{}': No such file or directory", file);
            had_error = true;
            continue;
        }

        let res = if let Ok(m) = meta {
            // With neither -a nor -m both times change; with both, both change.
            let change_access = opts.access || !opts.modification;
            let change_modification = opts.modification || !opts.access;
            let new_atime = if change_access {
                atime
            } else {
                DateTime {
                    secs: m.atime(),
                    nanos: m.atime_nsec(),
                }
            };
            let new_mtime = if change_modification {
                mtime
            } else {
                DateTime {
                    secs: m.mtime(),
                    nanos: m.mtime_nsec(),
                }
            };

            let times = [
                libc::timespec {
                    tv_sec: new_atime.secs,
                    tv_nsec: new_atime.nanos as libc::c_long,
                },
                libc::timespec {
                    tv_sec: new_mtime.secs,
                    tv_nsec: new_mtime.nanos as libc::c_long,
                },
            ];
            let c_file = match CString::new(file.as_bytes()) {
                Ok(c) => c,
                Err(_) => {
                    eprintln!("touch: invalid path '{}'", file);
                    had_error = true;
                    continue;
                }
            };
            let flags = if opts.no_dereference {
                libc::AT_SYMLINK_NOFOLLOW
            } else {
                0
            };
            unsafe { libc::utimensat(libc::AT_FDCWD, c_file.as_ptr(), times.as_ptr(), flags) }
        } else {
            let file_res = OpenOptions::new().write(true).create(true).open(file);
            match file_res {
                Ok(f) => {
                    let times = [
                        libc::timespec {
                            tv_sec: atime.secs,
                            tv_nsec: atime.nanos as libc::c_long,
                        },
                        libc::timespec {
                            tv_sec: mtime.secs,
                            tv_nsec: mtime.nanos as libc::c_long,
                        },
                    ];
                    unsafe { libc::futimens(f.as_raw_fd(), times.as_ptr()) }
                }
                Err(e) => {
                    eprintln!("touch: cannot touch '{}': {}", file, gnu_io_error(&e));
                    had_error = true;
                    continue;
                }
            }
        };

        if res < 0 {
            let err = io::Error::last_os_error();
            eprintln!("touch: setting times of '{}': {}", file, gnu_io_error(&err));
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
