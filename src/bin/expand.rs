use std::env;
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    tab_stops: Vec<usize>,
    initial: bool,
    files: Vec<PathBuf>,
}

fn parse_stops(s: &str) -> Result<Vec<usize>, String> {
    let mut stops = Vec::new();
    for part in s.split(',') {
        let n: usize = part
            .parse()
            .map_err(|_| format!("invalid tab stop: '{}'", part))?;
        if n == 0 {
            return Err("invalid tab stop: '0'".to_string());
        }
        stops.push(n);
    }
    if stops.is_empty() {
        return Err("invalid tab stop list".to_string());
    }
    Ok(stops)
}

fn parse_args() -> Result<Options, String> {
    let mut tab_stops = vec![8usize];
    let mut initial = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1).peekable();

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() {
                files.push(PathBuf::from(a));
            }
            break;
        } else if arg == "-t" || arg == "--tabs" {
            let val = args.next().ok_or("option requires an argument -- 't'")?;
            tab_stops = parse_stops(&val.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-t") {
            if rest.is_empty() {
                return Err("option requires an argument -- 't'".to_string());
            }
            tab_stops = parse_stops(rest)?;
        } else if let Some(val) = arg.strip_prefix("--tabs=") {
            tab_stops = parse_stops(val)?;
        } else if arg == "-i" || arg == "--initial" {
            initial = true;
        } else if arg == "--help" {
            println!("Usage: expand [OPTION]... [FILE]...");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("expand (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with('-') && arg.len() > 1 {
            return Err(format!("invalid option -- '{}'", arg.chars().nth(1).unwrap()));
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    Ok(Options { tab_stops, initial, files })
}

fn next_tab_stop(stops: &[usize], col: usize) -> usize {
    for &stop in stops {
        if stop > col {
            return stop;
        }
    }
    // A single tab stop is repeated; an explicit list is not.
    if stops.len() == 1 {
        let step = stops[0];
        return (col / step + 1) * step;
    }
    col + 1
}

fn process<R: Read, W: Write>(
    r: &mut R,
    w: &mut W,
    stops: &[usize],
    initial: bool,
) -> io::Result<()> {
    let mut buf = [0u8; 64 * 1024];
    let mut col = 0usize;
    let mut leading = true;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            match b {
                b'\t' => {
                    let stop = next_tab_stop(stops, col);
                    if !initial || leading {
                        for _ in col..stop {
                            w.write_all(b" ")?;
                        }
                    } else {
                        w.write_all(&[b])?;
                    }
                    col = stop;
                }
                b'\n' => {
                    w.write_all(&[b])?;
                    col = 0;
                    leading = true;
                }
                b' ' => {
                    w.write_all(&[b])?;
                    col += 1;
                }
                0x08 => {
                    w.write_all(&[b])?;
                    col = col.saturating_sub(1);
                    leading = false;
                }
                _ => {
                    w.write_all(&[b])?;
                    col += 1;
                    leading = false;
                }
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("expand: {}", e);
            return ExitCode::from(1);
        }
    };

    let files = if opts.files.is_empty() {
        vec![PathBuf::from("-")]
    } else {
        opts.files
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    for path in &files {
        let res = if path.as_os_str() == "-" {
            process(
                &mut io::stdin().lock(),
                &mut out,
                &opts.tab_stops,
                opts.initial,
            )
        } else {
            match File::open(path) {
                Ok(f) => process(
                    &mut BufReader::new(f),
                    &mut out,
                    &opts.tab_stops,
                    opts.initial,
                ),
                Err(e) => {
                    eprintln!("expand: {}: {}", path.display(), e);
                    had_error = true;
                    continue;
                }
            }
        };
        if let Err(e) = res {
            eprintln!("expand: {}: {}", path.display(), e);
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
