use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: readlink [OPTION]... FILE...
Print the value of a symbolic link or canonical file name.

  -e, --canonicalize-existing        canonicalize, all components must exist
  -f, --canonicalize                 canonicalize, all but last must exist
  -m, --canonicalize-missing         canonicalize, components may be missing
  -n, --no-newline                   do not output the trailing newline
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "readlink (sfc) 0.1.0\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Symlink,
    CanonicalExisting,
    Canonical,
    CanonicalMissing,
}

struct Config {
    mode: Mode,
    newline: bool,
    paths: Vec<OsString>,
}

fn parent_or_dot(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

// Canonicalize as much of the path as exists, appending any missing trailing
// components verbatim.  Used by --canonicalize-missing.
fn canonicalize_loose(path: &Path) -> io::Result<PathBuf> {
    if let Ok(resolved) = fs::canonicalize(path) {
        return Ok(resolved);
    }
    let parent = parent_or_dot(path);
    if parent == path {
        return Ok(path.to_path_buf());
    }
    let mut result = canonicalize_loose(parent)?;
    if let Some(name) = path.file_name() {
        result.push(name);
    }
    Ok(result)
}

// All but the final component must exist.  Used by --canonicalize.
fn canonicalize_flexible(path: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Ok(resolved) => Ok(resolved),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let parent = parent_or_dot(path);
            if parent == path {
                return Err(e);
            }
            let mut result = fs::canonicalize(parent)?;
            if let Some(name) = path.file_name() {
                result.push(name);
            }
            Ok(result)
        }
        Err(e) => Err(e),
    }
}

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        mode: Mode::Symlink,
        newline: true,
        paths: Vec::new(),
    };
    let mut only_paths = false;
    let mut i = 1;

    while i < args.len() {
        let current = args[i].clone();
        let s = current.to_string_lossy().into_owned();
        i += 1;

        if only_paths {
            cfg.paths.push(current);
        } else if s == "--" {
            only_paths = true;
        } else if s == "--canonicalize-existing" {
            cfg.mode = Mode::CanonicalExisting;
        } else if s == "--canonicalize" {
            cfg.mode = Mode::Canonical;
        } else if s == "--canonicalize-missing" {
            cfg.mode = Mode::CanonicalMissing;
        } else if s == "--no-newline" {
            cfg.newline = false;
        } else if s.starts_with('-') && s.len() > 1 && !s.starts_with("--") {
            for flag in s[1..].chars() {
                match flag {
                    'e' => cfg.mode = Mode::CanonicalExisting,
                    'f' => cfg.mode = Mode::Canonical,
                    'm' => cfg.mode = Mode::CanonicalMissing,
                    'n' => cfg.newline = false,
                    other => return Err(format!("readlink: invalid option -- '{other}'")),
                }
            }
        } else if s.starts_with('-') && s.len() > 1 {
            return Err(format!("readlink: unrecognized option '{s}'"));
        } else {
            cfg.paths.push(current);
        }
    }

    Ok(cfg)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--help")
    {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--version")
    {
        print!("{VERSION}");
        return ExitCode::SUCCESS;
    }

    let cfg = match parse_args(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };

    if cfg.paths.is_empty() {
        eprintln!("readlink: missing operand");
        return ExitCode::from(1);
    }

    let mut failed = false;
    for path in &cfg.paths {
        let path = Path::new(path);
        let result = match cfg.mode {
            Mode::Symlink => fs::read_link(path).map_err(|e| {
                // GNU readlink is quiet when the operand is not a symlink.
                if e.kind() == io::ErrorKind::InvalidInput {
                    None
                } else {
                    Some(e)
                }
            }),
            Mode::CanonicalExisting => fs::canonicalize(path).map_err(Some),
            Mode::Canonical => canonicalize_flexible(path).map_err(Some),
            Mode::CanonicalMissing => canonicalize_loose(path).map_err(Some),
        };

        match result {
            Ok(target) => {
                if cfg.newline {
                    println!("{}", target.to_string_lossy());
                } else {
                    print!("{}", target.to_string_lossy());
                }
            }
            Err(None) => failed = true,
            Err(Some(e)) => {
                eprintln!("readlink: {}: {e}", path.display());
                failed = true;
            }
        }
    }

    let _ = io::stdout().flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
