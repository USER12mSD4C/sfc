use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    delimiters: Vec<Vec<u8>>, // each delimiter is a byte sequence (for \n etc)
    serial: bool,
    zero_terminated: bool,
    files: Vec<PathBuf>,
}

fn parse_delims(s: &str) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let c = bytes[i + 1];
            let d = match c {
                b'n' => vec![b'\n'],
                b't' => vec![b'\t'],
                b'\\' => vec![b'\\'],
                b'0' => vec![b'\0'],
                b'b' => vec![b'\x08'],
                b'f' => vec![b'\x0c'],
                b'r' => vec![b'\r'],
                b'v' => vec![b'\x0b'],
                _ => vec![c],
            };
            out.push(d);
            i += 2;
        } else {
            out.push(vec![bytes[i]]);
            i += 1;
        }
    }
    if out.is_empty() {
        out.push(Vec::new());
    }
    out
}

fn parse_args() -> Result<Options, String> {
    let mut delimiters: Vec<Vec<u8>> = vec![vec![b'\t']];
    let mut serial = false;
    let mut zero_terminated = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-d" || arg == "--delimiters" {
            let val = args.next().ok_or("option requires an argument -- 'd'")?;
            delimiters = parse_delims(&val.to_string_lossy());
        } else if let Some(rest) = arg.strip_prefix("-d") {
            if rest.is_empty() { return Err("option requires an argument -- 'd'".to_string()); }
            delimiters = parse_delims(rest);
        } else if let Some(val) = arg.strip_prefix("--delimiters=") {
            delimiters = parse_delims(val);
        } else if arg == "-s" || arg == "--serial" {
            serial = true;
        } else if arg == "-z" || arg == "--zero-terminated" {
            zero_terminated = true;
        } else if arg == "--help" {
            print!("Usage: paste [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("paste (sfc coreutils) 0.1.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    's' => serial = true,
                    'z' => zero_terminated = true,
                    'd' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'd'")?.to_string_lossy().to_string() } else { rest };
                        delimiters = parse_delims(&val);
                        break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    if files.is_empty() {
        files.push(PathBuf::from("-"));
    }

    Ok(Options { delimiters, serial, zero_terminated, files })
}

fn read_record<R: BufRead>(r: &mut R, delim: u8, buf: &mut Vec<u8>) -> io::Result<usize> {
    buf.clear();
    r.read_until(delim, buf)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("paste: {}", e); return ExitCode::from(1); }
    };

    let line_delim: u8 = if opts.zero_terminated { 0 } else { b'\n' };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    if opts.serial {
        for path in &opts.files {
            let mut reader: Box<dyn BufRead> = if path.as_os_str() == "-" {
                Box::new(BufReader::new(io::stdin()))
            } else {
                match File::open(path) {
                    Ok(f) => Box::new(BufReader::new(f)),
                    Err(e) => { eprintln!("paste: {}: {}", path.display(), e); had_error = true; continue; }
                }
            };
            let mut buf = Vec::new();
            let mut delim_idx: usize = 0;
            let mut first = true;
            loop {
                let n = match read_record(&mut reader, line_delim, &mut buf) { Ok(n) => n, Err(e) => { eprintln!("paste: {}: {}", path.display(), e); had_error = true; break; } };
                if n == 0 { break; }
                // strip record delimiter
                if buf.last() == Some(&line_delim) { buf.pop(); if line_delim == b'\n' && buf.last() == Some(&b'\r') { buf.pop(); } }
                if !first {
                    let d = &opts.delimiters[delim_idx % opts.delimiters.len()];
                    if let Err(e) = out.write_all(d) { eprintln!("paste: {}", e); return ExitCode::from(1); }
                    delim_idx += 1;
                }
                if let Err(e) = out.write_all(&buf) { eprintln!("paste: {}", e); return ExitCode::from(1); }
                first = false;
            }
            if !first {
                if let Err(e) = out.write_all(&[line_delim]) { eprintln!("paste: {}", e); return ExitCode::from(1); }
            }
        }
    } else {
        let mut readers: Vec<Box<dyn BufRead>> = Vec::new();
        for path in &opts.files {
            let r: Box<dyn BufRead> = if path.as_os_str() == "-" {
                Box::new(BufReader::new(io::stdin()))
            } else {
                match File::open(path) {
                    Ok(f) => Box::new(BufReader::new(f)),
                    Err(e) => { eprintln!("paste: {}: {}", path.display(), e); had_error = true; Box::new(BufReader::new(io::empty())) }
                }
            };
            readers.push(r);
        }
        let mut bufs: Vec<Vec<u8>> = vec![Vec::new(); readers.len()];
        let mut eofs: Vec<bool> = vec![false; readers.len()];
        loop {
            let mut any = false;
            for (i, r) in readers.iter_mut().enumerate() {
                let n = match read_record(r, line_delim, &mut bufs[i]) { Ok(n) => n, Err(e) => { eprintln!("paste: {}", e); had_error = true; 0 } };
                if n == 0 { eofs[i] = true; bufs[i].clear(); } else {
                    any = true;
                    if bufs[i].last() == Some(&line_delim) { bufs[i].pop(); if line_delim == b'\n' && bufs[i].last() == Some(&b'\r') { bufs[i].pop(); } }
                }
            }
            if !any && eofs.iter().all(|&e| e) { break; }
            if !any { break; }
            for (i, buf) in bufs.iter().enumerate() {
                if let Err(e) = out.write_all(buf) { eprintln!("paste: {}", e); return ExitCode::from(1); }
                if i + 1 < bufs.len() {
                    let d = &opts.delimiters[i % opts.delimiters.len()];
                    if let Err(e) = out.write_all(d) { eprintln!("paste: {}", e); return ExitCode::from(1); }
                }
            }
            if let Err(e) = out.write_all(&[line_delim]) { eprintln!("paste: {}", e); return ExitCode::from(1); }
        }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
