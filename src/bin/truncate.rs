use std::env;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

fn multiplier(suffix: &str) -> Option<u64> {
    match suffix {
        "" | "b" => Some(1),
        "K" | "k" | "KiB" => Some(1024),
        "KB" => Some(1000),
        "M" | "m" | "MiB" => Some(1024 * 1024),
        "MB" => Some(1_000_000),
        "G" | "g" | "GiB" => Some(1024 * 1024 * 1024),
        "GB" => Some(1_000_000_000),
        "T" | "t" | "TiB" => Some(1024u64 * 1024 * 1024 * 1024),
        "TB" => Some(1_000_000_000_000),
        _ => None,
    }
}

// None means an absolute size; Some(true)/Some(false) mean -SIZE/+SIZE.
fn parse_size(s: &str) -> Result<(Option<bool>, u64), String> {
    let (relative, body) = match s.as_bytes().first() {
        Some(b'+') => (Some(false), &s[1..]),
        Some(b'-') => (Some(true), &s[1..]),
        _ => (None, s),
    };
    let split = body.find(|c: char| !c.is_ascii_digit()).unwrap_or(body.len());
    let (number, suffix) = body.split_at(split);
    if number.is_empty() {
        return Err(format!("Invalid number: '{}'", s));
    }
    let value = number
        .parse::<u64>()
        .map_err(|_| format!("Invalid number: '{}'", s))?;
    let mult = multiplier(suffix).ok_or_else(|| format!("Invalid number: '{}'", s))?;
    let magnitude = value
        .checked_mul(mult)
        .ok_or_else(|| format!("Invalid number: '{}'", s))?;
    Ok((relative, magnitude))
}

fn main() -> ExitCode {
    let mut size_spec: Option<String> = None;
    let mut no_create = false;
    let mut io_blocks = false;
    let mut reference: Option<PathBuf> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut end_of_opts = false;
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].clone();
        i += 1;
        let s = arg.to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => {
                    println!("Usage: truncate [OPTION]... FILE...");
                    return ExitCode::from(0);
                }
                "--version" => {
                    println!("truncate (sfc coreutils) 1.6.0");
                    return ExitCode::from(0);
                }
                "-s" | "--size" => {
                    if i >= args.len() {
                        eprintln!("truncate: option requires an argument -- 's'");
                        return ExitCode::from(1);
                    }
                    size_spec = Some(args[i].to_string_lossy().into_owned());
                    i += 1;
                }
                "-c" | "--no-create" => no_create = true,
                "-o" | "--io-blocks" => io_blocks = true,
                "-r" | "--reference" => {
                    if i >= args.len() {
                        eprintln!("truncate: option requires an argument -- 'r'");
                        return ExitCode::from(1);
                    }
                    reference = Some(PathBuf::from(&args[i]));
                    i += 1;
                }
                _ if s.starts_with("--size=") => {
                    size_spec = Some(s["--size=".len()..].to_string());
                }
                _ if s.starts_with("--reference=") => {
                    reference = Some(PathBuf::from(&s["--reference=".len()..]));
                }
                _ => {
                    eprintln!("truncate: invalid option: {}", s);
                    return ExitCode::from(1);
                }
            }
        } else if s.starts_with("-s") && s.len() > 2 {
            size_spec = Some(s[2..].to_string());
        } else {
            files.push(PathBuf::from(arg));
        }
    }

    if size_spec.is_none() && reference.is_none() {
        eprintln!("truncate: option required: -s");
        return ExitCode::from(1);
    }
    if files.is_empty() {
        eprintln!("truncate: missing file operand");
        return ExitCode::from(1);
    }

    let base_size = if let Some(ref r) = reference {
        match fs::metadata(r) {
            Ok(m) => m.len(),
            Err(e) => {
                eprintln!("truncate: cannot stat '{}': {}", r.display(), e);
                return ExitCode::from(1);
            }
        }
    } else {
        0
    };
    let spec = match size_spec {
        Some(ref s) => match parse_size(s) {
            Ok(v) => Some(v),
            Err(e) => {
                eprintln!("truncate: {}", e);
                return ExitCode::from(1);
            }
        },
        None => None,
    };

    let mut had_error = false;
    for path in &files {
        let file = match OpenOptions::new()
            .write(true)
            .create(!no_create)
            .open(path)
        {
            Ok(f) => f,
            Err(e) => {
                if no_create && e.kind() == io::ErrorKind::NotFound {
                    continue;
                }
                eprintln!("truncate: cannot open '{}': {}", path.display(), e);
                had_error = true;
                continue;
            }
        };
        let current = match file.metadata() {
            Ok(m) => m.len(),
            Err(e) => {
                eprintln!("truncate: cannot stat '{}': {}", path.display(), e);
                had_error = true;
                continue;
            }
        };
        let new_len = match spec {
            Some((relation, magnitude)) => {
                let bytes = magnitude.saturating_mul(if io_blocks { 4096 } else { 1 });
                match relation {
                    Some(true) => current.saturating_sub(bytes),
                    Some(false) => current.saturating_add(bytes),
                    None => bytes,
                }
            }
            None => base_size,
        };
        if let Err(e) = file.set_len(new_len) {
            eprintln!("truncate: failed to truncate '{}': {}", path.display(), e);
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
