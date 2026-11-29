// src/bin/sort.rs
use std::cmp::Ordering;
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "sort (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: sort [OPTION]... [FILE]...\n\
Write sorted concatenation of all FILE(s) to standard output.\n\
\n\
  -d, --dictionary-order   consider only blanks and alphanumeric characters\n\
  -n, --numeric-sort       compare according to string numerical value\n\
  -g, --general-numeric-sort  compare according to general numerical value\n\
  -h, --human-numeric-sort  compare human readable numbers (e.g., 2K 1G)\n\
  -r, --reverse              reverse the result of comparisons\n\
  -s, --stable               stabilize sort by disabling last-resort comparison\n\
  -u, --unique               output only the first of an equal run\n\
  -z, --zero-terminated      line delimiter is NUL, not newline\n\
  -k, --key=KEYDEF           sort via a key\n\
  -t, --field-separator=SEP  use SEP instead of non-blank to blank transition\n\
  -o, --output=FILE          write result to FILE instead of standard output\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Default,
    Dictionary,
    Numeric,
    GeneralNumeric,
    Human,
    Version,
    Month,
}

#[derive(Clone)]
struct KeySpec {
    start_field: usize, // 1-based
    start_char: usize,  // 1-based
    end_field: Option<usize>,
    end_char: Option<usize>, // None means end of field
    numeric: bool,
    dictionary: bool,
    general: bool,
    month: bool,
    reverse: bool,
    ignore_blanks: bool,
}

struct Options {
    mode: Mode,
    reverse: bool,
    stable: bool,
    unique: bool,
    zero_terminated: bool,
    output: Option<PathBuf>,
    files: Vec<PathBuf>,
    keys: Vec<KeySpec>,
    separator: Option<u8>,
    ignore_blanks: bool,
    ignore_case: bool,
    check: CheckMode,
    merge: bool,
    debug: bool,
    random: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CheckMode {
    None,
    DiagnoseFirst,
    Quiet,
    Silent,
}

struct SortError {
    msg: String,
    code: u8,
    try_help: bool,
}

impl SortError {
    fn option(msg: impl Into<String>) -> Self {
        Self { msg: msg.into(), code: 2, try_help: true }
    }

    fn plain(msg: impl Into<String>, code: u8) -> Self {
        Self { msg: msg.into(), code, try_help: false }
    }
}

fn invalid_key(s: &str) -> SortError {
    SortError::plain(
        format!("invalid number at field start: invalid count at start of '{}'", s),
        2,
    )
}

fn parse_key(s: &str) -> Result<KeySpec, SortError> {
    // KEYDEF: F[.C][OPTS][,F[.C][OPTS]] where OPTS includes n,r,b
    let mut numeric = false;
    let mut dictionary = false;
    let mut general = false;
    let mut month = false;
    let mut reverse = false;
    let mut ignore_blanks = false;
    let parts: Vec<&str> = s.split(',').collect();
    if parts.is_empty() { return Err(invalid_key(s)); }

    let mut parse_part = |p: &str, numeric: &mut bool, general: &mut bool, month: &mut bool, reverse: &mut bool| -> Result<(usize, Option<usize>), SortError> {
        let mut chars = p.chars().peekable();
        let mut num = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() { num.push(c); chars.next(); } else { break; }
        }
        if num.is_empty() { return Err(invalid_key(s)); }
        let field: usize = num.parse().map_err(|_| invalid_key(s))?;
        let mut ch: Option<usize> = None;
        if chars.peek() == Some(&'.') {
            chars.next();
            let mut cnum = String::new();
            while let Some(&c) = chars.peek() { if c.is_ascii_digit() { cnum.push(c); chars.next(); } else { break; } }
            if cnum.is_empty() {
                return Err(SortError::plain(
                    format!("invalid number after '.': invalid count at start of '{}'", s),
                    2,
                ));
            }
            ch = Some(cnum.parse().map_err(|_| invalid_key(s))?);
        }
        for c in chars {
            match c {
                'n' => *numeric = true,
                'd' => dictionary = true,
                'r' => *reverse = true,
                'b' => ignore_blanks = true,
                'g' => *general = true,
                'M' => *month = true,
                'f' | 'h' | 'i' | 'V' => { /* ignore unsupported flags */ }
                _ => { /* ignore unknown for leniency */ }
            }
        }
        Ok((field.max(1), ch.map(|c| c.max(1))))
    };

    let (start_field, start_char_opt) = parse_part(parts[0], &mut numeric, &mut general, &mut month, &mut reverse)?;
    let start_char = start_char_opt.unwrap_or(1);
    let (end_field, end_char) = if parts.len() > 1 {
        let (f, c) = parse_part(parts[1], &mut numeric, &mut general, &mut month, &mut reverse)?;
        (Some(f), c)
    } else {
        (None, None)
    };

    Ok(KeySpec { start_field, start_char, end_field, end_char, numeric, dictionary, general, month, reverse, ignore_blanks })
}

fn parse_args() -> Result<Options, SortError> {
    let mut opts = Options {
        mode: Mode::Default,
        reverse: false,
        stable: false,
        unique: false,
        zero_terminated: false,
        output: None,
        files: Vec::new(),
        keys: Vec::new(),
        separator: None,
        ignore_blanks: false,
        ignore_case: false,
        check: CheckMode::None,
        merge: false,
        debug: false,
        random: false,
    };
    let mut args = env::args().skip(1);
    let mut end_of_opts = false;
    let set_separator = |opts: &mut Options, v: &str| -> Result<(), SortError> {
        if v.is_empty() {
            return Err(SortError::plain("empty tab", 2));
        }
        opts.separator = Some(v.as_bytes()[0]);
        Ok(())
    };
    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" { end_of_opts = true; continue; }
            if arg == "--help" { println!("{}", HELP); std::process::exit(0); }
            if arg == "--version" { println!("{}", VERSION); std::process::exit(0); }
            if arg == "--debug" { opts.debug = true; continue; }
            if arg == "--ignore-leading-blanks" || arg == "-b" { opts.ignore_blanks = true; continue; }
            if arg == "--ignore-case" || arg == "-f" { opts.ignore_case = true; continue; }
            if arg == "--check" || arg == "-c" {
                opts.check = CheckMode::DiagnoseFirst;
                continue;
            }
            if let Some(value) = arg.strip_prefix("--check=") {
                opts.check = match value {
                    "diagnose-first" => CheckMode::DiagnoseFirst,
                    "quiet" => CheckMode::Quiet,
                    "silent" => CheckMode::Silent,
                    _ => {
                        return Err(SortError::plain(
                            format!("invalid argument ‘{}’ for ‘--check’", value),
                            1,
                        ));
                    }
                };
                continue;
            }
            if arg == "--dictionary-order" { opts.mode = Mode::Dictionary; continue; }
            if arg == "--numeric-sort" { opts.mode = Mode::Numeric; continue; }
            if arg == "--general-numeric-sort" { opts.mode = Mode::GeneralNumeric; continue; }
            if arg == "--human-numeric-sort" { opts.mode = Mode::Human; continue; }
            if arg == "--version-sort" || arg == "-V" { opts.mode = Mode::Version; continue; }
            if arg == "--month-sort" || arg == "-M" { opts.mode = Mode::Month; continue; }
            if arg == "--random-sort" || arg == "-R" { opts.random = true; continue; }
            if let Some(value) = arg.strip_prefix("--random-source=") {
                if value.is_empty() { return Err(SortError::option("--random-source requires a file")); }
                continue;
            }
            if arg == "--random-source" {
                if args.next().is_none() { return Err(SortError::option("option '--random-source' requires an argument")); }
                continue;
            }
            if arg == "--merge" || arg == "-m" { opts.merge = true; continue; }
            if arg == "--reverse" { opts.reverse = true; continue; }
            if arg == "--stable" { opts.stable = true; continue; }
            if arg == "--unique" { opts.unique = true; continue; }
            if arg == "--zero-terminated" { opts.zero_terminated = true; continue; }
            if let Some(value) = arg.strip_prefix("--output=") {
                opts.output = Some(PathBuf::from(value));
                continue;
            }
            if arg == "--output" {
                let v = args.next().ok_or_else(|| SortError::option("option '--output' requires an argument"))?;
                opts.output = Some(PathBuf::from(v));
                continue;
            }
            if let Some(value) = arg.strip_prefix("--key=") {
                opts.keys.push(parse_key(value)?);
                continue;
            }
            if arg == "--key" {
                let v = args.next().ok_or_else(|| SortError::option("option '--key' requires an argument"))?;
                opts.keys.push(parse_key(&v)?);
                continue;
            }
            if let Some(value) = arg.strip_prefix("--field-separator=") {
                set_separator(&mut opts, value)?;
                continue;
            }
            if arg == "--field-separator" {
                let v = args.next().ok_or_else(|| SortError::option("option '--field-separator' requires an argument"))?;
                set_separator(&mut opts, &v)?;
                continue;
            }
            if let Some(value) = arg.strip_prefix("-o") {
                let val = if value.is_empty() {
                    args.next().ok_or_else(|| SortError::option("option requires an argument -- 'o'"))?
                } else {
                    value.to_string()
                };
                opts.output = Some(PathBuf::from(val));
                continue;
            }
            if let Some(value) = arg.strip_prefix("-k") {
                let val = if value.is_empty() {
                    args.next().ok_or_else(|| SortError::option("option requires an argument -- 'k'"))?
                } else {
                    value.to_string()
                };
                opts.keys.push(parse_key(&val)?);
                continue;
            }
            if let Some(value) = arg.strip_prefix("-t") {
                let val = if value.is_empty() {
                    args.next().ok_or_else(|| SortError::option("option requires an argument -- 't'"))?
                } else {
                    value.to_string()
                };
                set_separator(&mut opts, &val)?;
                continue;
            }
            if arg.starts_with("--") {
                return Err(SortError::option(format!("unrecognized option '{}'", arg)));
            }
            let mut chars = arg.chars().skip(1).peekable();
            while let Some(c) = chars.next() {
                match c {
                    'b' => opts.ignore_blanks = true,
                    'f' => opts.ignore_case = true,
                    'c' => opts.check = CheckMode::DiagnoseFirst,
                    'd' => opts.mode = Mode::Dictionary,
                    'n' => opts.mode = Mode::Numeric,
                    'g' => opts.mode = Mode::GeneralNumeric,
                    'h' => opts.mode = Mode::Human,
                    'V' => opts.mode = Mode::Version,
                    'M' => opts.mode = Mode::Month,
                    'R' => opts.random = true,
                    'm' => opts.merge = true,
                    'r' => opts.reverse = true,
                    's' => opts.stable = true,
                    'u' => opts.unique = true,
                    'z' => opts.zero_terminated = true,
                    'o' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or_else(|| SortError::option("option requires an argument -- 'o'"))?
                        } else { rest };
                        opts.output = Some(PathBuf::from(val));
                        break;
                    }
                    'k' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or_else(|| SortError::option("option requires an argument -- 'k'"))?
                        } else { rest };
                        opts.keys.push(parse_key(&val)?);
                        break;
                    }
                    't' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or_else(|| SortError::option("option requires an argument -- 't'"))?
                        } else { rest };
                        set_separator(&mut opts, &val)?;
                        break;
                    }
                    _ => return Err(SortError::option(format!("invalid option -- '{}'", c))),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }
    Ok(opts)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum GeneralClass {
    // GNU sort puts lines without a numeric prefix first, then NaNs,
    // then all actual numbers (including infinities).
    NoNumber,
    Nan,
    Number,
}

fn ascii_ci_prefix(s: &[u8], word: &[u8]) -> bool {
    s.len() >= word.len()
        && s[..word.len()]
            .iter()
            .zip(word)
            .all(|(&a, &b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

// GNU -M compares the first three letters case-insensitively; this covers
// both abbreviations ("Jan") and full names ("January"), and even forms
// like "Jan." or "Sept".
const MONTH_ABBR: [&[u8]; 12] = [
    b"jan", b"feb", b"mar", b"apr", b"may", b"jun",
    b"jul", b"aug", b"sep", b"oct", b"nov", b"dec",
];

fn parse_month(s: &[u8]) -> Option<usize> {
    let mut s = s;
    while s.first().is_some_and(|&b| b == b' ' || b == b'\t') { s = &s[1..]; }
    if s.len() < 3 { return None; }
    for (idx, abbr) in MONTH_ABBR.iter().enumerate() {
        if s[..3].eq_ignore_ascii_case(abbr) {
            return Some(idx + 1);
        }
    }
    None
}

fn cmp_month(a: &[u8], b: &[u8]) -> Ordering {
    match (parse_month(a), parse_month(b)) {
        (Some(a_month), Some(b_month)) => a_month.cmp(&b_month),
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
    }
}

// A small self-contained hash used for --random-sort. The per-process seed
// makes the resulting order vary between invocations; identical lines get
// identical keys so they still group together.
fn random_seed() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64).unwrap_or(0);
    let addr = &now as *const u64 as usize as u64;
    now ^ (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ addr.wrapping_mul(0xbf58476d1ce4e5b9)
}

fn random_hash(line: &[u8], seed: u64) -> u64 {
    let mut hash = seed ^ 0xcbf29ce484222325;
    for &byte in line {
        hash = (hash ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51afd7ed558ccd);
    hash ^= hash >> 33;
    hash
}

fn hex_digit(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some((b - b'0') as u32),
        b'a'..=b'f' => Some((b - b'a' + 10) as u32),
        b'A'..=b'F' => Some((b - b'A' + 10) as u32),
        _ => None,
    }
}

// strtold also accepts hexadecimal floating point constants such as 0x10
// and 0x1.8p2; GNU sort -g therefore treats them as numbers.
fn parse_hex_number(s: &[u8], negative: bool) -> Option<f64> {
    let mut i = 2;
    let mut mantissa = 0.0f64;
    let mut digits = 0usize;
    let mut fraction_digits = 0usize;
    while i < s.len() {
        let Some(d) = hex_digit(s[i]) else { break; };
        mantissa = mantissa * 16.0 + d as f64;
        digits += 1;
        i += 1;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() {
            let Some(d) = hex_digit(s[i]) else { break; };
            mantissa = mantissa * 16.0 + d as f64;
            digits += 1;
            fraction_digits += 1;
            i += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let mut exponent = -(fraction_digits as i32) * 4;
    if i < s.len() && (s[i] == b'p' || s[i] == b'P') {
        let mut j = i + 1;
        let mut sign = 1i32;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            if s[j] == b'-' { sign = -1; }
            j += 1;
        }
        let first = j;
        let mut value = 0i32;
        while j < s.len() && s[j].is_ascii_digit() {
            value = value.saturating_mul(10).saturating_add((s[j] - b'0') as i32);
            j += 1;
        }
        if j > first {
            exponent = exponent.saturating_add(sign.saturating_mul(value));
        }
    }
    let value = if exponent > 1024 {
        f64::INFINITY
    } else if exponent < -1100 {
        0.0
    } else {
        mantissa * 2f64.powi(exponent)
    };
    Some(if negative { -value } else { value })
}

fn parse_general(s: &[u8]) -> (GeneralClass, f64) {
    let mut i = 0;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let start = i;
    let negative = if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        let neg = s[i] == b'-';
        i += 1;
        neg
    } else {
        false
    };
    let rest = &s[i..];
    if ascii_ci_prefix(rest, b"inf") {
        return (GeneralClass::Number, if negative { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    if ascii_ci_prefix(rest, b"nan") {
        return (GeneralClass::Nan, f64::NAN);
    }
    if rest.len() >= 2 && rest[0] == b'0' && (rest[1] == b'x' || rest[1] == b'X') {
        if let Some(value) = parse_hex_number(rest, negative) {
            return (GeneralClass::Number, value);
        }
    }

    let mut seen_digit = false;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
        seen_digit = true;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
            seen_digit = true;
        }
    }
    if seen_digit && i < s.len() && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'-' || s[j] == b'+') {
            j += 1;
        }
        let exp_start = j;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    if !seen_digit || start == i {
        return (GeneralClass::NoNumber, 0.0);
    }
    let text = std::str::from_utf8(&s[start..i]).unwrap_or("0");
    let value = text.parse::<f64>().unwrap_or(0.0);
    (GeneralClass::Number, value)
}

fn cmp_general(a: &[u8], b: &[u8]) -> Ordering {
    let (class_a, value_a) = parse_general(a);
    let (class_b, value_b) = parse_general(b);
    class_a.cmp(&class_b).then_with(|| {
        if class_a == GeneralClass::Number {
            value_a.partial_cmp(&value_b).unwrap_or(Ordering::Equal)
        } else {
            Ordering::Equal
        }
    })
}

fn parse_numeric(s: &[u8]) -> f64 {
    let mut start = 0;
    while start < s.len() && (s[start] == b' ' || s[start] == b'\t') { start += 1; }
    let mut end = start;
    if end < s.len() && (s[end] == b'-' || s[end] == b'+') { end += 1; }
    let mut had_digit = false;
    while end < s.len() && s[end].is_ascii_digit() { end += 1; had_digit = true; }
    if end < s.len() && s[end] == b'.' {
        end += 1;
        while end < s.len() && s[end].is_ascii_digit() { end += 1; had_digit = true; }
    }
    if had_digit {
        std::str::from_utf8(&s[start..end]).unwrap_or("0").parse().unwrap_or(0.0)
    } else { 0.0 }
}

fn parse_human(s: &[u8]) -> f64 {
    let val = parse_numeric(s);
    let mut end = 0;
    while end < s.len() && (s[end].is_ascii_digit() || s[end] == b'.' || s[end] == b'-' || s[end] == b'+' || s[end] == b' ' || s[end] == b'\t') { end += 1; }
    if end < s.len() {
        match s[end].to_ascii_uppercase() {
            b'K' => val * 1024.0,
            b'M' => val * 1024.0 * 1024.0,
            b'G' => val * 1024.0 * 1024.0 * 1024.0,
            b'T' => val * 1024.0 * 1024.0 * 1024.0 * 1024.0,
            _ => val,
        }
    } else { val }
}

fn field_bounds(line: &[u8], sep: Option<u8>) -> Vec<(usize, usize)> {
    // Return (start, end) byte ranges for each field (1-based conceptually)
    let mut fields: Vec<(usize, usize)> = Vec::new();
    if let Some(sep) = sep {
        let mut start = 0;
        for i in 0..line.len() {
            if line[i] == sep {
                fields.push((start, i));
                start = i + 1;
            }
        }
        fields.push((start, line.len()));
    } else {
        // Default separator: leading blanks are significant and belong to
        // the field that follows them (GNU sort behavior).  Field 1 starts
        // at byte 0; each later field starts where the previous one ended.
        let n = line.len();
        if n == 0 { return fields; }
        let mut start = 0usize;
        loop {
            let mut i = start;
            while i < n && (line[i] == b' ' || line[i] == b'\t') { i += 1; }
            while i < n && line[i] != b' ' && line[i] != b'\t' { i += 1; }
            fields.push((start, i));
            if i >= n { break; }
            start = i;
        }
    }
    fields
}

fn extract_key<'a>(line: &'a [u8], key: &KeySpec, opts: &Options) -> &'a [u8] {
    let fields = field_bounds(line, opts.separator);
    let nfields = fields.len();
    let sfi = key.start_field.saturating_sub(1);
    if sfi >= nfields { return b""; }
    let (sf_start, sf_end) = fields[sfi];
    let skip = |start: usize, end: usize| -> usize {
        if opts.ignore_blanks || key.ignore_blanks {
            let mut p = start;
            while p < end && (line[p] == b' ' || line[p] == b'\t') { p += 1; }
            p
        } else {
            start
        }
    };
    let eff_start = skip(sf_start, sf_end);
    let start_char_idx = key.start_char.saturating_sub(1);
    let mut s_off = eff_start + start_char_idx.min(sf_end.saturating_sub(eff_start));
    // Numeric conversions ignore leading blanks, and GNU's --debug marks
    // only the converted part of such a key.
    let numeric_key = key.numeric
        || key.general
        || matches!(opts.mode, Mode::Numeric | Mode::GeneralNumeric | Mode::Human);
    if numeric_key {
        while s_off < sf_end && (line[s_off] == b' ' || line[s_off] == b'\t') {
            s_off += 1;
        }
    }

    let e_off = if let Some(ef) = key.end_field {
        let efi = ef.saturating_sub(1);
        if efi >= nfields {
            line.len()
        } else {
            let (ef_start, ef_end) = fields[efi];
            let eff_end_start = skip(ef_start, ef_end);
            match key.end_char {
                None => ef_end,
                Some(ec) => {
                    let ec_idx = ec.saturating_sub(1);
                    (eff_end_start + (ec_idx + 1).min(ef_end.saturating_sub(eff_end_start))).min(ef_end)
                }
            }
        }
    } else {
        // -kF with no end extends to the end of the line
        line.len()
    };

    if s_off >= e_off || s_off >= line.len() { b"" } else { &line[s_off..e_off.min(line.len())] }
}

// GNU -d considers only blanks (space/tab) and alphanumeric bytes; all
// other bytes are skipped on both sides.  Remaining ties are resolved by
// the caller's full-byte last-resort comparison.
fn cmp_dictionary(a: &[u8], b: &[u8], ignore_case: bool) -> Ordering {
    let significant = |b: u8| b.is_ascii_alphanumeric() || b == b' ' || b == b'\t';
    let mut ai = 0usize;
    let mut bi = 0usize;
    loop {
        while ai < a.len() && !significant(a[ai]) { ai += 1; }
        while bi < b.len() && !significant(b[bi]) { bi += 1; }
        let (Some(&ac), Some(&bc)) = (a.get(ai), b.get(bi)) else {
            return a.get(ai).is_some().cmp(&b.get(bi).is_some());
        };
        let ac = if ignore_case { ac.to_ascii_lowercase() } else { ac };
        let bc = if ignore_case { bc.to_ascii_lowercase() } else { bc };
        let ord = ac.cmp(&bc);
        if ord != Ordering::Equal { return ord; }
        ai += 1;
        bi += 1;
    }
}

fn cmp_mode(a: &[u8], b: &[u8], mode: Mode, ignore_case: bool) -> Ordering {
    match mode {
        Mode::Default => {
            if ignore_case {
                a.iter().map(u8::to_ascii_uppercase).cmp(b.iter().map(u8::to_ascii_uppercase))
            } else {
                a.cmp(b)
            }
        }
        Mode::Dictionary => cmp_dictionary(a, b, ignore_case),
        Mode::Numeric => parse_numeric(a).partial_cmp(&parse_numeric(b)).unwrap_or(Ordering::Equal),
        Mode::GeneralNumeric => cmp_general(a, b),
        Mode::Human => parse_human(a).partial_cmp(&parse_human(b)).unwrap_or(Ordering::Equal),
        Mode::Version => cmp_version(a, b),
        Mode::Month => cmp_month(a, b),
    }
}

// GNU version sort gives '~' a rank below end-of-string, places other
// punctuation after alphanumerics, and orders equal numbers with more
// leading zeros first.
fn version_rank(b: u8) -> (u8, u8) {
    match b {
        b'~' => (0, 0),
        b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => (2, b),
        _ => (3, b),
    }
}

const VERSION_END: (u8, u8) = (1, 0);

fn cmp_version(a: &[u8], b: &[u8]) -> Ordering {
    let mut ai = 0usize;
    let mut bi = 0usize;
    while ai < a.len() && bi < b.len() {
        if a[ai].is_ascii_digit() && b[bi].is_ascii_digit() {
            let as_ = ai;
            let bs = bi;
            while ai < a.len() && a[ai].is_ascii_digit() { ai += 1; }
            while bi < b.len() && b[bi].is_ascii_digit() { bi += 1; }
            let an = &a[as_..ai];
            let bn = &b[bs..bi];
            let av = &an[an.iter().position(|&c| c != b'0').unwrap_or(an.len())..];
            let bv = &bn[bn.iter().position(|&c| c != b'0').unwrap_or(bn.len())..];
            let value_cmp = av.len().cmp(&bv.len()).then_with(|| av.cmp(bv));
            if value_cmp != Ordering::Equal { return value_cmp; }
            let zero_cmp = (bn.len() - bv.len()).cmp(&(an.len() - av.len()));
            if zero_cmp != Ordering::Equal { return zero_cmp; }
            continue;
        }

        let ra_start = ai;
        let rb_start = bi;
        while ai < a.len() && !a[ai].is_ascii_digit() { ai += 1; }
        while bi < b.len() && !b[bi].is_ascii_digit() { bi += 1; }
        let ra = &a[ra_start..ai];
        let rb = &b[rb_start..bi];
        let mut j = 0usize;
        while j < ra.len() && j < rb.len() {
            let ord = version_rank(ra[j]).cmp(&version_rank(rb[j]));
            if ord != Ordering::Equal { return ord; }
            j += 1;
        }
        if j == ra.len() && j < rb.len() {
            let ord = VERSION_END.cmp(&version_rank(rb[j]));
            if ord != Ordering::Equal { return ord; }
        } else if j < ra.len() && j == rb.len() {
            let ord = version_rank(ra[j]).cmp(&VERSION_END);
            if ord != Ordering::Equal { return ord; }
        }
    }

    match (ai < a.len(), bi < b.len()) {
        (false, false) => Ordering::Equal,
        (false, true) => VERSION_END.cmp(&version_rank(b[bi])),
        (true, false) => version_rank(a[ai]).cmp(&VERSION_END),
        (true, true) => Ordering::Equal,
    }
}

fn leading_blanks(s: &[u8]) -> &[u8] {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t') { i += 1; }
    &s[i..]
}

fn primary_cmp(a: &[u8], b: &[u8], opts: &Options) -> Ordering {
    if !opts.keys.is_empty() {
        for key in &opts.keys {
            let ka = extract_key(a, key, opts);
            let kb = extract_key(b, key, opts);
            let mode = if key.numeric {
                Mode::Numeric
            } else if key.dictionary {
                Mode::Dictionary
            } else if key.general {
                Mode::GeneralNumeric
            } else if key.month {
                Mode::Month
            } else {
                opts.mode
            };
            let mut cmp = cmp_mode(ka, kb, mode, opts.ignore_case);
            if key.reverse { cmp = cmp.reverse(); }
            if cmp != Ordering::Equal {
                return if opts.reverse { cmp.reverse() } else { cmp };
            }
        }
        Ordering::Equal
    } else {
        let (a, b) = if opts.ignore_blanks {
            (leading_blanks(a), leading_blanks(b))
        } else {
            (a, b)
        };
        let mut cmp = cmp_mode(a, b, opts.mode, opts.ignore_case);
        if opts.reverse { cmp = cmp.reverse(); }
        cmp
    }
}

fn compare_lines(a: &[u8], b: &[u8], opts: &Options) -> Ordering {
    let a_content = strip_delim(a, opts.zero_terminated);
    let b_content = strip_delim(b, opts.zero_terminated);
    let cmp = primary_cmp(a_content, b_content, opts);
    if cmp != Ordering::Equal || opts.unique || opts.stable {
        return cmp;
    }
    // GNU's last-resort comparison is a raw bytewise comparison of the whole
    // lines; -f and -b only affect the primary (key) comparison.  With -f this
    // breaks folded ties by the original bytes ("A" before "a" in the C
    // locale), and with -b leading blanks still take part in the tie-break.
    // It is reversed along with the rest when -r is in effect, and is skipped
    // by -s and -u.
    let last = a_content.cmp(b_content);
    if opts.reverse { last.reverse() } else { last }
}

fn emit_debug_locale(opts: &Options) {
    eprintln!("sort: text ordering performed using simple byte comparison");
    if matches!(opts.mode, Mode::Numeric | Mode::GeneralNumeric | Mode::Human)
        || opts.keys.iter().any(|k| k.numeric || k.general)
    {
        eprintln!("sort: numbers use '.' as a decimal point in this locale");
    }
}

fn write_marks<W: Write>(writer: &mut W, content: &[u8], from: usize, to: usize) -> io::Result<()> {
    let mut marks = vec![b' '; content.len().max(1)];
    for i in from..to.min(marks.len()) {
        marks[i] = b'_';
    }
    writer.write_all(&marks)?;
    writer.write_all(b"\n")
}

// GNU --debug interleaves the annotation with the sorted lines on stdout;
// locale comments go to stderr.
fn emit_debug_line<W: Write>(writer: &mut W, line: &[u8], opts: &Options) -> io::Result<()> {
    let content = strip_delim(line, opts.zero_terminated);
    writer.write_all(content)?;
    writer.write_all(b"\n")?;

    let keyed = !opts.keys.is_empty()
        || opts.ignore_blanks
        || opts.ignore_case
        || opts.mode != Mode::Default;
    if keyed {
        if opts.keys.is_empty() {
            let used = if opts.ignore_blanks { leading_blanks(content) } else { content };
            let pad = used.as_ptr() as usize - content.as_ptr() as usize;
            write_marks(writer, content, pad, pad + used.len())?;
        } else {
            for key in &opts.keys {
                let k = extract_key(content, key, opts);
                if k.is_empty() { continue; }
                let start = k.as_ptr() as usize - content.as_ptr() as usize;
                write_marks(writer, content, start, start + k.len())?;
            }
        }
        write_marks(writer, content, 0, content.len())?;
    } else {
        write_marks(writer, content, 0, content.len())?;
    }
    Ok(())
}

fn strip_delim(line: &[u8], zero: bool) -> &[u8] {
    let mut s = line;
    let delim = if zero { b'\0' } else { b'\n' };
    if s.last() == Some(&delim) { s = &s[..s.len()-1]; }
    if !zero && s.last() == Some(&b'\r') { s = &s[..s.len()-1]; }
    s
}

fn equal_for_unique(a: &[u8], b: &[u8], opts: &Options) -> bool {
    let a_content = strip_delim(a, opts.zero_terminated);
    let b_content = strip_delim(b, opts.zero_terminated);
    primary_cmp(a_content, b_content, opts) == Ordering::Equal
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("sort: {}", e.msg);
            if e.try_help {
                eprintln!("Try 'sort --help' for more information.");
            }
            return ExitCode::from(e.code);
        }
    };

    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };

    let read_input = |lines: &mut Vec<Vec<u8>>, path: Option<&PathBuf>, delim: u8| -> io::Result<()> {
        let mut reader: Box<dyn BufRead> = match path {
            Some(p) if p.as_os_str() != "-" => Box::new(BufReader::new(File::open(p)?)),
            _ => Box::new(BufReader::new(io::stdin().lock())),
        };
        loop {
            let mut line = Vec::new();
            let n = reader.read_until(delim, &mut line)?;
            if n == 0 { break; }
            lines.push(line);
        }
        Ok(())
    };

    if opts.check != CheckMode::None {
        if opts.files.len() > 1 {
            eprintln!("sort: extra operand '{}' not allowed with -c", opts.files[1].display());
            return ExitCode::from(2);
        }
        if opts.output.is_some() {
            eprintln!("sort: options '-co' are incompatible");
            return ExitCode::from(2);
        }
        let mut inputs: Vec<(String, Vec<Vec<u8>>)> = Vec::new();
        if opts.files.is_empty() {
            let mut lines = Vec::new();
            if let Err(e) = read_input(&mut lines, None, delim) {
                eprintln!("sort: read error: {}", e);
                return ExitCode::from(1);
            }
            inputs.push(("-".to_string(), lines));
        } else {
            let path = &opts.files[0];
            let mut lines = Vec::new();
            if let Err(e) = read_input(&mut lines, Some(path), delim) {
                eprintln!("sort: cannot read '{}': {}", path.display(), e);
                return ExitCode::from(1);
            }
            inputs.push((path.display().to_string(), lines));
        }
        for (name, lines) in &inputs {
            for i in 1..lines.len() {
                let prev = &lines[i - 1];
                let cur = &lines[i];
                let disorder = (opts.unique && equal_for_unique(prev, cur, &opts))
                    || compare_lines(prev, cur, &opts) == Ordering::Greater;
                if disorder {
                    if opts.check == CheckMode::DiagnoseFirst {
                        let content = strip_delim(cur, opts.zero_terminated);
                        let mut err = io::stderr().lock();
                        let _ = write!(err, "sort: {}:{}: disorder: ", name, i + 1);
                        let _ = err.write_all(content);
                        let _ = err.write_all(&[delim]);
                    }
                    return ExitCode::from(1);
                }
            }
        }
        return ExitCode::from(0);
    }

    let mut lines: Vec<Vec<u8>> = Vec::new();
    if !opts.merge && opts.files.is_empty() {
        if let Err(e) = read_input(&mut lines, None, delim) { eprintln!("sort: read error: {}", e); return ExitCode::from(1); }
    } else if !opts.merge {
        for f in &opts.files {
            if let Err(e) = read_input(&mut lines, Some(f), delim) { eprintln!("sort: cannot read '{}': {}", f.display(), e); return ExitCode::from(1); }
        }
    }

    let mut writer: Box<dyn Write> = match &opts.output {
        Some(p) if p.as_os_str() != "-" => match File::create(p) {
            Ok(f) => Box::new(BufWriter::new(f)),
            Err(e) => { eprintln!("sort: cannot create '{}': {}", p.display(), e); return ExitCode::from(1); }
        },
        _ => Box::new(BufWriter::new(io::stdout().lock())),
    };

    let write_line = |writer: &mut Box<dyn Write>, line: &[u8]| -> io::Result<()> {
        writer.write_all(line)?;
        if line.last() != Some(&delim) {
            writer.write_all(&[delim])?;
        }
        Ok(())
    };

    if opts.merge {
        let mut inputs: Vec<Vec<Vec<u8>>> = Vec::new();
        if opts.files.is_empty() {
            let mut v = Vec::new();
            if let Err(e) = read_input(&mut v, None, delim) {
                eprintln!("sort: read error: {}", e);
                return ExitCode::from(1);
            }
            inputs.push(v);
        } else {
            for f in &opts.files {
                let mut v = Vec::new();
                if let Err(e) = read_input(&mut v, Some(f), delim) {
                    eprintln!("sort: cannot read '{}': {}", f.display(), e);
                    return ExitCode::from(1);
                }
                inputs.push(v);
            }
        }
        if opts.debug { emit_debug_locale(&opts); }
        let mut indices = vec![0usize; inputs.len()];
        let mut prev: Option<Vec<u8>> = None;
        loop {
            let mut best: Option<usize> = None;
            for (idx, input) in inputs.iter().enumerate() {
                if indices[idx] >= input.len() { continue; }
                best = match best {
                    None => Some(idx),
                    Some(b) if compare_lines(&inputs[b][indices[b]], &input[indices[idx]], &opts) == Ordering::Greater => Some(idx),
                    Some(b) => Some(b),
                };
            }
            let Some(idx) = best else { break; };
            let line = &inputs[idx][indices[idx]];
            indices[idx] += 1;
            if opts.unique && prev.as_deref().is_some_and(|p| equal_for_unique(p, line, &opts)) {
                continue;
            }
            let result = if opts.debug {
                emit_debug_line(&mut writer, line, &opts)
            } else {
                write_line(&mut writer, line)
            };
            if let Err(e) = result { eprintln!("sort: {}", e); return ExitCode::from(1); }
            if opts.unique { prev = Some(line.clone()); }
        }
        return ExitCode::from(0);
    }

    if opts.random {
        let seed = random_seed();
        lines.sort_by(|a, b| random_hash(a, seed).cmp(&random_hash(b, seed)));
    } else {
        lines.sort_by(|a, b| compare_lines(a, b, &opts));
    }

    let mut output: Vec<Vec<u8>> = Vec::with_capacity(lines.len());
    if opts.unique {
        let mut prev: Option<Vec<u8>> = None;
        for line in &lines {
            let is_dup = if let Some(ref p) = prev { equal_for_unique(p, line, &opts) } else { false };
            if !is_dup {
                output.push(line.clone());
                prev = Some(line.clone());
            }
        }
    } else {
        for line in &lines { output.push(line.clone()); }
    }
    if opts.debug { emit_debug_locale(&opts); }
    for line in &output {
        let result = if opts.debug {
            emit_debug_line(&mut writer, line, &opts)
        } else {
            write_line(&mut writer, line)
        };
        if let Err(e) = result { eprintln!("sort: {}", e); return ExitCode::from(1); }
    }

    ExitCode::from(0)
}
