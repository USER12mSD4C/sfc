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
    start: usize,
    increment: usize,
    files: Vec<PathBuf>,
}

fn parse_body(s: &str) -> Result<BodyStyle, String> {
    if s == "a" { return Ok(BodyStyle::All); }
    if s == "t" { return Ok(BodyStyle::NonEmpty); }
    if s == "n" { return Ok(BodyStyle::None); }
    if s == "p" { return Ok(BodyStyle::Regex(Vec::new())); }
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
    let mut start = 1usize;
    let mut increment = 1usize;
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
        } else if arg == "-v" || arg == "--starting-number" {
            let val = args.next().ok_or("option requires an argument -- 'v'")?;
            start = val.to_string_lossy().parse().map_err(|_| "invalid starting number")?;
        } else if let Some(rest) = arg.strip_prefix("-v") {
            if rest.is_empty() { return Err("option requires an argument -- 'v'".to_string()); }
            start = rest.parse().map_err(|_| "invalid starting number")?;
        } else if let Some(val) = arg.strip_prefix("--starting-number=") {
            start = val.parse().map_err(|_| "invalid starting number")?;
        } else if arg == "-i" || arg == "--increment" {
            let val = args.next().ok_or("option requires an argument -- 'i'")?;
            increment = val.to_string_lossy().parse().map_err(|_| "invalid increment")?;
        } else if let Some(rest) = arg.strip_prefix("-i") {
            if rest.is_empty() { return Err("option requires an argument -- 'i'".to_string()); }
            increment = rest.parse().map_err(|_| "invalid increment")?;
        } else if let Some(val) = arg.strip_prefix("--increment=") {
            increment = val.parse().map_err(|_| "invalid increment")?;
        } else if arg == "--help" {
            print!("Usage: nl [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("nl (sfc coreutils) 1.6.0");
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
                    'v' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'v'")?.to_string_lossy().to_string() } else { rest };
                        start = val.parse().map_err(|_| "invalid starting number")?;
                    }
                    'i' => {
                        let rest: String = chars.collect();
                        let val = if rest.is_empty() { args.next().ok_or("option requires an argument -- 'i'")?.to_string_lossy().to_string() } else { rest };
                        increment = val.parse().map_err(|_| "invalid increment")?;
                    }
                    'p' => {
                        let rest: String = chars.collect();
                        body = if rest.is_empty() {
                            BodyStyle::Regex(Vec::new())
                        } else {
                            parse_body(&format!("p{}", rest))?
                        };
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    Ok(Options { body, width, sep, format, start, increment, files })
}

#[derive(Clone)]
enum BreAtom {
    Lit(u8),
    Any,
    Class { neg: bool, ranges: Vec<(u8, u8)> },
}

impl BreAtom {
    fn matches(&self, c: u8) -> bool {
        match self {
            BreAtom::Lit(b) => *b == c,
            BreAtom::Any => true,
            BreAtom::Class { neg, ranges } => {
                let hit = ranges.iter().any(|&(lo, hi)| c >= lo && c <= hi);
                if *neg { !hit } else { hit }
            }
        }
    }
}

fn parse_bre(pat: &[u8]) -> (bool, Vec<(BreAtom, bool)>, bool) {
    let mut anchored_start = false;
    let mut atoms: Vec<(BreAtom, bool)> = Vec::new();
    let mut anchored_end = false;
    let mut i = 0usize;
    if pat.first() == Some(&b'^') {
        anchored_start = true;
        i = 1;
    }
    while i < pat.len() {
        let c = pat[i];
        if c == b'$' && i + 1 == pat.len() {
            anchored_end = true;
            break;
        }
        let atom = if c == b'.' {
            i += 1;
            BreAtom::Any
        } else if c == b'[' {
            let start = i + 1;
            let mut end = start;
            while end < pat.len() && pat[end] != b']' { end += 1; }
            if end >= pat.len() {
                i += 1;
                BreAtom::Lit(b'[')
            } else {
                let mut class = &pat[start..end];
                let neg = class.first() == Some(&b'^');
                if neg { class = &class[1..]; }
                let mut ranges = Vec::new();
                let mut j = 0usize;
                while j < class.len() {
                    if j + 2 < class.len() && class[j + 1] == b'-' {
                        ranges.push((class[j], class[j + 2]));
                        j += 3;
                    } else {
                        ranges.push((class[j], class[j]));
                        j += 1;
                    }
                }
                i = end + 1;
                BreAtom::Class { neg, ranges }
            }
        } else if c == b'\\' && i + 1 < pat.len() {
            i += 2;
            BreAtom::Lit(pat[i - 1])
        } else {
            i += 1;
            BreAtom::Lit(c)
        };

        let star = i < pat.len() && pat[i] == b'*';
        if star { i += 1; }
        atoms.push((atom, star));
    }
    (anchored_start, atoms, anchored_end)
}

fn match_atoms(atoms: &[(BreAtom, bool)], idx: usize, line: &[u8], pos: usize) -> bool {
    if idx == atoms.len() { return true; }
    let (atom, star) = &atoms[idx];
    if *star {
        let mut end = pos;
        while end < line.len() && atom.matches(line[end]) { end += 1; }
        for p in (pos..=end).rev() {
            if match_atoms(atoms, idx + 1, line, p) { return true; }
        }
        false
    } else if pos < line.len() && atom.matches(line[pos]) {
        match_atoms(atoms, idx + 1, line, pos + 1)
    } else {
        false
    }
}

fn regex_matches(pat: &[u8], line: &[u8]) -> bool {
    let (anchored_start, atoms, anchored_end) = parse_bre(pat);
    let starts: Box<dyn Iterator<Item = usize>> = if anchored_start {
        Box::new(std::iter::once(0))
    } else {
        Box::new(0..=line.len())
    };
    for start in starts {
        for end in start..=line.len() {
            if anchored_end && end != line.len() { continue; }
            if match_atoms(&atoms, 0, &line[..end], start) { return true; }
        }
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
            *line_num += opts.increment;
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
    let mut line_num: usize = opts.start;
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
