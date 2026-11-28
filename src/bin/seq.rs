use std::env;
use std::io::{self, Write};

const VERSION: &str = "seq (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: seq [OPTION]... LAST\n  or:  seq [OPTION]... FIRST LAST\n  or:  seq [OPTION]... FIRST INCREMENT LAST\nPrint numbers from FIRST to LAST, in steps of INCREMENT.\n\n  -f, --format=FORMAT      use printf style floating-point FORMAT\n  -s, --separator=STRING   use STRING to separate numbers (default: \\n)\n  -w, --equal-width        equalize width by padding with leading zeroes\n      --help     display this help and exit\n      --version  output version information and exit";

fn parse_num(s: &str) -> Result<f64, ()> {
    // Accept decimal, allow leading +/-, reject hex/inf/nan forms GNU rejects
    let t = s.trim();
    if t.is_empty() { return Err(()); }
    let lower = t.to_ascii_lowercase();
    if lower == "nan" || lower == "inf" || lower == "-inf" || lower == "+inf" || lower == "infinity" || lower == "-infinity" || lower == "+infinity" {
        return Err(());
    }
    // GNU seq allows decimal float
    t.parse::<f64>().map_err(|_| ()).and_then(|v| if v.is_finite() { Ok(v) } else { Err(()) })
}

fn decimal_places(s: &str) -> usize {
    let t = s.trim().trim_start_matches(|c| c == '+' || c == '-');
    let t = if let Some(e) = t.find(|c| c == 'e' || c == 'E') { &t[..e] } else { t };
    if let Some(dot) = t.find('.') { t.len() - dot - 1 } else { 0 }
}

fn format_default(val: f64, precision: usize) -> String {
    // GNU seq default: print with enough precision, no scientific notation in normal cases.
    if precision == 0 {
        // print as integer-like if it is
        if val.fract() == 0.0 && val.abs() < 1e15 {
            return format!("{:.0}", val);
        }
    }
    format!("{:.prec$}", val, prec = precision)
}

fn format_with_printf(fmt: &str, val: f64) -> Result<String, String> {
    // Minimal printf %f/%g/%e support for seq -f
    // Find the conversion spec
    let bytes = fmt.as_bytes();
    let mut i = 0;
    let mut result = String::new();
    let mut found = false;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
                result.push('%'); i += 2; continue;
            }
            let start = i;
            i += 1;
            // flags
            while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0' | b'\'') { i += 1; }
            // width
            while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
            // precision
            let mut prec: Option<usize> = None;
            if i < bytes.len() && bytes[i] == b'.' {
                i += 1;
                let mut p = String::new();
                while i < bytes.len() && bytes[i].is_ascii_digit() { p.push(bytes[i] as char); i += 1; }
                prec = Some(p.parse().unwrap_or(0));
            }
            if i >= bytes.len() { return Err("format ends prematurely".to_string()); }
            let conv = bytes[i] as char;
            i += 1;
            let spec = &fmt[start..i];
            if !matches!(conv, 'f'|'F'|'g'|'G'|'e'|'E'|'a'|'A') {
                return Err(format!("invalid format '{}'", fmt));
            }
            found = true;
            // Use Rust formatting as approximation; handle width/zero/precision flags we parsed
            let s = format_float_conv(conv, val, spec, prec);
            result.push_str(&s);
        } else {
            result.push(bytes[i] as char);
            i += 1;
        }
    }
    if !found { return Err(format!("format '{}' has no % directive", fmt)); }
    Ok(result)
}

fn normalize_exponent(s: &str, upper: bool) -> String {
    // Rust prints exponents as `e0`/`e-3`, while GNU printf uses `e+00`/`e-03`.
    let marker = if upper { 'E' } else { 'e' };
    if let Some(pos) = s.find(['e', 'E']) {
        let exp: i32 = s[pos + 1..].parse().unwrap_or(0);
        format!(
            "{}{}{}{:02}",
            &s[..pos],
            marker,
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    } else {
        s.to_string()
    }
}

fn format_float_conv(conv: char, val: f64, spec: &str, prec: Option<usize>) -> String {
    // Parse flags/width from spec (between % and conv)
    let inner = &spec[1..spec.len()-1];
    let mut flags = String::new();
    let mut width: usize = 0;
    let mut j = 0;
    let ib = inner.as_bytes();
    while j < ib.len() && matches!(ib[j], b'-'|b'+'|b' '|b'#'|b'0'|b'\'') { flags.push(ib[j] as char); j += 1; }
    while j < ib.len() && ib[j].is_ascii_digit() { width = width * 10 + (ib[j]-b'0') as usize; j += 1; }
    // skip precision in inner
    let p = prec.unwrap_or(6);
    let mut body = match conv {
        'f'|'F' => format!("{:.p$}", val, p=p),
        'e'|'E' => {
            let s = format!("{:.p$e}", val, p=p);
            normalize_exponent(&s, conv == 'E')
        }
        'g'|'G' => {
            // simplified %g
            let abs = val.abs();
            let use_e = if abs == 0.0 { false } else { let exp = abs.log10().floor() as i32; exp < -4 || exp >= p as i32 };
            let mut s = if use_e {
                let ep = if p == 0 { 0 } else { p - 1 };
                normalize_exponent(&format!("{:.ep$e}", val, ep=ep), conv == 'G')
            } else {
                let exp = if abs == 0.0 { 0 } else { abs.log10().floor() as i32 };
                let dp = if p as i32 > exp + 1 { (p as i32 - (exp + 1)) as usize } else { 0 };
                format!("{:.dp$}", val, dp=dp)
            };
            if !flags.contains('#') {
                if s.contains('.') {
                    // trim trailing zeros
                    if let Some(e_pos) = s.find(|c| c=='e' || c=='E') {
                        let (mant, exp) = s.split_at(e_pos);
                        let mut m = mant.to_string();
                        while m.ends_with('0') { m.pop(); }
                        if m.ends_with('.') { m.pop(); }
                        s = format!("{}{}", m, exp);
                    } else {
                        while s.ends_with('0') { s.pop(); }
                        if s.ends_with('.') { s.pop(); }
                    }
                }
            }
            if conv == 'G' { s = s.replace('e', "E"); }
            s
        }
        'a'|'A' => format!("{:x}", val.to_bits()), // fallback, rare
        _ => format!("{}", val),
    };
    // sign/space
    if !body.starts_with('-') {
        if flags.contains('+') { body = format!("+{}", body); }
        else if flags.contains(' ') { body = format!(" {}", body); }
    }
    // width padding
    if body.len() < width {
        let pad = width - body.len();
        if flags.contains('-') {
            body.push_str(&" ".repeat(pad));
        } else if flags.contains('0') {
            let (sign, rest) = if body.starts_with('-') || body.starts_with('+') || body.starts_with(' ') {
                (&body[..1], &body[1..])
            } else { ("", body.as_str()) };
            body = format!("{}{}{}", sign, "0".repeat(pad), rest);
        } else {
            body = format!("{}{}", " ".repeat(pad), body);
        }
    }
    body
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut format: Option<String> = None;
    let mut separator = "\n".to_string();
    let mut equal_width = false;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            positional.extend(args[i+1..].iter().cloned()); break;
        } else if arg == "--help" {
            println!("{}", HELP); return;
        } else if arg == "--version" {
            println!("{}", VERSION); return;
        } else if arg == "-w" || arg == "--equal-width" {
            equal_width = true;
        } else if arg == "-s" {
            i += 1;
            if i >= args.len() { eprintln!("seq: option requires an argument -- 's'"); std::process::exit(1); }
            separator = args[i].clone();
        } else if let Some(v) = arg.strip_prefix("--separator=") {
            separator = v.to_string();
        } else if arg.starts_with("-s") && arg.len() > 2 {
            separator = arg[2..].to_string();
        } else if arg == "-f" {
            i += 1;
            if i >= args.len() { eprintln!("seq: option requires an argument -- 'f'"); std::process::exit(1); }
            format = Some(args[i].clone());
        } else if let Some(v) = arg.strip_prefix("--format=") {
            format = Some(v.to_string());
        } else if arg.starts_with("-f") && arg.len() > 2 {
            format = Some(arg[2..].to_string());
        } else if arg.starts_with('-') && arg.len() > 1 {
            // Could be negative number as positional? GNU seq treats -1 as number if it could be
            if parse_num(arg).is_ok() {
                positional.push(arg.clone());
            } else {
                eprintln!("seq: invalid option -- '{}'", arg.trim_start_matches('-'));
                std::process::exit(1);
            }
        } else {
            positional.push(arg.clone());
        }
        i += 1;
    }

    if positional.is_empty() || positional.len() > 3 {
        eprintln!("seq: missing operand");
        eprintln!("Try 'seq --help' for more information.");
        std::process::exit(1);
    }

    let (first_s, incr_s, last_s) = match positional.len() {
        1 => ("1".to_string(), "1".to_string(), positional[0].clone()),
        2 => (positional[0].clone(), "1".to_string(), positional[1].clone()),
        3 => (positional[0].clone(), positional[1].clone(), positional[2].clone()),
        _ => unreachable!(),
    };

    let first = match parse_num(&first_s) { Ok(v) => v, Err(_) => { eprintln!("seq: invalid floating point argument: '{}'", first_s); std::process::exit(1); } };
    let incr = match parse_num(&incr_s) { Ok(v) => v, Err(_) => { eprintln!("seq: invalid floating point argument: '{}'", incr_s); std::process::exit(1); } };
    let last = match parse_num(&last_s) { Ok(v) => v, Err(_) => { eprintln!("seq: invalid floating point argument: '{}'", last_s); std::process::exit(1); } };

    if incr == 0.0 {
        if first != last {
            eprintln!("seq: invalid Zero increment value: '{}'", incr_s);
            std::process::exit(1);
        }
        // first == last, increment 0: GNU prints nothing? Let's check behavior: seq 1 0 1 -> prints 1?
        // Actually GNU: seq 1 0 1 prints "1" once? Let's be safe: print first if equal.
        // But better to match GNU: seq 1 0 1 => 1; seq 1 0 2 => error. I handled != case.
        // for == case, print one value.
    }

    // Determine precision for default formatting
    let prec = decimal_places(&first_s).max(decimal_places(&incr_s)).max(decimal_places(&last_s));

    // Compute number of values to avoid float accumulation drift
    let mut values: Vec<f64> = Vec::new();
    if incr == 0.0 {
        if first == last { values.push(first); }
    } else if incr > 0.0 {
        if first <= last {
            // n = floor((last-first)/incr)
            let n = ((last - first) / incr).floor();
            if n.is_finite() && n >= 0.0 && n < 1e12 {
                let ni = n as u64;
                for k in 0..=ni {
                    // Keep the sign of a negative-zero first operand: adding 0.0
                    // to -0.0 would otherwise produce positive zero.
                    let v = if k == 0 { first } else { first + (k as f64) * incr };
                    if v > last + incr.abs() * 1e-12 { break; }
                    if v > last && (v - last).abs() > incr.abs() * 1e-12 { break; }
                    // be careful with float compare
                    if k == ni { 
                        if v <= last + f64::EPSILON * last.abs().max(1.0) * 4.0 { values.push(v); }
                    } else { values.push(v); }
                }
                // trim any overshoot due to float
                while values.last().map_or(false, |v| *v > last + 1e-12 * last.abs().max(1.0)) { values.pop(); }
            } else {
                let mut v = first; let mut guard = 0u64;
                while v <= last + 1e-12 * last.abs().max(1.0) && guard < 10_000_000 { values.push(v); v = first + ((guard+1) as f64)*incr; guard+=1; }
            }
        }
    } else {
        if first >= last {
            let n = ((first - last) / (-incr)).floor();
            if n.is_finite() && n >= 0.0 && n < 1e12 {
                let ni = n as u64;
                for k in 0..=ni {
                    let v = if k == 0 { first } else { first + (k as f64) * incr };
                    if k == ni {
                        if v >= last - f64::EPSILON * last.abs().max(1.0) * 4.0 { values.push(v); }
                    } else { values.push(v); }
                }
                while values.last().map_or(false, |v| *v < last - 1e-12 * last.abs().max(1.0)) { values.pop(); }
            } else {
                let mut v = first; let mut guard = 0u64;
                while v >= last - 1e-12 * last.abs().max(1.0) && guard < 10_000_000 { values.push(v); v = first + ((guard+1) as f64)*incr; guard+=1; }
            }
        }
    }

    // Format values
    let mut strings: Vec<String> = Vec::with_capacity(values.len());
    for &v in &values {
        if let Some(ref fmt) = format {
            match format_with_printf(fmt, v) {
                Ok(s) => strings.push(s),
                Err(e) => { eprintln!("seq: {}", e); std::process::exit(1); }
            }
        } else {
            strings.push(format_default(v, prec));
        }
    }

    if equal_width && format.is_none() {
        let maxw = strings.iter().map(|s| s.len()).max().unwrap_or(0);
        for s in &mut strings {
            if s.len() < maxw {
                let (sign, rest) = if s.starts_with('-') || s.starts_with('+') { (&s[..1], &s[1..]) } else { ("", s.as_str()) };
                *s = format!("{}{}{}", sign, "0".repeat(maxw - s.len()), rest);
            }
        }
    }

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for (idx, s) in strings.iter().enumerate() {
        if idx > 0 { let _ = out.write_all(separator.as_bytes()); }
        let _ = out.write_all(s.as_bytes());
    }
    if !strings.is_empty() { let _ = out.write_all(b"\n"); }
}
