use std::cell::RefCell;
use std::collections::VecDeque;
use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::rc::Rc;

struct Options {
    delimiters: Vec<Vec<u8>>, // each delimiter is a byte sequence (for \n etc)
    serial: bool,
    zero_terminated: bool,
    files: Vec<PathBuf>,
}

enum CliError {
    WithTry(String),
    Plain(String),
}

fn with_try(message: impl Into<String>) -> CliError {
    CliError::WithTry(message.into())
}

fn plain(message: impl Into<String>) -> CliError {
    CliError::Plain(message.into())
}

fn fail(error: CliError) -> ! {
    match error {
        CliError::WithTry(message) => {
            eprintln!("paste: {}", message);
            eprintln!("Try 'paste --help' for more information.");
        }
        CliError::Plain(message) => eprintln!("paste: {}", message),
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

fn io_error(path: &Path, error: &io::Error) {
    eprintln!("paste: {}: {}", path.display(), io_message(error));
}

/// Parse GNU paste's backslash escapes.  A `\0` escape terminates the C-style
/// delimiter list; a trailing unescaped backslash is an error.
fn parse_delims(s: &str) -> Result<Vec<Vec<u8>>, CliError> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if i + 1 >= bytes.len() {
                return Err(plain(
                    "delimiter list ends with an unescaped backslash: \\",
                ));
            }
            let c = bytes[i + 1];
            if c == b'0' {
                break;
            }
            let delimiter = match c {
                b'n' => vec![b'\n'],
                b't' => vec![b'\t'],
                b'\\' => vec![b'\\'],
                b'b' => vec![b'\x08'],
                b'f' => vec![b'\x0c'],
                b'r' => vec![b'\r'],
                b'v' => vec![b'\x0b'],
                _ => vec![c],
            };
            out.push(delimiter);
            i += 2;
        } else {
            out.push(vec![bytes[i]]);
            i += 1;
        }
    }
    if out.is_empty() {
        out.push(Vec::new());
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum LongOption {
    Delimiters,
    Serial,
    ZeroTerminated,
    Help,
    Version,
}

const LONG_OPTIONS: &[(&str, LongOption)] = &[
    ("--delimiters", LongOption::Delimiters),
    ("--serial", LongOption::Serial),
    ("--zero-terminated", LongOption::ZeroTerminated),
    ("--help", LongOption::Help),
    ("--version", LongOption::Version),
];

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

fn apply_long(
    opts: &mut Options,
    original: &str,
    name: &str,
    value: Option<&str>,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<(), CliError> {
    let (canonical, option) = resolve_long(name)
        .ok_or_else(|| with_try(format!("unrecognized option '{}'", original)))?;
    let takes_argument = matches!(option, LongOption::Delimiters);
    if value.is_some() && !takes_argument {
        return Err(with_try(format!(
            "option '{}' doesn't allow an argument",
            canonical
        )));
    }
    match option {
        LongOption::Delimiters => {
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
            opts.delimiters = parse_delims(&argument)?;
        }
        LongOption::Serial => opts.serial = true,
        LongOption::ZeroTerminated => opts.zero_terminated = true,
        LongOption::Help => {
            println!("Usage: paste [OPTION]... [FILE]...");
            process::exit(0);
        }
        LongOption::Version => {
            println!("paste (sfc coreutils) 1.6.0");
            process::exit(0);
        }
    }
    Ok(())
}

fn parse_args() -> Result<Options, CliError> {
    let mut opts = Options {
        delimiters: vec![vec![b'\t']],
        serial: false,
        zero_terminated: false,
        files: Vec::new(),
    };
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() {
                opts.files.push(PathBuf::from(a));
            }
            break;
        } else if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (format!("--{}", name), Some(value)),
                None => (format!("--{}", long), None),
            };
            apply_long(&mut opts, &arg, &name, value, &mut args)?;
        } else if arg == "-d" {
            let value = args
                .next()
                .ok_or_else(|| with_try("option requires an argument -- 'd'"))?;
            opts.delimiters = parse_delims(&value.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-d") {
            if rest.is_empty() {
                return Err(with_try("option requires an argument -- 'd'"));
            }
            opts.delimiters = parse_delims(rest)?;
        } else if arg == "-s" || arg == "-z" {
            if arg == "-s" {
                opts.serial = true;
            } else {
                opts.zero_terminated = true;
            }
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    's' => opts.serial = true,
                    'z' => opts.zero_terminated = true,
                    'd' => {
                        let rest: String = chars.collect();
                        let value = if rest.is_empty() {
                            args.next()
                                .ok_or_else(|| {
                                    with_try("option requires an argument -- 'd'")
                                })?
                                .to_string_lossy()
                                .into_owned()
                        } else {
                            rest
                        };
                        opts.delimiters = parse_delims(&value)?;
                        break;
                    }
                    _ => return Err(with_try(format!("invalid option -- '{}'", c))),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg_os));
        }
    }

    if opts.files.is_empty() {
        opts.files.push(PathBuf::from("-"));
    }

    Ok(opts)
}

fn read_record<R: BufRead>(r: &mut R, delim: u8, buf: &mut Vec<u8>) -> io::Result<usize> {
    buf.clear();
    r.read_until(delim, buf)
}

/// All `-` operands share one stdin stream, so `paste - -` consumes
/// consecutive records from it rather than reopening stdin per operand.
struct SharedLines {
    lines: Rc<RefCell<VecDeque<Vec<u8>>>>,
    current: Vec<u8>,
}

impl Read for SharedLines {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.current.is_empty() {
            match self.lines.borrow_mut().pop_front() {
                Some(line) => self.current = line,
                None => return Ok(0),
            }
        }
        let n = buf.len().min(self.current.len());
        buf[..n].copy_from_slice(&self.current[..n]);
        self.current.drain(..n);
        Ok(n)
    }
}

impl BufRead for SharedLines {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.current.is_empty() {
            match self.lines.borrow_mut().pop_front() {
                Some(line) => self.current = line,
                None => return Ok(&[]),
            }
        }
        Ok(&self.current)
    }

    fn consume(&mut self, amt: usize) {
        self.current.drain(..amt);
    }
}

fn main() {
    let opts = match parse_args() {
        Ok(options) => options,
        Err(error) => fail(error),
    };

    let line_delim: u8 = if opts.zero_terminated { 0 } else { b'\n' };
    let shared_stdin = if opts.files.iter().any(|p| p.as_os_str() == "-") {
        let mut data = Vec::new();
        if let Err(error) = io::stdin().read_to_end(&mut data) {
            io_error(Path::new("-"), &error);
            process::exit(1);
        }
        let mut records = VecDeque::new();
        let mut start = 0;
        for (index, byte) in data.iter().enumerate() {
            if *byte == line_delim {
                records.push_back(data[start..=index].to_vec());
                start = index + 1;
            }
        }
        if start < data.len() {
            records.push_back(data[start..].to_vec());
        }
        Some(Rc::new(RefCell::new(records)))
    } else {
        None
    };
    let stdin_reader = || -> Box<dyn BufRead> {
        match &shared_stdin {
            Some(lines) => Box::new(SharedLines {
                lines: Rc::clone(lines),
                current: Vec::new(),
            }),
            None => Box::new(BufReader::new(io::empty())),
        }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    if opts.serial {
        for path in &opts.files {
            let mut reader: Box<dyn BufRead> = if path.as_os_str() == "-" {
                stdin_reader()
            } else {
                match File::open(path) {
                    Ok(file) => Box::new(BufReader::new(file)),
                    Err(error) => {
                        io_error(path, &error);
                        had_error = true;
                        // A failed operand produces no output line in serial mode.
                        continue;
                    }
                }
            };
            let mut buf = Vec::new();
            let mut delim_idx: usize = 0;
            let mut first = true;
            loop {
                let n = match read_record(&mut reader, line_delim, &mut buf) {
                    Ok(n) => n,
                    Err(error) => {
                        io_error(path, &error);
                        had_error = true;
                        break;
                    }
                };
                if n == 0 {
                    break;
                }
                if buf.last() == Some(&line_delim) {
                    buf.pop();
                    if line_delim == b'\n' && buf.last() == Some(&b'\r') {
                        buf.pop();
                    }
                }
                if !first {
                    let delimiter = &opts.delimiters[delim_idx % opts.delimiters.len()];
                    if let Err(error) = out.write_all(delimiter) {
                        io_error(Path::new("<stdout>"), &error);
                        process::exit(1);
                    }
                    delim_idx += 1;
                }
                if let Err(error) = out.write_all(&buf) {
                    io_error(Path::new("<stdout>"), &error);
                    process::exit(1);
                }
                first = false;
            }
            // GNU emits one record per file operand in serial mode, even when
            // that operand contributed no records.
            if let Err(error) = out.write_all(&[line_delim]) {
                io_error(Path::new("<stdout>"), &error);
                process::exit(1);
            }
        }
    } else {
        let mut readers: Vec<Box<dyn BufRead>> = Vec::with_capacity(opts.files.len());
        for path in &opts.files {
            if path.as_os_str() == "-" {
                readers.push(stdin_reader());
            } else {
                match File::open(path) {
                    Ok(file) => readers.push(Box::new(BufReader::new(file))),
                    Err(error) => {
                        // Parallel paste refuses to emit partial rows when any
                        // operand cannot be opened.
                        io_error(path, &error);
                        process::exit(1);
                    }
                }
            }
        }
        let mut bufs: Vec<Vec<u8>> = vec![Vec::new(); readers.len()];
        let mut eofs: Vec<bool> = vec![false; readers.len()];
        let mut failed: Vec<bool> = vec![false; readers.len()];
        loop {
            let mut any = false;
            for (index, reader) in readers.iter_mut().enumerate() {
                if failed[index] {
                    eofs[index] = true;
                    bufs[index].clear();
                    continue;
                }
                let n = match read_record(reader, line_delim, &mut bufs[index]) {
                    Ok(n) => n,
                    Err(error) => {
                        io_error(&opts.files[index], &error);
                        had_error = true;
                        failed[index] = true;
                        0
                    }
                };
                if n == 0 {
                    eofs[index] = true;
                    bufs[index].clear();
                } else {
                    any = true;
                    if bufs[index].last() == Some(&line_delim) {
                        bufs[index].pop();
                        if line_delim == b'\n' && bufs[index].last() == Some(&b'\r') {
                            bufs[index].pop();
                        }
                    }
                }
            }
            if !any && eofs.iter().all(|&eof| eof) {
                break;
            }
            if !any {
                break;
            }
            for (index, buf) in bufs.iter().enumerate() {
                if let Err(error) = out.write_all(buf) {
                    io_error(Path::new("<stdout>"), &error);
                    process::exit(1);
                }
                if index + 1 < bufs.len() {
                    let delimiter = &opts.delimiters[index % opts.delimiters.len()];
                    if let Err(error) = out.write_all(delimiter) {
                        io_error(Path::new("<stdout>"), &error);
                        process::exit(1);
                    }
                }
            }
            if let Err(error) = out.write_all(&[line_delim]) {
                io_error(Path::new("<stdout>"), &error);
                process::exit(1);
            }
        }
    }

    if had_error {
        // `process::exit` skips destructors, so flush the buffered output.
        let _ = out.flush();
        process::exit(1);
    }
}
