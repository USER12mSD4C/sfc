use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process;

const VERSION: &str = "comm (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: comm [OPTION]... FILE1 FILE2\n\
Compare sorted files FILE1 and FILE2 line by line.\n\
\n\
  -1, --suppress-column-1  suppress column 1 (lines unique to FILE1)\n\
  -2, --suppress-column-2  suppress column 2 (lines unique to FILE2)\n\
  -3, --suppress-column-3  suppress column 3 (lines that appear in both)\n\
      --check-order         check that the input is correctly sorted\n\
      --nocheck-order       do not check that the input is correctly sorted\n\
      --output-delimiter=STRING  use STRING instead of TAB as column delimiter\n\
  -z, --zero-terminated     line delimiter is NUL, not newline\n\
      --total                 print a total line at the end\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    suppress: [bool; 3],
    check_order: bool,
    zero_terminated: bool,
    total: bool,
    output_delimiter: Option<Vec<u8>>,
    files: Vec<PathBuf>,
    /// GNU reads stdin alternately into the two operands when both are `-`,
    /// then reports `comm: -` after producing the comparison output.
    two_dash_stdin: bool,
}

/// Option/operand errors get the usual Try line; the special two-`-` operand
/// error is printed without one, matching GNU.
enum CliError {
    WithTry(String),
}

fn with_try(message: impl Into<String>) -> CliError {
    CliError::WithTry(message.into())
}

fn fail(error: CliError) -> ! {
    match error {
        CliError::WithTry(message) => {
            eprintln!("comm: {}", message);
            eprintln!("Try 'comm --help' for more information.");
        }
    }
    process::exit(1)
}

/// `io::Error::to_string()` appends `(os error N)`; GNU strerror text does not.
fn io_message(error: &io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(index) => text[..index].to_string(),
        None => text,
    }
}

fn io_error(path: &Path, error: &io::Error) -> ! {
    eprintln!("comm: {}: {}", path.display(), io_message(error));
    process::exit(1)
}

#[derive(Clone, Copy)]
enum LongOption {
    CheckOrder,
    NoCheckOrder,
    OutputDelimiter,
    Total,
    ZeroTerminated,
    Suppress1,
    Suppress2,
    Suppress3,
    Help,
    Version,
}

const LONG_OPTIONS: &[(&str, LongOption)] = &[
    ("--check-order", LongOption::CheckOrder),
    ("--nocheck-order", LongOption::NoCheckOrder),
    ("--output-delimiter", LongOption::OutputDelimiter),
    ("--total", LongOption::Total),
    ("--zero-terminated", LongOption::ZeroTerminated),
    ("--suppress-column-1", LongOption::Suppress1),
    ("--suppress-column-2", LongOption::Suppress2),
    ("--suppress-column-3", LongOption::Suppress3),
    ("--help", LongOption::Help),
    ("--version", LongOption::Version),
];

/// Accept an exact long name or a unique abbreviation of one.
fn resolve_long(name: &str) -> Option<(&'static str, LongOption)> {
    if let Some(found) = LONG_OPTIONS.iter().find(|(canonical, _)| *canonical == name) {
        return Some(*found);
    }
    let mut matches = LONG_OPTIONS
        .iter()
        .filter(|(canonical, _)| canonical.starts_with(name));
    let first = *matches.next()?;
    if matches.next().is_some() {
        None
    } else {
        Some(first)
    }
}

fn delimiter_bytes(value: &str) -> Vec<u8> {
    // GNU represents an empty --output-delimiter as a NUL separator rather
    // than omitting the separator entirely.
    if value.is_empty() {
        vec![0]
    } else {
        value.as_bytes().to_vec()
    }
}

fn apply_long(
    opts: &mut Options,
    original: &str,
    name: &str,
    value: Option<&str>,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<(), CliError> {
    let (canonical, option) = resolve_long(name)
        .ok_or_else(|| with_try(format!("unrecognized option '{}'", original)))?;
    let takes_argument = matches!(option, LongOption::OutputDelimiter);
    if value.is_some() && !takes_argument {
        return Err(with_try(format!(
            "option '{}' doesn't allow an argument",
            canonical
        )));
    }
    match option {
        LongOption::CheckOrder => opts.check_order = true,
        LongOption::NoCheckOrder => opts.check_order = false,
        LongOption::Total => opts.total = true,
        LongOption::ZeroTerminated => opts.zero_terminated = true,
        LongOption::Suppress1 => opts.suppress[0] = true,
        LongOption::Suppress2 => opts.suppress[1] = true,
        LongOption::Suppress3 => opts.suppress[2] = true,
        LongOption::OutputDelimiter => {
            let argument = match value {
                Some(value) => value.to_string(),
                None => args
                    .next()
                    .ok_or_else(|| {
                        with_try(format!("option '{}' requires an argument", canonical))
                    })?
                    .to_string_lossy()
                    .into_owned(),
            };
            opts.output_delimiter = Some(delimiter_bytes(&argument));
        }
        LongOption::Help => {
            println!("{}", HELP);
            process::exit(0);
        }
        LongOption::Version => {
            println!("{}", VERSION);
            process::exit(0);
        }
    }
    Ok(())
}

fn parse_args() -> Result<Options, CliError> {
    let mut opts = Options {
        suppress: [false; 3],
        check_order: true,
        zero_terminated: false,
        total: false,
        output_delimiter: None,
        files: Vec::new(),
        two_dash_stdin: false,
    };
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;
    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" {
                end_of_opts = true;
                continue;
            }
            if let Some(long) = arg.strip_prefix("--") {
                let (name, value) = match long.split_once('=') {
                    Some((name, value)) => (format!("--{}", name), Some(value)),
                    None => (format!("--{}", long), None),
                };
                apply_long(&mut opts, &arg, &name, value, &mut args)?;
                continue;
            }
            for c in arg.chars().skip(1) {
                match c {
                    '1' => opts.suppress[0] = true,
                    '2' => opts.suppress[1] = true,
                    '3' => opts.suppress[2] = true,
                    'z' => opts.zero_terminated = true,
                    _ => return Err(with_try(format!("invalid option -- '{}'", c))),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg_os));
        }
    }

    match opts.files.len() {
        0 => return Err(with_try("missing operand")),
        1 => {
            return Err(with_try(format!(
                "missing operand after '{}'",
                opts.files[0].display()
            )))
        }
        2 => {}
        _ => {
            return Err(with_try(format!(
                "extra operand '{}'",
                opts.files[2].display()
            )))
        }
    }
    opts.two_dash_stdin = opts.files.iter().all(|path| path.as_os_str() == "-");
    Ok(opts)
}

fn read_lines(path: &Path, delim: u8) -> io::Result<Vec<Vec<u8>>> {
    let mut reader: Box<dyn BufRead> = if path.as_os_str() == "-" {
        Box::new(BufReader::new(io::stdin().lock()))
    } else {
        Box::new(BufReader::new(File::open(path)?))
    };
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader.read_until(delim, &mut line)?;
        if n == 0 {
            break;
        }
        if line.last() == Some(&delim) {
            line.pop();
        }
        lines.push(line);
    }
    Ok(lines)
}

type Lines = Vec<Vec<u8>>;

/// With two `-` operands GNU alternates stdin records between them.
fn read_interleaved_stdin(delim: u8) -> io::Result<(Lines, Lines)> {
    let mut reader = BufReader::new(io::stdin().lock());
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut to_first = true;
    loop {
        let mut line = Vec::new();
        let n = reader.read_until(delim, &mut line)?;
        if n == 0 {
            break;
        }
        if line.last() == Some(&delim) {
            line.pop();
        }
        if to_first {
            first.push(line);
        } else {
            second.push(line);
        }
        to_first = !to_first;
    }
    Ok((first, second))
}

fn main() {
    let opts = match parse_args() {
        Ok(options) => options,
        Err(error) => fail(error),
    };
    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };
    let (f1, f2) = if opts.two_dash_stdin {
        match read_interleaved_stdin(delim) {
            Ok(lines) => lines,
            Err(error) => io_error(Path::new("-"), &error),
        }
    } else {
        let first = match read_lines(&opts.files[0], delim) {
            Ok(lines) => lines,
            Err(error) => io_error(&opts.files[0], &error),
        };
        let second = match read_lines(&opts.files[1], delim) {
            Ok(lines) => lines,
            Err(error) => io_error(&opts.files[1], &error),
        };
        (first, second)
    };

    let mut disordered = false;
    if opts.check_order {
        for (lines, idx) in [(&f1, 1u8), (&f2, 2u8)] {
            if lines.windows(2).any(|w| w[0] > w[1]) {
                eprintln!("comm: file {} is not in sorted order", idx);
                disordered = true;
            }
        }
    }

    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    let mut counts = [0usize; 3];
    let mut i = 0usize;
    let mut j = 0usize;
    while i < f1.len() && j < f2.len() {
        let ord = f1[i].cmp(&f2[j]);
        let (column, line) = match ord {
            std::cmp::Ordering::Less => (0, &f1[i]),
            std::cmp::Ordering::Greater => (1, &f2[j]),
            std::cmp::Ordering::Equal => (2, &f1[i]),
        };
        counts[column] += 1;
        emit(
            &mut out,
            column,
            line,
            &opts.suppress,
            delim,
            opts.output_delimiter.as_deref(),
        );
        match ord {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    for line in &f1[i..] {
        counts[0] += 1;
        emit(
            &mut out,
            0,
            line,
            &opts.suppress,
            delim,
            opts.output_delimiter.as_deref(),
        );
    }
    for line in &f2[j..] {
        counts[1] += 1;
        emit(
            &mut out,
            1,
            line,
            &opts.suppress,
            delim,
            opts.output_delimiter.as_deref(),
        );
    }

    if opts.total {
        let sep: &[u8] = opts.output_delimiter.as_deref().unwrap_or(b"\t");
        for (idx, count) in counts.iter().enumerate() {
            if idx > 0 {
                let _ = out.write_all(sep);
            }
            let _ = write!(out, "{}", count);
        }
        let _ = out.write_all(sep);
        let _ = out.write_all(b"total");
        let _ = out.write_all(&[delim]);
    }

    let _ = out.flush();
    if disordered {
        eprintln!("comm: input is not in sorted order");
        process::exit(1);
    }
    if opts.two_dash_stdin {
        eprintln!("comm: -");
        process::exit(1);
    }
}

fn emit<W: Write>(
    out: &mut W,
    column: usize,
    line: &[u8],
    suppress: &[bool; 3],
    delim: u8,
    output_delimiter: Option<&[u8]>,
) {
    if suppress[column] {
        return;
    }
    let sep: &[u8] = output_delimiter.unwrap_or(b"\t");
    for &s in &suppress[..column] {
        if !s {
            let _ = out.write_all(sep);
        }
    }
    let _ = out.write_all(line);
    let _ = out.write_all(&[delim]);
}
