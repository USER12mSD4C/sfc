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

fn format_size(bytes: u64, human: bool) -> String {
    if !human {
        return (bytes / 1024).to_string();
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

struct Printer<'a> {
    out: io::StdoutLock<'a>,
    human: bool,
}

impl Printer<'_> {
    fn line(&mut self, size: u64, path: &Path) {
        let _ = writeln!(
            self.out,
            "{}\t{}",
            format_size(size, self.human),
            path.display()
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(
    path: &Path,
    depth: usize,
    max_depth: Option<usize>,
    all: bool,
    print_dirs: bool,
    seen: &mut HashSet<(u64, u64)>,
    printer: &mut Printer<'_>,
) -> io::Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    let mut total = 0u64;

    if meta.is_dir() {
        total += meta.blocks() * 512;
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
                    let child_size = match walk(
                        &child,
                        depth + 1,
                        max_depth,
                        all,
                        print_dirs,
                        seen,
                        printer,
                    ) {
                        Ok(size) => size,
                        Err(e) => {
                            eprintln!("du: cannot access '{}': {}", child.display(), io_message(&e));
                            continue;
                        }
                    };
                    total += child_size;
                    let within = max_depth.is_none_or(|d| depth + 1 <= d);
                    if all && within && print_dirs && !child.is_dir() {
                        printer.line(child_size, &child);
                    }
                }
            }
            Err(e) => {
                eprintln!("du: cannot read directory '{}': {}", path.display(), io_message(&e));
            }
        }
        if print_dirs && max_depth.is_none_or(|d| depth <= d) {
            printer.line(total, path);
        }
    } else if meta.is_file() {
        // Hard links to the same inode are only counted once.
        if seen.insert((meta.dev(), meta.ino())) {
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
    let mut all = false;
    let mut summary = false;
    let mut human = false;
    let mut max_depth: Option<usize> = None;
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
            println!("du (sfc coreutils) 0.1.0");
            return ExitCode::SUCCESS;
        } else if s == "--all" {
            all = true;
        } else if s == "--summarize" {
            summary = true;
        } else if s == "--human-readable" {
            human = true;
        } else if let Some(v) = s.strip_prefix("--max-depth=") {
            match parse_size_arg(v) {
                Some(d) => max_depth = Some(d),
                None => {
                    eprintln!("du: invalid maximum depth '{v}'");
                    return ExitCode::from(1);
                }
            }
        } else if s == "--max-depth" {
            let value = args.get(i).map(|a| a.to_string_lossy().into_owned());
            i += 1;
            match value.as_deref().and_then(parse_size_arg) {
                Some(d) => max_depth = Some(d),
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
                    'a' => all = true,
                    's' => summary = true,
                    'h' => human = true,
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
                            Some(d) => max_depth = Some(d),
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

    if summary && max_depth.is_some() {
        eprintln!("du: warning: summarizing conflicts with --max-depth={}", max_depth.unwrap());
        eprintln!("Try 'du --help' for more information.");
        return ExitCode::from(1);
    }
    if targets.is_empty() {
        targets.push(OsString::from("."));
    }

    let stdout = io::stdout();
    let mut printer = Printer {
        out: stdout.lock(),
        human,
    };
    let mut failed = false;
    for target in targets {
        let path = PathBuf::from(&target);
        let mut seen = HashSet::new();
        match walk(
            &path,
            0,
            max_depth,
            all,
            !summary,
            &mut seen,
            &mut printer,
        ) {
            Ok(total) => {
                if summary || !path.is_dir() {
                    printer.line(total, &path);
                }
            }
            Err(e) => {
                eprintln!("du: cannot access '{}': {}", path.display(), io_message(&e));
                failed = true;
            }
        }
    }
    let _ = printer.out.flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
