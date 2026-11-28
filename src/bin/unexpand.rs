use std::env;
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    tab_stops: Vec<usize>,
    all: bool,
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
    let mut all = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1).peekable();

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() {
                files.push(PathBuf::from(a));
            }
            break;
        } else if arg == "-a" || arg == "--all" {
            all = true;
        } else if arg == "-t" || arg == "--tabs" {
            let val = args.next().ok_or("option requires an argument -- 't'")?;
            tab_stops = parse_stops(&val.to_string_lossy())?;
            all = true; // GNU: a tab stop list implies -a
        } else if let Some(rest) = arg.strip_prefix("-t") {
            if rest.is_empty() {
                return Err("option requires an argument -- 't'".to_string());
            }
            tab_stops = parse_stops(rest)?;
            all = true;
        } else if let Some(val) = arg.strip_prefix("--tabs=") {
            tab_stops = parse_stops(val)?;
            all = true;
        } else if arg == "-f" || arg == "--first-only" {
            all = false;
        } else if arg == "--help" {
            println!("Usage: unexpand [OPTION]... [FILE]...");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("unexpand (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars();
            while let Some(c) = chars.next() {
                match c {
                    'a' => all = true,
                    'f' => all = false,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    Ok(Options {
        tab_stops,
        all,
        files,
    })
}

fn next_tab_stop(stops: &[usize], col: usize) -> Option<usize> {
    for &stop in stops {
        if stop > col {
            return Some(stop);
        }
    }
    // A single tab stop is repeated; an explicit list is used verbatim.
    if stops.len() == 1 {
        let step = stops[0];
        return Some((col / step + 1) * step);
    }
    None
}

// Write a run of spaces that started at `start_col`, replacing stretches that
// reach a tab stop with tabs.
fn write_spaces<W: Write>(
    w: &mut W,
    count: usize,
    start_col: usize,
    stops: &[usize],
) -> io::Result<()> {
    let mut col = start_col;
    let mut left = count;
    let mut plan: Vec<usize> = Vec::new();
    while left > 0 {
        let Some(stop) = next_tab_stop(stops, col) else { break };
        let need = stop - col;
        if need <= left {
            plan.push(need);
            left -= need;
            col = stop;
        } else {
            break;
        }
    }

    // GNU only replaces a run when tabs actually save columns.
    if plan.iter().sum::<usize>() > plan.len() {
        for _ in &plan {
            w.write_all(b"\t")?;
        }
    } else {
        for _ in 0..count - left {
            w.write_all(b" ")?;
        }
    }
    for _ in 0..left {
        w.write_all(b" ")?;
    }
    Ok(())
}

fn process<R: Read, W: Write>(
    r: &mut R,
    w: &mut W,
    opts: &Options,
) -> io::Result<()> {
    let mut buf = [0u8; 64 * 1024];
    let mut col = 0usize;
    let mut pending = 0usize;
    let mut pending_col = 0usize;
    let mut at_line_start = true;

    let flush = |w: &mut W, pending: usize, pending_col: usize| -> io::Result<()> {
        if pending > 0 {
            write_spaces(w, pending, pending_col, &opts.tab_stops)?;
        }
        Ok(())
    };

    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b' ' && (opts.all || at_line_start) {
                if pending == 0 {
                    pending_col = col;
                }
                pending += 1;
                col += 1;
                continue;
            }

            flush(w, pending, pending_col)?;
            pending = 0;
            w.write_all(&[b])?;
            match b {
                b'\n' => {
                    col = 0;
                    at_line_start = true;
                }
                0x08 => {
                    col = col.saturating_sub(1);
                    at_line_start = false;
                }
                _ => {
                    col += 1;
                    at_line_start = false;
                }
            }
        }
    }
    flush(w, pending, pending_col)?;
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("unexpand: {}", e);
            return ExitCode::from(1);
        }
    };

    let files = if opts.files.is_empty() {
        vec![PathBuf::from("-")]
    } else {
        opts.files.clone()
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    for path in &files {
        let res = if path.as_os_str() == "-" {
            process(&mut io::stdin().lock(), &mut out, &opts)
        } else {
            match File::open(path) {
                Ok(f) => process(&mut BufReader::new(f), &mut out, &opts),
                Err(e) => {
                    eprintln!("unexpand: {}: {}", path.display(), e);
                    had_error = true;
                    continue;
                }
            }
        };
        if let Err(e) = res {
            eprintln!("unexpand: {}: {}", path.display(), e);
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
