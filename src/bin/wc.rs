// src/bin/wc.rs
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "wc (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: wc [OPTION]... [FILE]...\n\
Print newline, word, and byte counts for each FILE, and a total line if more than one FILE is specified.\n\
\n\
  -c, --bytes            print the byte counts\n\
  -m, --chars            print the character counts\n\
  -l, --lines            print the newline counts\n\
  -L, --max-line-length  print the maximum display width\n\
  -w, --words            print the word counts\n\
      --files0-from=F    read input files from the NUL-terminated list in F\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    bytes: bool,
    chars: bool,
    lines: bool,
    words: bool,
    max_line_len: bool,
    files: Vec<PathBuf>,
    files0_from: Option<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        bytes: false,
        chars: false,
        lines: false,
        words: false,
        max_line_len: false,
        files: Vec::new(),
        files0_from: None,
    };
    let mut args = env::args().skip(1);
    let mut end_of_opts = false;
    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" {
                end_of_opts = true;
                continue;
            }
            if arg == "--help" {
                println!("{}", HELP);
                std::process::exit(0);
            }
            if arg == "--version" {
                println!("{}", VERSION);
                std::process::exit(0);
            }
            if arg == "--files0-from" {
                let value = args.next().ok_or("option requires an argument -- '--files0-from'")?;
                opts.files0_from = Some(PathBuf::from(value));
                continue;
            }
            if let Some(value) = arg.strip_prefix("--files0-from=") {
                opts.files0_from = Some(PathBuf::from(value));
                continue;
            }
            match arg.as_str() {
                "--bytes" => opts.bytes = true,
                "--chars" => opts.chars = true,
                "--lines" => opts.lines = true,
                "--words" => opts.words = true,
                "--max-line-length" => opts.max_line_len = true,
                _ if arg.starts_with("--") => {
                    return Err(format!("unrecognized option '{}'", arg));
                }
                _ => {}
            }
            if arg.starts_with("--") {
                continue;
            }
            for c in arg.chars().skip(1) {
                match c {
                    'c' => opts.bytes = true,
                    'm' => opts.chars = true,
                    'l' => opts.lines = true,
                    'L' => opts.max_line_len = true,
                    'w' => opts.words = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }
    if !opts.bytes && !opts.chars && !opts.lines && !opts.words && !opts.max_line_len {
        opts.lines = true;
        opts.words = true;
        opts.bytes = true;
    }
    Ok(opts)
}

/// Whether a locale name denotes a UTF-8 encoding (e.g. `C.UTF-8`,
/// `en_US.utf8`).
fn locale_is_utf8(value: &str) -> bool {
    value.to_ascii_lowercase().contains("utf")
}

/// Resolve the effective character-classification locale the same way
/// `setlocale(LC_CTYPE, "")` does: `LC_ALL` overrides everything, otherwise
/// `LC_CTYPE` overrides `LANG`.  GNU wc counts Unicode scalar values in a
/// UTF-8 locale and bytes in the C/POSIX locale.
fn uses_utf8_locale() -> bool {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(value) = env::var(key) {
            if !value.is_empty() {
                return locale_is_utf8(&value);
            }
        }
    }
    false
}

/// Count characters in `slice`, carrying an incomplete multibyte sequence
/// over to the next call via `pending`.  Invalid bytes count as one character
/// each, just like GNU wc in a UTF-8 locale.
fn count_chars_stream(slice: &[u8], pending: &mut Vec<u8>) -> usize {
    let mut data = std::mem::take(pending);
    data.extend_from_slice(slice);
    let mut count = 0;
    let mut pos = 0;
    while pos < data.len() {
        match std::str::from_utf8(&data[pos..]) {
            Ok(text) => {
                count += text.chars().count();
                pos = data.len();
            }
            Err(error) => {
                let valid = error.valid_up_to();
                if valid > 0 {
                    count += std::str::from_utf8(&data[pos..pos + valid])
                        .map(|s| s.chars().count())
                        .unwrap_or(valid);
                    pos += valid;
                }
                match error.error_len() {
                    Some(len) => {
                        count += 1;
                        pos += len;
                    }
                    None => {
                        pending.extend_from_slice(&data[pos..]);
                        return count;
                    }
                }
            }
        }
    }
    count
}

struct Stats {
    lines: usize,
    words: usize,
    bytes: usize,
    chars: usize,
    max_line_len: usize,
}

fn process<R: Read>(mut reader: R, opts: &Options) -> io::Result<Stats> {
    let mut stats = Stats {
        lines: 0,
        words: 0,
        bytes: 0,
        chars: 0,
        max_line_len: 0,
    };
    let mut buf = [0u8; 128 * 1024];
    let mut in_word = false;
    let mut current_line_len = 0;
    let mut pending = Vec::new();
    let count_utf8 = opts.chars && uses_utf8_locale();

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let slice = &buf[..n];
        stats.bytes += n;

        if opts.chars {
            if count_utf8 {
                stats.chars += count_chars_stream(slice, &mut pending);
            } else {
                stats.chars += n;
            }
        }

        if opts.lines || opts.max_line_len || opts.words {
            for &b in slice {
                if opts.lines || opts.max_line_len {
                    if b == b'\n' {
                        stats.lines += 1;
                        if opts.max_line_len && current_line_len > stats.max_line_len {
                            stats.max_line_len = current_line_len;
                        }
                        current_line_len = 0;
                    } else if b != b'\r' {
                        current_line_len += 1;
                    }
                }
                if opts.words {
                    if b.is_ascii_whitespace() {
                        in_word = false;
                    } else if !in_word {
                        in_word = true;
                        stats.words += 1;
                    }
                }
            }
        }
    }
    if count_utf8 {
        stats.chars += pending.len();
    }
    if opts.max_line_len && current_line_len > stats.max_line_len {
        stats.max_line_len = current_line_len;
    }
    Ok(stats)
}

fn selected_count(opts: &Options) -> usize {
    let mut n = 0;
    if opts.lines { n += 1; }
    if opts.words { n += 1; }
    if opts.chars { n += 1; }
    if opts.bytes { n += 1; }
    if opts.max_line_len { n += 1; }
    n
}

fn print_stats<W: Write>(
    w: &mut W,
    stats: &Stats,
    name: &str,
    opts: &Options,
    width: usize,
    no_pad: bool,
) -> io::Result<()> {
    let mut parts: Vec<String> = Vec::new();
    let mut first = true;
    let push_num = |parts: &mut Vec<String>, val: usize, width: usize, first: &mut bool, no_pad: bool| {
        if no_pad && *first {
            parts.push(format!("{}", val));
        } else {
            parts.push(format!("{:>width$}", val, width = width));
        }
        *first = false;
    };

    if opts.lines {
        push_num(&mut parts, stats.lines, width, &mut first, no_pad);
    }
    if opts.words {
        push_num(&mut parts, stats.words, width, &mut first, no_pad);
    }
    if opts.chars {
        push_num(&mut parts, stats.chars, width, &mut first, no_pad);
    }
    if opts.bytes {
        push_num(&mut parts, stats.bytes, width, &mut first, no_pad);
    }
    if opts.max_line_len {
        push_num(&mut parts, stats.max_line_len, width, &mut first, no_pad);
    }
    if !name.is_empty() {
        parts.push(name.to_string());
    }
    writeln!(w, "{}", parts.join(" "))
}

fn main() -> ExitCode {
    let mut opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("wc: {}", e);
            return ExitCode::from(1);
        }
    };

    if let Some(list_path) = opts.files0_from.take() {
        let mut data = Vec::new();
        let read_result = if list_path == PathBuf::from("-") {
            io::stdin().lock().read_to_end(&mut data)
        } else {
            File::open(&list_path).and_then(|mut f| f.read_to_end(&mut data))
        };
        if let Err(e) = read_result {
            eprintln!("wc: {}: {}", list_path.display(), e);
            return ExitCode::from(1);
        }
        if !data.ends_with(&[0]) && !data.is_empty() {
            data.push(0);
        }
        opts.files = data
            .split(|&b| b == 0)
            .filter(|part| !part.is_empty())
            .map(|part| PathBuf::from(OsString::from_vec(part.to_vec())))
            .collect();
    }

    let stdout = io::stdout();
    let mut w = BufWriter::with_capacity(64 * 1024, stdout.lock());

    let mut width = 1usize;
    if !opts.files.is_empty() {
        let mut total: u64 = 0;
        for p in &opts.files {
            if let Ok(m) = fs::symlink_metadata(p) {
                if m.is_file() {
                    total = total.saturating_add(m.len());
                }
            }
        }
        if total > 0 {
            width = total.to_string().len().max(1);
        } else {
            width = 1;
        }
        // Ensure minimum width 7 only for the default multi-column no-file case handled elsewhere;
        // for files, width is based on total bytes (GNU behavior).
    }

    let mut total_stats = Stats {
        lines: 0,
        words: 0,
        bytes: 0,
        chars: 0,
        max_line_len: 0,
    };
    let mut had_error = false;
    let single_file_single_count = opts.files.len() == 1 && selected_count(&opts) == 1;

    if opts.files.is_empty() {
        let stdin = io::stdin();
        match process(stdin.lock(), &opts) {
            Ok(stats) => {
                let no_pad = selected_count(&opts) == 1;
                let w0 = if no_pad { 1 } else { 7 };
                let _ = print_stats(&mut w, &stats, "", &opts, w0, no_pad);
            }
            Err(_) => {
                had_error = true;
            }
        }
    } else {
        for path in &opts.files {
            match File::open(path) {
                Ok(f) => match process(f, &opts) {
                    Ok(stats) => {
                        let _ = print_stats(
                            &mut w,
                            &stats,
                            &path.to_string_lossy(),
                            &opts,
                            width,
                            single_file_single_count,
                        );
                        total_stats.lines += stats.lines;
                        total_stats.words += stats.words;
                        total_stats.bytes += stats.bytes;
                        total_stats.chars += stats.chars;
                        if stats.max_line_len > total_stats.max_line_len {
                            total_stats.max_line_len = stats.max_line_len;
                        }
                    }
                    Err(e) => {
                        eprintln!("wc: {}: {}", path.display(), e);
                        had_error = true;
                    }
                },
                Err(e) => {
                    eprintln!("wc: {}: {}", path.display(), e);
                    had_error = true;
                }
            }
        }
        if opts.files.len() > 1 {
            let _ = print_stats(&mut w, &total_stats, "total", &opts, width, false);
        }
    }
    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
