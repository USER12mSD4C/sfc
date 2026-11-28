// src/bin/uniq.rs
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "uniq (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: uniq [OPTION]... [INPUT [OUTPUT]]\n\
Filter adjacent matching lines from INPUT (or standard input), writing to OUTPUT (or standard output).\n\
\n\
  -c, --count                    prefix lines by the number of occurrences\n\
  -d, --repeated                 only print duplicate lines, one for each group\n\
  -D, --all-repeated[=METHOD]    print all duplicate lines\n\
                                 METHOD=none|prepend|separate\n\
  -g, --group[=METHOD]           show all items, separating groups with an empty line\n\
                                 METHOD=separate|prepend|append|both\n\
  -f, --skip-fields=N            avoid comparing the first N fields\n\
  -i, --ignore-case              ignore differences in case when comparing\n\
  -s, --skip-chars=N             avoid comparing the first N characters\n\
  -u, --unique                   only print unique lines\n\
  -w, --check-chars=N            compare no more than N characters in lines\n\
  -z, --zero-terminated          line delimiter is NUL, not newline\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy, PartialEq, Eq)]
enum AllRepeated {
    None,
    Prepend,
    Separate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupMethod {
    Separate,
    Prepend,
    Append,
    Both,
}

impl GroupMethod {
    fn blank_before(self, printed_group: bool) -> bool {
        match self {
            GroupMethod::Separate => printed_group,
            GroupMethod::Prepend => true,
            GroupMethod::Append => false,
            // "both" emits the boundary blank after the preceding group, so
            // only the very first group needs one before it.
            GroupMethod::Both => !printed_group,
        }
    }

    fn blank_after(self) -> bool {
        matches!(self, GroupMethod::Append | GroupMethod::Both)
    }
}

struct Options {
    count: bool,
    repeated: bool,
    all_repeated: Option<AllRepeated>,
    group: Option<GroupMethod>,
    unique_only: bool,
    ignore_case: bool,
    skip_fields: usize,
    skip_chars: usize,
    check_chars: usize,
    zero_terminated: bool,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
}

fn parse_group_method(value: &str) -> Result<GroupMethod, String> {
    match value {
        "" | "separate" => Ok(GroupMethod::Separate),
        "prepend" => Ok(GroupMethod::Prepend),
        "append" => Ok(GroupMethod::Append),
        "both" => Ok(GroupMethod::Both),
        _ => Err(format!(
            "invalid argument '{value}' for '--group'\nValid arguments are:\n  - 'separate'\n  - 'prepend'\n  - 'append'\n  - 'both'\nTry 'uniq --help' for more information."
        )),
    }
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        count: false,
        repeated: false,
        all_repeated: None,
        group: None,
        unique_only: false,
        ignore_case: false,
        skip_fields: 0,
        skip_chars: 0,
        check_chars: 0,
        zero_terminated: false,
        input: None,
        output: None,
    };

    let mut args = env::args().skip(1);
    let mut end_of_opts = false;
    let mut positional: Vec<PathBuf> = Vec::new();

    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" { end_of_opts = true; continue; }
            if arg == "--help" { println!("{}", HELP); std::process::exit(0); }
            if arg == "--version" { println!("{}", VERSION); std::process::exit(0); }
            if arg == "--zero-terminated" { opts.zero_terminated = true; continue; }
            if arg == "--group" {
                opts.group = Some(GroupMethod::Separate);
                continue;
            }
            if let Some(value) = arg.strip_prefix("--group=") {
                opts.group = Some(parse_group_method(value)?);
                continue;
            }
            if arg == "-g" {
                opts.group = Some(GroupMethod::Separate);
                continue;
            }
            if let Some(value) = arg.strip_prefix("-g") {
                opts.group = Some(parse_group_method(value.strip_prefix('=').unwrap_or(value))?);
                continue;
            }
            if arg == "--all-repeated" {
                opts.all_repeated = Some(AllRepeated::None);
                continue;
            }
            if let Some(value) = arg.strip_prefix("--all-repeated=") {
                let method = match value {
                    "none" | "" => AllRepeated::None,
                    "prepend" => AllRepeated::Prepend,
                    "separate" => AllRepeated::Separate,
                    _ => return Err(format!(
                        "invalid argument '{value}' for '--all-repeated'\nValid arguments are:\n  - 'none'\n  - 'prepend'\n  - 'separate'\nTry 'uniq --help' for more information."
                    )),
                };
                opts.all_repeated = Some(method);
                continue;
            }
            if arg.starts_with("--skip-fields=") {
                opts.skip_fields = arg["--skip-fields=".len()..].parse().map_err(|_| "invalid number of fields")?;
                continue;
            }
            if arg.starts_with("--skip-chars=") {
                opts.skip_chars = arg["--skip-chars=".len()..].parse().map_err(|_| "invalid number of characters")?;
                continue;
            }
            if arg.starts_with("--check-chars=") {
                opts.check_chars = arg["--check-chars=".len()..].parse().map_err(|_| "invalid number of characters")?;
                continue;
            }

            let parse_num = |flag: char, val: String| -> Result<usize, String> {
                val.parse().map_err(|_| format!("invalid number after '{}'", flag))
            };

            if arg.starts_with("-f") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-f requires arg")? };
                opts.skip_fields = parse_num('f', val)?;
                continue;
            }
            if arg.starts_with("-s") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-s requires arg")? };
                opts.skip_chars = parse_num('s', val)?;
                continue;
            }
            if arg.starts_with("-w") {
                let val = if arg.len() > 2 { arg[2..].to_string() } else { args.next().ok_or("-w requires arg")? };
                opts.check_chars = parse_num('w', val)?;
                continue;
            }

            for c in arg.chars().skip(1) {
                match c {
                    'c' => opts.count = true,
                    'd' => opts.repeated = true,
                    'D' => opts.all_repeated = Some(AllRepeated::None),
                    'i' => opts.ignore_case = true,
                    'u' => opts.unique_only = true,
                    'z' => opts.zero_terminated = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            positional.push(PathBuf::from(arg));
        }
    }

    if positional.len() > 2 { return Err("extra operand".into()); }
    if opts.group.is_some()
        && (opts.count || opts.repeated || opts.all_repeated.is_some() || opts.unique_only)
    {
        return Err("--group is mutually exclusive with -c/-d/-D/-u\n\
Try 'uniq --help' for more information.".into());
    }
    if opts.count && opts.all_repeated.is_some() {
        return Err("printing all duplicated lines and repeat counts is meaningless\n\
Try 'uniq --help' for more information.".into());
    }
    if positional.len() >= 1 { opts.input = Some(positional[0].clone()); }
    if positional.len() == 2 { opts.output = Some(positional[1].clone()); }

    Ok(opts)
}

fn get_key<'a>(line: &'a [u8], opts: &Options) -> &'a [u8] {
    let mut start = 0;
    let mut fields_skipped = 0;
    while fields_skipped < opts.skip_fields && start < line.len() {
        while start < line.len() && (line[start] == b' ' || line[start] == b'\t') { start += 1; }
        while start < line.len() && line[start] != b' ' && line[start] != b'\t' { start += 1; }
        fields_skipped += 1;
    }
    start = (start + opts.skip_chars).min(line.len());
    let end = if opts.check_chars > 0 {
        (start + opts.check_chars).min(line.len())
    } else {
        line.len()
    };
    &line[start..end]
}

fn lines_equal(a: &[u8], b: &[u8], opts: &Options) -> bool {
    let ka = get_key(a, opts);
    let kb = get_key(b, opts);
    if opts.ignore_case {
        ka.eq_ignore_ascii_case(kb)
    } else {
        ka == kb
    }
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("uniq: {}", e);
            return ExitCode::from(1);
        }
    };

    let reader: Box<dyn BufRead> = match &opts.input {
        Some(p) if p.as_os_str() != "-" => match File::open(p) {
            Ok(f) => Box::new(BufReader::new(f)),
            Err(e) => {
                eprintln!("uniq: cannot open '{}': {}", p.display(), e);
                return ExitCode::from(1);
            }
        },
        _ => Box::new(BufReader::new(io::stdin().lock())),
    };
    let writer: Box<dyn Write> = match &opts.output {
        Some(p) if p.as_os_str() != "-" => match File::create(p) {
            Ok(f) => Box::new(BufWriter::new(f)),
            Err(e) => {
                eprintln!("uniq: cannot create '{}': {}", p.display(), e);
                return ExitCode::from(1);
            }
        },
        _ => Box::new(BufWriter::new(io::stdout().lock())),
    };

    let mut reader = reader;
    let mut writer = writer;
    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };

    let mut group: Vec<Vec<u8>> = Vec::new();
    let mut printed_duplicate = false;
    let mut printed_group = false;
    let mut read_error = false;
    loop {
        let mut line = Vec::new();
        match reader.read_until(delim, &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("uniq: read error: {}", e);
                read_error = true;
                break;
            }
        }
        if group.is_empty() || lines_equal(group.last().unwrap(), &line, &opts) {
            group.push(line);
        } else {
            emit_group(&group, &opts, &mut writer, &mut printed_duplicate, &mut printed_group);
            group.clear();
            group.push(line);
        }
    }
    if !group.is_empty() {
        emit_group(&group, &opts, &mut writer, &mut printed_duplicate, &mut printed_group);
    }
    if read_error { return ExitCode::from(1); }
    ExitCode::from(0)
}

fn emit_group<W: Write>(
    group: &[Vec<u8>],
    opts: &Options,
    writer: &mut W,
    printed_duplicate: &mut bool,
    printed_group: &mut bool,
) {
    let count = group.len();
    let duplicate = count > 1;
    let delim = if opts.zero_terminated { b'\0' } else { b'\n' };
    let write_line = |writer: &mut W, line: &[u8]| -> io::Result<()> {
        writer.write_all(line)?;
        if line.last() != Some(&delim) {
            writer.write_all(&[delim])?;
        }
        Ok(())
    };
    if let Some(method) = opts.group {
        if method.blank_before(*printed_group) {
            let _ = writer.write_all(&[delim]);
        }
    }
    if let Some(method) = opts.all_repeated {
        if duplicate {
            let blank = match method {
                AllRepeated::None => false,
                AllRepeated::Prepend => true,
                AllRepeated::Separate => *printed_duplicate,
            };
            if blank {
                let _ = writer.write_all(&[delim]);
            }
            for line in group {
                let _ = write_line(writer, line);
            }
            *printed_duplicate = true;
        }
        return;
    }
    let print_rep = if opts.repeated || opts.unique_only {
        (opts.repeated && duplicate) || (opts.unique_only && !duplicate)
    } else {
        true
    };
    if print_rep {
        if opts.count {
            let _ = write!(writer, "{:>7} ", count);
        }
        if opts.group.is_some() {
            // --group shows every item, not just the first of each run.
            for line in group {
                let _ = write_line(writer, line);
            }
        } else {
            let _ = write_line(writer, &group[0]);
        }
    }
    if let Some(method) = opts.group {
        if method.blank_after() {
            let _ = writer.write_all(&[delim]);
        }
        *printed_group = true;
    }
}
