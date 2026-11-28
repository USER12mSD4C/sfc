use std::env;
use std::process::{Command, ExitCode};

const VERSION: &str = "runcon (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: runcon [CONTEXT] COMMAND [ARG]...\n\
Run COMMAND in the given SELinux context.\n\
\n\
The context is accepted and ignored when SELinux is unavailable.\n\
\n\
  -c, --compute      compute the process transition (no-op here)\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

fn looks_like_context(arg: &str) -> bool {
    let parts: Vec<&str> = arg.split(':').collect();
    parts.len() >= 3 && parts.iter().all(|part| !part.is_empty())
}

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();

    if args.first().map(|s| s.as_str()) == Some("--help") {
        println!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    if args.first().map(|s| s.as_str()) == Some("--version") {
        println!("{}", VERSION);
        return ExitCode::SUCCESS;
    }
    if matches!(args.first().map(|s| s.as_str()), Some("-c") | Some("--compute")) {
        args.remove(0);
    }
    if args.first().map_or(false, |arg| looks_like_context(arg)) {
        args.remove(0);
    }

    if args.is_empty() {
        eprintln!("runcon: missing command");
        return ExitCode::from(1);
    }

    let mut command = Command::new(&args[0]);
    command.args(&args[1..]);
    match command.status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(e) => {
            eprintln!("runcon: {}: {}", args[0], e);
            ExitCode::from(127)
        }
    }
}
