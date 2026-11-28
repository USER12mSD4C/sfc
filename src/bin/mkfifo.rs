use std::env;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::ExitCode;

fn parse_mode(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(format!("invalid mode: '{}'", s));
    }
    let mode = u32::from_str_radix(s, 8).map_err(|_| format!("invalid mode: '{}'", s))?;
    if mode > 0o7777 {
        return Err(format!("invalid mode: '{}'", s));
    }
    Ok(mode)
}

fn main() -> ExitCode {
    let mut mode = 0o666u32;
    let mut paths: Vec<PathBuf> = Vec::new();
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
                    println!("Usage: mkfifo [OPTION]... NAME...");
                    return ExitCode::from(0);
                }
                "--version" => {
                    println!("mkfifo (sfc coreutils) 0.1.0");
                    return ExitCode::from(0);
                }
                "--mode" => {
                    let v = args
                        .get(i)
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    mode = match parse_mode(&v) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("mkfifo: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    i += 1;
                }
                _ if s.starts_with("--mode=") => {
                    mode = match parse_mode(&s["--mode=".len()..]) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("mkfifo: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                }
                _ => {
                    for c in s.chars().skip(1) {
                        if c != 'm' {
                            eprintln!("mkfifo: invalid option -- '{}'", c);
                            return ExitCode::from(1);
                        }
                    }
                    if i >= args.len() {
                        eprintln!("mkfifo: option requires an argument -- 'm'");
                        return ExitCode::from(1);
                    }
                    let v = args[i].to_string_lossy().into_owned();
                    mode = match parse_mode(&v) {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("mkfifo: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    i += 1;
                }
            }
        } else {
            paths.push(PathBuf::from(arg));
        }
    }

    if paths.is_empty() {
        eprintln!("mkfifo: missing operand");
        return ExitCode::from(1);
    }

    let mut had_error = false;
    for path in &paths {
        let c_path = match CString::new(path.as_os_str().as_bytes()) {
            Ok(c) => c,
            Err(_) => {
                eprintln!("mkfifo: invalid name '{}'", path.display());
                had_error = true;
                continue;
            }
        };
        if unsafe { libc::mkfifo(c_path.as_ptr(), mode as libc::mode_t) } < 0 {
            let e = std::io::Error::last_os_error();
            eprintln!("mkfifo: cannot create fifo '{}': {}", path.display(), e);
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
