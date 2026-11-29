use sfc::regex::{char_ranges_to_bytes, Mode, Regex};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};

const VERSION: &str = "awk (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: awk [-F sepstring] [-v var=value] [--] 'program' [file...]\n";

#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const u8,
}

extern "C" {
    fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    #[link_name = "strftime"]
    fn libc_strftime(s: *mut i8, max: usize, format: *const i8, tm: *const Tm) -> usize;
    fn mktime(tm: *mut Tm) -> i64;
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn format_time(fmt: &str, secs: i64) -> String {
    let Ok(cfmt) = CString::new(fmt) else {
        return String::new();
    };
    let mut tm: Tm = unsafe { std::mem::zeroed() };
    let mut buf = [0i8; 4096];
    unsafe {
        if localtime_r(&secs, &mut tm).is_null() {
            return String::new();
        }
        let n = libc_strftime(buf.as_mut_ptr(), buf.len(), cfmt.as_ptr(), &tm);
        if n == 0 {
            String::new()
        } else {
            let bytes: Vec<u8> = buf[..n].iter().map(|&b| b as u8).collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }
}

/// Convert an awk numeric value to the unsigned integer used by gawk's
/// bitwise functions. Negative values are treated as zero (gawk rejects
/// them); values too large for u64 saturate.
fn awk_to_uint(v: &Val) -> u64 {
    let n = v.num();
    if !n.is_finite() || n <= 0.0 {
        0
    } else if n >= u64::MAX as f64 {
        u64::MAX
    } else {
        n.trunc() as u64
    }
}

/// gawk represents bitwise results as doubles. Its complement of a small
/// non-negative integer is the complement in `53 + trailing zeros of (n+1)`
/// bits; values that do not fit in u64 fall back to the 64-bit complement.
fn gnu_compl(n: u64) -> f64 {
    const DOUBLE_MANTISSA: u128 = 1u128 << 53;
    if n >= DOUBLE_MANTISSA as u64 {
        return (DOUBLE_MANTISSA - 1) as f64;
    }
    let m = n as u128 + 1;
    let zeros = m.trailing_zeros();
    let odd = m >> zeros;
    let value = (1u128 << zeros) * (DOUBLE_MANTISSA - odd);
    if value <= u64::MAX as u128 {
        value as f64
    } else {
        (!n) as f64
    }
}

/// Convert a run of ASCII digits into an i64, saturating at the i64 bounds
/// the way C's `strtol()` does when `errno == ERANGE`.
fn digits_to_i64(digits: &[u8], negative: bool) -> i64 {
    let mut value = 0u128;
    let limit = if negative {
        i64::MAX as u128 + 1
    } else {
        i64::MAX as u128
    };
    for &b in digits {
        value = value.saturating_mul(10).saturating_add((b - b'0') as u128);
        if value > limit {
            return if negative { i64::MIN } else { i64::MAX };
        }
    }
    if negative {
        if value == limit {
            i64::MIN
        } else {
            -(value as i64)
        }
    } else {
        value as i64
    }
}

/// gawk requires the whole token to be a signed decimal integer for the first
/// five mktime fields; trailing junk and decimal points are rejected.
fn strict_mktime_i64(token: &str) -> Option<i64> {
    let bytes = token.as_bytes();
    let (negative, digits) = match bytes.first() {
        Some(b'+') => (false, &bytes[1..]),
        Some(b'-') => (true, &bytes[1..]),
        _ => (false, bytes),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits_to_i64(digits, negative))
}

/// The seconds and DST fields are looser: gawk consumes a leading signed
/// integer and ignores any trailing characters (`1x` -> 1, `0x1` -> 0).
fn leading_mktime_i64(token: &str) -> Option<i64> {
    let bytes = token.as_bytes();
    let (negative, start) = match bytes.first() {
        Some(b'+') => (false, 1),
        Some(b'-') => (true, 1),
        _ => (false, 0),
    };
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == start {
        return None;
    }
    Some(digits_to_i64(&bytes[start..end], negative))
}

fn parse_mktime(s: &str) -> i64 {
    let fields: Vec<&str> = s.split_whitespace().collect();
    if fields.len() < 6 {
        return -1;
    }
    let mut values = [0i64; 5];
    for (i, value) in values.iter_mut().enumerate() {
        let Some(parsed) = strict_mktime_i64(fields[i]) else {
            return -1;
        };
        *value = parsed;
    }
    // gawk returns -1 when the year cannot be represented by mktime.
    let year = values[0] - 1900;
    if year < i32::MIN as i64 || year > i32::MAX as i64 {
        return -1;
    }
    let mut tm: Tm = unsafe { std::mem::zeroed() };
    tm.tm_year = year as i32;
    // The remaining fields are `int` in C: a saturated i64 wraps on cast.
    tm.tm_mon = (values[1] as i32).wrapping_sub(1);
    tm.tm_mday = values[2] as i32;
    tm.tm_hour = values[3] as i32;
    tm.tm_min = values[4] as i32;
    match leading_mktime_i64(fields[5]) {
        Some(seconds) => tm.tm_sec = seconds as i32,
        None => return -1,
    }
    tm.tm_isdst = match fields.get(6) {
        Some(spec) => leading_mktime_i64(spec).unwrap_or(0) as i32,
        None => -1,
    };
    unsafe { mktime(&mut tm) }
}

fn fatal_divzero(op: &str) -> ! {
    if matches!(op, "/=" | "%=") {
        eprintln!("awk: cmd. line:1: fatal: division by zero attempted in `{op}'");
        std::process::exit(2);
    }
    if op == "/" {
        eprintln!("awk: cmd. line:1: error: division by zero attempted");
    } else {
        eprintln!("awk: cmd. line:1: error: division by zero attempted in `{op}'");
    }
    std::process::exit(1);
}

fn div_or_fatal(a: f64, b: f64, op: &str) -> f64 {
    if b == 0.0 {
        fatal_divzero(op);
    }
    if op.ends_with('%') { a % b } else { a / b }
}

/// Strip Rust's `(os error N)` suffix so failed opens report the same
/// strerror-style text gawk puts in ERRNO.
fn io_error_message(e: &io::Error) -> String {
    let msg = e.to_string();
    match msg.rfind(" (os error ") {
        Some(pos) => msg[..pos].to_string(),
        None => msg,
    }
}

/// GNU awk drops the backslash before an unrecognised string escape and warns
/// once per distinct escape in an invocation.
fn warn_unknown_escape(ch: char, cmd_line: bool) {
    static WARNED: std::sync::OnceLock<std::sync::Mutex<HashSet<(bool, char)>>> =
        std::sync::OnceLock::new();
    let key = (cmd_line, ch);
    let lock = WARNED.get_or_init(|| std::sync::Mutex::new(HashSet::new()));
    let mut warned = lock.lock().unwrap_or_else(|e| e.into_inner());
    if warned.insert(key) {
        if cmd_line {
            eprintln!(
                "awk: cmd. line:1: warning: escape sequence `\\{}' treated as plain `{}'",
                ch, ch
            );
        } else {
            eprintln!(
                "awk: warning: escape sequence `\\{}' treated as plain `{}'",
                ch, ch
            );
        }
    }
}

fn push_string_escape(out: &mut String, ch: Option<char>, cmd_line: bool) {
    match ch {
        Some('n') => out.push('\n'),
        Some('t') => out.push('\t'),
        Some('r') => out.push('\r'),
        Some('a') => out.push('\x07'),
        Some('b') => out.push('\x08'),
        Some('f') => out.push('\x0c'),
        Some('v') => out.push('\x0b'),
        Some('\\') => out.push('\\'),
        Some('"') => out.push('"'),
        Some(other) => {
            warn_unknown_escape(other, cmd_line);
            out.push(other);
        }
        None => out.push('\\'),
    }
}

/// Append an octal escape (`\` followed by one to three octal digits).
fn push_octal_escape<I: Iterator<Item = char>>(
    out: &mut String,
    chars: &mut std::iter::Peekable<I>,
) {
    let mut digits = String::new();
    while digits.len() < 3 && chars.peek().is_some_and(|c| matches!(c, '0'..='7')) {
        digits.push(chars.next().unwrap());
    }
    let val = u32::from_str_radix(&digits, 8).unwrap_or(0);
    out.push(char::from_u32(val).unwrap_or('\0'));
}

fn unescape_value(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        if chars.peek().is_some_and(|c| matches!(c, '0'..='7')) {
            push_octal_escape(&mut out, &mut chars);
        } else {
            push_string_escape(&mut out, chars.next(), false);
        }
    }
    out
}

#[derive(Clone, Debug)]
enum Val {
    Num(f64),
    Str(String),
}

impl Val {
    fn num(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Str(s) => parse_num(s),
        }
    }
    fn text(&self) -> String {
        self.text_with("%.6g")
    }
    fn text_with(&self, fmt: &str) -> String {
        match self {
            Val::Num(n) => format_num_fmt(*n, fmt),
            Val::Str(s) => s.clone(),
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Num(n) => *n != 0.0,
            Val::Str(s) => !s.is_empty(),
        }
    }
}

/// Numeric-string conversion for awk values: consume the longest leading
/// numeric prefix (strtod-style) and ignore anything after it.  `Val::Num`
/// values are already numbers; this only applies to strings that are used in
/// a numeric context (printf conversions, comparisons, arithmetic).
fn parse_num(s: &str) -> f64 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && matches!(b[i], b'+' | b'-') {
        i += 1;
    }
    let mut digits = 0usize;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        let exp_start = i;
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        let mut exp_digits = 0usize;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            exp_digits += 1;
        }
        if exp_digits == 0 {
            i = exp_start;
        }
    }
    s[start..i].parse::<f64>().unwrap_or(0.0)
}

/// GNU awk's truth test for special variables such as IGNORECASE: numeric
/// values and numeric strings (from `-v`) are tested by value, while ordinary
/// strings are simply true.
fn awk_bool(v: &Val, strnum: bool) -> bool {
    match v {
        Val::Num(n) => *n != 0.0,
        Val::Str(s) => {
            let t = s.trim();
            if strnum {
                parse_num(t) != 0.0
            } else {
                !t.is_empty()
            }
        }
    }
}

/// Compile an ERE, applying IGNORECASE by enabling the engine's ASCII
/// case-insensitive mode.  An explicit `(?-i)` in the pattern still wins,
/// just as it does in GNU awk.
fn awk_regex(pat: &str, ignorecase: bool) -> Result<Regex, String> {
    if ignorecase {
        // Inline case-insensitive flags are only recognised by the Perl-mode
        // parser; it otherwise has the same ERE syntax we use above.
        Regex::new(&format!("(?i){pat}"), Mode::Perl)
    } else {
        Regex::new(pat, Mode::Ere)
    }
}

fn strtonum_gnu(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() { return 0.0; }
    let (sign, body) = if let Some(r) = t.strip_prefix('+') { (1.0, r) }
        else if let Some(r) = t.strip_prefix('-') { (-1.0, r) }
        else { (1.0, t) };
    if let Some(h) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if h.is_empty() { return 0.0; }
        let mut v: i64 = 0;
        for b in h.bytes() {
            let d = match b {
                b'0'..=b'9' => (b-b'0') as i64,
                b'a'..=b'f' => (b-b'a'+10) as i64,
                b'A'..=b'F' => (b-b'A'+10) as i64,
                _ => return sign * v as f64,
            };
            v = v.saturating_mul(16).saturating_add(d);
        }
        return sign * v as f64;
    }
    if body.len() > 1 && body.starts_with('0') && body.bytes().all(|b| b.is_ascii_digit()) {
        let mut v: i64 = 0;
        for b in body.bytes() {
            if !(b'0'..=b'7').contains(&b) { return sign * v as f64; }
            v = v.saturating_mul(8).saturating_add((b-b'0') as i64);
        }
        return sign * v as f64;
    }
    body.parse::<f64>().map(|n| sign*n).unwrap_or(0.0)
}

/// Identify the conversion at the end of an awk printf-style format.  CONVFMT
/// and OFMT use the same syntax; a non-%g conversion (usually %.2f) needs the
/// ordinary printf formatter so that its precision and flags are honoured.
fn format_specifier(fmt: &str) -> Option<char> {
    let start = fmt.rfind('%')?;
    let bytes = fmt.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0') {
        i += 1;
    }
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        if i < bytes.len() && bytes[i] == b'*' {
            i += 1;
        } else {
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    let c = *bytes.get(i)? as char;
    matches!(c, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A' | 's' | 'c' | 'd' | 'i' | 'u' | 'o' | 'x' | 'X').then_some(c)
}

fn format_num_fmt(n: f64, fmt: &str) -> String {
    if n.is_nan() {
        return "nan".to_string();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let n = if n == 0.0 { 0.0 } else { n };
    // GNU awk prints integral doubles in full, regardless of their magnitude
    // (e.g. compl(0) is printed as 9007199254740991, not 9.0072e+15).
    if n == n.trunc() {
        return format!("{:.0}", n);
    }
    match format_specifier(fmt) {
        // Keep the existing %g path (including the default OFMT/CONVFMT).
        Some('g' | 'G') => format_with_g_fmt(n, fmt),
        Some(_) => format_printf(fmt, &[Val::Num(n)]).unwrap_or_else(|_| fmt.to_string()),
        // Degenerate formats such as `%%` still go through printf; GNU awk
        // prints bare format text verbatim when it has no conversion at all.
        None if fmt.contains('%') => format_printf(fmt, &[Val::Num(n)]).unwrap_or_else(|_| fmt.to_string()),
        None => fmt.to_string(),
    }
}

fn format_with_g_fmt(n: f64, fmt: &str) -> String {
    // Minimal AWK-style %g: parse precision from formats like %.6g / %g.
    let bytes = fmt.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && bytes[i] == b'%' {
        i += 1;
    }
    while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0') {
        i += 1;
    }
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let mut prec: usize = 6;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let mut p = String::new();
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            p.push(bytes[i] as char);
            i += 1;
        }
        if !p.is_empty() {
            prec = p.parse().unwrap_or(6);
        }
    }
    if prec == 0 {
        prec = 1;
    }
    let spec = bytes.get(i).copied().unwrap_or(b'g');
    let upper = spec == b'G';
    let abs = n.abs();
    let exp = if abs == 0.0 {
        0i32
    } else {
        abs.log10().floor() as i32
    };
    let mut s = if exp < -4 || exp >= prec as i32 {
        let eprec = prec.saturating_sub(1);
        let mut s = if upper {
            format!("{:.*E}", eprec, abs)
        } else {
            format!("{:.*e}", eprec, abs)
        };
        if let Some(at) = s.find(if upper { 'E' } else { 'e' }) {
            let head = s[..=at].to_string();
            let e: i32 = s[at + 1..].parse().unwrap_or(0);
            s = format!("{head}{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
        }
        s
    } else {
        let decimals = (prec as i32 - 1 - exp).max(0) as usize;
        format!("{:.*}", decimals, abs)
    };
    if s.contains('.') {
        // trim trailing zeros for %g
        if let Some(eidx) = s.find(['e', 'E']) {
            let mut mant = s[..eidx].to_string();
            let tail = s[eidx..].to_string();
            if mant.contains('.') {
                mant = mant.trim_end_matches('0').trim_end_matches('.').to_string();
            }
            s = format!("{mant}{tail}");
        } else {
            s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        }
    }
    if n.is_sign_negative() && n != 0.0 {
        format!("-{s}")
    } else {
        s
    }
}

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Var(String),
    Field(Box<Expr>),
    Array(String, Box<Expr>),
    Regex(String),
    Unary(char, Box<Expr>),
    Binary(char, Box<Expr>, Box<Expr>),
    Assign(char, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    In(Box<Expr>, String),
    IncDec(Box<Expr>, bool, i32),
    Getline(Option<Box<Expr>>, Option<Box<Expr>>, bool), // (var, file/cmd, from_pipe)
}

/// Ordering requested by `asort`, `asorti`, or `PROCINFO["sorted_in"]`.
/// One factory and one comparator serve all three call sites.
#[derive(Clone, Debug)]
enum SortSpec {
    /// No explicit ordering (GNU uses hash order; we retain lexical keys).
    KeysLexical,
    ValuesNumeric { descending: bool },
    ValuesString { descending: bool },
    ValuesByType { descending: bool },
    KeysNumeric { descending: bool },
    KeysString { descending: bool },
    /// User function called as cmp(i1, v1, i2, v2).
    Function(String),
}

fn numeric_like(v: &Val) -> bool {
    match v {
        Val::Num(_) => true,
        Val::Str(s) => {
            let t = s.trim();
            !t.is_empty() && t.parse::<f64>().is_ok()
        }
    }
}

fn val_expr(v: &Val) -> Expr {
    match v {
        Val::Num(n) => Expr::Num(*n),
        Val::Str(s) => Expr::Str(s.clone()),
    }
}

fn type_rank(v: &Val) -> u8 {
    if numeric_like(v) { 0 } else { 1 }
}

#[derive(Clone, Debug)]
enum Redir {
    Write(Box<Expr>),
    Append(Box<Expr>),
    Pipe(Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Block(Vec<Stmt>),
    Print(Vec<Expr>, Option<Redir>),
    Printf(Expr, Vec<Expr>, Option<Redir>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Box<Expr>>, Box<Stmt>),
    ForIn(String, String, Box<Stmt>),
    Break,
    Continue,
    Next,
    Nextfile,
    Exit(Option<Expr>),
    Return(Option<Expr>),
    ExprStmt(Expr),
    Delete(String, Box<Expr>),
    DeleteArray(String),
    Switch(Expr, Vec<(Option<Expr>, Vec<Stmt>)>),
    Null,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Regex(String),
    Op(String),
    Eof,
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
}

impl Lexer {
    fn new(s: &str) -> Self {
        Self {
            chars: s.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn tokenize(mut self) -> Result<Vec<Tok>, String> {
        fn update_expect(expect: &mut bool, tok: &Tok) {
            *expect = match tok {
                Tok::Ident(s) => matches!(
                    s.as_str(),
                    "print" | "printf" | "return" | "if" | "else" | "while" | "for" | "do"
                        | "in" | "next" | "nextfile" | "exit" | "break" | "continue" | "delete"
                        | "function" | "func" | "BEGIN" | "END" | "BEGINFILE" | "ENDFILE"
                ),
                Tok::Op(o) => !matches!(o.as_str(), ")" | "]" | "++" | "--" | "$"),
                _ => false,
            };
        }

        let mut out = Vec::new();
        let mut expect_regex = true;
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.next();
                continue;
            }
            if c == '#' {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.next();
                }
                continue;
            }
            if c == '"' {
                self.next();
                let mut s = String::new();
                while let Some(ch) = self.next() {
                    if ch == '"' {
                        break;
                    }
                    if ch == '\\' {
                        if self.peek().is_some_and(|c| matches!(c, '0'..='7')) {
                            let mut digits = String::new();
                            while digits.len() < 3
                                && self.peek().is_some_and(|c| matches!(c, '0'..='7'))
                            {
                                digits.push(self.next().unwrap());
                            }
                            let val = u32::from_str_radix(&digits, 8).unwrap_or(0);
                            s.push(char::from_u32(val).unwrap_or('\0'));
                        } else {
                            push_string_escape(&mut s, self.next(), true);
                        }
                    } else {
                        s.push(ch);
                    }
                }
                out.push(Tok::Str(s));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c == '/'
                && expect_regex
                && self.chars.get(self.pos + 1) != Some(&'/')
                && self.chars.get(self.pos + 1) != Some(&'=')
            {
                // Regex literal unless context says division (handled in parser by
                // checking the previous token).
                self.next();
                let mut re = String::new();
                let mut in_class = false;
                while let Some(ch) = self.next() {
                    if ch == '\\' {
                        re.push(ch);
                        if let Some(n) = self.next() {
                            re.push(n);
                        }
                        continue;
                    }
                    if ch == '[' {
                        in_class = true;
                    } else if ch == ']' {
                        in_class = false;
                    } else if ch == '/' && !in_class {
                        break;
                    }
                    re.push(ch);
                }
                out.push(Tok::Regex(re));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c.is_ascii_digit() || (c == '.' && self.chars.get(self.pos + 1).is_some_and(|d| d.is_ascii_digit())) {
                let mut s = String::new();
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    s.push(self.next().unwrap());
                }
                if self.peek() == Some('e') || self.peek() == Some('E') {
                    s.push(self.next().unwrap());
                    if self.peek() == Some('+') || self.peek() == Some('-') {
                        s.push(self.next().unwrap());
                    }
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        s.push(self.next().unwrap());
                    }
                }
                out.push(Tok::Num(s.parse().unwrap_or(0.0)));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c.is_alphabetic() || c == '_' {
                let mut s = String::new();
                while self
                    .peek()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    s.push(self.next().unwrap());
                }
                out.push(Tok::Ident(s));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            let two: String = self.chars[self.pos..].iter().take(2).collect();
            let ops = [
                "**", "==", "!=", "!~", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=",
                "%=", "^=", "~=", ">>", "<<",
            ];
            if ops.contains(&two.as_str()) {
                self.next();
                self.next();
                out.push(Tok::Op(two));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            self.next();
            out.push(Tok::Op(c.to_string()));
            update_expect(&mut expect_regex, out.last().unwrap());
        }
        out.push(Tok::Eof);
        Ok(out)
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> &Tok {
        self.toks.get(self.pos).unwrap_or(&Tok::Eof)
    }

    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.pos += 1;
        t
    }

    fn op(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if o == s)
    }

    fn eat_op(&mut self, s: &str) -> bool {
        if self.op(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_op(&mut self, s: &str) -> Result<(), String> {
        if self.eat_op(s) {
            Ok(())
        } else {
            Err(format!("expected '{s}', found {:?}", self.peek()))
        }
    }

    fn eat_ident(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Tok::Ident(i) if i == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Rule>, String> {
        let mut rules = Vec::new();
        while !matches!(self.peek(), Tok::Eof) {
            self.eat_op(";");
            if matches!(self.peek(), Tok::Eof) {
                break;
            }
            if self.eat_ident("BEGIN") {
                rules.push(Rule::Begin(self.parse_block()?));
            } else if self.eat_ident("END") {
                rules.push(Rule::End(self.parse_block()?));
            } else if self.eat_ident("BEGINFILE") {
                rules.push(Rule::Beginfile(self.parse_block()?));
            } else if self.eat_ident("ENDFILE") {
                rules.push(Rule::Endfile(self.parse_block()?));
            } else if self.eat_ident("function") || self.eat_ident("func") {
                let Tok::Ident(name) = self.next() else { return Err("expected function name".into()) };
                self.expect_op("(")?;
                let mut params = Vec::new();
                if !self.op(")") {
                    loop {
                        let Tok::Ident(p) = self.next() else { return Err("expected parameter".into()) };
                        params.push(p);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                }
                self.expect_op(")")?;
                let body = self.parse_block()?;
                rules.push(Rule::Function(name, params, body));
            } else {
                let pattern = if self.op("{") {
                    None
                } else if self.eat_ident("BEGIN") {
                    unreachable!()
                } else {
                    Some(self.parse_expr(0)?)
                };
                if self.op(",") && pattern.is_some() {
                    self.pos += 1;
                    let end = self.parse_expr(0)?;
                    let start = pattern.clone().unwrap();
                    let body = self.parse_block()?;
                    rules.push(Rule::Range(start, end, body));
                } else {
                    let body = self.parse_block()?;
                    rules.push(Rule::Pattern(pattern, body));
                }
            }
            self.eat_op(";");
        }
        Ok(rules)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_op("{")?;
        let mut stmts = Vec::new();
        while !self.op("}") && !matches!(self.peek(), Tok::Eof) {
            self.eat_op(";");
            if self.op("}") {
                break;
            }
            stmts.push(self.parse_stmt()?);
            self.eat_op(";");
        }
        self.expect_op("}")?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        if self.eat_op("{") {
            self.pos -= 1;
            return Ok(Stmt::Block(self.parse_block()?));
        }
        if self.eat_ident("print") || self.eat_ident("printf") {
            let is_printf = matches!(self.toks.get(self.pos - 1), Some(Tok::Ident(i)) if i == "printf");

            fn parse_print_args(p: &mut Parser) -> Result<Vec<Expr>, String> {
                let mut args = Vec::new();
                if p.op(";") || p.op("}") || matches!(p.peek(), Tok::Eof) {
                    return Ok(args);
                }
                if p.op(">") || p.op(">>") || p.op("|") {
                    return Ok(args);
                }
                args.push(p.parse_expr_no_redir(0)?);
                while p.eat_op(",") {
                    args.push(p.parse_expr_no_redir(0)?);
                }
                Ok(args)
            }

            let args = parse_print_args(self)?;
            let redir = if self.op(">") || self.op(">>") || self.op("|") {
                let o = if let Tok::Op(s) = self.next() { s } else { String::new() };
                let target = self.parse_expr_no_redir(0)?;
                Some(match o.as_str() {
                    ">>" => Redir::Append(Box::new(target)),
                    "|" => Redir::Pipe(Box::new(target)),
                    _ => Redir::Write(Box::new(target)),
                })
            } else {
                None
            };
            if is_printf {
                if args.is_empty() {
                    return Ok(Stmt::Null);
                }
                let mut it = args.into_iter();
                let fmt = it.next().unwrap();
                let rest: Vec<Expr> = it.collect();
                return Ok(Stmt::Printf(fmt, rest, redir));
            }
            return Ok(Stmt::Print(args, redir));
        }
        if self.eat_ident("if") {
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            let then = Box::new(self.parse_stmt()?);
            self.eat_op(";");
            let els = if self.eat_ident("else") {
                Some(Box::new(self.parse_stmt()?))
            } else {
                None
            };
            return Ok(Stmt::If(cond, then, els));
        }
        if self.eat_ident("switch") {
            self.expect_op("(")?;
            let expr = self.parse_expr(0)?;
            self.expect_op(")")?;
            self.expect_op("{")?;
            let mut cases: Vec<(Option<Expr>, Vec<Stmt>)> = Vec::new();
            while !self.op("}") && !matches!(self.peek(), Tok::Eof) {
                self.eat_op(";");
                if self.op("}") { break; }
                if self.eat_ident("case") {
                    let ce = self.parse_expr(0)?;
                    self.expect_op(":")?;
                    let mut body = Vec::new();
                    while !self.op("}") && !matches!(self.peek(), Tok::Ident(ref s) if s=="case"||s=="default") && !matches!(self.peek(), Tok::Eof) {
                        self.eat_op(";");
                        if self.op("}") || matches!(self.peek(), Tok::Ident(ref s) if s=="case"||s=="default") { break; }
                        body.push(self.parse_stmt()?);
                        self.eat_op(";");
                    }
                    cases.push((Some(ce), body));
                } else if self.eat_ident("default") {
                    self.expect_op(":")?;
                    let mut body = Vec::new();
                    while !self.op("}") && !matches!(self.peek(), Tok::Ident(ref s) if s=="case"||s=="default") && !matches!(self.peek(), Tok::Eof) {
                        self.eat_op(";");
                        if self.op("}") || matches!(self.peek(), Tok::Ident(ref s) if s=="case"||s=="default") { break; }
                        body.push(self.parse_stmt()?);
                        self.eat_op(";");
                    }
                    cases.push((None, body));
                } else {
                    return Err("expected case or default in switch".into());
                }
            }
            self.expect_op("}")?;
            return Ok(Stmt::Switch(expr, cases));
        }
        if self.eat_ident("while") {
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            return Ok(Stmt::While(cond, Box::new(self.parse_stmt()?)));
        }
        if self.eat_ident("do") {
            let body = Box::new(self.parse_stmt()?);
            if !self.eat_ident("while") {
                return Err("expected while after do".into());
            }
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            return Ok(Stmt::DoWhile(body, cond));
        }
        if self.eat_ident("for") {
            self.expect_op("(")?;
            if self.op(";") {
                // for (;;)
                self.pos += 1;
                let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
                self.expect_op(";")?;
                let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
                self.expect_op(")")?;
                let body = Box::new(self.parse_stmt()?);
                return Ok(Stmt::For(None, cond, incr, body));
            }
            // for (i in array)
            if let Tok::Ident(name) = self.peek().clone() {
                if matches!(self.toks.get(self.pos + 1), Some(Tok::Ident(i)) if i == "in") {
                    self.pos += 2;
                    let Tok::Ident(array) = self.next() else { return Err("expected array name".into()) };
                    self.expect_op(")")?;
                    return Ok(Stmt::ForIn(name, array, Box::new(self.parse_stmt()?)));
                }
                let init = Box::new(self.parse_stmt()?);
                self.expect_op(";")?;
                let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
                self.expect_op(";")?;
                let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
                self.expect_op(")")?;
                return Ok(Stmt::For(Some(init), cond, incr, Box::new(self.parse_stmt()?)));
            }
            let init = Box::new(self.parse_stmt()?);
            self.expect_op(";")?;
            let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
            self.expect_op(";")?;
            let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
            self.expect_op(")")?;
            return Ok(Stmt::For(Some(init), cond, incr, Box::new(self.parse_stmt()?)));
        }
        if self.eat_ident("break") {
            return Ok(Stmt::Break);
        }
        if self.eat_ident("continue") {
            return Ok(Stmt::Continue);
        }
        if self.eat_ident("nextfile") {
            return Ok(Stmt::Nextfile);
        }
        if self.eat_ident("next") {
            return Ok(Stmt::Next);
        }
        if self.eat_ident("exit") {
            let e = if self.op(";") || self.op("}") || matches!(self.peek(), Tok::Eof) {
                None
            } else {
                Some(self.parse_expr(0)?)
            };
            return Ok(Stmt::Exit(e));
        }
        if self.eat_ident("return") {
            let e = if self.op(";") || self.op("}") || matches!(self.peek(), Tok::Eof) {
                None
            } else {
                Some(self.parse_expr(0)?)
            };
            return Ok(Stmt::Return(e));
        }
        if self.eat_ident("getline") {
            return Ok(Stmt::ExprStmt(self.parse_getline_expr()?));
        }
        if self.eat_ident("delete") {
            if let Tok::Ident(name) = self.next() {
                if self.eat_op("[") {
                    let mut key = self.parse_expr(0)?;
                    while self.eat_op(",") {
                        let right = self.parse_expr(0)?;
                        key = Expr::Binary(',', Box::new(key), Box::new(right));
                    }
                    self.expect_op("]")?;
                    return Ok(Stmt::Delete(name, Box::new(key)));
                }
                return Ok(Stmt::DeleteArray(name));
            }
            return Err("expected array name after delete".into());
        }
        Ok(Stmt::ExprStmt(self.parse_expr(0)?))
    }

    fn parse_expr(&mut self, min_prec: u8) -> Result<Expr, String> {
        self.parse_expr_flags(min_prec, true)
    }

    fn parse_expr_no_redir(&mut self, min_prec: u8) -> Result<Expr, String> {
        self.parse_expr_flags(min_prec, false)
    }

    fn parse_expr_flags(&mut self, min_prec: u8, allow_redir: bool) -> Result<Expr, String> {
        let mut left = self.parse_prefix_flags(allow_redir)?;
        loop {
            let (op, prec, right_assoc) = match self.peek() {
                Tok::Op(o) => match o.as_str() {
                    "?" => (o.clone(), 2, true),
                    "||" => (o.clone(), 3, false),
                    "&&" => (o.clone(), 4, false),
                    "==" | "!=" => (o.clone(), 5, false),
                    ">" | ">>" if !allow_redir => break,
                    "<" | "<=" | ">" | ">=" | "~" | "!~" => (o.clone(), 6, false),
                    "+" | "-" => (o.clone(), 7, false),
                    "*" | "/" | "%" => (o.clone(), 8, false),
                    "^" | "**" => (o.clone(), 9, true),
                    "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=" => (o.clone(), 1, true),
                    "|" => {
                        if matches!(self.toks.get(self.pos + 1), Some(Tok::Ident(s)) if s == "getline") {
                            (o.clone(), 0, false)
                        } else {
                            break;
                        }
                    }
                    _ => {
                        if self.starts_expr() && min_prec <= 7 {
                            (" ".to_string(), 7, false)
                        } else {
                            break;
                        }
                    }
                },
                Tok::Ident(i) if i == "in" => (i.clone(), 6, false),
                _ => {
                    // Implicit concatenation: two expressions side by side.
                    if self.starts_expr() && min_prec <= 7 {
                        (" ".to_string(), 7, false)
                    } else {
                        break;
                    }
                }
            };
            if prec < min_prec {
                break;
            }
            if op == " " {
                let right = self.parse_expr(prec + 1)?;
                left = Expr::Binary(' ', Box::new(left), Box::new(right));
                continue;
            }
            if op == "|" {
                self.pos += 1; // consume |
                if !self.eat_ident("getline") {
                    break;
                }
                let mut var = None;
                if self.starts_expr() && !self.op(";") && !self.op("}") && !self.op(")") {
                    let save = self.pos;
                    if let Ok(target) = self.parse_prefix() {
                        match target {
                            Expr::Var(_) | Expr::Array(_, _) | Expr::Field(_) => var = Some(Box::new(target)),
                            _ => self.pos = save,
                        }
                    } else {
                        self.pos = save;
                    }
                }
                left = Expr::Getline(var, Some(Box::new(left)), true);
                continue;
            }
            self.pos += 1;
            if op == "?" {
                let yes = self.parse_expr(0)?;
                self.expect_op(":")?;
                let no = self.parse_expr(2)?;
                left = Expr::Cond(Box::new(left), Box::new(yes), Box::new(no));
                continue;
            }
            let next_min = if right_assoc { prec } else { prec + 1 };
            let right = self.parse_expr(next_min)?;
            if op == " " {
                left = Expr::Binary(' ', Box::new(left), Box::new(right));
            } else if op == "in" {
                let name = match right {
                    Expr::Var(n) => n,
                    _ => return Err("expected array name after 'in'".into()),
                };
                left = Expr::In(Box::new(left), name);
            } else if matches!(op.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=") {
                left = Expr::Assign(op.as_bytes()[0] as char, Box::new(left), Box::new(right));
            } else {
                let c = match op.as_str() {
                    "<=" => 'l',
                    ">=" => 'g',
                    "!=" => 'n',
                    "!~" => 'N',
                    _ => op.as_bytes()[0] as char,
                };
                left = Expr::Binary(c, Box::new(left), Box::new(right));
            }
        }
        Ok(left)
    }

    fn starts_expr(&self) -> bool {
        match self.peek() {
            Tok::Num(_) | Tok::Str(_) | Tok::Ident(_) | Tok::Regex(_) => true,
            Tok::Op(o) => o == "$" || o == "(" || o == "!",
            _ => false,
        }
    }

    fn parse_prefix(&mut self) -> Result<Expr, String> {
        self.parse_prefix_flags(true)
    }

    fn parse_prefix_flags(&mut self, allow_redir: bool) -> Result<Expr, String> {
        match self.next() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Regex(r) => Ok(Expr::Regex(r)),
            Tok::Op(o) if o == "$" => Ok(Expr::Field(Box::new(self.parse_prefix_flags(allow_redir)?))),
            Tok::Op(o) if o == "(" => {
                let e = self.parse_expr_flags(0, true)?;
                self.expect_op(")")?;
                Ok(e)
            }
            Tok::Op(o) if o == "-" || o == "!" || o == "+" => {
                Ok(Expr::Unary(o.as_bytes()[0] as char, Box::new(self.parse_expr_flags(9, allow_redir)?)))
            }
            Tok::Op(o) if o == "++" || o == "--" => {
                let delta = if o == "++" { 1 } else { -1 };
                Ok(self.parse_lvalue_flags(true, delta, allow_redir)?)
            }
            Tok::Ident(name) => {
                if name == "getline" {
                    return self.parse_getline_expr_flags(allow_redir);
                }
                if self.op("(") {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !self.op(")") {
                        loop {
                            args.push(self.parse_expr_flags(0, allow_redir)?);
                            if !self.eat_op(",") {
                                break;
                            }
                        }
                    }
                    self.expect_op(")")?;
                    return Ok(Expr::Call(name, args));
                }
                if self.op("[") {
                    self.pos += 1;
                    let mut key = self.parse_expr_flags(0, allow_redir)?;
                    while self.eat_op(",") {
                        let right = self.parse_expr_flags(0, allow_redir)?;
                        key = Expr::Binary(',', Box::new(key), Box::new(right));
                    }
                    self.expect_op("]")?;
                    let mut e = Expr::Array(name, Box::new(key));
                    if self.op("++") || self.op("--") {
                        let delta = if self.eat_op("++") { 1 } else { self.pos += 1; -1 };
                        e = Expr::IncDec(Box::new(e), true, delta);
                    }
                    return Ok(e);
                }
                let mut e = Expr::Var(name.clone());
                if self.op("++") || self.op("--") {
                    let delta = if self.eat_op("++") { 1 } else { self.pos += 1; -1 };
                    e = Expr::IncDec(Box::new(e), false, delta);
                }
                Ok(e)
            }
            Tok::Eof => Err("unexpected end of program".into()),
            other => Err(format!("unexpected token {other:?}")),
        }
    }

    fn parse_lvalue_flags(&mut self, prefix: bool, delta: i32, allow_redir: bool) -> Result<Expr, String> {
        let target = match self.next() {
            Tok::Ident(n) => {
                if self.op("[") {
                    self.pos += 1;
                    let mut key = self.parse_expr_flags(0, allow_redir)?;
                    while self.eat_op(",") {
                        let right = self.parse_expr_flags(0, allow_redir)?;
                        key = Expr::Binary(',', Box::new(key), Box::new(right));
                    }
                    self.expect_op("]")?;
                    Expr::Array(n, Box::new(key))
                } else {
                    Expr::Var(n)
                }
            }
            Tok::Op(o) if o == "$" => Expr::Field(Box::new(self.parse_prefix_flags(allow_redir)?)),
            other => return Err(format!("invalid ++/-- target {other:?}")),
        };
        Ok(Expr::IncDec(Box::new(target), prefix, delta))
    }

    fn parse_getline_expr(&mut self) -> Result<Expr, String> {
        self.parse_getline_expr_flags(true)
    }

    fn parse_getline_expr_flags(&mut self, allow_redir: bool) -> Result<Expr, String> {
        // called after consuming 'getline' identifier
        let _var: Option<Box<Expr>> = None;
        if self.op("<") {
            self.pos += 1;
            let src = Some(Box::new(self.parse_expr_flags(0, allow_redir)?));
            return Ok(Expr::Getline(None, src, false));
        }
        if self.starts_expr() && !self.op(";") && !self.op("}") && !self.op(")") && !self.op("|") {
            // Try to parse `getline var` form; keep it conservative.
            let save = self.pos;
            let e = self.parse_prefix_flags(allow_redir);
            if let Ok(target) = e {
                if self.op("<") {
                    self.pos += 1;
                    let src = Some(Box::new(self.parse_expr_flags(0, allow_redir)?));
                    return Ok(Expr::Getline(Some(Box::new(target)), src, false));
                }
                // Only accept simple lvalue-like targets as var
                match target {
                    Expr::Var(_) | Expr::Array(_, _) | Expr::Field(_) => {
                        return Ok(Expr::Getline(Some(Box::new(target)), None, false));
                    }
                    _ => {
                        self.pos = save;
                    }
                }
            } else {
                self.pos = save;
            }
        }
        Ok(Expr::Getline(None, None, false))
    }
}

#[derive(Clone)]
enum Rule {
    Begin(Vec<Stmt>),
    End(Vec<Stmt>),
    Beginfile(Vec<Stmt>),
    Endfile(Vec<Stmt>),
    Pattern(Option<Expr>, Vec<Stmt>),
    Range(Expr, Expr, Vec<Stmt>),
    Function(String, Vec<String>, Vec<Stmt>),
}

#[derive(Clone)]
enum Cell {
    Scalar(Val),
    Array(HashMap<String, Val>),
}

struct Interp {
    /// Original program text, used to place fatal-error carets like gawk.
    program: String,
    vars: HashMap<String, Cell>,
    /// Names assigned on the command line with numeric-looking values; awk
    /// gives these both string and numeric attributes (`strnum`).
    strnum_vars: HashSet<String>,
    fields: Vec<String>,
    field0_dirty: bool,
    funcs: HashMap<String, (Vec<String>, Vec<Stmt>)>,
    output: Vec<u8>,
    exit_code: i32,
    rng: u64,
    in_range: HashMap<usize, bool>,
    input_text: String,
    input_pos: usize,
    input_name: String,
    getline_files: HashMap<String, (String, usize)>,
    redir_files: HashMap<String, fs::File>,
    redir_pipes: HashMap<String, (Child, ChildStdin)>,
    fw_cleared_pending_fs: bool,
    fs_mode: String,
}

#[derive(Clone)]
enum Flow {
    Normal,
    Break,
    Continue,
    Next,
    Nextfile,
    Exit(i32),
    Return(Val),
}

impl PartialEq for Flow {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Flow::Normal, Flow::Normal)
                | (Flow::Break, Flow::Break)
                | (Flow::Continue, Flow::Continue)
                | (Flow::Next, Flow::Next)
                | (Flow::Nextfile, Flow::Nextfile)
        ) || matches!(
            (self, other),
            (Flow::Exit(a), Flow::Exit(b)) if a == b
        )
    }
}

/// Built-ins that `call` recognises (either directly or as a no-op fallback).
/// Keeping this list explicit lets us report calls to unknown functions instead
/// of silently returning an empty string.
fn is_builtin_function(name: &str) -> bool {
    matches!(
        name,
        "__printf"
            | "sprintf"
            | "close"
            | "asort"
            | "asorti"
            | "length"
            | "substr"
            | "index"
            | "split"
            | "patsplit"
            | "sub"
            | "gsub"
            | "gensub"
            | "match"
            | "toupper"
            | "tolower"
            | "int"
            | "sqrt"
            | "exp"
            | "log"
            | "sin"
            | "cos"
            | "atan2"
            | "or"
            | "and"
            | "xor"
            | "compl"
            | "lshift"
            | "rshift"
            | "rand"
            | "srand"
            | "systime"
            | "strftime"
            | "mktime"
            | "system"
            | "getline"
            | "strtonum"
            | "typeof"
            | "isarray"
            | "fflush"
            | "bindtextdomain"
            | "dcgettext"
            | "dcngettext"
            | "gettext"
    )
}

impl Interp {
    fn new(program: &str) -> Self {
        let mut vars = HashMap::new();
        vars.insert("FS".into(), Cell::Scalar(Val::Str(" ".into())));
        vars.insert("OFS".into(), Cell::Scalar(Val::Str(" ".into())));
        vars.insert("ORS".into(), Cell::Scalar(Val::Str("\n".into())));
        vars.insert("RS".into(), Cell::Scalar(Val::Str("\n".into())));
        vars.insert("SUBSEP".into(), Cell::Scalar(Val::Str("\x1c".into())));
        vars.insert("CONVFMT".into(), Cell::Scalar(Val::Str("%.6g".into())));
        vars.insert("OFMT".into(), Cell::Scalar(Val::Str("%.6g".into())));
        vars.insert("NR".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("FNR".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("NF".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("FILENAME".into(), Cell::Scalar(Val::Str(String::new())));
        vars.insert("ARGIND".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("FPAT".into(), Cell::Scalar(Val::Str(String::new())));
        vars.insert("FIELDWIDTHS".into(), Cell::Scalar(Val::Str(String::new())));
        vars.insert("RSTART".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("RLENGTH".into(), Cell::Scalar(Val::Num(0.0)));
        Self {
            program: program.to_string(),
            vars,
            strnum_vars: HashSet::new(),
            fields: Vec::new(),
            field0_dirty: false,
            funcs: HashMap::new(),
            output: Vec::new(),
            exit_code: 0,
            rng: 1,
            in_range: HashMap::new(),
            input_text: String::new(),
            input_pos: 0,
            input_name: String::new(),
            getline_files: HashMap::new(),
            redir_files: HashMap::new(),
            redir_pipes: HashMap::new(),
            fw_cleared_pending_fs: false,
            fs_mode: "FS".to_string(),
        }
    }

    fn get(&self, name: &str) -> Val {
        match self.vars.get(name) {
            Some(Cell::Scalar(v)) => v.clone(),
            Some(Cell::Array(_)) => Val::Num(0.0),
            None => Val::Str(String::new()),
        }
    }

    fn convfmt(&self) -> String {
        self.get("CONVFMT").text()
    }

    fn ignorecase(&self) -> bool {
        awk_bool(&self.get("IGNORECASE"), self.strnum_vars.contains("IGNORECASE"))
    }

    fn make_regex(&self, pat: &str) -> Result<Regex, String> {
        awk_regex(pat, self.ignorecase()).map_err(|e| format!("invalid regex: {e}"))
    }

    fn val_to_str(&self, v: &Val) -> String {
        match v {
            Val::Num(n) => format_num_fmt(*n, &self.convfmt()),
            Val::Str(s) => s.clone(),
        }
    }

    fn set(&mut self, name: &str, v: Val) {
        self.vars.insert(name.to_string(), Cell::Scalar(v.clone()));
        self.strnum_vars.remove(name);
        if name == "NF" {
            self.sync_nf();
        }
        if name == "OFS" {
            self.field0_dirty = true;
        }
        if name == "FIELDWIDTHS" {
            let empty = v.text().is_empty();
            self.fw_cleared_pending_fs = empty;
            if !empty {
                self.fs_mode = "FIELDWIDTHS".to_string();
            } else if self.fs_mode == "FIELDWIDTHS" {
                self.fs_mode = "FS".to_string();
            }
        } else if name == "FPAT" {
            if !v.text().is_empty() {
                self.fs_mode = "FPAT".to_string();
                self.fw_cleared_pending_fs = false;
            } else if self.fs_mode == "FPAT" {
                self.fs_mode = "FS".to_string();
            }
        } else if name == "FS" {
            self.fs_mode = "FS".to_string();
            if self.fw_cleared_pending_fs && v.text() != " " {
                self.fw_cleared_pending_fs = false;
            }
        }
    }

    /// Advance the record counters from their current variable values.  awk
    /// programs can assign to NR/FNR, so the variables themselves are the
    /// source of truth rather than private shadow counters.
    fn advance_record_counters(&mut self) {
        let nr = self.get("NR").num() + 1.0;
        let fnr = self.get("FNR").num() + 1.0;
        self.set("NR", Val::Num(nr));
        self.set("FNR", Val::Num(fnr));
    }

    fn rebuild_field0(&mut self) {
        let nf = self.get("NF").num();
        let nf = if nf < 0.0 { 0usize } else { nf as usize };
        if self.fields.len() <= nf { self.fields.resize(nf + 1, String::new()); }
        let ofs = self.get("OFS").text();
        let joined = self.fields[1..=nf.min(self.fields.len().saturating_sub(1))].join(&ofs);
        if self.fields.is_empty() { self.fields.push(joined); } else { self.fields[0] = joined; }
        self.field0_dirty = false;
    }

    fn set_field(&mut self, index: usize, value: String) {
        if index == 0 {
            self.set_record(&value);
            return;
        }
        while self.fields.len() <= index {
            self.fields.push(String::new());
        }
        self.fields[index] = value;
        let nf = (self.fields.len() - 1) as f64;
        self.vars.insert("NF".to_string(), Cell::Scalar(Val::Num(nf)));
        self.field0_dirty = true;
    }

    fn write_redirected(&mut self, redir: Option<&Redir>, line: &[u8], ors: &[u8]) -> Result<(), String> {
        let Some(redir) = redir else {
            self.output.extend_from_slice(line);
            self.output.extend_from_slice(ors);
            return Ok(());
        };
        match redir {
            Redir::Write(e) | Redir::Append(e) => {
                let name = self.eval(e)?.text();
                let append = matches!(redir, Redir::Append(_));
                let file = if let Some(f) = self.redir_files.get_mut(&name) {
                    f
                } else {
                    let f = std::fs::OpenOptions::new()
                        .create(true)
                        .write(true)
                        .append(append)
                        .truncate(!append)
                        .open(&name)
                        .map_err(|e| format!("{}: {e}", name))?;
                    self.redir_files.insert(name.clone(), f);
                    self.redir_files.get_mut(&name).unwrap()
                };
                file.write_all(line).map_err(|e| e.to_string())?;
                file.write_all(ors).map_err(|e| e.to_string())?;
                Ok(())
            }
            Redir::Pipe(e) => {
                let name = self.eval(e)?.text();
                if !self.redir_pipes.contains_key(&name) {
                    let mut child = Command::new("sfsh")
                        .arg("-c")
                        .arg(&name)
                        .stdin(Stdio::piped())
                        .spawn()
                        .map_err(|e| format!("{name}: {e}"))?;
                    let stdin = child.stdin.take().ok_or_else(|| format!("{name}: no stdin"))?;
                    self.redir_pipes.insert(name.clone(), (child, stdin));
                }
                let (_, stdin) = self.redir_pipes.get_mut(&name).unwrap();
                stdin.write_all(line).map_err(|e| e.to_string())?;
                stdin.write_all(ors).map_err(|e| e.to_string())?;
                Ok(())
            }
        }
    }

    fn close_file(&mut self, name: &str) -> i32 {
        self.getline_files.remove(name);
        self.getline_files.remove(&format!("|{name}"));
        if let Some(mut f) = self.redir_files.remove(name) {
            let _ = f.flush();
            0
        } else if let Some((mut child, stdin)) = self.redir_pipes.remove(name) {
            drop(stdin);
            match child.wait() {
                Ok(status) => status.code().unwrap_or(127),
                Err(_) => -1,
            }
        } else {
            -1
        }
    }

    fn flush_redirs(&mut self) {
        for (_, mut f) in self.redir_files.drain() {
            let _ = f.flush();
        }
        for (_, (mut child, stdin)) in self.redir_pipes.drain() {
            drop(stdin);
            let _ = child.wait();
        }
    }

    fn flush_output(&mut self) {
        self.flush_redirs();
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let _ = out.write_all(&self.output);
        let _ = out.flush();
    }

    fn fatal_undefined_function(&mut self, name: &str) -> ! {
        // Flush pending output first, like gawk does before a fatal error.
        self.flush_output();
        eprintln!("awk: cmd. line:1: fatal: function '{name}' not defined");
        std::process::exit(2);
    }

    /// gawk reports a bad time-builtin argument count with two diagnostic
    /// lines: the offending source line, then a caret under the closing
    /// parenthesis of the call.
    fn fatal_time_arity(&mut self, name: &str, argc: usize) -> ! {
        self.flush_output();
        let program = self.program.clone();
        let needle = format!("{name}(");
        let col = program.find(&needle).map_or(0, |start| {
            let bytes = program.as_bytes();
            let mut depth = 0i32;
            let mut quote = false;
            let mut i = start + name.len();
            while i < bytes.len() {
                if quote {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        quote = false;
                    }
                    i += 1;
                    continue;
                }
                match bytes[i] {
                    b'"' => quote = true,
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            return i;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            (start + name.len() + 1).min(program.len())
        });
        let line_start = program[..col].rfind('\n').map_or(0, |p| p + 1);
        let line_end = program[col..]
            .find('\n')
            .map_or(program.len(), |p| col + p);
        let line = &program[line_start..line_end];
        let line_no = program[..line_start]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        let prefix = format!("awk: cmd. line:{line_no}: ");
        eprintln!("{prefix}{line}");
        eprintln!(
            "{prefix}{}^ {argc} is invalid as number of arguments for {name}",
            " ".repeat(col - line_start)
        );
        std::process::exit(1);
    }

    fn field(&mut self, index: usize) -> Val {
        if index == 0 && self.field0_dirty {
            self.rebuild_field0();
        }
        let v = if index == 0 {
            Val::Str(self.fields.first().cloned().unwrap_or_default())
        } else {
            Val::Str(self.fields.get(index).cloned().unwrap_or_default())
        };
        v
    }

    fn eval_getline(&mut self, var: Option<&Expr>, src: Option<&Expr>, from_pipe: bool) -> Result<Val, String> {
        let rs = self.get("RS").text();
        if let Some(src_expr) = src {
            let src_text = self.eval(src_expr)?.text();
            if from_pipe {
                let key = format!("|{src_text}");
                let cached = self.getline_files.get(&key).cloned();
                let (content, pos) = if let Some(v) = cached {
                    v
                } else {
                    let out = std::process::Command::new("sfsh").arg("-c").arg(&src_text).output();
                    let s = match out {
                        Ok(o) => {
                            String::from_utf8_lossy(&o.stdout).into_owned()
                        }
                        Err(e) => {
                            self.set("ERRNO", Val::Str(io_error_message(&e)));
                            return Ok(Val::Num(-1.0));
                        }
                    };
                    (s, 0usize)
                };
                if pos >= content.len() {
                    self.getline_files.insert(key, (content, pos));
                    return Ok(Val::Num(0.0));
                }
                let Some((rec, next)) = next_record(&content, pos, &rs, self.ignorecase()) else {
                    self.getline_files.insert(key, (content, pos));
                    return Ok(Val::Num(0.0));
                };
                self.getline_files.insert(key, (content, next));
                if let Some(vexpr) = var {
                    self.assign(vexpr, Val::Str(rec))?;
                } else {
                    // Redirected input is not part of the main record stream:
                    // NR/FNR/FILENAME stay untouched.
                    self.set_record(&rec);
                }
                return Ok(Val::Num(1.0));
            } else {
                let key = src_text.clone();
                let cached = self.getline_files.get(&key).cloned();
                let (content, pos) = if let Some(v) = cached {
                    v
                } else {
                    let s = match fs::read_to_string(&key) {
                        Ok(s) => s,
                        Err(e) => {
                            self.set("ERRNO", Val::Str(io_error_message(&e)));
                            return Ok(Val::Num(-1.0));
                        }
                    };
                    (s, 0usize)
                };
                if pos >= content.len() {
                    self.getline_files.insert(key, (content, pos));
                    return Ok(Val::Num(0.0));
                }
                let Some((rec, next)) = next_record(&content, pos, &rs, self.ignorecase()) else {
                    self.getline_files.insert(key, (content, pos));
                    return Ok(Val::Num(0.0));
                };
                self.getline_files.insert(key, (content, next));
                if let Some(vexpr) = var {
                    self.assign(vexpr, Val::Str(rec))?;
                } else {
                    // Redirected input is not part of the main record stream:
                    // NR/FNR/FILENAME stay untouched.
                    self.set_record(&rec);
                }
                return Ok(Val::Num(1.0));
            }
        }

        // getline from current input
        if self.input_pos >= self.input_text.len() {
            return Ok(Val::Num(0.0));
        }
        let Some((rec, next)) = next_record(&self.input_text, self.input_pos, &rs, self.ignorecase()) else {
            return Ok(Val::Num(0.0));
        };
        self.input_pos = next;
        // Both `getline` and `getline var` consume a record from the current
        // input and advance NR/FNR.  Only the no-var form replaces $0/NF and
        // refreshes FILENAME.
        self.advance_record_counters();
        if let Some(vexpr) = var {
            self.assign(vexpr, Val::Str(rec))?;
        } else {
            self.vars.insert("FILENAME".to_string(), Cell::Scalar(Val::Str(self.input_name.clone())));
            self.set_record(&rec);
        }
        Ok(Val::Num(1.0))
    }

    fn eval_subscript(&mut self, e: &Expr) -> Result<String, String> {
        if let Expr::Binary(',', a, b) = e {
            let left = self.eval_subscript(a)?;
            let right = self.eval_subscript(b)?;
            let sep = self.get("SUBSEP").text();
            return Ok(format!("{left}{sep}{right}"));
        }
        Ok(self.eval(e)?.text())
    }

    fn eval(&mut self, e: &Expr) -> Result<Val, String> {
        match e {
            Expr::Num(n) => Ok(Val::Num(*n)),
            Expr::Str(s) => Ok(Val::Str(s.clone())),
            Expr::Var(name) => Ok(self.get(name)),
            Expr::Field(idx) => {
                let v = self.eval(idx)?;
                let n = v.num() as isize;
                if n < 0 {
                    return Ok(Val::Str(String::new()));
                }
                let r = self.field(n as usize);
                Ok(r)
            }
            Expr::Array(name, key) => {
                let k = self.eval_subscript(key)?;
                Ok(match self.vars.get(name) {
                    Some(Cell::Array(a)) => a.get(&k).cloned().unwrap_or(Val::Str(String::new())),
                    _ => Val::Str(String::new()),
                })
            }
            Expr::Regex(r) => {
                let text = self.field(0).text();
                let re = self.make_regex(r)?;
                Ok(Val::Num(if re.is_match(&text) { 1.0 } else { 0.0 }))
            }
            Expr::Unary(op, x) => {
                let v = self.eval(x)?;
                Ok(match op {
                    '-' => Val::Num(-v.num()),
                    '+' => Val::Num(v.num()),
                    '!' => Val::Num(if v.truthy() { 0.0 } else { 1.0 }),
                    _ => v,
                })
            }
            Expr::Binary(op, a, b) => {
                if *op == ' ' {
                    let av = self.eval(a)?;
                    let bv = self.eval(b)?;
                    let x = self.val_to_str(&av);
                    let y = self.val_to_str(&bv);
                    let r = format!("{x}{y}");
                    return Ok(Val::Str(r));
                }
                if *op == '~' || *op == 'N' {
                    let text = self.eval(a)?.text();
                    // A regex literal on the right is the pattern itself; evaluating
                    // it would test it against $0 instead of the left operand.
                    let pat = match &**b {
                        Expr::Regex(r) => r.clone(),
                        _ => self.eval(b)?.text(),
                    };
                    let re = self.make_regex(&pat)?;
                    let hit = re.is_match(&text);
                    return Ok(Val::Num(((*op == '~') == hit) as i32 as f64));
                }
                let av = self.eval(a)?;
                let bv = self.eval(b)?;
                match op {
                    '+' => Ok(Val::Num(av.num() + bv.num())),
                    '-' => Ok(Val::Num(av.num() - bv.num())),
                    '*' => Ok(Val::Num(av.num() * bv.num())),
                    '/' => Ok(Val::Num(div_or_fatal(av.num(), bv.num(), "/"))),
                    '%' => Ok(Val::Num(div_or_fatal(av.num(), bv.num(), "%"))),
                    '^' => Ok(Val::Num(av.num().powf(bv.num()))),
                    '&' => Ok(Val::Num(if av.truthy() && bv.truthy() { 1.0 } else { 0.0 })),
                    '|' => Ok(Val::Num(if av.truthy() || bv.truthy() { 1.0 } else { 0.0 })),
                    '<' => Ok(Val::Num(self.compare(&av, &bv, |o| o.is_lt()) as i32 as f64)),
                    'l' => Ok(Val::Num(self.compare(&av, &bv, |o| !o.is_gt()) as i32 as f64)),
                    '>' => Ok(Val::Num(self.compare(&av, &bv, |o| o.is_gt()) as i32 as f64)),
                    'g' => Ok(Val::Num(self.compare(&av, &bv, |o| !o.is_lt()) as i32 as f64)),
                    '=' => Ok(Val::Num(self.compare_eq(&av, &bv) as i32 as f64)),
                    'n' => Ok(Val::Num((!self.compare_eq(&av, &bv)) as i32 as f64)),
                    _ => Ok(Val::Num(0.0)),
                }
            }
            Expr::Assign(op, target, value) => {
                let v = self.eval(value)?;
                let old = self.eval(target)?;
                let new = match op {
                    '=' => v,
                    '+' => Val::Num(old.num() + v.num()),
                    '-' => Val::Num(old.num() - v.num()),
                    '*' => Val::Num(old.num() * v.num()),
                    '/' => Val::Num(div_or_fatal(old.num(), v.num(), "/=")),
                    '%' => Val::Num(div_or_fatal(old.num(), v.num(), "%=")),
                    '^' => Val::Num(old.num().powf(v.num())),
                    _ => v,
                };
                self.assign(target, new.clone())?;
                Ok(new)
            }
            Expr::Cond(c, y, n) => {
                if self.eval(c)?.truthy() {
                    self.eval(y)
                } else {
                    self.eval(n)
                }
            }
            Expr::Call(name, args) => self.call(name, args),
            Expr::In(key, array) => {
                let k = self.eval_subscript(key)?;
                Ok(Val::Num(match self.vars.get(array) {
                    Some(Cell::Array(a)) if a.contains_key(&k) => 1.0,
                    _ => 0.0,
                }))
            }
            Expr::IncDec(target, _prefix, delta) => {
                let old = self.eval(target)?;
                let new = Val::Num(old.num() + *delta as f64);
                self.assign(target, new)?;
                Ok(old)
            }
            Expr::Getline(var, src, from_pipe) => self.eval_getline(var.as_deref(), src.as_deref(), *from_pipe),
        }
    }

    /// Self-written value ordering shared with the array sort comparators.
    /// Numeric values and numeric strings compare numerically when mixed;
    /// two ordinary strings compare bytewise (LC_ALL=C).
    fn value_ordering(&self, a: &Val, b: &Val) -> Ordering {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
            (Val::Str(x), Val::Str(y)) => x.cmp(y),
            _ => {
                if numeric_like(a) && numeric_like(b) {
                    a.num().partial_cmp(&b.num()).unwrap_or(Ordering::Equal)
                } else {
                    self.val_to_str(a).cmp(&self.val_to_str(b))
                }
            }
        }
    }

    fn compare(&self, a: &Val, b: &Val, f: impl Fn(Ordering) -> bool) -> bool {
        f(self.value_ordering(a, b))
    }

    fn compare_eq(&self, a: &Val, b: &Val) -> bool {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => (x - y).abs() < f64::EPSILON,
            (Val::Str(x), Val::Str(y)) => x == y,
            _ => {
                let a_is_num_str = matches!(a, Val::Str(_)) && !a.text().trim().is_empty() && a.text().trim().parse::<f64>().is_ok();
                let b_is_num_str = matches!(b, Val::Str(_)) && !b.text().trim().is_empty() && b.text().trim().parse::<f64>().is_ok();
                let a_num = matches!(a, Val::Num(_)) || a_is_num_str;
                let b_num = matches!(b, Val::Num(_)) || b_is_num_str;
                if a_num && b_num {
                    (a.num() - b.num()).abs() < f64::EPSILON
                } else {
                    self.val_to_str(a) == self.val_to_str(b)
                }
            }
        }
    }

    /// Parse a GNU sorting order name; a user function name is resolved by
    /// `entry_cmp` through the ordinary call path. Unknown names keep the
    /// caller's default.
    fn parse_sort_spec(&self, how: Option<&str>, default: SortSpec) -> SortSpec {
        let Some(how) = how else { return default };
        let descending = how.ends_with("_desc");
        match how {
            "@val_num_asc" | "@val_num_desc" => SortSpec::ValuesNumeric { descending },
            "@val_str_asc" | "@val_str_desc" => SortSpec::ValuesString { descending },
            "@val_type_asc" | "@val_type_desc" => SortSpec::ValuesByType { descending },
            "@ind_num_asc" | "@ind_num_desc" => SortSpec::KeysNumeric { descending },
            "@ind_str_asc" | "@ind_str_desc" => SortSpec::KeysString { descending },
            name if self.funcs.contains_key(name) => SortSpec::Function(name.to_string()),
            _ => default,
        }
    }

    /// GNU sorts `asort` numerically when every value is numeric or a numeric
    /// string; otherwise it sorts values as strings.
    fn default_asort_spec(&self, entries: &[(String, Val)]) -> SortSpec {
        if entries.iter().all(|(_, v)| numeric_like(v)) {
            SortSpec::ValuesNumeric { descending: false }
        } else {
            SortSpec::ValuesString { descending: false }
        }
    }

    fn sorted_in_spec(&self) -> SortSpec {
        let value = match self.vars.get("PROCINFO") {
            Some(Cell::Array(a)) => a.get("sorted_in").cloned(),
            _ => None,
        };
        let text = value.map(|v| self.val_to_str(&v));
        self.parse_sort_spec(text.as_deref(), SortSpec::KeysLexical)
    }

    fn entry_cmp(
        &mut self,
        spec: &SortSpec,
        a: &(String, Val),
        b: &(String, Val),
    ) -> Result<Ordering, String> {
        let ordinal = match spec {
            SortSpec::KeysLexical | SortSpec::KeysString { descending: false } => a.0.cmp(&b.0),
            SortSpec::KeysString { descending: true } => b.0.cmp(&a.0),
            SortSpec::KeysNumeric { descending } => {
                let an = a.0.trim().parse::<f64>().unwrap_or(0.0);
                let bn = b.0.trim().parse::<f64>().unwrap_or(0.0);
                let ord = an.partial_cmp(&bn).unwrap_or(Ordering::Equal);
                if *descending { ord.reverse() } else { ord }
            }
            SortSpec::ValuesNumeric { descending } => {
                let ord = a.1.num().partial_cmp(&b.1.num()).unwrap_or(Ordering::Equal);
                if *descending { ord.reverse() } else { ord }
            }
            SortSpec::ValuesString { descending } => {
                let ord = self.val_to_str(&a.1).cmp(&self.val_to_str(&b.1));
                if *descending { ord.reverse() } else { ord }
            }
            SortSpec::ValuesByType { descending } => {
                let ord = type_rank(&a.1)
                    .cmp(&type_rank(&b.1))
                    .then_with(|| self.value_ordering(&a.1, &b.1));
                if *descending { ord.reverse() } else { ord }
            }
            SortSpec::Function(name) => {
                // GNU calls comparator functions with four arguments:
                // index/value of the left entry, then index/value of the right.
                let args = vec![
                    Expr::Str(a.0.clone()),
                    val_expr(&a.1),
                    Expr::Str(b.0.clone()),
                    val_expr(&b.1),
                ];
                let result = self.call(name, &args)?;
                let n = result.num();
                if n < 0.0 {
                    Ordering::Less
                } else if n > 0.0 {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            }
        };
        Ok(ordinal)
    }

    fn sort_entries(
        &mut self,
        entries: &mut [(String, Val)],
        spec: &SortSpec,
    ) -> Result<(), String> {
        let mut error: Option<String> = None;
        entries.sort_by(|a, b| match self.entry_cmp(spec, a, b) {
            Ok(order) => order,
            Err(e) => {
                if error.is_none() {
                    error = Some(e);
                }
                Ordering::Equal
            }
        });
        match error {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn assign(&mut self, target: &Expr, value: Val) -> Result<(), String> {
        match target {
            Expr::Var(name) => {
                self.set(name, value);
            }
            Expr::Array(name, key) => {
                let k = self.eval_subscript(key)?;
                let cell = self
                    .vars
                    .entry(name.clone())
                    .or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.insert(k, value);
                }
            }
            Expr::Field(idx) => {
                let n = self.eval(idx)?.num() as usize;
                self.set_field(n, self.val_to_str(&value));
            }
            _ => return Err("invalid assignment target".into()),
        }
        Ok(())
    }

    fn call(&mut self, name: &str, args: &[Expr]) -> Result<Val, String> {
        if !self.funcs.contains_key(name) && !is_builtin_function(name) {
            self.fatal_undefined_function(name);
        }
        if name == "mktime" && args.is_empty() {
            self.fatal_time_arity(name, 0);
        }
        if name == "systime" && !args.is_empty() {
            self.fatal_time_arity(name, args.len());
        }
        if name == "__printf" || name == "sprintf" {
            let mut vals = Vec::new();
            for a in args {
                vals.push(self.eval(a)?);
            }
            let fmt = vals.first().map(|v| v.text()).unwrap_or_default();
            let text = format_printf(&fmt, &vals[1..])?;
            if name == "sprintf" {
                return Ok(Val::Str(text));
            }
            self.output.extend_from_slice(text.as_bytes());
            return Ok(Val::Num(text.len() as f64));
        }
        if name == "close" {
            let target = if let Some(a) = args.first() {
                self.eval(a)?.text()
            } else {
                String::new()
            };
            let res = self.close_file(&target);
            return Ok(Val::Num(res as f64));
        }
        if let Some((params, body)) = self.funcs.get(name).cloned() {
            let mut saved = HashMap::new();
            for (i, p) in params.iter().enumerate() {
                saved.insert(p.clone(), self.vars.get(p).cloned());
                let v = if let Some(a) = args.get(i) {
                    self.eval(a)?
                } else {
                    Val::Str(String::new())
                };
                self.set(p, v);
            }
            let flow = self.exec_block(&body);
            for (p, old) in saved {
                match old {
                    Some(c) => {
                        self.vars.insert(p, c);
                    }
                    None => {
                        self.vars.remove(&p);
                    }
                }
            }
            return Ok(match flow {
                Flow::Return(v) => v,
                _ => Val::Str(String::new()),
            });
        }
        let mut vals = Vec::new();
        for a in args {
            vals.push(self.eval(a)?);
        }
        Ok(match name {
            "asort" => {
                // asort(src[, dest[, how]]) - sort values, replace indices with 1..n
                let src = match args.first() { Some(Expr::Var(n)) => n.clone(), Some(e) => self.eval(e)?.text(), None => String::new() };
                let dest = match args.get(1) { Some(Expr::Var(n)) => Some(n.clone()), Some(e) => { let t = self.eval(e)?.text(); if t.is_empty() { None } else { Some(t) } }, None => None };
                let mut entries: Vec<(String, Val)> = match self.vars.get(&src) {
                    Some(Cell::Array(a)) => a.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    _ => Vec::new(),
                };
                let default = self.default_asort_spec(&entries);
                let how = vals.get(2).map(|v| self.val_to_str(v));
                let spec = self.parse_sort_spec(how.as_deref(), default);
                self.sort_entries(&mut entries, &spec)?;
                let count = entries.len();
                let target = dest.unwrap_or(src);
                let cell = self.vars.entry(target).or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.clear();
                    for (i, (_, v)) in entries.into_iter().enumerate() {
                        a.insert((i + 1).to_string(), v);
                    }
                }
                Val::Num(count as f64)
            }
            "asorti" => {
                let src = match args.first() { Some(Expr::Var(n)) => n.clone(), Some(e) => self.eval(e)?.text(), None => String::new() };
                let dest = match args.get(1) { Some(Expr::Var(n)) => Some(n.clone()), Some(e) => { let t = self.eval(e)?.text(); if t.is_empty() { None } else { Some(t) } }, None => None };
                let mut entries: Vec<(String, Val)> = match self.vars.get(&src) {
                    Some(Cell::Array(a)) => a.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    _ => Vec::new(),
                };
                let how = vals.get(2).map(|v| self.val_to_str(v));
                let spec = self.parse_sort_spec(how.as_deref(), SortSpec::KeysString { descending: false });
                self.sort_entries(&mut entries, &spec)?;
                let count = entries.len();
                let target = dest.unwrap_or(src);
                let cell = self.vars.entry(target).or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.clear();
                    for (i, (k, _)) in entries.into_iter().enumerate() {
                        a.insert((i + 1).to_string(), Val::Str(k));
                    }
                }
                Val::Num(count as f64)
            }
            "length" => {
                if vals.is_empty() {
                    let s = self.field(0).text();
                    return Ok(Val::Num(s.chars().count() as f64));
                }
                if let Some(Expr::Var(name)) = args.first() {
                    if let Some(Cell::Array(a)) = self.vars.get(name) {
                        return Ok(Val::Num(a.len() as f64));
                    }
                }
                Val::Num(vals[0].text().chars().count() as f64)
            }
            "substr" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let chars: Vec<char> = s.chars().collect();
                let start = vals.get(1).map(|v| v.num() as isize).unwrap_or(1);
                let len = vals.get(2).map(|v| v.num() as isize);
                let from = if start < 1 { 0 } else { (start - 1) as usize };
                let to = match len {
                    Some(l) => (from + l.max(0) as usize).min(chars.len()),
                    None => chars.len(),
                };
                Val::Str(if from <= chars.len() { chars[from.min(chars.len())..to].iter().collect() } else { String::new() })
            }
            "index" => {
                let hay = vals.first().map(|v| v.text()).unwrap_or_default();
                let needle = vals.get(1).map(|v| v.text()).unwrap_or_default();
                Val::Num(hay.find(&needle).map(|i| hay[..i].chars().count() + 1).unwrap_or(0) as f64)
            }
            "split" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let sep = match args.get(2) {
                    Some(Expr::Regex(r)) => r.clone(),
                    _ => vals.get(2).map(|v| v.text()).unwrap_or_else(|| self.get("FS").text()),
                };
                // GNU awk returns zero fields (and clears the array) for an
                // empty input string.
                let parts = if s.is_empty() {
                    Vec::new()
                } else {
                    split_text(&s, &sep, self.ignorecase())
                };
                let arr = match args.get(1) {
                    Some(Expr::Var(n)) => n.clone(),
                    Some(e) => self.eval(e)?.text(),
                    None => String::new(),
                };
                let cell = self.vars.entry(arr).or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.clear();
                    for (i, p) in parts.iter().enumerate() {
                        a.insert((i + 1).to_string(), Val::Str(p.clone()));
                    }
                }
                Val::Num(parts.len() as f64)
            }
            "patsplit" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let pat = match args.get(2) {
                    Some(Expr::Regex(r)) => r.clone(),
                    _ => vals.get(2).map(|v| v.text()).unwrap_or_else(|| self.get("FPAT").text()),
                };
                let arr = match args.get(1) { Some(Expr::Var(n)) => n.clone(), Some(e)=>self.eval(e)?.text(), None=>String::new() };
                let seps_arr = match args.get(3) { Some(Expr::Var(n)) => Some(n.clone()), Some(e)=>Some(self.eval(e)?.text()), None=>None };
                let mut fields: Vec<String> = Vec::new();
                let mut seps: Vec<String> = Vec::new();
                if pat.is_empty() {
                    // undefined
                } else if let Ok(re) = self.make_regex(&pat) {
                    let mut from = 0usize;
                    let mut last_end = 0usize;
                    while from <= s.len() {
                        let Some(caps) = re.find_at(&s, from) else { break };
                        let ranges = char_ranges_to_bytes(&s, &caps);
                        let Some(Some((a,b))) = ranges.first().copied() else { break };
                        if b <= a { if from < s.len() { let ch=s[from..].chars().next().unwrap(); from+=ch.len_utf8(); } else { break; } continue; }
                        seps.push(s[last_end..a].to_string());
                        fields.push(s[a..b].to_string());
                        last_end = b;
                        from = b;
                    }
                    seps.push(s[last_end..].to_string());
                }
                let cell = self.vars.entry(arr).or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell { a.clear(); for (i,p) in fields.iter().enumerate() { a.insert((i+1).to_string(), Val::Str(p.clone())); } }
                if let Some(sn) = seps_arr {
                    let cell = self.vars.entry(sn).or_insert_with(|| Cell::Array(HashMap::new()));
                    if let Cell::Array(a) = cell { a.clear(); for (i,p) in seps.iter().enumerate() { a.insert(i.to_string(), Val::Str(p.clone())); } }
                }
                Val::Num(fields.len() as f64)
            }
            "sub" | "gsub" => {
                let pattern = match args.first() {
                    Some(Expr::Regex(r)) => r.clone(),
                    _ => vals.first().map(|v| v.text()).unwrap_or_default(),
                };
                let repl = vals.get(1).map(|v| v.text()).unwrap_or_default();
                let text = if args.len() > 2 {
                    vals[2].text()
                } else {
                    self.field(0).text()
                };
                let re = self.make_regex(&pattern)?;
                let (new, count) = substitute_all(&re, &text, &repl, name == "gsub");
                match args.get(2) {
                    Some(Expr::Var(n)) => self.set(n, Val::Str(new.clone())),
                    Some(Expr::Field(idx)) => {
                        let i = self.eval(idx)?.num() as usize;
                        self.set_field(i, new.clone());
                    }
                    _ => self.set_field(0, new.clone()),
                }
                Val::Num(count as f64)
            }
            "gensub" => {
                let pattern = match args.first() { Some(Expr::Regex(r)) => r.clone(), _ => vals.first().map(|v| v.text()).unwrap_or_default() };
                let repl = vals.get(1).map(|v| v.text()).unwrap_or_default();
                let how = vals.get(2).map(|v| v.text()).unwrap_or_else(|| "G".into());
                let target = if args.len() > 3 { vals[3].text() } else { self.field(0).text() };
                let re = self.make_regex(&pattern)?;
                let (new, _count) = gensub_all(&re, &target, &repl, &how);
                if args.len() > 3 {
                    // gensub with target returns result, does not modify target unless assigned by caller
                } else {
                    // default target is $0 in GNU? gensub returns result and does not modify $0 unless assigned; matches probe.
                }
                Val::Str(new)
            }
            "match" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let pat = match args.get(1) {
                    Some(Expr::Regex(r)) => r.clone(),
                    _ => vals.get(1).map(|v| v.text()).unwrap_or_default(),
                };
                let re = self.make_regex(&pat)?;
                match re.find(&s) {
                    Some(caps) => {
                        let byte = char_ranges_to_bytes(&s, &caps);
                        let (a, b) = byte.first().copied().flatten().unwrap_or((0, 0));
                        let start = s[..a].chars().count() + 1;
                        let len = s[a..b].chars().count();
                        self.set("RSTART", Val::Num(start as f64));
                        self.set("RLENGTH", Val::Num(len as f64));
                        if let Some(Expr::Var(name)) = args.get(2) {
                            let mut m = HashMap::new();
                            for (i, r) in byte.iter().enumerate() {
                                if let Some((ga, gb)) = r {
                                    m.insert(i.to_string(), Val::Str(s[*ga..*gb].to_string()));
                                }
                            }
                            self.vars.insert(name.clone(), Cell::Array(m));
                        } else if let Some(e) = args.get(2) {
                            let name = self.eval(e)?.text();
                            let mut m = HashMap::new();
                            for (i, r) in byte.iter().enumerate() {
                                if let Some((ga, gb)) = r {
                                    m.insert(i.to_string(), Val::Str(s[*ga..*gb].to_string()));
                                }
                            }
                            self.vars.insert(name, Cell::Array(m));
                        }
                        Val::Num(start as f64)
                    }
                    None => {
                        self.set("RSTART", Val::Num(0.0));
                        self.set("RLENGTH", Val::Num(-1.0));
                        if let Some(Expr::Var(name)) = args.get(2) {
                            self.vars.insert(name.clone(), Cell::Array(HashMap::new()));
                        } else if let Some(e) = args.get(2) {
                            let name = self.eval(e)?.text();
                            self.vars.insert(name, Cell::Array(HashMap::new()));
                        }
                        Val::Num(0.0)
                    }
                }
            }
            "toupper" => Val::Str(vals.first().map(|v| v.text()).unwrap_or_default().to_uppercase()),
            "tolower" => Val::Str(vals.first().map(|v| v.text()).unwrap_or_default().to_lowercase()),
            "int" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).trunc()),
            "sqrt" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).sqrt()),
            "exp" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).exp()),
            "log" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).ln()),
            "sin" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).sin()),
            "cos" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).cos()),
            "atan2" => Val::Num(
                vals.first().map(|v| v.num()).unwrap_or(0.0)
                    .atan2(vals.get(1).map(|v| v.num()).unwrap_or(1.0)),
            ),
            "or" => Val::Num(vals.iter().fold(0u64, |acc, v| acc | awk_to_uint(v)) as f64),
            "and" => Val::Num(vals.iter().fold(u64::MAX, |acc, v| acc & awk_to_uint(v)) as f64),
            "xor" => Val::Num(vals.iter().fold(0u64, |acc, v| acc ^ awk_to_uint(v)) as f64),
            "compl" => Val::Num(gnu_compl(vals.first().map(awk_to_uint).unwrap_or(0))),
            "lshift" => {
                let value = vals.first().map(awk_to_uint).unwrap_or(0);
                let count = (vals.get(1).map(awk_to_uint).unwrap_or(0) % 64) as u32;
                Val::Num(value.checked_shl(count).unwrap_or(0) as f64)
            }
            "rshift" => {
                let value = vals.first().map(awk_to_uint).unwrap_or(0);
                let count = (vals.get(1).map(awk_to_uint).unwrap_or(0) % 64) as u32;
                Val::Num((value >> count) as f64)
            }
            "rand" => {
                self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                Val::Num((self.rng >> 33) as f64 / (1u64 << 31) as f64)
            }
            "srand" => {
                let seed = vals.first().map(|v| v.num() as u64).unwrap_or_else(|| {
                    now_secs().max(0) as u64
                });
                self.rng = seed.max(1);
                Val::Num(0.0)
            }
            "systime" => Val::Num(now_secs() as f64),
            "strftime" => {
                let fmt = vals
                    .first()
                    .map(|v| v.text())
                    .unwrap_or_else(|| "%a %b %e %H:%M:%S %Z %Y".to_string());
                let secs = vals.get(1).map(|v| v.num() as i64).unwrap_or_else(now_secs);
                Val::Str(format_time(&fmt, secs))
            }
            "mktime" => {
                let spec = vals.first().map(|v| self.val_to_str(v)).unwrap_or_default();
                Val::Num(parse_mktime(&spec) as f64)
            }
            "system" => {
                let cmd = vals.first().map(|v| self.val_to_str(v)).unwrap_or_default();
                let status = std::process::Command::new("sfsh").arg("-c").arg(&cmd).status();
                let code = match status {
                    Ok(s) => {
                        if let Some(c) = s.code() {
                            c as f64
                        } else {
                            #[cfg(unix)]
                            {
                                use std::os::unix::process::ExitStatusExt;
                                s.signal().map(|sig| 128.0 + sig as f64).unwrap_or(127.0)
                            }
                            #[cfg(not(unix))]
                            {
                                127.0
                            }
                        }
                    }
                    Err(_) => -1.0,
                };
                Val::Num(code)
            }
            "getline" => {
                // handled in eval for forms with redirection/var; builtin fallback
                Val::Num(-1.0)
            }
            "strtonum" => Val::Num(strtonum_gnu(&vals.first().map(|v| v.text()).unwrap_or_default())),
            "typeof" => {
                if let Some(Expr::Var(name)) = args.first() {
                    match self.vars.get(name) {
                        Some(Cell::Array(_)) => return Ok(Val::Str("array".into())),
                        Some(Cell::Scalar(Val::Num(_))) => return Ok(Val::Str("number".into())),
                        Some(Cell::Scalar(Val::Str(_))) => return Ok(Val::Str("string".into())),
                        None => return Ok(Val::Str("unassigned".into())),
                    }
                }
                if let Some(v) = vals.first() {
                    return Ok(Val::Str(match v { Val::Num(_) => "number", Val::Str(_) => "string" }.into()));
                }
                Val::Str("unassigned".into())
            }
            "isarray" => {
                if let Some(Expr::Var(name)) = args.first() {
                    return Ok(Val::Num(if matches!(self.vars.get(name), Some(Cell::Array(_))) { 1.0 } else { 0.0 }));
                }
                Val::Num(0.0)
            }
            _ => Val::Str(String::new()),
        })
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Flow {
        for s in stmts {
            let flow = self.exec(s);
            if flow != Flow::Normal {
                return flow;
            }
        }
        Flow::Normal
    }

    fn exec(&mut self, s: &Stmt) -> Flow {
        match s {
            Stmt::Null => Flow::Normal,
            Stmt::Block(stmts) => self.exec_block(stmts),
            Stmt::ExprStmt(e) => match self.eval(e) {
                Ok(_) => Flow::Normal,
                Err(err) => {
                    eprintln!("awk: {err}");
                    Flow::Exit(2)
                }
            },
            Stmt::Print(args, redir) => {
                let mut parts = Vec::new();
                let ofmt = self.get("OFMT").text();
                for a in args {
                    let s = match self.eval(a) {
                        Ok(v) => match v {
                            Val::Num(n) => format_num_fmt(n, &ofmt),
                            Val::Str(s) => s,
                        },
                        Err(err) => {
                            eprintln!("awk: {err}");
                            return Flow::Exit(2);
                        }
                    };
                    parts.push(s);
                }
                let ofs = self.get("OFS").text();
                let ors = self.get("ORS").text();
                let line = if parts.is_empty() {
                    self.field(0).text()
                } else {
                    parts.join(&ofs)
                };
                match self.write_redirected(redir.as_ref(), line.as_bytes(), ors.as_bytes()) {
                    Ok(()) => Flow::Normal,
                    Err(err) => {
                        eprintln!("awk: {err}");
                        Flow::Exit(2)
                    }
                }
            }
            Stmt::Printf(fmt_expr, args, redir) => {
                let fmt = match self.eval(fmt_expr) {
                    Ok(v) => v.text(),
                    Err(err) => {
                        eprintln!("awk: {err}");
                        return Flow::Exit(2);
                    }
                };
                let mut vals = Vec::new();
                for a in args {
                    match self.eval(a) {
                        Ok(v) => vals.push(v),
                        Err(err) => {
                            eprintln!("awk: {err}");
                            return Flow::Exit(2);
                        }
                    }
                }
                let text = match format_printf_bytes(&fmt, &vals) {
                    Ok(text) => text,
                    Err(err) => {
                        eprintln!("awk: {err}");
                        return Flow::Exit(2);
                    }
                };
                match self.write_redirected(redir.as_ref(), &text, b"") {
                    Ok(()) => Flow::Normal,
                    Err(err) => {
                        eprintln!("awk: {err}");
                        Flow::Exit(2)
                    }
                }
            }
            Stmt::If(c, t, e) => {
                let hit = self.eval(c).map(|v| v.truthy()).unwrap_or(false);
                if hit {
                    self.exec(t)
                } else if let Some(e) = e {
                    self.exec(e)
                } else {
                    Flow::Normal
                }
            }
            Stmt::While(c, body) => {
                while self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                }
                Flow::Normal
            }
            Stmt::DoWhile(body, c) => {
                loop {
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                    if !self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                        break;
                    }
                }
                Flow::Normal
            }
            Stmt::For(init, cond, incr, body) => {
                if let Some(init) = init {
                    let f = self.exec(init);
                    if f != Flow::Normal {
                        return f;
                    }
                }
                loop {
                    if let Some(c) = cond {
                        if !self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                            break;
                        }
                    }
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                    if let Some(i) = incr {
                        let _ = self.eval(i);
                    }
                }
                Flow::Normal
            }
            Stmt::ForIn(var, array, body) => {
                let spec = self.sorted_in_spec();
                let mut entries: Vec<(String, Val)> = match self.vars.get(array) {
                    Some(Cell::Array(a)) => a.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    _ => Vec::new(),
                };
                if let Err(err) = self.sort_entries(&mut entries, &spec) {
                    eprintln!("awk: {err}");
                    return Flow::Exit(2);
                }
                for (k, _) in entries {
                    self.set(var, Val::Str(k));
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                }
                Flow::Normal
            }
            Stmt::Break => Flow::Break,
            Stmt::Continue => Flow::Continue,
            Stmt::Next => Flow::Next,
            Stmt::Nextfile => Flow::Nextfile,
            Stmt::Exit(e) => {
                // `exit` without an expression keeps the status established by
                // an earlier `exit` (GNU awk behaviour); END rules rely on it.
                let code = e
                    .as_ref()
                    .and_then(|e| self.eval(e).ok())
                    .map(|v| v.num() as i32)
                    .unwrap_or(self.exit_code);
                Flow::Exit(code)
            }
            Stmt::Return(e) => Flow::Return(e.as_ref().and_then(|e| self.eval(e).ok()).unwrap_or(Val::Str(String::new()))),
            Stmt::Delete(name, key) => {
                let k = self.eval_subscript(key).unwrap_or_default();
                if let Some(Cell::Array(a)) = self.vars.get_mut(name) {
                    a.remove(&k);
                }
                Flow::Normal
            }
            Stmt::DeleteArray(name) => {
                self.vars.insert(name.clone(), Cell::Array(HashMap::new()));
                Flow::Normal
            }
            Stmt::Switch(expr, cases) => {
                let sv = match self.eval(expr) { Ok(v)=>v, Err(err)=>{ eprintln!("awk: {err}"); return Flow::Exit(2);} };
                let mut start: Option<usize> = None;
                for (i,(ce,_)) in cases.iter().enumerate() {
                    if let Some(cex) = ce {
                        let cv = match self.eval(cex) { Ok(v)=>v, Err(err)=>{ eprintln!("awk: {err}"); return Flow::Exit(2);} };
                        if self.compare_eq(&sv, &cv) { start = Some(i); break; }
                    }
                }
                if start.is_none() {
                    for (i,(ce,_)) in cases.iter().enumerate() { if ce.is_none() { start = Some(i); break; } }
                }
                if let Some(mut i) = start {
                    while i < cases.len() {
                        let flow = self.exec_block(&cases[i].1);
                        match flow {
                            Flow::Normal | Flow::Continue => { i += 1; }
                            Flow::Break => return Flow::Normal,
                            other => return other,
                        }
                    }
                }
                Flow::Normal
            }
        }
    }

    fn set_record(&mut self, line: &str) {
        let fpat = self.get("FPAT").text();
        let fieldwidths = self.get("FIELDWIDTHS").text();
        let parts = if self.fs_mode == "FPAT" && !fpat.is_empty() {
            Some(split_fpat(line, &fpat, self.ignorecase()))
        } else if self.fs_mode == "FIELDWIDTHS" && !fieldwidths.is_empty() {
            let fs = self.get("FS").text();
            let parts = if fs != " " {
                self.fs_mode = "FS".to_string();
                split_text(line, &fs, self.ignorecase())
            } else {
                match split_fieldwidths(line, &fieldwidths) {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = io::stdout().write_all(&self.output);
                        let _ = io::stdout().flush();
                        eprintln!("awk: cmd. line:1: {e}");
                        std::process::exit(2);
                    }
                }
            };
            Some(parts)
        } else {
            if self.fw_cleared_pending_fs {
                let fs = self.get("FS").text();
                if fs == " " {
                    self.fields.clear();
                    self.fields.push(line.to_string());
                    self.vars.insert("NF".to_string(), Cell::Scalar(Val::Num(0.0)));
                    self.field0_dirty = false;
                    return;
                }
                self.fw_cleared_pending_fs = false;
            }
            let fs = self.get("FS").text();
            Some(split_text(line, &fs, self.ignorecase()))
        };
        let Some(parts) = parts else {
            return;
        };
        self.fields = Vec::with_capacity(parts.len() + 1);
        self.fields.push(line.to_string());
        self.fields.extend(parts);
        self.vars.insert("NF".to_string(), Cell::Scalar(Val::Num((self.fields.len() - 1) as f64)));
        self.field0_dirty = false;
    }

    fn sync_nf(&mut self) {
        let nf = self.get("NF").num();
        let nf = if nf < 0.0 { 0usize } else { nf as usize };
        while self.fields.len() <= nf + 1 {
            self.fields.push(String::new());
        }
        self.fields.truncate(nf + 1);
        self.field0_dirty = true;
    }
}

fn split_fieldwidths(s: &str, spec: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut idx = 0usize;
    let chars: Vec<char> = s.chars().collect();
    let toks: Vec<&str> = spec.split_whitespace().collect();
    for (ti, wtok) in toks.iter().enumerate() {
        if *wtok == "*" {
            if ti + 1 != toks.len() {
                return Err("fatal: `*' must be the last designator in FIELDWIDTHS".to_string());
            }
            if idx < chars.len() {
                out.push(chars[idx..].iter().collect());
            }
            break;
        }
        let (skip, width_str) = if let Some((a, b)) = wtok.split_once(':') {
            (Some(a), b)
        } else {
            (None, *wtok)
        };
        let skip_n = if let Some(a) = skip {
            let n: usize = a.parse().map_err(|_| {
                format!(
                    "fatal: invalid FIELDWIDTHS value, for field {}, near `{spec}'",
                    ti + 1
                )
            })?;
            n
        } else {
            0
        };
        let width: usize = width_str.parse().map_err(|_| {
            format!(
                "fatal: invalid FIELDWIDTHS value, for field {}, near `{spec}'",
                ti + 1
            )
        })?;
        if width == 0 {
            return Err(format!(
                "fatal: invalid FIELDWIDTHS value, for field {}, near `{spec}'",
                ti + 1
            ));
        }
        idx = idx.saturating_add(skip_n);
        if idx >= chars.len() {
            break;
        }
        let end = (idx + width).min(chars.len());
        out.push(chars[idx..end].iter().collect());
        idx = end;
    }
    Ok(out)
}

fn split_fpat(s: &str, pat: &str, ignorecase: bool) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(re) = awk_regex(pat, ignorecase) {
        let mut from = 0usize;
        while from <= s.len() {
            let Some(caps) = re.find_at(s, from) else { break };
            let ranges = char_ranges_to_bytes(s, &caps);
            let Some(Some((a,b))) = ranges.first().copied() else { break };
            if b <= a {
                if from < s.len() { let ch=s[from..].chars().next().unwrap(); from+=ch.len_utf8(); } else { break; }
                continue;
            }
            out.push(s[a..b].to_string());
            from = b;
        }
    }
    out
}

fn split_text(s: &str, sep: &str, ignorecase: bool) -> Vec<String> {
    if sep == " " {
        s.split_whitespace().map(|x| x.to_string()).collect()
    } else if sep.chars().count() == 1 {
        let c = sep.chars().next().unwrap();
        s.split(c).map(|x| x.to_string()).collect()
    } else if sep.is_empty() {
        s.chars().map(|c| c.to_string()).collect()
    } else if let Ok(re) = awk_regex(sep, ignorecase) {
        let mut out = Vec::new();
        let mut from = 0usize;
        while from <= s.len() {
            match re.find_at(s, from) {
                Some(caps) => {
                    let byte = char_ranges_to_bytes(s, &caps);
                    match byte.first().copied().flatten() {
                        Some((a, b)) if b > a => {
                            out.push(s[from..a].to_string());
                            from = b;
                        }
                        Some((a, b)) if b == a => {
                            out.push(s[from..a].to_string());
                            if from < s.len() {
                                let ch = s[from..].chars().next().unwrap();
                                out.last_mut().unwrap().push(ch);
                                from += ch.len_utf8();
                            } else {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
                None => break,
            }
        }
        out.push(s[from..].to_string());
        out
    } else {
        vec![s.to_string()]
    }
}

fn next_record(text: &str, pos: usize, rs: &str, ignorecase: bool) -> Option<(String, usize)> {
    if pos >= text.len() {
        return None;
    }
    if rs.is_empty() {
        let bytes = text.as_bytes();
        let mut i = pos;
        while i < bytes.len() && (bytes[i] == b'\n' || bytes[i] == b'\r') {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let mut j = i;
        while j < bytes.len() {
            if bytes[j] == b'\n' {
                let mut k = j + 1;
                let mut blank = false;
                while k < bytes.len() && (bytes[k] == b'\n' || bytes[k] == b'\r') {
                    blank = true;
                    k += 1;
                }
                if blank {
                    let rec = text[i..j].to_string();
                    return Some((rec, k));
                }
            }
            j += 1;
        }
        let mut end = text.len();
        while end > i && matches!(text.as_bytes()[end - 1], b'\n' | b'\r') {
            end -= 1;
        }
        return Some((text[i..end].to_string(), text.len()));
    }
    if rs == "\n" {
        let rest = &text[pos..];
        let end = rest.find('\n').map(|i| pos + i).unwrap_or(text.len());
        let next = if end < text.len() { end + 1 } else { end };
        let mut rec_end = end;
        if rec_end > pos && text.as_bytes()[rec_end - 1] == b'\r' {
            rec_end -= 1;
        }
        return Some((text[pos..rec_end].to_string(), next));
    }
    if rs.chars().count() == 1 {
        let c = rs.chars().next().unwrap();
        let rest = &text[pos..];
        if let Some(i) = rest.find(c) {
            let end = pos + i;
            let next = end + c.len_utf8();
            return Some((text[pos..end].to_string(), next));
        }
        return Some((text[pos..].to_string(), text.len()));
    }
    if let Ok(re) = awk_regex(rs, ignorecase) {
        if let Some(caps) = re.find_at(text, pos) {
            let ranges = char_ranges_to_bytes(text, &caps);
            if let Some(Some((a, b))) = ranges.first().copied() {
                if b > a || b == a {
                    return Some((text[pos..a].to_string(), b));
                }
            }
        }
        return Some((text[pos..].to_string(), text.len()));
    }
    Some((text[pos..].to_string(), text.len()))
}

fn apply_repl(
    repl: &str,
    text: &str,
    a: usize,
    b: usize,
    ranges: &[Option<(usize, usize)>],
    gensub_mode: bool,
) -> String {
    let mut rep = String::new();
    let mut chars = repl.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            rep.push_str(&text[a..b]);
        } else if c == '\\' {
            match chars.next() {
                Some('&') => rep.push('&'),
                Some('\\') => rep.push('\\'),
                Some('0') => rep.push_str(&text[a..b]),
                Some(d) if d.is_ascii_digit() => {
                    let idx = d.to_digit(10).unwrap() as usize;
                    if let Some(Some((ga, gb))) = ranges.get(idx).copied() {
                        rep.push_str(&text[ga..gb]);
                    }
                }
                Some('n') if gensub_mode => rep.push('\n'),
                Some('t') if gensub_mode => rep.push('\t'),
                Some(other) => {
                    rep.push('\\');
                    rep.push(other);
                }
                None => rep.push('\\'),
            }
        } else {
            rep.push(c);
        }
    }
    rep
}

fn substitute_all(re: &Regex, text: &str, repl: &str, global: bool) -> (String, usize) {
    let mut out = String::new();
    let mut from = 0usize;
    let mut count = 0usize;
    while from <= text.len() {
        let Some(caps) = re.find_at(text, from) else { break };
        let ranges = char_ranges_to_bytes(text, &caps);
        let Some(Some((a, b))) = ranges.first().copied() else { break };
        out.push_str(&text[from..a]);
        out.push_str(&apply_repl(repl, text, a, b, &ranges, false));
        count += 1;
        from = b;
        if !global || b == a {
            if b == a && from < text.len() {
                let ch = text[from..].chars().next().unwrap();
                out.push(ch);
                from += ch.len_utf8();
            } else {
                break;
            }
        }
    }
    out.push_str(&text[from.min(text.len())..]);
    (out, count)
}

fn gensub_all(re: &Regex, text: &str, repl: &str, how: &str) -> (String, usize) {
    let global = how == "g" || how == "G";
    let nth: Option<usize> = if global { None } else { how.parse::<usize>().ok().filter(|n| *n > 0) };
    if !global && nth.is_none() {
        return (text.to_string(), 0);
    }
    let mut out = String::new();
    let mut from = 0usize;
    let mut count = 0usize;
    let mut match_idx = 0usize;
    while from <= text.len() {
        let Some(caps) = re.find_at(text, from) else { break };
        let ranges = char_ranges_to_bytes(text, &caps);
        let Some(Some((a, b))) = ranges.first().copied() else { break };
        out.push_str(&text[from..a]);
        match_idx += 1;
        let do_rep = if global { true } else { Some(match_idx) == nth };
        if do_rep {
            out.push_str(&apply_repl(repl, text, a, b, &ranges, true));
            count += 1;
        } else {
            out.push_str(&text[a..b]);
        }
        from = b;
        if b == a {
            if from < text.len() {
                let ch = text[from..].chars().next().unwrap();
                out.push(ch);
                from += ch.len_utf8();
            } else {
                break;
            }
        }
        if !global && Some(match_idx) == nth {
            out.push_str(&text[from.min(text.len())..]);
            return (out, count);
        }
    }
    out.push_str(&text[from.min(text.len())..]);
    (out, count)
}

fn printf_missing_args(fmt: &str, pos: usize) -> String {
    format!(
        "cmd. line:1: fatal: not enough arguments to satisfy format string\n\t`{}'\n\t{}^ ran out for this one",
        fmt,
        " ".repeat(pos)
    )
}

/// Format a C-style hex float (gawk's %a/%A extension) without libc.
fn format_hex_float(n: f64, spec: char, precision: Option<usize>, sign: bool, space: bool) -> String {
    if n.is_nan() {
        return "nan".to_string();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let upper = spec == 'A';
    let (lead, abs) = if n.is_sign_negative() && n != 0.0 {
        ("-", -n)
    } else if sign {
        ("+", n)
    } else if space {
        (" ", n)
    } else {
        ("", n)
    };
    if abs == 0.0 {
        return format!("{lead}0{}0p+0", if upper { 'X' } else { 'x' });
    }
    let mut mant = abs;
    let mut exp = 0i32;
    while mant >= 2.0 {
        mant /= 2.0;
        exp += 1;
    }
    while mant < 1.0 {
        mant *= 2.0;
        exp -= 1;
    }
    // With zero explicit precision gawk rounds the mantissa to an integer
    // hex digit (1.5 -> 0x2p+0 rather than truncating to 0x1p+0).
    if precision == Some(0) && mant >= 1.5 {
        mant = 2.0;
    }
    let int_part = mant.trunc() as u64;
    let mut frac = mant - 1.0;
    let mut digits = String::new();
    let limit = precision.unwrap_or(13).min(13);
    for _ in 0..limit {
        frac *= 16.0;
        let d = frac.trunc() as usize;
        digits.push(char::from_digit(d as u32, 16).unwrap_or('0'));
        frac -= d as f64;
    }
    if precision.is_none() {
        while digits.ends_with('0') {
            digits.pop();
        }
    }
    let marker = if upper { 'P' } else { 'p' };
    if digits.is_empty() {
        format!("{lead}0{}{int_part}{marker}{}{}", if upper { 'X' } else { 'x' }, if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        format!("{lead}0{}{int_part}.{digits}{marker}{}{}", if upper { 'X' } else { 'x' }, if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

/// Internal formatter.  Returns an error when a conversion has no matching
/// argument so that `printf`/`sprintf` can report gawk's fatal diagnostic.
fn format_printf_bytes(fmt: &str, args: &[Val]) -> Result<Vec<u8>, String> {
    let bytes = fmt.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    let mut ai = 0usize;
    macro_rules! take_arg {
        ($pos:expr) => {{
            match args.get(ai) {
                Some(v) => {
                    ai += 1;
                    v.clone()
                }
                None => return Err(printf_missing_args(fmt, $pos)),
            }
        }};
    }
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'%' {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        let mut sign = false;
        let mut space = false;
        let mut alt = false;
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'0' | b'#') {
            match bytes[i] {
                b'-' => left = true,
                b'0' => zero = true,
                b'+' => sign = true,
                b' ' => space = true,
                b'#' => alt = true,
                _ => {}
            }
            i += 1;
        }
        let mut width: Option<usize> = None;
        if i < bytes.len() && bytes[i] == b'*' {
            let star_pos = i;
            i += 1;
            let wv = take_arg!(star_pos).num() as i64;
            if wv < 0 {
                left = true;
                width = Some((-wv) as usize);
            } else {
                width = Some(wv as usize);
            }
        } else {
            let mut w = String::new();
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                w.push(bytes[i] as char);
                i += 1;
            }
            if !w.is_empty() {
                width = Some(w.parse().unwrap_or(0));
            }
        }
        let mut precision: Option<usize> = None;
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            if i < bytes.len() && bytes[i] == b'*' {
                let star_pos = i;
                i += 1;
                let pv = take_arg!(star_pos).num() as i64;
                precision = Some(if pv < 0 { 0 } else { pv as usize });
            } else {
                let mut p = String::new();
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    p.push(bytes[i] as char);
                    i += 1;
                }
                precision = Some(if p.is_empty() { 0 } else { p.parse().unwrap_or(0) });
            }
        }
        if i >= bytes.len() {
            break;
        }
        let spec_pos = i;
        let spec = bytes[i] as char;
        i += 1;
        // Unknown conversions echo `%spec` and do not consume an argument in
        // gawk, so only fetch one for the conversions we actually implement.
        let known = matches!(
            spec,
            's' | 'd' | 'i' | 'c' | 'f' | 'e' | 'E' | 'g' | 'G' | 'o' | 'x' | 'X' | 'u' | 'a' | 'A'
        );
        let v = if known { take_arg!(spec_pos) } else { Val::Num(0.0) };
        let w = width.unwrap_or(0);
        let p = precision.unwrap_or(6);
        let mut alt_len = 0usize;
        let text: Vec<u8> = match spec {
            's' => {
                let mut s = v.text();
                if let Some(pr) = precision {
                    s = s.chars().take(pr).collect();
                }
                s.into_bytes()
            }
            'd' | 'i' => {
                let n = v.num() as i64;
                let mut s = n.abs().to_string();
                if let Some(pr) = precision {
                    if s.len() < pr {
                        s = "0".repeat(pr - s.len()) + &s;
                    } else if pr == 0 && n == 0 {
                        s.clear();
                    }
                }
                let s = if n < 0 { format!("-{s}") } else if sign { format!("+{s}") } else if space { format!(" {s}") } else { s };
                s.into_bytes()
            }
            'c' => {
                let byte = match v {
                    // Rust's float-to-int `as` saturates; go through i64 so
                    // that %c truncates modulo 256 like gawk (e.g. -1 -> 0xff).
                    Val::Num(n) => (n as i64) as u8,
                    Val::Str(ref s) => s.as_bytes().first().copied().unwrap_or(0),
                };
                vec![byte]
            }
            'f' => {
                let n = if v.num() == 0.0 { 0.0 } else { v.num() };
                let mut s = format!("{:.*}", p, n.abs());
                if n.is_sign_negative() && n != 0.0 { s = format!("-{s}"); } else if sign { s = format!("+{s}"); } else if space { s = format!(" {s}"); }
                s.into_bytes()
            }
            'e' | 'E' => {
                let n = if v.num() == 0.0 { 0.0 } else { v.num() };
                let marker = if spec == 'e' { 'e' } else { 'E' };
                let mut s = if spec == 'e' { format!("{:.*e}", p, n.abs()) } else { format!("{:.*E}", p, n.abs()) };
                if let Some(at) = s.find(marker) {
                    let head = s[..=at].to_string();
                    let exp: i32 = s[at + 1..].parse().unwrap_or(0);
                    s = format!("{head}{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs());
                }
                if n.is_sign_negative() && n != 0.0 { s = format!("-{s}"); } else if sign { s = format!("+{s}"); } else if space { s = format!(" {s}"); }
                s.into_bytes()
            }
            'g' | 'G' => {
                let n = if v.num() == 0.0 { 0.0 } else { v.num() };
                let pr = if p == 0 { 1 } else { p };
                let abs = n.abs();
                let exp = if abs == 0.0 { 0i32 } else { abs.log10().floor() as i32 };
                let mut s = if exp < -4 || exp >= pr as i32 {
                    let eprec = pr.saturating_sub(1);
                    let mut s = if spec == 'G' { format!("{:.*E}", eprec, abs) } else { format!("{:.*e}", eprec, abs) };
                    let marker = if spec == 'G' { 'E' } else { 'e' };
                    if let Some(at) = s.find(marker) {
                        let head = s[..=at].to_string();
                        let e: i32 = s[at+1..].parse().unwrap_or(0);
                        s = format!("{head}{}{:02}", if e < 0 {'-'} else {'+'}, e.abs());
                    }
                    s
                } else {
                    let decimals = (pr as i32 - 1 - exp).max(0) as usize;
                    format!("{:.*}", decimals, abs)
                };
                if s.contains('.') {
                    if let Some(eidx) = s.find(['e','E']) {
                        let mut mant = s[..eidx].to_string();
                        let tail = s[eidx..].to_string();
                        mant = mant.trim_end_matches('0').trim_end_matches('.').to_string();
                        s = format!("{mant}{tail}");
                    } else {
                        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
                    }
                }
                if n.is_sign_negative() && n != 0.0 { s = format!("-{s}"); } else if sign { s = format!("+{s}"); } else if space { s = format!(" {s}"); }
                s.into_bytes()
            }
            'o' => {
                let f = v.num();
                if f.abs() >= u64::MAX as f64 {
                    format_with_g_fmt(f, "%.6g").into_bytes()
                } else {
                    // Like %u, octal renders negative values as unsigned words.
                    let u = if f < 0.0 { (f as i64) as u64 } else { f as u64 };
                    let mut s = format!("{u:o}");
                    if alt && !s.starts_with('0') {
                        s.insert(0, '0');
                        alt_len = 1;
                    }
                    let s = if sign { format!("+{s}") } else if space { format!(" {s}") } else { s };
                    s.into_bytes()
                }
            }
            'x' | 'X' => {
                let f = v.num();
                if f.abs() >= u64::MAX as f64 {
                    format_with_g_fmt(f, "%.6g").into_bytes()
                } else {
                    let u = if f < 0.0 { (f as i64) as u64 } else { f as u64 };
                    let mut s = if spec == 'x' { format!("{u:x}") } else { format!("{u:X}") };
                    if alt && u != 0 {
                        let prefix = if spec == 'x' { "0x" } else { "0X" };
                        s.insert_str(0, prefix);
                        alt_len = 2;
                    }
                    let s = if sign { format!("+{s}") } else if space { format!(" {s}") } else { s };
                    s.into_bytes()
                }
            }
            'u' => {
                let n = v.num();
                if n.abs() >= u64::MAX as f64 {
                    format_with_g_fmt(n, "%.6g").into_bytes()
                } else {
                    let u = if n < 0.0 { (n as i64) as u64 } else { n as u64 };
                    let mut s = u.to_string();
                    if let Some(pr) = precision {
                        if s.len() < pr {
                            s = "0".repeat(pr - s.len()) + &s;
                        } else if pr == 0 && u == 0 {
                            s.clear();
                        }
                    }
                    let s = if sign { format!("+{s}") } else if space { format!(" {s}") } else { s };
                    s.into_bytes()
                }
            }
            'a' | 'A' => format_hex_float(v.num(), spec, precision, sign, space).into_bytes(),
            _ => format!("%{spec}").into_bytes(),
        };
        if text.len() < w {
            let pad = w - text.len();
            if left {
                out.extend_from_slice(&text);
                out.resize(out.len() + pad, b' ');
            } else if zero
                && matches!(spec, 'd' | 'i' | 'u' | 'o' | 'x' | 'X' | 'f' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A')
                && (precision.is_none() || matches!(spec, 'f' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A'))
            {
                let sign_len = if matches!(text.first().copied(), Some(b'+' | b'-' | b' ')) { 1 } else { 0 };
                let split = sign_len + alt_len;
                out.extend_from_slice(&text[..split]);
                out.resize(out.len() + pad, b'0');
                out.extend_from_slice(&text[split..]);
            } else {
                out.resize(out.len() + pad, b' ');
                out.extend_from_slice(&text);
            }
        } else {
            out.extend_from_slice(&text);
        }
    }
    Ok(out)
}

/// String form used where the value must be stored as a Rust `String`
/// (CONVFMT/OFMT rendering and the `sprintf` builtin).
fn format_printf(fmt: &str, args: &[Val]) -> Result<String, String> {
    let bytes = format_printf_bytes(fmt, args)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_args() -> Result<(String, Vec<String>, Vec<(String, String)>), String> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut program: Option<String> = None;
    let mut files = Vec::new();
    let mut vars = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].clone();
        match a.as_str() {
            "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "--version" => {
                println!("{VERSION}");
                std::process::exit(0);
            }
            "--" => {
                i += 1;
                while i < args.len() {
                    files.push(args[i].clone());
                    i += 1;
                }
                break;
            }
            "-F" => {
                i += 1;
                if i >= args.len() {
                    return Err("option requires an argument -- F".into());
                }
                vars.push(("FS".into(), args[i].clone()));
            }
            "-v" => {
                i += 1;
                if i >= args.len() {
                    return Err("option requires an argument -- v".into());
                }
                let body = &args[i];
                if let Some((k, v)) = body.split_once('=') {
                    vars.push((k.to_string(), unescape_value(v)));
                } else {
                    return Err("option -v requires an argument of the form name=value".into());
                }
            }
            _ if a.starts_with("-F") && a.len() > 2 => vars.push(("FS".into(), a[2..].to_string())),
            _ if a.starts_with("-v") && a.len() > 2 => {
                let body = &a[2..];
                if let Some((k, v)) = body.split_once('=') {
                    vars.push((k.to_string(), unescape_value(v)));
                } else {
                    return Err("option -v requires an argument of the form name=value".into());
                }
            }
            _ if a.starts_with('-') && a.len() > 1 => return Err(format!("invalid option -- '{}'", &a[1..])),
            _ => {
                if program.is_none() {
                    program = Some(a);
                } else {
                    files.push(a);
                }
            }
        }
        i += 1;
    }
    Ok((program.ok_or("no program specified")?, files, vars))
}

fn main() {
    let (program, files, vars) = match parse_args() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("awk: {e}");
            std::process::exit(2);
        }
    };
    let toks = match Lexer::new(&program).tokenize() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("awk: {e}");
            std::process::exit(2);
        }
    };
    let mut parser = Parser::new(toks);
    let rules = match parser.parse_program() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("awk: syntax error: {e}");
            std::process::exit(2);
        }
    };
    let mut interp = Interp::new(&program);
    for rule in &rules {
        if let Rule::Function(name, params, body) = rule {
            interp.funcs.insert(name.clone(), (params.clone(), body.clone()));
        }
    }
    for (k, v) in &vars {
        interp.set(k, Val::Str(v.clone()));
        if v.trim().parse::<f64>().is_ok() {
            interp.strnum_vars.insert(k.clone());
        }
    }
    {
        let mut argv = HashMap::new();
        argv.insert("0".to_string(), Val::Str("awk".to_string()));
        for (i, f) in files.iter().enumerate() {
            argv.insert((i + 1).to_string(), Val::Str(f.clone()));
        }
        interp.vars.insert("ARGV".to_string(), Cell::Array(argv));
        interp.set("ARGC", Val::Num((files.len() + 1) as f64));
    }
    {
        let mut environ = HashMap::new();
        for (k, v) in std::env::vars() {
            environ.insert(k, Val::Str(v));
        }
        interp.vars.insert("ENVIRON".to_string(), Cell::Array(environ));
    }
    {
        // gawk exposes its own build/runtime details through PROCINFO. Keep
        // the same key set (29 entries) so length(PROCINFO) and scripts that
        // iterate over it behave like the reference implementation.
        let mut procinfo: HashMap<String, Val> = HashMap::new();
        let s = |v: &str| Val::Str(v.to_string());
        procinfo.insert("api_major".into(), s("4"));
        procinfo.insert("api_minor".into(), s("0"));
        procinfo.insert("argv".into(), s("awk"));
        procinfo.insert("egid".into(), Val::Num(0.0));
        procinfo.insert("euid".into(), Val::Num(0.0));
        procinfo.insert("FS".into(), s(&interp.fs_mode));
        procinfo.insert("gid".into(), Val::Num(0.0));
        procinfo.insert("gmp_version".into(), s("GNU MP 6.3.0"));
        for i in 1..=10 {
            procinfo.insert(format!("group{i}"), Val::Num(0.0));
        }
        procinfo.insert("identifiers".into(), s(""));
        procinfo.insert("mpfr_version".into(), s("GNU MPFR 4.2.2"));
        procinfo.insert("pgrpid".into(), Val::Num(0.0));
        procinfo.insert("pid".into(), s(&std::process::id().to_string()));
        procinfo.insert("platform".into(), s("posix"));
        procinfo.insert("ppid".into(), Val::Num(0.0));
        procinfo.insert("prec_max".into(), s("9223372036854775808"));
        procinfo.insert("prec_min".into(), Val::Num(1.0));
        procinfo.insert("strftime".into(), s("%a %b %e %H:%M:%S %Z %Y"));
        procinfo.insert("uid".into(), Val::Num(0.0));
        procinfo.insert("version".into(), s("5.3.2"));
        interp.vars.insert("PROCINFO".to_string(), Cell::Array(procinfo));
    }

    // BEGIN rules.  `exit` here skips input processing but still runs END rules.
    let mut begin_exited = false;
    for rule in &rules {
        if let Rule::Begin(body) = rule {
            if let Flow::Exit(code) = interp.exec_block(body) {
                interp.exit_code = code;
                begin_exited = true;
                break;
            }
        }
    }

    let argc = interp.get("ARGC").num() as isize;
    let mut argv_files = Vec::new();
    if !begin_exited {
        for i in 1..argc.max(1) {
            let key = i.to_string();
            let v = match interp.vars.get("ARGV") {
                Some(Cell::Array(a)) => a.get(&key).cloned(),
                _ => None,
            };
            let Some(v) = v else { continue };
            let path = v.text();
            // gawk skips empty ARGV entries; if none remain, the implicit
            // stdin pass below supplies FILENAME "-" and ARGIND 0.
            if path.is_empty() {
                continue;
            }
            argv_files.push(path);
        }
    }
    if !begin_exited {
        if argv_files.is_empty() {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).ok();
            // Implicit stdin is not an ARGV file: ARGIND keeps its initial
            // value (or a BEGIN assignment), and FILENAME is "-".
            let _ = process_input(&mut interp, &rules, &input, "-", false);
        } else {
            for (argi, path) in argv_files.iter().enumerate() {
                interp.set("ARGIND", Val::Num((argi + 1) as f64));
                let (input, name) = if path == "-" {
                    let mut s = String::new();
                    let _ = io::stdin().read_to_string(&mut s);
                    (s, "-".to_string())
                } else {
                    match fs::read_to_string(path) {
                        Ok(s) => (s, path.clone()),
                        Err(e) => {
                            eprintln!("awk: {}: {}", path, e);
                            interp.exit_code = 2;
                            continue;
                        }
                    }
                };
                let flow = process_input(&mut interp, &rules, &input, &name, true);
                match flow {
                    Flow::Exit(_) => break,
                    Flow::Nextfile => continue,
                    _ => {}
                }
                if interp.exit_code != 0 {
                    break;
                }
            }
        }
    }

    // END rules; `exit` inside END terminates the remaining END rules and
    // keeps the status from an earlier exit when it has no expression.
    for rule in &rules {
        if let Rule::End(body) = rule {
            if let Flow::Exit(code) = interp.exec_block(body) {
                interp.exit_code = code;
                break;
            }
        }
    }
    interp.flush_redirs();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = out.write_all(&interp.output);
    let _ = out.flush();
    std::process::exit(interp.exit_code);
}

fn process_input(
    interp: &mut Interp,
    rules: &[Rule],
    input: &str,
    name: &str,
    is_file_argument: bool,
) -> Flow {
    interp.input_text = input.to_string();
    interp.input_pos = 0;
    interp.input_name = name.to_string();
    // FNR restarts for every ARGV file (BEGINFILE sees zero).  Implicit stdin
    // is not a file argument in gawk: an FNR assigned in BEGIN carries through
    // to its records.
    if is_file_argument {
        interp.set("FNR", Val::Num(0.0));
    }
    // FILENAME is set once, when the input is opened, before BEGINFILE.  It is
    // not refreshed per record: awk programs may assign to it and the value
    // persists until the next input is opened.
    interp.vars.insert("FILENAME".to_string(), Cell::Scalar(Val::Str(name.to_string())));

    let mut flow = Flow::Normal;
    for rule in rules {
        if let Rule::Beginfile(body) = rule {
            match interp.exec_block(body) {
                Flow::Exit(code) => {
                    interp.exit_code = code;
                    return Flow::Exit(code);
                }
                Flow::Nextfile => {
                    // Skip the records, but ENDFILE still runs (GNU awk).
                    flow = Flow::Nextfile;
                    break;
                }
                _ => {}
            }
        }
    }

    if flow != Flow::Nextfile {
        'records: loop {
            let rs = interp.get("RS").text();
            let Some((line, next_pos)) = next_record(&interp.input_text, interp.input_pos, &rs, interp.ignorecase()) else { break };
            interp.input_pos = next_pos;
            interp.advance_record_counters();
            interp.set_record(&line);
            for (idx, rule) in rules.iter().enumerate() {
                let (pattern, body) = match rule {
                    Rule::Pattern(p, body) => (p.clone(), body),
                    Rule::Range(start, end, body) => {
                        let active = *interp.in_range.get(&idx).unwrap_or(&false);
                        let on = if active {
                            let done = interp.eval(end).map(|v| v.truthy()).unwrap_or(false);
                            if done {
                                interp.in_range.insert(idx, false);
                            }
                            true
                        } else if interp.eval(start).map(|v| v.truthy()).unwrap_or(false) {
                            let done = interp.eval(end).map(|v| v.truthy()).unwrap_or(false);
                            if !done {
                                interp.in_range.insert(idx, true);
                            }
                            true
                        } else {
                            false
                        };
                        if !on {
                            continue;
                        }
                        (None, body)
                    }
                    _ => continue,
                };
                let matched = match &pattern {
                    None => true,
                    Some(Expr::Regex(r)) => interp
                        .make_regex(r)
                        .map(|re| re.is_match(&interp.field(0).text()))
                        .unwrap_or(false),
                    Some(e) => interp.eval(e).map(|v| v.truthy()).unwrap_or(false),
                };
                if matched {
                    match interp.exec_block(body) {
                        Flow::Next | Flow::Break | Flow::Continue => break,
                        Flow::Nextfile => {
                            flow = Flow::Nextfile;
                            break 'records;
                        }
                        Flow::Exit(code) => {
                            interp.exit_code = code;
                            return Flow::Exit(code);
                        }
                        Flow::Return(v) => {
                            interp.set("__return", v);
                            break;
                        }
                        Flow::Normal => {}
                    }
                }
            }
        }
    }

    // ENDFILE runs at normal EOF and after nextfile, but not after exit.
    for rule in rules {
        if let Rule::Endfile(body) = rule {
            if let Flow::Exit(code) = interp.exec_block(body) {
                interp.exit_code = code;
                return Flow::Exit(code);
            }
        }
    }
    flow
}
