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
enum ValueKind {
    Signed,
    Unsigned,
    Octal,
    Hex,
    Float,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ValueType {
    kind: ValueKind,
    size: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DumpStyle {
    Value(ValueType, bool),
    Chars,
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

fn style_from_str(s: &str) -> Result<DumpStyle, String> {
    if s == "c" {
        return Ok(DumpStyle::Chars);
    }
    let mut body = s;
    let trace = if body.ends_with('z') {
        body = &body[..body.len() - 1];
        true
    } else {
        false
    };
    if body.is_empty() {
        return Err(format!("od: invalid type string '{s}'"));
    }
    let mut chars = body.chars();
    let kind = match chars.next() {
        Some('d') => ValueKind::Signed,
        Some('u') => ValueKind::Unsigned,
        Some('o') => ValueKind::Octal,
        Some('x') => ValueKind::Hex,
        Some('f') => ValueKind::Float,
        _ => return Err(format!("od: invalid type string '{s}'")),
    };
    let rest: String = chars.collect();
    let size: usize = if rest.is_empty() {
        match kind {
            ValueKind::Float => 8,
            _ => 4,
        }
    } else {
        match rest.as_str() {
            "1" => 1,
            "2" => 2,
            "4" => 4,
            "8" => 8,
            _ => return Err(format!("od: invalid type string '{s}'")),
        }
    };
    Ok(DumpStyle::Value(ValueType { kind, size }, trace))
}

fn style_size(style: DumpStyle) -> usize {
    match style {
        DumpStyle::Chars => 1,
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
            cfg.styles.push(style_from_str(value)?);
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
                    cfg.styles.push(style_from_str(&value)?);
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
                b'c' | b'a' => cfg.styles.push(DumpStyle::Chars),
                // Traditional od format flags accumulate and have their own
                // default sizes.
                b'b' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Octal, size: 1 }, false)),
                b'd' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Unsigned, size: 2 }, false)),
                b'f' => cfg.styles.push(DumpStyle::Value(ValueType { kind: ValueKind::Float, size: 4 }, false)),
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
        (ValueKind::Float, 4) => 15,
        _ => 24,
    }
}

fn format_float_text<T: std::fmt::Debug>(value: T, negative: bool, digits_digit: usize) -> String {
    let text = format!("{value:?}");
    let text = text.strip_prefix('-').unwrap_or(&text);
    let (mantissa, exponent) = match text.split_once('e') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap_or(0)),
        None => (text, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, f),
        None => (mantissa, ""),
    };
    let digits: String = format!("{whole}{fraction}");
    let exp = if exponent != 0 {
        exponent
    } else if whole == "0" || whole.is_empty() {
        match fraction.bytes().position(|b| b != b'0') {
            Some(at) => -(at as i32) - 1,
            None => 0,
        }
    } else {
        whole.len() as i32 - 1
    };
    let digits = if whole == "0" || whole.is_empty() {
        let at = fraction.bytes().position(|b| b != b'0').unwrap_or(fraction.len());
        fraction[at..].to_string()
    } else {
        digits
    };
    let significant = digits.trim_end_matches('0');
    let significant = if significant.is_empty() { "0" } else { significant };
    let precision = significant.len().max(digits_digit);
    let mut body = if exp < -4 || exp as usize >= precision {
        let mut s = String::from(&significant[..1]);
        if significant.len() > 1 {
            s.push('.');
            s.push_str(&significant[1..]);
        }
        s.push('e');
        s.push(if exp < 0 { '-' } else { '+' });
        s.push_str(&format!("{:02}", exp.abs()));
        s
    } else {
        let point = exp + 1;
        let mut s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), significant)
        } else if point as usize >= significant.len() {
            format!("{}{}", significant, "0".repeat(point as usize - significant.len()))
        } else {
            format!("{}.{}", &significant[..point as usize], &significant[point as usize..])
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
    if negative {
        body.insert(0, '-');
    }
    body
}

fn special_float(value: f64, negative: bool) -> Option<String> {
    if value.is_nan() {
        Some(if negative { "-nan" } else { "nan" }.to_string())
    } else if value.is_infinite() {
        Some(if negative { "-inf" } else { "inf" }.to_string())
    } else if value == 0.0 {
        Some(if negative { "-0" } else { "0" }.to_string())
    } else {
        None
    }
}

fn format_float(value_bits: u64, size: usize) -> String {
    let negative = (value_bits >> (size * 8 - 1)) & 1 != 0;
    let bits = value_bits & ((1u128 << (size * 8)) - 1) as u64;
    if size == 4 {
        let value = f32::from_bits(bits as u32);
        special_float(value as f64, negative).unwrap_or_else(|| format_float_text(value, negative, 6))
    } else {
        let value = f64::from_bits(bits);
        special_float(value, negative).unwrap_or_else(|| format_float_text(value, negative, 15))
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
        ValueKind::Float => {
            let bits = if ty.size == 4 {
                u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as u64
            } else {
                u64::from_ne_bytes(buf)
            };
            format_float(bits, ty.size)
        }
    }
}

fn base_field_width(style: DumpStyle) -> usize {
    match style {
        DumpStyle::Chars => 3,
        DumpStyle::Value(ty, _) => decimal_width(ty.kind, ty.size),
    }
}

fn emit_style<W: Write>(out: &mut W, line: &[u8], style: DumpStyle, field_width: usize) {
    match style {
        DumpStyle::Value(ty, _) => {
            let mut i = 0;
            while i < line.len() {
                let end = (i + ty.size).min(line.len());
                let text = format_value(&line[i..end], ty);
                let _ = write!(out, "{text:>field_width$}");
                i += ty.size;
            }
        }
        DumpStyle::Chars => {
            for &b in line {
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
                let _ = write!(out, "{text:>field_width$}");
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
        let field_width = width_per_block / fields[index];
        emit_style(out, line, style, field_width);
        if let DumpStyle::Value(_, true) = style {
            let data_fields = if line.is_empty() { 0 } else { ((line.len() + style_size(style) - 1) / style_size(style)).max(1) };
            let used = field_width * data_fields;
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
