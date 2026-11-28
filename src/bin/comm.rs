use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;

const VERSION: &str = "comm (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: comm [OPTION]... FILE1 FILE2\n\
Compare sorted files FILE1 and FILE2 line by line.\n\
\n\
  -1, --suppress-column-1  suppress column 1 (lines unique to FILE1)\n\
  -2, --suppress-column-2  suppress column 2 (lines unique to FILE2)\n\
  -3, --suppress-column-3  suppress column 3 (lines that appear in both)\n\
      --check-order         check that the input is correctly sorted\n\
      --nocheck-order       do not check that the input is correctly sorted\n\
      --output-delimiter=STRING  use STRING instead of TAB as column delimiter\n\
  -z, --zero-terminated     line delimiter is NUL, not newline\n\
      --total                 print a total line at the end\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

struct Options {
    suppress: [bool; 3],
    check_order: bool,
    zero_terminated: bool,
    total: bool,
    output_delimiter: Option<Vec<u8>>,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        suppress: [false; 3],
        check_order: true,
        zero_terminated: false,
        total: false,
        output_delimiter: None,
        files: Vec::new(),
    };
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;
    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "--" => { end_of_opts = true; continue; }
                "--help" => { println!("{}", HELP); std::process::exit(0); }
                "--version" => { println!("{}", VERSION); std::process::exit(0); }
                "--check-order" => { opts.check_order = true; continue; }
                "--nocheck-order" => { opts.check_order = false; continue; }
                "--zero-terminated" => { opts.zero_terminated = true; continue; }
                "--total" => { opts.total = true; continue; }
                "--suppress-column-1" => { opts.suppress[0] = true; continue; }
                _ if arg.starts_with("--output-delimiter=") => {
                    opts.output_delimiter = Some(arg["--output-delimiter=".len()..].as_bytes().to_vec());
                    continue;
                }
                "--suppress-column-2" => { opts.suppress[1] = true; continue; }
                "--suppress-column-3" => { opts.suppress[2] = true; continue; }
                _ => {}
            }
            if arg.starts_with("--") { return Err(format!("unrecognized option '{}'", arg)); }
            for c in arg.chars().skip(1) {
                match c {
                    '1' => opts.suppress[0] = true,
                    '2' => opts.suppress[1] = true,
                    '3' => opts.suppress[2] = true,
                    'z' => opts.zero_terminated = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg_os));
        }
    }
    if opts.files.len() != 2 { return Err("extra operand or missing operand".to_string()); }
    Ok(opts)
}

fn read_lines(path: &PathBuf, delim: u8) -> io::Result<Vec<Vec<u8>>> {
    let mut reader: Box<dyn BufRead> = if path.as_os_str() == "-" {
        Box::new(BufReader::new(io::stdin().lock()))
    } else {
        Box::new(BufReader::new(File::open(path)?))
    };
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = reader.read_until(delim, &mut line)?;
        if n == 0 { break; }
        if line.last() == Some(&delim) { line.pop(); }
        lines.push(line);
    }
    Ok(lines)
}

fn main() {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("comm: {}", e);
            std::process::exit(1);
        }
    };
    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };
    let f1 = match read_lines(&opts.files[0], delim) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("comm: cannot open '{}': {}", opts.files[0].display(), e);
            std::process::exit(1);
        }
    };
    let f2 = match read_lines(&opts.files[1], delim) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("comm: cannot open '{}': {}", opts.files[1].display(), e);
            std::process::exit(1);
        }
    };

    let mut disordered = false;
    if opts.check_order {
        for (lines, idx) in [(&f1, 1u8), (&f2, 2u8)] {
            if lines.windows(2).any(|w| w[0] > w[1]) {
                eprintln!("comm: file {} is not in sorted order", idx);
                disordered = true;
            }
        }
    }

    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    let mut counts = [0usize; 3];
    let mut i = 0usize;
    let mut j = 0usize;
    while i < f1.len() && j < f2.len() {
        let ord = f1[i].cmp(&f2[j]);
        let (column, line) = match ord {
            std::cmp::Ordering::Less => (0, &f1[i]),
            std::cmp::Ordering::Greater => (1, &f2[j]),
            std::cmp::Ordering::Equal => (2, &f1[i]),
        };
        counts[column] += 1;
        emit(
            &mut out,
            column,
            line,
            &opts.suppress,
            delim,
            opts.output_delimiter.as_deref(),
        );
        match ord {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => { i += 1; j += 1; }
        }
    }
    for line in &f1[i..] {
        counts[0] += 1;
        emit(&mut out, 0, line, &opts.suppress, delim, opts.output_delimiter.as_deref());
    }
    for line in &f2[j..] {
        counts[1] += 1;
        emit(&mut out, 1, line, &opts.suppress, delim, opts.output_delimiter.as_deref());
    }

    if opts.total {
        let sep: &[u8] = opts.output_delimiter.as_deref().unwrap_or(b"\t");
        for (idx, count) in counts.iter().enumerate() {
            if idx > 0 {
                let _ = out.write_all(sep);
            }
            let _ = write!(out, "{}", count);
        }
        let _ = out.write_all(sep);
        let _ = out.write_all(b"total");
        let _ = out.write_all(&[delim]);
    }

    let _ = out.flush();
    if disordered {
        eprintln!("comm: input is not in sorted order");
        std::process::exit(1);
    }
}

fn emit<W: Write>(
    out: &mut W,
    column: usize,
    line: &[u8],
    suppress: &[bool; 3],
    delim: u8,
    output_delimiter: Option<&[u8]>,
) {
    if suppress[column] { return; }
    let sep: &[u8] = output_delimiter.unwrap_or(b"\t");
    for &s in &suppress[..column] {
        if !s { let _ = out.write_all(sep); }
    }
    let _ = out.write_all(line);
    let _ = out.write_all(&[delim]);
}
