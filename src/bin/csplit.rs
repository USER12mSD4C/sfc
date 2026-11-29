use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

const VERSION: &str = "csplit (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: csplit [OPTION]... FILE PATTERN...\n\
Output pieces of FILE separated by PATTERN(s) to files 'xx00', 'xx01', ...\n\
and output each piece's byte size to standard output.\n\
\n\
  -b, --suffix-format=FORMAT  use sprintf FORMAT instead of %02d\n\
  -f, --prefix=PREFIX         use PREFIX instead of 'xx'\n\
  -n, --digits=DIGITS         use DIGITS instead of 2\n\
  -s, --silent                do not print sizes of files\n\
  -k, --keep-files            do not remove output files on errors\n\
  -z, --elide-empty-files     remove empty output files\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    prefix: String,
    format: String,
    silent: bool,
    elide_empty: bool,
    keep_files: bool,
    file: PathBuf,
    patterns: Vec<String>,
}

fn parse_args() -> Result<Options, String> {
    let mut prefix = "xx".to_string();
    let mut format: Option<String> = None;
    let mut digits = 2usize;
    let mut silent = false;
    let mut elide_empty = false;
    let mut keep_files = false;
    let mut positional: Vec<String> = Vec::new();
    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "--" => { for a in args.by_ref() { positional.push(a.to_string_lossy().to_string()); } break; }
                "--help" => { println!("{}", HELP); std::process::exit(0); }
                "--version" => { println!("{}", VERSION); std::process::exit(0); }
                "-s" | "--silent" => { silent = true; continue; }
                "-k" | "--keep-files" => { keep_files = true; continue; }
                "-z" | "--elide-empty-files" => { elide_empty = true; continue; }
                _ => {}
            }
            let mut val = |long: &str, short: &str| -> Result<String, String> {
                if let Some(v) = arg.strip_prefix(&format!("{}=", long)) { return Ok(v.to_string()); }
                if arg == long || arg == short {
                    let v = args.next().ok_or_else(|| format!("option requires an argument -- '{}'", short))?;
                    return Ok(v.to_string_lossy().to_string());
                }
                if let Some(v) = arg.strip_prefix(short) { if !v.is_empty() { return Ok(v.to_string()); } }
                Err(format!("invalid option -- '{}'", arg))
            };
            if arg.starts_with("--prefix") || arg.starts_with("-f") { prefix = val("--prefix", "-f")?; continue; }
            if arg.starts_with("--suffix-format") || arg.starts_with("-b") { format = Some(val("--suffix-format", "-b")?); continue; }
            if arg.starts_with("--digits") || arg.starts_with("-n") {
                let v = val("--digits", "-n")?;
                digits = v.parse().map_err(|_| format!("invalid number of digits: '{}'", v))?;
                continue;
            }
            return Err(format!("invalid option -- '{}'", arg));
        }
        positional.push(arg);
    }
    if positional.is_empty() { return Err("missing operand".to_string()); }
    if positional.len() < 2 { return Err("missing pattern".to_string()); }
    let file = PathBuf::from(&positional[0]);
    let fmt = format.unwrap_or_else(|| format!("%0{}d", digits));
    Ok(Options { prefix, format: fmt, silent, elide_empty, keep_files, file, patterns: positional[1..].to_vec() })
}

#[derive(Clone)]
enum Pattern {
    Line(usize),       // absolute 1-based line number
    Relative(isize),   // relative to current line
    Regex(Vec<u8>),    // /regex/
    SkipRegex(Vec<u8>),// %regex%
}

#[derive(Clone)]
enum Atom {
    Lit(u8),
    Any,
    Class(Vec<u8>, bool), // chars, negated
    Start,
    End,
}

fn parse_regex(pat: &[u8]) -> Vec<(Atom, u8)> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < pat.len() {
        let atom = match pat[i] {
            b'^' if i == 0 => Atom::Start,
            b'$' if i + 1 == pat.len() => Atom::End,
            b'.' => Atom::Any,
            b'[' => {
                let mut j = i + 1;
                let neg = j < pat.len() && pat[j] == b'^';
                if neg { j += 1; }
                let mut chars = Vec::new();
                while j < pat.len() && pat[j] != b']' {
                    if j + 2 < pat.len() && pat[j + 1] == b'-' && pat[j + 2] != b']' {
                        chars.extend(pat[j]..=pat[j + 2]);
                        j += 3;
                    } else {
                        chars.push(pat[j]);
                        j += 1;
                    }
                }
                if j < pat.len() { i = j + 1; }
                Atom::Class(chars, neg)
            }
            b'\\' if i + 1 < pat.len() => { i += 1; Atom::Lit(pat[i]) }
            c => Atom::Lit(c),
        };
        i += 1;
        let mut quant = 0;
        if i < pat.len() && pat[i] == b'*' { quant = 1; i += 1; }
        else if i < pat.len() && pat[i] == b'+' { quant = 2; i += 1; }
        else if i < pat.len() && pat[i] == b'?' { quant = 3; i += 1; }
        tokens.push((atom, quant));
    }
    tokens
}

fn match_at(tokens: &[(Atom, u8)], ti: usize, text: &[u8], si: usize) -> bool {
    if ti == tokens.len() { return true; }
    let (atom, quant) = &tokens[ti];
    let matches_one = |pos: usize| -> bool {
        if pos >= text.len() { return false; }
        match atom {
            Atom::Lit(c) => text[pos] == *c,
            Atom::Any => true,
            Atom::Class(chars, neg) => chars.contains(&text[pos]) != *neg,
            Atom::Start | Atom::End => false,
        }
    };
    match atom {
        Atom::Start => return si == 0 && match_at(tokens, ti + 1, text, si),
        Atom::End => return si == text.len() && match_at(tokens, ti + 1, text, si),
        _ => {}
    }
    match quant {
        0 => matches_one(si) && match_at(tokens, ti + 1, text, si + 1),
        1 => {
            let mut p = si;
            while p < text.len() && matches_one(p) { p += 1; }
            // greedy with backtracking
            for k in (si..=p).rev() {
                if match_at(tokens, ti + 1, text, k) { return true; }
            }
            false
        }
        2 => {
            let mut p = si;
            while p < text.len() && matches_one(p) { p += 1; }
            if p == si { return false; }
            for k in (si + 1..=p).rev() {
                if match_at(tokens, ti + 1, text, k) { return true; }
            }
            false
        }
        3 => match_at(tokens, ti + 1, text, si) || (matches_one(si) && match_at(tokens, ti + 1, text, si + 1)),
        _ => false,
    }
}

fn regex_match(pat: &[u8], line: &[u8]) -> bool {
    let tokens = parse_regex(pat);
    let mut content = line;
    if content.last() == Some(&b'\n') { content = &content[..content.len() - 1]; }
    if content.last() == Some(&b'\r') { content = &content[..content.len() - 1]; }
    for start in 0..=content.len() {
        if match_at(&tokens, 0, content, start) { return true; }
    }
    false
}

fn parse_pattern(arg: &str) -> Result<Pattern, String> {
    let bytes = arg.as_bytes();
    if bytes.first() == Some(&b'{') && bytes.last() == Some(&b'}') {
        return Err("repeat pattern must follow another pattern".to_string());
    }
    if bytes.len() >= 3 && (bytes[0] == b'/' || bytes[0] == b'%') {
        let close = if bytes[0] == b'/' { b'/' } else { b'%' };
        if let Some(rel) = bytes[1..].iter().position(|&b| b == close) {
            let inner = &bytes[1..1 + rel];
            let rest = &bytes[2 + rel..];
            let offset = if rest.is_empty() { 0 } else {
                let s = String::from_utf8_lossy(rest);
                s.parse::<isize>().map_err(|_| format!("invalid pattern: '{}'", arg))?
            };
            let pat = if bytes[0] == b'/' { Pattern::Regex(inner.to_vec()) } else { Pattern::SkipRegex(inner.to_vec()) };
            return Ok(if offset == 0 { pat } else { Pattern::Relative(offset) }); // offset applied below
        }
    }
    let s = arg.trim();
    if let Ok(n) = s.parse::<usize>() { return Ok(Pattern::Line(n)); }
    if let Ok(n) = s.parse::<isize>() { return Ok(Pattern::Relative(n)); }
    Err(format!("invalid pattern: '{}'", arg))
}

fn format_name(prefix: &str, fmt: &str, n: usize) -> String {
    // minimal printf-like: handle %0Nd and %Nd
    if let Some(pos) = fmt.find('d') {
        let spec = &fmt[..pos];
        let pct = spec.find('%').unwrap_or(spec.len());
        let literal = &spec[..pct];
        let flags = &spec[pct..];
        let mut width = 0usize;
        let mut zero = false;
        for c in flags.chars() {
            if c == '0' { zero = true; }
            if c.is_ascii_digit() { width = width * 10 + c.to_digit(10).unwrap() as usize; }
        }
        let num = format!("{}", n);
        let pad = width.saturating_sub(num.len());
        let mut out = String::from(prefix);
        out.push_str(literal);
        if zero { out.push_str(&"0".repeat(pad)); } else { out.push_str(&" ".repeat(pad)); }
        out.push_str(&num);
        out.push_str(&fmt[pos + 1..]);
        return out;
    }
    format!("{}{}", prefix, n)
}

fn main() {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("csplit: {}", e); std::process::exit(1); }
    };
    let mut reader: Box<dyn BufRead> = if opts.file.as_os_str() == "-" {
        Box::new(BufReader::new(io::stdin().lock()))
    } else {
        match File::open(&opts.file) {
            Ok(f) => Box::new(BufReader::new(f)),
            Err(e) => { eprintln!("csplit: {}: {}", opts.file.display(), e); std::process::exit(1); }
        }
    };
    let mut lines: Vec<Vec<u8>> = Vec::new();
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => lines.push(line),
            Err(e) => { eprintln!("csplit: {}", e); std::process::exit(1); }
        }
    }

    // Expand patterns (including repeats) into a list of boundaries.
    let mut boundaries: Vec<usize> = Vec::new();
    let mut pos = 0usize;
    let mut output_start = 0usize;
    let mut search_start = 0usize;
    let mut last: Option<Pattern> = None;
    let mut last_arg = String::new();
    let mut error: Option<String> = None;
    let mut idx = 0usize;
    while idx < opts.patterns.len() && error.is_none() {
        let arg = &opts.patterns[idx];
        if arg.starts_with('{') && arg.ends_with('}') {
            let inner = &arg[1..arg.len() - 1];
            let Some(prev) = last.clone() else { eprintln!("csplit: repeat pattern has no previous pattern"); std::process::exit(1); };
            let mut count: Option<usize> = None;
            if inner != "*" {
                count = Some(inner.parse().unwrap_or_else(|_| { eprintln!("csplit: invalid repeat count '{}'", inner); std::process::exit(1); }));
            }
            let mut n = 0usize;
            loop {
                // GNU treats an absolute line number as relative to the
                // previous split point when it is repeated.
                let repeated = match &prev {
                    Pattern::Line(k) => Pattern::Relative(*k as isize),
                    other => other.clone(),
                };
                match apply_pattern(&repeated, &lines, pos, search_start) {
                    Some(newpos) if newpos <= lines.len() && newpos > pos => {
                        boundaries.push(newpos);
                        pos = newpos;
                        search_start = if matches!(repeated, Pattern::Regex(_) | Pattern::SkipRegex(_)) { newpos + 1 } else { newpos };
                        n += 1;
                        if let Some(c) = count { if n >= c { break; } }
                        if newpos >= lines.len() { break; }
                    }
                    _ => {
                        if let Some(c) = count {
                            if n < c {
                                let msg = match repeated {
                                    Pattern::Regex(_) | Pattern::SkipRegex(_) => format!("‘{}’: match not found on repetition {}", last_arg, n + 1),
                                    _ => format!("‘{}’: line number out of range on repetition {}", last_arg, n + 1),
                                };
                                error = Some(msg);
                            }
                        }
                        break;
                    }
                }
            }
            idx += 1;
            continue;
        }
        let pat = match parse_pattern(arg) {
            Ok(p) => p,
            Err(e) => { eprintln!("csplit: {}", e); std::process::exit(1); }
        };
        let is_skip = matches!(pat, Pattern::SkipRegex(_));
        last = Some(pat.clone());
        last_arg = arg.clone();
        // GNU treats an unmatched pattern followed by `{*}` as zero
        // repetitions rather than an error: the whole input becomes one
        // output file and csplit exits successfully.
        let followed_by_star = opts.patterns.get(idx + 1).map(|s| s.as_str()) == Some("{*}");
        match apply_pattern(&pat, &lines, pos, search_start) {
            Some(newpos) if newpos <= lines.len() => {
                if is_skip {
                    // Skip patterns discard everything before the match, but
                    // the matching line starts the next output file.
                    output_start = newpos;
                    pos = newpos;
                    search_start = newpos + 1;
                } else {
                    if let Pattern::Line(n) = pat {
                        if boundaries.last() == Some(&newpos) && newpos > 0 {
                            eprintln!("csplit: warning: line number ‘{}’ is the same as preceding line number", n);
                        }
                    }
                    boundaries.push(newpos);
                    pos = newpos;
                    search_start = match pat {
                        Pattern::Regex(_) | Pattern::SkipRegex(_) => newpos + 1,
                        _ => newpos,
                    };
                }
            }
            Some(_) => {
                if !followed_by_star {
                    error = Some(format!("‘{}’: line number out of range", arg));
                }
            }
            None => {
                if !followed_by_star {
                    let msg = match pat {
                        Pattern::Line(_) | Pattern::Relative(_) => format!("‘{}’: line number out of range", arg),
                        _ => format!("‘{}’: match not found", arg),
                    };
                    error = Some(msg);
                }
            }
        }
        idx += 1;
    }
    boundaries.sort_unstable();
    boundaries.retain(|&b| b <= lines.len() && b >= output_start);

    let mut start = output_start;
    let mut file_idx = 0usize;
    let mut created: Vec<String> = Vec::new();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for &end in boundaries.iter().chain(std::iter::once(&lines.len())) {
        let segment = &lines[start..end];
        let size: usize = segment.iter().map(|l| l.len()).sum();
        if !opts.elide_empty || !segment.is_empty() {
            let name = format_name(&opts.prefix, &opts.format, file_idx);
            let path = Path::new(&name);
            match File::create(path) {
                Ok(mut f) => {
                    for line in segment { let _ = f.write_all(line); }
                    created.push(name.clone());
                }
                Err(e) => { eprintln!("csplit: {}: {}", name, e); std::process::exit(1); }
            }
            if !opts.silent { let _ = writeln!(stdout, "{}", size); }
            file_idx += 1;
        }
        start = end;
    }
    if let Some(msg) = error {
        if !opts.keep_files {
            for name in &created { let _ = std::fs::remove_file(name); }
        }
        eprintln!("csplit: {}", msg);
        let _ = stdout.flush();
        std::process::exit(1);
    }
    let _ = stdout.flush();
}

fn apply_pattern(pat: &Pattern, lines: &[Vec<u8>], pos: usize, search_start: usize) -> Option<usize> {
    match pat {
        Pattern::Line(n) => {
            let idx = n.saturating_sub(1);
            if idx <= lines.len() { Some(idx) } else { None }
        }
        Pattern::Relative(n) => {
            let idx = (pos as isize + n).max(0) as usize;
            if idx <= lines.len() { Some(idx) } else { None }
        }
        Pattern::Regex(re) => {
            for (i, line) in lines.iter().enumerate().skip(search_start) {
                if regex_match(re, line) { return Some(i); }
            }
            None
        }
        Pattern::SkipRegex(re) => {
            for (i, line) in lines.iter().enumerate().skip(search_start) {
                if regex_match(re, line) { return Some(i); }
            }
            None
        }
    }
}
