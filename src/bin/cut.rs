use std::env;
use std::ffi::{CStr, OsStr};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::ExitCode;

const OPEN: usize = usize::MAX;

#[derive(Clone, Copy, Debug)]
struct Range {
    start: usize, // 1-based
    end: usize,   // 1-based, OPEN means open-ended
}

enum CutMode {
    Fields(Vec<Range>),
    Chars(Vec<Range>),
    Bytes(Vec<Range>),
}

struct Options {
    delimiter: Vec<u8>,
    output_delimiter: Option<Vec<u8>>,
    mode: CutMode,
    only_delimited: bool,
    complement: bool,
    zero_terminated: bool,
    files: Vec<PathBuf>,
}

fn usage_error(message: &str) -> ! {
    eprintln!("cut: {message}");
    eprintln!("Try 'cut --help' for more information.");
    std::process::exit(1)
}

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

/// Mirrors the locale resolution used by the other text tools: LC_ALL wins,
/// then LC_CTYPE, then LANG. GNU cut counts characters (not bytes) for -c
/// only when the effective locale is UTF-8.
fn locale_is_utf8() -> bool {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(value) = env::var(key) {
            if !value.is_empty() {
                return value.to_ascii_lowercase().contains("utf");
            }
        }
    }
    false
}

/// GNU accepts an empty delimiter as "use the default tab". Otherwise the
/// value must name exactly one character in the effective locale.
fn parse_delimiter(value: &OsStr, utf8: bool) -> Result<Vec<u8>, String> {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return Ok(vec![b'\t']);
    }
    if utf8 {
        match std::str::from_utf8(bytes) {
            Ok(text) if text.chars().count() == 1 => Ok(text.as_bytes().to_vec()),
            _ => Err("the delimiter must be a single character".to_string()),
        }
    } else if bytes.len() == 1 {
        Ok(bytes.to_vec())
    } else {
        Err("the delimiter must be a single character".to_string())
    }
}

fn parse_list(s: &str, positions: bool) -> Result<Vec<Range>, String> {
    let numbering = if positions {
        "byte/character positions are numbered from 1"
    } else {
        "fields are numbered from 1"
    };
    let invalid_value = |part: &str| {
        if positions {
            format!("invalid byte/character position ‘{part}’")
        } else {
            format!("invalid field value ‘{part}’")
        }
    };
    if s.is_empty() {
        return Err(numbering.to_string());
    }
    let mut ranges = Vec::new();
    for part in s.split(',') {
        if part.is_empty() {
            return Err(numbering.to_string());
        }
        let r = if let Some(idx) = part.find('-') {
            let (a, b) = part.split_at(idx);
            let b = &b[1..];
            let start = if a.is_empty() {
                1
            } else {
                a.parse::<usize>().map_err(|_| invalid_value(a))?
            };
            let end = if b.is_empty() {
                OPEN
            } else {
                b.parse::<usize>().map_err(|_| invalid_value(b))?
            };
            if start == 0 {
                return Err(numbering.to_string());
            }
            if end != OPEN && start > end {
                return Err("invalid decreasing range".to_string());
            }
            Range { start, end }
        } else {
            let v = part.parse::<usize>().map_err(|_| invalid_value(part))?;
            if v == 0 {
                return Err(numbering.to_string());
            }
            Range {
                start: v,
                end: v,
            }
        };
        ranges.push(r);
    }
    ranges.sort_by_key(|r| r.start);
    // Overlapping ranges form one output run; merely adjacent ranges stay
    // separate so --output-delimiter is placed between them (GNU behavior).
    let mut merged: Vec<Range> = Vec::new();
    for r in ranges {
        if let Some(last) = merged.last_mut() {
            let overlaps = last.end == OPEN || r.start <= last.end;
            if overlaps {
                last.end = if last.end == OPEN || r.end == OPEN {
                    OPEN
                } else {
                    last.end.max(r.end)
                };
                continue;
            }
        }
        merged.push(r);
    }
    Ok(merged)
}

fn parse_args(utf8: bool) -> Result<Options, String> {
    let mut delimiter = vec![b'\t'];
    let mut output_delimiter: Option<Vec<u8>> = None;
    let mut mode: Option<CutMode> = None;
    let mut only_delimited = false;
    let mut complement = false;
    let mut zero_terminated = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().into_owned();
        if arg == "--" {
            for a in args.by_ref() {
                files.push(PathBuf::from(a));
            }
            break;
        } else if arg == "--delimiter" {
            let val = args
                .next()
                .ok_or("option '--delimiter' requires an argument")?;
            delimiter = parse_delimiter(&val, utf8)?;
        } else if arg == "-d" {
            let val = args.next().ok_or("option requires an argument -- 'd'")?;
            delimiter = parse_delimiter(&val, utf8)?;
        } else if let Some(rest) = arg.strip_prefix("--delimiter=") {
            delimiter = parse_delimiter(OsStr::new(rest), utf8)?;
        } else if let Some(rest) = arg.strip_prefix("-d") {
            // A bare -d is handled above; anything attached is the value.
            delimiter = parse_delimiter(OsStr::new(rest), utf8)?;
        } else if arg == "--output-delimiter" {
            let val = args
                .next()
                .ok_or("option '--output-delimiter' requires an argument")?;
            output_delimiter = Some(val.as_bytes().to_vec());
        } else if let Some(val) = arg.strip_prefix("--output-delimiter=") {
            output_delimiter = Some(val.as_bytes().to_vec());
        } else if arg == "--fields" {
            let val = args
                .next()
                .ok_or("option '--fields' requires an argument")?;
            mode = Some(CutMode::Fields(parse_list(
                &val.to_string_lossy(),
                false,
            )?));
        } else if arg == "-f" {
            let val = args.next().ok_or("option requires an argument -- 'f'")?;
            mode = Some(CutMode::Fields(parse_list(
                &val.to_string_lossy(),
                false,
            )?));
        } else if let Some(rest) = arg.strip_prefix("-f") {
            mode = Some(CutMode::Fields(parse_list(rest, false)?));
        } else if let Some(val) = arg.strip_prefix("--fields=") {
            mode = Some(CutMode::Fields(parse_list(val, false)?));
        } else if arg == "--characters" {
            let val = args
                .next()
                .ok_or("option '--characters' requires an argument")?;
            mode = Some(CutMode::Chars(parse_list(
                &val.to_string_lossy(),
                true,
            )?));
        } else if arg == "-c" {
            let val = args.next().ok_or("option requires an argument -- 'c'")?;
            mode = Some(CutMode::Chars(parse_list(
                &val.to_string_lossy(),
                true,
            )?));
        } else if let Some(rest) = arg.strip_prefix("-c") {
            mode = Some(CutMode::Chars(parse_list(rest, true)?));
        } else if let Some(val) = arg.strip_prefix("--characters=") {
            mode = Some(CutMode::Chars(parse_list(val, true)?));
        } else if arg == "--bytes" {
            let val = args
                .next()
                .ok_or("option '--bytes' requires an argument")?;
            mode = Some(CutMode::Bytes(parse_list(
                &val.to_string_lossy(),
                true,
            )?));
        } else if arg == "-b" {
            let val = args.next().ok_or("option requires an argument -- 'b'")?;
            mode = Some(CutMode::Bytes(parse_list(
                &val.to_string_lossy(),
                true,
            )?));
        } else if let Some(rest) = arg.strip_prefix("-b") {
            mode = Some(CutMode::Bytes(parse_list(rest, true)?));
        } else if let Some(val) = arg.strip_prefix("--bytes=") {
            mode = Some(CutMode::Bytes(parse_list(val, true)?));
        } else if arg == "-z" || arg == "--zero-terminated" {
            zero_terminated = true;
        } else if arg == "-s" || arg == "--only-delimited" {
            only_delimited = true;
        } else if arg == "--complement" {
            complement = true;
        } else if arg == "--help" {
            print!("Usage: cut OPTION... [FILE]...\n  -d, --delimiter=DELIM\n      --output-delimiter=STRING\n  -f, --fields=LIST\n  -c, --characters=LIST\n  -s, --only-delimited\n      --complement\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("cut (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    's' => only_delimited = true,
                    'd' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next()
                                .ok_or("option requires an argument -- 'd'")?
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            rest
                        };
                        delimiter = parse_delimiter(OsStr::new(&val), utf8)?;
                        break;
                    }
                    'f' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next()
                                .ok_or("option requires an argument -- 'f'")?
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            rest
                        };
                        mode = Some(CutMode::Fields(parse_list(&val, false)?));
                        break;
                    }
                    'c' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next()
                                .ok_or("option requires an argument -- 'c'")?
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            rest
                        };
                        mode = Some(CutMode::Chars(parse_list(&val, true)?));
                        break;
                    }
                    'b' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next()
                                .ok_or("option requires an argument -- 'b'")?
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            rest
                        };
                        mode = Some(CutMode::Bytes(parse_list(&val, true)?));
                        break;
                    }
                    'z' => zero_terminated = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    let mode = mode.ok_or("you must specify a list of bytes, characters, or fields")?;
    Ok(Options {
        delimiter,
        output_delimiter,
        mode,
        only_delimited,
        complement,
        zero_terminated,
        files,
    })
}

fn field_selected(field_1based: usize, ranges: &[Range]) -> bool {
    for r in ranges {
        if field_1based < r.start {
            return false;
        }
        if r.end == OPEN || field_1based <= r.end {
            return true;
        }
    }
    false
}

fn selected(idx: usize, ranges: &[Range], complement: bool) -> bool {
    field_selected(idx, ranges) ^ complement
}

/// Convert the parsed (possibly open-ended) ranges into concrete 1-based
/// inclusive runs bounded by `len`. Complement runs always have a gap.
fn concrete_ranges(ranges: &[Range], complement: bool, len: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if !complement {
        for &r in ranges {
            if r.start > len {
                continue;
            }
            let end = if r.end == OPEN { len } else { r.end.min(len) };
            if r.start <= end {
                out.push((r.start, end));
            }
        }
        return out;
    }
    let mut next = 1usize;
    for &r in ranges {
        if r.start > len {
            break;
        }
        let end = if r.end == OPEN { len } else { r.end.min(len) };
        if start_gap(next, r.start) {
            out.push((next, r.start - 1));
        }
        next = match end.checked_add(1) {
            Some(n) => n,
            None => break,
        };
        if next > len {
            break;
        }
    }
    if next <= len {
        out.push((next, len));
    }
    out
}

fn start_gap(next: usize, start: usize) -> bool {
    next < start
}

/// Map each character index (1-based) to its raw byte span. In the C locale
/// every byte is its own character. Invalid UTF-8 bytes are kept verbatim and
/// counted one at a time, so no replacement characters are ever emitted.
fn character_spans(content: &[u8], utf8: bool) -> Vec<(usize, usize)> {
    if !utf8 {
        return (0..content.len()).map(|i| (i, i + 1)).collect();
    }
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < content.len() {
        match std::str::from_utf8(&content[pos..]) {
            Ok(text) => {
                for (offset, ch) in text.char_indices() {
                    spans.push((pos + offset, pos + offset + ch.len_utf8()));
                }
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                if valid > 0 {
                    let text = std::str::from_utf8(&content[pos..pos + valid]).unwrap();
                    for (offset, ch) in text.char_indices() {
                        spans.push((pos + offset, pos + offset + ch.len_utf8()));
                    }
                    pos += valid;
                } else {
                    spans.push((pos, pos + 1));
                    pos += 1;
                }
            }
        }
    }
    spans
}

fn write_runs<W: Write>(
    out: &mut W,
    content: &[u8],
    runs: &[(usize, usize)],
    spans: Option<&[(usize, usize)]>,
    separator: Option<&[u8]>,
) -> io::Result<()> {
    for (run_idx, &(start, end)) in runs.iter().enumerate() {
        if run_idx > 0 {
            if let Some(sep) = separator {
                out.write_all(sep)?;
            }
        }
        for index in start..=end {
            let (from, to) = match spans {
                Some(spans) => spans[index - 1],
                None => (index - 1, index),
            };
            out.write_all(&content[from..to])?;
        }
    }
    Ok(())
}

fn find_delim(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let last = haystack.len().checked_sub(needle.len())?;
    (from..=last).find(|&i| haystack[i..].starts_with(needle))
}

fn process<R: BufRead, W: Write>(
    mut reader: R,
    out: &mut W,
    opts: &Options,
    utf8: bool,
) -> io::Result<()> {
    let record_delim = if opts.zero_terminated { 0u8 } else { b'\n' };
    let eol: &[u8] = if opts.zero_terminated { b"\0" } else { b"\n" };
    let mut line: Vec<u8> = Vec::with_capacity(1024);

    loop {
        line.clear();
        let n = reader.read_until(record_delim, &mut line)?;
        if n == 0 {
            break;
        }

        // GNU cut always terminates each output record, including a final
        // input record that had no terminator. A CR is ordinary data.
        let content_len = if line.last() == Some(&record_delim) {
            line.len() - 1
        } else {
            line.len()
        };
        let content = &line[..content_len];

        match &opts.mode {
            CutMode::Bytes(ranges) => {
                let runs = concrete_ranges(ranges, opts.complement, content.len());
                write_runs(out, content, &runs, None, opts.output_delimiter.as_deref())?;
                out.write_all(eol)?;
            }
            CutMode::Chars(ranges) => {
                let spans = character_spans(content, utf8);
                let runs = concrete_ranges(ranges, opts.complement, spans.len());
                write_runs(
                    out,
                    content,
                    &runs,
                    Some(&spans),
                    opts.output_delimiter.as_deref(),
                )?;
                out.write_all(eol)?;
            }
            CutMode::Fields(ranges) => {
                let delim = &opts.delimiter;
                let out_delim = opts.output_delimiter.as_deref().unwrap_or(delim);
                let has_delim = find_delim(content, delim, 0).is_some();
                if !has_delim {
                    if opts.only_delimited {
                        continue;
                    }
                    out.write_all(content)?;
                    out.write_all(eol)?;
                    continue;
                }

                let mut first_out = true;
                let mut field_idx: usize = 1;
                let mut start: usize = 0;
                let mut pos: usize = 0;
                loop {
                    let found = find_delim(content, delim, pos);
                    let end = found.unwrap_or(content.len());
                    if selected(field_idx, ranges, opts.complement) {
                        if !first_out {
                            out.write_all(out_delim)?;
                        }
                        out.write_all(&content[start..end])?;
                        first_out = false;
                    }
                    field_idx += 1;
                    match found {
                        Some(at) => {
                            pos = at + delim.len();
                            start = pos;
                        }
                        None => break,
                    }
                }
                out.write_all(eol)?;
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let utf8 = locale_is_utf8();
    let opts = match parse_args(utf8) {
        Ok(o) => o,
        Err(e) => usage_error(&e),
    };

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    if opts.files.is_empty() {
        let stdin = io::stdin();
        if let Err(e) = process(stdin.lock(), &mut out, &opts, utf8) {
            eprintln!("cut: {}", io_message(&e));
            had_error = true;
        }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                let stdin = io::stdin();
                if let Err(e) = process(stdin.lock(), &mut out, &opts, utf8) {
                    eprintln!("cut: -: {}", io_message(&e));
                    had_error = true;
                }
                continue;
            }
            match File::open(path) {
                Ok(f) => {
                    if let Err(e) = process(BufReader::new(f), &mut out, &opts, utf8) {
                        eprintln!("cut: {}: {}", path.display(), io_message(&e));
                        had_error = true;
                    }
                }
                Err(e) => {
                    eprintln!("cut: {}: {}", path.display(), io_message(&e));
                    had_error = true;
                }
            }
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
