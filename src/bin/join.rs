use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

const VERSION: &str = "join (sfc coreutils) 1.6.0";
const TRY_HELP: &str = "Try 'join --help' for more information.";
const HELP: &str = "Usage: join [OPTION]... FILE1 FILE2\n\
For each pair of input lines with identical join fields, write a line to\n\
standard output.  The default join field is the first, delimited by blanks.\n\
\n\
  -1 FIELD        join on this FIELD of file 1\n\
  -2 FIELD        join on this FIELD of file 2\n\
  -t CHAR         use CHAR as input and output field separator\n\
  -a FILENUM      also print unpairable lines from file FILENUM\n\
  -v FILENUM      print only unpairable lines from file FILENUM\n\
  -o FIELDS       output formatted fields (e.g. 0,1.2,2.2)\n\
  -e STRING       replace missing input fields with STRING\n\
      --header    treat the first line of each file as a header\n\
  -z              line delimiter is NUL, not newline\n\
      --help      display this help and exit\n\
      --version   output version information and exit";

#[derive(Clone, Copy)]
enum Separator {
    Blanks,
    Char(u8),
    Empty,
}

struct JoinError {
    message: String,
    try_help: bool,
}

impl JoinError {
    fn plain<T: Into<String>>(message: T) -> Self {
        Self { message: message.into(), try_help: false }
    }

    fn usage<T: Into<String>>(message: T) -> Self {
        Self { message: message.into(), try_help: true }
    }
}

fn invalid_field_number(value: &str) -> JoinError {
    JoinError::plain(format!("invalid field number: '{}'", value))
}

fn invalid_file_number(value: &str) -> JoinError {
    JoinError::plain(format!("invalid file number: '{}'", value))
}

fn invalid_field_specifier(value: &str) -> JoinError {
    JoinError::plain(format!("invalid field specifier: '{}'", value))
}

fn invalid_file_number_in_spec(value: &str) -> JoinError {
    JoinError::plain(format!("invalid file number in field spec: '{}'", value))
}

fn parse_field_number(value: &str) -> Result<usize, JoinError> {
    match value.parse::<usize>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(invalid_field_number(value)),
    }
}

fn parse_file_number(value: &str) -> Result<usize, JoinError> {
    match value.parse::<usize>() {
        Ok(n) if n == 1 || n == 2 => Ok(n),
        _ => Err(invalid_file_number(value)),
    }
}

// GNU quotes non-printable bytes in the multi-character-tab diagnostic.
fn quote_bytes(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            0x07 => out.push_str("\\a"),
            0x08 => out.push_str("\\b"),
            0x0b => out.push_str("\\v"),
            0x0c => out.push_str("\\f"),
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\{:03o}", b)),
        }
    }
    out
}

#[derive(Clone)]
enum FieldSpec {
    Join,
    File(usize, usize), // (1 or 2, 1-based field)
}

struct Options {
    field1: usize,
    field2: usize,
    sep: Separator,
    unpair: [bool; 2],
    only_unpair: [bool; 2],
    output_fields: Vec<FieldSpec>,
    empty: Option<Vec<u8>>,
    zero: bool,
    header: bool,
    ignore_case: bool,
    check_order: bool,
    files: Vec<PathBuf>,
}

fn parse_fields(s: &str) -> Result<Vec<FieldSpec>, JoinError> {
    if s.is_empty() {
        return Err(invalid_file_number_in_spec(""));
    }
    let tokens: Vec<&str> = s.split([',', ' ', '\t']).collect();
    let mut specs = Vec::new();
    for (idx, token) in tokens.iter().enumerate() {
        if token.is_empty() {
            // A single trailing comma/blank is ignored; interior empty fields are errors.
            if idx + 1 == tokens.len() { continue; }
            return Err(invalid_file_number_in_spec(""));
        }
        if *token == "0" {
            specs.push(FieldSpec::Join);
            continue;
        }
        let (file_part, num_part) = token.split_once('.').ok_or_else(|| invalid_field_specifier(token))?;
        let file: usize = file_part.parse().map_err(|_| invalid_file_number_in_spec(token))?;
        if file == 0 { return Err(invalid_field_specifier(token)); }
        if file != 1 && file != 2 { return Err(invalid_file_number_in_spec(token)); }
        let num: usize = num_part.parse().map_err(|_| invalid_field_number(num_part))?;
        if num == 0 { return Err(invalid_field_number(num_part)); }
        specs.push(FieldSpec::File(file, num));
    }
    Ok(specs)
}

fn parse_args() -> Result<Options, JoinError> {
    let mut opts = Options {
        field1: 1,
        field2: 1,
        sep: Separator::Blanks,
        unpair: [false; 2],
        only_unpair: [false; 2],
        output_fields: Vec::new(),
        empty: None,
        zero: false,
        header: false,
        ignore_case: false,
        check_order: true,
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
                "--zero-terminated" => { opts.zero = true; continue; }
                "--header" => { opts.header = true; continue; }
                "--ignore-case" => { opts.ignore_case = true; continue; }
                "--nocheck-order" => { opts.check_order = false; continue; }
                "--check-order" => { opts.check_order = true; continue; }
                _ => {}
            }
            if arg.starts_with("--") {
                return Err(JoinError::usage(format!("unrecognized option '{}'", arg)));
            }
            let mut chars = arg.chars().skip(1).peekable();
            while let Some(c) = chars.next() {
                match c {
                    '1' | '2' | 'j' | 'a' | 'v' | 't' | 'o' | 'e' => {
                        let rest: String = chars.collect();
                        let val_os: OsString = if rest.is_empty() {
                            args.next().ok_or_else(|| JoinError::usage(format!("option requires an argument -- '{}'", c)))?
                        } else {
                            OsString::from(rest)
                        };
                        let val = val_os.to_string_lossy().into_owned();
                        match c {
                            '1' => opts.field1 = parse_field_number(&val)?,
                            '2' => opts.field2 = parse_field_number(&val)?,
                            'j' => {
                                let n = parse_field_number(&val)?;
                                opts.field1 = n;
                                opts.field2 = n;
                            }
                            'a' => { opts.unpair[parse_file_number(&val)? - 1] = true; }
                            'v' => { opts.only_unpair[parse_file_number(&val)? - 1] = true; }
                            't' => {
                                let bytes = val_os.as_bytes();
                                opts.sep = match bytes.len() {
                                    0 => Separator::Empty,
                                    1 => Separator::Char(bytes[0]),
                                    _ => return Err(JoinError::plain(format!(
                                        "multi-character tab '{}'", quote_bytes(bytes)
                                    ))),
                                };
                            }
                            'o' => opts.output_fields.extend(parse_fields(&val)?),
                            'e' => opts.empty = Some(val.into_bytes()),
                            _ => unreachable!(),
                        }
                        break;
                    }
                    'z' => opts.zero = true,
                    'i' => opts.ignore_case = true,
                    _ => return Err(JoinError::usage(format!("invalid option -- '{}'", c))),
                }
            }
        } else {
            opts.files.push(PathBuf::from(arg_os));
        }
    }
    match opts.files.len() {
        0 => Err(JoinError::usage("missing operand")),
        1 => Err(JoinError::usage(format!(
            "missing operand after '{}'", opts.files[0].to_string_lossy()
        ))),
        2 => Ok(opts),
        _ => Err(JoinError::usage(format!(
            "extra operand '{}'", opts.files[2].to_string_lossy()
        ))),
    }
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

fn split_fields(line: &[u8], sep: Separator) -> Vec<&[u8]> {
    match sep {
        Separator::Blanks => line.split(|b| b.is_ascii_whitespace()).filter(|s| !s.is_empty()).collect(),
        Separator::Char(s) => line.split(|&b| b == s).collect(),
        Separator::Empty => vec![line],
    }
}

fn key<'a>(fields: &[&'a [u8]], n: usize) -> &'a [u8] {
    fields.get(n - 1).copied().unwrap_or(b"")
}

fn cmp_keys(a: &[u8], b: &[u8], ignore_case: bool) -> std::cmp::Ordering {
    if ignore_case { a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()) } else { a.cmp(b) }
}

fn write_pair<W: Write>(
    out: &mut W,
    f1: &[&[u8]],
    f2: &[&[u8]],
    opts: &Options,
    sep: &[u8],
) -> io::Result<()> {
    // With -i the matched keys can differ in case; emit the key of each row,
    // not the representative key of the match group.
    let out_key = f1
        .get(opts.field1 - 1)
        .or_else(|| f2.get(opts.field2 - 1))
        .copied()
        .unwrap_or(b"");
    let empty: &[u8] = opts.empty.as_deref().unwrap_or(b"");
    let mut first = true;
    let emit = |out: &mut W, val: &[u8], first: &mut bool| -> io::Result<()> {
        if !*first { out.write_all(sep)?; }
        *first = false;
        let v = if val.is_empty() { empty } else { val };
        out.write_all(v)
    };
    if opts.output_fields.is_empty() {
        emit(out, out_key, &mut first)?;
        for (idx, &f) in f1.iter().enumerate() {
            if idx + 1 == opts.field1 { continue; }
            emit(out, f, &mut first)?;
        }
        for (idx, &f) in f2.iter().enumerate() {
            if idx + 1 == opts.field2 { continue; }
            emit(out, f, &mut first)?;
        }
    } else {
        for spec in &opts.output_fields {
            let val = match spec {
                FieldSpec::Join => out_key,
                FieldSpec::File(1, n) => f1.get(n - 1).copied().unwrap_or(b""),
                FieldSpec::File(2, n) => f2.get(n - 1).copied().unwrap_or(b""),
                FieldSpec::File(_, _) => b"",
            };
            emit(out, val, &mut first)?;
        }
    }
    out.write_all(if opts.zero { b"\0" } else { b"\n" })
}

fn check_sorted(
    lines: &[Vec<u8>],
    fields: &[Vec<&[u8]>],
    field: usize,
    ignore_case: bool,
    name: &str,
) -> bool {
    let mut previous: Option<&[u8]> = None;
    let mut unsorted = false;
    for (idx, row) in fields.iter().enumerate() {
        let current = key(row, field);
        if let Some(prev) = previous {
            if cmp_keys(prev, current, ignore_case) == std::cmp::Ordering::Greater {
                eprintln!(
                    "join: {}:{}: is not sorted: {}",
                    name,
                    idx + 1,
                    String::from_utf8_lossy(&lines[idx])
                );
                unsorted = true;
            }
        }
        previous = Some(current);
    }
    unsorted
}

fn main() {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("join: {}", e.message);
            if e.try_help { eprintln!("{}", TRY_HELP); }
            std::process::exit(1);
        }
    };
    let delim = if opts.zero { b'\0' } else { b'\n' };
    let sep = match opts.sep {
        Separator::Char(s) => vec![s],
        Separator::Blanks | Separator::Empty => vec![b' '],
    };
    let mut lines1 = match read_lines(&opts.files[0], delim) {
        Ok(v) => v,
        Err(e) => { eprintln!("join: cannot open '{}': {}", opts.files[0].display(), e); std::process::exit(1); }
    };
    let mut lines2 = match read_lines(&opts.files[1], delim) {
        Ok(v) => v,
        Err(e) => { eprintln!("join: cannot open '{}': {}", opts.files[1].display(), e); std::process::exit(1); }
    };
    let headers = if opts.header {
        let h1 = if lines1.is_empty() { None } else { Some(lines1.remove(0)) };
        let h2 = if lines2.is_empty() { None } else { Some(lines2.remove(0)) };
        Some((h1, h2))
    } else {
        None
    };
    let fields1: Vec<Vec<&[u8]>> = lines1.iter().map(|l| split_fields(l, opts.sep)).collect();
    let fields2: Vec<Vec<&[u8]>> = lines2.iter().map(|l| split_fields(l, opts.sep)).collect();

    let mut unsorted = false;
    if opts.check_order {
        unsorted |= check_sorted(
            &lines1,
            &fields1,
            opts.field1,
            opts.ignore_case,
            &opts.files[0].to_string_lossy(),
        );
        unsorted |= check_sorted(
            &lines2,
            &fields2,
            opts.field2,
            opts.ignore_case,
            &opts.files[1].to_string_lossy(),
        );
        if unsorted {
            eprintln!("join: input is not in sorted order");
        }
    }

    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    if let Some((h1, h2)) = &headers {
        let hf1 = h1.as_ref().map(|h| split_fields(h, opts.sep)).unwrap_or_default();
        let hf2 = h2.as_ref().map(|h| split_fields(h, opts.sep)).unwrap_or_default();
        let _ = write_pair(&mut out, &hf1, &hf2, &opts, &sep);
    }
    let mut i = 0usize;
    let mut j = 0usize;
    while i < fields1.len() && j < fields2.len() {
        let k1 = key(&fields1[i], opts.field1);
        let k2 = key(&fields2[j], opts.field2);
        match cmp_keys(k1, k2, opts.ignore_case) {
            std::cmp::Ordering::Less => {
                if opts.unpair[0] || opts.only_unpair[0] {
                    let empty: Vec<&[u8]> = Vec::new();
                    let _ = write_pair(&mut out, &fields1[i], &empty, &opts, &sep);
                }
                i += 1;
            }
            std::cmp::Ordering::Greater => {
                if opts.unpair[1] || opts.only_unpair[1] {
                    let empty: Vec<&[u8]> = Vec::new();
                    let _ = write_pair(&mut out, &empty, &fields2[j], &opts, &sep);
                }
                j += 1;
            }
            std::cmp::Ordering::Equal => {
                let mut end1 = i + 1;
                while end1 < fields1.len() && cmp_keys(key(&fields1[end1], opts.field1), k1, opts.ignore_case) == std::cmp::Ordering::Equal { end1 += 1; }
                let mut end2 = j + 1;
                while end2 < fields2.len() && cmp_keys(key(&fields2[end2], opts.field2), k2, opts.ignore_case) == std::cmp::Ordering::Equal { end2 += 1; }
                if !opts.only_unpair[0] && !opts.only_unpair[1] {
                    for a in &fields1[i..end1] {
                        for b in &fields2[j..end2] {
                            let _ = write_pair(&mut out, a, b, &opts, &sep);
                        }
                    }
                }
                i = end1;
                j = end2;
            }
        }
    }
    while i < fields1.len() {
        if opts.unpair[0] || opts.only_unpair[0] {
            let empty: Vec<&[u8]> = Vec::new();
            let _ = write_pair(&mut out, &fields1[i], &empty, &opts, &sep);
        }
        i += 1;
    }
    while j < fields2.len() {
        if opts.unpair[1] || opts.only_unpair[1] {
            let empty: Vec<&[u8]> = Vec::new();
            let _ = write_pair(&mut out, &empty, &fields2[j], &opts, &sep);
        }
        j += 1;
    }
    let _ = out.flush();
    if unsorted {
        std::process::exit(1);
    }
}
