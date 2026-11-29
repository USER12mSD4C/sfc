use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    width: usize,
    break_spaces: bool,
    bytes_mode: bool, // -b
    files: Vec<PathBuf>,
}

fn parse_width(val: &str) -> Result<usize, String> {
    match val.parse::<usize>() {
        Ok(0) => Err(format!("invalid number of columns: '{}': Numerical result out of range", val)),
        Ok(n) => Ok(n),
        Err(_) => {
            let digits = val.strip_prefix('+').unwrap_or(val);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                Err(format!("invalid number of columns: '{}': Numerical result out of range", val))
            } else {
                Err(format!("invalid number of columns: '{}'", val))
            }
        }
    }
}

fn parse_args() -> Result<Options, String> {
    let mut width: usize = 80;
    let mut break_spaces = false;
    let mut bytes_mode = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-w" || arg == "--width" {
            let val = args.next().ok_or("option requires an argument -- 'w'")?;
            width = parse_width(&val.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-w") {
            if rest.is_empty() { return Err("option requires an argument -- 'w'".to_string()); }
            width = parse_width(rest)?;
        } else if let Some(val) = arg.strip_prefix("--width=") {
            width = parse_width(val)?;
        } else if arg == "-s" || arg == "--spaces" {
            break_spaces = true;
        } else if arg == "-b" || arg == "--bytes" {
            bytes_mode = true;
        } else if arg == "--help" {
            print!("Usage: fold [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("fold (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    's' => break_spaces = true,
                    'b' => bytes_mode = true,
                    'w' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'w'")?.to_string_lossy().to_string() } else { rest };
                        width = parse_width(&val)?;
                        break;
                    }
                    // GNU accepts the obsolete bare-number width syntax in
                    // short-option clusters too: -N, -bN, -sN, -bsN, ...
                    // Everything from the first digit on is the width value.
                    '0'..='9' => {
                        let val: String = std::iter::once(c).chain(chars).collect();
                        width = parse_width(&val)?;
                        break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    Ok(Options { width, break_spaces, bytes_mode, files })
}

fn process<R: BufRead, W: Write>(mut reader: R, out: &mut W, opts: &Options) -> io::Result<()> {
    let mut line: Vec<u8> = Vec::with_capacity(4096);
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 { break; }
        let mut content_len = line.len();
        let mut has_nl = false;
        if content_len > 0 && line[content_len - 1] == b'\n' {
            content_len -= 1;
            has_nl = true;
            if content_len > 0 && line[content_len - 1] == b'\r' {
                content_len -= 1;
            }
        }
        // work on content without trailing newline chars
        let slice = &line[..content_len];
        let eol = if has_nl {
            if content_len + 2 <= line.len() && line[content_len] == b'\r' { &b"\r\n"[..] } else { &b"\n"[..] }
        } else { &b""[..] };

        if opts.bytes_mode {
            fold_bytes(slice, eol, out, opts.width, opts.break_spaces)?;
        } else {
            // char mode: treat as UTF-8 chars by byte boundaries? For simplicity use char indices on bytes that are valid utf8;
            // fallback to bytes for invalid utf8.
            if let Ok(s) = std::str::from_utf8(slice) {
                fold_chars(s, eol, out, opts.width, opts.break_spaces)?;
            } else {
                fold_bytes(slice, eol, out, opts.width, opts.break_spaces)?;
            }
        }
    }
    Ok(())
}

fn fold_bytes(slice: &[u8], eol: &[u8], out: &mut dyn Write, width: usize, break_spaces: bool) -> io::Result<()> {
    let mut offset = 0;
    let len = slice.len();
    while offset < len {
        let remaining = len - offset;
        if remaining <= width {
            out.write_all(&slice[offset..])?;
            break;
        }
        let mut break_at = offset + width;
        if break_spaces {
            if let Some(pos) = slice[offset..break_at].iter().rposition(|&b| b == b' ' || b == b'\t') {
                break_at = offset + pos + 1; // include the blank
            }
        }
        if break_at == offset { break_at = offset + width; }
        out.write_all(&slice[offset..break_at])?;
        out.write_all(b"\n")?;
        offset = break_at;
    }
    out.write_all(eol)?;
    Ok(())
}

fn fold_chars(s: &str, eol: &[u8], out: &mut dyn Write, width: usize, break_spaces: bool) -> io::Result<()> {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut offset = 0;
    while offset < len {
        let remaining = len - offset;
        if remaining <= width {
            let tail: String = chars[offset..].iter().collect();
            out.write_all(tail.as_bytes())?;
            break;
        }
        let mut break_at = offset + width;
        if break_spaces {
            let mut found = None;
            for i in (offset..break_at).rev() {
                if chars[i] == ' ' || chars[i] == '\t' {
                    found = Some(i + 1);
                    break;
                }
            }
            if let Some(p) = found { break_at = p; }
        }
        if break_at == offset { break_at = offset + width; }
        let chunk: String = chars[offset..break_at].iter().collect();
        out.write_all(chunk.as_bytes())?;
        out.write_all(b"\n")?;
        offset = break_at;
    }
    out.write_all(eol)?;
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("fold: {}", e); return ExitCode::from(1); }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;
    if opts.files.is_empty() {
        if let Err(e) = process(io::stdin().lock(), &mut out, &opts) { eprintln!("fold: {}", e); had_error = true; }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = process(io::stdin().lock(), &mut out, &opts) { eprintln!("fold: -: {}", e); had_error = true; }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = process(BufReader::new(f), &mut out, &opts) { eprintln!("fold: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("fold: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
