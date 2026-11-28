use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = "tac (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: tac [OPTION]... [FILE]...\n\
Write each FILE to standard output, with lines in reverse order.\n\
\n\
  -b, --before             write the separator before the line instead of after\n\
  -r, --regex              separator is a regular expression\n\
  -s, --separator=STRING   use STRING for line separator\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

fn literal_separator(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' && i + 1 < s.len() {
            i += 1;
            match s[i] {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'a' => out.push(0x07),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'v' => out.push(0x0b),
                b'\\' => out.push(b'\\'),
                b'0'..=b'7' => {
                    let mut value = 0u32;
                    let mut count = 0;
                    while i < s.len() && count < 3 && (b'0'..=b'7').contains(&s[i]) {
                        value = value * 8 + (s[i] - b'0') as u32;
                        i += 1;
                        count += 1;
                    }
                    out.push(value as u8);
                    continue;
                }
                b'x' => {
                    let mut value = 0u32;
                    let mut count = 0;
                    while i < s.len()
                        && count < 2
                        && s[i].is_ascii_hexdigit()
                    {
                        value = value * 16 + (s[i] as char).to_digit(16).unwrap();
                        i += 1;
                        count += 1;
                    }
                    if count > 0 {
                        out.push(value as u8);
                        continue;
                    }
                    out.push(b'x');
                }
                other => {
                    out.push(b'\\');
                    out.push(other);
                }
            }
            i += 1;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

// A deliberately small regex engine: enough for GNU tac's usual separators
// (literals, `.`, character classes and the `*`, `+`, `?` quantifiers).
#[derive(Clone)]
enum Atom {
    Byte(u8),
    Any,
    Class { negated: bool, ranges: Vec<(u8, u8)> },
}

#[derive(Clone)]
struct Token {
    atom: Atom,
    min: usize,
    max: Option<usize>,
}

fn compile_regex(pattern: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < pattern.len() {
        let atom = match pattern[i] {
            b'.' => {
                i += 1;
                Atom::Any
            }
            b'[' => {
                i += 1;
                let negated = i < pattern.len() && pattern[i] == b'^';
                if negated {
                    i += 1;
                }
                let mut ranges = Vec::new();
                while i < pattern.len() && pattern[i] != b']' {
                    let first = if pattern[i] == b'\\' && i + 1 < pattern.len() {
                        i += 1;
                        pattern[i]
                    } else {
                        pattern[i]
                    };
                    i += 1;
                    if i + 1 < pattern.len() && pattern[i] == b'-' && pattern[i + 1] != b']' {
                        i += 1;
                        let last = if pattern[i] == b'\\' && i + 1 < pattern.len() {
                            i += 1;
                            pattern[i]
                        } else {
                            pattern[i]
                        };
                        i += 1;
                        ranges.push((first, last));
                    } else {
                        ranges.push((first, first));
                    }
                }
                if i < pattern.len() {
                    i += 1;
                }
                Atom::Class { negated, ranges }
            }
            b'\\' if i + 1 < pattern.len() => {
                i += 1;
                let c = pattern[i];
                i += 1;
                Atom::Byte(match c {
                    b'n' => b'\n',
                    b't' => b'\t',
                    b'r' => b'\r',
                    other => other,
                })
            }
            c => {
                i += 1;
                Atom::Byte(c)
            }
        };
        let (min, max) = if i < pattern.len() {
            match pattern[i] {
                b'*' => {
                    i += 1;
                    (0, None)
                }
                b'+' => {
                    i += 1;
                    (1, None)
                }
                b'?' => {
                    i += 1;
                    (0, Some(1))
                }
                _ => (1, Some(1)),
            }
        } else {
            (1, Some(1))
        };
        tokens.push(Token { atom, min, max });
    }
    tokens
}

fn atom_matches(atom: &Atom, data: &[u8], pos: usize) -> bool {
    if pos >= data.len() {
        return false;
    }
    let b = data[pos];
    match atom {
        Atom::Byte(c) => b == *c,
        Atom::Any => b != b'\n',
        Atom::Class { negated, ranges } => {
            let found = ranges.iter().any(|&(lo, hi)| b >= lo && b <= hi);
            found != *negated
        }
    }
}

fn match_tokens(tokens: &[Token], data: &[u8], ti: usize, pos: usize) -> Option<usize> {
    if ti == tokens.len() {
        return Some(pos);
    }
    let token = &tokens[ti];
    let mut end = pos;
    while end < data.len() && atom_matches(&token.atom, data, end) {
        end += 1;
    }
    let max_count = match token.max {
        Some(max) => std::cmp::min(max, end - pos),
        None => end - pos,
    };
    if max_count < token.min {
        return None;
    }
    for count in (token.min..=max_count).rev() {
        if let Some(found) = match_tokens(tokens, data, ti + 1, pos + count) {
            return Some(found);
        }
    }
    None
}

fn regex_matches(data: &[u8], pattern: &[u8]) -> Vec<(usize, usize)> {
    let tokens = compile_regex(pattern);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut start = 0;
    while start <= data.len() {
        match match_tokens(&tokens, data, 0, start) {
            Some(end) if end > start => {
                result.push((start, end));
                start = end;
            }
            _ => start += 1,
        }
    }
    result
}

fn literal_matches(data: &[u8], sep: &[u8]) -> Vec<(usize, usize)> {
    let mut result = Vec::new();
    if sep.is_empty() {
        return result;
    }
    let mut start = 0;
    while start + sep.len() <= data.len() {
        if &data[start..start + sep.len()] == sep {
            result.push((start, start + sep.len()));
            start += sep.len();
        } else {
            start += 1;
        }
    }
    result
}

fn reverse_records<W: Write>(
    data: &[u8],
    matches: &[(usize, usize)],
    before: bool,
    out: &mut W,
) -> io::Result<()> {
    let mut records: Vec<&[u8]> = Vec::with_capacity(matches.len() + 1);
    let mut start = 0;
    for &(sep_start, sep_end) in matches {
        let end = if before { sep_start } else { sep_end };
        records.push(&data[start..end]);
        start = if before { sep_start } else { sep_end };
    }
    records.push(&data[start..]);
    for record in records.iter().rev() {
        out.write_all(record)?;
    }
    Ok(())
}

struct Config {
    before: bool,
    regex: bool,
    separator: Vec<u8>,
    files: Vec<OsString>,
}

fn parse_args() -> Result<Config, String> {
    let args: Vec<OsString> = env::args_os().collect();
    let mut before = false;
    let mut regex = false;
    let mut separator = vec![b'\n'];
    let mut files = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].to_string_lossy().into_owned();
        if arg == "--" {
            files.extend(args[i + 1..].iter().cloned());
            break;
        }
        if arg == "--help" {
            println!("{HELP}");
            std::process::exit(0);
        }
        if arg == "--version" {
            println!("{VERSION}");
            std::process::exit(0);
        }
        if arg == "--before" {
            before = true;
        } else if arg == "--regex" {
            regex = true;
        } else if arg == "--separator" || arg == "-s" {
            i += 1;
            if i >= args.len() {
                return Err("option requires an argument -- 'separator'".to_string());
            }
            separator = args[i].as_bytes().to_vec();
        } else if let Some(value) = arg.strip_prefix("--separator=") {
            separator = value.as_bytes().to_vec();
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{arg}'"));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let bytes = arg.as_bytes();
            let mut j = 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'b' => before = true,
                    b'r' => regex = true,
                    b's' => {
                        if j + 1 < bytes.len() {
                            separator = arg[j + 1..].as_bytes().to_vec();
                        } else {
                            i += 1;
                            if i >= args.len() {
                                return Err("option requires an argument -- 's'".to_string());
                            }
                            separator = args[i].as_bytes().to_vec();
                        }
                        break;
                    }
                    other => return Err(format!("invalid option -- '{}'", other as char)),
                }
                j += 1;
            }
        } else {
            files.push(args[i].clone());
        }
        i += 1;
    }
    if !regex {
        separator = literal_separator(&separator);
    }
    Ok(Config {
        before,
        regex,
        separator,
        files,
    })
}

fn process_file<W: Write>(
    config: &Config,
    path: &Path,
    out: &mut W,
) -> io::Result<()> {
    let mut data = Vec::new();
    if path.as_os_str() == "-" {
        io::stdin().lock().read_to_end(&mut data)?;
    } else {
        File::open(path)?.read_to_end(&mut data)?;
    }
    let matches = if config.separator.is_empty() {
        Vec::new()
    } else if config.regex {
        regex_matches(&data, &config.separator)
    } else {
        literal_matches(&data, &config.separator)
    };
    reverse_records(&data, &matches, config.before, out)
}

fn main() -> ExitCode {
    let config = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("tac: {e}");
            return ExitCode::from(1);
        }
    };
    let mut out = io::stdout().lock();
    let files = if config.files.is_empty() {
        vec![OsString::from("-")]
    } else {
        config.files.clone()
    };
    let mut had_error = false;
    for arg in files {
        let path = Path::new(&arg);
        if let Err(e) = process_file(&config, path, &mut out) {
            eprintln!("tac: error reading '{}': {}", path.display(), e);
            had_error = true;
        }
    }
    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
