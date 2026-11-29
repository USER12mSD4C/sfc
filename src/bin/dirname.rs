use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

fn posix_dirname(s: &[u8]) -> &[u8] {
    if s.is_empty() {
        return b".";
    }

    // Drop trailing slashes, except when the whole path is a run of slashes.
    let mut end = s.len();
    while end > 1 && s[end - 1] == b'/' {
        end -= 1;
    }
    let trimmed = &s[..end];
    if trimmed == b"/" {
        return b"/";
    }

    match trimmed.iter().rposition(|&c| c == b'/') {
        Some(0) => b"/",
        Some(idx) => {
            let mut dir_end = idx;
            while dir_end > 1 && trimmed[dir_end - 1] == b'/' {
                dir_end -= 1;
            }
            &trimmed[..dir_end]
        }
        None => b".",
    }
}

fn joined(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn fail(message: &[u8]) -> ExitCode {
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let _ = err.write_all(b"dirname: ");
    let _ = err.write_all(message);
    let _ = err.write_all(b"\nTry 'dirname --help' for more information.\n");
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    let mut operands: Vec<OsString> = Vec::new();
    let mut options_done = false;
    let mut zero = false;

    for arg in args.iter().skip(1) {
        let bytes = arg.as_bytes();
        if !options_done && bytes == b"--" {
            options_done = true;
            continue;
        }
        if !options_done && bytes.len() > 1 && bytes[0] == b'-' {
            if bytes == b"--help" {
                println!("Usage: dirname [OPTION] NAME...");
                return ExitCode::SUCCESS;
            }
            if bytes == b"--version" {
                println!("dirname (sfc) 1.6.0");
                return ExitCode::SUCCESS;
            }
            if bytes == b"--zero" || bytes == b"-z" {
                zero = true;
                continue;
            }
            if bytes.starts_with(b"--") {
                if let Some(eq) = bytes.iter().position(|&c| c == b'=') {
                    if &bytes[..eq] == b"--zero" {
                        return fail(b"option '--zero' doesn't allow an argument");
                    }
                }
                let message = joined(&[b"unrecognized option '", bytes, b"'"]);
                return fail(&message);
            }
            for &flag in &bytes[1..] {
                if flag == b'z' {
                    zero = true;
                } else {
                    let message = joined(&[b"invalid option -- '", &[flag], b"'"]);
                    return fail(&message);
                }
            }
            continue;
        }
        operands.push(arg.clone());
    }

    if operands.is_empty() {
        return fail(b"missing operand");
    }

    let mut stdout = io::stdout().lock();
    for arg in operands {
        let _ = stdout.write_all(posix_dirname(arg.as_bytes()));
        let _ = stdout.write_all(if zero { b"\0" } else { b"\n" });
    }
    ExitCode::SUCCESS
}
