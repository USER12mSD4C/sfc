use std::env;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn parse_duration(s: &str) -> Result<Duration, String> {
    if s.is_empty() {
        return Err("empty duration".to_string());
    }
    let (num_str, mult) = match s.as_bytes().last().copied() {
        Some(b's') if !s.ends_with("ms") => (&s[..s.len() - 1], 1.0f64),
        Some(b'm') => (&s[..s.len() - 1], 60.0f64),
        Some(b'h') => (&s[..s.len() - 1], 3600.0f64),
        Some(b'd') => (&s[..s.len() - 1], 86400.0f64),
        Some(c) if c.is_ascii_digit() || c == b'.' => (s, 1.0f64),
        _ => return Err(format!("invalid duration: {}", s)),
    };
    let secs: f64 = num_str
        .parse()
        .map_err(|_| format!("invalid duration: {}", s))?;
    if secs < 0.0 || !secs.is_finite() {
        return Err(format!("invalid duration: {}", s));
    }
    let nanos = secs * mult * 1_000_000_000.0;
    if nanos > u64::MAX as f64 {
        return Err(format!("invalid duration: {}", s));
    }
    Ok(Duration::from_nanos(nanos as u64))
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 3 {
        eprintln!("Usage: timeout <duration> <command> [arguments ...]");
        std::process::exit(125);
    }

    let sec_str = args[1].to_string_lossy();
    let dur = match parse_duration(&sec_str) {
        Ok(d) => d,
        Err(_) => {
            eprintln!("timeout: invalid time interval '{}'", sec_str);
            std::process::exit(125);
        }
    };

    let cmd = &args[2];
    let cmd_args = &args[3..];

    let mut child = match Command::new(cmd).args(cmd_args).spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("timeout: failed to run command '{}': {}", cmd.to_string_lossy(), e);
            if e.kind() == std::io::ErrorKind::NotFound {
                std::process::exit(127);
            }
            std::process::exit(126);
        }
    };

    let child_id = child.id();

    thread::spawn(move || {
        thread::sleep(dur);
        unsafe {
            libc::kill(child_id as libc::pid_t, libc::SIGTERM);
        }
    });

    match child.wait() {
        Ok(status) => {
            if let Some(code) = status.code() {
                std::process::exit(code);
            } else if let Some(signal) = status.signal() {
                if signal == libc::SIGTERM {
                    std::process::exit(124);
                } else {
                    std::process::exit(128 + signal);
                }
            } else {
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("timeout: wait failed: {}", e);
            std::process::exit(1);
        }
    }
}
