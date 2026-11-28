use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

fn usage_error(message: &str) -> ! {
    let argv0 = env::args_os()
        .next()
        .unwrap_or_else(|| OsString::from("printenv"));
    eprintln!("{}: {}", argv0.to_string_lossy(), message);
    eprintln!("Try '{} --help' for more information.", argv0.to_string_lossy());
    std::process::exit(2)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut null = false;
    let mut end_options = false;
    let mut vars: Vec<OsString> = Vec::new();

    for arg in args {
        if !end_options {
            if arg == "--" {
                end_options = true;
                continue;
            }
            let bytes = arg.as_encoded_bytes();
            if bytes == b"-0" || bytes == b"--null" {
                null = true;
                continue;
            }
            if bytes.starts_with(b"-") && bytes.len() > 1 {
                usage_error(&format!("unrecognized option '{}'", arg.to_string_lossy()));
            }
        }
        vars.push(arg);
    }

    let separator: &[u8] = if null { b"\0" } else { b"\n" };
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut missing = false;

    if vars.is_empty() {
        for (key, value) in env::vars_os() {
            let _ = out.write_all(key.as_encoded_bytes());
            let _ = out.write_all(b"=");
            let _ = out.write_all(value.as_encoded_bytes());
            let _ = out.write_all(separator);
        }
    } else {
        for var in vars {
            if let Some(value) = env::var_os(&var) {
                let _ = out.write_all(value.as_encoded_bytes());
                let _ = out.write_all(separator);
            } else {
                missing = true;
            }
        }
    }

    if missing {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
