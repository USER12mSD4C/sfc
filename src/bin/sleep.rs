use std::env;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

const VERSION: &str = "sleep (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: sleep NUMBER[SUFFIX]...\n  or:  sleep OPTION\nPause for NUMBER seconds.  SUFFIX may be 's' for seconds (the default),\n'm' for minutes, 'h' for hours or 'd' for days.  NUMBER need not be an\ninteger.  Given two or more arguments, pause for the amount of time\nspecified by the sum of their values.\n\n      --help     display this help and exit\n      --version  output version information and exit";

fn parse_duration(s: &str) -> Result<f64, ()> {
    if s.is_empty() { return Err(()); }
    let (num_str, mult) = match s.as_bytes().last().copied() {
        Some(b's') if !s.ends_with("ms") => (&s[..s.len()-1], 1.0f64),
        Some(b'm') => (&s[..s.len()-1], 60.0f64),
        Some(b'h') => (&s[..s.len()-1], 3600.0f64),
        Some(b'd') => (&s[..s.len()-1], 86400.0f64),
        Some(c) if c.is_ascii_digit() || c == b'.' => (s, 1.0f64),
        _ => return Err(()),
    };
    let v: f64 = num_str.parse().map_err(|_| ())?;
    if !v.is_finite() || v < 0.0 { return Err(()); }
    Ok(v * mult)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("sleep: missing operand");
        return ExitCode::from(1);
    }
    let mut total: f64 = 0.0;
    for a in &args {
        match a.as_str() {
            "--help" => { println!("{}", HELP); return ExitCode::SUCCESS; }
            "--version" => { println!("{}", VERSION); return ExitCode::SUCCESS; }
            _ => {}
        }
        match parse_duration(a) {
            Ok(secs) => total += secs,
            Err(_) => { eprintln!("sleep: invalid time interval '{}'", a); return ExitCode::from(1); }
        }
    }
    if total.is_sign_negative() || !total.is_finite() { return ExitCode::from(1); }
    let nanos = total * 1_000_000_000.0;
    if nanos > u64::MAX as f64 { thread::sleep(Duration::from_secs(u64::MAX / 2)); }
    else { thread::sleep(Duration::from_nanos(nanos as u64)); }
    ExitCode::SUCCESS
}
