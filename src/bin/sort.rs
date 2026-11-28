// src/bin/sort.rs
use std::cmp::Ordering;
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "sort (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: sort [OPTION]... [FILE]...\n\
Write sorted concatenation of all FILE(s) to standard output.\n\
\n\
  -n, --numeric-sort       compare according to string numerical value\n\
  -g, --general-numeric-sort  compare according to general numerical value\n\
  -h, --human-numeric-sort  compare human readable numbers (e.g., 2K 1G)\n\
  -r, --reverse              reverse the result of comparisons\n\
  -u, --unique               output only the first of an equal run\n\
  -z, --zero-terminated      line delimiter is NUL, not newline\n\
  -k, --key=KEYDEF           sort via a key\n\
  -t, --field-separator=SEP  use SEP instead of non-blank to blank transition\n\
  -o, --output=FILE          write result to FILE instead of standard output\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Default,
    Numeric,
    GeneralNumeric,
    Human,
}

#[derive(Clone)]
struct KeySpec {
    start_field: usize, // 1-based
    start_char: usize,  // 1-based, 0 means default (1)
    end_field: Option<usize>,
    end_char: Option<usize>, // 0 means end of field
    numeric: bool,
    reverse: bool,
}

struct Options {
    mode: Mode,
    reverse: bool,
    unique: bool,
    zero_terminated: bool,
    output: Option<PathBuf>,
    files: Vec<PathBuf>,
    keys: Vec<KeySpec>,
    separator: Option<u8>,
}

fn parse_key(s: &str) -> Result<KeySpec, String> {
    // Very simplified KEYDEF: F[.C][OPTS][,F[.C][OPTS]] where OPTS includes n,r
    let mut numeric = false;
    let mut reverse = false;
    let parts: Vec<&str> = s.split(',').collect();
    if parts.is_empty() { return Err("invalid key".to_string()); }

    let parse_part = |p: &str, numeric: &mut bool, reverse: &mut bool| -> Result<(usize, usize), String> {
        let mut chars = p.chars().peekable();
        let mut num = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() { num.push(c); chars.next(); } else { break; }
        }
        if num.is_empty() { return Err(format!("invalid key: '{}'", s)); }
        let field: usize = num.parse().map_err(|_| format!("invalid key: '{}'", s))?;
        let mut ch: usize = 1;
        if chars.peek() == Some(&'.') {
            chars.next();
            let mut cnum = String::new();
            while let Some(&c) = chars.peek() { if c.is_ascii_digit() { cnum.push(c); chars.next(); } else { break; } }
            if cnum.is_empty() { return Err(format!("invalid key: '{}'", s)); }
            ch = cnum.parse().map_err(|_| format!("invalid key: '{}'", s))?;
        }
        // opts
        for c in chars {
            match c {
                'n' => *numeric = true,
                'r' => *reverse = true,
                'b' | 'f' | 'd' | 'g' | 'h' | 'M' | 'i' | 'V' => { /* ignore unsupported flags */ }
                _ => { /* ignore unknown for leniency */ }
            }
        }
        Ok((field.max(1), ch.max(1)))
    };

    let (start_field, start_char) = parse_part(parts[0], &mut numeric, &mut reverse)?;
    let (end_field, end_char) = if parts.len() > 1 {
        let (f, c) = parse_part(parts[1], &mut numeric, &mut reverse)?;
        (Some(f), Some(c))
    } else {
        (None, None)
    };

    Ok(KeySpec { start_field, start_char, end_field, end_char, numeric, reverse })
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        mode: Mode::Default,
        reverse: false,
        unique: false,
        zero_terminated: false,
        output: None,
        files: Vec::new(),
        keys: Vec::new(),
        separator: None,
    };
    let mut args = env::args().skip(1);
    let mut end_of_opts = false;
    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" { end_of_opts = true; continue; }
            if arg == "--help" { println!("{}", HELP); std::process::exit(0); }
            if arg == "--version" { println!("{}", VERSION); std::process::exit(0); }
            if arg == "--numeric-sort" { opts.mode = Mode::Numeric; continue; }
            if arg == "--general-numeric-sort" { opts.mode = Mode::GeneralNumeric; continue; }
            if arg == "--human-numeric-sort" { opts.mode = Mode::Human; continue; }
            if arg == "--reverse" { opts.reverse = true; continue; }
            if arg == "--unique" { opts.unique = true; continue; }
            if arg == "--zero-terminated" { opts.zero_terminated = true; continue; }
            if arg.starts_with("--output=") {
                opts.output = Some(PathBuf::from(&arg["--output=".len()..]));
                continue;
            }
            if arg == "--output" {
                opts.output = Some(PathBuf::from(args.next().ok_or("--output requires arg")?));
                continue;
            }
            if arg.starts_with("--key=") {
                opts.keys.push(parse_key(&arg["--key=".len()..])?);
                continue;
            }
            if arg == "--key" {
                let v = args.next().ok_or("--key requires arg")?;
                opts.keys.push(parse_key(&v)?);
                continue;
            }
            if arg.starts_with("--field-separator=") {
                let v = &arg["--field-separator=".len()..];
                opts.separator = v.as_bytes().first().copied();
                continue;
            }
            if arg == "--field-separator" {
                let v = args.next().ok_or("--field-separator requires arg")?;
                opts.separator = v.as_bytes().first().copied();
                continue;
            }
            if arg.starts_with("-o") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-o requires arg")? };
                opts.output = Some(PathBuf::from(val));
                continue;
            }
            if arg.starts_with("-k") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-k requires arg")? };
                opts.keys.push(parse_key(&val)?);
                continue;
            }
            if arg.starts_with("-t") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-t requires arg")? };
                opts.separator = val.as_bytes().first().copied();
                continue;
            }
            if arg.starts_with("--") {
                return Err(format!("unrecognized option '{}'", arg));
            }
            let mut chars = arg.chars().skip(1).peekable();
            while let Some(c) = chars.next() {
                match c {
                    'n' => opts.mode = Mode::Numeric,
                    'g' => opts.mode = Mode::GeneralNumeric,
                    'h' => opts.mode = Mode::Human,
                    'r' => opts.reverse = true,
                    'u' => opts.unique = true,
                    'z' => opts.zero_terminated = true,
                    'o' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("-o requires arg")? } else { rest };
                        opts.output = Some(PathBuf::from(val));
                        break;
                    }
                    'k' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("-k requires arg")? } else { rest };
                        opts.keys.push(parse_key(&val)?);
                        break;
                    }
                    't' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("-t requires arg")? } else { rest };
                        opts.separator = val.as_bytes().first().copied();
                        break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }
    Ok(opts)
}

fn parse_numeric(s: &[u8]) -> f64 {
    let mut start = 0;
    while start < s.len() && (s[start] == b' ' || s[start] == b'\t') { start += 1; }
    let mut end = start;
    if end < s.len() && (s[end] == b'-' || s[end] == b'+') { end += 1; }
    let mut had_digit = false;
    while end < s.len() && s[end].is_ascii_digit() { end += 1; had_digit = true; }
    if end < s.len() && s[end] == b'.' {
        end += 1;
        while end < s.len() && s[end].is_ascii_digit() { end += 1; had_digit = true; }
    }
    if had_digit {
        std::str::from_utf8(&s[start..end]).unwrap_or("0").parse().unwrap_or(0.0)
    } else { 0.0 }
}

fn parse_human(s: &[u8]) -> f64 {
    let val = parse_numeric(s);
    let mut end = 0;
    while end < s.len() && (s[end].is_ascii_digit() || s[end] == b'.' || s[end] == b'-' || s[end] == b'+' || s[end] == b' ' || s[end] == b'\t') { end += 1; }
    if end < s.len() {
        match s[end].to_ascii_uppercase() {
            b'K' => val * 1024.0,
            b'M' => val * 1024.0 * 1024.0,
            b'G' => val * 1024.0 * 1024.0 * 1024.0,
            b'T' => val * 1024.0 * 1024.0 * 1024.0 * 1024.0,
            _ => val,
        }
    } else { val }
}

fn field_bounds(line: &[u8], sep: Option<u8>) -> Vec<(usize, usize)> {
    // Return (start, end) byte ranges for each field (1-based conceptually)
    let mut fields: Vec<(usize, usize)> = Vec::new();
    if let Some(sep) = sep {
        let mut start = 0;
        for i in 0..line.len() {
            if line[i] == sep {
                fields.push((start, i));
                start = i + 1;
            }
        }
        fields.push((start, line.len()));
    } else {
        // default: fields separated by runs of blanks, leading blanks part of transition
        let mut i = 0;
        let n = line.len();
        while i < n {
            while i < n && (line[i] == b' ' || line[i] == b'\t') { i += 1; }
            if i >= n { break; }
            let start = i;
            while i < n && line[i] != b' ' && line[i] != b'\t' { i += 1; }
            fields.push((start, i));
        }
    }
    fields
}

fn extract_key<'a>(line: &'a [u8], key: &KeySpec, sep: Option<u8>) -> &'a [u8] {
    let fields = field_bounds(line, sep);
    let nfields = fields.len();
    let sfi = key.start_field.saturating_sub(1);
    if sfi >= nfields { return b""; }
    let (sf_start, sf_end) = fields[sfi];
    let start_char_idx = key.start_char.saturating_sub(1);
    let s_off = sf_start + start_char_idx.min(sf_end.saturating_sub(sf_start));

    let e_off = if let Some(ef) = key.end_field {
        let efi = ef.saturating_sub(1);
        if efi >= nfields {
            line.len()
        } else {
            let (ef_start, ef_end) = fields[efi];
            let ec = key.end_char.unwrap_or(0);
            if ec == 0 {
                ef_end
            } else {
                let ec_idx = ec.saturating_sub(1);
                (ef_start + (ec_idx + 1).min(ef_end.saturating_sub(ef_start))).min(ef_end)
            }
        }
    } else {
        sf_end
    };

    if s_off >= e_off || s_off >= line.len() { b"" } else { &line[s_off..e_off.min(line.len())] }
}

fn cmp_mode(a: &[u8], b: &[u8], mode: Mode) -> Ordering {
    match mode {
        Mode::Default => a.cmp(b),
        Mode::Numeric | Mode::GeneralNumeric => parse_numeric(a).partial_cmp(&parse_numeric(b)).unwrap_or(Ordering::Equal),
        Mode::Human => parse_human(a).partial_cmp(&parse_human(b)).unwrap_or(Ordering::Equal),
    }
}

fn compare_lines(a: &[u8], b: &[u8], opts: &Options) -> Ordering {
    // strip trailing delimiter for comparison consistency? lines include delim; keep as-is for default, but keys extract from content
    let a_content = strip_delim(a, opts.zero_terminated);
    let b_content = strip_delim(b, opts.zero_terminated);

    if !opts.keys.is_empty() {
        for key in &opts.keys {
            let ka = extract_key(a_content, key, opts.separator);
            let kb = extract_key(b_content, key, opts.separator);
            let mode = if key.numeric { Mode::Numeric } else { opts.mode };
            let mut cmp = cmp_mode(ka, kb, mode);
            if cmp == Ordering::Equal && mode == Mode::Numeric {
                // stable-ish tie-break? GNU falls through
            }
            if key.reverse { cmp = cmp.reverse(); }
            if cmp != Ordering::Equal {
                return if opts.reverse { cmp.reverse() } else { cmp };
            }
        }
        // fall back to whole line comparison
        let cmp = cmp_mode(a_content, b_content, opts.mode);
        return if opts.reverse { cmp.reverse() } else { cmp };
    }

    let mut cmp = cmp_mode(a_content, b_content, opts.mode);
    if opts.reverse { cmp = cmp.reverse(); }
    cmp
}

fn strip_delim(line: &[u8], zero: bool) -> &[u8] {
    let mut s = line;
    let delim = if zero { b'\0' } else { b'\n' };
    if s.last() == Some(&delim) { s = &s[..s.len()-1]; }
    if !zero && s.last() == Some(&b'\r') { s = &s[..s.len()-1]; }
    s
}

fn equal_for_unique(a: &[u8], b: &[u8], opts: &Options) -> bool {
    compare_lines(a, b, &Options { reverse: false, ..clone_opts_for_cmp(opts) }) == Ordering::Equal
}

fn clone_opts_for_cmp(opts: &Options) -> Options {
    // cheap clone for unique comparison ignoring reverse? unique uses comparison as-is in GNU but checks equality
    Options {
        mode: opts.mode,
        reverse: opts.reverse,
        unique: opts.unique,
        zero_terminated: opts.zero_terminated,
        output: opts.output.clone(),
        files: Vec::new(),
        keys: opts.keys.clone(),
        separator: opts.separator,
    }
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("sort: {}", e); return ExitCode::from(1); }
    };

    let mut lines: Vec<Vec<u8>> = Vec::new();
    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };

    let read_input = |lines: &mut Vec<Vec<u8>>, path: Option<&PathBuf>, delim: u8| -> io::Result<()> {
        let mut reader: Box<dyn BufRead> = match path {
            Some(p) if p.as_os_str() != "-" => Box::new(BufReader::new(File::open(p)?)),
            _ => Box::new(BufReader::new(io::stdin().lock())),
        };
        loop {
            let mut line = Vec::new();
            let n = reader.read_until(delim, &mut line)?;
            if n == 0 { break; }
            lines.push(line);
        }
        Ok(())
    };

    if opts.files.is_empty() {
        if let Err(e) = read_input(&mut lines, None, delim) { eprintln!("sort: read error: {}", e); return ExitCode::from(1); }
    } else {
        for f in &opts.files {
            if let Err(e) = read_input(&mut lines, Some(f), delim) { eprintln!("sort: cannot read '{}': {}", f.display(), e); return ExitCode::from(1); }
        }
    }

    lines.sort_by(|a, b| compare_lines(a, b, &opts));

    let mut writer: Box<dyn Write> = match &opts.output {
        Some(p) if p.as_os_str() != "-" => match File::create(p) {
            Ok(f) => Box::new(BufWriter::new(f)),
            Err(e) => { eprintln!("sort: cannot create '{}': {}", p.display(), e); return ExitCode::from(1); }
        },
        _ => Box::new(BufWriter::new(io::stdout().lock())),
    };

    if opts.unique {
        let mut prev: Option<Vec<u8>> = None;
        for line in &lines {
            let is_dup = if let Some(ref p) = prev { equal_for_unique(p, line, &opts) } else { false };
            if !is_dup {
                if let Err(e) = writer.write_all(line) { eprintln!("sort: {}", e); return ExitCode::from(1); }
                prev = Some(line.clone());
            }
        }
    } else {
        for line in &lines {
            if let Err(e) = writer.write_all(line) { eprintln!("sort: {}", e); return ExitCode::from(1); }
        }
    }

    ExitCode::from(0)
}
