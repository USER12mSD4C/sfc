use std::env;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn parse_mode(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(format!("invalid mode: '{}'", s));
    }
    let m = u32::from_str_radix(s, 8).map_err(|_| format!("invalid mode: '{}'", s))?;
    if m > 0o7777 {
        return Err(format!("invalid mode: '{}'", s));
    }
    Ok(m)
}

fn make_parents(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut create_dirs = false;
    let mut create_leading = false;
    let mut mode: u32 = 0o755;
    let mut operands: Vec<PathBuf> = Vec::new();
    let mut end_of_opts = false;
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].clone();
        i += 1;
        let s = arg.to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => {
                    println!("Usage: install [OPTION]... [-T] SOURCE DEST");
                    return ExitCode::from(0);
                }
                "--version" => {
                    println!("install (sfc coreutils) 1.6.0");
                    return ExitCode::from(0);
                }
                "-d" | "--directory" => create_dirs = true,
                "-D" => {
                    create_leading = true;
                    create_dirs = false;
                }
                "-m" | "--mode" => {
                    let v = args
                        .get(i)
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    mode = match parse_mode(&v) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("install: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    i += 1;
                }
                _ if s.starts_with("--mode=") => {
                    mode = match parse_mode(&s["--mode=".len()..]) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("install: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                }
                _ => {
                    eprintln!("install: invalid option: {}", s);
                    return ExitCode::from(1);
                }
            }
        } else {
            operands.push(PathBuf::from(arg));
        }
    }

    let mut had_error = false;
    if create_dirs {
        if operands.is_empty() {
            eprintln!("install: missing file operand");
            return ExitCode::from(1);
        }
        for path in &operands {
            if let Err(e) = make_parents(path) {
                eprintln!("install: cannot create directory '{}': {}", path.display(), e);
                had_error = true;
                continue;
            }
            let mut builder = fs::DirBuilder::new();
            builder.mode(mode);
            if let Err(e) = builder.create(path) {
                if !path.is_dir() {
                    eprintln!("install: cannot create directory '{}': {}", path.display(), e);
                    had_error = true;
                }
            }
        }
        return if had_error {
            ExitCode::from(1)
        } else {
            ExitCode::from(0)
        };
    }

    if operands.len() < 2 {
        eprintln!("Usage: install [-m MODE] SOURCE DEST");
        return ExitCode::from(1);
    }

    let last = operands.last().unwrap().clone();
    if operands.len() > 2 && !last.is_dir() {
        eprintln!("install: target '{}' is not a directory", last.display());
        return ExitCode::from(1);
    }

    let sources = &operands[..operands.len() - 1];
    for src in sources {
        let dest = if last.is_dir() {
            last.join(src.file_name().unwrap_or(src.as_os_str()))
        } else {
            last.clone()
        };
        if create_leading {
            if let Err(e) = make_parents(&dest) {
                eprintln!("install: cannot create directory '{}': {}", dest.display(), e);
                had_error = true;
                continue;
            }
        }
        if let Err(e) = fs::copy(src, &dest).and_then(|_| {
            fs::set_permissions(&dest, fs::Permissions::from_mode(mode))
        }) {
            eprintln!("install: cannot install '{}' to '{}': {}", src.display(), dest.display(), e);
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
