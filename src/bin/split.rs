use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Clone, Copy)]
enum NumberMode {
    Size,
    Lines,
    RoundRobin,
}

struct Options {
    lines: Option<usize>,
    bytes: Option<usize>,
    number: Option<(NumberMode, usize)>,
    chunk: Option<usize>,
    suffix_len: usize,
    suffix_start: usize,
    numeric_suffixes: bool,
    additional_suffix: String,
    prefix: String,
    file: Option<PathBuf>,
}

fn parse_size(s: &str) -> Result<usize, String> {
    if s.is_empty() { return Err("invalid size".to_string()); }
    let bytes = s.as_bytes();
    let (num_part, mult) = match bytes.last().copied() {
        Some(b'k') | Some(b'K') => (&s[..s.len()-1], 1024usize),
        Some(b'm') | Some(b'M') => (&s[..s.len()-1], 1024usize * 1024),
        Some(b'g') | Some(b'G') => (&s[..s.len()-1], 1024usize * 1024 * 1024),
        Some(c) if c.is_ascii_digit() => (s, 1usize),
        _ => return Err(format!("invalid number of bytes: '{}'", s)),
    };
    let n: usize = num_part.parse().map_err(|_| format!("invalid size: '{}'", s))?;
    n.checked_mul(mult).ok_or_else(|| format!("size too large: '{}'", s))
}

fn parse_chunk_count(num: &str) -> Result<usize, String> {
    let n: usize = num.parse().map_err(|_| format!("invalid number of chunks: '{}'", num))?;
    if n == 0 { return Err(format!("invalid number of chunks: '{}'", num)); }
    Ok(n)
}

fn parse_number(s: &str) -> Result<(NumberMode, usize, Option<usize>), String> {
    if let Some(rest) = s.strip_prefix("l/") {
        return Ok((NumberMode::Lines, parse_chunk_count(rest)?, None));
    }
    if let Some(rest) = s.strip_prefix("r/") {
        return Ok((NumberMode::RoundRobin, parse_chunk_count(rest)?, None));
    }
    if let Some((k, n)) = s.split_once('/') {
        let n = parse_chunk_count(n)?;
        let k: usize = k.parse().map_err(|_| format!("invalid chunk number: '{}'", k))?;
        if k == 0 || k > n {
            return Err(format!("invalid chunk number: '{}'", k));
        }
        return Ok((NumberMode::Size, n, Some(k - 1)));
    }
    Ok((NumberMode::Size, parse_chunk_count(s)?, None))
}

fn claim_mode(seen: &mut bool) -> Result<(), String> {
    if *seen {
        return Err("cannot split in more than one way".to_string());
    }
    *seen = true;
    Ok(())
}

fn parse_args() -> Result<Options, String> {
    let mut lines: Option<usize> = None;
    let mut bytes: Option<usize> = None;
    let mut number: Option<(NumberMode, usize)> = None;
    let mut chunk: Option<usize> = None;
    let mut mode_seen = false;
    let mut suffix_len: usize = 2;
    let mut suffix_start: usize = 0;
    let mut numeric_suffixes = false;
    let mut additional_suffix = String::new();
    let mut prefix: Option<String> = None;
    let mut file: Option<PathBuf> = None;
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            let rest: Vec<_> = args.by_ref().collect();
            if let Some(f) = rest.get(0) { file = Some(PathBuf::from(f)); }
            if let Some(p) = rest.get(1) { prefix = Some(p.to_string_lossy().to_string()); }
            break;
        } else if arg == "-l" || arg == "--lines" {
            claim_mode(&mut mode_seen)?;
            let val = args.next().ok_or("option requires an argument -- 'l'")?;
            let s = val.to_string_lossy().to_string();
            lines = Some(s.parse().map_err(|_| format!("invalid number of lines: '{}'", s))?);
            bytes = None;
        } else if let Some(rest) = arg.strip_prefix("-l") {
            if rest.is_empty() { return Err("option requires an argument -- 'l'".to_string()); }
            claim_mode(&mut mode_seen)?;
            lines = Some(rest.parse().map_err(|_| format!("invalid number of lines: '{}'", rest))?);
            bytes = None;
        } else if let Some(val) = arg.strip_prefix("--lines=") {
            claim_mode(&mut mode_seen)?;
            lines = Some(val.parse().map_err(|_| format!("invalid number of lines: '{}'", val))?);
            bytes = None;
        } else if arg == "-b" || arg == "--bytes" {
            claim_mode(&mut mode_seen)?;
            let val = args.next().ok_or("option requires an argument -- 'b'")?;
            let s = val.to_string_lossy().to_string();
            bytes = Some(parse_size(&s)?);
            lines = None;
        } else if let Some(rest) = arg.strip_prefix("-b") {
            if rest.is_empty() { return Err("option requires an argument -- 'b'".to_string()); }
            claim_mode(&mut mode_seen)?;
            bytes = Some(parse_size(rest)?);
            lines = None;
        } else if let Some(val) = arg.strip_prefix("--bytes=") {
            claim_mode(&mut mode_seen)?;
            bytes = Some(parse_size(val)?);
            lines = None;
        } else if arg == "-a" || arg == "--suffix-length" {
            let val = args.next().ok_or("option requires an argument -- 'a'")?;
            let s = val.to_string_lossy().to_string();
            suffix_len = s.parse().map_err(|_| format!("invalid suffix length: '{}'", s))?;
        } else if let Some(rest) = arg.strip_prefix("-a") {
            if rest.is_empty() { return Err("option requires an argument -- 'a'".to_string()); }
            suffix_len = rest.parse().map_err(|_| format!("invalid suffix length: '{}'", rest))?;
        } else if let Some(val) = arg.strip_prefix("--suffix-length=") {
            suffix_len = val.parse().map_err(|_| format!("invalid suffix length: '{}'", val))?;
        } else if arg == "-n" || arg == "--number" {
            let val = args.next().ok_or("option requires an argument -- 'n'")?;
            let s = val.to_string_lossy().to_string();
            let (m, n, k) = parse_number(&s)?;
            claim_mode(&mut mode_seen)?;
            number = Some((m, n));
            chunk = k;
            lines = None;
            bytes = None;
        } else if let Some(rest) = arg.strip_prefix("-n") {
            if rest.is_empty() { return Err("option requires an argument -- 'n'".to_string()); }
            let (m, n, k) = parse_number(rest)?;
            claim_mode(&mut mode_seen)?;
            number = Some((m, n));
            chunk = k;
            lines = None;
            bytes = None;
        } else if let Some(val) = arg.strip_prefix("--number=") {
            let (m, n, k) = parse_number(val)?;
            claim_mode(&mut mode_seen)?;
            number = Some((m, n));
            chunk = k;
            lines = None;
            bytes = None;
        } else if let Some(val) = arg.strip_prefix("--additional-suffix=") {
            if val.contains('/') { return Err(format!("invalid suffix '{}', contains directory separator", val)); }
            additional_suffix = val.to_string();
        } else if arg == "--additional-suffix" {
            let val = args.next().ok_or("option requires an argument -- 'additional-suffix'")?;
            let s = val.to_string_lossy().to_string();
            if s.contains('/') { return Err(format!("invalid suffix '{}', contains directory separator", s)); }
            additional_suffix = s;
        } else if arg == "-d" || arg == "--numeric-suffixes" {
            numeric_suffixes = true;
            suffix_start = 0;
        } else if let Some(val) = arg.strip_prefix("--numeric-suffixes=") {
            numeric_suffixes = true;
            suffix_start = val.parse().map_err(|_| format!("invalid start value for numerical suffix: '{}'", val))?;
        } else if arg == "--help" {
            print!(concat!(
                "Usage: split [OPTION]... [FILE [PREFIX]]\n",
                "Output pieces of FILE to PREFIXaa, PREFIXab, ...;\n",
                "default size is 1000 lines, and default PREFIX is 'x'.\n",
                "\n",
                "With no FILE, or when FILE is -, read standard input.\n",
                "\n",
                "  -a, --suffix-length=N       generate suffixes of length N (default 2)\n",
                "      --additional-suffix=SUFFIX  append an additional SUFFIX to file names\n",
                "  -b, --bytes=SIZE            put SIZE bytes per output file\n",
                "  -d                          use numeric suffixes starting at 0, not alphabetic\n",
                "      --numeric-suffixes[=FROM]  same as -d, but allow setting the start value\n",
                "  -l, --lines=NUMBER          put NUMBER lines per output file\n",
                "  -n, --number=CHUNKS         generate CHUNKS output files\n",
                "      --help                  display this help and exit\n",
                "      --version               output version information and exit\n",
            ));
            std::process::exit(0);
        } else if arg == "--version" {
            println!("split (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars();
            if let Some(c) = chars.next() {
                match c {
                    'l' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'l'")?.to_string_lossy().to_string() } else { rest };
                        lines = Some(val.parse().map_err(|_| format!("invalid number of lines: '{}'", val))?); bytes = None;
                    }
                    'b' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'b'")?.to_string_lossy().to_string() } else { rest };
                        bytes = Some(parse_size(&val)?); lines = None;
                    }
                    'a' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'a'")?.to_string_lossy().to_string() } else { rest };
                        suffix_len = val.parse().map_err(|_| format!("invalid suffix length: '{}'", val))?;
                    }
                    'd' => {
                        numeric_suffixes = true;
                        suffix_start = 0;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            if file.is_none() {
                file = Some(PathBuf::from(arg_os));
            } else if prefix.is_none() {
                prefix = Some(arg_os.to_string_lossy().to_string());
            } else {
                return Err(format!("extra operand '{}'", arg_os.to_string_lossy()));
            }
        }
    }

    if lines == Some(0) { return Err("invalid number of lines: '0'".to_string()); }
    if bytes == Some(0) { return Err("invalid number of bytes: '0'".to_string()); }
    if lines.is_none() && bytes.is_none() && number.is_none() {
        lines = Some(1000);
    }

    Ok(Options {
        lines,
        bytes,
        number,
        chunk,
        suffix_len,
        suffix_start,
        numeric_suffixes,
        additional_suffix,
        prefix: prefix.unwrap_or_else(|| "x".to_string()),
        file,
    })
}

fn make_suffix(mut num: usize, len: usize) -> String {
    let mut chars: Vec<char> = Vec::with_capacity(len);
    for _ in 0..len {
        let c = ((num % 26) as u8 + b'a') as char;
        chars.push(c);
        num /= 26;
    }
    chars.reverse();
    chars.into_iter().collect()
}

fn next_name(opts: &Options, suffix_num: usize) -> io::Result<String> {
    let value = match opts.suffix_start.checked_add(suffix_num) {
        Some(v) => v,
        None => return Err(io::Error::new(io::ErrorKind::Other, "output file suffixes exhausted")),
    };
    let base: usize = if opts.numeric_suffixes { 10 } else { 26 };
    let max = base.saturating_pow(opts.suffix_len as u32);
    if value >= max {
        return Err(io::Error::new(io::ErrorKind::Other, "output file suffixes exhausted"));
    }
    let suffix = if opts.numeric_suffixes {
        format!("{:0width$}", value, width = opts.suffix_len)
    } else {
        make_suffix(value, opts.suffix_len)
    };
    Ok(format!("{}{}{}", opts.prefix, suffix, opts.additional_suffix))
}

fn next_writer(opts: &Options, suffix_num: usize) -> io::Result<File> {
    File::create(next_name(opts, suffix_num)?)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("split: {}", e); return ExitCode::from(1); }
    };

    let mut reader: Box<dyn Read> = match &opts.file {
        None => Box::new(io::stdin()),
        Some(p) if p.as_os_str() == "-" => Box::new(io::stdin()),
        Some(p) => match File::open(p) {
            Ok(f) => Box::new(f),
            Err(e) => {
                eprintln!("split: {}: {}", p.display(), e);
                return ExitCode::from(1);
            }
        },
    };

    let mut suffix_num: usize = 0;
    let mut had_error = false;

    if let Some((mode, n_chunks)) = opts.number {
        if let NumberMode::Size = mode {
            let mut data: Vec<u8> = Vec::new();
            if let Err(e) = reader.read_to_end(&mut data) {
                eprintln!("split: {}", e);
                return ExitCode::from(1);
            }
            let total = data.len();
            let base = total / n_chunks;
            let extra = total % n_chunks;
            match opts.chunk {
                Some(k) => {
                    let start = k * base + std::cmp::min(k, extra);
                    let take = base + if k < extra { 1 } else { 0 };
                    let mut out = io::stdout();
                    if let Err(e) = out.write_all(&data[start..start + take]) {
                        eprintln!("split: {}", e);
                        return ExitCode::from(1);
                    }
                    let _ = out.flush();
                }
                None => {
                    let mut pos = 0usize;
                    for i in 0..n_chunks {
                        let take = base + if i < extra { 1 } else { 0 };
                        let mut f = match next_writer(&opts, i) {
                            Ok(f) => f,
                            Err(e) => { eprintln!("split: {}", e); return ExitCode::from(1); }
                        };
                        if let Err(e) = f.write_all(&data[pos..pos + take]) {
                            eprintln!("split: {}", e);
                            return ExitCode::from(1);
                        }
                        pos += take;
                    }
                }
            }
            return ExitCode::from(0);
        }
    }

    if let Some((mode, n_chunks)) = opts.number {
        let mut buf_reader = BufReader::new(reader);
        let mut lines: Vec<Vec<u8>> = Vec::new();
        loop {
            let mut line: Vec<u8> = Vec::new();
            let n = match buf_reader.read_until(b'\n', &mut line) { Ok(n) => n, Err(e) => { eprintln!("split: {}", e); had_error = true; break; } };
            if n == 0 { break; }
            lines.push(line);
        }
        let mut writers: Vec<Option<File>> = Vec::with_capacity(n_chunks);
        for i in 0..n_chunks {
            match next_writer(&opts, i) { Ok(f) => writers.push(Some(f)), Err(e) => { eprintln!("split: {}", e); return ExitCode::from(1); } }
        }
        match mode {
            NumberMode::RoundRobin => {
                for (i, line) in lines.iter().enumerate() {
                    let idx = i % n_chunks;
                    if let Err(e) = writers[idx].as_mut().unwrap().write_all(line) { eprintln!("split: {}", e); return ExitCode::from(1); }
                }
            }
            NumberMode::Lines => {
                let total = lines.len();
                let base = total / n_chunks;
                let extra = total % n_chunks;
                let mut cursor = 0usize;
                for i in 0..n_chunks {
                    let take = base + if i < extra { 1 } else { 0 };
                    for _ in 0..take {
                        if cursor >= total { break; }
                        if let Err(e) = writers[i].as_mut().unwrap().write_all(&lines[cursor]) { eprintln!("split: {}", e); return ExitCode::from(1); }
                        cursor += 1;
                    }
                }
            }
            NumberMode::Size => {}
        }
    } else if let Some(bytes_limit) = opts.bytes {
        let mut buf = vec![0u8; 64 * 1024];
        let mut current_file_bytes: usize = 0;
        let mut current_writer: Option<File> = None;
        let mut r = reader;
        loop {
            let n = match r.read(&mut buf) { Ok(n) => n, Err(e) => { eprintln!("split: {}", e); had_error = true; break; } };
            if n == 0 { break; }
            let mut offset = 0;
            while offset < n {
                if current_writer.is_none() {
                    match next_writer(&opts, suffix_num) {
                        Ok(f) => { current_writer = Some(f); suffix_num += 1; current_file_bytes = 0; }
                        Err(e) => { eprintln!("split: {}", e); return ExitCode::from(1); }
                    }
                }
                let remaining_in_file = bytes_limit.saturating_sub(current_file_bytes);
                if remaining_in_file == 0 { current_writer = None; continue; }
                let to_write = std::cmp::min(n - offset, remaining_in_file);
                if let Err(e) = current_writer.as_mut().unwrap().write_all(&buf[offset..offset + to_write]) {
                    eprintln!("split: {}", e); return ExitCode::from(1);
                }
                offset += to_write;
                current_file_bytes += to_write;
                if current_file_bytes >= bytes_limit { current_writer = None; }
            }
        }
    } else if let Some(lines_limit) = opts.lines {
        let mut buf_reader = BufReader::new(reader);
        let mut line: Vec<u8> = Vec::new();
        let mut current_file_lines: usize = 0;
        let mut current_writer: Option<File> = None;
        loop {
            line.clear();
            let n = match buf_reader.read_until(b'\n', &mut line) { Ok(n) => n, Err(e) => { eprintln!("split: {}", e); had_error = true; break; } };
            if n == 0 { break; }
            if current_writer.is_none() {
                match next_writer(&opts, suffix_num) {
                    Ok(f) => { current_writer = Some(f); suffix_num += 1; current_file_lines = 0; }
                    Err(e) => { eprintln!("split: {}", e); return ExitCode::from(1); }
                }
            }
            if let Err(e) = current_writer.as_mut().unwrap().write_all(&line) { eprintln!("split: {}", e); return ExitCode::from(1); }
            current_file_lines += 1;
            if current_file_lines >= lines_limit { current_writer = None; }
        }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
