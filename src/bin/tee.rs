use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "tee (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: tee [OPTION]... [FILE]...\n\
Copy standard input to each FILE, and also to standard output.\n\
\n\
  -a, --append              append to the given FILEs, do not overwrite\n\
  -i, --ignore-interrupts   ignore interrupt signals\n\
  -p                        diagnose errors writing to non pipes\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    append: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut append = false;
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
                "-p" | "--output-error" => { continue; }
                _ => {}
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
    Ok(Options { append, files })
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
    loop {
        let n = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => { eprintln!("tee: read error: {}", e); had_error = true; break; }
        };
        let chunk = &buffer[..n];
        if let Err(e) = out.write_all(chunk) {
            eprintln!("tee: standard output: {}", e);
            had_error = true;
        }
        for (path, file) in &mut files {
            if let Err(e) = file.write_all(chunk) {
                eprintln!("tee: {}: {}", path.display(), e);
                had_error = true;
            }
        }
    }
    let _ = out.flush();
    for (_, file) in &mut files { let _ = file.flush(); }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
