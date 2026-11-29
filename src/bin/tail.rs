// src/bin/tail.rs
use std::collections::VecDeque;
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use sfc::util_num::{self, NumSign};

const VERSION: &str = "tail (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: tail [OPTION]... [FILE]...\n\
Print the last 10 lines of each FILE to standard output.\n\
\n\
  -c, --bytes=[+]NUM   output the last NUM bytes; or use -c +NUM to output starting with byte NUM\n\
  -n, --lines=[+]NUM   output the last NUM lines; or use -n +NUM to output starting with line NUM\n\
  -q, --quiet, --silent   never output headers giving file names\n\
  -v, --verbose        always output headers giving file names\n\
  -z, --zero-terminated   line delimiter is NUL, not newline\n\
  -f, --follow[={NAME|descriptor}]\n\
                          output appended data as the file grows\n\
  -F                      same as --follow=name --retry\n\
  -s, --sleep-interval=N  with -f, sleep for approximately N seconds\n\
                            (default 0.05) between iterations\n\
      --retry             keep trying to open a file even if it is\n\
                            inaccessible when tail starts\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy, PartialEq, Eq)]
enum FollowMode {
    Descriptor,
    Name,
}

/// GNU treats the last of `-q`/`-v` as authoritative, so headers need a
/// tri-state rather than two independent booleans.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderMode {
    Default,
    Never,
    Always,
}

struct Options {
    lines: bool,
    count: usize,
    from_start: bool,
    headers: HeaderMode,
    zero: bool,
    follow: Option<FollowMode>,
    sleep_ms: u64,
    files: Vec<PathBuf>,
}

fn set_count(opts: &mut Options, raw: &str, lines: bool) -> Result<(), String> {
    let kind = if lines { "lines" } else { "bytes" };
    let parsed = util_num::parse_gnu_num(raw)
        .ok_or_else(|| format!("invalid number of {}: '{}'", kind, raw))?;
    opts.count = parsed.magnitude;
    opts.from_start = parsed.sign == NumSign::Plus;
    opts.lines = lines;
    Ok(())
}

fn missing_arg(short: char) -> String {
    format!(
        "option requires an argument -- '{}'\nTry 'tail --help' for more information.",
        short
    )
}

fn missing_long_arg(long: &str) -> String {
    format!(
        "option '--{}' requires an argument\nTry 'tail --help' for more information.",
        long
    )
}

fn parse_sleep(s: &str) -> Result<u64, String> {
    let secs: f64 = s
        .parse()
        .map_err(|_| format!("invalid number of seconds: '{}'", s))?;
    if !secs.is_finite() || secs < 0.0 {
        return Err(format!("invalid number of seconds: '{}'", s));
    }
    Ok((secs * 1000.0).round().max(1.0) as u64)
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        lines: true,
        count: 10,
        from_start: false,
        headers: HeaderMode::Default,
        zero: false,
        follow: None,
        sleep_ms: 50,
        files: Vec::new(),
    };
    let mut args = env::args().skip(1);
    let mut end_of_opts = false;
    while let Some(arg) = args.next() {
        if !end_of_opts
            && arg.starts_with('-')
            && arg.len() > 1
            && arg[1..].chars().all(|c| c.is_ascii_digit())
        {
            set_count(&mut opts, &arg[1..], true)?;
            continue;
        }
        if !end_of_opts
            && arg.starts_with('+')
            && arg.len() > 1
            && arg[1..].chars().all(|c| c.is_ascii_digit())
        {
            set_count(&mut opts, &arg[1..], true)?;
            opts.from_start = true;
            continue;
        }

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
            if arg == "-q" || arg == "--quiet" || arg == "--silent" {
                opts.headers = HeaderMode::Never;
                continue;
            }
            if arg == "-v" || arg == "--verbose" {
                opts.headers = HeaderMode::Always;
                continue;
            }
            if arg == "-z" || arg == "--zero-terminated" {
                opts.zero = true;
                continue;
            }
            if arg == "--retry" {
                continue;
            }
            if arg == "--follow" {
                opts.follow = Some(FollowMode::Descriptor);
                continue;
            }
            if let Some(rest) = arg.strip_prefix("--follow=") {
                match rest {
                    "descriptor" => opts.follow = Some(FollowMode::Descriptor),
                    "name" => opts.follow = Some(FollowMode::Name),
                    _ => {
                        return Err(format!(
                            "invalid argument '{}' for '--follow'\n\
                             Valid arguments are:\n  - 'descriptor'\n  - 'name'\n\
                             Try 'tail --help' for more information.",
                            rest
                        ));
                    }
                }
                continue;
            }
            if arg == "--sleep-interval" || arg.starts_with("--sleep-interval=") {
                let val = if arg == "--sleep-interval" {
                    args.next().ok_or("--sleep-interval requires arg")?
                } else {
                    arg["--sleep-interval=".len()..].to_string()
                };
                opts.sleep_ms = parse_sleep(&val)?;
                continue;
            }

            // Explicit long forms must be recognized before the short-option
            // loop, otherwise `--bytes=3` is reported as `invalid option -- '-'`.
            if arg == "--lines" || arg == "--bytes" {
                let lines = arg == "--lines";
                let val = args
                    .next()
                    .ok_or_else(|| missing_long_arg(if lines { "lines" } else { "bytes" }))?;
                set_count(&mut opts, &val, lines)?;
                continue;
            }
            if let Some(val) = arg.strip_prefix("--lines=") {
                set_count(&mut opts, val, true)?;
                continue;
            }
            if let Some(val) = arg.strip_prefix("--bytes=") {
                set_count(&mut opts, val, false)?;
                continue;
            }

            if let Some(attached) = arg.strip_prefix("-n") {
                let val = if attached.is_empty() {
                    args.next().ok_or_else(|| missing_arg('n'))?
                } else {
                    attached.to_string()
                };
                set_count(&mut opts, &val, true)?;
                continue;
            }
            if let Some(attached) = arg.strip_prefix("-c") {
                let val = if attached.is_empty() {
                    args.next().ok_or_else(|| missing_arg('c'))?
                } else {
                    attached.to_string()
                };
                set_count(&mut opts, &val, false)?;
                continue;
            }
            let chars: Vec<char> = arg.chars().skip(1).collect();
            let mut i = 0;
            while i < chars.len() {
                match chars[i] {
                    'q' => opts.headers = HeaderMode::Never,
                    'v' => opts.headers = HeaderMode::Always,
                    'z' => opts.zero = true,
                    'f' => opts.follow = Some(FollowMode::Descriptor),
                    'F' => opts.follow = Some(FollowMode::Name),
                    's' => {
                        let val = if i + 1 < chars.len() {
                            chars[i + 1..].iter().collect::<String>()
                        } else {
                            args.next().ok_or("-s requires arg")?
                        };
                        opts.sleep_ms = parse_sleep(&val)?;
                        break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", chars[i])),
                }
                i += 1;
            }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }
    Ok(opts)
}

fn tail_lines_stdin<R: Read, W: Write>(
    r: &mut R,
    w: &mut W,
    count: usize,
    from_start: bool,
    delim: u8,
) -> io::Result<()> {
    if from_start {
        let mut line = Vec::new();
        let mut r = BufReader::new(r);
        let mut skipped = 0;
        while skipped + 1 < count {
            line.clear();
            let n = r.read_until(delim, &mut line)?;
            if n == 0 {
                break;
            }
            skipped += 1;
        }
        io::copy(&mut r, w)?;
    } else if count == 0 {
        return Ok(());
    } else {
        let mut buf = VecDeque::new();
        let mut r = BufReader::new(r);
        let mut line = Vec::new();
        loop {
            line.clear();
            let n = r.read_until(delim, &mut line)?;
            if n == 0 {
                break;
            }
            if buf.len() == count {
                buf.pop_front();
            }
            buf.push_back(std::mem::take(&mut line));
        }
        for l in buf {
            w.write_all(&l)?;
        }
    }
    Ok(())
}

fn tail_bytes_stdin<R: Read, W: Write>(
    r: &mut R,
    w: &mut W,
    count: usize,
    from_start: bool,
) -> io::Result<()> {
    if from_start {
        // GNU starts with byte NUM (one-based), so NUM-1 bytes are skipped.
        let mut r = BufReader::new(r);
        let mut buf = [0u8; 64 * 1024];
        let mut skipped = 0;
        let to_skip = count.saturating_sub(1);
        while skipped < to_skip {
            let chunk = std::cmp::min(to_skip - skipped, buf.len());
            let n = r.read(&mut buf[..chunk])?;
            if n == 0 {
                break;
            }
            skipped += n;
        }
        io::copy(&mut r, w)?;
    } else if count == 0 {
        return Ok(());
    } else {
        let mut buf = VecDeque::new();
        let mut tmp = [0u8; 64 * 1024];
        loop {
            let n = r.read(&mut tmp)?;
            if n == 0 {
                break;
            }
            for &b in &tmp[..n] {
                if buf.len() == count {
                    buf.pop_front();
                }
                buf.push_back(b);
            }
        }
        for b in buf {
            w.write_all(&[b])?;
        }
    }
    Ok(())
}

fn tail_file_lines<W: Write>(
    file: &mut File,
    w: &mut W,
    count: usize,
    from_start: bool,
    delim: u8,
) -> io::Result<()> {
    if from_start {
        let mut skipped = 0;
        let mut line = Vec::new();
        let mut r = BufReader::new(file);
        while skipped + 1 < count {
            line.clear();
            let n = r.read_until(delim, &mut line)?;
            if n == 0 {
                break;
            }
            skipped += 1;
        }
        io::copy(&mut r, w)?;
    } else {
        let size = file.metadata()?.len();
        if count == 0 {
            return Ok(());
        }
        if size == 0 {
            return Ok(());
        }

        let mut pos = size;
        let block_size = 8192;
        let mut buf = vec![0u8; block_size];
        let mut newlines_found = 0;

        loop {
            let read_size = std::cmp::min(pos, block_size as u64) as usize;
            if read_size == 0 {
                break;
            }
            pos -= read_size as u64;
            file.seek(SeekFrom::Start(pos))?;
            file.read_exact(&mut buf[..read_size])?;

            for i in (0..read_size).rev() {
                if buf[i] == delim {
                    if newlines_found > 0 || (pos as usize + i) < (size as usize - 1) {
                        newlines_found += 1;
                        if newlines_found == count {
                            let start_pos = pos as usize + i + 1;
                            file.seek(SeekFrom::Start(start_pos as u64))?;
                            io::copy(file, w)?;
                            return Ok(());
                        }
                    }
                }
            }
        }
        file.seek(SeekFrom::Start(0))?;
        io::copy(file, w)?;
    }
    Ok(())
}

fn tail_file_bytes<W: Write>(
    file: &mut File,
    w: &mut W,
    count: usize,
    from_start: bool,
) -> io::Result<()> {
    if from_start {
        let mut skipped = 0;
        let mut buf = [0u8; 64 * 1024];
        let to_skip = count.saturating_sub(1);
        while skipped < to_skip {
            let chunk = std::cmp::min(to_skip - skipped, buf.len());
            let n = file.read(&mut buf[..chunk])?;
            if n == 0 {
                break;
            }
            skipped += n;
        }
        io::copy(file, w)?;
    } else {
        let size = file.metadata()?.len();
        if count == 0 {
            return Ok(());
        }
        let start_pos = size.saturating_sub(count as u64);
        file.seek(SeekFrom::Start(start_pos))?;
        io::copy(file, w)?;
    }
    Ok(())
}

struct FollowState {
    path: PathBuf,
    name: String,
    file: File,
    header: bool,
}

fn follow_files(
    states: &mut [FollowState],
    mode: FollowMode,
    w: &mut impl Write,
    sleep_ms: u64,
    headers_printed: &mut usize,
    multiple: bool,
) -> io::Result<()> {
    // Start following from the end: initial output has already been printed.
    for st in states.iter_mut() {
        let _ = st.file.seek(SeekFrom::End(0));
    }
    let mut last_name: Option<String> = None;
    let mut buf = [0u8; 64 * 1024];
    loop {
        std::thread::sleep(Duration::from_millis(sleep_ms));
        let mut removed = false;
        for st in states.iter_mut() {
            // In name-follow mode (-F / --follow=name), stop when the
            // watched name disappears. Descriptor mode (-f) keeps reading
            // the already-open file even after it is unlinked.
            if mode == FollowMode::Name && !st.path.exists() {
                eprintln!(
                    "tail: '{}' has become inaccessible: No such file or directory",
                    st.name
                );
                removed = true;
                break;
            }
            match st.file.read(&mut buf) {
                Ok(0) => {}
                Ok(n) => {
                    // GNU prints a header when output switches to a
                    // different file; a single -v file keeps only the
                    // header printed with the initial output.
                    if st.header && multiple && last_name.as_deref() != Some(st.name.as_str()) {
                        if *headers_printed > 0 {
                            writeln!(w)?;
                        }
                        writeln!(w, "==> {} <==", st.name)?;
                        *headers_printed += 1;
                        last_name = Some(st.name.clone());
                    }
                    w.write_all(&buf[..n])?;
                    w.flush()?;
                }
                Err(_) => {}
            }
        }
        if removed {
            return Ok(());
        }
    }
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("tail: {}", e);
            return ExitCode::from(1);
        }
    };

    let stdout = io::stdout();
    let mut w = BufWriter::with_capacity(64 * 1024, stdout.lock());
    let mut had_error = false;
    let files = if opts.files.is_empty() {
        vec![PathBuf::from("-")]
    } else {
        opts.files.clone()
    };
    let multiple = files.len() > 1;
    let mut headers_printed = 0usize;
    let delim = if opts.zero { 0 } else { b'\n' };
    let mut follow_states: Vec<FollowState> = Vec::new();
    let mut any_opened = false;

    for path in files.iter() {
        let name = if path == &PathBuf::from("-") {
            "standard input".to_string()
        } else {
            path.display().to_string()
        };

        let mut opened = None;
        if path != &PathBuf::from("-") {
            match File::open(path) {
                Ok(f) => {
                    opened = Some(f);
                    any_opened = true;
                }
                Err(e) => {
                    let msg = e.to_string();
                    let msg = msg.split(" (os error ").next().unwrap_or(&msg);
                    eprintln!("tail: cannot open '{}' for reading: {}", name, msg);
                    had_error = true;
                    continue;
                }
            }
        } else {
            any_opened = true;
        }

        let print_header = match opts.headers {
            HeaderMode::Never => false,
            HeaderMode::Always => true,
            HeaderMode::Default => multiple,
        };
        if print_header {
            if headers_printed > 0 {
                writeln!(w).unwrap();
            }
            writeln!(w, "==> {} <==", name).unwrap();
            headers_printed += 1;
        }

        let res = if path == &PathBuf::from("-") {
            let stdin = io::stdin();
            let mut r = stdin.lock();
            if opts.lines {
                tail_lines_stdin(&mut r, &mut w, opts.count, opts.from_start, delim)
            } else {
                tail_bytes_stdin(&mut r, &mut w, opts.count, opts.from_start)
            }
        } else {
            let f = opened.as_mut().unwrap();
            if opts.lines {
                tail_file_lines(f, &mut w, opts.count, opts.from_start, delim)
            } else {
                tail_file_bytes(f, &mut w, opts.count, opts.from_start)
            }
        };
        if let Err(e) = res {
            eprintln!("tail: error reading '{}': {}", name, e);
            had_error = true;
        }
        if opts.follow.is_some()
            && path != &PathBuf::from("-")
            && !follow_states.iter().any(|st| st.path == *path)
        {
            if let Some(file) = opened {
                follow_states.push(FollowState {
                    path: path.clone(),
                    name,
                    file,
                    header: print_header,
                });
            }
        }
    }

    // GNU only reports "no files remaining" when it was asked to follow the
    // inputs; an ordinary invocation with only missing files just reports the
    // per-file open errors.
    if had_error && !any_opened && opts.follow.is_some() {
        eprintln!("tail: no files remaining");
    }

    // Make sure the initial output is visible before blocking in the poll loop.
    let _ = w.flush();

    if let Some(mode) = opts.follow {
        if !follow_states.is_empty() {
            if let Err(e) = follow_files(
                &mut follow_states,
                mode,
                &mut w,
                opts.sleep_ms,
                &mut headers_printed,
                multiple,
            ) {
                eprintln!("tail: error following: {}", e);
                had_error = true;
            }
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
