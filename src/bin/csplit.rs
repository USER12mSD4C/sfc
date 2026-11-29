use sfc::regex::{Mode, Regex};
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
      --suppress-matched      omit the lines matching a pattern\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

const TRY_HELP: &str = "Try 'csplit --help' for more information.";

struct Options {
    prefix: String,
    format: String,
    silent: bool,
    elide_empty: bool,
    keep_files: bool,
    suppress_matched: bool,
    file: PathBuf,
    patterns: Vec<String>,
}

fn option_error(message: &str) -> String {
    format!("{}\n{}", message, TRY_HELP)
}

fn invalid_option(c: char) -> String {
    option_error(&format!("invalid option -- '{}'", c))
}

fn os_error(e: &io::Error) -> String {
    let text = e.to_string();
    text.split(" (os error ").next().unwrap_or(&text).to_string()
}

/// GNU quotes operands with the locale's quote characters: ASCII in the C
/// locale, curly quotes in UTF-8 locales. Options and file names keep ASCII
/// quotes, so only operand quoting goes through this helper.
fn quote(text: &str) -> String {
    let locale = env::var("LC_ALL")
        .ok()
        .or_else(|| env::var("LC_CTYPE").ok())
        .or_else(|| env::var("LANG").ok());
    let utf8 = locale
        .map(|s| {
            let s = s.to_ascii_lowercase();
            s != "c" && s != "posix" && (s.contains("utf") || s.contains("utf8"))
        })
        .unwrap_or(false);
    if utf8 {
        format!("\u{2018}{}\u{2019}", text)
    } else {
        format!("'{}'", text)
    }
}

fn parse_digits(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(n) => Ok(n),
        Err(_) => {
            let digits = value.strip_prefix('-').unwrap_or(value);
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                Err(format!(
                    "invalid number: {}: Value too large for defined data type",
                    quote(value)
                ))
            } else {
                Err(format!("invalid number: {}", quote(value)))
            }
        }
    }
}

/// GNU validates the suffix before writing any output file. Only integer
/// conversions are meaningful for a file counter; the conversion character
/// is reported verbatim for unsupported specifiers.
fn validate_suffix(fmt: &str) -> Result<(), String> {
    let bytes = fmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
            i += 2;
            continue;
        }
        i += 1;
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0') {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
        while i < bytes.len() && matches!(bytes[i], b'h' | b'l' | b'L') {
            i += 1;
        }
        if i >= bytes.len() {
            return Err("missing % conversion specification in suffix".to_string());
        }
        let conv = bytes[i] as char;
        if !matches!(conv, 'd' | 'i' | 'o' | 'u' | 'x' | 'X') {
            return Err(format!("invalid conversion specifier in suffix: {}", conv));
        }
        return Ok(());
    }
    Err("missing % conversion specification in suffix".to_string())
}

fn next_arg(args: &mut impl Iterator<Item = std::ffi::OsString>, short: char) -> Result<String, String> {
    args.next()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| option_error(&format!("option requires an argument -- '{}'", short)))
}

fn parse_args() -> Result<Options, String> {
    let mut prefix = "xx".to_string();
    let mut format: Option<String> = None;
    let mut digits = 2usize;
    let mut silent = false;
    let mut elide_empty = false;
    let mut keep_files = false;
    let mut suppress_matched = false;
    let mut positional: Vec<String> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().into_owned();
        if arg == "--" {
            for a in args.by_ref() {
                positional.push(a.to_string_lossy().into_owned());
            }
            break;
        }
        if let Some(rest) = arg.strip_prefix("--") {
            if rest.is_empty() {
                positional.push(arg);
                continue;
            }
            match rest {
                "help" => {
                    println!("{}", HELP);
                    std::process::exit(0);
                }
                "version" => {
                    println!("{}", VERSION);
                    std::process::exit(0);
                }
                "silent" => silent = true,
                "keep-files" => keep_files = true,
                "elide-empty-files" => elide_empty = true,
                "suppress-matched" => suppress_matched = true,
                "prefix" => {
                    prefix = args
                        .next()
                        .map(|s| s.to_string_lossy().into_owned())
                        .ok_or_else(|| option_error("option requires an argument -- 'prefix'"))?;
                }
                "suffix-format" => {
                    format = Some(
                        args.next()
                            .map(|s| s.to_string_lossy().into_owned())
                            .ok_or_else(|| option_error("option requires an argument -- 'suffix-format'"))?,
                    );
                }
                "digits" => {
                    let value = args
                        .next()
                        .map(|s| s.to_string_lossy().into_owned())
                        .ok_or_else(|| option_error("option requires an argument -- 'digits'"))?;
                    digits = parse_digits(&value)?;
                }
                _ if rest.starts_with("prefix=") => prefix = rest["prefix=".len()..].to_string(),
                _ if rest.starts_with("suffix-format=") => {
                    format = Some(rest["suffix-format=".len()..].to_string());
                }
                _ if rest.starts_with("digits=") => digits = parse_digits(&rest["digits=".len()..])?,
                _ => return Err(option_error(&format!("unrecognized option '--{}'", rest))),
            }
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            let chars: Vec<char> = arg[1..].chars().collect();
            let mut i = 0;
            while i < chars.len() {
                match chars[i] {
                    's' => silent = true,
                    'k' => keep_files = true,
                    'z' => elide_empty = true,
                    'f' | 'b' | 'n' => {
                        let short = chars[i];
                        let value = if i + 1 < chars.len() {
                            chars[i + 1..].iter().collect::<String>()
                        } else {
                            next_arg(&mut args, short)?
                        };
                        match short {
                            'f' => prefix = value,
                            'b' => format = Some(value),
                            'n' => digits = parse_digits(&value)?,
                            _ => unreachable!(),
                        }
                        break;
                    }
                    c => return Err(invalid_option(c)),
                }
                i += 1;
            }
            continue;
        }
        positional.push(arg);
    }

    if positional.is_empty() {
        return Err(option_error("missing operand"));
    }
    if positional.len() < 2 {
        return Err(option_error(&format!(
            "missing operand after {}",
            quote(&positional[0])
        )));
    }
    let fmt = format.unwrap_or_else(|| format!("%0{}d", digits));
    validate_suffix(&fmt)?;
    Ok(Options {
        prefix,
        format: fmt,
        silent,
        elide_empty,
        keep_files,
        suppress_matched,
        file: PathBuf::from(&positional[0]),
        patterns: positional[1..].to_vec(),
    })
}

#[derive(Clone)]
enum Pattern {
    Line(usize),       // absolute 1-based line number
    Relative(isize),   // relative to current split point
    Regex {
        regex: Regex,
        offset: isize,
        skip: bool,
    },
}

impl Pattern {
    fn is_regex(&self) -> bool {
        matches!(self, Pattern::Regex { .. })
    }

    fn is_skip(&self) -> bool {
        matches!(self, Pattern::Regex { skip: true, .. })
    }

    fn range_error(&self, arg: &str, repetition: Option<usize>) -> String {
        let kind = if self.is_regex() {
            "match not found"
        } else {
            "line number out of range"
        };
        match repetition {
            Some(n) => format!("{}: {} on repetition {}", quote(arg), kind, n),
            None => format!("{}: {}", quote(arg), kind),
        }
    }
}

/// Locate the closing `/` or `%`, ignoring escaped occurrences, and keep the
/// optional numeric offset that follows it.
fn split_delimited(arg: &str) -> Option<(u8, &str, &str)> {
    let bytes = arg.as_bytes();
    let open = *bytes.first()?;
    if open != b'/' && open != b'%' {
        return None;
    }
    let mut i = 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == open {
            return Some((open, &arg[1..i], &arg[i + 1..]));
        }
        i += 1;
    }
    None
}

/// The shared BRE parser expects the closing brace of `\{m,n\}` unescaped;
/// translate the conventional `\}` of csplit patterns before compiling.
fn normalize_bre_intervals(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut in_interval = false;
    while i < chars.len() {
        if !in_interval && chars[i] == '\\' && chars.get(i + 1) == Some(&'{') {
            in_interval = true;
            out.push('\\');
            out.push('{');
            i += 2;
        } else if in_interval && chars[i] == '\\' && chars.get(i + 1) == Some(&'}') {
            in_interval = false;
            out.push('}');
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn parse_pattern(arg: &str) -> Result<Pattern, String> {
    if arg.starts_with('{') && arg.ends_with('}') {
        return Err(format!("{}: invalid pattern", quote(arg)));
    }
    if let Some((open, body, rest)) = split_delimited(arg) {
        let offset = if rest.is_empty() {
            0
        } else {
            rest.parse::<isize>()
                .map_err(|_| format!("{}: integer expected after delimiter", quote(arg)))?
        };
        let body = normalize_bre_intervals(body);
        let regex = Regex::new(&body, Mode::Bre)
            .map_err(|_| format!("{}: invalid pattern", quote(arg)))?;
        return Ok(Pattern::Regex {
            regex,
            offset,
            skip: open == b'%',
        });
    }
    if let Ok(n) = arg.parse::<usize>() {
        return Ok(Pattern::Line(n));
    }
    if let Ok(n) = arg.parse::<isize>() {
        return Ok(Pattern::Relative(n));
    }
    Err(format!("{}: invalid pattern", quote(arg)))
}

fn parse_repeat(arg: &str) -> Result<Option<usize>, String> {
    let inner = &arg[1..arg.len() - 1];
    if inner == "*" {
        return Ok(None);
    }
    inner
        .parse::<usize>()
        .map(Some)
        .map_err(|_| {
            format!(
                "{}{}: integer required between '{{' and '}}'",
                quote(&format!("{{{}", inner)),
                "}"
            )
        })
}

/// GNU checks every pattern argument before producing output: a bad repeat
/// suffix or a repeat with nothing to repeat aborts even when an earlier
/// pattern would be out of range for the input.
fn validate_patterns(patterns: &[String]) -> Result<(), String> {
    let mut seen_pattern = false;
    for arg in patterns {
        if arg.starts_with('{') && arg.ends_with('}') {
            if !seen_pattern {
                return Err(format!("{}: invalid pattern", quote(arg)));
            }
            parse_repeat(arg)?;
        } else {
            parse_pattern(arg)?;
            seen_pattern = true;
        }
    }
    Ok(())
}

fn format_name(prefix: &str, fmt: &str, n: usize) -> String {
    let bytes = fmt.as_bytes();
    let mut out = String::from(prefix);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
            out.push('%');
            i += 2;
            continue;
        }
        i += 1;
        let mut zero = false;
        let mut left = false;
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'#' | b'0') {
            if bytes[i] == b'0' {
                zero = true;
            }
            if bytes[i] == b'-' {
                left = true;
            }
            i += 1;
        }
        let mut width = 0usize;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            width = width * 10 + (bytes[i] - b'0') as usize;
            i += 1;
        }
        let mut precision: Option<usize> = None;
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            let mut p = 0usize;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                p = p * 10 + (bytes[i] - b'0') as usize;
                i += 1;
            }
            precision = Some(p);
        }
        while i < bytes.len() && matches!(bytes[i], b'h' | b'l' | b'L') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let conv = bytes[i] as char;
        i += 1;
        let mut digits = match conv {
            'x' => format!("{:x}", n),
            'X' => format!("{:X}", n),
            'o' => format!("{:o}", n),
            _ => n.to_string(),
        };
        if let Some(p) = precision {
            if digits.len() < p {
                digits = format!("{}{}", "0".repeat(p - digits.len()), digits);
            }
        }
        if digits.len() < width {
            let pad = width - digits.len();
            if left {
                digits.push_str(&" ".repeat(pad));
            } else if zero && precision.is_none() {
                digits = format!("{}{}", "0".repeat(pad), digits);
            } else {
                digits = format!("{}{}", " ".repeat(pad), digits);
            }
        }
        out.push_str(&digits);
    }
    out
}

/// Returns `(boundary, matched_line_index)`. The boundary can be shifted by
/// an offset, while the match index is what gets suppressed and where the
/// next search resumes.
fn apply_pattern(
    pat: &Pattern,
    lines: &[Vec<u8>],
    pos: usize,
    search_start: usize,
) -> Option<(usize, usize)> {
    match pat {
        Pattern::Line(n) => {
            let idx = n.checked_sub(1)?;
            if idx < lines.len() {
                Some((idx, idx))
            } else {
                None
            }
        }
        Pattern::Relative(n) => {
            let idx = (pos as isize + *n).max(0) as usize;
            if idx <= lines.len() {
                Some((idx, idx.min(lines.len().saturating_sub(1))))
            } else {
                None
            }
        }
        Pattern::Regex {
            regex,
            offset,
            skip: _,
        } => {
            for (i, line) in lines.iter().enumerate().skip(search_start) {
                let content = if line.last() == Some(&b'\n') {
                    &line[..line.len() - 1]
                } else {
                    line.as_slice()
                };
                let text = String::from_utf8_lossy(content);
                if regex.is_match(&text) {
                    let boundary = (i as isize + *offset).max(0) as usize;
                    if boundary <= lines.len() {
                        return Some((boundary, i));
                    }
                    return None;
                }
            }
            None
        }
    }
}

fn mark_suppressed(suppressed: &mut [bool], match_idx: usize) {
    if let Some(slot) = suppressed.get_mut(match_idx) {
        *slot = true;
    }
}

fn main() {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("csplit: {}", e);
            std::process::exit(1);
        }
    };
    if let Err(e) = validate_patterns(&opts.patterns) {
        eprintln!("csplit: {}", e);
        std::process::exit(1);
    }
    let mut reader: Box<dyn BufRead> = if opts.file.as_os_str() == "-" {
        Box::new(BufReader::new(io::stdin().lock()))
    } else {
        match File::open(&opts.file) {
            Ok(f) => Box::new(BufReader::new(f)),
            Err(e) => {
                eprintln!(
                    "csplit: cannot open '{}' for reading: {}",
                    opts.file.display(),
                    os_error(&e)
                );
                std::process::exit(1);
            }
        }
    };
    let mut lines: Vec<Vec<u8>> = Vec::new();
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => lines.push(line),
            Err(e) => {
                eprintln!("csplit: {}", os_error(&e));
                std::process::exit(1);
            }
        }
    }

    let mut suppressed = vec![false; lines.len()];
    let mut boundaries: Vec<usize> = Vec::new();
    let mut pos = 0usize;
    let mut output_start = 0usize;
    let mut search_start = 0usize;
    let mut emit_final = true;
    let mut last: Option<Pattern> = None;
    let mut last_arg = String::new();
    let mut error: Option<String> = None;
    let mut idx = 0usize;

    while idx < opts.patterns.len() && error.is_none() {
        let arg = &opts.patterns[idx];
        if arg.starts_with('{') && arg.ends_with('}') {
            let Some(prev) = last.clone() else {
                error = Some(format!("'{}': invalid pattern", arg));
                break;
            };
            let count = match parse_repeat(arg) {
                Ok(c) => c,
                Err(e) => {
                    error = Some(e);
                    break;
                }
            };
            let repeated = match prev {
                Pattern::Line(k) => Pattern::Relative(k as isize),
                other => other,
            };
            if count != Some(0) {
                let mut n = 0usize;
                loop {
                    match apply_pattern(&repeated, &lines, pos, search_start) {
                        Some((newpos, match_idx))
                            if newpos <= lines.len() && newpos > pos =>
                        {
                            if opts.suppress_matched {
                                mark_suppressed(&mut suppressed, match_idx);
                            }
                            if repeated.is_skip() {
                                output_start = newpos;
                            } else {
                                boundaries.push(newpos);
                            }
                            pos = newpos;
                            search_start = match_idx.saturating_add(1);
                            n += 1;
                            if count == Some(n) {
                                break;
                            }
                        }
                        _ => {
                            match count {
                                Some(_) => {
                                    error = Some(repeated.range_error(&last_arg, Some(n + 1)));
                                }
                                None if repeated.is_skip() => {
                                    // A skip repeated to exhaustion discards the
                                    // remaining input as well.
                                    output_start = lines.len();
                                    emit_final = false;
                                }
                                None if repeated.is_regex() => {}
                                None => {
                                    error = Some(repeated.range_error(&last_arg, Some(n + 1)));
                                }
                            }
                            break;
                        }
                    }
                }
            }
            idx += 1;
            continue;
        }

        let pat = match parse_pattern(arg) {
            Ok(p) => p,
            Err(e) => {
                error = Some(e);
                break;
            }
        };
        let is_skip = pat.is_skip();
        last = Some(pat.clone());
        last_arg = arg.clone();
        let followed_by_star = opts.patterns.get(idx + 1).map(String::as_str) == Some("{*}");
        match apply_pattern(&pat, &lines, pos, search_start) {
            Some((newpos, match_idx)) => {
                if opts.suppress_matched {
                    mark_suppressed(&mut suppressed, match_idx);
                }
                if is_skip {
                    // %re% discards all lines before the match; the matching
                    // line itself starts the next output file.
                    output_start = newpos;
                    pos = newpos;
                    search_start = match_idx.saturating_add(1);
                } else {
                    if let Pattern::Line(n) = pat {
                        if boundaries.last() == Some(&newpos) && newpos > 0 {
                            eprintln!(
                                "csplit: warning: line number {} is the same as preceding line number",
                                quote(&n.to_string())
                            );
                        }
                    }
                    boundaries.push(newpos);
                    pos = newpos;
                    search_start = if pat.is_regex() {
                        match_idx.saturating_add(1)
                    } else {
                        newpos
                    };
                }
            }
            None => {
                // With {*} an unmatched regex is simply the end of the
                // repetition; numeric patterns still report an error.
                if !followed_by_star || !pat.is_regex() {
                    error = Some(pat.range_error(arg, None));
                } else if is_skip {
                    output_start = lines.len();
                    emit_final = false;
                }
            }
        }
        idx += 1;
    }

    boundaries.retain(|&b| b <= lines.len() && b >= output_start);
    let mut ends = boundaries;
    if emit_final {
        ends.push(lines.len());
    }

    let mut start = output_start;
    let mut file_idx = 0usize;
    let mut created: Vec<String> = Vec::new();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for end in ends {
        let end = end.max(start);
        let mut data = Vec::new();
        for line in &lines[start..end] {
            data.extend_from_slice(line);
        }
        if opts.suppress_matched {
            // Rebuild without suppressed lines so sizes and file bytes agree.
            data.clear();
            for i in start..end {
                if !suppressed[i] {
                    data.extend_from_slice(&lines[i]);
                }
            }
        }
        let size = data.len();
        if !opts.elide_empty || !data.is_empty() {
            let name = format_name(&opts.prefix, &opts.format, file_idx);
            match File::create(Path::new(&name)) {
                Ok(mut f) => {
                    let _ = f.write_all(&data);
                    created.push(name);
                }
                Err(e) => {
                    eprintln!("csplit: {}: {}", name, os_error(&e));
                    std::process::exit(1);
                }
            }
            if !opts.silent {
                let _ = writeln!(stdout, "{}", size);
            }
            file_idx += 1;
        }
        start = end;
    }

    if let Some(msg) = error {
        if !opts.keep_files {
            for name in &created {
                let _ = std::fs::remove_file(name);
            }
        }
        eprintln!("csplit: {}", msg);
        let _ = stdout.flush();
        std::process::exit(1);
    }
    let _ = stdout.flush();
}
