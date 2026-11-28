use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: readlink [OPTION]... FILE...
Print the value of a symbolic link or canonical file name.

  -e, --canonicalize-existing        canonicalize, all components must exist
  -f, --canonicalize                 canonicalize, all but last must exist
  -m, --canonicalize-missing         canonicalize, components may be missing
  -n, --no-newline                   do not output the trailing newline
  -z, --zero                         end each output line with NUL, not newline
  -q, -s, --quiet, --silent          suppress error messages
  -v, --verbose                      report error messages
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "readlink (sfc) 1.6.0\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Symlink,
    Existing,
    AllButLast,
    Missing,
}

struct Config {
    mode: Mode,
    delimiter: Option<u8>,
    verbose: bool,
    paths: Vec<OsString>,
}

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

// Canonicalize path, resolving symlinks in every component. Missing trailing
// components are allowed except in Mode::Existing.
fn resolve(path: &Path, mode: Mode) -> io::Result<PathBuf> {
    let mut out = if path.is_absolute() {
        PathBuf::from("/")
    } else {
        fs::canonicalize(".")?
    };
    let comps: Vec<_> = path.components().collect();
    let last_normal = comps
        .iter()
        .rposition(|c| matches!(c, Component::Normal(_)))
        .unwrap_or(0);

    for (idx, c) in comps.into_iter().enumerate() {
        match c {
            Component::RootDir => out = PathBuf::from("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => {
                if mode != Mode::Missing
                    && out != Path::new("/")
                    && fs::metadata(&out).map(|m| !m.is_dir()).unwrap_or(false)
                {
                    return Err(io::Error::from_raw_os_error(libc::ENOTDIR));
                }
                let candidate = out.join(name);
                match fs::canonicalize(&candidate) {
                    Ok(resolved) => out = resolved,
                    Err(e) => match fs::symlink_metadata(&candidate) {
                        Ok(meta) if meta.file_type().is_symlink() => {
                            let target = fs::read_link(&candidate)?;
                            let next = if target.is_absolute() {
                                target
                            } else {
                                out.join(target)
                            };
                            let target_mode = if mode == Mode::Missing || idx == last_normal {
                                mode
                            } else {
                                Mode::Existing
                            };
                            out = match resolve(&next, target_mode) {
                                Ok(resolved) => resolved,
                                Err(_) if mode != Mode::Existing && idx == last_normal => next,
                                Err(resolve_err) => return Err(resolve_err),
                            };
                        }
                        Ok(_) => out = candidate,
                        Err(_) => {
                            let must_exist = match mode {
                                Mode::AllButLast => idx != last_normal,
                                Mode::Existing => true,
                                Mode::Symlink | Mode::Missing => false,
                            };
                            if must_exist {
                                return Err(e);
                            }
                            out = candidate;
                        }
                    },
                }
            }
            Component::Prefix(_) => {}
        }
    }
    Ok(out)
}

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        mode: Mode::Symlink,
        delimiter: Some(b'\n'),
        verbose: false,
        paths: Vec::new(),
    };
    let mut only_paths = false;
    let mut i = 1;
    while i < args.len() {
        let cur = args[i].clone();
        let s = cur.to_string_lossy().into_owned();
        i += 1;

        if only_paths {
            cfg.paths.push(cur);
        } else if s == "--" {
            only_paths = true;
        } else if s == "--canonicalize-existing" {
            cfg.mode = Mode::Existing;
        } else if s == "--canonicalize" {
            cfg.mode = Mode::AllButLast;
        } else if s == "--canonicalize-missing" {
            cfg.mode = Mode::Missing;
        } else if s == "--no-newline" {
            cfg.delimiter = None;
        } else if s == "--zero" {
            cfg.delimiter = Some(b'\0');
        } else if s == "--quiet" || s == "--silent" {
            cfg.verbose = false;
        } else if s == "--verbose" {
            cfg.verbose = true;
        } else if s.starts_with('-') && s.len() > 1 && !s.starts_with("--") {
            for flag in s[1..].chars() {
                match flag {
                    'e' => cfg.mode = Mode::Existing,
                    'f' => cfg.mode = Mode::AllButLast,
                    'm' => cfg.mode = Mode::Missing,
                    'n' => cfg.delimiter = None,
                    'z' => cfg.delimiter = Some(b'\0'),
                    'q' | 's' => cfg.verbose = false,
                    'v' => cfg.verbose = true,
                    other => return Err(format!("readlink: invalid option -- '{other}'")),
                }
            }
        } else if s.starts_with('-') && s.len() > 1 {
            return Err(format!("readlink: unrecognized option '{s}'"));
        } else {
            cfg.paths.push(cur);
        }
    }
    Ok(cfg)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    if args.iter().skip(1).any(|a| a == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args.iter().skip(1).any(|a| a == "--version") {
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

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut failed = false;
    for arg in &cfg.paths {
        let path = Path::new(arg);
        let result = match cfg.mode {
            Mode::Symlink => fs::read_link(path),
            Mode::Existing | Mode::AllButLast | Mode::Missing => resolve(path, cfg.mode),
        };
        match result {
            Ok(target) => {
                let _ = out.write_all(target.as_os_str().as_encoded_bytes());
                if let Some(d) = cfg.delimiter {
                    let _ = out.write_all(&[d]);
                }
            }
            Err(e) => {
                // GNU readlink is quiet by default; -v reports failures.
                if cfg.verbose {
                    eprintln!("readlink: {}: {}", path.display(), io_message(&e));
                }
                failed = true;
            }
        }
    }
    let _ = out.flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
