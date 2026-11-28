use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "mkdir (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: mkdir [OPTION]... DIRECTORY...\n\
Create the DIRECTORY(ies), if they do not already exist.\n\
\n\
  -m, --mode=MODE   set file mode (as in chmod), not a=rwx - umask\n\
  -p, --parents     no error if existing, make parent directories as needed\n\
  -v, --verbose     print a message for each created directory\n\
      --help        display this help and exit\n\
      --version     output version information and exit";

struct Options {
    parents: bool,
    verbose: bool,
    mode: Option<u32>,
    dirs: Vec<OsString>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        parents: false,
        verbose: false,
        mode: None,
        dirs: Vec::new(),
    };
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;

    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => {
                    println!("{}", HELP);
                    std::process::exit(0);
                }
                "--version" => {
                    println!("{}", VERSION);
                    std::process::exit(0);
                }
                "--parents" => opts.parents = true,
                "--verbose" => opts.verbose = true,
                "--mode" => {
                    let value = args.next().ok_or("option '--mode' requires an argument")?;
                    opts.mode = Some(parse_mode(&value.to_string_lossy())?);
                }
                _ if s.starts_with("--mode=") => {
                    opts.mode = Some(parse_mode(&s["--mode=".len()..])?);
                }
                _ => {
                    for c in s.chars().skip(1) {
                        match c {
                            'p' => opts.parents = true,
                            'v' => opts.verbose = true,
                            'm' => {
                                let value = args.next().ok_or("option '-m' requires an argument")?;
                                opts.mode = Some(parse_mode(&value.to_string_lossy())?);
                            }
                            _ => return Err(format!("invalid option -- '{}'", c)),
                        }
                    }
                }
            }
        } else {
            opts.dirs.push(arg);
        }
    }

    if opts.dirs.is_empty() {
        return Err("missing operand".into());
    }
    Ok(opts)
}

fn parse_mode(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(format!("invalid mode: '{}'", s));
    }
    let mode = u32::from_str_radix(s, 8).map_err(|_| format!("invalid mode: '{}'", s))?;
    if mode > 0o7777 {
        return Err(format!("invalid mode: '{}'", s));
    }
    Ok(mode)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("mkdir: {}", e);
            eprintln!("Try 'mkdir --help' for more information.");
            return ExitCode::from(1);
        }
    };

    let mut had_error = false;
    for dir in &opts.dirs {
        let path = PathBuf::from(dir);
        let existed = path.is_dir();
        let mut builder = fs::DirBuilder::new();
        builder.recursive(opts.parents);
        if let Err(e) = builder.create(&path) {
            if !(opts.parents && path.is_dir()) {
                eprintln!("mkdir: cannot create directory '{}': {}", path.display(), e);
                had_error = true;
            }
            continue;
        }
        if let Some(mode) = opts.mode {
            // With -p, GNU applies -m only to a newly created final directory.
            if !(opts.parents && existed) {
                if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(mode)) {
                    eprintln!(
                        "mkdir: cannot change permissions of '{}': {}",
                        path.display(),
                        e
                    );
                    had_error = true;
                }
            }
        }
        if opts.verbose && !existed {
            println!("mkdir: created directory '{}'", path.display());
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
