// Self-written cmp: byte-by-byte file comparison compatible with GNU cmp.
use std::env;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::ExitCode;

const VERSION: &str = "cmp (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: cmp [OPTION]... FILE1 [FILE2 [SKIP1 [SKIP2]]]\n\
Compare two files byte by byte.\n\
\n\
The optional SKIP1 and SKIP2 specify the number of bytes to skip\n\
at the beginning of each file (zero by default).\n\
\n\
Mandatory arguments to long options are mandatory for short options too.\n\
  -b, --print-bytes              print differing bytes\n\
  -i, --ignore-initial=SKIP         skip first SKIP bytes of both inputs\n\
  -i, --ignore-initial=SKIP1:SKIP2  skip first SKIP1 bytes of FILE1 and\n\
                                      first SKIP2 bytes of FILE2\n\
  -l, --verbose                  output byte numbers and differing byte values\n\
  -n, --bytes=LIMIT              compare at most LIMIT bytes\n\
  -s, --quiet, --silent          suppress all normal output\n\
      --help                     display this help and exit\n\
  -v, --version                  output version information and exit\n";

struct Options {
    print_bytes: bool,
    verbose: bool,
    quiet: bool,
    skip1: u64,
    skip2: u64,
    limit: Option<u64>,
    files: Vec<String>,
    positional_skips: Vec<String>,
}

fn usage_error(msg: &str) -> ExitCode {
    usage_error_code(msg, 2)
}

fn usage_error_code(msg: &str, code: u8) -> ExitCode {
    if msg.starts_with("cmp:") {
        eprintln!("{}", msg);
    } else {
        eprintln!("cmp: {}", msg);
    }
    eprintln!("cmp: Try 'cmp --help' for more information.");
    ExitCode::from(code)
}

fn parse_size(s: &str) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let (digits, mul) = match s.as_bytes().last() {
        Some(b'k') | Some(b'K') => (&s[..s.len() - 1], 1024u64),
        Some(b'm') | Some(b'M') => (&s[..s.len() - 1], 1024u64 * 1024),
        Some(b'g') | Some(b'G') => (&s[..s.len() - 1], 1024u64 * 1024 * 1024),
        _ => (s, 1),
    };
    let n = if let Some(d) = digits.strip_suffix('B') {
        // kB/MB/GB are decimal multipliers.
        let v: u64 = d.parse().ok()?;
        let m = match s.as_bytes().last() {
            Some(b'k') | Some(b'K') => 1000,
            Some(b'm') | Some(b'M') => 1_000_000,
            Some(b'g') | Some(b'G') => 1_000_000_000,
            _ => 1,
        };
        return v.checked_mul(m);
    } else {
        digits.parse::<u64>().ok()?
    };
    n.checked_mul(mul)
}

fn parse_skip(s: &str) -> Result<(u64, u64), String> {
    if let Some((a, b)) = s.split_once(':') {
        let a = parse_size(a).ok_or_else(|| format!("invalid --ignore-initial value '{}'", s))?;
        let b = parse_size(b).ok_or_else(|| format!("invalid --ignore-initial value '{}'", s))?;
        Ok((a, b))
    } else {
        let a = parse_size(s).ok_or_else(|| format!("invalid --ignore-initial value '{}'", s))?;
        Ok((a, a))
    }
}

fn parse_args() -> Result<Options, (String, i32)> {
    let mut opts = Options {
        print_bytes: false,
        verbose: false,
        quiet: false,
        skip1: 0,
        skip2: 0,
        limit: None,
        files: Vec::new(),
        positional_skips: Vec::new(),
    };
    let mut args = env::args().skip(1);
    let mut end = false;
    while let Some(arg) = args.next() {
        if end {
            opts.files.push(arg);
            continue;
        }
        if arg == "--" {
            end = true;
        } else if arg == "--help" {
            print!("{}", HELP);
            std::process::exit(0);
        } else if arg == "--version" || arg == "-v" {
            println!("{}", VERSION);
            std::process::exit(0);
        } else if arg == "-b" || arg == "--print-bytes" {
            opts.print_bytes = true;
        } else if arg == "-l" || arg == "--verbose" {
            opts.verbose = true;
        } else if arg == "-s" || arg == "--quiet" || arg == "--silent" {
            opts.quiet = true;
        } else if arg == "-i" || arg == "--ignore-initial" {
            let v = args.next().ok_or_else(|| ("option requires an argument -- 'i'".to_string(), 2))?;
            let (a, b) = parse_skip(&v).map_err(|e| (e, 2))?;
            opts.skip1 = a;
            opts.skip2 = b;
        } else if let Some(v) = arg.strip_prefix("--ignore-initial=") {
            let (a, b) = parse_skip(v).map_err(|e| (e, 2))?;
            opts.skip1 = a;
            opts.skip2 = b;
        } else if let Some(v) = arg.strip_prefix("-i") {
            if v.is_empty() {
                let val = args.next().ok_or_else(|| ("option requires an argument -- 'i'".to_string(), 2))?;
                let (a, b) = parse_skip(&val).map_err(|e| (e, 2))?;
                opts.skip1 = a;
                opts.skip2 = b;
            } else {
                let (a, b) = parse_skip(v).map_err(|e| (e, 2))?;
                opts.skip1 = a;
                opts.skip2 = b;
            }
        } else if arg == "-n" || arg == "--bytes" {
            let v = args.next().ok_or_else(|| ("option requires an argument -- 'n'".to_string(), 2))?;
            opts.limit = Some(parse_size(&v).ok_or_else(|| (format!("invalid --bytes value '{}'", v), 2))?);
        } else if let Some(v) = arg.strip_prefix("--bytes=") {
            opts.limit = Some(parse_size(v).ok_or_else(|| (format!("invalid --bytes value '{}'", v), 2))?);
        } else if let Some(v) = arg.strip_prefix("-n") {
            if v.is_empty() {
                let val = args.next().ok_or_else(|| ("option requires an argument -- 'n'".to_string(), 2))?;
                opts.limit = Some(parse_size(&val).ok_or_else(|| (format!("invalid --bytes value '{}'", val), 2))?);
            } else {
                opts.limit = Some(parse_size(v).ok_or_else(|| (format!("invalid --bytes value '{}'", v), 2))?);
            }
        } else if arg.starts_with('-') && arg.len() > 1 {
            // Combined short flags such as -lb, -bl, -sl.
            let mut ok = true;
            for c in arg[1..].chars() {
                match c {
                    'b' => opts.print_bytes = true,
                    'l' => opts.verbose = true,
                    's' => opts.quiet = true,
                    'v' => {
                        println!("{}", VERSION);
                        std::process::exit(0);
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                if arg.starts_with("--") {
                    return Err((format!("unrecognized option '{}'", arg), 2));
                }
                return Err((format!("invalid option -- '{}'", arg.chars().nth(1).unwrap()), 2));
            }
        } else {
            if opts.files.len() >= 2 {
                opts.positional_skips.push(arg);
            } else {
                opts.files.push(arg);
            }
        }
    }
    Ok(opts)
}

fn read_all(name: &str) -> Result<Vec<u8>, (String, ExitCode)> {
    if name == "-" {
        let mut data = Vec::new();
        io::stdin().read_to_end(&mut data).map_err(|e| (format!("cmp: read error: {}", e), ExitCode::from(2)))?;
        return Ok(data);
    }
    let mut f = File::open(name).map_err(|e| {
        let msg = e.to_string();
        let msg = msg.split(" (os error").next().unwrap_or(&msg);
        (format!("cmp: {}: {}", name, msg), ExitCode::from(2))
    })?;
    let mut data = Vec::new();
    f.read_to_end(&mut data).map_err(|e| (format!("cmp: {}: {}", name, e), ExitCode::from(2)))?;
    Ok(data)
}

fn line_at(data: &[u8], start: usize, pos: usize) -> usize {
    // GNU counts lines from the start of the compared region (after skip).
    1 + data[start..pos.min(data.len())].iter().filter(|&&b| b == b'\n').count()
}

fn eof_line(data: &[u8], start: usize, pos: usize) -> usize {
    data[start..pos.min(data.len())].iter().filter(|&&b| b == b'\n').count()
}

fn byte_repr(b: u8) -> String {
    match b {
        32..=126 => (b as char).to_string(),
        0..=31 => format!("^{}", (b + 64) as char),
        127 => "^?".to_string(),
        128..=255 => format!("M-{}", byte_repr(b - 128)),
    }
}

fn main() -> ExitCode {
    let mut opts = match parse_args() {
        Ok(o) => o,
        Err((msg, code)) => return usage_error_code(&msg, code as u8),
    };
    if opts.files.is_empty() {
        return usage_error("missing operand");
    }
    if !opts.positional_skips.is_empty() {
        let s = &opts.positional_skips[0];
        match parse_skip(s) {
            Ok((a, b)) => {
                opts.skip1 = a;
                opts.skip2 = b;
            }
            Err(e) => return usage_error(&e),
        }
    }
    if opts.positional_skips.len() > 1 {
        let s = &opts.positional_skips[1];
        match parse_size(s) {
            Some(v) => opts.skip2 = v,
            None => return usage_error(&format!("invalid --ignore-initial value '{}'", s)),
        }
    }

    let name1 = opts.files[0].clone();
    let name2 = opts.files.get(1).cloned().unwrap_or_else(|| "-".to_string());
    let d1 = match read_all(&name1) {
        Ok(d) => d,
        Err((msg, code)) => {
            eprintln!("{}", msg);
            return code;
        }
    };
    let d2 = match read_all(&name2) {
        Ok(d) => d,
        Err((msg, code)) => {
            eprintln!("{}", msg);
            return code;
        }
    };
    let skip1 = opts.skip1 as usize;
    let skip2 = opts.skip2 as usize;
    let limit = opts.limit.unwrap_or(u64::MAX) as usize;
    let max = limit.min(d1.len().saturating_sub(skip1)).min(d2.len().saturating_sub(skip2));
    let mut diffs = Vec::new();
    let mut i = 0usize;
    while i < max {
        let a = d1[skip1 + i];
        let b = d2[skip2 + i];
        if a != b {
            diffs.push((i, a, b));
            if !opts.verbose {
                break;
            }
        }
        i += 1;
    }
    let rem1 = d1.len().saturating_sub(skip1);
    let rem2 = d2.len().saturating_sub(skip2);
    let eof_short = if opts.limit.map_or(false, |l| l as usize <= rem1.min(rem2)) {
        None
    } else if rem1 < rem2 {
        Some((&name1, rem1, skip1))
    } else if rem2 < rem1 {
        Some((&name2, rem2, skip2))
    } else {
        None
    };

    if diffs.is_empty() && eof_short.is_none() {
        return ExitCode::SUCCESS;
    }
    if opts.quiet {
        return ExitCode::from(1);
    }
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    if opts.verbose {
        for (idx, a, b) in &diffs {
            let pos = idx + 1;
            if opts.print_bytes {
                let _ = writeln!(stdout, "{} {:3o} {:<5}{:3o} {}", pos, a, byte_repr(*a), b, byte_repr(*b));
            } else {
                let _ = writeln!(stdout, "{} {:3o} {:3o}", pos, a, b);
            }
        }
        if diffs.is_empty() {
            if let Some((name, n, start)) = eof_short {
                let data = if name == &name1 { &d1 } else { &d2 };
                if n == 0 {
                    eprintln!("cmp: EOF on '{}' which is empty", name);
                } else {
                    let line = eof_line(data, start, start + n);
                    eprintln!("cmp: EOF on '{}' after byte {}, line {}", name, n, line);
                }
            }
        }
    } else if let Some((idx, a, b)) = diffs.first() {
        let pos = idx + 1;
        let line = line_at(&d1, skip1, skip1 + *idx);
        if opts.print_bytes {
            let _ = writeln!(
                stdout,
                "{} {} differ: byte {}, line {} is {:3o} {} {:3o} {}",
                name1, name2, pos, line, a, byte_repr(*a), b, byte_repr(*b)
            );
        } else {
            let _ = writeln!(stdout, "{} {} differ: char {}, line {}", name1, name2, pos, line);
        }
    } else if let Some((name, n, start)) = eof_short {
        let data = if name == &name1 { &d1 } else { &d2 };
        if n == 0 {
            eprintln!("cmp: EOF on '{}' which is empty", name);
        } else {
            let line = eof_line(data, start, start + n);
            eprintln!("cmp: EOF on '{}' after byte {}, line {}", name, n, line);
        }
    }
    ExitCode::from(1)
}
