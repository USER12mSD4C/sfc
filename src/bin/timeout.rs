use std::env;
use std::ffi::OsString;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const VERSION: &str = "timeout (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: timeout [OPTION] DURATION COMMAND [ARG]...\n  or:  timeout [OPTION]\nStart COMMAND, and kill it if still running after DURATION.\n\n  -k, --kill-after=DURATION  also send a KILL signal if COMMAND is still\n                             running this long after the initial signal\n  -s, --signal=SIGNAL        specify the signal to be sent on timeout;\n                             SIGNAL may be a name like 'HUP' or a number\n  -f, --foreground           when not running timeout directly from a shell\n                             prompt, allow COMMAND to read from the TTY\n  -p, --preserve-status      exit with the same status as COMMAND, even when\n                             the command times out\n      --help     display this help and exit\n      --version  output version information and exit";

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
    let secs: f64 = num_str.parse().map_err(|_| format!("invalid duration: {}", s))?;
    if secs < 0.0 || !secs.is_finite() {
        return Err(format!("invalid duration: {}", s));
    }
    let nanos = secs * mult * 1_000_000_000.0;
    if nanos > u64::MAX as f64 {
        return Err(format!("invalid duration: {}", s));
    }
    Ok(Duration::from_nanos(nanos as u64))
}

fn parse_signal(s: &str) -> Result<i32, String> {
    let t = s.trim().to_ascii_uppercase();
    let t = t.strip_prefix("SIG").unwrap_or(&t);
    if let Ok(n) = t.parse::<i32>() { return Ok(n); }
    let n = match t {
        "HUP" => 1, "INT" => 2, "QUIT" => 3, "ILL" => 4, "TRAP" => 5, "ABRT" => 6, "BUS" => 7,
        "FPE" => 8, "KILL" => 9, "USR1" => 10, "SEGV" => 11, "USR2" => 12, "PIPE" => 13,
        "ALRM" => 14, "TERM" => 15, "STKFLT" => 16, "CHLD" => 17, "CONT" => 18, "STOP" => 19,
        "TSTP" => 20, "TTIN" => 21, "TTOU" => 22, "URG" => 23, "XCPU" => 24, "XFSZ" => 25,
        "VTALRM" => 26, "PROF" => 27, "WINCH" => 28, "IO" => 29, "PWR" => 30, "SYS" => 31,
        _ => return Err(format!("invalid signal '{}'", s)),
    };
    Ok(n)
}

fn main() {
    let args: Vec<OsString> = env::args_os().collect();
    let mut signal: i32 = libc::SIGTERM;
    let mut kill_after: Option<Duration> = None;
    let mut preserve_status = false;
    let mut foreground = false;
    let mut i = 1usize;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        if s == "--" { i += 1; break; }
        if s == "--help" { println!("{}", HELP); return; }
        if s == "--version" { println!("{}", VERSION); return; }
        if s == "-p" || s == "--preserve-status" { preserve_status = true; i += 1; continue; }
        if s == "-f" || s == "--foreground" { foreground = true; i += 1; continue; }
        if s == "-k" || s == "--kill-after" {
            i += 1;
            if i >= args.len() { eprintln!("timeout: option requires an argument -- 'k'"); std::process::exit(125); }
            let v = args[i].to_string_lossy();
            kill_after = Some(match parse_duration(&v) { Ok(d) => d, Err(_) => { eprintln!("timeout: invalid time interval '{}'", v); std::process::exit(125); } });
            i += 1; continue;
        }
        if let Some(v) = s.strip_prefix("--kill-after=") {
            kill_after = Some(match parse_duration(v) { Ok(d) => d, Err(_) => { eprintln!("timeout: invalid time interval '{}'", v); std::process::exit(125); } });
            i += 1; continue;
        }
        if s == "-s" || s == "--signal" {
            i += 1;
            if i >= args.len() { eprintln!("timeout: option requires an argument -- 's'"); std::process::exit(125); }
            let v = args[i].to_string_lossy();
            signal = match parse_signal(&v) { Ok(sg) => sg, Err(e) => { eprintln!("timeout: {}", e); std::process::exit(125); } };
            i += 1; continue;
        }
        if let Some(v) = s.strip_prefix("--signal=") {
            signal = match parse_signal(v) { Ok(sg) => sg, Err(e) => { eprintln!("timeout: {}", e); std::process::exit(125); } };
            i += 1; continue;
        }
        if s.starts_with('-') && s.len() > 1 {
            // try -SIGNAL
            let rest = &s[1..];
            if let Ok(sg) = parse_signal(rest) { signal = sg; i += 1; continue; }
            eprintln!("timeout: unrecognized option '{}'", s);
            std::process::exit(125);
        }
        break;
    }

    if i >= args.len() {
        eprintln!("timeout: missing operand");
        std::process::exit(125);
    }
    let dur_str = args[i].to_string_lossy();
    let dur = match parse_duration(&dur_str) { Ok(d) => d, Err(_) => { eprintln!("timeout: invalid time interval '{}'", dur_str); std::process::exit(125); } };
    i += 1;
    if i >= args.len() {
        eprintln!("timeout: missing operand");
        std::process::exit(125);
    }

    let cmd = &args[i];
    let cmd_args = &args[i + 1..];

    let mut command = Command::new(cmd);
    command.args(cmd_args);
    if !foreground {
        command.process_group(0);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("timeout: failed to run command '{}': {}", cmd.to_string_lossy(), e);
            if e.kind() == std::io::ErrorKind::NotFound { std::process::exit(127); }
            std::process::exit(126);
        }
    };

    let child_id = child.id() as i32;
    let sig2 = signal;
    let ka = kill_after;
    let fg = foreground;
    let timed_out = Arc::new(AtomicBool::new(false));
    let timer_timed_out = Arc::clone(&timed_out);
    thread::spawn(move || {
        thread::sleep(dur);
        timer_timed_out.store(true, Ordering::SeqCst);
        let target = if fg { child_id } else { -child_id };
        unsafe { libc::kill(target, sig2); }
        if let Some(kd) = ka {
            thread::sleep(kd);
            unsafe { libc::kill(target, libc::SIGKILL); }
        }
    });

    match child.wait() {
        Ok(status) => {
            if let Some(code) = status.code() {
                if timed_out.load(Ordering::SeqCst) && !preserve_status {
                    std::process::exit(124);
                }
                std::process::exit(code);
            } else if let Some(sig) = status.signal() {
                // GNU timeout reports 124 when the timeout signal terminates
                // the command, except for SIGKILL: that status stays 128+9 so
                // callers can tell the command was forcibly killed.
                if timed_out.load(Ordering::SeqCst)
                    && !preserve_status
                    && sig != libc::SIGKILL
                {
                    std::process::exit(124);
                }
                std::process::exit(128 + sig);
            } else {
                std::process::exit(1);
            }
        }
        Err(e) => { eprintln!("timeout: wait failed: {}", e); std::process::exit(1); }
    }
}
