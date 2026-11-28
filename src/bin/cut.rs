use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

enum CutMode {
    Fields(Vec<Range>),
    Chars(Vec<Range>),
    Bytes(Vec<Range>),
}

struct Options {
    delimiter: u8,
    output_delimiter: Option<Vec<u8>>,
    mode: CutMode,
    only_delimited: bool,
    complement: bool,
    zero_terminated: bool,
    files: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
struct Range {
    start: usize,       // 1-based, usize::MAX means open
    end: usize,         // 1-based, usize::MAX means open
}

fn parse_fields(s: &str) -> Result<Vec<Range>, String> {
    if s.is_empty() {
        return Err("invalid field value ''".to_string());
    }
    let mut ranges = Vec::new();
    for part in s.split(',') {
        if part.is_empty() {
            return Err(format!("invalid field value '{}'", s));
        }
        let r = if let Some(idx) = part.find('-') {
            let (a, b) = part.split_at(idx);
            let b = &b[1..];
            let start = if a.is_empty() {
                1
            } else {
                a.parse::<usize>().map_err(|_| format!("invalid field value '{}'", s))?
            };
            let end = if b.is_empty() {
                usize::MAX
            } else {
                b.parse::<usize>().map_err(|_| format!("invalid field value '{}'", s))?
            };
            if start == 0 || (end != usize::MAX && end == 0) {
                return Err("fields are numbered from 1".to_string());
            }
            if end != usize::MAX && start > end {
                return Err(format!("invalid decreasing range '{}'", part));
            }
            Range { start, end }
        } else {
            let v = part.parse::<usize>().map_err(|_| format!("invalid field value '{}'", s))?;
            if v == 0 {
                return Err("fields are numbered from 1".to_string());
            }
            Range { start: v, end: v }
        };
        ranges.push(r);
    }
    // normalize: sort by start, merge overlaps
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<Range> = Vec::new();
    for r in ranges {
        if let Some(last) = merged.last_mut() {
            let last_end = last.end;
            let r_end = r.end;
            let contiguous = match (last_end, r_end) {
                (usize::MAX, _) => true,
                (_, usize::MAX) => r.start <= last_end.saturating_add(1),
                (le, _) => r.start <= le.saturating_add(1),
            };
            if contiguous {
                last.end = match (last_end, r_end) {
                    (usize::MAX, _) | (_, usize::MAX) => usize::MAX,
                    (a, b) => a.max(b),
                };
                continue;
            }
        }
        merged.push(r);
    }
    Ok(merged)
}

fn parse_args() -> Result<Options, String> {
    let mut delimiter = b'\t';
    let mut output_delimiter: Option<Vec<u8>> = None;
    let mut mode: Option<CutMode> = None;
    let mut only_delimited = false;
    let mut complement = false;
    let mut zero_terminated = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1).peekable();

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() {
                files.push(PathBuf::from(a));
            }
            break;
        } else if arg == "-d" || arg == "--delimiter" {
            let val = args.next().ok_or("option requires an argument -- 'd'")?;
            let s = val.to_string_lossy();
            let mut it = s.chars();
            let c = it.next().ok_or("delimiter must be a single character")?;
            delimiter = c as u8; // GNU uses first byte/char; simple byte
        } else if let Some(rest) = arg.strip_prefix("-d") {
            if rest.is_empty() { return Err("option requires an argument -- 'd'".to_string()); }
            let mut it = rest.chars();
            delimiter = it.next().unwrap() as u8;
        } else if let Some(val) = arg.strip_prefix("--delimiter=") {
            let mut it = val.chars();
            let c = it.next().ok_or("delimiter must be a single character")?;
            delimiter = c as u8;
        } else if arg == "--output-delimiter" {
            let val = args.next().ok_or("option requires an argument -- 'output-delimiter'")?;
            output_delimiter = Some(val.to_string_lossy().as_bytes().to_vec());
        } else if let Some(val) = arg.strip_prefix("--output-delimiter=") {
            output_delimiter = Some(val.as_bytes().to_vec());
        } else if arg == "-f" || arg == "--fields" {
            let val = args.next().ok_or("option requires an argument -- 'f'")?;
            let s = val.to_string_lossy().to_string();
            mode = Some(CutMode::Fields(parse_fields(&s)?));
        } else if let Some(rest) = arg.strip_prefix("-f") {
            if rest.is_empty() { return Err("option requires an argument -- 'f'".to_string()); }
            mode = Some(CutMode::Fields(parse_fields(rest)?));
        } else if let Some(val) = arg.strip_prefix("--fields=") {
            mode = Some(CutMode::Fields(parse_fields(val)?));
        } else if arg == "-c" || arg == "--characters" {
            let val = args.next().ok_or("option requires an argument -- 'c'")?;
            let s = val.to_string_lossy().to_string();
            mode = Some(CutMode::Chars(parse_fields(&s)?));
        } else if let Some(rest) = arg.strip_prefix("-c") {
            if rest.is_empty() { return Err("option requires an argument -- 'c'".to_string()); }
            mode = Some(CutMode::Chars(parse_fields(rest)?));
        } else if let Some(val) = arg.strip_prefix("--characters=") {
            mode = Some(CutMode::Chars(parse_fields(val)?));
        } else if arg == "-b" || arg == "--bytes" {
            let val = args.next().ok_or("option requires an argument -- 'b'")?;
            let s = val.to_string_lossy().to_string();
            mode = Some(CutMode::Bytes(parse_fields(&s)?));
        } else if let Some(rest) = arg.strip_prefix("-b") {
            if rest.is_empty() { return Err("option requires an argument -- 'b'".to_string()); }
            mode = Some(CutMode::Bytes(parse_fields(rest)?));
        } else if let Some(val) = arg.strip_prefix("--bytes=") {
            mode = Some(CutMode::Bytes(parse_fields(val)?));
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
            // handle combined short flags like -s? none others defined
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    's' => only_delimited = true,
                    'd' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or("option requires an argument -- 'd'")?.to_string_lossy().to_string()
                        } else { rest };
                        let mut it = val.chars();
                        delimiter = it.next().ok_or("delimiter must be a single character")? as u8;
                        break;
                    }
                    'f' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or("option requires an argument -- 'f'")?.to_string_lossy().to_string()
                        } else { rest };
                        mode = Some(CutMode::Fields(parse_fields(&val)?));
                        break;
                    }
                    'c' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or("option requires an argument -- 'c'")?.to_string_lossy().to_string()
                        } else { rest };
                        mode = Some(CutMode::Chars(parse_fields(&val)?));
                        break;
                    }
                    'b' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() {
                            args.next().ok_or("option requires an argument -- 'b'")?.to_string_lossy().to_string()
                        } else { rest };
                        mode = Some(CutMode::Bytes(parse_fields(&val)?));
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

    let mode = mode.ok_or("you must specify a list of bytes, characters, or fields".to_string())?;

    Ok(Options { delimiter, output_delimiter, mode, only_delimited, complement, zero_terminated, files })
}

fn field_selected(field_1based: usize, ranges: &[Range]) -> bool {
    for r in ranges {
        if field_1based < r.start {
            return false;
        }
        let in_range = match r.end {
            usize::MAX => field_1based >= r.start,
            end => field_1based >= r.start && field_1based <= end,
        };
        if in_range { return true; }
        if r.end != usize::MAX && field_1based > r.end {
            continue;
        }
    }
    false
}

fn selected(idx: usize, ranges: &[Range], complement: bool) -> bool {
    field_selected(idx, ranges) ^ complement
}

fn process<R: BufRead, W: Write>(mut reader: R, out: &mut W, opts: &Options) -> io::Result<()> {
    let delim = opts.delimiter;
    let record_delim = if opts.zero_terminated { 0u8 } else { b'\n' };
    let mut line: Vec<u8> = Vec::with_capacity(1024);

    loop {
        line.clear();
        let n = reader.read_until(record_delim, &mut line)?;
        if n == 0 { break; }

        // Determine record ending
        let mut content_len = line.len();
        let mut eol: &[u8] = b"";
        if content_len > 0 && line[content_len - 1] == record_delim {
            content_len -= 1;
            if !opts.zero_terminated && content_len > 0 && line[content_len - 1] == b'\r' {
                content_len -= 1;
                eol = b"\r\n";
            } else if opts.zero_terminated {
                eol = b"\0";
            } else {
                eol = b"\n";
            }
        } else if opts.zero_terminated {
            eol = b"\0";
        }

        let content = &line[..content_len];

        match &opts.mode {
            CutMode::Bytes(ranges) => {
                for (idx, byte) in content.iter().enumerate() {
                    if selected(idx + 1, ranges, opts.complement) {
                        out.write_all(&[*byte])?;
                    }
                }
                out.write_all(eol)?;
            }
            CutMode::Chars(ranges) => {
                let text = String::from_utf8_lossy(content);
                for (idx, ch) in text.chars().enumerate() {
                    if selected(idx + 1, ranges, opts.complement) {
                        let mut buf = [0u8; 4];
                        out.write_all(ch.encode_utf8(&mut buf).as_bytes())?;
                    }
                }
                out.write_all(eol)?;
            }
            CutMode::Fields(ranges) => {
                let default_delim = [delim];
                let out_delim = opts.output_delimiter.as_deref().unwrap_or(&default_delim);
                let has_delim = content.iter().any(|&b| b == delim);
                if !has_delim {
                    if !opts.only_delimited && !opts.complement {
                        out.write_all(content)?;
                        out.write_all(eol)?;
                    } else if opts.complement {
                        out.write_all(content)?;
                        out.write_all(eol)?;
                    }
                    continue;
                }

                // Split into fields and select
                let mut first_out = true;
                let mut field_idx: usize = 1;
                let mut start: usize = 0;
                let mut i: usize = 0;
                while i <= content.len() {
                    let at_delim = i < content.len() && content[i] == delim;
                    let at_end = i == content.len();
                    if at_delim || at_end {
                        if selected(field_idx, ranges, opts.complement) {
                            if !first_out {
                                out.write_all(out_delim)?;
                            }
                            out.write_all(&content[start..i])?;
                            first_out = false;
                        }
                        field_idx += 1;
                        start = i + 1;
                        if at_end { break; }
                    }
                    i += 1;
                }
                out.write_all(eol)?;
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("cut: {}", e);
            return ExitCode::from(1);
        }
    };

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    if opts.files.is_empty() {
        let stdin = io::stdin();
        if let Err(e) = process(stdin.lock(), &mut out, &opts) {
            eprintln!("cut: {}", e);
            had_error = true;
        }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                let stdin = io::stdin();
                if let Err(e) = process(stdin.lock(), &mut out, &opts) {
                    eprintln!("cut: -: {}", e);
                    had_error = true;
                }
                continue;
            }
            match File::open(path) {
                Ok(f) => {
                    if let Err(e) = process(BufReader::new(f), &mut out, &opts) {
                        eprintln!("cut: {}: {}", path.display(), e);
                        had_error = true;
                    }
                }
                Err(e) => {
                    eprintln!("cut: {}: {}", path.display(), e);
                    had_error = true;
                }
            }
        }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
