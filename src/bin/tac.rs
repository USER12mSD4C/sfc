use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::ExitCode;

fn read_lines<R: BufRead>(mut reader: R, lines: &mut Vec<Vec<u8>>) -> io::Result<()> {
    loop {
        let mut line = Vec::new();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        lines.push(line);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().collect();
    let mut had_error = false;
    let mut out = io::stdout().lock();

    // GNU tac reverses each input separately, not the concatenation of all inputs.
    if args.len() <= 1 {
        let mut lines = Vec::new();
        if let Err(e) = read_lines(io::stdin().lock(), &mut lines) {
            eprintln!("tac: read error: {}", e);
            return ExitCode::from(1);
        }
        for line in lines.iter().rev() {
            let _ = out.write_all(line);
        }
        return ExitCode::from(0);
    }

    for arg in args.iter().skip(1) {
        let path = Path::new(arg);
        let mut lines = Vec::new();
        let res = if path.as_os_str() == "-" {
            read_lines(io::stdin().lock(), &mut lines)
        } else {
            match File::open(path) {
                Ok(f) => read_lines(BufReader::new(f), &mut lines),
                Err(e) => {
                    eprintln!(
                        "tac: failed to open '{}' for reading: {}",
                        path.display(),
                        e
                    );
                    had_error = true;
                    continue;
                }
            }
        };
        if let Err(e) = res {
            eprintln!("tac: error reading '{}': {}", path.display(), e);
            had_error = true;
            continue;
        }
        for line in lines.iter().rev() {
            if let Err(e) = out.write_all(line) {
                eprintln!("tac: write error: {}", e);
                return ExitCode::from(1);
            }
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
