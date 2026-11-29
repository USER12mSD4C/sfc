// A self-contained implementation of the `which` command.
//
// PATH is searched directly with the standard filesystem APIs; no external
// helpers (shells, GNU which, etc.) are used.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

const VERSION: &str = "which (sfc coreutils) 1.6.0\n\
Copyright (C) 2026 sfc contributors.\n\
This is free software; see the source for copying conditions.  There is NO\n\
warranty; not even for MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.\n";

const HELP_TAIL: &str = r#"Write the full path of COMMAND(s) to standard output.

  --version, -[vV] Print version and exit successfully.
  --help,          Print this help and exit successfully.
  --skip-dot       Skip directories in PATH that start with a dot.
  --skip-tilde     Skip directories in PATH that start with a tilde.
  --show-dot       Don't expand a dot to current directory in output.
  --show-tilde     Output a tilde for HOME directory for non-root.
  --tty-only       Stop processing options on the right if not on tty.
  --all, -a        Print all matches in PATH, not just the first
  --read-alias, -i Read list of aliases from stdin.
  --skip-alias     Ignore option --read-alias; don't read stdin.
  --read-functions Read shell functions from stdin.
  --skip-functions Ignore option --read-functions; don't read stdin.

Recommended use is to write the output of (alias; declare -f) to standard
input, so that which can show aliases and shell functions. See which(1) for
examples.

If the options --read-alias and/or --read-functions are specified then the
output can be a full alias or function definition, optionally followed by
the full path of each command used inside of those.

Report bugs to <which-bugs@gnu.org>.
"#;

// GNU which 2.23 reports errors using its argv[0].  On a normal installation
// that is /usr/bin/which; use the same spelling so diagnostics are identical
// regardless of where this implementation is installed.
const PROGRAM: &str = "/usr/bin/which";

#[derive(Default)]
struct Options {
    all: bool,
    skip_dot: bool,
    skip_tilde: bool,
    show_dot: bool,
}

// Writing directly avoids panicking when a downstream consumer (for example
// `head`) closes the pipe early.
fn write_stdout(text: &str) {
    let _ = io::stdout().write_all(text.as_bytes());
}

fn help(program: &str) {
    write_stdout(&format!("Usage: {program} [options] [--] COMMAND [...]\n"));
    write_stdout(HELP_TAIL);
}

fn invalid_short(c: char) {
    eprintln!("{PROGRAM}: invalid option -- '{c}'");
}

fn invalid_long(arg: &str) {
    eprintln!("{PROGRAM}: unrecognized option '{arg}'");
}

fn is_executable(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(meta) => meta.is_file() && meta.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

// GNU which prints absolute paths for relative PATH entries, but keeps
// symlinks and the final component intact.  Normalize only '.' and '..'.
fn absolutize(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let cwd = match env::current_dir() {
        Ok(dir) => dir,
        Err(_) => return path.to_path_buf(),
    };
    let mut out = cwd;
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn display_path(path: &Path, options: &Options) -> String {
    if options.show_dot {
        if let Some(name) = path.file_name() {
            let parent = path.parent().unwrap_or_else(|| Path::new(""));
            if parent.as_os_str().is_empty()
                || parent == Path::new(".")
                || parent == Path::new("..")
                || parent.components().any(|c| matches!(c, Component::CurDir | Component::ParentDir))
            {
                let mut shown = PathBuf::new();
                for component in parent.components() {
                    if matches!(component, Component::CurDir | Component::ParentDir) {
                        shown.push(component.as_os_str());
                    }
                }
                if shown.as_os_str().is_empty() {
                    shown.push(".");
                }
                shown.push(name);
                return shown.display().to_string();
            }
        }
    }
    absolutize(path).display().to_string()
}

fn search_path(name: &str, options: &Options, found: &mut Vec<String>) {
    let path: OsString = match env::var_os("PATH") {
        Some(value) => value,
        None => return,
    };
    for entry in env::split_paths(&path) {
        let entry = if entry.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            entry
        };
        let text = entry.to_string_lossy();
        if options.skip_dot && text.starts_with('.') {
            continue;
        }
        if options.skip_tilde && text.starts_with('~') {
            continue;
        }
        let candidate = entry.join(name);
        if is_executable(&candidate) {
            found.push(display_path(&candidate, options));
            if !options.all {
                return;
            }
        }
    }
}

fn search_explicit(command: &str, options: &Options, found: &mut Vec<String>) -> (String, String) {
    let path = Path::new(command);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| command.to_string());
    let dir = path
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| ".".to_string());
    if is_executable(path) {
        found.push(display_path(path, options));
    }
    (name, dir)
}

fn path_description() -> String {
    match env::var_os("PATH") {
        Some(value) => {
            let pieces: Vec<String> = env::split_paths(&value)
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            pieces.join(":")
        }
        None => "(null)".to_string(),
    }
}

fn main() {
    let mut argv = env::args();
    let program = argv.next().unwrap_or_else(|| "which".to_string());
    let mut options = Options::default();
    let mut commands: Vec<String> = Vec::new();
    let mut end_options = false;

    for arg in argv {
        if end_options {
            commands.push(arg);
            continue;
        }
        if arg == "--" {
            end_options = true;
        } else if arg == "--help" {
            help(&program);
            return;
        } else if arg == "--version" || arg == "-v" || arg == "-V" {
            write_stdout(VERSION);
            return;
        } else if arg == "--all" || arg == "-a" {
            options.all = true;
        } else if arg == "--skip-dot" || arg == "--skip-dots" {
            options.skip_dot = true;
        } else if arg == "--skip-tilde" {
            options.skip_tilde = true;
        } else if arg == "--show-dot" {
            options.show_dot = true;
        } else if arg == "--show-tilde" {
            // Tilde expansion in output is only relevant for interactive use.
        } else if arg == "--tty-only" || arg == "--skip-alternates" || arg == "--skip-alias"
            || arg == "--read-alias" || arg == "--read-functions" || arg == "--skip-functions"
            || arg == "-i"
        {
            // Accepted for compatibility; this implementation never reads
            // aliases or shell functions from standard input.
        } else if arg.starts_with("--") {
            invalid_long(&arg);
        } else if arg.starts_with('-') && arg.len() > 1 {
            for c in arg[1..].chars() {
                if c == 'a' {
                    options.all = true;
                } else if c == 'v' || c == 'V' {
                    write_stdout(VERSION);
                    return;
                } else if c == 'i' {
                    // alias input is ignored
                } else {
                    invalid_short(c);
                }
            }
        } else {
            commands.push(arg);
        }
    }

    if commands.is_empty() {
        help(&program);
        std::process::exit(255);
    }

    let mut status = 0;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for command in commands {
        let mut found = Vec::new();
        let description = if command.contains('/') {
            let (name, dir) = search_explicit(&command, &options, &mut found);
            format!("{name} in ({dir})")
        } else {
            search_path(&command, &options, &mut found);
            format!("{command} in ({})", path_description())
        };
        if found.is_empty() {
            eprintln!("{PROGRAM}: no {description}");
            status = 1;
        } else {
            for path in found {
                let _ = writeln!(out, "{path}");
            }
        }
    }
    let _ = out.flush();
    std::process::exit(status);
}
