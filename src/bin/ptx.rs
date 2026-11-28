use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

const VERSION: &str = "ptx (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: ptx [-w WIDTH] [FILE]...\n\
Produce a permuted index of the words on each input line.\n\
\n\
  -w, --width WIDTH   assume WIDTH is the width of the input lines\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.";

fn permute_line(line: &str, width: usize, out: &mut impl Write) -> io::Result<()> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.is_empty() {
        return Ok(());
    }

    let key_width = std::cmp::max(width / 2, 1);
    for (idx, word) in words.iter().enumerate() {
        let before = words[..idx].join(" ");
        let after = words[idx + 1..].join(" ");
        let column = std::cmp::max(key_width, word.chars().count());
        writeln!(out, "{}\t{:>column$}\t{}", before, word, after, column = column)?;
    }
    Ok(())
}

fn permute_reader<R: BufRead>(reader: R, width: usize, out: &mut impl Write) -> io::Result<()> {
    for line_res in reader.lines() {
        let line = line_res?;
        if !line.trim().is_empty() {
            permute_line(&line, width, out)?;
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut width = 72usize;
    let mut files = Vec::new();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        let value = if arg == "-w" || arg == "--width" {
            i += 1;
            match args.get(i) {
                Some(value) => Some(value.clone()),
                None => {
                    eprintln!("ptx: option '{}' requires an argument", arg);
                    std::process::exit(1);
                }
            }
        } else if let Some(v) = arg.strip_prefix("--width=") {
            Some(v.to_string())
        } else if arg.starts_with("-w") && arg.len() > 2 {
            Some(arg[2..].to_string())
        } else {
            None
        };

        if let Some(value) = value {
            match value.parse::<usize>() {
                Ok(w) if w > 0 => width = w,
                _ => {
                    eprintln!("ptx: invalid width '{}'", value);
                    std::process::exit(1);
                }
            }
        } else if arg == "--help" {
            println!("{}", HELP);
            return Ok(());
        } else if arg == "--version" {
            println!("{}", VERSION);
            return Ok(());
        } else if arg == "--" {
            files.extend(args[i + 1..].iter().cloned());
            break;
        } else if arg.starts_with('-') && arg != "-" {
            eprintln!("ptx: unrecognized option '{}'", arg);
            std::process::exit(1);
        } else {
            files.push(arg.clone());
        }
        i += 1;
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();

    if files.is_empty() {
        permute_reader(BufReader::new(io::stdin()), width, &mut out)?;
    } else {
        for name in &files {
            if name == "-" {
                permute_reader(BufReader::new(io::stdin()), width, &mut out)?;
            } else {
                let file = File::open(Path::new(name))?;
                permute_reader(BufReader::new(file), width, &mut out)?;
            }
        }
    }
    Ok(())
}
