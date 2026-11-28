use std::env;
use std::io::{self, BufRead};

const VERSION: &str = "factor (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: factor [NUMBER]...\n  or:  factor OPTION\nPrint the prime factors of each specified integer NUMBER.  If none\nare specified on the command line, read them from standard input.\n\n      --help     display this help and exit\n      --version  output version information and exit";

fn factorize(mut n: u64) {
    print!("{}:", n);
    if n < 2 { println!(); return; }
    while n % 2 == 0 { print!(" 2"); n /= 2; }
    let mut d: u64 = 3;
    while d.checked_mul(d).map_or(false, |dd| dd <= n) {
        while n % d == 0 { print!(" {}", d); n /= d; }
        d += 2;
    }
    if n > 1 { print!(" {}", n); }
    println!();
}

fn parse_u64(s: &str) -> Result<u64, ()> {
    let t = s.trim();
    if t.is_empty() { return Err(()); }
    let t = t.strip_prefix('+').unwrap_or(t);
    t.parse::<u64>().map_err(|_| ())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut nums: Vec<String> = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "--help" => { println!("{}", HELP); return; }
            "--version" => { println!("{}", VERSION); return; }
            "--" => {}
            s if s.starts_with('-') && s != "-" && s.parse::<i64>().is_err() => {
                eprintln!("factor: unrecognized option '{}'", s);
                std::process::exit(1);
            }
            _ => nums.push(arg.clone()),
        }
    }
    let mut failed = false;
    if nums.is_empty() {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = match line { Ok(l) => l, Err(_) => break };
            for token in line.split_whitespace() {
                match parse_u64(token) {
                    Ok(n) => factorize(n),
                    Err(_) => { eprintln!("factor: '{}' is not a valid positive integer", token); failed = true; }
                }
            }
        }
    } else {
        for arg in &nums {
            match parse_u64(arg) {
                Ok(n) => factorize(n),
                Err(_) => { eprintln!("factor: '{}' is not a valid positive integer", arg); failed = true; }
            }
        }
    }
    if failed { std::process::exit(1); }
}
