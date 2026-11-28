use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Clone)]
enum BodyStyle {
    All,
    NonEmpty,
    None,
    Regex(Vec<u8>), // simple substring/regex-lite? GNU uses BRE; implement basic literal/.*? We'll do simple regex-like: treat as literal contains unless looks like regex - but easier: support basic patterns by minimal matcher
}

#[derive(Clone)]
enum NumFormat {
    Ln,
    Rn,
    Rz,
}

struct Options {
    body: BodyStyle,
    width: usize,
    sep: String,
    format: NumFormat,
    files: Vec<PathBuf>,
}

fn parse_body(s: &str) -> Result<BodyStyle, String> {
    if s == "a" { return Ok(BodyStyle::All); }
    if s == "t" { return Ok(BodyStyle::NonEmpty); }
    if s == "n" { return Ok(BodyStyle::None); }
    if let Some(pat) = s.strip_prefix('p') {
        return Ok(BodyStyle::Regex(pat.as_bytes().to_vec()));
    }
    Err(format!("invalid body numbering style: '{}'", s))
}

fn parse_format(s: &str) -> Result<NumFormat, String> {
    match s {
        "ln" => Ok(NumFormat::Ln),
        "rn" => Ok(NumFormat::Rn),
        "rz" => Ok(NumFormat::Rz),
        _ => Err(format!("invalid line numbering format: '{}'", s)),
    }
}

fn parse_args() -> Result<Options, String> {
    let mut body = BodyStyle::NonEmpty;
    let mut width: usize = 6;
    let mut sep = "\t".to_string();
    let mut format = NumFormat::Rn;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-b" || arg == "--body-numbering" {
            let val = args.next().ok_or("option requires an argument -- 'b'")?;
            body = parse_body(&val.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-b") {
            if rest.is_empty() { return Err("option requires an argument -- 'b'".to_string()); }
            body = parse_body(rest)?;
        } else if let Some(val) = arg.strip_prefix("--body-numbering=") {
            body = parse_body(val)?;
        } else if arg == "-w" || arg == "--number-width" {
            let val = args.next().ok_or("option requires an argument -- 'w'")?;
            width = val.to_string_lossy().parse().map_err(|_| "invalid line number field width")?;
        } else if let Some(rest) = arg.strip_prefix("-w") {
            if rest.is_empty() { return Err("option requires an argument -- 'w'".to_string()); }
            width = rest.parse().map_err(|_| "invalid line number field width")?;
        } else if let Some(val) = arg.strip_prefix("--number-width=") {
            width = val.parse().map_err(|_| "invalid line number field width")?;
        } else if arg == "-s" || arg == "--number-separator" {
            let val = args.next().ok_or("option requires an argument -- 's'")?;
            sep = val.to_string_lossy().to_string();
        } else if let Some(rest) = arg.strip_prefix("-s") {
            // -sSEP, sep can be empty? GNU allows it
            sep = rest.to_string();
        } else if let Some(val) = arg.strip_prefix("--number-separator=") {
            sep = val.to_string();
        } else if arg == "-n" || arg == "--number-format" {
            let val = args.next().ok_or("option requires an argument -- 'n'")?;
            format = parse_format(&val.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-n") {
            if rest.is_empty() { return Err("option requires an argument -- 'n'".to_string()); }
            format = parse_format(rest)?;
        } else if let Some(val) = arg.strip_prefix("--number-format=") {
            format = parse_format(val)?;
        } else if arg == "--help" {
            print!("Usage: nl [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("nl (sfc coreutils) 0.1.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars();
            if let Some(c) = chars.next() {
                match c {
                    'b' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'b'")?.to_string_lossy().to_string() } else { rest };
                        body = parse_body(&val)?;
                    }
                    'w' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'w'")?.to_string_lossy().to_string() } else { rest };
                        width = val.parse().map_err(|_| "invalid line number field width")?;
                    }
                    's' => {
                        let rest: String = chars.collect();
                        sep = if rest.is_empty() { args.next().ok_or("option requires an argument -- 's'")?.to_string_lossy().to_string() } else { rest };
                    }
                    'n' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'n'")?.to_string_lossy().to_string() } else { rest };
                        format = parse_format(&val)?;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    Ok(Options { body, width, sep, format, files })
}

fn regex_matches(pat: &[u8], line: &[u8]) -> bool {
    // Minimal matcher for common nl -bpREGEX cases: treat as regex with . * ^ $ [] and literals.
    // Implement a simple backtracking matcher on bytes.
    fn match_here(p: &[u8], l: &[u8]) -> bool {
        if p.is_empty() { return true; }
        if p.len() >= 2 && p[1] == b'*' {
            return match_star(p[0], &p[2..], l);
        }
        if p[0] == b'$' && p.len() == 1 { return l.is_empty(); }
        if !l.is_empty() && (p[0] == b'.' || p[0] == l[0]) {
            return match_here(&p[1..], &l[1..]);
        }
        if p[0] == b'[' {
            if let Some(end) = p.iter().position(|&b| b == b']') {
                if end > 0 {
                    let class = &p[1..end];
                    let neg = class.first() == Some(&b'^');
                    let class = if neg { &class[1..] } else { class };
                    let mut ok = false;
                    let mut i = 0;
                    while i < class.len() {
                        if i + 2 < class.len() && class[i + 1] == b'-' {
                            if !l.is_empty() && l[0] >= class[i] && l[0] <= class[i + 2] { ok = true; }
                            i += 3;
                        } else {
                            if !l.is_empty() && l[0] == class[i] { ok = true; }
                            i += 1;
                        }
                    }
                    if neg { ok = !ok && !l.is_empty(); }
                    if ok { return match_here(&p[end + 1..], &l[1..]); }
                }
            }
        }
        false
    }
    fn match_star(c: u8, p: &[u8], l: &[u8]) -> bool {
        let mut i = 0;
        loop {
            if match_here(p, &l[i..]) { return true; }
            if i < l.len() && (c == b'.' || c == l[i]) { i += 1; } else { break; }
        }
        false
    }

    let p = pat;
    if p.first() == Some(&b'^') {
        return match_here(&p[1..], line);
    }
    for i in 0..=line.len() {
        if match_here(p, &line[i..]) { return true; }
    }
    false
}

fn should_number(style: &BodyStyle, content: &[u8]) -> bool {
    match style {
        BodyStyle::All => true,
        BodyStyle::NonEmpty => !content.is_empty(),
        BodyStyle::None => false,
        BodyStyle::Regex(pat) => regex_matches(pat, content),
    }
}

fn format_number(n: usize, width: usize, fmt: &NumFormat) -> String {
    match fmt {
        NumFormat::Ln => format!("{:<width$}", n, width = width),
        NumFormat::Rn => format!("{:>width$}", n, width = width),
        NumFormat::Rz => format!("{:0>width$}", n, width = width),
    }
}

fn process<R: BufRead, W: Write>(mut reader: R, out: &mut W, opts: &Options, line_num: &mut usize) -> io::Result<()> {
    let mut line: Vec<u8> = Vec::with_capacity(1024);
    let mut empty_prefix = String::new();
    // Number field width plus one (the separator column), without the separator itself.
    for _ in 0..=opts.width { empty_prefix.push(' '); }
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 { break; }
        let mut content_len = line.len();
        let mut eol: &[u8] = b"";
        if content_len > 0 && line[content_len - 1] == b'\n' {
            content_len -= 1;
            if content_len > 0 && line[content_len - 1] == b'\r' {
                content_len -= 1;
                eol = b"\r\n";
            } else { eol = b"\n"; }
        }
        let content = &line[..content_len];
        if should_number(&opts.body, content) {
            let num = format_number(*line_num, opts.width, &opts.format);
            out.write_all(num.as_bytes())?;
            out.write_all(opts.sep.as_bytes())?;
            out.write_all(content)?;
            *line_num += 1;
        } else {
            // GNU nl emits a blank number field, but no separator.
            out.write_all(empty_prefix.as_bytes())?;
            out.write_all(content)?;
        }
        // A final line without a newline is terminated by GNU nl.
        out.write_all(if eol.is_empty() { b"\n" } else { eol })?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("nl: {}", e); return ExitCode::from(1); }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut line_num: usize = 1;
    let mut had_error = false;

    if opts.files.is_empty() {
        if let Err(e) = process(io::stdin().lock(), &mut out, &opts, &mut line_num) {
            eprintln!("nl: {}", e); had_error = true;
        }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = process(io::stdin().lock(), &mut out, &opts, &mut line_num) {
                    eprintln!("nl: -: {}", e); had_error = true;
                }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = process(BufReader::new(f), &mut out, &opts, &mut line_num) { eprintln!("nl: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("nl: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
