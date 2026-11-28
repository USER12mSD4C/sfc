use std::env;
use std::ffi::{CStr, OsStr, OsString};
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitCode};

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

fn usage_error(message: &str) -> ! {
    let argv0 = env::args_os()
        .next()
        .unwrap_or_else(|| OsString::from("env"));
    eprintln!("{}: {}", argv0.to_string_lossy(), message);
    eprintln!("Try '{} --help' for more information.", argv0.to_string_lossy());
    std::process::exit(125)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut clear_env = false;
    let mut null = false;
    let mut unset: Vec<OsString> = Vec::new();
    let mut end_options = false;
    let mut i = 0;

    while i < args.len() {
        let bytes = args[i].as_bytes();
        if end_options {
            break;
        }
        match bytes {
            b"--" => {
                end_options = true;
                i += 1;
                break;
            }
            b"-i" | b"--ignore-environment" => clear_env = true,
            b"-0" | b"--null" => null = true,
            b"-u" => {
                i += 1;
                if i >= args.len() {
                    usage_error("option requires an argument -- 'u'");
                }
                unset.push(args[i].clone());
            }
            _ if bytes.starts_with(b"-u") && bytes.len() > 2 => {
                unset.push(OsString::from_vec(bytes[2..].to_vec()));
            }
            _ if bytes.starts_with(b"--unset=") => {
                unset.push(OsString::from_vec(bytes[8..].to_vec()));
            }
            _ if bytes.starts_with(b"-") && bytes.len() > 1 => {
                usage_error(&format!("unrecognized option '{}'", String::from_utf8_lossy(bytes)));
            }
            _ => break,
        }
        i += 1;
    }

    let mut assignments = Vec::new();
    if !end_options {
        while i < args.len() {
            let bytes = args[i].as_bytes();
            if let Some(pos) = bytes.iter().position(|&c| c == b'=') {
                if pos == 0 {
                    break;
                }
                assignments.push(args[i].clone());
                i += 1;
            } else {
                break;
            }
        }
    }

    if clear_env {
        for (key, _) in env::vars_os() {
            env::remove_var(key);
        }
    }
    for key in unset {
        env::remove_var(key);
    }
    for assignment in assignments {
        let bytes = assignment.as_bytes();
        if let Some(pos) = bytes.iter().position(|&c| c == b'=') {
            env::set_var(
                OsStr::from_bytes(&bytes[..pos]),
                OsStr::from_bytes(&bytes[pos + 1..]),
            );
        }
    }

    if i >= args.len() {
        let separator: &[u8] = if null { b"\0" } else { b"\n" };
        let stdout = io::stdout();
        let mut out = stdout.lock();
        for (key, value) in env::vars_os() {
            let _ = out.write_all(key.as_encoded_bytes());
            let _ = out.write_all(b"=");
            let _ = out.write_all(value.as_encoded_bytes());
            let _ = out.write_all(separator);
        }
        return ExitCode::SUCCESS;
    }

    let cmd = &args[i];
    let mut command = Command::new(cmd);
    command.args(&args[i + 1..]);
    match command.status() {
        Ok(status) => {
            if let Some(code) = status.code() {
                ExitCode::from(code as u8)
            } else if let Some(signal) = status.signal() {
                ExitCode::from((128 + signal) as u8)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            eprintln!("env: '{}': {}", cmd.to_string_lossy(), io_message(&e));
            ExitCode::from(if e.kind() == io::ErrorKind::PermissionDenied {
                126
            } else {
                127
            })
        }
    }
}
