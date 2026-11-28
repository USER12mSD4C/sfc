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
    let mut mode: Option<u32> = None;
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
                    println!("Usage: mknod [OPTION]... NAME TYPE [MAJOR MINOR]");
                    return ExitCode::from(0);
                }
                "--version" => {
                    println!("mknod (sfc coreutils) 0.1.0");
                    return ExitCode::from(0);
                }
                "-m" | "--mode" => {
                    let v = args
                        .get(i)
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    mode = match parse_mode(&v) {
                        Ok(m) => Some(m),
                        Err(e) => {
                            eprintln!("mknod: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    i += 1;
                }
                _ if s.starts_with("--mode=") => {
                    mode = match parse_mode(&s["--mode=".len()..]) {
                        Ok(m) => Some(m),
                        Err(e) => {
                            eprintln!("mknod: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                }
                _ => {
                    for c in s.chars().skip(1) {
                        if c != 'm' {
                            eprintln!("mknod: invalid option -- '{}'", c);
                            return ExitCode::from(1);
                        }
                    }
                    if i >= args.len() {
                        eprintln!("mknod: option requires an argument -- 'm'");
                        return ExitCode::from(1);
                    }
                    let v = args[i].to_string_lossy().into_owned();
                    mode = match parse_mode(&v) {
                        Ok(m) => Some(m),
                        Err(e) => {
                            eprintln!("mknod: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    i += 1;
                }
            }
        } else {
            operands.push(PathBuf::from(arg));
        }
    }

    if operands.len() < 2 {
        eprintln!("Usage: mknod [OPTION]... NAME TYPE [MAJOR MINOR]");
        return ExitCode::from(1);
    }

    let name = &operands[0];
    let type_str = operands[1].to_string_lossy();
    let mut bits = 0o666u32;
    let mut dev = 0u64;

    match type_str.as_ref() {
        "p" => bits |= libc::S_IFIFO as u32,
        "b" | "c" => {
            if operands.len() < 4 {
                eprintln!("mknod: major and minor device numbers required for device files");
                return ExitCode::from(1);
            }
            let major = operands[2]
                .to_string_lossy()
                .parse::<u64>()
                .unwrap_or_else(|_| {
                    eprintln!("mknod: invalid major device number");
                    std::process::exit(1)
                });
            let minor = operands[3]
                .to_string_lossy()
                .parse::<u64>()
                .unwrap_or_else(|_| {
                    eprintln!("mknod: invalid minor device number");
                    std::process::exit(1)
                });
            dev = libc::makedev(major as libc::c_uint, minor as libc::c_uint);
            bits |= if type_str == "b" {
                libc::S_IFBLK as u32
            } else {
                libc::S_IFCHR as u32
            };
        }
        _ => {
            eprintln!("mknod: invalid type: {}", type_str);
            return ExitCode::from(1);
        }
    }
    if let Some(m) = mode {
        bits = (bits & libc::S_IFMT as u32) | m;
    }

    let c_name = match CString::new(name.as_os_str().as_bytes()) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("mknod: invalid name '{}'", name.display());
            return ExitCode::from(1);
        }
    };
    if unsafe { libc::mknod(c_name.as_ptr(), bits as libc::mode_t, dev as libc::dev_t) } < 0 {
        let e = std::io::Error::last_os_error();
        eprintln!("mknod: failed to create '{}': {}", name.display(), e);
        return ExitCode::from(1);
    }
    ExitCode::from(0)
}
