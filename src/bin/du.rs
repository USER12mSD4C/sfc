use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

fn format_size(bytes: u64, human: bool, unit: u64) -> String {
    if !human {
        return (bytes / unit).to_string();
    }
    let mut value = bytes as f64;
    let units = ["", "K", "M", "G", "T", "P", "E"];
    let mut idx = 0;
    while value >= 1024.0 && idx < units.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        return bytes.to_string();
    }
    // GNU rounds human-readable sizes upward, keeping three significant digits.
    let scale = if value < 10.0 { 10.0 } else { 1.0 };
    let rounded = (value * scale).ceil() / scale;
    if value < 10.0 {
        format!("{rounded:.1}{}", units[idx])
    } else {
        format!("{rounded:.0}{}", units[idx])
    }
}

struct Options {
    all: bool,
    summary: bool,
    human: bool,
    max_depth: Option<usize>,
    bytes: bool,
    apparent: bool,
    inodes: bool,
    time: bool,
    null: bool,
    total: bool,
    excludes: Vec<String>,
}

impl Options {
    fn unit(&self) -> u64 {
        if self.bytes { 1 } else { 1024 }
    }
}

struct Printer<'a> {
    out: io::StdoutLock<'a>,
    opts: &'a Options,
}

impl Printer<'_> {
    fn line(&mut self, size: u64, path: &Path, stamp: Option<String>) {
        let value = if self.opts.inodes {
            size.to_string()
        } else if self.opts.apparent && !self.opts.bytes && !self.opts.human {
            ((size + self.opts.unit() - 1) / self.opts.unit()).to_string()
        } else {
            format_size(size, self.opts.human, self.opts.unit())
        };
        if let Some(stamp) = stamp {
            let _ = write!(self.out, "{}\t{}\t{}", value, stamp, path.display());
        } else {
            let _ = write!(self.out, "{}\t{}", value, path.display());
        }
        if self.opts.null {
            let _ = self.out.write_all(&[0]);
        } else {
            let _ = self.out.write_all(b"\n");
        }
    }
}

fn simple_glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut pi = 0;
    let mut ti = 0;
    let mut star: Option<usize> = None;
    let mut retry = 0;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            retry = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            retry += 1;
            ti = retry;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn format_stamp(secs: i64) -> String {
    let raw = secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::localtime_r(&raw, &mut tm);
    }
    let mut buf = [0u8; 32];
    let len = unsafe {
        libc::strftime(
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            b"%Y-%m-%d %H:%M\0".as_ptr() as *const libc::c_char,
            &tm,
        )
    };
    String::from_utf8_lossy(&buf[..len]).into_owned()
}

fn walk(
    path: &Path,
    depth: usize,
    print_dirs: bool,
    seen: &mut HashSet<(u64, u64)>,
    printer: &mut Printer<'_>,
    opts: &Options,
) -> io::Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    let mut total = 0u64;

    if opts.inodes {
        total = if seen.insert((meta.dev(), meta.ino())) { 1 } else { 0 };
    }

    if meta.is_dir() {
        if !opts.apparent && !opts.bytes && !opts.inodes {
            total += meta.blocks() * 512;
        }
        match fs::read_dir(path) {
            Ok(entries) => {
                for entry in entries {
                    let entry = match entry {
                        Ok(e) => e,
                        Err(e) => {
                            eprintln!("du: cannot read directory entry: {}", io_message(&e));
                            continue;
                        }
                    };
                    let child = entry.path();
                    if let Some(name) = child.file_name().and_then(|n| n.to_str()) {
                        if opts.excludes.iter().any(|p| simple_glob(p, name)) {
                            continue;
                        }
                    }
                    let child_size = match walk(&child, depth + 1, print_dirs, seen, printer, opts)
                    {
                        Ok(size) => size,
                        Err(e) => {
                            eprintln!("du: cannot access '{}': {}", child.display(), io_message(&e));
                            continue;
                        }
                    };
                    total += child_size;
                    let within = opts.max_depth.is_none_or(|d| depth + 1 <= d);
                    if opts.all && within && print_dirs && !child.is_dir() {
                        let stamp = opts.time.then(|| {
                            format_stamp(
                                fs::symlink_metadata(&child)
                                    .map(|m| m.mtime())
                                    .unwrap_or(0),
                            )
                        });
                        printer.line(child_size, &child, stamp);
                    }
                }
            }
            Err(e) => {
                eprintln!("du: cannot read directory '{}': {}", path.display(), io_message(&e));
            }
        }
        if print_dirs && opts.max_depth.is_none_or(|d| depth <= d) {
            let stamp = opts.time.then(|| format_stamp(meta.mtime()));
            printer.line(total, path, stamp);
        }
    } else if seen.insert((meta.dev(), meta.ino())) {
        if opts.inodes {
            // Already counted above.
        } else if opts.apparent || opts.bytes {
            total = meta.len();
        } else {
            total = meta.blocks() * 512;
        }
    }
    Ok(total)
}

fn parse_size_arg(s: &str) -> Option<usize> {
    s.parse::<usize>().ok()
}

fn main() -> ExitCode {
    // Rust ignores SIGPIPE at startup; restore the default handler so a
    // downstream `head` terminates us with SIGPIPE like GNU coreutils.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<OsString> = env::args_os().collect();
    let mut targets: Vec<OsString> = Vec::new();
    let mut opts = Options {
        all: false,
        summary: false,
        human: false,
        max_depth: None,
        bytes: false,
        apparent: false,
        inodes: false,
        time: false,
        null: false,
        total: false,
        excludes: Vec::new(),
    };
    let mut only_operands = false;
    let mut i = 1;

    while i < args.len() {
        let arg = args[i].clone();
        let s = arg.to_string_lossy().into_owned();
        i += 1;
        if only_operands || !s.starts_with('-') || s == "-" {
            targets.push(arg);
        } else if s == "--" {
            only_operands = true;
        } else if s == "--help" {
            println!("Usage: du [OPTION]... [FILE]...\n  -a, --all\n  -s, --summarize\n  -h, --human-readable\n  -d, --max-depth=N\n  -x, --one-file-system\n      --help     display this help and exit\n      --version  output version information and exit");
            return ExitCode::SUCCESS;
        } else if s == "--version" {
            println!("du (sfc coreutils) 1.6.0");
            return ExitCode::SUCCESS;
        } else if s == "--all" {
            opts.all = true;
        } else if s == "--summarize" {
            opts.summary = true;
        } else if s == "--human-readable" {
            opts.human = true;
        } else if s == "--bytes" {
            opts.bytes = true;
            opts.apparent = true;
        } else if s == "--apparent-size" {
            opts.apparent = true;
        } else if s == "--inodes" {
            opts.inodes = true;
        } else if s == "--time" {
            opts.time = true;
        } else if s == "--null" {
            opts.null = true;
        } else if s == "--total" {
            opts.total = true;
        } else if let Some(v) = s.strip_prefix("--exclude=") {
            opts.excludes.push(v.to_string());
        } else if s == "--exclude" {
            let value = args.get(i).map(|a| a.to_string_lossy().into_owned());
            i += 1;
            if let Some(value) = value {
                opts.excludes.push(value);
            }
        } else if let Some(v) = s.strip_prefix("--max-depth=") {
            match parse_size_arg(v) {
                Some(d) => opts.max_depth = Some(d),
                None => {
                    eprintln!("du: invalid maximum depth '{v}'");
                    return ExitCode::from(1);
                }
            }
        } else if s == "--max-depth" {
            let value = args.get(i).map(|a| a.to_string_lossy().into_owned());
            i += 1;
            match value.as_deref().and_then(parse_size_arg) {
                Some(d) => opts.max_depth = Some(d),
                None => {
                    eprintln!("du: option '--max-depth' requires a non-negative integer argument");
                    return ExitCode::from(1);
                }
            }
        } else if s.starts_with("--") {
            eprintln!("du: unrecognized option '{s}'");
            return ExitCode::from(1);
        } else {
            let mut chars = s[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    'a' => opts.all = true,
                    's' => opts.summary = true,
                    'h' => opts.human = true,
                    'b' => {
                        opts.bytes = true;
                        opts.apparent = true;
                    }
                    'c' => opts.total = true,
                    '0' => opts.null = true,
                    'd' => {
                        let attached: String = chars.collect();
                        let value = if attached.is_empty() {
                            let v = args.get(i).map(|a| a.to_string_lossy().into_owned());
                            i += 1;
                            v
                        } else {
                            Some(attached)
                        };
                        match value.as_deref().and_then(parse_size_arg) {
                            Some(d) => opts.max_depth = Some(d),
                            None => {
                                eprintln!(
                                    "du: option '--max-depth' requires a non-negative integer argument"
                                );
                                return ExitCode::from(1);
                            }
                        }
                        break;
                    }
                    'x' => {}
                    other => {
                        eprintln!("du: invalid option -- '{other}'");
                        return ExitCode::from(1);
                    }
                }
            }
        }
    }

    if opts.summary && opts.max_depth.is_some() {
        eprintln!(
            "du: warning: summarizing conflicts with --max-depth={}",
            opts.max_depth.unwrap()
        );
        eprintln!("Try 'du --help' for more information.");
        return ExitCode::from(1);
    }
    if targets.is_empty() {
        targets.push(OsString::from("."));
    }

    let stdout = io::stdout();
    let mut printer = Printer {
        out: stdout.lock(),
        opts: &opts,
    };
    let mut failed = false;
    let mut grand_total = 0u64;
    for target in targets {
        let path = PathBuf::from(&target);
        let mut seen = HashSet::new();
        match walk(&path, 0, !opts.summary, &mut seen, &mut printer, &opts) {
            Ok(total) => {
                grand_total += total;
                if opts.summary || !path.is_dir() {
                    let stamp = opts.time.then(|| {
                        format_stamp(
                            fs::symlink_metadata(&path).map(|m| m.mtime()).unwrap_or(0),
                        )
                    });
                    printer.line(total, &path, stamp);
                }
            }
            Err(e) => {
                eprintln!("du: cannot access '{}': {}", path.display(), io_message(&e));
                failed = true;
            }
        }
    }
    if opts.total {
        printer.line(
            grand_total,
            Path::new("total"),
            None,
        );
    }
    let _ = printer.out.flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
