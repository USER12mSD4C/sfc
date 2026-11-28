use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "tee (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: tee [OPTION]... [FILE]...\n\
Copy standard input to each FILE, and also to standard output.\n\
\n\
  -a, --append              append to the given FILEs, do not overwrite\n\
  -i, --ignore-interrupts   ignore interrupt signals\n\
  -p                        diagnose errors writing to non pipes\n\
      --output-error[=MODE]  set behavior on write error\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy)]
enum OutputErrorMode {
    Default,
    Warn,
    WarnNoPipe,
    NoFail,
    Exit,
    ExitNoPipe,
}

impl OutputErrorMode {
    fn parse(mode: &str) -> Result<Self, String> {
        match mode {
            "warn" => Ok(Self::Warn),
            "warn-nopipe" => Ok(Self::WarnNoPipe),
            "nofail" => Ok(Self::NoFail),
            "fail" | "exit" => Ok(Self::Exit),
            "exit-nopipe" => Ok(Self::ExitNoPipe),
            _ => Err(format!("invalid argument '{}' for '--output-error'", mode)),
        }
    }

    // Returns (diagnose the error, stop immediately, affect exit status).
    fn on_write_error(self) -> (bool, bool, bool) {
        match self {
            Self::NoFail => (false, false, false),
            Self::Exit | Self::ExitNoPipe => (true, true, true),
            Self::Default | Self::Warn | Self::WarnNoPipe => (true, false, true),
        }
    }
}

struct Options {
    append: bool,
    files: Vec<PathBuf>,
    error_mode: OutputErrorMode,
}

fn parse_args() -> Result<Options, String> {
    let mut append = false;
    let mut error_mode = OutputErrorMode::Default;
    let mut files = Vec::new();
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;
    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "--" => { end_of_opts = true; continue; }
                "--help" => { println!("{}", HELP); std::process::exit(0); }
                "--version" => { println!("{}", VERSION); std::process::exit(0); }
                "-a" | "--append" => { append = true; continue; }
                "-i" | "--ignore-interrupts" => { continue; }
                "-p" | "--output-error" => { error_mode = OutputErrorMode::WarnNoPipe; continue; }
                _ => {}
            }
            if let Some(mode) = arg.strip_prefix("--output-error=") {
                error_mode = OutputErrorMode::parse(mode)?;
                continue;
            }
            if arg.starts_with("--") { return Err(format!("unrecognized option '{}'", arg)); }
            for c in arg.chars().skip(1) {
                match c {
                    'a' => append = true,
                    'i' | 'p' => {}
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    Ok(Options { append, files, error_mode })
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("tee: {}", e); return ExitCode::from(1); }
    };
    let mut files: Vec<(PathBuf, File)> = Vec::new();
    let mut had_error = false;
    for path in &opts.files {
        let opened = if opts.append {
            OpenOptions::new().create(true).append(true).open(path)
        } else {
            File::create(path)
        };
        match opened {
            Ok(f) => files.push((path.clone(), f)),
            Err(e) => {
                eprintln!("tee: {}: {}", path.display(), e);
                had_error = true;
            }
        }
    }

    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut buffer = [0u8; 64 * 1024];
    let (diagnose, fatal, status_error) = opts.error_mode.on_write_error();
    loop {
        let n = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => { eprintln!("tee: read error: {}", e); had_error = true; break; }
        };
        let chunk = &buffer[..n];
        if let Err(e) = out.write_all(chunk) {
            if diagnose { eprintln!("tee: standard output: {}", e); }
            if status_error { had_error = true; }
            if fatal { return ExitCode::from(1); }
        }
        for (path, file) in &mut files {
            if let Err(e) = file.write_all(chunk) {
                if diagnose { eprintln!("tee: {}: {}", path.display(), e); }
                if status_error { had_error = true; }
                if fatal { return ExitCode::from(1); }
            }
        }
    }
    let _ = out.flush();
    for (_, file) in &mut files { let _ = file.flush(); }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
