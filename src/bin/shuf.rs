use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    head_count: Option<usize>,
    repeat: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut head_count: Option<usize> = None;
    let mut repeat = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-n" || arg == "--head-count" {
            let val = args.next().ok_or("option requires an argument -- 'n'")?;
            let s = val.to_string_lossy();
            head_count = Some(s.parse().map_err(|_| format!("invalid line count: '{}'", s))?);
        } else if let Some(rest) = arg.strip_prefix("-n") {
            if rest.is_empty() { return Err("option requires an argument -- 'n'".to_string()); }
            head_count = Some(rest.parse().map_err(|_| format!("invalid line count: '{}'", rest))?);
        } else if let Some(val) = arg.strip_prefix("--head-count=") {
            head_count = Some(val.parse().map_err(|_| format!("invalid line count: '{}'", val))?);
        } else if arg == "-r" || arg == "--repeat" {
            repeat = true;
        } else if arg == "--help" {
            print!("Usage: shuf [OPTION]... [FILE]\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("shuf (sfc coreutils) 0.1.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    'r' => repeat = true,
                    'n' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'n'")?.to_string_lossy().to_string() } else { rest };
                        head_count = Some(val.parse().map_err(|_| format!("invalid line count: '{}'", val))?);
                        break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    Ok(Options { head_count, repeat, files })
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 { x = 0x9e3779b97f4a7c15; }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn seed_from_env_or_time() -> u64 {
    // Allow deterministic seeding for testing via env, without adding deps.
    if let Ok(s) = env::var("SFC_SHUF_SEED") {
        if let Ok(v) = s.parse::<u64>() { return if v == 0 { 1 } else { v }; }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    let pid = std::process::id() as u64;
    nanos ^ (pid.rotate_left(32)) ^ 0xdead_beef_cafe_babe
}

fn read_lines<R: BufRead>(mut reader: R, lines: &mut Vec<Vec<u8>>) -> io::Result<()> {
    loop {
        let mut line = Vec::new();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 { break; }
        lines.push(line);
    }
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("shuf: {}", e); return ExitCode::from(1); }
    };

    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut had_error = false;
    if opts.files.is_empty() || (opts.files.len() == 1 && opts.files[0].as_os_str() == "-") {
        if let Err(e) = read_lines(io::stdin().lock(), &mut lines) { eprintln!("shuf: {}", e); had_error = true; }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = read_lines(io::stdin().lock(), &mut lines) { eprintln!("shuf: -: {}", e); had_error = true; }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = read_lines(BufReader::new(f), &mut lines) { eprintln!("shuf: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("shuf: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    if lines.is_empty() {
        return if had_error { ExitCode::from(1) } else { ExitCode::from(0) };
    }

    let mut rng = seed_from_env_or_time();
    if rng == 0 { rng = 1; }

    let count = opts.head_count.unwrap_or(lines.len());
    if opts.repeat {
        for _ in 0..count {
            let idx = (xorshift64(&mut rng) as usize) % lines.len();
            if let Err(e) = out.write_all(&lines[idx]) { eprintln!("shuf: {}", e); return ExitCode::from(1); }
        }
    } else {
        let n = lines.len();
        if n > 1 {
            for i in (1..n).rev() {
                let j = (xorshift64(&mut rng) as usize) % (i + 1);
                lines.swap(i, j);
            }
        }
        let take = count.min(lines.len());
        for line in lines.iter().take(take) {
            if let Err(e) = out.write_all(line) { eprintln!("shuf: {}", e); return ExitCode::from(1); }
        }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
