use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
Usage: od [OPTION]... [FILE]...
Dump FILEs (or standard input) in octal, decimal, hexadecimal, or ASCII.

  -A RADIX   select the address radix: n (none), o (octal), d, x
  -j BYTES   skip BYTES bytes at the start of each input
  -N BYTES   read at most BYTES bytes
  -t TYPE    select the output format: x1, c, o2, u1, d4, f8
  -w BYTES   output BYTES bytes per line
  -c         same as -t c
  -v         do not squeeze identical lines
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "od (sfc) 1.6.0\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddressRadix {
    Octal,
    Decimal,
    Hex,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FloatKind {
    Half,
    BFloat16,
    Single,
    Double,
    LongDouble,
}

impl FloatKind {
    fn size(self) -> usize {
        match self {
            FloatKind::Half | FloatKind::BFloat16 => 2,
            FloatKind::Single => 4,
            FloatKind::Double => 8,
            FloatKind::LongDouble => 16,
        }
    }

    // The number of significant decimal digits after which GNU switches to
    // scientific notation (the DIG value of the corresponding C type).
    fn scientific_at(self) -> i32 {
        match self {
            FloatKind::Half => 5,
            FloatKind::BFloat16 => 6,
            FloatKind::Single => 6,
            FloatKind::Double => 15,
            FloatKind::LongDouble => 18,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ValueKind {
    Signed,
    Unsigned,
    Octal,
    Hex,
    Float(FloatKind),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ValueType {
    kind: ValueKind,
    size: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DumpStyle {
    Value(ValueType, bool),
    Chars(bool),
}

struct Config {
    files: Vec<OsString>,
    styles: Vec<DumpStyle>,
    radix: AddressRadix,
    limit: Option<u64>,
    skip: u64,
    width: Option<u64>,
    no_squeeze: bool,
}

fn radix_from_str(s: &str) -> Result<AddressRadix, String> {
    match s {
        "n" => Ok(AddressRadix::None),
        "o" => Ok(AddressRadix::Octal),
        "d" => Ok(AddressRadix::Decimal),
        "x" => Ok(AddressRadix::Hex),
        _ => Err(format!("od: invalid address radix '{s}'")),
    }
}

fn invalid_char(s: &str, ch: char) -> String {
    format!("od: invalid character '{ch}' in type string \u{2018}{s}\u{2019}")
}

fn invalid_type_size(s: &str, what: &str) -> String {
    format!("od: invalid type string \u{2018}{s}\u{2019};\nthis system doesn't provide a {what}")
}

// Read the digits following a type letter.  A type string may contain
// several specifications, e.g. "x1fD", so stop at the first non-digit.
fn read_size_digits(chars: &[char], at: &mut usize, s: &str, float: bool) -> Result<Option<String>, String> {
    let start = *at;
    while *at < chars.len() && chars[*at].is_ascii_digit() {
        *at += 1;
    }
    if *at == start {
        return Ok(None);
    }
    let digits: String = chars[start..*at].iter().collect();
    let word = if float { "floating point type" } else { "integral type" };
    match (float, digits.as_str()) {
        (true, "2") | (true, "4") | (true, "8") | (true, "16")
        | (false, "1") | (false, "2") | (false, "4") | (false, "8") => Ok(Some(digits)),
        _ => Err(invalid_type_size(s, &format!("{digits}-byte {word}"))),
    }
}

fn parse_float_size(s: &str, chars: &[char], at: &mut usize) -> Result<FloatKind, String> {
    if let Some(digits) = read_size_digits(chars, at, s, true)? {
        return Ok(match digits.as_str() {
            "2" => FloatKind::Half,
            "4" => FloatKind::Single,
            "8" => FloatKind::Double,
            _ => FloatKind::LongDouble,
        });
    }
    if *at < chars.len() {
        let kind = match chars[*at] {
            'F' => Some(FloatKind::Single),
            'D' => Some(FloatKind::Double),
            'L' => Some(FloatKind::LongDouble),
            'B' => Some(FloatKind::BFloat16),
            'H' => Some(FloatKind::Half),
            _ => None,
        };
        if let Some(kind) = kind {
            *at += 1;
            return Ok(kind);
        }
    }
    // GNU's plain -t f uses the C double type.
    Ok(FloatKind::Double)
}

fn styles_from_str(s: &str) -> Result<Vec<DumpStyle>, String> {
    let mut body = s;
    // A trailing z is a modifier, but a type string consisting only of z is
    // an invalid character rather than an empty type string.
    let trace = if let Some(rest) = body.strip_suffix('z').filter(|rest| !rest.is_empty()) {
        body = rest;
        true
    } else {
        false
    };
    let chars: Vec<char> = body.chars().collect();
    if chars.is_empty() {
        return Err(format!("od: invalid type string '{s}'"));
    }
    let mut styles = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let letter = chars[i];
        i += 1;
        let style = match letter {
            'c' | 'a' => DumpStyle::Chars(false),
            'f' => {
                let kind = parse_float_size(s, &chars, &mut i)?;
                DumpStyle::Value(ValueType { kind: ValueKind::Float(kind), size: kind.size() }, false)
            }
            'd' | 'u' | 'o' | 'x' => {
                let kind = match letter {
                    'd' => ValueKind::Signed,
                    'u' => ValueKind::Unsigned,
                    'o' => ValueKind::Octal,
                    _ => ValueKind::Hex,
                };
                let size = if let Some(digits) = read_size_digits(&chars, &mut i, s, false)? {
                    match digits.as_str() {
                        "1" => 1,
                        "2" => 2,
                        "4" => 4,
                        _ => 8,
                    }
                } else if i < chars.len() && matches!(chars[i], 'C' | 'S' | 'I' | 'L') {
                    let c = chars[i];
                    i += 1;
                    match c {
                        'C' => 1,
                        'S' => 2,
                        'I' => 4,
                        _ => 8,
                    }
                } else {
                    4
                };
                DumpStyle::Value(ValueType { kind, size }, false)
            }
            _ => return Err(invalid_char(s, letter)),
        };
        styles.push(style);
    }
    if trace {
        if let Some(last) = styles.last_mut() {
            match last {
                DumpStyle::Value(_, ref mut t) => *t = true,
                DumpStyle::Chars(ref mut t) => *t = true,
            }
        }
    }
    Ok(styles)
}

fn style_size(style: DumpStyle) -> usize {
    match style {
        DumpStyle::Chars(_) => 1,
        DumpStyle::Value(t, _) => t.size,
    }
}

fn option_value(attached: &str, args: &[OsString], i: &mut usize) -> Result<String, String> {
    if !attached.is_empty() {
        return Ok(attached.to_string());
    }
    if *i < args.len() {
        let value = args[*i].to_string_lossy().into_owned();
        *i += 1;
        Ok(value)
    } else {
        Err("od: option requires an argument".to_string())
    }
}

fn parse_size(s: &str) -> Result<u64, String> {
    let (digits, multiplier) = if let Some(rest) = s.strip_suffix(|c: char| matches!(c, 'b' | 'B')) {
        (rest, 512u64)
    } else if let Some(rest) = s.strip_suffix(|c: char| matches!(c, 'k' | 'K')) {
        (rest, 1024)
    } else if let Some(rest) = s.strip_suffix(|c: char| matches!(c, 'm' | 'M')) {
        (rest, 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix(|c: char| matches!(c, 'g' | 'G')) {
        (rest, 1024 * 1024 * 1024)
    } else {
        (s, 1u64)
    };
    let value = if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16)
            .map_err(|_| format!("od: invalid number of bytes '{s}'"))?
    } else if digits.len() > 1 && digits.starts_with('0') && digits.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        u64::from_str_radix(&digits[1..], 8)
            .map_err(|_| format!("od: invalid number of bytes '{s}'"))?
    } else {
        digits.parse().map_err(|_| format!("od: invalid number of bytes '{s}'"))?
    };
    value.checked_mul(multiplier).ok_or_else(|| format!("od: invalid number of bytes '{s}'"))
}

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        files: Vec::new(),
        styles: Vec::new(),
        radix: AddressRadix::Octal,
        limit: None,
        skip: 0,
        width: None,
        no_squeeze: false,
    };
    let mut only_files = false;
    let mut i = 1;

    while i < args.len() {
        let current = args[i].clone();
        let s = current.to_string_lossy().into_owned();
        i += 1;

        if only_files {
            cfg.files.push(current);
        } else if s == "--" {
            only_files = true;
        } else if let Some(value) = s.strip_prefix("--address-radix=") {
            cfg.radix = radix_from_str(value)?;
        } else if let Some(value) = s.strip_prefix("--read-bytes=") {
            cfg.limit = Some(parse_size(value)?);
        } else if let Some(value) = s.strip_prefix("--skip-bytes=") {
            cfg.skip = parse_size(value)?;
        } else if let Some(value) = s.strip_prefix("--width=") {
            cfg.width = Some(parse_size(value)?);
            if cfg.width == Some(0) {
                return Err("od: invalid -w argument '0'".to_string());
            }
        } else if s == "--width" {
            cfg.width = Some(32);
        } else if let Some(value) = s.strip_prefix("--format=") {
            cfg.styles.extend(styles_from_str(value)?);
        } else if s == "--output-duplicates" || s == "-v" {
            cfg.no_squeeze = true;
        } else if s.starts_with('-') && s.len() > 1 {
            let body = &s[1..];
            match body.as_bytes()[0] {
                b'A' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.radix = radix_from_str(&value)?;
                }
                b'N' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.limit = Some(parse_size(&value)?);
                }
                b'j' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.skip = parse_size(&value)?;
                }
                b't' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.styles.extend(styles_from_str(&value)?);
                }
                b'w' => {
                    // -w takes an optional, attached argument; a bare -w
                    // means 32 bytes per line (as in GNU od).
                    if body.len() == 1 {
                        cfg.width = Some(32);
                    } else {
                        let value = parse_size(&body[1..])?;
                        if value == 0 {
                            return Err("od: invalid -w argument '0'".to_string());
                        }
                        cfg.width = Some(value);
                    }
                }
                b'c' | b'a' => cfg.styles.push(DumpStyle::Chars(false)),
                // Traditional od format flags accumulate and have their own
                // default sizes.
                b'b' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Octal, size: 1 }, false)),
                b'd' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Unsigned, size: 2 }, false)),
                b'f' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Float(FloatKind::Single), size: 4 }, false)),
                b'i' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Signed, size: 4 }, false)),
                b'l' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Signed, size: 8 }, false)),
                b'o' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Octal, size: 2 }, false)),
                b's' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Signed, size: 2 }, false)),
                b'x' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Hex, size: 2 }, false)),
                _ => {
                    return Err(format!(
                        "od: invalid option -- '{}'",
                        body.chars().next().unwrap()
                    ));
                }
            }
        } else {
            cfg.files.push(current);
        }
    }

    if cfg.styles.is_empty() {
        cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Octal, size: 2 }, false));
    }
    Ok(cfg)
}

fn offset_width(radix: AddressRadix) -> usize {
    match radix {
        AddressRadix::Octal | AddressRadix::Decimal => 7,
        AddressRadix::Hex => 6,
        AddressRadix::None => 0,
    }
}

fn format_offset(offset: u64, radix: AddressRadix) -> String {
    match radix {
        AddressRadix::Octal => format!("{offset:07o}"),
        AddressRadix::Decimal => format!("{offset:07}"),
        AddressRadix::Hex => format!("{offset:06x}"),
        AddressRadix::None => String::new(),
    }
}

fn decimal_width(kind: ValueKind, size: usize) -> usize {
    match (kind, size) {
        (ValueKind::Signed, 1) => 4,
        (ValueKind::Signed, 2) => 6,
        (ValueKind::Signed, 4) => 11,
        (ValueKind::Signed, 8) => 20,
        (ValueKind::Unsigned, 1) => 3,
        (ValueKind::Unsigned, 2) => 5,
        (ValueKind::Unsigned, 4) => 10,
        (ValueKind::Unsigned, 8) => 20,
        (ValueKind::Octal, 1) => 3,
        (ValueKind::Octal, 2) => 6,
        (ValueKind::Octal, 4) => 11,
        (ValueKind::Octal, 8) => 22,
        (ValueKind::Hex, _) => size * 2,
        (ValueKind::Float(FloatKind::Half | FloatKind::BFloat16 | FloatKind::Single), _) => 15,
        (ValueKind::Float(FloatKind::Double), _) => 24,
        (ValueKind::Float(FloatKind::LongDouble), _) => 29,
        _ => 24,
    }
}

// A decimal number as a string of significant digits D and exponent E,
// denoting D * 10^E (with the decimal point after the first digit).
struct Dec {
    negative: bool,
    digits: String,
    exp10: i32,
}

fn dec_from_text(text: &str) -> Dec {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (mantissa, exponent) = match unsigned.split_once('e').or_else(|| unsigned.split_once('E')) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap_or(0)),
        None => (unsigned, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, f),
        None => (mantissa, ""),
    };
    let all = format!("{whole}{fraction}");
    let first = all.bytes().position(|b| b != b'0').unwrap_or(all.len());
    if first == all.len() {
        return Dec { negative, digits: "0".to_string(), exp10: 0 };
    }
    let digits = all[first..].trim_end_matches('0').to_string();
    let exp10 = whole.len() as i32 - 1 + exponent - first as i32;
    Dec { negative, digits, exp10 }
}

// GNU renders floats like %g: fixed notation for exponents in [-4, DIG),
// scientific notation otherwise, with a signed two-digit exponent.
fn format_dec(dec: &Dec, scientific_at: i32) -> String {
    // GNU chooses the %g notation using max(the shortest digit count, DIG).
    let switch = scientific_at.max(dec.digits.len() as i32);
    let mut body = if dec.exp10 < -4 || dec.exp10 >= switch {
        let mut s = dec.digits[..1].to_string();
        if dec.digits.len() > 1 {
            s.push('.');
            s.push_str(&dec.digits[1..]);
        }
        s.push('e');
        s.push(if dec.exp10 < 0 { '-' } else { '+' });
        s.push_str(&format!("{:02}", dec.exp10.abs()));
        s
    } else {
        let point = dec.exp10 + 1;
        let mut s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), dec.digits)
        } else if point as usize >= dec.digits.len() {
            format!("{}{}", dec.digits, "0".repeat(point as usize - dec.digits.len()))
        } else {
            format!("{}.{}", &dec.digits[..point as usize], &dec.digits[point as usize..])
        };
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    };
    if dec.negative {
        body.insert(0, '-');
    }
    body
}

fn special_dec(negative: bool, text: &str) -> String {
    format!("{}{text}", if negative { "-" } else { "" })
}

fn half_value(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((bits >> 10) & 0x1f) as i32;
    let mant = (bits & 0x3ff) as u64;
    if exp == 0 {
        sign * mant as f64 * 2f64.powi(-24)
    } else if exp == 0x1f {
        if mant == 0 { sign * f64::INFINITY } else { f64::NAN }
    } else {
        sign * (1024 + mant) as f64 * 2f64.powi(exp - 25)
    }
}

// GNU picks the shortest decimal that parses back to the exact bit pattern.
// Rust's Debug output can break ties differently, so search explicitly using
// round-to-even fixed-precision formatting.
fn shortest_f32_dec(magnitude: f32) -> Dec {
    for p in 1..=9usize {
        let dec = dec_from_text(&format!("{:.*e}", p - 1, magnitude));
        let text = if dec.digits.len() > 1 {
            format!("{}.{}e{}", &dec.digits[..1], &dec.digits[1..], dec.exp10)
        } else {
            format!("{}e{}", dec.digits, dec.exp10)
        };
        let candidate: f32 = text.parse().unwrap_or(f32::NAN);
        if candidate.to_bits() == magnitude.to_bits() {
            return dec;
        }
    }
    dec_from_text(&format!("{magnitude:?}"))
}

fn shortest_f64_dec(magnitude: f64) -> Dec {
    for p in 1..=17usize {
        let dec = dec_from_text(&format!("{:.*e}", p - 1, magnitude));
        let text = if dec.digits.len() > 1 {
            format!("{}.{}e{}", &dec.digits[..1], &dec.digits[1..], dec.exp10)
        } else {
            format!("{}e{}", dec.digits, dec.exp10)
        };
        let candidate: f64 = text.parse().unwrap_or(f64::NAN);
        if candidate.to_bits() == magnitude.to_bits() {
            return dec;
        }
    }
    dec_from_text(&format!("{magnitude:?}"))
}

// Small unsigned big integer, used for exact decimal conversion of the
// 80-bit extended format (whose exponents reach far beyond f64's range).
#[derive(Clone)]
struct BigUint(Vec<u32>);

impl BigUint {
    fn from_u64(v: u64) -> Self {
        let mut limbs = vec![v as u32];
        if v >> 32 != 0 {
            limbs.push((v >> 32) as u32);
        }
        BigUint(limbs)
    }

    fn from_u128(v: u128) -> Self {
        let mut limbs = Vec::new();
        for chunk in v.to_le_bytes().chunks(4) {
            limbs.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        let mut result = BigUint(limbs);
        result.normalize();
        result
    }

    fn normalize(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn shl(&mut self, bits: u32) {
        if self.0.is_empty() || bits == 0 {
            return;
        }
        let whole = (bits / 32) as usize;
        let part = bits % 32;
        if part == 0 {
            self.0.splice(0..0, std::iter::repeat(0).take(whole));
            return;
        }
        let mut carry = 0u64;
        for limb in self.0.iter_mut() {
            let v = (*limb as u64) << part | carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
        self.0.splice(0..0, std::iter::repeat(0).take(whole));
    }

    fn mul_small(&mut self, m: u32) {
        let mut carry = 0u64;
        for limb in self.0.iter_mut() {
            let v = *limb as u64 * m as u64 + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
    }

    fn mul_pow10(&mut self, n: u32) {
        for _ in 0..n {
            self.mul_small(5);
        }
        self.shl(n);
    }

    fn mul_pow5(&mut self, n: u32) {
        for _ in 0..n {
            self.mul_small(5);
        }
    }

    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match self.0.len().cmp(&other.0.len()) {
            std::cmp::Ordering::Equal => {
                for i in (0..self.0.len()).rev() {
                    match self.0[i].cmp(&other.0[i]) {
                        std::cmp::Ordering::Equal => {}
                        order => return order,
                    }
                }
                std::cmp::Ordering::Equal
            }
            order => order,
        }
    }

    fn sub(self, other: &Self) -> Self {
        let mut out = self;
        let mut borrow = 0i64;
        for i in 0..out.0.len() {
            let rhs = other.0.get(i).copied().unwrap_or(0) as i64;
            let mut v = out.0[i] as i64 - rhs - borrow;
            if v < 0 {
                v += 1i64 << 32;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.0[i] = v as u32;
        }
        out.normalize();
        out
    }

    fn to_decimal(&self) -> String {
        if self.0.is_empty() {
            return "0".to_string();
        }
        let mut work = self.clone();
        let mut pieces = Vec::new();
        while !work.0.is_empty() {
            let mut rem = 0u64;
            for i in (0..work.0.len()).rev() {
                let v = (rem << 32) | work.0[i] as u64;
                work.0[i] = (v / 1_000_000_000) as u32;
                rem = v % 1_000_000_000;
            }
            work.normalize();
            pieces.push(format!("{rem:09}"));
        }
        let mut text = pieces.pop().unwrap().trim_start_matches('0').to_string();
        if text.is_empty() {
            text = "0".to_string();
        }
        for piece in pieces.iter().rev() {
            text.push_str(piece);
        }
        text
    }
}

fn round_decimal(full: &str, digits: usize) -> String {
    if full.len() <= digits {
        return full.to_string();
    }
    let bytes = full.as_bytes();
    let mut kept = full[..digits].to_string();
    let next = bytes[digits];
    let round_up = next > b'5'
        || (next == b'5'
            && (bytes[digits + 1..].iter().any(|&b| b != b'0') || bytes[digits - 1] % 2 == 1));
    if round_up {
        let mut b = kept.into_bytes();
        let mut i = b.len();
        loop {
            if i == 0 {
                b.insert(0, b'1');
                break;
            }
            i -= 1;
            if b[i] < b'9' {
                b[i] += 1;
                break;
            }
            b[i] = b'0';
        }
        kept = String::from_utf8(b).unwrap_or_default();
    }
    kept
}

// Does a decimal candidate round back to the original 80-bit value?
// All quantities are scaled by the same integer factor so the comparison
// can be done with integers only.
fn long_double_roundtrips(digits: &str, exp10: i32, mant: u64, exp2: i32) -> bool {
    use std::cmp::Ordering;
    let value: u128 = digits.parse().unwrap_or(0);
    let scale10 = exp10 - digits.len() as i32 + 1;
    let pow10_down = (-scale10).max(0) as u32;
    let pow10_up = scale10.max(0) as u32;
    let pow2_up = (1 - exp2).max(0) as u32;
    let mut candidate = BigUint::from_u128(value);
    candidate.mul_pow10(pow10_up);
    candidate.shl(pow2_up);
    let mut actual = BigUint::from_u64(mant);
    actual.shl(exp2.max(1) as u32);
    actual.mul_pow10(pow10_down);
    let mut half_ulp = BigUint::from_u64(1);
    half_ulp.shl((exp2 - 1).max(0) as u32);
    half_ulp.mul_pow10(pow10_down);
    let difference = if candidate.cmp(&actual) == Ordering::Less {
        actual.sub(&candidate)
    } else {
        candidate.sub(&actual)
    };
    match difference.cmp(&half_ulp) {
        Ordering::Less => true,
        Ordering::Equal => mant % 2 == 0,
        Ordering::Greater => false,
    }
}

fn long_double_dec(mant: u64, exp2: i32, negative: bool, pseudo_denormal: bool) -> Dec {
    let mut integer = BigUint::from_u64(mant);
    let scale = if exp2 >= 0 {
        integer.shl(exp2 as u32);
        0
    } else {
        integer.mul_pow5((-exp2) as u32);
        -exp2
    };
    let exact = integer.to_decimal();
    let full_exp = exact.len() as i32 - 1 - scale;
    // Pseudo-denormals cannot be produced by parsing a decimal string, so
    // GNU falls back to the full long double digit count for them.
    let first = if pseudo_denormal { 21 } else { 1 };
    for p in first..=21usize {
        let mut digits = round_decimal(&exact, p);
        let mut exp10 = full_exp;
        if digits.len() > p {
            digits.pop();
            exp10 += 1;
        }
        let trimmed = digits.trim_end_matches('0').to_string();
        let digits = if trimmed.is_empty() { "0".to_string() } else { trimmed };
        if p == 21 || long_double_roundtrips(&digits, exp10, mant, exp2) {
            return Dec { negative, digits, exp10 };
        }
    }
    Dec { negative, digits: exact.trim_end_matches('0').to_string(), exp10: full_exp }
}

fn format_float(bits: u128, kind: FloatKind) -> String {
    match kind {
        FloatKind::Half => {
            let value = bits as u16;
            let negative = value & 0x8000 != 0;
            let exponent = (value >> 10) & 0x1f;
            let mantissa = value & 0x3ff;
            if exponent == 0x1f {
                return special_dec(negative, if mantissa == 0 { "inf" } else { "nan" });
            }
            if value & 0x7fff == 0 {
                return special_dec(negative, "0");
            }
            let magnitude = half_value(value & 0x7fff) as f32;
            let dec = shortest_f32_dec(magnitude);
            format_dec(&Dec { negative, ..dec }, kind.scientific_at())
        }
        FloatKind::BFloat16 => {
            let value = bits as u16;
            let negative = value & 0x8000 != 0;
            let exponent = (value >> 7) & 0xff;
            let mantissa = value & 0x7f;
            if exponent == 0xff {
                return special_dec(negative, if mantissa == 0 { "inf" } else { "nan" });
            }
            if value & 0x7fff == 0 {
                return special_dec(negative, "0");
            }
            let magnitude = f32::from_bits((value as u32 & 0x7fff) << 16);
            let dec = shortest_f32_dec(magnitude);
            format_dec(&Dec { negative, ..dec }, kind.scientific_at())
        }
        FloatKind::Single => {
            let value = f32::from_bits(bits as u32);
            let negative = bits >> 31 != 0;
            if value.is_nan() {
                special_dec(negative, "nan")
            } else if value.is_infinite() {
                special_dec(negative, "inf")
            } else if value == 0.0 {
                special_dec(negative, "0")
            } else {
                let dec = shortest_f32_dec(value.abs());
                format_dec(&Dec { negative, ..dec }, kind.scientific_at())
            }
        }
        FloatKind::Double => {
            let value = f64::from_bits(bits as u64);
            let negative = bits >> 63 != 0;
            if value.is_nan() {
                special_dec(negative, "nan")
            } else if value.is_infinite() {
                special_dec(negative, "inf")
            } else if value == 0.0 {
                special_dec(negative, "0")
            } else {
                let dec = shortest_f64_dec(value.abs());
                format_dec(&Dec { negative, ..dec }, kind.scientific_at())
            }
        }
        FloatKind::LongDouble => {
            let negative = bits >> 79 & 1 != 0;
            let exponent = ((bits >> 64) & 0x7fff) as u32;
            let raw = bits as u64;
            if exponent == 0x7fff {
                return special_dec(negative, if raw & 0x7fff_ffff_ffff_ffff == 0 { "inf" } else { "nan" });
            }
            // An unnormal (nonzero exponent, clear integer bit) is invalid
            // and reads back as NaN on x87.
            if exponent != 0 && raw >> 63 == 0 {
                return special_dec(negative, "nan");
            }
            // A pseudo-denormal (zero exponent with the explicit integer bit
            // set) is valued without that bit on this host.  The one
            // exception is a bare integer bit, which x87 keeps as 2^-16382.
            let mut pseudo_denormal = exponent == 0 && raw >> 63 != 0;
            let mut mantissa = if pseudo_denormal { raw & 0x7fff_ffff_ffff_ffff } else { raw };
            if pseudo_denormal && mantissa == 0 {
                mantissa = raw;
                pseudo_denormal = false;
            }
            if mantissa == 0 {
                return special_dec(negative, "0");
            }
            let exp2 = if exponent == 0 { -16445 } else { exponent as i32 - 16383 - 63 };
            format_dec(&long_double_dec(mantissa, exp2, negative, pseudo_denormal), kind.scientific_at())
        }
    }
}

fn format_value(bytes: &[u8], ty: ValueType) -> String {
    let mut buf = [0u8; 8];
    let copied = ty.size.min(8).min(bytes.len());
    buf[..copied].copy_from_slice(&bytes[..copied]);
    match ty.kind {
        ValueKind::Signed => {
            let value = match ty.size {
                1 => i8::from_ne_bytes([buf[0]]) as i128,
                2 => i16::from_ne_bytes([buf[0], buf[1]]) as i128,
                4 => i32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as i128,
                _ => i64::from_ne_bytes(buf) as i128,
            };
            value.to_string()
        }
        ValueKind::Unsigned => {
            let value = match ty.size {
                1 => u8::from_ne_bytes([buf[0]]) as u128,
                2 => u16::from_ne_bytes([buf[0], buf[1]]) as u128,
                4 => u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as u128,
                _ => u64::from_ne_bytes(buf) as u128,
            };
            value.to_string()
        }
        ValueKind::Octal => {
            let value = match ty.size {
                1 => buf[0] as u128,
                2 => u16::from_ne_bytes([buf[0], buf[1]]) as u128,
                4 => u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as u128,
                _ => u64::from_ne_bytes(buf) as u128,
            };
            let digits = decimal_width(ValueKind::Octal, ty.size);
            format!("{value:0digits$o}")
        }
        ValueKind::Hex => {
            let value = match ty.size {
                1 => buf[0] as u128,
                2 => u16::from_ne_bytes([buf[0], buf[1]]) as u128,
                4 => u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as u128,
                _ => u64::from_ne_bytes(buf) as u128,
            };
            let digits = ty.size * 2;
            format!("{value:0digits$x}")
        }
        ValueKind::Float(kind) => {
            // x86_64 is little-endian: the first byte is the least
            // significant one, as it is for GNU od on this host.
            let mut bits = 0u128;
            for (i, &b) in bytes.iter().take(ty.size.min(16)).enumerate() {
                bits |= (b as u128) << (8 * i);
            }
            format_float(bits, kind)
        }
    }
}

fn base_field_width(style: DumpStyle) -> usize {
    match style {
        DumpStyle::Chars(_) => 3,
        DumpStyle::Value(ty, _) => decimal_width(ty.kind, ty.size),
    }
}

// GNU divides the output block width over the fields, rounding cumulative
// boundaries upwards; this can make alternating fields one column wider.
fn field_width_at(index: usize, count: usize, block: usize) -> usize {
    if count == 0 {
        return block;
    }
    let end = (block * (index + 1) + count - 1) / count;
    let start = (block * index + count - 1) / count;
    end.saturating_sub(start)
}

fn emit_style<W: Write>(out: &mut W, line: &[u8], style: DumpStyle, field_count: usize, block_width: usize) {
    match style {
        DumpStyle::Value(ty, _) => {
            let mut i = 0;
            let mut index = 0;
            while i < line.len() {
                let end = (i + ty.size).min(line.len());
                let text = format_value(&line[i..end], ty);
                let width = field_width_at(index, field_count, block_width);
                let _ = write!(out, "{text:>width$}");
                i += ty.size;
                index += 1;
            }
        }
        DumpStyle::Chars(_) => {
            for (index, &b) in line.iter().enumerate() {
                // GNU od renders each character in a four-column field by
                // default (wider when another format forces wider fields).
                let text = match b {
                    b'\0' => "\\0".to_string(),
                    b'\x07' => "\\a".to_string(),
                    b'\x08' => "\\b".to_string(),
                    b'\t' => "\\t".to_string(),
                    b'\n' => "\\n".to_string(),
                    b'\x0b' => "\\v".to_string(),
                    b'\x0c' => "\\f".to_string(),
                    b'\r' => "\\r".to_string(),
                    0x20..=0x7e => (b as char).to_string(),
                    _ => format!("{b:03o}"),
                };
                let width = field_width_at(index, field_count, block_width);
                let _ = write!(out, "{text:>width$}");
            }
        }
    }
}

fn emit_trace<W: Write>(out: &mut W, line: &[u8]) {
    let _ = write!(out, ">");
    for &b in line {
        let ch = if (0x20..=0x7e).contains(&b) { b as char } else { '.' };
        let _ = write!(out, "{ch}");
    }
    let _ = write!(out, "<");
}

fn emit_line<W: Write>(
    out: &mut W,
    offset: u64,
    line: &[u8],
    styles: &[DumpStyle],
    radix: AddressRadix,
    width: usize,
) {
    let fields: Vec<usize> = styles.iter().copied().map(|s| (width / style_size(s)).max(1)).collect();
    let mut width_per_block = 0;
    for (style, fields) in styles.iter().copied().zip(fields.iter().copied()) {
        width_per_block = width_per_block.max((base_field_width(style) + 1) * fields);
    }
    for (index, style) in styles.iter().copied().enumerate() {
        if radix != AddressRadix::None {
            if index == 0 {
                let _ = write!(out, "{}", format_offset(offset, radix));
            } else {
                let _ = write!(out, "{:w$}", "", w = offset_width(radix));
            }
        }
        emit_style(out, line, style, fields[index], width_per_block);
        let traced_fields = match style {
            DumpStyle::Value(_, true) if !line.is_empty() => {
                Some(((line.len() + style_size(style) - 1) / style_size(style)).max(1))
            }
            DumpStyle::Chars(true) => Some(line.len()),
            _ => None,
        };
        if let Some(data_fields) = traced_fields {
            let used: usize = (0..data_fields).map(|i| field_width_at(i, fields[index], width_per_block)).sum();
            let spaces = width_per_block.saturating_sub(used) + 2;
            let _ = write!(out, "{:spaces$}", "", spaces = spaces);
            emit_trace(out, line);
        }
        let _ = writeln!(out);
    }
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn lcm(a: usize, b: usize) -> usize {
    a / gcd(a, b) * b
}

fn effective_width(cfg: &Config) -> usize {
    let requested = cfg.width.unwrap_or(16);
    let w = usize::try_from(requested).unwrap_or(usize::MAX).max(1);
    let align = cfg.styles.iter().copied().map(style_size).fold(1, lcm);
    if w % align != 0 {
        eprintln!("od: warning: invalid width {w}; using {align} instead");
        align
    } else {
        w
    }
}

fn main() -> ExitCode {
    // Restore the default SIGPIPE disposition: Rust ignores it, which turns a
    // write into a closed pipe into an EPIPE panic (fatal with panic=abort).
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<OsString> = env::args_os().collect();
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--help")
    {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--version")
    {
        print!("{VERSION}");
        return ExitCode::SUCCESS;
    }

    let cfg = match parse_args(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let width = effective_width(&cfg);

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut pending: Vec<u8> = Vec::with_capacity(width.min(8192).max(16));
    let mut offset: u64 = 0;
    let mut read_total: u64 = 0;
    let mut skipped: u64 = 0;
    let mut last_line: Option<Vec<u8>> = None;
    let mut starred = false;
    let mut failed = false;

    let no_files = cfg.files.is_empty();
    let files: Vec<OsString> = if no_files { vec![OsString::from("-")] } else { cfg.files.clone() };

    for file in &files {
        if let Some(limit) = cfg.limit { if read_total >= limit { break; } }
        let mut reader: Box<dyn Read> = if file.to_string_lossy() == "-" { Box::new(io::stdin()) } else {
            match File::open(Path::new(file)) { Ok(f) => Box::new(f), Err(e) => { eprintln!("od: {}: {e}", Path::new(file).display()); failed = true; continue; } }
        };
        let mut chunk = [0u8; 8192];
        loop {
            let max = match cfg.limit { Some(limit) => (limit - read_total).min(usize::MAX as u64) as usize, None => chunk.len() };
            if max == 0 { break; }
            let want = chunk.len().min(max);
            match reader.read(&mut chunk[..want]) {
                Ok(0) => break,
                Ok(n) => {
                    let mut data = &chunk[..n];
                    if skipped < cfg.skip {
                        let to_skip = ((cfg.skip - skipped) as usize).min(data.len());
                        skipped += to_skip as u64;
                        offset += to_skip as u64;
                        data = &data[to_skip..];
                        if data.is_empty() { continue; }
                    }
                    read_total += data.len() as u64;
                    pending.extend_from_slice(data);
                    while pending.len() >= width {
                        let line: Vec<u8> = pending.drain(..width).collect();
                        let same = !cfg.no_squeeze && last_line.as_deref() == Some(&line[..]);
                        if same {
                            if !starred { let _ = writeln!(out, "*"); starred = true; }
                        } else {
                            emit_line(&mut out, offset, &line, &cfg.styles, cfg.radix, width);
                            last_line = Some(line);
                            starred = false;
                        }
                        offset += width as u64;
                    }
                }
                Err(e) => { eprintln!("od: read error: {e}"); failed = true; break; }
            }
        }
    }

    if !pending.is_empty() {
        emit_line(&mut out, offset, &pending, &cfg.styles, cfg.radix, width);
        offset += pending.len() as u64;
    }

    if cfg.radix != AddressRadix::None {
        let _ = writeln!(out, "{}", format_offset(offset, cfg.radix));
    }
    let _ = out.flush();

    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
