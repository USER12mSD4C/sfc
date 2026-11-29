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

/// Translate one backslash escape in a -S string. `None` means a escaped
/// newline (a line continuation); invalid escapes are a usage error.
fn escaped_byte(next: u8) -> Option<u8> {
    match next {
        b'\n' => None,
        b'$' | b'`' | b'\'' | b'"' | b'\\' => Some(next),
        b'n' => Some(b'\n'),
        b't' => Some(b'\t'),
        b'r' => Some(b'\r'),
        b'f' => Some(0x0c),
        b'v' => Some(0x0b),
        _ => usage_error(&format!("invalid sequence '\\{}' in -S", next as char)),
    }
}

/// Split a -S/--split-string argument the way GNU env does: shell-like word
/// splitting with single quotes, double quotes and backslash escapes.
fn split_string(s: &OsStr) -> Vec<OsString> {
    enum Quote {
        None,
        Single,
        Double,
    }

    let bytes = s.as_bytes();
    let mut result = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut have_token = false;
    let mut quote = Quote::None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Quote::None => match b {
                b' ' | b'\t' | b'\n' | b'\r' => {
                    if have_token {
                        result.push(OsString::from_vec(std::mem::take(&mut current)));
                        have_token = false;
                    }
                    i += 1;
                }
                b'\'' => {
                    quote = Quote::Single;
                    have_token = true;
                    i += 1;
                }
                b'"' => {
                    quote = Quote::Double;
                    have_token = true;
                    i += 1;
                }
                b'\\' => {
                    have_token = true;
                    if i + 1 >= bytes.len() {
                        usage_error("invalid sequence '\\' in -S");
                    }
                    if let Some(value) = escaped_byte(bytes[i + 1]) {
                        current.push(value);
                    }
                    i += 2;
                }
                _ => {
                    current.push(b);
                    have_token = true;
                    i += 1;
                }
            },
            Quote::Single => {
                if b == b'\'' {
                    quote = Quote::None;
                } else {
                    current.push(b);
                }
                i += 1;
            }
            Quote::Double => {
                if b == b'"' {
                    quote = Quote::None;
                    i += 1;
                } else if b == b'\\' {
                    if i + 1 >= bytes.len() {
                        usage_error("invalid sequence '\\' in -S");
                    }
                    if let Some(value) = escaped_byte(bytes[i + 1]) {
                        current.push(value);
                    }
                    i += 2;
                } else {
                    current.push(b);
                    i += 1;
                }
            }
        }
    }
    if have_token {
        result.push(OsString::from_vec(current));
    }
    result
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut clear_env = false;
    let mut null = false;
    let mut unset: Vec<OsString> = Vec::new();
    let mut split: Vec<OsString> = Vec::new();
    let mut chdir: Option<OsString> = None;
    let mut i = 0;

    while i < args.len() {
        let bytes = args[i].as_bytes();
        match bytes {
            b"--" => {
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
            b"-C" | b"--chdir" => {
                i += 1;
                if i >= args.len() {
                    usage_error("option requires an argument -- 'C'");
                }
                chdir = Some(args[i].clone());
            }
            _ if bytes.starts_with(b"--chdir=") => {
                chdir = Some(OsString::from_vec(bytes[8..].to_vec()));
            }
            _ if bytes.starts_with(b"-C") && bytes.len() > 2 => {
                chdir = Some(OsString::from_vec(bytes[2..].to_vec()));
            }
            b"-S" | b"--split-string" => {
                i += 1;
                if i >= args.len() {
                    usage_error("option requires an argument -- 'S'");
                }
                split.extend(split_string(&args[i]));
            }
            _ if bytes.starts_with(b"--split-string=") => {
                split.extend(split_string(OsStr::from_bytes(&bytes[15..])));
            }
            _ if bytes.starts_with(b"-S") && bytes.len() > 2 => {
                split.extend(split_string(OsStr::from_bytes(&bytes[2..])));
            }
            _ if bytes.starts_with(b"-") && bytes.len() > 1 => {
                usage_error(&format!("unrecognized option '{}'", String::from_utf8_lossy(bytes)));
            }
            _ => break,
        }
        i += 1;
    }

    // Arguments from -S are treated exactly like command-line words: leading
    // NAME=VALUE words are assignments, the rest is the command and its args.
    let operands: Vec<OsString> = split
        .into_iter()
        .chain(args[i..].iter().cloned())
        .collect();
    let mut assignments = Vec::new();
    let mut cmd_index = operands.len();
    for (j, arg) in operands.iter().enumerate() {
        let bytes = arg.as_bytes();
        // A lone '-' in the first operand position is a synonym for '-i'
        // that is skipped rather than run.  It ends option parsing (the
        // option loop stops at the first non-option) and may be followed by
        // assignments and a command.  Later '-' words are ordinary operands.
        if j == 0 && bytes == b"-" {
            clear_env = true;
            continue;
        }
        if let Some(pos) = bytes.iter().position(|&c| c == b'=') {
            if pos == 0 {
                cmd_index = j;
                break;
            }
            assignments.push(arg.clone());
        } else {
            cmd_index = j;
            break;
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

    if let Some(dir) = &chdir {
        if let Err(e) = env::set_current_dir(dir) {
            eprintln!(
                "env: cannot change directory to '{}': {}",
                dir.to_string_lossy(),
                io_message(&e)
            );
            return ExitCode::from(125);
        }
    }

    if cmd_index >= operands.len() {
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

    let cmd = &operands[cmd_index];
    let mut command = Command::new(cmd);
    command.args(&operands[cmd_index + 1..]);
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
