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
    Some(tm)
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
            return Some(DateTime {
                secs: tm_to_epoch(tm, utc, zone),
                nanos,
            });
        }
    }
    None
}

fn unit_seconds(unit: &str, base: DateTime, utc: bool) -> Option<i64> {
    let mut u = unit.to_ascii_lowercase();
    if let Some(head) = u.strip_suffix('s') {
        u = head.to_string();
    }
    match u.as_str() {
        "second" | "sec" | "s" => Some(1),
        "minute" | "min" | "m" => Some(60),
        "hour" | "hr" | "h" => Some(3600),
        "day" | "d" => Some(86_400),
        "week" | "w" => Some(604_800),
        "month" => {
            let tm = to_tm(base, utc);
            let year = tm.tm_year + 1900;
            let month = tm.tm_mon + 1;
            let (y, m) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            let next = parse_absolute(&format!("{y:04}-{m:02}-01"), utc)?.secs;
            Some(next - base.secs)
        }
        "year" | "y" => {
            let tm = to_tm(base, utc);
            let next = parse_absolute(&format!("{:04}-01-01", tm.tm_year + 1901), utc)?.secs;
            Some(next - base.secs)
        }
        _ => None,
    }
}

fn weekday_index(name: &str) -> Option<i64> {
    let n = name.to_ascii_lowercase();
    let names = [
        "sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday",
    ];
    names.iter().position(|d| *d == n).map(|i| i as i64)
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

fn parse_relative(s: &str, base: DateTime, utc: bool) -> Option<DateTime> {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    if tokens.len() == 1 || tokens.len() == 2 {
        let first = tokens[0].to_ascii_lowercase();
        if first == "now" || first == "today" {
            if tokens.len() == 1 {
                return Some(base);
            }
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
            let tm = to_tm(base, utc);
            let diff = (target - tm.tm_wday as i64 + 7) % 7;
            let day = DateTime {
                secs: base.secs + diff * 86_400,
                nanos: 0,
            };
            return Some(midnight(day, utc));
        }
        if tokens.len() == 2 {
            if let Some(target) = weekday_index(tokens[1]) {
                let tm = to_tm(base, utc);
                let diff = if first == "next" {
                    (target - tm.tm_wday as i64 + 7) % 7
                } else if first == "last" {
                    -((tm.tm_wday as i64 - target + 7) % 7)
                } else {
                    return None;
                };
                let diff = if diff == 0 && first == "next" { 7 } else { diff };
                let day = DateTime {
                    secs: base.secs + diff * 86_400,
                    nanos: 0,
                };
                return Some(midnight(day, utc));
            }
        }
    }

    let mut total = 0i64;
    let mut negate = false;
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        if token.eq_ignore_ascii_case("ago") {
            negate = true;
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
        let count: i64 = number.parse().ok()?;
        i += 1;
        if i >= tokens.len() {
            return None;
        }
        let unit = unit_seconds(tokens[i], base, utc)?;
        i += 1;
        total += sign * count * unit;
    }
    if total == 0 && !negate {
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
            if let Some(dt) = parse_relative(&suffix, base, utc) {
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
    parse_relative(s, base, utc)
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
