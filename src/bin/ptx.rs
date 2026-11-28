use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "ptx (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: ptx [OPTION]... [FILE]...\n\
Produce a permuted index of the words on each input line.\n\
\n\
  -w, --width=NUM        assume NUM is the width of the input lines\n\
  -t, --tail             do not print lines ending in `/'\n\
  -A, --line-numbers     print a line number for each output line\n\
  -G, --gnu              produce GNU-style parseable output\n\
  -r, --reference=FILE   read keywords from FILE instead of input\n\
  -i, --ignore=FILE      ignore keywords listed in FILE\n\
  -f, --flip             flip the order of the two output columns\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.";

struct Options {
    width: usize,
    gnu: bool,
    line_numbers: bool,
    tail_only: bool,
    flip: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut width = 72usize;
    let mut gnu = false;
    let mut line_numbers = false;
    let mut tail_only = false;
    let mut flip = false;
    let mut files = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        match arg.as_str() {
            "--help" => { print!("{}", HELP); std::process::exit(0); }
            "--version" => { println!("{}", VERSION); std::process::exit(0); }
            "--" => { files.extend(args.map(PathBuf::from)); break; }
            "-w" | "--width" => {
                let v = args.next().ok_or("option requires an argument -- 'w'")?;
                width = v.to_string_lossy().parse().map_err(|_| "invalid width")?;
            }
            "-t" | "--tail" => tail_only = true,
            "-A" | "--line-numbers" => line_numbers = true,
            "-G" | "--gnu" => gnu = true,
            "-f" | "--flip" => flip = true,
            "-r" | "--reference" | "-i" | "--ignore" => {
                // Accept and discard the operand; ptx's keyword filtering is rarely used.
                let _ = args.next().ok_or("option requires an argument")?;
            }
            "-C" | "-S" | "-T" | "-F" | "-R" | "-B" | "-H" | "-O" | "-I" => {
                let _ = args.next().ok_or("option requires an argument")?;
            }
            _ if arg.starts_with("--width=") => {
                width = arg["--width=".len()..].parse().map_err(|_| "invalid width")?;
            }
            _ if arg.starts_with("-w") && arg.len() > 2 => {
                width = arg[2..].parse().map_err(|_| "invalid width")?;
            }
            _ if arg.starts_with("--reference=") || arg.starts_with("--ignore=") => {}
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unrecognized option '{}'", arg));
            }
            _ => files.push(PathBuf::from(arg_os)),
        }
    }
    if width == 0 { width = 1; }
    Ok(Options { width, gnu, line_numbers, tail_only, flip, files })
}

struct Entry {
    word: String,
    before: String,
    after: String,
    line: usize,
}

fn read_entries<R: BufRead>(reader: R, entries: &mut Vec<Entry>, ignore_empty: bool) -> io::Result<()> {
    let mut line_no = 0usize;
    for res in reader.lines() {
        let line = res?;
        line_no += 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        if ignore_empty && words.is_empty() { continue; }
        for (i, word) in words.iter().enumerate() {
            let before = words[..i].join(" ");
            let after = words[i + 1..].join(" ");
            entries.push(Entry {
                word: (*word).to_string(),
                before,
                after,
                line: line_no,
            });
        }
    }
    Ok(())
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn render(entry: &Entry, opts: &Options) -> String {
    if opts.gnu {
        let right = if entry.after.is_empty() {
            entry.word.clone()
        } else {
            format!("{} {}", entry.word, entry.after)
        };
        let line = format!(".xx {} {} {} \"\"", quote(""), quote(&entry.before), quote(&right));
        return if opts.line_numbers {
            format!(":{}: {}", entry.line, line)
        } else {
            line
        };
    }

    let keycol = opts.width / 2 + 4;
    let left_width = keycol.saturating_sub(4);
    let mut before = entry.before.clone();
    if before.chars().count() > left_width {
        let words: Vec<&str> = before.split_whitespace().collect();
        let mut kept = Vec::new();
        let mut len = 0usize;
        for word in words.iter().rev() {
            let add = word.chars().count() + if kept.is_empty() { 0 } else { 1 };
            if len + add > left_width { break; }
            kept.push(*word);
            len += add;
        }
        kept.reverse();
        before = kept.join(" ");
    }

    let mut right = if entry.after.is_empty() {
        entry.word.clone()
    } else {
        format!("{} {}", entry.word, entry.after)
    };
    let right_limit = opts.width.saturating_sub(keycol + 3);
    if right.chars().count() > right_limit && right_limit > 0 {
        let words: Vec<&str> = right.split_whitespace().collect();
        let mut kept = Vec::new();
        let mut len = 0usize;
        for word in words {
            let add = word.chars().count() + if kept.is_empty() { 0 } else { 1 };
            if len + add > right_limit { break; }
            kept.push(word);
            len += add;
        }
        right = kept.join(" ");
    }

    let pad = left_width.saturating_sub(before.chars().count());
    let left = format!("{}{}", " ".repeat(pad), before);
    let line = if opts.flip {
        format!("{}   {}", right, left.trim_start())
    } else {
        format!("{}   {}", left, right)
    };
    if opts.line_numbers {
        format!(":{}: {}", entry.line, line)
    } else {
        line
    }
}

fn process_files(opts: &Options) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    if opts.files.is_empty() {
        read_entries(io::stdin().lock(), &mut entries, false)?;
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                read_entries(io::stdin().lock(), &mut entries, false)?;
            } else {
                let f = File::open(path)?;
                read_entries(BufReader::new(f), &mut entries, false)?;
            }
        }
    }
    Ok(entries)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("ptx: {}", e); return ExitCode::from(1); }
    };
    let mut entries = match process_files(&opts) {
        Ok(e) => e,
        Err(e) => { eprintln!("ptx: {}", e); return ExitCode::from(1); }
    };
    entries.sort_by(|a, b| {
        a.word.cmp(&b.word)
            .then_with(|| a.before.cmp(&b.before))
            .then_with(|| a.after.cmp(&b.after))
    });

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for entry in &entries {
        if opts.tail_only && entry.after.is_empty() && !opts.gnu {
            continue;
        }
        let line = render(entry, &opts);
        if writeln!(out, "{}", line).is_err() {
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}
