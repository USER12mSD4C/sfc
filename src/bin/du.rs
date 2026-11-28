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

// -L follows symlinks everywhere, including operands and directory entries.
fn stat_path(path: &Path, opts: &Options) -> io::Result<fs::Metadata> {
    if opts.dereference {
        fs::metadata(path)
    } else {
        fs::symlink_metadata(path)
    }
}

fn ceil_div(bytes: u64, unit: u64) -> u64 {
    bytes / unit + u64::from(bytes % unit != 0)
}

fn report_access_error(path: &Path, e: &io::Error, opts: &Options) {
    // With -L a dangling symlink is reported without an errno by GNU.
    if opts.dereference
        && fs::symlink_metadata(path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    {
        eprintln!("du: cannot access '{}'", path.display());
    } else {
        eprintln!("du: cannot access '{}': {}", path.display(), io_message(e));
    }
}

fn format_human(bytes: u64, base: f64, units: &[&str]) -> String {
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= base && idx < units.len() - 1 {
        value /= base;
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

fn format_iec(bytes: u64) -> String {
    format_human(bytes, 1024.0, &["", "K", "M", "G", "T", "P", "E"])
}

fn format_si(bytes: u64) -> String {
    format_human(bytes, 1000.0, &["", "k", "M", "G", "T", "P", "E"])
}

enum BlockSize {
    Fixed(u64, String),
    Human,
    SiHuman,
}

fn parse_block_size(s: &str) -> Option<BlockSize> {
    match s {
        "human" => return Some(BlockSize::Human),
        "s" => return Some(BlockSize::SiHuman),
        _ => {}
    }
    let (num, suffix, multiplier, canonical) =
        if let Some(v) = s.strip_suffix("KiB") {
            (v, true, 1024u64, "KiB")
        } else if let Some(v) = s.strip_suffix("MiB") {
            (v, true, 1024 * 1024, "MiB")
        } else if let Some(v) = s.strip_suffix("GiB") {
            (v, true, 1024 * 1024 * 1024, "GiB")
        } else if let Some(v) = s.strip_suffix("KB") {
            (v, true, 1000, "kB")
        } else if let Some(v) = s.strip_suffix("MB") {
            (v, true, 1_000_000, "MB")
        } else if let Some(v) = s.strip_suffix("GB") {
            (v, true, 1_000_000_000, "GB")
        } else if s.ends_with('K') || s.ends_with('k') {
            (&s[..s.len() - 1], true, 1024, "K")
        } else if s.ends_with('M') || s.ends_with('m') {
            (&s[..s.len() - 1], true, 1024 * 1024, "M")
        } else if s.ends_with('G') || s.ends_with('g') {
            (&s[..s.len() - 1], true, 1024 * 1024 * 1024, "G")
        } else if s.ends_with('T') || s.ends_with('t') {
            (&s[..s.len() - 1], true, 1024u64 * 1024 * 1024 * 1024, "T")
        } else if s.ends_with('B') {
            (&s[..s.len() - 1], false, 1, "")
        } else {
            (s, false, 1, "")
        };
    if num.is_empty() {
        // A bare suffix (e.g. -BK) keeps that suffix in the output.
        return if suffix {
            Some(BlockSize::Fixed(multiplier, canonical.to_string()))
        } else {
            None
        };
    }
    let n = num.parse::<u64>().ok()?;
    let bytes = n.checked_mul(multiplier)?;
    if bytes == 0 {
        return None;
    }
    // GNU prints a plain number when the size has a numeric prefix.
    Some(BlockSize::Fixed(bytes, String::new()))
}

struct Options {
    all: bool,
    summary: bool,
    human: bool,
    si_human: bool,
    block_size: Option<BlockSize>,
    max_depth: Option<usize>,
    bytes: bool,
    apparent: bool,
    inodes: bool,
    time: bool,
    null: bool,
    total: bool,
    dereference: bool,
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
        } else {
            match &self.opts.block_size {
                Some(BlockSize::Fixed(unit, suffix)) => {
                    format!("{}{}", ceil_div(size, *unit), suffix)
                }
                Some(BlockSize::Human) => format_iec(size),
                Some(BlockSize::SiHuman) => format_si(size),
                None if self.opts.human => format_iec(size),
                None if self.opts.si_human => format_si(size),
                None => ceil_div(size, self.opts.unit()).to_string(),
            }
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
) -> io::Result<Option<u64>> {
    let meta = stat_path(path, opts)?;
    // Each inode is counted once; duplicates get neither size nor a line.
    if !seen.insert((meta.dev(), meta.ino())) {
        return Ok(None);
    }
    let mut total = if opts.inodes { 1 } else { 0 };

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
                    match walk(&child, depth + 1, print_dirs, seen, printer, opts) {
                        Ok(Some(child_size)) => {
                            total += child_size;
                            let within = opts.max_depth.is_none_or(|d| depth + 1 <= d);
                            if opts.all && within && print_dirs && !child.is_dir() {
                                let stamp = opts.time.then(|| {
                                    format_stamp(
                                        stat_path(&child, opts).map(|m| m.mtime()).unwrap_or(0),
                                    )
                                });
                                printer.line(child_size, &child, stamp);
                            }
                        }
                        Ok(None) => {}
                        Err(e) => report_access_error(&child, &e, opts),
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
    } else if !opts.inodes {
        total = if opts.apparent || opts.bytes {
            meta.len()
        } else {
            meta.blocks() * 512
        };
    }
    Ok(Some(total))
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
        si_human: false,
        block_size: None,
        max_depth: None,
        bytes: false,
        apparent: false,
        inodes: false,
        time: false,
        null: false,
        total: false,
        dereference: false,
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
            opts.si_human = false;
            opts.block_size = None;
        } else if let Some(v) = s.strip_prefix("--block-size=") {
            match parse_block_size(v) {
                Some(size) => {
                    opts.block_size = Some(size);
                    opts.human = false;
                    opts.si_human = false;
                }
                None => {
                    eprintln!("du: invalid -B argument '{v}'");
                    return ExitCode::from(1);
                }
            }
        } else if s == "--block-size" {
            let value = args.get(i).map(|a| a.to_string_lossy().into_owned());
            i += 1;
            match value.as_deref().and_then(parse_block_size) {
                Some(size) => {
                    opts.block_size = Some(size);
                    opts.human = false;
                    opts.si_human = false;
                }
                None => {
                    eprintln!("du: option '--block-size' requires a valid argument");
                    return ExitCode::from(1);
                }
            }
        } else if s == "--bytes" {
            opts.bytes = true;
            opts.apparent = true;
            opts.human = false;
            opts.si_human = false;
            opts.block_size = Some(BlockSize::Fixed(1, String::new()));
        } else if s == "--apparent-size" {
            opts.apparent = true;
        } else if s == "--dereference" {
            opts.dereference = true;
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
                    'h' => {
                        opts.human = true;
                        opts.si_human = false;
                        opts.block_size = None;
                    }
                    'b' => {
                        opts.bytes = true;
                        opts.apparent = true;
                        opts.human = false;
                        opts.si_human = false;
                        opts.block_size = Some(BlockSize::Fixed(1, String::new()));
                    }
                    'B' => {
                        let attached: String = chars.collect();
                        let value = if attached.is_empty() {
                            let v = args.get(i).map(|a| a.to_string_lossy().into_owned());
                            i += 1;
                            v
                        } else {
                            Some(attached)
                        };
                        match value.as_deref().and_then(parse_block_size) {
                            Some(size) => {
                                opts.block_size = Some(size);
                                opts.human = false;
                                opts.si_human = false;
                            }
                            None => {
                                eprintln!(
                                    "du: invalid -B argument '{}'",
                                    value.as_deref().unwrap_or("")
                                );
                                return ExitCode::from(1);
                            }
                        }
                        break;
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
                    'L' => opts.dereference = true,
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
    let mut seen = HashSet::new();
    for target in targets {
        let path = PathBuf::from(&target);
        match walk(&path, 0, !opts.summary, &mut seen, &mut printer, &opts) {
            Ok(Some(total)) => {
                grand_total += total;
                if opts.summary || !path.is_dir() {
                    let stamp = opts.time.then(|| {
                        format_stamp(
                            stat_path(&path, &opts).map(|m| m.mtime()).unwrap_or(0),
                        )
                    });
                    printer.line(total, &path, stamp);
                }
            }
            Ok(None) => {}
            Err(e) => {
                report_access_error(&path, &e, &opts);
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
