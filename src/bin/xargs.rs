// src/bin/xargs.rs
// A self-contained implementation of GNU-compatible xargs (std only).

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

const VERSION: &str = "xargs (sfc coreutils) 1.6.0";
const HELP: &str = r#"Usage: xargs [OPTION]... [COMMAND [INITIAL-ARGS]...]
Run COMMAND with arguments INITIAL-ARGS and more arguments read from input.

Mandatory and optional arguments to long options are also
mandatory or optional for the corresponding short option.
  -0, --null                   items are separated by a null, not whitespace;
                                 disables quote and backslash processing and
                                 logical EOF processing
  -a, --arg-file=FILE          read arguments from FILE, not standard input
  -d, --delimiter=CHARACTER    items in input stream are separated by CHARACTER,
                                 not by whitespace; disables quote and backslash
                                 processing and logical EOF processing
  -E END                       set logical EOF string; if END occurs as a line
                                 of input, the rest of the input is ignored
                                 (ignored if -0 or -d was specified)
  -e, --eof[=END]              equivalent to -E END if END is specified;
                                 otherwise, there is no end-of-file string
  -I R                         same as --replace=R
  -i, --replace[=R]            replace R in INITIAL-ARGS with names read
                                 from standard input, split at newlines;
                                 if R is unspecified, assume {}
  -L, --max-lines=MAX-LINES    use at most MAX-LINES non-blank input lines per
                                 command line
  -l[MAX-LINES]                similar to -L but defaults to at most one non-
                                 blank input line if MAX-LINES is not specified
  -n, --max-args=MAX-ARGS      use at most MAX-ARGS arguments per command line
  -o, --open-tty               Reopen standard input as /dev/tty in the child
                                 process before executing the command; useful to
                                 run an interactive application.
  -P, --max-procs=MAX-PROCS    run at most MAX-PROCS processes at a time
  -p, --interactive            prompt before running commands
      --process-slot-var=VAR   set environment variable VAR in child processes
  -r, --no-run-if-empty        if there are no arguments, then do not run COMMAND;
                                 if this option is not given, COMMAND will be
                                 run at least once
  -s, --max-chars=MAX-CHARS    limit length of command line to MAX-CHARS
      --show-limits            show limits on command-line length
  -t, --verbose                print commands before executing them
  -x, --exit                   exit if the size (see -s) is exceeded
      --help                   display this help and exit
      --version                output version information and exit

If COMMAND is omitted, the default is 'echo'.

Please see also the documentation at https://www.gnu.org/software/findutils/.
You can report (and track progress on fixing) bugs in the "xargs"
program via the GNU findutils bug-reporting page at
https://savannah.gnu.org/bugs/?group=findutils or, if
you have no web access, by sending email to <bug-findutils@gnu.org>.
"#;

#[derive(Default)]
struct Options {
    max_args: Option<usize>,
    max_lines: Option<usize>,
    replace: Option<Vec<u8>>,
    null: bool,
    delimiter: Option<u8>,
    eof: Option<Vec<u8>>,
    no_run: bool,
    max_chars: Option<usize>,
    verbose: bool,
    interactive: bool,
    exit_on_size: bool,
    show_limits: bool,
    arg_file: Option<OsString>,
    // Which of the mutually exclusive grouping options was seen last.
    last_group: GroupKind,
}

#[derive(PartialEq, Default)]
enum GroupKind {
    #[default]
    None,
    Args,
    Lines,
    Replace,
}

fn option_error(msg: &str) -> ! {
    eprintln!("xargs: {}", msg);
    eprintln!("Try 'xargs --help' for more information.");
    std::process::exit(1);
}

fn plain_error(msg: &str) -> ! {
    eprintln!("xargs: {}", msg);
    std::process::exit(1);
}

fn parse_number(s: &[u8], opt: &str) -> usize {
    let text = String::from_utf8_lossy(s);
    let n: usize = match text.parse() {
        Ok(n) => n,
        Err(_) => option_error(&format!("invalid number \"{}\" for -{} option", text, opt)),
    };
    if n == 0 {
        option_error(&format!("value 0 for -{} option should be >= 1", opt));
    }
    n
}

fn parse_delimiter(spec: &[u8]) -> u8 {
    if spec.is_empty() {
        plain_error("Invalid input delimiter specification : the delimiter must be either a single character or an escape sequence starting with \\.");
    }
    if spec[0] != b'\\' {
        if spec.len() != 1 {
            let s = String::from_utf8_lossy(spec);
            plain_error(&format!("Invalid input delimiter specification {}: the delimiter must be either a single character or an escape sequence starting with \\.", s));
        }
        return spec[0];
    }
    if spec == b"\\" {
        return b'\\';
    }
    if spec.len() < 2 {
        plain_error("Invalid input delimiter specification \\: the delimiter must be either a single character or an escape sequence starting with \\.");
    }
    match spec[1] {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'\\' => b'\\',
        b'0' => 0,
        b'a' => 7,
        b'b' => 8,
        b'f' => 12,
        b'v' => 11,
        b'x' => {
            if spec.len() >= 4 {
                let h = |c: u8| -> Option<u8> {
                    match c {
                        b'0'..=b'9' => Some(c - b'0'),
                        b'a'..=b'f' => Some(c - b'a' + 10),
                        b'A'..=b'F' => Some(c - b'A' + 10),
                        _ => None,
                    }
                };
                if let (Some(a), Some(b)) = (h(spec[2]), h(spec[3])) {
                    return a * 16 + b;
                }
            }
            let s = String::from_utf8_lossy(spec);
            plain_error(&format!("Invalid input delimiter specification {}: the delimiter must be either a single character or an escape sequence starting with \\.", s));
        }
        b'0'..=b'7' => {
            let mut val: u32 = 0;
            let mut i = 1;
            while i < spec.len() && i < 4 && (b'0'..=b'7').contains(&spec[i]) {
                val = val * 8 + (spec[i] - b'0') as u32;
                i += 1;
            }
            (val & 0xff) as u8
        }
        c => c,
    }
}

fn group_warning(old: &str, new: &str, ignored: &str) {
    eprintln!(
        "xargs: warning: options {} and {} are mutually exclusive, ignoring previous {} value",
        old, new, ignored
    );
}

fn set_args(opts: &mut Options, n: usize) {
    match opts.last_group {
        // GNU silently ignores -n/-max-args once replacement mode is active.
        GroupKind::Replace => return,
        GroupKind::Lines => group_warning("--max-lines", "--max-args/-n", "--max-lines"),
        _ => {}
    }
    opts.max_args = Some(n);
    opts.max_lines = None;
    opts.replace = None;
    opts.last_group = GroupKind::Args;
}

fn set_lines(opts: &mut Options, n: usize) {
    match opts.last_group {
        GroupKind::Args => group_warning("--max-args", "-L", "--max-args"),
        GroupKind::Replace => group_warning("--replace", "-L", "--replace"),
        _ => {}
    }
    opts.max_lines = Some(n);
    opts.max_args = None;
    opts.replace = None;
    opts.last_group = GroupKind::Lines;
}

fn set_replace(opts: &mut Options, r: Vec<u8>) {
    match opts.last_group {
        GroupKind::Args => group_warning("--max-args", "--replace/-I/-i", "--max-args"),
        GroupKind::Lines => group_warning("--max-lines", "--replace/-I/-i", "--max-lines"),
        _ => {}
    }
    opts.replace = Some(r);
    opts.max_args = None;
    opts.max_lines = None;
    opts.no_run = true;
    opts.last_group = GroupKind::Replace;
}

const LONG_OPTIONS: &[&str] = &[
    "null",
    "arg-file",
    "delimiter",
    "eof",
    "replace",
    "max-lines",
    "max-args",
    "open-tty",
    "max-procs",
    "interactive",
    "process-slot-var",
    "no-run-if-empty",
    "max-chars",
    "show-limits",
    "verbose",
    "exit",
    "help",
    "version",
];

// GNU getopt_long accepts unambiguous abbreviations of long option names.
fn canonical_long(name: &str, full: &str) -> String {
    if LONG_OPTIONS.contains(&name) {
        return name.to_string();
    }
    let matches: Vec<&&str> = LONG_OPTIONS.iter().filter(|o| o.starts_with(name)).collect();
    match matches.len() {
        0 => option_error(&format!("unrecognized option '{}'", full)),
        1 => (*matches[0]).to_string(),
        _ => {
            let list = matches
                .iter()
                .map(|m| format!("'--{}'", m))
                .collect::<Vec<_>>()
                .join(" ");
            option_error(&format!(
                "option '{}' is ambiguous; possibilities: {}",
                full, list
            ))
        }
    }
}

fn parse_args() -> (Options, Vec<OsString>) {
    let argv: Vec<OsString> = env::args_os().collect();
    let mut opts = Options::default();
    let mut i = 1usize;
    let mut end_opts = false;
    while i < argv.len() {
        let a = argv[i].as_bytes();
        if end_opts {
            break;
        }
        if a == b"--" {
            i += 1;
            end_opts = true;
            continue;
        }
        if a.starts_with(b"--") && a.len() > 2 {
            let (name, val) = match a.iter().position(|&c| c == b'=') {
                Some(p) => (&a[2..p], Some(a[p + 1..].to_vec())),
                None => (&a[2..], None),
            };
            let name_raw = String::from_utf8_lossy(name).into_owned();
            let full_raw = format!("--{}", name_raw);
            let name_s = canonical_long(&name_raw, &full_raw);
            let full = format!("--{}", name_s);
            let required = |v: Option<Vec<u8>>, i: &mut usize| -> Vec<u8> {
                if let Some(v) = v {
                    return v;
                }
                if *i + 1 >= argv.len() {
                    option_error(&format!("option '{}' requires an argument", full));
                }
                *i += 1;
                argv[*i].as_bytes().to_vec()
            };
            let no_arg = |v: Option<Vec<u8>>| {
                if v.is_some() {
                    option_error(&format!("option '{}' doesn't allow an argument", full));
                }
            };
            match name_s.as_str() {
                "null" => {
                    no_arg(val);
                    opts.null = true;
                }
                "arg-file" => {
                    let v = required(val, &mut i);
                    opts.arg_file = Some(OsString::from_vec(v));
                }
                "delimiter" => {
                    let v = required(val, &mut i);
                    let d = parse_delimiter(&v);
                    opts.delimiter = Some(d);
                    opts.eof = None;
                }
                "eof" => {
                    opts.eof = val;
                }
                "replace" => {
                    let r = val.unwrap_or_else(|| b"{}".to_vec());
                    set_replace(&mut opts, r);
                }
                "max-lines" => {
                    let v = required(val, &mut i);
                    let n = parse_number(&v, "L");
                    set_lines(&mut opts, n);
                }
                "max-args" => {
                    let v = required(val, &mut i);
                    let n = parse_number(&v, "n");
                    set_args(&mut opts, n);
                }
                "max-chars" => {
                    let v = required(val, &mut i);
                    let text = String::from_utf8_lossy(&v);
                    let n: usize = match text.parse() {
                        Ok(n) => n,
                        Err(_) => option_error(&format!("invalid number \"{}\" for -s option", text)),
                    };
                    opts.max_chars = Some(n);
                }
                "no-run-if-empty" => {
                    no_arg(val);
                    opts.no_run = true;
                }
                "verbose" => {
                    no_arg(val);
                    opts.verbose = true;
                }
                "interactive" => {
                    no_arg(val);
                    opts.interactive = true;
                }
                "exit" => {
                    no_arg(val);
                    opts.exit_on_size = true;
                }
                "show-limits" => {
                    no_arg(val);
                    opts.show_limits = true;
                }
                "open-tty" => {
                    no_arg(val);
                }
                "process-slot-var" | "max-procs" => {
                    let _ = required(val, &mut i);
                }
                "help" => {
                    print!("{}", HELP);
                    std::process::exit(0);
                }
                "version" => {
                    println!("{}", VERSION);
                    std::process::exit(0);
                }
                _ => option_error(&format!("unrecognized option '{}'", full)),
            }
            i += 1;
            continue;
        }
        if a.starts_with(b"-") && a.len() > 1 {
            let mut p = 1usize;
            while p < a.len() {
                let c = a[p];
                let attached = |p: &mut usize| -> Option<Vec<u8>> {
                    if *p + 1 < a.len() {
                        let v = a[*p + 1..].to_vec();
                        *p = a.len();
                        Some(v)
                    } else {
                        None
                    }
                };
                let optional = |p: &mut usize| -> Option<Vec<u8>> {
                    let v = attached(p);
                    if v.is_none() {
                        *p = a.len();
                    }
                    v
                };
                let need = |v: Option<Vec<u8>>,
                            i: &mut usize,
                            p: &mut usize,
                            c: u8|
                 -> Vec<u8> {
                    if let Some(v) = v {
                        return v;
                    }
                    if *i + 1 >= argv.len() {
                        option_error(&format!("option requires an argument -- '{}'", c as char));
                    }
                    *i += 1;
                    *p = a.len();
                    argv[*i].as_bytes().to_vec()
                };
                match c {
                    b'0' => {
                        opts.null = true;
                        p += 1;
                    }
                    b'r' => {
                        opts.no_run = true;
                        p += 1;
                    }
                    b't' => {
                        opts.verbose = true;
                        p += 1;
                    }
                    b'x' => {
                        opts.exit_on_size = true;
                        p += 1;
                    }
                    b'p' => {
                        opts.interactive = true;
                        p += 1;
                    }
                    b'o' => {
                        p += 1;
                    }
                    b'a' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        opts.arg_file = Some(OsString::from_vec(v));
                    }
                    b'd' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        let d = parse_delimiter(&v);
                        opts.delimiter = Some(d);
                        opts.eof = None;
                    }
                    b'E' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        opts.eof = Some(v);
                    }
                    b'e' => {
                        opts.eof = optional(&mut p);
                    }
                    b'I' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        set_replace(&mut opts, v);
                    }
                    b'i' => {
                        let v = optional(&mut p).unwrap_or_else(|| b"{}".to_vec());
                        set_replace(&mut opts, v);
                    }
                    b'L' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        let n = parse_number(&v, "L");
                        set_lines(&mut opts, n);
                    }
                    b'l' => {
                        let v = optional(&mut p);
                        let n = match v {
                            Some(v) => parse_number(&v, "l"),
                            None => 1,
                        };
                        set_lines(&mut opts, n);
                    }
                    b'n' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        let n = parse_number(&v, "n");
                        set_args(&mut opts, n);
                    }
                    b's' => {
                        let v = need(attached(&mut p), &mut i, &mut p, c);
                        let text = String::from_utf8_lossy(&v);
                        let n: usize = match text.parse() {
                            Ok(n) => n,
                            Err(_) => option_error(&format!("invalid number \"{}\" for -s option", text)),
                        };
                        opts.max_chars = Some(n);
                    }
                    b'P' => {
                        let _ = need(attached(&mut p), &mut i, &mut p, c);
                    }
                    _ => option_error(&format!("invalid option -- '{}'", c as char)),
                }
            }
            i += 1;
            continue;
        }
        break;
    }
    (opts, argv[i..].to_vec())
}

struct Item {
    data: Vec<u8>,
    line: usize,
}

enum ParseError {
    Single,
    Double,
}

fn parse_error_text(e: &ParseError) -> &'static str {
    match e {
        ParseError::Single => "unmatched single quote; by default quotes are special to xargs unless you use the -0 option",
        ParseError::Double => "unmatched double quote; by default quotes are special to xargs unless you use the -0 option",
    }
}

// Parse whitespace-separated items.  Quotes and backslashes are honoured.
// Trailing blanks continue a logical input line (relevant for -L).
fn parse_items(input: &[u8]) -> (Vec<Item>, Option<ParseError>) {
    let mut out = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut started = false;
    let mut quote: Option<u8> = None;
    let mut line = 0usize;
    let mut pending_blank = false;
    let mut i = 0usize;
    while i < input.len() {
        let c = input[i];
        match quote {
            None => {
                if c == b'\\' {
                    if i + 1 < input.len() {
                        let n = input[i + 1];
                        if n == b'\n' {
                            if started {
                                out.push(Item { data: std::mem::take(&mut cur), line });
                                started = false;
                            }
                            line += 1;
                            pending_blank = false;
                        } else {
                            cur.push(n);
                            started = true;
                            pending_blank = false;
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if c == b'\'' || c == b'"' {
                    quote = Some(c);
                    started = true;
                    i += 1;
                } else if c == b' ' || c == b'\t' {
                    if started {
                        out.push(Item { data: std::mem::take(&mut cur), line });
                        started = false;
                    }
                    pending_blank = true;
                    i += 1;
                } else if c == b'\n' {
                    if started {
                        out.push(Item { data: std::mem::take(&mut cur), line });
                        started = false;
                        cur.clear();
                    }
                    if !pending_blank {
                        line += 1;
                    }
                    pending_blank = false;
                    i += 1;
                } else {
                    cur.push(c);
                    started = true;
                    pending_blank = false;
                    i += 1;
                }
            }
            Some(b'\'') => {
                if c == b'\'' {
                    quote = None;
                    i += 1;
                } else if c == b'\n' {
                    return (out, Some(ParseError::Single));
                } else {
                    cur.push(c);
                    i += 1;
                }
            }
            Some(b'"') => {
                if c == b'"' {
                    quote = None;
                    i += 1;
                } else if c == b'\n' {
                    return (out, Some(ParseError::Double));
                } else {
                    // Backslashes are literal inside double quotes for xargs.
                    cur.push(c);
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    if let Some(q) = quote {
        return (
            out,
            Some(if q == b'\'' { ParseError::Single } else { ParseError::Double }),
        );
    }
    if started {
        out.push(Item { data: cur, line });
    }
    (out, None)
}

// -I mode: each input line becomes one item with quotes/backslashes removed.
fn parse_replace_items(input: &[u8]) -> (Vec<Item>, Option<ParseError>) {
    let mut out = Vec::new();
    for raw in input.split(|&c| c == b'\n') {
        let mut cur: Vec<u8> = Vec::new();
        let mut started = false;
        let mut quote: Option<u8> = None;
        let mut i = 0usize;
        while i < raw.len() {
            let c = raw[i];
            match quote {
                None => {
                    if c == b'\\' {
                        if i + 1 < raw.len() {
                            cur.push(raw[i + 1]);
                            started = true;
                            i += 2;
                        } else {
                            i += 1;
                        }
                    } else if c == b'\'' || c == b'"' {
                        quote = Some(c);
                        started = true;
                        i += 1;
                    } else if (c == b' ' || c == b'\t') && !started {
                        i += 1;
                    } else {
                        cur.push(c);
                        started = true;
                        i += 1;
                    }
                }
                Some(b'\'') => {
                    if c == b'\'' {
                        quote = None;
                        i += 1;
                    } else {
                        cur.push(c);
                        i += 1;
                    }
                }
                Some(b'"') => {
                    if c == b'"' {
                        quote = None;
                        i += 1;
                    } else {
                        cur.push(c);
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        }
        if quote.is_some() {
            return (
                out,
                Some(if quote == Some(b'\'') { ParseError::Single } else { ParseError::Double }),
            );
        }
        if started {
            out.push(Item { data: cur, line: out.len() });
        }
    }
    (out, None)
}

fn parse_delimited(input: &[u8], delim: u8) -> Vec<Item> {
    let mut out = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    for &c in input {
        if c == delim {
            out.push(Item { data: std::mem::take(&mut cur), line: out.len() });
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(Item { data: cur, line: out.len() });
    }
    out
}

fn replace_all(haystack: &[u8], needle: &[u8], value: &[u8]) -> Vec<u8> {
    if needle.is_empty() || haystack.is_empty() {
        return haystack.to_vec();
    }
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < haystack.len() {
        if haystack[i..].starts_with(needle) {
            out.extend_from_slice(value);
            i += needle.len();
        } else {
            out.push(haystack[i]);
            i += 1;
        }
    }
    out
}

fn display_arg(s: &OsStr) -> String {
    let b = s.as_bytes();
    if b.is_empty() {
        return "''".to_string();
    }
    let safe = |c: u8| c.is_ascii_alphanumeric() || b"_%+=@:,./#-".contains(&c);
    if b.iter().all(|&c| safe(c)) {
        return String::from_utf8_lossy(b).into_owned();
    }
    let mut out = String::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\'' {
            out.push_str("'\\''");
            i += 1;
        } else if (0x20..=0x7e).contains(&c) {
            out.push('\'');
            while i < b.len() && b[i] != b'\'' && (0x20..=0x7e).contains(&b[i]) {
                out.push(b[i] as char);
                i += 1;
            }
            out.push('\'');
        } else {
            if out.is_empty() {
                out.push_str("''");
            }
            let mut esc = String::new();
            while i < b.len() && !(0x20..=0x7e).contains(&b[i]) {
                let c = b[i];
                esc.push_str(&match c {
                    b'\n' => "\\n".to_string(),
                    b'\t' => "\\t".to_string(),
                    b'\r' => "\\r".to_string(),
                    b'\\' => "\\\\".to_string(),
                    _ => format!("\\{:03o}", c),
                });
                i += 1;
            }
            out.push_str(&format!("$'{}'", esc));
        }
    }
    out
}

fn size_of(args: &[OsString]) -> usize {
    args.iter().map(|a| a.as_bytes().len() + 1).sum()
}

fn size_error(msg: &str) -> ! {
    eprintln!("xargs: {}", msg);
    std::process::exit(1);
}

// GNU reports strerror() text only; Rust appends " (os error N)".
fn io_err_text(e: &io::Error) -> String {
    let s = e.to_string();
    match s.rfind(" (os error ") {
        Some(p) => s[..p].to_string(),
        None => s,
    }
}

fn run_one(opts: &Options, args: &[OsString], from_stdin: bool, result: &mut i32) {
    let name = args[0].to_string_lossy().into_owned();
    if opts.verbose || opts.interactive {
        let line = args.iter().map(|a| display_arg(a)).collect::<Vec<_>>().join(" ");
        if opts.verbose && !opts.interactive {
            eprintln!("{}", line);
        }
        if opts.interactive {
            eprint!("{}", line);
            let _ = io::stderr().flush();
            match File::open("/dev/tty") {
                Err(e) => {
                    eprintln!(
                        "xargs: failed to open /dev/tty for reading: {}",
                        io_err_text(&e)
                    );
                    std::process::exit(1);
                }
                Ok(mut tty) => {
                    eprint!(" ?");
                    let _ = io::stderr().flush();
                    let mut buf = [0u8; 64];
                    let n = tty.read(&mut buf).unwrap_or(0);
                    if n == 0 || !(buf[0] == b'y' || buf[0] == b'Y') {
                        return;
                    }
                }
            }
        }
    }

    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..]);
    if from_stdin {
        if let Ok(devnull) = File::open("/dev/null") {
            cmd.stdin(Stdio::from(devnull));
        }
    }
    match cmd.status() {
        Ok(st) => {
            if st.success() {
                return;
            }
            if st.code() == Some(255) {
                eprintln!("xargs: {}: exited with status 255; aborting", name);
                std::process::exit(124);
            }
            if let Some(sig) = st.signal() {
                eprintln!("xargs: {}: terminated by signal {}", name, sig);
                *result = 125;
                return;
            }
            *result = 123;
        }
        Err(e) => {
            eprintln!("xargs: failed to run command '{}': {}", name, io_err_text(&e));
            if e.kind() == io::ErrorKind::NotFound {
                std::process::exit(127);
            }
            std::process::exit(126);
        }
    }
}

fn main() {
    let (opts, mut command) = parse_args();
    if command.is_empty() {
        command.push(OsString::from("echo"));
    }
    if let Some(ref r) = opts.replace {
        if r.is_empty() {
            plain_error("command too long");
        }
    }
    if opts.eof.is_some() && (opts.null || opts.delimiter.is_some()) {
        eprintln!("xargs: warning: the -E option has no effect if -0 or -d is used.\n");
    }
    if opts.show_limits {
        let env_size: usize = env::vars_os()
            .map(|(k, v)| k.as_bytes().len() + v.as_bytes().len() + 2)
            .sum();
        let upper = 2095104usize.saturating_sub(env_size);
        eprintln!("Your environment variables take up {} bytes", env_size);
        eprintln!("POSIX upper limit on argument length (this system): {}", upper);
        eprintln!("POSIX smallest allowable upper limit on argument length (all systems): 4096");
        eprintln!("Maximum length of command we could actually use: {}", upper.saturating_sub(env_size));
        eprintln!("Size of command buffer we are actually using: 131072");
        eprintln!("Maximum parallelism (--max-procs must be no greater): 2147483647");
    }
    let base_size = size_of(&command);

    let mut input = Vec::new();
    let from_stdin = opts.arg_file.is_none();
    if let Some(ref f) = opts.arg_file {
        match File::open(f) {
            Ok(mut file) => {
                if let Err(e) = file.read_to_end(&mut input) {
                    eprintln!(
                        "xargs: Cannot open input file '{}': {}",
                        f.to_string_lossy(),
                        io_err_text(&e)
                    );
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!(
                    "xargs: Cannot open input file '{}': {}",
                    f.to_string_lossy(),
                    io_err_text(&e)
                );
                std::process::exit(1);
            }
        }
    } else if let Err(e) = io::stdin().read_to_end(&mut input) {
        eprintln!("xargs: error reading standard input: {}", io_err_text(&e));
        std::process::exit(1);
    }

    let delimited = opts.null || opts.delimiter.is_some();
    let (mut items, parse_err) = if let Some(d) = opts.delimiter {
        (parse_delimited(&input, d), None)
    } else if opts.null {
        (parse_delimited(&input, 0), None)
    } else if opts.replace.is_some() {
        parse_replace_items(&input)
    } else {
        parse_items(&input)
    };
    if !delimited {
        if let Some(ref eof) = opts.eof {
            if let Some(p) = items.iter().position(|it| it.data == *eof) {
                items.truncate(p);
            }
        }
    }

    let mut result = 0i32;

    if let Some(ref placeholder) = opts.replace {
        for item in &items {
            let mut args: Vec<OsString> = Vec::with_capacity(command.len());
            for a in &command {
                args.push(OsString::from_vec(replace_all(
                    a.as_bytes(),
                    placeholder,
                    &item.data,
                )));
            }
            if let Some(limit) = opts.max_chars {
                if size_of(&args) > limit {
                    size_error("argument list too long");
                }
            }
            run_one(&opts, &args, from_stdin, &mut result);
        }
        std::process::exit(result);
    }

    // Group items into invocations, honouring -n, -L, -s and -x.
    let mut groups: Vec<Vec<Vec<u8>>> = Vec::new();
    let mut cur: Vec<Vec<u8>> = Vec::new();
    let mut cur_lines: Vec<usize> = Vec::new();

    if let Some(limit) = opts.max_chars {
        if base_size > limit {
            size_error("cannot fit single argument within argument list size limit");
        }
    }

    for item in items {
        let mut flush = false;
        if let Some(n) = opts.max_args {
            if cur.len() >= n {
                flush = true;
            }
        }
        if let Some(l) = opts.max_lines {
            if !cur_lines.is_empty()
                && !cur_lines.contains(&item.line)
                && cur_lines.len() + 1 > l
            {
                flush = true;
            }
        }
        if flush {
            groups.push(std::mem::take(&mut cur));
            cur_lines.clear();
        }

        if let Some(limit) = opts.max_chars {
            let used = base_size + cur.iter().map(|a| a.len() + 1).sum::<usize>();
            if used + item.data.len() + 1 > limit {
                if opts.max_lines.is_some() {
                    // With -L a logical line cannot be split; the exact wording
                    // depends on whether the first item of the line is the
                    // one that does not fit.
                    if cur.is_empty() || opts.exit_on_size {
                        size_error("argument line too long");
                    }
                    size_error("argument list too long");
                }
                if !cur.is_empty() {
                    if opts.exit_on_size && opts.max_args.is_some() {
                        size_error("argument list too long");
                    }
                    groups.push(std::mem::take(&mut cur));
                    cur_lines.clear();
                } else {
                    size_error("argument line too long");
                }
            }
        }
        if !cur_lines.contains(&item.line) {
            cur_lines.push(item.line);
        }
        cur.push(item.data);
    }
    if !cur.is_empty() || (!opts.no_run && parse_err.is_none()) {
        groups.push(cur);
    }

    for extra in groups {
        let mut args = command.clone();
        for a in extra {
            args.push(OsString::from_vec(a));
        }
        run_one(&opts, &args, from_stdin, &mut result);
    }

    if let Some(e) = parse_err {
        eprintln!("xargs: {}", parse_error_text(&e));
        std::process::exit(1);
    }
    std::process::exit(result);
}
