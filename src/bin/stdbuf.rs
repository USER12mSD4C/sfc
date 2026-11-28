use std::env;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = "stdbuf (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: stdbuf OPTION... COMMAND\n\
Run COMMAND, with modified buffering operations for its standard streams.\n\
\n\
  -i, --input=MODE   adjust standard input stream buffering\n\
  -o, --output=MODE  adjust standard output stream buffering\n\
  -e, --error=MODE   adjust standard error stream buffering\n\
      --help         display this help and exit\n\
      --version      output version information and exit\n\
\n\
If MODE is 'L' the corresponding stream will be line buffered (invalid for\n\
input).  If MODE is '0' the stream will be unbuffered.  Otherwise MODE is a\n\
number, optionally followed by a unit suffix (KB, K, MB, M, ...).\n";

#[derive(Clone, Copy)]
enum Stream {
    Input,
    Output,
    Error,
}

impl Stream {
    fn var(self) -> &'static str {
        match self {
            Stream::Input => "_STDBUF_I",
            Stream::Output => "_STDBUF_O",
            Stream::Error => "_STDBUF_E",
        }
    }
}

fn usage_error(msg: &str) -> ! {
    eprintln!("stdbuf: {msg}");
    eprintln!("Try 'stdbuf --help' for more information.");
    std::process::exit(125);
}

fn invalid_mode(mode: &str) -> ! {
    eprintln!("stdbuf: invalid mode '{mode}'");
    std::process::exit(125);
}

fn parse_size(text: &str) -> Result<usize, ()> {
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return Err(());
    }
    let split = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (number, suffix) = trimmed.split_at(split);
    if number.is_empty() {
        return Err(());
    }
    let n: usize = number.parse().map_err(|_| ())?;
    let multiplier: usize = match suffix {
        "" | "0" => 1,
        "k" | "KB" => 1_000,
        "K" | "KiB" => 1024,
        "MB" => 1_000_000,
        "M" | "MiB" => 1024 * 1024,
        "GB" => 1_000_000_000,
        "G" | "GiB" => 1024 * 1024 * 1024,
        "TB" => 1_000_000_000_000,
        "T" | "TiB" => 1024_usize.pow(4),
        "PB" => 1_000_000_000_000_000,
        "P" | "PiB" => 1024_usize.pow(5),
        "EB" => 1_000_000_000_000_000_000,
        "E" | "EiB" => 1024_usize.pow(6),
        "ZB" => 10_usize.pow(21),
        "Z" | "ZiB" => 1024_usize.pow(7),
        "YB" => 10_usize.pow(24),
        "Y" | "YiB" => 1024_usize.pow(8),
        _ => return Err(()),
    };
    n.checked_mul(multiplier).ok_or(())
}

fn set_mode(stream: Stream, mode: &str) {
    let value = if mode == "L" {
        "L".to_string()
    } else {
        match parse_size(mode) {
            Ok(size) => size.to_string(),
            Err(()) => invalid_mode(mode),
        }
    };
    env::set_var(stream.var(), value);
}

fn find_libstdbuf() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("libstdbuf.so"));
        }
    }
    let argv0 = env::args().next().unwrap_or_default();
    if argv0.contains('/') {
        if let Some(dir) = Path::new(&argv0).parent() {
            candidates.push(dir.join("libstdbuf.so"));
        }
    }
    for dir in [
        "/usr/libexec/coreutils",
        "/usr/bin",
        "/usr/lib/x86_64-linux-gnu",
        "/lib/x86_64-linux-gnu",
    ] {
        candidates.push(Path::new(dir).join("libstdbuf.so"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut modes: Vec<(Stream, String)> = Vec::new();
    let mut i = 0;
    let mut options_done = false;

    while i < args.len() {
        let arg = &args[i];
        if options_done || !arg.starts_with('-') || arg == "-" {
            break;
        }
        if arg == "--" {
            i += 1;
            options_done = true;
            continue;
        }
        match arg.as_str() {
            "--help" => {
                print!("{HELP}");
                return;
            }
            "--version" => {
                println!("{VERSION}");
                return;
            }
            _ => {}
        }

        let (option, attached) = if arg.starts_with("--") {
            match arg.split_once('=') {
                Some((name, value)) => (name.to_string(), Some(value.to_string())),
                None => (arg.clone(), None),
            }
        } else {
            (arg.clone(), None)
        };

        let mut chars = option.chars().peekable();
        if option.starts_with("--") {
            let stream = match option.as_str() {
                "--input" => Stream::Input,
                "--output" => Stream::Output,
                "--error" => Stream::Error,
                _ => usage_error(&format!("unrecognized option '{option}'")),
            };
            let value = match attached {
                Some(v) => v,
                None => {
                    i += 1;
                    args.get(i).cloned().unwrap_or_default()
                }
            };
            modes.push((stream, value));
            i += 1;
            continue;
        }

        chars.next();
        if let Some(c) = chars.next() {
            let stream = match c {
                'i' => Stream::Input,
                'o' => Stream::Output,
                'e' => Stream::Error,
                _ => {
                    eprintln!("stdbuf: invalid option -- '{c}'");
                    eprintln!("Try 'stdbuf --help' for more information.");
                    std::process::exit(125);
                }
            };
            let rest: String = chars.collect();
            let value = if !rest.is_empty() {
                rest
            } else {
                i += 1;
                args.get(i).cloned().unwrap_or_default()
            };
            modes.push((stream, value));
        }
        i += 1;
    }

    if i >= args.len() {
        usage_error("missing operand");
    }
    if modes.is_empty() {
        usage_error("you must specify a buffering mode option");
    }
    for (stream, mode) in &modes {
        if matches!(stream, Stream::Input) && mode == "L" {
            usage_error("line buffering standard input is meaningless");
        }
    }
    for (stream, mode) in &modes {
        set_mode(*stream, mode);
    }

    let lib = find_libstdbuf().unwrap_or_else(|| usage_error("failed to find 'libstdbuf.so'"));
    let mut preload = env::var("LD_PRELOAD").unwrap_or_default();
    if !preload.is_empty() {
        preload.push(':');
    }
    preload.push_str(&lib.to_string_lossy());
    env::set_var("LD_PRELOAD", preload);

    let error = Command::new(&args[i]).args(&args[i + 1..]).exec();
    let name = &args[i];
    match error.kind() {
        std::io::ErrorKind::NotFound => {
            eprintln!("stdbuf: failed to run command '{name}': No such file or directory");
            std::process::exit(127);
        }
        _ => {
            eprintln!("stdbuf: failed to run command '{name}': {error}");
            std::process::exit(126);
        }
    }
}
