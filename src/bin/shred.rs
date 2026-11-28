use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    remove: bool,
    iterations: u32,
    verbose: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        remove: false,
        iterations: 3,
        verbose: false,
        files: Vec::new(),
    };
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;

    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--remove" | "--unlink" | "-u" => opts.remove = true,
                "--verbose" | "-v" => opts.verbose = true,
                "--force" | "-f" => {}
                "--zero" | "-z" => {}
                "--help" => {
                    println!("Usage: shred [OPTION]... FILE...");
                    std::process::exit(0);
                }
                "--version" => {
                    println!("shred (sfc coreutils) 1.6.0");
                    std::process::exit(0);
                }
                "--iterations" => {
                    let value = args.next().ok_or("option '--iterations' requires an argument")?;
                    opts.iterations = value
                        .to_string_lossy()
                        .parse()
                        .map_err(|_| format!("invalid number of iterations: {}", value.to_string_lossy()))?;
                }
                _ if s.starts_with("--iterations=") => {
                    opts.iterations = s["--iterations=".len()..]
                        .parse()
                        .map_err(|_| format!("invalid number of iterations: {}", s))?;
                }
                _ => {
                    for c in s.chars().skip(1) {
                        match c {
                            'u' => opts.remove = true,
                            'v' => opts.verbose = true,
                            'f' | 'z' => {}
                            'n' => {
                                let value = args
                                    .next()
                                    .ok_or("option '-n' requires an argument")?;
                                opts.iterations = value
                                    .to_string_lossy()
                                    .parse()
                                    .map_err(|_| {
                                        format!(
                                            "invalid number of iterations: {}",
                                            value.to_string_lossy()
                                        )
                                    })?;
                                break;
                            }
                            _ => return Err(format!("invalid option -- '{}'", c)),
                        }
                    }
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }

    if opts.files.is_empty() {
        return Err("missing file operand".into());
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("shred: {}", e);
            return ExitCode::from(1);
        }
    };

    let mut urandom = match fs::File::open("/dev/urandom") {
        Ok(f) => f,
        Err(e) => {
            eprintln!("shred: cannot open /dev/urandom: {}", e);
            return ExitCode::from(1);
        }
    };
    let mut rand_buf = [0u8; 64 * 1024];
    let mut had_error = false;

    for path in &opts.files {
        let size = match fs::metadata(path) {
            Ok(m) => m.len(),
            Err(e) => {
                eprintln!("shred: cannot stat '{}': {}", path.display(), e);
                had_error = true;
                continue;
            }
        };
        let mut f = match OpenOptions::new().write(true).open(path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("shred: failed to open '{}' for writing: {}", path.display(), e);
                had_error = true;
                continue;
            }
        };

        for _ in 0..opts.iterations {
            if let Err(e) = f.seek(SeekFrom::Start(0)) {
                eprintln!("shred: failed to seek '{}': {}", path.display(), e);
                had_error = true;
                break;
            }
            let mut written = 0u64;
            while written < size {
                let n = (rand_buf.len() as u64).min(size - written) as usize;
                if let Err(e) = urandom.read_exact(&mut rand_buf[..n]) {
                    eprintln!("shred: failed to read /dev/urandom: {}", e);
                    had_error = true;
                    break;
                }
                if let Err(e) = f.write_all(&rand_buf[..n]) {
                    eprintln!("shred: failed to write '{}': {}", path.display(), e);
                    had_error = true;
                    break;
                }
                written += n as u64;
            }
            if had_error {
                break;
            }
        }

        if let Err(e) = f.sync_all() {
            eprintln!("shred: failed to sync '{}': {}", path.display(), e);
            had_error = true;
        }
        drop(f);

        if opts.verbose {
            println!("shredded '{}'", path.display());
        }
        // GNU shred keeps the file by default; -u removes it.
        if opts.remove {
            if let Err(e) = fs::remove_file(path) {
                eprintln!("shred: failed to remove '{}': {}", path.display(), e);
                had_error = true;
            }
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
