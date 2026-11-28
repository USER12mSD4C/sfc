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
  -N COUNT   read at most COUNT bytes
  -t TYPE    select the output format: x1, c, o2
  -c         same as -t c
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
enum DumpStyle {
    OctalWords,
    HexBytes,
    Chars,
}

struct Config {
    files: Vec<OsString>,
    style: DumpStyle,
    radix: AddressRadix,
    limit: Option<u64>,
    skip: u64,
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
    match s {
        "o2" | "o" => Ok(DumpStyle::OctalWords),
        "x1" | "x" => Ok(DumpStyle::HexBytes),
        "c" => Ok(DumpStyle::Chars),
        "o1" | "d1" | "u1" => Ok(DumpStyle::HexBytes), // approximate; od is complex
        _ => Err(format!("od: invalid type string '{s}'")),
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

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        files: Vec::new(),
        style: DumpStyle::OctalWords,
        radix: AddressRadix::Octal,
        limit: None,
        skip: 0,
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
            cfg.limit = Some(value.parse().map_err(|_| format!("od: invalid number of bytes '{value}'"))?);
        } else if let Some(value) = s.strip_prefix("--skip-bytes=") {
            cfg.skip = value.parse().map_err(|_| format!("od: invalid skip bytes '{value}'"))?;
        } else if let Some(value) = s.strip_prefix("--format=") {
            cfg.style = style_from_str(value)?;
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
                    cfg.limit = Some(
                        value
                            .parse()
                            .map_err(|_| format!("od: invalid number of bytes '{value}'"))?,
                    );
                }
                b'j' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.skip = value
                        .parse()
                        .map_err(|_| format!("od: invalid skip bytes '{value}'"))?;
                }
                b't' => {
                    let value = option_value(&body[1..], args, &mut i)?;
                    cfg.style = style_from_str(&value)?;
                }
                b'c' => cfg.style = DumpStyle::Chars,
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

    Ok(cfg)
}

fn format_offset(offset: u64, radix: AddressRadix) -> String {
    match radix {
        AddressRadix::Octal => format!("{offset:07o}"),
        AddressRadix::Decimal => format!("{offset:07}"),
        AddressRadix::Hex => format!("{offset:06x}"),
        AddressRadix::None => String::new(),
    }
}

fn emit_line(
    out: &mut impl Write,
    offset: u64,
    line: &[u8],
    style: DumpStyle,
    radix: AddressRadix,
) {
    if radix != AddressRadix::None {
        let _ = write!(out, "{}", format_offset(offset, radix));
    }

    match style {
        DumpStyle::OctalWords => {
            let mut i = 0;
            while i < line.len() {
                let b0 = line[i];
                let b1 = if i + 1 < line.len() { line[i + 1] } else { 0 };
                let word = u16::from_ne_bytes([b0, b1]);
                let _ = write!(out, " {word:06o}");
                i += 2;
            }
        }
        DumpStyle::HexBytes => {
            for &b in line {
                let _ = write!(out, " {b:02x}");
            }
        }
        DumpStyle::Chars => {
            for &b in line {
                // Each character occupies a four-column field, as in GNU od.
                match b {
                    b'\0' => {
                        let _ = write!(out, "  \\0");
                    }
                    b'\x07' => {
                        let _ = write!(out, "  \\a");
                    }
                    b'\x08' => {
                        let _ = write!(out, "  \\b");
                    }
                    b'\t' => {
                        let _ = write!(out, "  \\t");
                    }
                    b'\n' => {
                        let _ = write!(out, "  \\n");
                    }
                    b'\x0b' => {
                        let _ = write!(out, "  \\v");
                    }
                    b'\x0c' => {
                        let _ = write!(out, "  \\f");
                    }
                    b'\r' => {
                        let _ = write!(out, "  \\r");
                    }
                    0x20..=0x7e => {
                        let _ = write!(out, "   {}", b as char);
                    }
                    _ => {
                        let _ = write!(out, " {b:03o}");
                    }
                }
            }
        }
    }
    let _ = writeln!(out);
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

    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut pending: Vec<u8> = Vec::with_capacity(16);
    let mut offset: u64 = 0;
    let mut read_total: u64 = 0;
    let mut skipped: u64 = 0;
    let mut last_line: Option<[u8; 16]> = None;
    let mut last_len: usize = 0;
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
                        let to_skip = std::cmp::min((cfg.skip - skipped) as usize, data.len());
                        skipped += to_skip as u64;
                        offset += to_skip as u64;
                        data = &data[to_skip..];
                        if data.is_empty() { continue; }
                    }
                    read_total += data.len() as u64;
                    pending.extend_from_slice(data);
                    while pending.len() >= 16 {
                        let mut line = [0u8; 16];
                        line.copy_from_slice(&pending[..16]);
                        pending.drain(..16);
                        let same = !cfg.no_squeeze && last_len == 16 && last_line.as_ref() == Some(&line);
                        if same {
                            if !starred { let _ = writeln!(out, "*"); starred = true; }
                        } else {
                            emit_line(&mut out, offset, &line, cfg.style, cfg.radix);
                            last_line = Some(line); last_len = 16; starred = false;
                        }
                        offset += 16;
                    }
                }
                Err(e) => { eprintln!("od: read error: {e}"); failed = true; break; }
            }
        }
    }

    if !pending.is_empty() {
        let mut line = [0u8; 16];
        line[..pending.len()].copy_from_slice(&pending);
        emit_line(&mut out, offset, &line[..pending.len()], cfg.style, cfg.radix);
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
