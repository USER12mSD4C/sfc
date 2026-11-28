use std::env;
use std::fs::OpenOptions;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const VERSION: &str = "nohup (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: nohup COMMAND [ARG]...\n  or:  nohup OPTION\nRun COMMAND, ignoring hangup signals.\n\n      --help     display this help and exit\n      --version  output version information and exit";

fn is_tty_stdout() -> bool {
    unsafe { libc::isatty(1) == 1 }
}
fn is_tty_stderr() -> bool {
    unsafe { libc::isatty(2) == 1 }
}

fn open_nohup_out() -> Option<std::fs::File> {
    if let Ok(f) = OpenOptions::new().create(true).append(true).open("nohup.out") {
        eprintln!("nohup: ignoring input and appending output to 'nohup.out'");
        return Some(f);
    }
    if let Ok(home) = env::var("HOME") {
        let p = format!("{}/nohup.out", home);
        if let Ok(f) = OpenOptions::new().create(true).append(true).open(&p) {
            eprintln!("nohup: ignoring input and appending output to '{}'", p);
            return Some(f);
        }
    }
    None
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 2 {
        eprintln!("nohup: missing operand");
        eprintln!("Try 'nohup --help' for more information.");
        std::process::exit(125);
    }
    match args[1].to_string_lossy().as_ref() {
        "--help" => { println!("{}", HELP); return; }
        "--version" => { println!("{}", VERSION); return; }
        "--" => {
            if args.len() < 3 { eprintln!("nohup: missing operand"); std::process::exit(125); }
        }
        _ => {}
    }

    let cmd_idx = if args[1].to_string_lossy() == "--" { 2 } else { 1 };
    let cmd = &args[cmd_idx];
    let cmd_args = &args[cmd_idx + 1..];

    unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN); }

    let mut command = Command::new(cmd);
    command.args(cmd_args);

    // stdin: if tty, redirect from /dev/null
    let stdin_tty = unsafe { libc::isatty(0) == 1 };
    if stdin_tty {
        if let Ok(f) = std::fs::File::open("/dev/null") {
            command.stdin(Stdio::from(f));
        }
    }

    // stdout
    let stdout_tty = is_tty_stdout();
    let stderr_tty = is_tty_stderr();
    let mut stdout_file = None;
    if stdout_tty {
        if let Some(f) = open_nohup_out() {
            stdout_file = Some(f);
        } else {
            eprintln!("nohup: failed to open nohup.out");
            std::process::exit(125);
        }
    }
    if let Some(f) = stdout_file.as_ref() {
        match f.try_clone() {
            Ok(c) => { command.stdout(Stdio::from(c)); }
            Err(_) => { command.stdout(Stdio::null()); }
        }
    }
    if stderr_tty {
        if let Some(f) = stdout_file.as_ref() {
            match f.try_clone() {
                Ok(c) => { command.stderr(Stdio::from(c)); }
                Err(_) => { command.stderr(Stdio::null()); }
            }
        } else {
            // stdout not redirected to nohup.out (maybe not tty); redirect stderr to stdout
            command.stderr(Stdio::inherit());
        }
    }

    let err = command.exec();
    eprintln!("nohup: failed to run command '{}': {}", cmd.to_string_lossy(), err);
    if err.kind() == std::io::ErrorKind::NotFound { std::process::exit(127); }
    std::process::exit(126);
}
