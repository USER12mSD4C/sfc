use std::env;

const VERSION: &str = "kill (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: kill [-s SIGNAL | -SIGNAL] PID...\n\
  or:  kill -l [SIGNAL]...\n\
  or:  kill -t [SIGNAL]...\n\
Send signals to processes, or list signals.\n\
\n\
  -s, --signal=SIGNAL, -SIGNAL\n\
                   specify the name or number of the signal to be sent\n\
  -l, --list       list signal names, or convert signal names to/from numbers\n\
  -L, --table      list signal names and numbers in a table\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
SIGNAL may be a signal name like 'HUP', or a signal number like '1',\n\
or the exit status of a process terminated by a signal.\n\
PID is an integer; if negative it identifies a process group.";

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

struct Sig {
    num: i32,
    name: &'static str,
}

const SIGNALS: &[Sig] = &[
    Sig { num: 1, name: "HUP" },
    Sig { num: 2, name: "INT" },
    Sig { num: 3, name: "QUIT" },
    Sig { num: 4, name: "ILL" },
    Sig { num: 5, name: "TRAP" },
    Sig { num: 6, name: "ABRT" },
    Sig { num: 7, name: "BUS" },
    Sig { num: 8, name: "FPE" },
    Sig { num: 9, name: "KILL" },
    Sig { num: 10, name: "USR1" },
    Sig { num: 11, name: "SEGV" },
    Sig { num: 12, name: "USR2" },
    Sig { num: 13, name: "PIPE" },
    Sig { num: 14, name: "ALRM" },
    Sig { num: 15, name: "TERM" },
    Sig { num: 16, name: "STKFLT" },
    Sig { num: 17, name: "CHLD" },
    Sig { num: 18, name: "CONT" },
    Sig { num: 19, name: "STOP" },
    Sig { num: 20, name: "TSTP" },
    Sig { num: 21, name: "TTIN" },
    Sig { num: 22, name: "TTOU" },
    Sig { num: 23, name: "URG" },
    Sig { num: 24, name: "XCPU" },
    Sig { num: 25, name: "XFSZ" },
    Sig { num: 26, name: "VTALRM" },
    Sig { num: 27, name: "PROF" },
    Sig { num: 28, name: "WINCH" },
    Sig { num: 29, name: "POLL" },
    Sig { num: 30, name: "PWR" },
    Sig { num: 31, name: "SYS" },
    Sig { num: 34, name: "RTMIN" },
    Sig { num: 35, name: "RTMIN+1" },
    Sig { num: 36, name: "RTMIN+2" },
    Sig { num: 37, name: "RTMIN+3" },
    Sig { num: 38, name: "RTMIN+4" },
    Sig { num: 39, name: "RTMIN+5" },
    Sig { num: 40, name: "RTMIN+6" },
    Sig { num: 41, name: "RTMIN+7" },
    Sig { num: 42, name: "RTMIN+8" },
    Sig { num: 43, name: "RTMIN+9" },
    Sig { num: 44, name: "RTMIN+10" },
    Sig { num: 45, name: "RTMIN+11" },
    Sig { num: 46, name: "RTMIN+12" },
    Sig { num: 47, name: "RTMIN+13" },
    Sig { num: 48, name: "RTMIN+14" },
    Sig { num: 49, name: "RTMIN+15" },
    Sig { num: 50, name: "RTMAX-14" },
    Sig { num: 51, name: "RTMAX-13" },
    Sig { num: 52, name: "RTMAX-12" },
    Sig { num: 53, name: "RTMAX-11" },
    Sig { num: 54, name: "RTMAX-10" },
    Sig { num: 55, name: "RTMAX-9" },
    Sig { num: 56, name: "RTMAX-8" },
    Sig { num: 57, name: "RTMAX-7" },
    Sig { num: 58, name: "RTMAX-6" },
    Sig { num: 59, name: "RTMAX-5" },
    Sig { num: 60, name: "RTMAX-4" },
    Sig { num: 61, name: "RTMAX-3" },
    Sig { num: 62, name: "RTMAX-2" },
    Sig { num: 63, name: "RTMAX-1" },
    Sig { num: 64, name: "RTMAX" },
];

fn normalize_signal_name(s: &str) -> String {
    let mut up = s.to_ascii_uppercase();
    if let Some(rest) = up.strip_prefix("SIG") {
        up = rest.to_string();
    }
    up
}

fn parse_signal(s: &str) -> Result<i32, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("empty signal".to_string());
    }
    // numeric
    if let Ok(n) = t.parse::<i32>() {
        if n == 0 {
            return Ok(0);
        }
        // Handle exit-status-encoded signals (128+sig) like GNU kill -l accepts
        if n > 128 && n < 128 + 65 {
            return Ok(n - 128);
        }
        if n < 0 {
            // negative: -n means signal n in some contexts, but here ambiguous; treat as number
            return Ok(-n);
        }
        // verify it's known or just accept
        if SIGNALS.iter().any(|sig| sig.num == n) || (1..=64).contains(&n) {
            return Ok(n);
        }
        return Err(format!("invalid signal '{}'", s));
    }
    let norm = normalize_signal_name(t);
    // GNU accepts both IO and POLL as names for signal 29, but lists POLL.
    if norm == "IO" {
        return Ok(29);
    }
    for sig in SIGNALS {
        if sig.name == norm {
            return Ok(sig.num);
        }
    }
    Err(format!("invalid signal '{}'", s))
}

fn signal_name(num: i32) -> Option<&'static str> {
    for sig in SIGNALS {
        if sig.num == num {
            return Some(sig.name);
        }
    }
    None
}

fn list_signals(args: &[String]) {
    if args.is_empty() {
        // GNU `kill -l` lists only the ordinary signals (1..31) and wraps
        // names so that no line exceeds 79 columns.
        let mut line = String::new();
        let mut lines: Vec<String> = Vec::new();
        for sig in SIGNALS.iter().filter(|s| s.num <= 31) {
            if !line.is_empty() && line.len() + 1 + sig.name.len() > 79 {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(sig.name);
        }
        if !line.is_empty() {
            lines.push(line);
        }
        for line in lines {
            println!("{line}");
        }
        return;
    }
    for a in args {
        if let Ok(n) = a.parse::<i32>() {
            let sig = if n > 128 { n - 128 } else { n };
            if sig == 0 {
                println!("0");
            } else if let Some(name) = signal_name(sig) {
                println!("{}", name);
            } else if (1..=64).contains(&sig) {
                println!("{}", sig);
            } else {
                eprintln!("kill: invalid signal '{}'", a);
                std::process::exit(1);
            }
        } else {
            match parse_signal(a) {
                Ok(n) => println!("{}", n),
                Err(e) => { eprintln!("kill: {}", e); std::process::exit(1); }
            }
        }
    }
}

fn print_table() {
    // GNU `kill -L`: seven entries per row, "%2d %-7s" cells separated by
    // one space, with a trailing space left on the final partial row.
    let mut line = String::new();
    for (i, sig) in SIGNALS.iter().filter(|s| s.num <= 31).enumerate() {
        if i > 0 {
            if i % 7 == 0 {
                println!("{}", line.trim_end());
                line.clear();
            } else {
                line.push(' ');
            }
        }
        line.push_str(&format!("{:2} {:<7}", sig.num, sig.name));
    }
    if !line.is_empty() {
        println!("{line} ");
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut signal: Option<i32> = None;
    let mut mode_list = false;
    let mut mode_table = false;
    let mut pids: Vec<String> = Vec::new();
    let mut i = 0;
    let mut end_of_opts = false;

    while i < args.len() {
        let arg = &args[i];
        if !end_of_opts && arg == "--" {
            end_of_opts = true;
            i += 1;
            continue;
        }
        if !end_of_opts && arg == "--help" {
            println!("{}", HELP);
            return;
        }
        if !end_of_opts && arg == "--version" {
            println!("{}", VERSION);
            return;
        }
        if !end_of_opts && (arg == "-l" || arg == "--list") {
            mode_list = true;
            i += 1;
            // remaining args may be signal names/numbers for -l
            while i < args.len() {
                pids.push(args[i].clone());
                i += 1;
            }
            break;
        }
        if !end_of_opts && (arg == "-L" || arg == "--table") {
            mode_table = true;
            i += 1;
            continue;
        }
        if !end_of_opts && (arg == "-s" || arg == "--signal") {
            i += 1;
            if i >= args.len() {
                eprintln!("kill: {}: option requires an argument", arg);
                std::process::exit(1);
            }
            match parse_signal(&args[i]) {
                Ok(n) => signal = Some(n),
                Err(e) => { eprintln!("kill: {}", e); std::process::exit(1); }
            }
            i += 1;
            continue;
        }
        if !end_of_opts && arg.starts_with("--signal=") {
            let val = &arg["--signal=".len()..];
            match parse_signal(val) {
                Ok(n) => signal = Some(n),
                Err(e) => { eprintln!("kill: {}", e); std::process::exit(1); }
            }
            i += 1;
            continue;
        }
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            // Could be -SIGNAL or -lSIGNAL
            let rest = &arg[1..];
            if rest == "l" || rest.starts_with('l') && rest.len() > 1 {
                mode_list = true;
                if rest.len() > 1 {
                    pids.push(rest[1..].to_string());
                }
                i += 1;
                while i < args.len() { pids.push(args[i].clone()); i += 1; }
                break;
            }
            if rest == "L" {
                mode_table = true;
                i += 1;
                continue;
            }
            // Try as -SIGNAL
            let sig_str = rest;
            // Avoid treating negative PID like -1 as signal when it parses as signal? 
            // GNU kill: -9 is signal, -1 as pid is pid. If it looks like signal name/num, prefer signal if no pids yet?
            if let Ok(n) = parse_signal(sig_str) {
                // If it's a plain negative-number-like? "-1" - could be signal HUP? no, -1 is SIGHUP on some systems? 
                // GNU: `kill -1 pid` sends HUP. `kill -l -1`? 
                signal = Some(n);
                i += 1;
                continue;
            }
            // fall through as pid?
            pids.push(arg.clone());
            i += 1;
            continue;
        }
        pids.push(arg.clone());
        i += 1;
    }

    if mode_table {
        print_table();
        return;
    }
    if mode_list {
        list_signals(&pids);
        return;
    }

    let sig = signal.unwrap_or(15); // TERM
    if pids.is_empty() {
        eprintln!("kill: usage: kill [-s sigspec | -n signum | -sigspec] pid | jobspec ... or kill -l [sigspec]");
        std::process::exit(1);
    }

    let mut failed = false;
    for p in &pids {
        let pid: i32 = match p.parse() {
            Ok(v) => v,
            Err(_) => {
                eprintln!("kill: invalid process id: '{}'", p);
                failed = true;
                continue;
            }
        };
        let rc = unsafe { kill(pid, sig) };
        if rc != 0 {
            let err = std::io::Error::last_os_error();
            eprintln!("kill: ({}) - {}", p, err);
            failed = true;
        }
    }
    if failed {
        std::process::exit(1);
    }
}
