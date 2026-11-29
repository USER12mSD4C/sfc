use std::env;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::process::ExitCode;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    None,
    Si,
    Iec,
    IecI,
}

#[derive(Clone, Copy)]
enum Round {
    FromZero,
    Up,
    Down,
    TowardsZero,
    Nearest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Invalid {
    Abort,
    Fail,
    Warn,
    Ignore,
}

struct Config {
    from: Mode,
    to: Mode,
    suffix: String,
    round: Round,
    padding: usize,
    grouping: bool,
    format: Option<String>,
    field: Option<usize>,
    delimiter: Option<String>,
    invalid: Invalid,
    header: usize,
    numbers: Vec<String>,
}

fn argv0() -> String {
    env::args_os()
        .next()
        .unwrap_or_else(|| OsString::from("numfmt"))
        .to_string_lossy()
        .into_owned()
}

// GNU uses ASCII quotes in the C/POSIX locale and typographic ones in
// UTF-8 locales.
fn quote(text: &str) -> String {
    let locale = env::var("LC_ALL")
        .or_else(|_| env::var("LC_MESSAGES"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    if matches!(locale.as_str(), "C" | "POSIX" | "") {
        format!("'{text}'")
    } else {
        format!("‘{text}’")
    }
}

fn usage_error(message: &str) -> ! {
    eprintln!("{}: {}", argv0(), message);
    eprintln!("Try '{} --help' for more information.", argv0());
    std::process::exit(1)
}

fn parse_mode(kind: &str, value: &str) -> Mode {
    match value {
        "none" => Mode::None,
        "si" => Mode::Si,
        "iec" => Mode::Iec,
        "iec-i" => Mode::IecI,
        _ => usage_error(&format!(
            "invalid argument {} for {}",
            quote(value),
            quote(&format!("--{kind}"))
        )),
    }
}

fn parse_round(value: &str) -> Round {
    match value {
        "from-zero" => Round::FromZero,
        "up" => Round::Up,
        "down" => Round::Down,
        "towards-zero" => Round::TowardsZero,
        "nearest" => Round::Nearest,
        _ => usage_error(&format!(
            "invalid argument {} for {}",
            quote(value),
            quote("--round")
        )),
    }
}

fn parse_invalid(value: &str) -> Invalid {
    match value {
        "abort" => Invalid::Abort,
        "fail" => Invalid::Fail,
        "warn" => Invalid::Warn,
        "ignore" => Invalid::Ignore,
        _ => usage_error(&format!(
            "invalid argument {} for {}\nValid arguments are:\n  - {}\n  - {}\n  - {}\n  - {}",
            quote(value),
            quote("--invalid"),
            quote("abort"),
            quote("fail"),
            quote("warn"),
            quote("ignore")
        )),
    }
}

fn parse_args() -> Config {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut cfg = Config {
        from: Mode::None,
        to: Mode::None,
        suffix: String::new(),
        round: Round::FromZero,
        padding: 0,
        grouping: false,
        format: None,
        field: None,
        delimiter: None,
        invalid: Invalid::Abort,
        header: 0,
        numbers: Vec::new(),
    };
    let mut end_options = false;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        if end_options {
            cfg.numbers.push(arg.clone());
        } else if arg == "--" {
            end_options = true;
        } else if let Some(value) = arg.strip_prefix("--from=") {
            cfg.from = parse_mode("from", value);
        } else if let Some(value) = arg.strip_prefix("--to=") {
            cfg.to = parse_mode("to", value);
        } else if let Some(value) = arg.strip_prefix("--suffix=") {
            cfg.suffix = value.to_string();
        } else if let Some(value) = arg.strip_prefix("--round=") {
            cfg.round = parse_round(value);
        } else if let Some(value) = arg.strip_prefix("--invalid=") {
            cfg.invalid = parse_invalid(value);
        } else if arg == "--invalid" {
            let value = args.get(i + 1).cloned().unwrap_or_default();
            if value.is_empty() || value.starts_with('-') {
                usage_error("option '--invalid' requires an argument");
            }
            cfg.invalid = parse_invalid(&value);
            i += 1;
        } else if arg == "--header" {
            cfg.header = 1;
        } else if let Some(value) = arg.strip_prefix("--header=") {
            cfg.header = match value.parse() {
                Ok(n) if n > 0 => n,
                _ => {
                    eprintln!("numfmt: invalid header value {}", quote(value));
                    std::process::exit(1);
                }
            };
        } else if let Some(value) = arg.strip_prefix("--field=") {
            cfg.field = match value.parse() {
                Ok(n) if n > 0 => Some(n),
                _ => usage_error(&format!(
                    "invalid argument {} for {}",
                    quote(value),
                    quote("--field")
                )),
            };
        } else if arg == "--field" {
            let value = args.get(i + 1).cloned().unwrap_or_default();
            cfg.field = match value.parse() {
                Ok(n) if n > 0 => Some(n),
                _ => usage_error("option '--field' requires a positive argument"),
            };
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--delimiter=") {
            cfg.delimiter = Some(value.to_string());
        } else if arg == "--delimiter" || arg == "-d" {
            let value = args.get(i + 1).cloned().unwrap_or_default();
            cfg.delimiter = Some(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("-d") {
            cfg.delimiter = Some(value.to_string());
        } else if let Some(value) = arg.strip_prefix("--format=") {
            cfg.format = Some(value.to_string());
        } else if let Some(value) = arg.strip_prefix("--padding=") {
            cfg.padding = match value.parse() {
                Ok(n) => n,
                Err(_) => usage_error(&format!(
                    "invalid argument {} for {}",
                    quote(value),
                    quote("--padding")
                )),
            };
        } else if arg == "--grouping" || arg == "-g" {
            cfg.grouping = true;
        } else if arg == "--debug" {
            // Accepted for compatibility; output is unchanged.
        } else if arg == "--help" {
            println!("Usage: numfmt [OPTION]... [NUMBER]...");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("numfmt (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with('-') && arg.len() > 1 {
            usage_error(&format!("unrecognized option {}", quote(arg)));
        } else {
            cfg.numbers.push(arg.clone());
        }
        i += 1;
    }

    if cfg.grouping && cfg.to != Mode::None && cfg.to != Mode::Si {
        eprintln!("numfmt: grouping cannot be combined with --to");
        std::process::exit(1);
    }
    let locale = env::var("LC_ALL")
        .or_else(|_| env::var("LC_NUMERIC"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    if matches!(locale.as_str(), "C" | "POSIX" | "") {
        cfg.grouping = false;
    }
    cfg
}

fn split_number(input: &str) -> Option<(&str, &str)> {
    let bytes = input.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    let mut dot = false;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            digits += 1;
            i += 1;
        } else if bytes[i] == b'.' && !dot {
            dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    Some((&input[..i], &input[i..]))
}

fn parse_decimal(s: &str) -> Option<(bool, u128, u128)> {
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if rest.contains('e') || rest.contains('E') {
        let value: f64 = s.parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        let negative = value.is_sign_negative();
        let mut abs = value.abs();
        let mut den = 1u128;
        while abs.fract() != 0.0 && den < 1_000_000_000_000_000_000u128 {
            abs *= 10.0;
            den = den.checked_mul(10)?;
        }
        return Some((negative, abs.round() as u128, den));
    }
    let (whole, frac) = match rest.split_once('.') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return None;
    }
    let mut den = 1u128;
    for _ in 0..frac.len() {
        den = den.checked_mul(10)?;
    }
    let whole_value: u128 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let frac_value: u128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    let num = whole_value.checked_mul(den)?.checked_add(frac_value)?;
    Some((negative && num != 0, num, den))
}

fn power(base: u128, exp: usize) -> u128 {
    base.checked_pow(exp as u32).unwrap_or(u128::MAX)
}

fn unit_power(mode: Mode, unit: &str) -> Option<usize> {
    let upper = unit.to_ascii_uppercase();
    let letters = upper.strip_suffix('I').unwrap_or(&upper);
    let index = match letters {
        "" | "K" => 1,
        "M" => 2,
        "G" => 3,
        "T" => 4,
        "P" => 5,
        "E" => 6,
        "Z" => 7,
        "Y" => 8,
        _ => return None,
    };
    match mode {
        Mode::None => None,
        Mode::Si => Some(index),
        Mode::Iec => Some(index),
        Mode::IecI => {
            if upper.is_empty() {
                Some(0)
            } else if upper.ends_with('I') {
                Some(index)
            } else {
                None
            }
        }
    }
}

fn unit_label(mode: Mode, index: usize) -> &'static str {
    const SI: &[&str] = &["", "k", "M", "G", "T", "P", "E", "Z", "Y"];
    const IEC: &[&str] = &["", "K", "M", "G", "T", "P", "E", "Z", "Y"];
    const IECI: &[&str] = &["", "Ki", "Mi", "Gi", "Ti", "Pi", "Ei", "Zi", "Yi"];
    match mode {
        Mode::None => "",
        Mode::Si => SI.get(index).copied().unwrap_or(""),
        Mode::Iec => IEC.get(index).copied().unwrap_or(""),
        Mode::IecI => IECI.get(index).copied().unwrap_or(""),
    }
}

fn round_value(n: u128, d: u128, mode: Round, negative: bool) -> u128 {
    if d == 0 {
        return 0;
    }
    let q = n / d;
    let r = n % d;
    match mode {
        Round::FromZero => q + u128::from(r != 0),
        Round::Up => {
            if negative {
                q
            } else {
                q + u128::from(r != 0)
            }
        }
        Round::Down => {
            if negative {
                q + u128::from(r != 0)
            } else {
                q
            }
        }
        Round::TowardsZero => q,
        Round::Nearest => q + u128::from(r.saturating_mul(2) >= d),
    }
}

fn group_digits(s: &str) -> String {
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        ("-", r)
    } else if let Some(r) = s.strip_prefix('+') {
        ("", r)
    } else {
        ("", s)
    };
    let (whole, frac) = match rest.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if let Some(frac) = frac {
        grouped.push('.');
        grouped.push_str(frac);
    }
    format!("{sign}{grouped}")
}

// The precision used by the first directive in a printf-style format.  GNU
// rounds the value again at this precision after choosing the final unit.
fn format_precision(fmt: &str) -> usize {
    let bytes = fmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'%' {
            i += 1;
            continue;
        }
        while i < bytes.len() && matches!(bytes[i], b'-' | b'0' | b'+' | b' ' | b'#' | b'\'') {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            return std::str::from_utf8(&bytes[start..i])
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(6);
        }
        return 6;
    }
    6
}

// Render an already-rounded value (scaled by 10^precision) as a fixed-point
// decimal string with exactly `precision` fractional digits.
fn decimal_string(scaled: u128, precision: usize) -> String {
    if precision == 0 {
        return scaled.to_string();
    }
    let mut digits = scaled.to_string();
    if digits.len() <= precision {
        digits = format!("{}{}", "0".repeat(precision + 1 - digits.len()), digits);
    }
    let split = digits.len() - precision;
    format!("{}.{}", &digits[..split], &digits[split..])
}

fn apply_format(fmt: &str, scaled: u128, negative: bool, suffix: &str) -> String {
    let bytes = fmt.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    let mut suffix_added = false;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        let mut plus = false;
        while i < bytes.len() && matches!(bytes[i], b'-' | b'0' | b'+' | b' ' | b'#') {
            match bytes[i] {
                b'-' => left = true,
                b'0' => zero = true,
                b'+' => plus = true,
                _ => {}
            }
            i += 1;
        }
        let width_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let width: usize = std::str::from_utf8(&bytes[width_start..i])
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0usize);
        let mut precision = 6;
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            precision = std::str::from_utf8(&bytes[start..i])
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(6);
        }
        if i < bytes.len() && bytes[i] == b'f' {
            i += 1;
        }
        let mut number = decimal_string(scaled, precision);
        if plus && !negative {
            number.insert(0, '+');
        } else if negative {
            number.insert(0, '-');
        }
        let this_suffix = if suffix_added { "" } else { suffix };
        suffix_added = true;
        if left {
            number.push_str(this_suffix);
            if width > number.len() {
                number.push_str(&" ".repeat(width - number.len()));
            }
        } else if zero {
            if width > number.len() {
                let sign_len = usize::from(number.starts_with('-') || number.starts_with('+'));
                number.insert_str(sign_len, &"0".repeat(width - number.len()));
            }
            number.push_str(this_suffix);
        } else {
            if width > number.len() + this_suffix.len() {
                let padding = width - number.len() - this_suffix.len();
                number.insert_str(0, &" ".repeat(padding));
            }
            number.push_str(this_suffix);
        }
        out.push_str(&number);
    }
    if !suffix_added {
        out.push_str(suffix);
    }
    out
}

fn format_number(input: &str, cfg: &Config) -> Result<String, String> {
    let input = if cfg.suffix.is_empty() {
        input
    } else if let Some(stripped) = input.strip_suffix(&cfg.suffix) {
        stripped
    } else {
        input
    };
    let (numeric, unit) = split_number(input).ok_or_else(|| format!("invalid number: {}", quote(input)))?;
    let (negative, num, den) =
        parse_decimal(numeric).ok_or_else(|| format!("invalid number: {}", quote(input)))?;

    if cfg.from != Mode::None {
        let index = if unit.is_empty() {
            0
        } else {
            unit_power(cfg.from, unit).ok_or_else(|| {
                if cfg.from == Mode::IecI && unit_power(Mode::Iec, unit).is_some() {
                    format!("missing 'i' suffix in input: {} (e.g Ki/Mi/Gi)", quote(input))
                } else {
                    format!("invalid suffix in input: {}", quote(input))
                }
            })?
        };
        let base = match cfg.from {
            Mode::Si => 1000u128,
            Mode::Iec | Mode::IecI => 1024u128,
            Mode::None => 1u128,
        };
        let factor = power(base, index);
        let num = num
            .checked_mul(factor)
            .ok_or_else(|| format!("invalid number: {}", quote(input)))?;
        let result = round_value(num, den, cfg.round, negative);
        let mut out = if negative && result != 0 {
            format!("-{result}")
        } else {
            result.to_string()
        };
        if cfg.grouping {
            out = group_digits(&out);
        }
        out.push_str(&cfg.suffix);
        return Ok(out);
    }

    if !unit.is_empty() {
        return Err(format!(
            "rejecting suffix in input: {} (consider using --from)",
            quote(input)
        ));
    }

    let base = match cfg.to {
        Mode::Si => 1000u128,
        Mode::Iec | Mode::IecI => 1024u128,
        Mode::None => 1u128,
    };
    let max_index = 8usize;
    let mut index = 0usize;
    if cfg.to != Mode::None {
        while index < max_index {
            let divisor = den.checked_mul(power(base, index + 1)).unwrap_or(u128::MAX);
            if num < divisor {
                break;
            }
            index += 1;
        }
    }

    let (value_string, label) = if let Some(fmt) = &cfg.format {
        let precision = format_precision(fmt);
        let factor = power(10, precision);
        if cfg.to == Mode::None {
            let numerator = num.checked_mul(factor).unwrap_or(u128::MAX);
            let scaled = round_value(numerator, den, cfg.round, negative);
            let text = apply_format(fmt, scaled, negative && num != 0, &cfg.suffix);
            (text, String::new())
        } else {
            // GNU rounds the input to an integer first (using --round), then
            // picks the unit from that integer and rounds again at the
            // precision requested by the format.  Its internal scale is at
            // most 10^3, so higher precisions are padded with zeros.
            let rounded = round_value(num, den, cfg.round, negative);
            let mut idx = 0usize;
            while idx < max_index && rounded >= power(base, idx + 1) {
                idx += 1;
            }
            let round_precision = precision.min(3);
            let factor = power(10, round_precision);
            let limit = base.checked_mul(factor).unwrap_or(u128::MAX);
            let (scaled, label) = loop {
                let divisor = power(base, idx);
                let numerator = rounded.checked_mul(factor).unwrap_or(u128::MAX);
                let scaled = round_value(numerator, divisor, cfg.round, negative);
                let label = unit_label(cfg.to, idx);
                if idx < max_index && scaled >= limit {
                    idx += 1;
                    continue;
                }
                break (scaled, label.to_string());
            };
            let padded = scaled
                .checked_mul(power(10, precision - round_precision))
                .unwrap_or(u128::MAX);
            let suffix = format!("{label}{}", cfg.suffix);
            let text = apply_format(fmt, padded, negative && rounded != 0, &suffix);
            (text, label)
        }
    } else if cfg.to == Mode::None {
        let result = round_value(num, den, cfg.round, negative);
        let mut text = if negative && result != 0 {
            format!("-{result}")
        } else {
            result.to_string()
        };
        if cfg.grouping {
            text = group_digits(&text);
        }
        (text, String::new())
    } else {
        loop {
            let divisor = den.checked_mul(power(base, index)).unwrap_or(u128::MAX);
            let q = num / divisor;
            let label = unit_label(cfg.to, index);
            if q < 10 {
                if label.is_empty() {
                    let rounded = round_value(num, divisor, cfg.round, negative);
                    let mut text = rounded.to_string();
                    if negative && num != 0 {
                        text.insert(0, '-');
                    }
                    break (text, String::new());
                }
                let tenths = round_value(
                    num.checked_mul(10).unwrap_or(u128::MAX),
                    divisor,
                    cfg.round,
                    negative,
                );
                let text = if tenths >= 100 {
                    format!("{}{}", tenths / 10, label)
                } else {
                    format!("{}.{}{}", tenths / 10, tenths % 10, label)
                };
                let text = if negative && num != 0 {
                    format!("-{text}")
                } else {
                    text
                };
                break (text, String::new());
            }
            let rounded = round_value(num, divisor, cfg.round, negative);
            if rounded >= base && index < max_index {
                index += 1;
                continue;
            }
            let mut text = rounded.to_string();
            text.push_str(label);
            if negative && num != 0 {
                text.insert(0, '-');
            }
            break (text, String::new());
        }
    };

    let mut out = if cfg.format.is_some() {
        value_string
    } else {
        format!("{value_string}{label}{}", cfg.suffix)
    };
    if cfg.padding > out.len() {
        let spaces = cfg.padding - out.len();
        out.insert_str(0, &" ".repeat(spaces));
    }
    Ok(out)
}

fn format_line(line: &str, cfg: &Config) -> Result<String, String> {
    let Some(field) = cfg.field else {
        return format_number(line, cfg);
    };
    let delim = cfg.delimiter.as_deref().unwrap_or(" ");
    let mut parts: Vec<String> = if delim.chars().all(char::is_whitespace) {
        line.split_whitespace().map(str::to_string).collect()
    } else {
        line.split(delim).map(str::to_string).collect()
    };
    if field == 0 || field > parts.len() {
        return Ok(line.to_string());
    }
    parts[field - 1] = format_number(&parts[field - 1], cfg)?;
    Ok(parts.join(delim))
}

fn main() -> ExitCode {
    let cfg = parse_args();
    let mut numbers = cfg.numbers.clone();
    let from_stdin = numbers.is_empty();
    if from_stdin {
        let mut input = String::new();
        if io::stdin().read_to_string(&mut input).is_err() {
            return ExitCode::FAILURE;
        }
        numbers = input.lines().map(str::to_string).collect();
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut failed = false;
    for (index, number) in numbers.iter().enumerate() {
        // GNU applies --header only to lines read from standard input;
        // command-line operands are always converted.
        if from_stdin && index < cfg.header {
            if writeln!(out, "{number}").is_err() {
                return ExitCode::FAILURE;
            }
            continue;
        }
        match format_line(number, &cfg) {
            Ok(text) => {
                if writeln!(out, "{text}").is_err() {
                    return ExitCode::FAILURE;
                }
            }
            Err(message) => match cfg.invalid {
                Invalid::Abort => {
                    eprintln!("numfmt: {message}");
                    return ExitCode::from(2);
                }
                Invalid::Fail => {
                    eprintln!("numfmt: {message}");
                    if writeln!(out, "{number}").is_err() {
                        return ExitCode::FAILURE;
                    }
                    failed = true;
                }
                Invalid::Warn => {
                    eprintln!("numfmt: {message}");
                    if writeln!(out, "{number}").is_err() {
                        return ExitCode::FAILURE;
                    }
                }
                Invalid::Ignore => {
                    if writeln!(out, "{number}").is_err() {
                        return ExitCode::FAILURE;
                    }
                }
            },
        }
    }
    if failed {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}
