use sfc::regex::{Mode, Regex};
use std::collections::HashMap;
use std::env;
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "find (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: find [-H] [-L] [-P] [-Olevel] [path...] [expression]\n";

/// Syntax dialects selected by GNU find's `-regextype` option.  The
/// available regex engine only has BRE and ERE modes, so the Emacs and
/// minimal-BRE dialects are translated into equivalent BRE patterns.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RegexDialect {
    /// `findutils-default` / `emacs`: `\(`...`\)` groups, `\|` alternation,
    /// bare `+` and `?` operators, and `\{m,n\}` intervals.
    Emacs,
    /// POSIX (GNU) basic regular expressions.
    Basic,
    /// Strict POSIX basic regular expressions: `\+`, `\?` and `\|` are
    /// literal characters rather than GNU extensions.
    MinimalBasic,
    /// POSIX extended regular expressions.
    Extended,
    /// Traditional awk ERE: no interval (`{m,n}`) operators.
    Awk,
}

const REGEXTYPE_TYPES: &str = "'findutils-default', 'awk', 'ed', 'egrep', 'emacs', 'gnu-awk', 'grep', 'posix-awk', 'posix-basic', 'posix-egrep', 'posix-extended', 'posix-minimal-basic', 'sed'";

fn parse_regex_type(name: &str) -> RegexDialect {
    match name {
        "findutils-default" | "emacs" => RegexDialect::Emacs,
        "posix-basic" | "sed" | "ed" | "grep" => RegexDialect::Basic,
        "posix-minimal-basic" => RegexDialect::MinimalBasic,
        "posix-awk" | "posix-egrep" | "posix-extended" | "gnu-awk" | "egrep" => {
            RegexDialect::Extended
        }
        "awk" => RegexDialect::Awk,
        _ => {
            eprintln!("find: Unknown regular expression type '{name}'; valid types are {REGEXTYPE_TYPES}.");
            std::process::exit(1);
        }
    }
}

/// Turn an Emacs-style pattern into the equivalent pattern for the engine's
/// BRE mode.  Emacs uses bare `+`/`?` as operators (BRE needs `\+`/`\?`) and
/// `\+`/`\?` as literals (BRE needs bare `+`/`?`); `\|`, `\(`, `\)` and
/// `\{m,n\}` already mean the same thing in both dialects.
fn emacs_to_bre(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len());
    let mut chars = pat.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        if in_class {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == ']' {
                in_class = false;
            }
            continue;
        }
        if c == '\\' {
            match chars.peek().copied() {
                Some('+') | Some('?') => out.push(chars.next().unwrap()),
                Some(n) => {
                    chars.next();
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            }
            continue;
        }
        if c == '[' {
            in_class = true;
        } else if c == '+' || c == '?' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Turn a strict POSIX BRE pattern into the engine's GNU-BRE dialect by
/// removing the backslashes that would otherwise be read as GNU extensions.
fn minimal_basic_to_bre(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len());
    let mut chars = pat.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        if in_class {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == ']' {
                in_class = false;
            }
            continue;
        }
        if c == '\\' {
            match chars.peek().copied() {
                Some('+') | Some('?') | Some('|') => out.push(chars.next().unwrap()),
                Some(n) => {
                    chars.next();
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            }
            continue;
        }
        if c == '[' {
            in_class = true;
        }
        out.push(c);
    }
    out
}

/// The engine's BRE parser expects the closing brace of an interval to be
/// unescaped (`\{m,n}`), while GNU find's BRE dialects spell it `\{m,n\}`.
fn fix_bre_intervals(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len());
    let mut chars = pat.chars().peekable();
    let mut in_class = false;
    let mut in_interval = false;
    while let Some(c) = chars.next() {
        if in_class {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == ']' {
                in_class = false;
            }
            continue;
        }
        if c == '\\' {
            match chars.peek().copied() {
                Some('{') => {
                    in_interval = true;
                    out.push('\\');
                    out.push(chars.next().unwrap());
                }
                Some('}') if in_interval => {
                    in_interval = false;
                    out.push(chars.next().unwrap());
                }
                Some(n) => {
                    chars.next();
                    out.push('\\');
                    out.push(n);
                }
                None => out.push('\\'),
            }
            continue;
        }
        if c == '[' {
            in_class = true;
        } else if in_interval && c == '}' {
            in_interval = false;
        }
        out.push(c);
    }
    out
}

/// Traditional `awk` has no `{m,n}` interval operators, so make braces
/// literal for the ERE engine.
fn awk_no_intervals(pat: &str) -> String {
    let mut out = String::with_capacity(pat.len());
    let mut chars = pat.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        if in_class {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == ']' {
                in_class = false;
            }
            continue;
        }
        if c == '\\' {
            out.push(c);
            if let Some(n) = chars.next() {
                out.push(n);
            }
            continue;
        }
        if c == '[' {
            in_class = true;
        } else if c == '{' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn find_regex(pattern: &str, dialect: RegexDialect, icase: bool) -> Option<Regex> {
    let pat = if icase { pattern.to_lowercase() } else { pattern.to_string() };
    let (mode, pat) = match dialect {
        RegexDialect::Emacs => (Mode::Bre, fix_bre_intervals(&emacs_to_bre(&pat))),
        RegexDialect::Basic => (Mode::Bre, fix_bre_intervals(&pat)),
        RegexDialect::MinimalBasic => (Mode::Bre, fix_bre_intervals(&minimal_basic_to_bre(&pat))),
        RegexDialect::Extended => (Mode::Ere, pat),
        RegexDialect::Awk => (Mode::Ere, awk_no_intervals(&pat)),
    };
    Regex::new(&pat, mode).ok()
}

#[derive(Clone)]
enum Pred {
    Name(String, bool),
    PathPat(String, bool),
    RegexPat(String, bool, RegexDialect),
    Type(char),
    XType(char),
    LName(String, bool),
    Size(char, i8, i64),
    Time(char, i8, i64),
    Used(i8, i64),
    Newer(PathBuf),
    NewerFile(char, PathBuf),
    NewerXY(char, i64, u32),
    SameFile(u64, u64),
    Inum(i8, i64),
    Perm(u32, u8),
    Empty,
    Links(i8, i64),
    User(String),
    Group(String),
    Uid(i8, i64),
    Gid(i8, i64),
    NoUser,
    NoGroup,
    Prune,
    Print(bool),
    Printf(String),
    Fprint(PathBuf, bool),
    Fprintf(PathBuf, String),
    Fls(PathBuf),
    Ls,
    Access(u32),
    Exec(Vec<String>),
    ExecPlus(Vec<String>),
    OkExec(Vec<String>),
    Delete,
    Quit,
    True,
    False,
    Noop,
}

#[derive(Clone)]
enum Expr {
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Comma(Box<Expr>, Box<Expr>),
    Pred(Pred),
}

/// Accumulated arguments for a deferred `-exec ... {} +` action.
struct ExecBatch {
    args: Vec<String>,
    paths: Vec<PathBuf>,
}

fn has_action(e: &Expr) -> bool {
    match e {
        Expr::Pred(
            Pred::Print(_)
            | Pred::Printf(_)
            | Pred::Fprint(_, _)
            | Pred::Fprintf(_, _)
            | Pred::Fls(_)
            | Pred::Exec(_)
            | Pred::ExecPlus(_)
            | Pred::OkExec(_)
            | Pred::Delete
            | Pred::Quit
            | Pred::Prune
            | Pred::Ls,
        ) => true,
        Expr::Pred(_) => false,
        Expr::Not(x) | Expr::And(_, x) | Expr::Or(_, x) | Expr::Comma(_, x) => {
            has_action(x) || match e {
                Expr::And(a, _) | Expr::Or(a, _) | Expr::Comma(a, _) => has_action(a),
                _ => false,
            }
        }
    }
}

struct Options {
    paths: Vec<PathBuf>,
    expr: Expr,
    maxdepth: Option<i32>,
    mindepth: Option<i32>,
    depth_first: bool,
    follow: bool,
    ignore_readdir_race: bool,
    output_files: Vec<PathBuf>,
}

struct Ctx<'a> {
    path: PathBuf,
    root: PathBuf,
    follow: bool,
    depth: i32,
    prune: bool,
    quit: bool,
    now: (i64, u32),
    out: &'a mut dyn Write,
    files: HashMap<PathBuf, BufWriter<File>>,
    exec_batches: Vec<ExecBatch>,
    exec_failed: bool,
}

impl Ctx<'_> {
    fn output_file(&mut self, path: &Path) -> Option<&mut BufWriter<File>> {
        if !self.files.contains_key(path) {
            let file = match OpenOptions::new().write(true).create(true).append(true).open(path) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("find: cannot open '{}': {}", path.display(), e);
                    return None;
                }
            };
            self.files.insert(path.to_path_buf(), BufWriter::new(file));
        }
        self.files.get_mut(path)
    }
}

fn usage(msg: &str) -> ! {
    eprintln!("find: {msg}");
    eprintln!("Try 'find --help' for more information.");
    std::process::exit(1);
}

fn parse_args() -> Options {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    if args.iter().any(|a| a == "--help") {
        print!("{HELP}");
        std::process::exit(0);
    }
    if args.iter().any(|a| a == "--version") {
        println!("{VERSION}");
        std::process::exit(0);
    }
    let mut rest = Vec::new();
    let mut follow = false;
    let mut files0_paths: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-H" || a == "-P" || a == "-L" || a == "-follow"
            || (a.starts_with("-O") && a[2..].chars().all(|c| c.is_ascii_digit()))
        {
            follow = a == "-L" || a == "-follow";
            i += 1;
            continue;
        }
        if a == "-files0-from" || a == "--files0-from" {
            i += 1;
            let source = args.get(i).cloned().unwrap_or_default();
            let data = if source == "-" {
                let mut buf = Vec::new();
                let _ = std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut buf);
                buf
            } else {
                fs::read(&source).unwrap_or_default()
            };
            for part in data.split(|b| *b == 0).filter(|p| !p.is_empty()) {
                use std::os::unix::ffi::OsStringExt;
                files0_paths.push(PathBuf::from(std::ffi::OsString::from_vec(part.to_vec())));
            }
            i += 1;
            continue;
        }
        rest.push(a.clone());
        i += 1;
    }
    let mut paths = files0_paths;
    let mut first_expr = rest.len();
    for (i, a) in rest.iter().enumerate() {
        if a.starts_with('-') || a == "!" || a == "(" || a == ")" {
            first_expr = i;
            break;
        }
        paths.push(PathBuf::from(a));
    }
    if paths.is_empty() {
        paths.push(PathBuf::from("."));
    }
    let toks = rest[first_expr..].to_vec();
    let mut parser = ExprParser {
        toks,
        pos: 0,
        maxdepth: None,
        mindepth: None,
        depth_first: false,
        ignore_readdir_race: false,
        output_files: Vec::new(),
        regex_dialect: RegexDialect::Emacs,
    };
    let mut expr = parser.parse_comma();
    if parser.pos != parser.toks.len() {
        usage(&format!("unexpected argument '{}'", parser.toks[parser.pos]));
    }
    if !has_action(&expr) {
        expr = Expr::And(Box::new(expr), Box::new(Expr::Pred(Pred::Print(false))));
    }
    Options {
        paths,
        expr,
        maxdepth: parser.maxdepth,
        mindepth: parser.mindepth,
        depth_first: parser.depth_first,
        follow,
        ignore_readdir_race: parser.ignore_readdir_race,
        output_files: parser.output_files,
    }
}

struct ExprParser {
    toks: Vec<String>,
    pos: usize,
    maxdepth: Option<i32>,
    mindepth: Option<i32>,
    depth_first: bool,
    ignore_readdir_race: bool,
    output_files: Vec<PathBuf>,
    regex_dialect: RegexDialect,
}

impl ExprParser {
    fn peek(&self) -> Option<&str> {
        self.toks.get(self.pos).map(|s| s.as_str())
    }

    fn next(&mut self) -> Option<String> {
        let v = self.toks.get(self.pos).cloned();
        if v.is_some() {
            self.pos += 1;
        }
        v
    }

    fn need_arg(&mut self, flag: &str) -> String {
        match self.next() {
            Some(v) => v,
            None => usage(&format!("missing argument to '{flag}'")),
        }
    }

    fn need_i64(&mut self, flag: &str) -> i64 {
        let v = self.need_arg(flag);
        v.parse().unwrap_or_else(|_| usage(&format!("invalid number '{v}' to '{flag}'")))
    }

    fn need_number(&mut self, flag: &str) -> (i8, i64) {
        let v = self.need_arg(flag);
        let (sign, body) = match v.as_bytes().first() {
            Some(b'+') => (1i8, &v[1..]),
            Some(b'-') => (-1i8, &v[1..]),
            _ => (0i8, v.as_str()),
        };
        let n: i64 = body
            .parse()
            .unwrap_or_else(|_| usage(&format!("invalid number '{v}' to '{flag}'")));
        (sign, n)
    }

    fn output_file(&mut self, flag: &str) -> PathBuf {
        let path = PathBuf::from(self.need_arg(flag));
        self.output_files.push(path.clone());
        path
    }

    fn parse_comma(&mut self) -> Expr {
        let mut left = self.parse_or();
        while self.peek() == Some(",") {
            self.pos += 1;
            let right = self.parse_or();
            left = Expr::Comma(Box::new(left), Box::new(right));
        }
        left
    }

    fn parse_or(&mut self) -> Expr {
        let mut left = self.parse_and();
        while matches!(self.peek(), Some("-o") | Some("-or")) {
            self.pos += 1;
            let right = self.parse_and();
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        left
    }

    fn parse_and(&mut self) -> Expr {
        let mut left = self.parse_not();
        loop {
            match self.peek() {
                Some("-a") | Some("-and") => {
                    self.pos += 1;
                    let right = self.parse_not();
                    left = Expr::And(Box::new(left), Box::new(right));
                }
                Some(")") | Some(",") | Some("-o") | Some("-or") | None => break,
                _ => {
                    let right = self.parse_not();
                    left = Expr::And(Box::new(left), Box::new(right));
                }
            }
        }
        left
    }

    fn parse_not(&mut self) -> Expr {
        if matches!(self.peek(), Some("!") | Some("-not")) {
            self.pos += 1;
            Expr::Not(Box::new(self.parse_not()))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Expr {
        if self.peek() == Some("(") {
            self.pos += 1;
            let e = self.parse_comma();
            if self.peek() != Some(")") {
                usage("missing ')'");
            }
            self.pos += 1;
            return e;
        }
        let flag = match self.next() {
            Some(f) => f,
            None => return Expr::Pred(Pred::True),
        };
        let pred = match flag.as_str() {
            "-name" => Pred::Name(self.need_arg(&flag), false),
            "-iname" => Pred::Name(self.need_arg(&flag), true),
            "-path" | "-wholename" => Pred::PathPat(self.need_arg(&flag), false),
            "-ipath" | "-iwholename" => Pred::PathPat(self.need_arg(&flag), true),
            "-regex" => Pred::RegexPat(self.need_arg(&flag), false, self.regex_dialect),
            "-iregex" => Pred::RegexPat(self.need_arg(&flag), true, self.regex_dialect),
            "-regextype" => {
                let name = match self.next() {
                    Some(v) => v,
                    None => {
                        eprintln!("find: missing argument to `-regextype'");
                        std::process::exit(1);
                    }
                };
                self.regex_dialect = parse_regex_type(&name);
                Pred::Noop
            }
            "-type" => {
                let v = self.need_arg(&flag);
                let c = v.chars().next().unwrap_or('?');
                if !"fdlbcps".contains(c) {
                    usage(&format!("unknown argument to -type: {v}"));
                }
                Pred::Type(c)
            }
            "-xtype" => {
                let v = self.need_arg(&flag);
                let c = v.chars().next().unwrap_or('?');
                if !"fdlbcps".contains(c) {
                    usage(&format!("unknown argument to -xtype: {v}"));
                }
                Pred::XType(c)
            }
            "-lname" => Pred::LName(self.need_arg(&flag), false),
            "-ilname" => Pred::LName(self.need_arg(&flag), true),
            "-size" => {
                let v = self.need_arg(&flag);
                parse_size(&v)
            }
            "-mtime" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('m', s, n)
            }
            "-mmin" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('M', s, n)
            }
            "-atime" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('a', s, n)
            }
            "-amin" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('A', s, n)
            }
            "-ctime" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('c', s, n)
            }
            "-cmin" => {
                let (s, n) = self.need_number(&flag);
                Pred::Time('C', s, n)
            }
            "-used" => {
                let (s, n) = self.need_number(&flag);
                Pred::Used(s, n)
            }
            "-newer" => Pred::Newer(PathBuf::from(self.need_arg(&flag))),
            "-anewer" | "-cnewer" | "-mnewer" => {
                let kind = match flag.as_str() {
                    "-anewer" => 'a',
                    "-cnewer" => 'c',
                    _ => 'm',
                };
                Pred::NewerFile(kind, PathBuf::from(self.need_arg(&flag)))
            }
            "-newermt" | "-newerat" | "-newerct" => {
                let v = self.need_arg(&flag);
                let (secs, nanos) = parse_date(&v).unwrap_or_else(|| usage(&format!("invalid date '{v}' to '{flag}'")));
                let kind = match flag.as_str() {
                    "-newerat" => 'a',
                    "-newerct" => 'c',
                    _ => 'm',
                };
                Pred::NewerXY(kind, secs, nanos)
            }
            "-samefile" => {
                let name = self.need_arg(&flag);
                let m = fs::symlink_metadata(&name).unwrap_or_else(|e| usage(&format!("{name}: {e}")));
                Pred::SameFile(m.dev(), m.ino())
            }
            "-inum" => {
                let (s, n) = self.need_number(&flag);
                Pred::Inum(s, n)
            }
            "-perm" => {
                let v = self.need_arg(&flag);
                parse_perm(&v)
            }
            "-empty" => Pred::Empty,
            "-links" => {
                let (s, n) = self.need_number(&flag);
                Pred::Links(s, n)
            }
            "-user" => Pred::User(self.need_arg(&flag)),
            "-group" => Pred::Group(self.need_arg(&flag)),
            "-uid" => {
                let (s, n) = self.need_number(&flag);
                Pred::Uid(s, n)
            }
            "-gid" => {
                let (s, n) = self.need_number(&flag);
                Pred::Gid(s, n)
            }
            "-nouser" => Pred::NoUser,
            "-nogroup" => Pred::NoGroup,
            "-readable" => Pred::Access(libc::R_OK as u32),
            "-writable" => Pred::Access(libc::W_OK as u32),
            "-executable" => Pred::Access(libc::X_OK as u32),
            "-prune" => Pred::Prune,
            "-print" => Pred::Print(false),
            "-print0" => Pred::Print(true),
            "-printf" => {
                let fmt = self.need_arg(&flag);
                warn_printf_format(&fmt);
                Pred::Printf(fmt)
            }
            "-fprint" => Pred::Fprint(self.output_file(&flag), false),
            "-fprint0" => Pred::Fprint(self.output_file(&flag), true),
            "-fprintf" => {
                let file = self.output_file(&flag);
                let fmt = self.need_arg(&flag);
                warn_printf_format(&fmt);
                Pred::Fprintf(file, fmt)
            }
            "-exec" | "-execdir" => {
                let mut parts = Vec::new();
                let mut plus = false;
                while let Some(a) = self.next() {
                    if a == ";" || a == "+" {
                        plus = a == "+";
                        break;
                    }
                    parts.push(a);
                }
                if parts.is_empty() {
                    usage("missing command after -exec");
                }
                if plus {
                    Pred::ExecPlus(parts)
                } else {
                    Pred::Exec(parts)
                }
            }
            "-delete" => Pred::Delete,
            "-quit" => Pred::Quit,
            "-true" => Pred::True,
            "-false" => Pred::False,
            "-maxdepth" => {
                self.maxdepth = Some(self.need_i64(&flag) as i32);
                Pred::Noop
            }
            "-mindepth" => {
                self.mindepth = Some(self.need_i64(&flag) as i32);
                Pred::Noop
            }
            "-depth" => {
                self.depth_first = true;
                Pred::Noop
            }
            "-noleaf" | "-xdev" | "-mount" | "-follow" | "-nowarn" | "-daystart" => Pred::Noop,
            "-ignore_readdir_race" => {
                self.ignore_readdir_race = true;
                Pred::Noop
            }
            "-noignore_readdir_race" => {
                self.ignore_readdir_race = false;
                Pred::Noop
            }
            "-ls" => Pred::Ls,
            "-fls" => Pred::Fls(self.output_file(&flag)),
            "-ok" | "-okdir" => {
                let mut parts = Vec::new();
                while let Some(a) = self.next() {
                    if a == ";" {
                        break;
                    }
                    if a == "+" {
                        usage(&format!("{flag} only supports ';' termination"));
                    }
                    parts.push(a);
                }
                if parts.is_empty() {
                    usage(&format!("missing command after {flag}"));
                }
                Pred::OkExec(parts)
            }
            _ => usage(&format!("unknown predicate '{flag}'")),
        };
        Expr::Pred(pred)
    }
}

fn now_time() -> (i64, u32) {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos()),
        Err(_) => (0, 0),
    }
}

#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: i64,
    tm_zone: *const u8,
}

extern "C" {
    fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    fn strftime(s: *mut i8, max: usize, format: *const i8, tm: *const Tm) -> usize;
}

fn local_offset(secs: i64) -> i64 {
    unsafe {
        let t = secs;
        let mut tm: Tm = std::mem::zeroed();
        if localtime_r(&t, &mut tm).is_null() {
            0
        } else {
            tm.tm_gmtoff
        }
    }
}

fn strftime_field(secs: i64, code: char) -> String {
    let fmt = [b'%', code as u8, 0u8];
    let mut buf = [0u8; 256];
    unsafe {
        let mut tm: Tm = std::mem::zeroed();
        if localtime_r(&secs, &mut tm).is_null() {
            return String::new();
        }
        let n = strftime(buf.as_mut_ptr() as *mut i8, buf.len(), fmt.as_ptr() as *const i8, &tm);
        if n == 0 {
            String::new()
        } else {
            String::from_utf8_lossy(&buf[..n]).into_owned()
        }
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    }
}

fn local_parts(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let local = secs + local_offset(secs);
    let days = local.div_euclid(86400);
    let rem = local.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn epoch_from_parts(y: i64, m: i64, d: i64, h: i64, mi: i64, s: i64, nano: u32, tz: Option<i64>) -> Option<(i64, u32)> {
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) || !(0..=23).contains(&h)
        || !(0..=59).contains(&mi) || !(0..=60).contains(&s)
    {
        return None;
    }
    let local = days_from_civil(y, m, d) * 86400 + h * 3600 + mi * 60 + s.min(59);
    let epoch = match tz {
        Some(off) => local - off,
        None => {
            let off = local_offset(now_time().0);
            let mut e = local - off;
            let off2 = local_offset(e);
            if off2 != off {
                e = local - off2;
            }
            e
        }
    };
    Some((epoch, nano))
}

fn read_digits(b: &[u8], i: &mut usize, max: Option<usize>) -> Option<i64> {
    let start = *i;
    while *i < b.len() && b[*i].is_ascii_digit() && max.map_or(true, |n| *i - start < n) {
        *i += 1;
    }
    if *i == start {
        return None;
    }
    std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
}

fn parse_rel_date(s: &str, now: (i64, u32)) -> Option<(i64, u32)> {
    let (secs, nanos) = now;
    let lower = s.to_ascii_lowercase();
    let mut words: Vec<&str> = lower.split_whitespace().collect();
    if words.first() == Some(&"in") {
        words.remove(0);
    }
    let n: i64 = match words.first()? {
        &"a" | &"an" | &"one" => 1,
        &"two" => 2,
        &"three" => 3,
        &"four" => 4,
        &"five" => 5,
        &"six" => 6,
        &"seven" => 7,
        &"eight" => 8,
        &"nine" => 9,
        &"ten" => 10,
        v => v.parse().ok()?,
    };
    let unit = match words.get(1)?.trim_end_matches('s') {
        "s" | "sec" | "second" => 0,
        "min" | "minute" => 1,
        "h" | "hr" | "hour" => 2,
        "d" | "day" => 3,
        "w" | "wk" | "week" => 4,
        "m" | "mon" | "month" => 5,
        "y" | "yr" | "year" => 6,
        _ => return None,
    };
    let ago = matches!(words.get(2).copied(), Some("ago") | Some("before"));
    let signed = if ago { -n } else { n };
    if unit <= 4 {
        let mult = [1i64, 60, 3600, 86400, 604800][unit];
        Some((secs.saturating_add(signed.saturating_mul(mult)), nanos))
    } else {
        let (y, m, d, h, mi, se) = local_parts(secs);
        let months = y * 12 + (m - 1) + signed.saturating_mul(if unit == 6 { 12 } else { 1 });
        let ny = months.div_euclid(12);
        let nm = months.rem_euclid(12) + 1;
        epoch_from_parts(ny, nm, d.min(days_in_month(ny, nm)), h, mi, se, nanos, None)
    }
}

fn parse_iso_date(s: &str) -> Option<(i64, u32)> {
    let b = s.as_bytes();
    if !b.first().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return None;
    }
    let mut i = 0;
    let (y, m, d) = if s.len() == 8 && b.iter().all(|c| c.is_ascii_digit()) {
        (
            read_digits(b, &mut i, Some(4))?,
            read_digits(b, &mut i, Some(2))?,
            read_digits(b, &mut i, Some(2))?,
        )
    } else {
        let y = read_digits(b, &mut i, Some(4))?;
        let sep = if i < b.len() && (b[i] == b'-' || b[i] == b'/') {
            let c = b[i];
            i += 1;
            Some(c)
        } else {
            None
        };
        let m = read_digits(b, &mut i, None)?;
        if let Some(c) = sep {
            if i >= b.len() || b[i] != c {
                return None;
            }
            i += 1;
        }
        let d = read_digits(b, &mut i, None)?;
        if sep.is_some() && d > 31 && (1..=12).contains(&y) {
            (d, y, m)
        } else {
            (y, m, d)
        }
    };
    let mut h = 0;
    let mut mi = 0;
    let mut sec = 0;
    let mut nano = 0u32;
    let mut tz = None;
    if i < b.len() && matches!(b[i], b'T' | b't' | b' ') {
        i += 1;
    }
    if i < b.len() && b[i].is_ascii_digit() {
        h = read_digits(b, &mut i, Some(2))?;
        if i < b.len() && b[i] == b':' {
            i += 1;
            mi = read_digits(b, &mut i, Some(2))?;
            if i < b.len() && b[i] == b':' {
                i += 1;
                sec = read_digits(b, &mut i, Some(2))?;
            }
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let mut factor = 100_000_000u32;
            for ch in s.as_bytes()[start..i].iter().take(9) {
                nano += (ch - b'0') as u32 * factor;
                factor /= 10;
            }
        }
    }
    if i < b.len() {
        match b[i] {
            b'Z' | b'z' => {
                tz = Some(0);
                i += 1;
            }
            b'+' | b'-' => {
                let neg = b[i] == b'-';
                i += 1;
                let oh = read_digits(b, &mut i, Some(2))?;
                let om = if i < b.len() && b[i] == b':' {
                    i += 1;
                    read_digits(b, &mut i, Some(2))?
                } else if i < b.len() && b[i].is_ascii_digit() {
                    read_digits(b, &mut i, Some(2))?
                } else {
                    0
                };
                let off = oh * 3600 + om * 60;
                tz = Some(if neg { -off } else { off });
            }
            b' ' => i += 1,
            _ => return None,
        }
    }
    if i != b.len() {
        return None;
    }
    epoch_from_parts(y, m, d, h, mi, sec, nano, tz)
}

fn parse_text_date(s: &str, now: (i64, u32)) -> Option<(i64, u32)> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let clean = s.replace(',', " ");
    let lower = clean.to_ascii_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let pos = words.iter().position(|w| MONTHS.iter().any(|m| m.starts_with(w) && w.len() >= 3))?;
    let month = MONTHS.iter().position(|m| m.starts_with(words[pos])).unwrap_or(0) as i64 + 1;
    let nums: Vec<i64> = words.iter().filter_map(|w| w.parse::<i64>().ok()).collect();
    let (day, year) = match nums.len() {
        0 => (1, local_parts(now.0).0),
        1 => {
            if nums[0] > 31 {
                (1, nums[0])
            } else {
                (nums[0], local_parts(now.0).0)
            }
        }
        _ => {
            if nums[0] > 31 {
                (nums[1], nums[0])
            } else {
                (nums[0], nums[1])
            }
        }
    };
    epoch_from_parts(year, month, day, 0, 0, 0, 0, None)
}

fn parse_date(s: &str) -> Option<(i64, u32)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('@') {
        return rest.parse::<i64>().ok().map(|v| (v, 0));
    }
    let now = now_time();
    match s.to_ascii_lowercase().as_str() {
        "now" | "today" => return Some(now),
        "yesterday" => return Some((now.0 - 86400, now.1)),
        "tomorrow" => return Some((now.0 + 86400, now.1)),
        _ => {}
    }
    parse_rel_date(s, now)
        .or_else(|| parse_iso_date(s))
        .or_else(|| parse_text_date(s, now))
}

fn parse_size(s: &str) -> Pred {
    let (sign, body) = match s.as_bytes().first() {
        Some(b'+') => (1i8, &s[1..]),
        Some(b'-') => (-1i8, &s[1..]),
        _ => (0i8, s),
    };
    let (num, unit) = match body.chars().last() {
        Some(c) if "cwbkMG".contains(c) => (&body[..body.len() - c.len_utf8()], c),
        _ => (body, 'b'),
    };
    let n: i64 = num.parse().unwrap_or_else(|_| usage(&format!("invalid size '{s}'")));
    Pred::Size(unit, sign, n)
}

fn symbolic_perm_bits(c: u8, who: u32) -> Option<u32> {
    let mut out = 0u32;
    if who & 0o400 != 0 {
        out |= match c {
            b'r' => 0o400,
            b'w' => 0o200,
            b'x' | b'X' => 0o100,
            b's' | b'u' => 0o400,
            b'g' => 0o040,
            b'o' => 0o004,
            _ => 0,
        };
    }
    if who & 0o040 != 0 {
        out |= match c {
            b'r' => 0o040,
            b'w' => 0o020,
            b'x' | b'X' => 0o010,
            b's' | b'g' => 0o040,
            b'u' => 0o400,
            b'o' => 0o004,
            _ => 0,
        };
    }
    if who & 0o004 != 0 {
        out |= match c {
            b'r' => 0o004,
            b'w' => 0o002,
            b'x' | b'X' => 0o001,
            b't' => 0o001,
            b'u' => 0o400,
            b'g' => 0o040,
            _ => 0,
        };
    }
    if c == b's' && who & 0o400 != 0 {
        out |= 0o4000;
    }
    if c == b's' && who & 0o040 != 0 {
        out |= 0o2000;
    }
    if c == b't' && who & 0o004 != 0 {
        out |= 0o1000;
    }
    if out == 0 && !matches!(c, b't' | b's' | b'u' | b'g' | b'o') {
        return None;
    }
    Some(out)
}

fn symbolic_perm(s: &str) -> Option<u32> {
    let mut mask = 0u32;
    for clause in s.split(',') {
        let b = clause.as_bytes();
        let mut i = 0;
        let mut who = 0u32;
        while i < b.len() && matches!(b[i], b'u' | b'g' | b'o' | b'a') {
            who |= match b[i] {
                b'u' => 0o400,
                b'g' => 0o040,
                b'o' => 0o004,
                _ => 0o777,
            };
            i += 1;
        }
        if who == 0 {
            who = 0o777;
        }
        let op = *b.get(i)?;
        if !matches!(op, b'+' | b'-' | b'=') {
            return None;
        }
        i += 1;
        let mut bits = 0u32;
        let mut count = 0;
        while i < b.len() {
            bits |= symbolic_perm_bits(b[i], who)?;
            count += 1;
            i += 1;
        }
        if count == 0 {
            return None;
        }
        if op != b'-' {
            mask |= bits;
        }
    }
    Some(mask & 0o7777)
}

fn parse_perm(s: &str) -> Pred {
    let (how, body) = match s.as_bytes().first() {
        Some(b'-') => (1, &s[1..]),
        Some(b'/') => (2, &s[1..]),
        _ => (0, s),
    };
    if body.as_bytes().first().map(|b| b.is_ascii_digit()).unwrap_or(false) {
        Pred::Perm(u32::from_str_radix(body, 8).unwrap_or(0), how)
    } else {
        Pred::Perm(symbolic_perm(body).unwrap_or(0), how)
    }
}

fn glob_match(pat: &str, text: &str, ignore_case: bool) -> bool {
    fn build(pat: &str) -> String {
        let mut out = String::from("^");
        let chars: Vec<char> = pat.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '*' => out.push_str(".*"),
                '?' => out.push('.'),
                '[' => {
                    let mut j = i + 1;
                    let mut negate = false;
                    if j < chars.len() && (chars[j] == '!' || chars[j] == '^') {
                        negate = true;
                        j += 1;
                    }
                    out.push('[');
                    if negate {
                        out.push('^');
                    }
                    while j < chars.len() && chars[j] != ']' {
                        if chars[j] == '\\' || chars[j] == '^' {
                            out.push('\\');
                        }
                        out.push(chars[j]);
                        j += 1;
                    }
                    out.push(']');
                    i = j.min(chars.len() - 1);
                }
                c => {
                    if ".+()|$^\\{}".contains(c) {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
            i += 1;
        }
        out.push('$');
        out
    }
    let p = build(pat);
    let re = match Regex::new(&p, Mode::Ere) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let t = if ignore_case { text.to_lowercase() } else { text.to_string() };
    let p = if ignore_case { p.to_lowercase() } else { p };
    Regex::new(&p, Mode::Ere).map(|r| r.is_match(&t)).unwrap_or_else(|_| re.is_match(text))
}

fn file_type_char(ft: fs::FileType) -> char {
    if ft.is_symlink() {
        'l'
    } else if ft.is_dir() {
        'd'
    } else if ft.is_file() {
        'f'
    } else if ft.is_block_device() {
        'b'
    } else if ft.is_char_device() {
        'c'
    } else if ft.is_fifo() {
        'p'
    } else if ft.is_socket() {
        's'
    } else {
        '?'
    }
}

fn file_type(path: &Path) -> char {
    fs::symlink_metadata(path).map(|m| file_type_char(m.file_type())).unwrap_or('?')
}

fn target_type(path: &Path) -> char {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => fs::metadata(path)
            .map(|m| file_type_char(m.file_type()))
            .unwrap_or('N'),
        _ => file_type(path),
    }
}

fn stat_time(m: &fs::Metadata, kind: char) -> Option<(i64, u32)> {
    match kind {
        'T' | 'm' => m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() as i64, d.subsec_nanos())),
        'A' | 'a' => m
            .accessed()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() as i64, d.subsec_nanos())),
        'C' | 'c' => Some((m.ctime(), m.ctime_nsec() as u32)),
        _ => None,
    }
}

fn passwd_name(file: &str, id: u32) -> Option<String> {
    let data = fs::read_to_string(file).ok()?;
    for line in data.lines() {
        let mut fields = line.split(':');
        let name = fields.next()?;
        let _ = fields.next()?;
        let uid = fields.next()?;
        if uid.parse::<u32>().ok() == Some(id) {
            return Some(name.to_string());
        }
    }
    None
}

fn mode_string(m: &fs::Metadata) -> String {
    let mode = m.mode();
    let ft = m.file_type();
    let mut out = String::with_capacity(10);
    out.push(if ft.is_symlink() {
        'l'
    } else if ft.is_dir() {
        'd'
    } else if ft.is_file() {
        '-'
    } else if ft.is_block_device() {
        'b'
    } else if ft.is_char_device() {
        'c'
    } else if ft.is_fifo() {
        'p'
    } else if ft.is_socket() {
        's'
    } else {
        '?'
    });
    for (read, write, exec, special, special_on, special_off) in [
        (0o400u32, 0o200u32, 0o100u32, 0o4000u32, 's', 'S'),
        (0o040u32, 0o020u32, 0o010u32, 0o2000u32, 's', 'S'),
        (0o004u32, 0o002u32, 0o001u32, 0o1000u32, 't', 'T'),
    ] {
        out.push(if mode & read != 0 { 'r' } else { '-' });
        out.push(if mode & write != 0 { 'w' } else { '-' });
        let x = mode & exec != 0;
        out.push(if mode & special != 0 {
            if x { special_on } else { special_off }
        } else if x {
            'x'
        } else {
            '-'
        });
    }
    out
}

fn size_units(size: u64, unit: char) -> i64 {
    let unit_bytes = match unit {
        'c' => 1,
        'w' => 2,
        'b' => 512,
        'k' => 1024,
        'M' => 1024 * 1024,
        'G' => 1024 * 1024 * 1024,
        _ => 512,
    };
    ((size + unit_bytes - 1) / unit_bytes) as i64
}

fn cmp_signed(actual: i64, sign: i8, wanted: i64) -> bool {
    match sign {
        1 => actual > wanted,
        -1 => actual < wanted,
        _ => actual == wanted,
    }
}

/// Compare a file's age against `-mtime`/`-mmin` style arguments.  GNU find
/// anchors these tests at the time the program started: minute tests use a
/// 60-second window ending at that instant, day tests a 86400-second window
/// ending one day after it (and allow one extra second for `-n`).
fn time_age_matches(stamp: Option<(i64, u32)>, now: (i64, u32), minutes: bool, sign: i8, n: i64) -> bool {
    const NANOS_PER_SEC: i128 = 1_000_000_000;
    let Some((secs, nanos)) = stamp else { return false };
    let age = (now.0 as i128 - secs as i128) * NANOS_PER_SEC + (now.1 as i128 - nanos as i128);
    let unit = (if minutes { 60 } else { 86400 }) as i128 * NANOS_PER_SEC;
    let threshold = n as i128 * unit;
    if minutes {
        match sign {
            1 => age > threshold,
            -1 => age < threshold,
            _ => age >= threshold - unit && age < threshold,
        }
    } else {
        match sign {
            1 => age > threshold + unit,
            -1 => age < threshold + NANOS_PER_SEC,
            _ => age >= threshold && age < threshold + unit,
        }
    }
}

/// -used compares the access time with the inode change time.  GNU counts how
/// many whole 24-hour periods have elapsed between the two, starting at one
/// for anything less than a full day, and never matches when the file was
/// accessed before its inode changed.
fn used_matches(m: &fs::Metadata, sign: i8, n: i64) -> bool {
    const NANOS_PER_SEC: i128 = 1_000_000_000;
    const NANOS_PER_DAY: i128 = 86_400 * NANOS_PER_SEC;
    let (Some((asec, anano)), Some((csec, cnano))) = (stat_time(m, 'a'), stat_time(m, 'c')) else {
        return false;
    };
    let delta = (asec as i128 - csec as i128) * NANOS_PER_SEC + (anano as i128 - cnano as i128);
    if delta < 0 {
        return false;
    }
    let days = delta / NANOS_PER_DAY + 1;
    match sign {
        1 => days > n as i128,
        -1 => days <= n as i128,
        _ => days == n as i128,
    }
}

/// -readable/-writable/-executable use the effective credentials, just like
/// GNU find's euidaccess-based checks.  faccessat with AT_EACCESS is the direct
/// equivalent; the fallback handles platforms without that flag.
fn access_mode(path: &Path, mode: u32) -> bool {
    if let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) {
        let rc = unsafe {
            libc::faccessat(
                libc::AT_FDCWD,
                cpath.as_ptr(),
                mode as libc::c_int,
                libc::AT_EACCESS,
            )
        };
        if rc == 0 {
            return true;
        }
        let err = io::Error::last_os_error().raw_os_error();
        if !matches!(err, Some(libc::ENOSYS) | Some(libc::EINVAL) | Some(libc::EOPNOTSUPP)) {
            return false;
        }
    }
    access_mode_fallback(path, mode)
}

fn in_supplementary_groups(gid: u32) -> bool {
    unsafe {
        let count = libc::getgroups(0, std::ptr::null_mut());
        if count <= 0 {
            return false;
        }
        let mut groups = vec![0 as libc::gid_t; count as usize];
        let n = libc::getgroups(count, groups.as_mut_ptr());
        groups[..n.max(0) as usize].contains(&gid)
    }
}

fn access_mode_fallback(path: &Path, mode: u32) -> bool {
    let Ok(m) = fs::metadata(path) else { return false };
    let bits = m.permissions().mode();
    let want_r = mode & libc::R_OK as u32 != 0;
    let want_w = mode & libc::W_OK as u32 != 0;
    let want_x = mode & libc::X_OK as u32 != 0;
    let euid = unsafe { libc::geteuid() };
    if euid == 0 {
        // Root can read and write regardless of the mode bits, but needs at
        // least one execute bit to execute a file.
        return !want_x || bits & 0o111 != 0;
    }
    let class_bits = if m.uid() == euid {
        (bits >> 6) & 0o7
    } else if m.gid() == unsafe { libc::getegid() } || in_supplementary_groups(m.gid()) {
        (bits >> 3) & 0o7
    } else {
        bits & 0o7
    };
    (!want_r || class_bits & 0o4 != 0)
        && (!want_w || class_bits & 0o2 != 0)
        && (!want_x || class_bits & 0o1 != 0)
}

fn ls_line(path: &Path, meta: Option<&fs::Metadata>) -> Option<String> {
    let m = meta?;
    let secs = stat_time(m, 'm').map(|s| s.0).unwrap_or(0);
    let user = passwd_name("/etc/passwd", m.uid()).unwrap_or_else(|| m.uid().to_string());
    let group = passwd_name("/etc/group", m.gid()).unwrap_or_else(|| m.gid().to_string());
    let link = if m.file_type().is_symlink() {
        fs::read_link(path)
            .map(|t| format!(" -> {}", t.to_string_lossy()))
            .unwrap_or_default()
    } else {
        String::new()
    };
    Some(format!(
        " {:8} {:6} {} {:3} {:<8} {:<8} {:8} {} {} {}:{} {}{}\n",
        m.ino(),
        m.blocks() / 2,
        mode_string(m),
        m.nlink(),
        user,
        group,
        m.len(),
        strftime_field(secs, 'b'),
        strftime_field(secs, 'e'),
        strftime_field(secs, 'H'),
        strftime_field(secs, 'M'),
        path.to_string_lossy(),
        link,
    ))
}

fn eval_pred(p: &Pred, ctx: &mut Ctx) -> bool {
    let meta = if ctx.follow {
        fs::metadata(&ctx.path).ok()
    } else {
        fs::symlink_metadata(&ctx.path).ok()
    };
    match p {
        Pred::Name(pat, icase) => {
            let name = ctx.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            glob_match(pat, &name, *icase)
        }
        Pred::PathPat(pat, icase) => glob_match(pat, ctx.path.as_os_str().to_string_lossy().as_ref(), *icase),
        Pred::RegexPat(pat, icase, dialect) => {
            let text = ctx.path.to_string_lossy();
            let text = if *icase { text.to_lowercase() } else { text.into_owned() };
            find_regex(pat, *dialect, *icase).map(|r| r.is_match(&text)).unwrap_or(false)
        }
        Pred::Type(c) => {
            (if ctx.follow { target_type(&ctx.path) } else { file_type(&ctx.path) }) == *c
        }
        Pred::XType(c) => target_type(&ctx.path) == *c,
        Pred::LName(pat, icase) => fs::read_link(&ctx.path)
            .map(|t| glob_match(pat, &t.to_string_lossy(), *icase))
            .unwrap_or(false),
        Pred::Size(unit, sign, n) => match &meta {
            Some(m) => cmp_signed(size_units(m.len(), *unit), *sign, *n),
            None => false,
        },
        Pred::Time(kind, sign, n) => {
            let Some(m) = &meta else { return false };
            let stat_kind = match kind {
                'M' => 'm',
                'A' => 'a',
                'C' => 'c',
                other => *other,
            };
            time_age_matches(stat_time(m, stat_kind), ctx.now, matches!(kind, 'M' | 'A' | 'C'), *sign, *n)
        }
        Pred::Used(sign, n) => meta.as_ref().map(|m| used_matches(m, *sign, *n)).unwrap_or(false),
        Pred::Newer(other) => {
            let (Some(m), Some(o)) = (meta.as_ref(), fs::metadata(other).ok()) else { return false };
            m.modified().ok() > o.modified().ok()
        }
        Pred::NewerFile(kind, other) => match (&meta, fs::symlink_metadata(other).ok()) {
            (Some(m), Some(o)) => match (stat_time(m, *kind), stat_time(&o, 'm')) {
                (Some(a), Some(b)) => a > b,
                _ => false,
            },
            _ => false,
        },
        Pred::NewerXY(kind, secs, nanos) => match &meta {
            Some(m) => stat_time(m, *kind).map(|stamp| stamp > (*secs, *nanos)).unwrap_or(false),
            None => false,
        },
        Pred::SameFile(dev, ino) => meta
            .as_ref()
            .map(|m| m.dev() == *dev && m.ino() == *ino)
            .unwrap_or(false),
        Pred::Inum(sign, n) => meta.as_ref().map(|m| cmp_signed(m.ino() as i64, *sign, *n)).unwrap_or(false),
        Pred::Perm(mode, how) => match &meta {
            Some(m) => {
                let actual = m.permissions().mode() & 0o7777;
                match how {
                    1 => actual & mode == *mode,
                    2 => actual & mode != 0,
                    _ => {
                        let wanted = mode & 0o777;
                        actual & 0o777 == wanted
                    }
                }
            }
            None => false,
        },
        Pred::Empty => match file_type(&ctx.path) {
            'd' => fs::read_dir(&ctx.path).map(|mut d| d.next().is_none()).unwrap_or(false),
            _ => meta.map(|m| m.len() == 0).unwrap_or(false),
        },
        Pred::Links(sign, n) => meta.as_ref().map(|m| cmp_signed(m.nlink() as i64, *sign, *n)).unwrap_or(false),
        Pred::User(name) => match &meta {
            Some(m) => {
                if let Ok(uid) = name.parse::<u32>() {
                    m.uid() == uid
                } else {
                    passwd_id("/etc/passwd", name) == Some(m.uid())
                }
            }
            None => false,
        },
        Pred::Group(name) => match &meta {
            Some(m) => {
                if let Ok(gid) = name.parse::<u32>() {
                    m.gid() == gid
                } else {
                    passwd_id("/etc/group", name) == Some(m.gid())
                }
            }
            None => false,
        },
        Pred::Uid(sign, n) => meta.as_ref().map(|m| cmp_signed(m.uid() as i64, *sign, *n)).unwrap_or(false),
        Pred::Gid(sign, n) => meta.as_ref().map(|m| cmp_signed(m.gid() as i64, *sign, *n)).unwrap_or(false),
        Pred::NoUser => meta
            .as_ref()
            .map(|m| passwd_name("/etc/passwd", m.uid()).is_none())
            .unwrap_or(false),
        Pred::NoGroup => meta
            .as_ref()
            .map(|m| passwd_name("/etc/group", m.gid()).is_none())
            .unwrap_or(false),
        Pred::Prune => {
            ctx.prune = true;
            true
        }
        Pred::Print(nul) => {
            let text = ctx.path.to_string_lossy();
            let _ = ctx.out.write_all(text.as_bytes());
            let _ = ctx.out.write_all(if *nul { b"\0" } else { b"\n" });
            true
        }
        Pred::Printf(fmt) => {
            let text = format_printf(fmt, &ctx.path, &ctx.root, ctx.depth, meta.as_ref());
            let _ = ctx.out.write_all(text.as_bytes());
            true
        }
        Pred::Fprint(file, nul) => {
            let text = ctx.path.to_string_lossy().into_owned();
            if let Some(out) = ctx.output_file(file) {
                let _ = out.write_all(text.as_bytes());
                let _ = out.write_all(if *nul { b"\0" } else { b"\n" });
            }
            true
        }
        Pred::Fprintf(file, fmt) => {
            let text = format_printf(fmt, &ctx.path, &ctx.root, ctx.depth, meta.as_ref());
            if let Some(out) = ctx.output_file(file) {
                let _ = out.write_all(text.as_bytes());
            }
            true
        }
        Pred::Ls => {
            if let Some(line) = ls_line(&ctx.path, meta.as_ref()) {
                let _ = ctx.out.write_all(line.as_bytes());
            }
            true
        }
        Pred::Fls(file) => {
            if let Some(line) = ls_line(&ctx.path, meta.as_ref()) {
                if let Some(out) = ctx.output_file(file) {
                    let _ = out.write_all(line.as_bytes());
                }
            }
            true
        }
        Pred::Access(mode) => access_mode(&ctx.path, *mode),
        Pred::Exec(parts) => {
            let mut args = Vec::new();
            for part in parts {
                args.push(part.replace("{}", ctx.path.as_os_str().to_string_lossy().as_ref()));
            }
            let ok = Command::new(&args[0])
                .args(&args[1..])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                ctx.exec_failed = true;
            }
            ok
        }
        Pred::ExecPlus(parts) => {
            // GNU find defers -exec ... {} + until the end of the traversal
            // batch: every matching path becomes one additional argument to a
            // single invocation of the command.
            let path = ctx.path.to_path_buf();
            if let Some(batch) = ctx.exec_batches.iter_mut().find(|b| b.args.as_slice() == parts.as_slice()) {
                batch.paths.push(path);
            } else {
                ctx.exec_batches.push(ExecBatch {
                    args: parts.clone(),
                    paths: vec![path],
                });
            }
            true
        }
        Pred::OkExec(parts) => {
            // -ok asks for confirmation on stderr before running the command;
            // declining is not a find error, it simply skips the action.
            eprint!("? ");
            let _ = io::stderr().flush();
            let mut answer = String::new();
            let read = io::stdin().read_line(&mut answer).unwrap_or(0);
            if read == 0 || !(answer.starts_with('y') || answer.starts_with('Y')) {
                return false;
            }
            let mut args = Vec::new();
            for part in parts {
                args.push(part.replace("{}", ctx.path.as_os_str().to_string_lossy().as_ref()));
            }
            let ok = Command::new(&args[0])
                .args(&args[1..])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !ok {
                ctx.exec_failed = true;
            }
            ok
        }
        Pred::Delete => {
            let ft = file_type(&ctx.path);
            let ok = if ft == 'd' {
                fs::remove_dir(&ctx.path).is_ok()
            } else {
                fs::remove_file(&ctx.path).is_ok()
            };
            ok
        }
        Pred::Quit => {
            ctx.quit = true;
            true
        }
        Pred::True => true,
        Pred::False => false,
        Pred::Noop => true,
    }
}

fn passwd_id(file: &str, name: &str) -> Option<u32> {
    let data = fs::read_to_string(file).ok()?;
    for line in data.lines() {
        let mut fields = line.split(':');
        let n = fields.next()?;
        let _ = fields.next()?;
        let id = fields.next()?;
        if n == name {
            return id.parse().ok();
        }
    }
    None
}

#[derive(Clone, Copy, Default)]
struct PrintfFlags {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
}

/// A parsed piece of a `-printf` format string.  Warnings are emitted once
/// when the format argument is parsed; evaluation only renders the tokens.
enum PrintfToken {
    Text(String),
    Field {
        flags: PrintfFlags,
        width: Option<usize>,
        precision: Option<usize>,
        conv: char,
        field: Option<char>,
    },
}

#[derive(Clone, Copy)]
enum PrintfKind {
    Str,
    Depth,
    Inode,
    Mode,
    PlainNum,
}

fn printf_known_conv(c: char) -> bool {
    // 'a', 'c', 'H' and 'Z' are GNU directives we do not render yet; they are
    // still recognized so that parsing them does not produce a warning.
    matches!(
        c,
        'p' | 'P'
            | 'f'
            | 'h'
            | 'y'
            | 'Y'
            | 's'
            | 'n'
            | 'm'
            | 'u'
            | 'g'
            | 'k'
            | 'b'
            | 'l'
            | 'D'
            | 'i'
            | 'd'
            | 'T'
            | 'A'
            | 'C'
            | 'a'
            | 'c'
            | 'H'
            | 'Z'
    )
}

/// Parse a `-printf` format into literal text and conversion fields.  GNU
/// accepts flags in a fixed order (`-`, `+`/space, `#`, `0`), then a width,
/// then `.precision`; anything else at a flag position is an unknown
/// conversion and the whole consumed prefix is printed literally.
fn printf_tokens(fmt: &str, warn: bool) -> Vec<PrintfToken> {
    let mut toks = Vec::new();
    let mut text = String::new();
    let mut it = fmt.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            let Some(e) = it.next() else {
                if warn {
                    eprintln!("find: warning: escape `\\' followed by nothing at all");
                }
                text.push('\\');
                break;
            };
            match e {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                'a' => text.push('\u{7}'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{c}'),
                'v' => text.push('\u{b}'),
                '\\' => text.push('\\'),
                // Stop processing this format (and do not warn about the
                // remainder, which GNU never parses).
                'c' => break,
                '0'..='7' => {
                    let mut val = e.to_digit(8).unwrap();
                    for _ in 0..2 {
                        let Some(d) = it.peek().and_then(|d| d.to_digit(8)) else { break };
                        val = val * 8 + d;
                        it.next();
                    }
                    text.push(char::from_u32(val & 0xff).unwrap_or('\u{fffd}'));
                }
                other => {
                    if warn {
                        eprintln!("find: warning: unrecognized escape `\\{other}'");
                    }
                    text.push('\\');
                    text.push(other);
                }
            }
            continue;
        }
        if c != '%' {
            text.push(c);
            continue;
        }
        if !text.is_empty() {
            toks.push(PrintfToken::Text(std::mem::take(&mut text)));
        }
        if matches!(it.peek(), Some('%')) {
            it.next();
            text.push('%');
            continue;
        }
        let mut flags = PrintfFlags::default();
        let mut raw = String::from("%");
        if matches!(it.peek(), Some('-')) {
            flags.left = true;
            raw.push(it.next().unwrap());
        }
        if matches!(it.peek(), Some('+') | Some(' ')) {
            let f = it.next().unwrap();
            flags.plus = f == '+';
            flags.space = f == ' ';
            raw.push(f);
        }
        if matches!(it.peek(), Some('#')) {
            flags.alt = true;
            raw.push(it.next().unwrap());
        }
        if matches!(it.peek(), Some('0')) {
            flags.zero = true;
            raw.push(it.next().unwrap());
        }
        let mut width = None;
        let mut digits = String::new();
        while it.peek().is_some_and(|d| d.is_ascii_digit()) {
            digits.push(it.next().unwrap());
        }
        if !digits.is_empty() {
            width = digits.parse().ok();
            raw.push_str(&digits);
        }
        let mut precision = None;
        if matches!(it.peek(), Some('.')) {
            raw.push(it.next().unwrap());
            let mut p = String::new();
            while it.peek().is_some_and(|d| d.is_ascii_digit()) {
                p.push(it.next().unwrap());
            }
            precision = Some(if p.is_empty() { 0 } else { p.parse().unwrap_or(usize::MAX) });
            raw.push_str(&p);
        }
        let Some(conv) = it.next() else {
            text.push_str(&raw);
            break;
        };
        raw.push(conv);
        if !printf_known_conv(conv) {
            if warn {
                eprintln!("find: warning: unrecognized format directive `%{}'", conv);
            }
            text.push_str(&raw);
            continue;
        }
        let field = if matches!(conv, 'T' | 'A' | 'C') {
            match it.next() {
                Some(f) => Some(f),
                None => {
                    if warn {
                        eprintln!("find: warning: format directive `%{}' should be followed by another character", conv);
                    }
                    text.push_str(&raw);
                    continue;
                }
            }
        } else {
            None
        };
        toks.push(PrintfToken::Field {
            flags,
            width,
            precision,
            conv,
            field,
        });
    }
    if !text.is_empty() {
        toks.push(PrintfToken::Text(text));
    }
    toks
}

/// GNU prints warnings for malformed escapes/conversions when the format
/// argument is parsed, i.e. once per `-printf`/`-fprintf`, not once per file.
fn warn_printf_format(fmt: &str) {
    let _ = printf_tokens(fmt, true);
}

fn pad_spaces(mut val: String, width: Option<usize>, left: bool) -> String {
    let Some(width) = width else { return val };
    let len = val.chars().count();
    if len >= width {
        return val;
    }
    let pad = " ".repeat(width - len);
    if left {
        val.push_str(&pad);
        val
    } else {
        format!("{pad}{val}")
    }
}

fn printf_pad(
    mut val: String,
    kind: PrintfKind,
    flags: PrintfFlags,
    width: Option<usize>,
    precision: Option<usize>,
) -> String {
    match kind {
        PrintfKind::Str => {
            if let Some(p) = precision {
                val = val.chars().take(p).collect();
            }
            pad_spaces(val, width, flags.left)
        }
        PrintfKind::PlainNum => pad_spaces(val, width, flags.left),
        PrintfKind::Depth | PrintfKind::Inode | PrintfKind::Mode => {
            let mut prefix = String::new();
            match kind {
                PrintfKind::Depth if flags.plus => prefix.push('+'),
                PrintfKind::Depth if flags.space => prefix.push(' '),
                PrintfKind::Mode if flags.alt => prefix.push('0'),
                _ => {}
            }
            if let Some(p) = precision {
                if val.len() < p {
                    val = format!("{}{}", "0".repeat(p - val.len()), val);
                }
            } else if flags.zero && !flags.left {
                if let Some(w) = width {
                    let need = w.saturating_sub(prefix.len() + val.len());
                    if need > 0 {
                        val = format!("{}{}", "0".repeat(need), val);
                    }
                }
            }
            prefix.push_str(&val);
            pad_spaces(prefix, width, flags.left)
        }
    }
}

fn format_printf(fmt: &str, path: &Path, root: &Path, depth: i32, meta: Option<&fs::Metadata>) -> String {
    let text = path.to_string_lossy();
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| text.to_string());
    let parent = path
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ".".to_string());
    let ty = file_type(path).to_string();
    let target_ty = target_type(path).to_string();
    let mut out = String::new();
    for tok in printf_tokens(fmt, false) {
        let PrintfToken::Field {
            flags,
            width,
            precision,
            conv,
            field,
        } = tok
        else {
            if let PrintfToken::Text(s) = tok {
                out.push_str(&s);
            }
            continue;
        };
        let (val, kind): (String, PrintfKind) = match conv {
            'P' => (rel.clone(), PrintfKind::Str),
            'p' => (text.to_string(), PrintfKind::Str),
            'f' => (name.clone(), PrintfKind::Str),
            'h' => (parent.clone(), PrintfKind::Str),
            'y' => (ty.clone(), PrintfKind::Str),
            'Y' => (target_ty.clone(), PrintfKind::Str),
            's' => (
                meta.map(|m| m.len().to_string()).unwrap_or_default(),
                PrintfKind::PlainNum,
            ),
            'n' => (
                meta.map(|m| m.nlink().to_string()).unwrap_or_default(),
                PrintfKind::PlainNum,
            ),
            'm' => (
                meta.map(|m| format!("{:o}", m.permissions().mode() & 0o7777))
                    .unwrap_or_default(),
                PrintfKind::Mode,
            ),
            'u' => (
                meta.map(|m| passwd_name("/etc/passwd", m.uid()).unwrap_or_else(|| m.uid().to_string()))
                    .unwrap_or_default(),
                PrintfKind::Str,
            ),
            'g' => (
                meta.map(|m| passwd_name("/etc/group", m.gid()).unwrap_or_else(|| m.gid().to_string()))
                    .unwrap_or_default(),
                PrintfKind::Str,
            ),
            'k' => (
                meta.map(|m| (m.blocks() / 2).to_string()).unwrap_or_default(),
                PrintfKind::PlainNum,
            ),
            'b' => (
                meta.map(|m| m.blocks().to_string()).unwrap_or_default(),
                PrintfKind::PlainNum,
            ),
            'l' => (
                fs::read_link(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                PrintfKind::Str,
            ),
            'D' => (
                meta.map(|m| m.dev().to_string()).unwrap_or_default(),
                PrintfKind::PlainNum,
            ),
            'i' => (
                meta.map(|m| m.ino().to_string()).unwrap_or_default(),
                PrintfKind::Inode,
            ),
            'T' | 'A' | 'C' => {
                let f = field.unwrap_or('\0');
                if f.is_ascii_alphabetic() || matches!(f, '@' | '+' | '%') {
                    let stamp = meta.and_then(|m| stat_time(m, conv));
                    let val = match f {
                        '@' => stamp
                            .map(|(secs, nanos)| format!("{secs}.{:010}", nanos as u64 * 10))
                            .unwrap_or_default(),
                        '+' => match stamp {
                            Some((secs, nanos)) => format!(
                                "{}+{}.{:010}",
                                strftime_field(secs, 'F'),
                                strftime_field(secs, 'T').split('.').next().unwrap_or(""),
                                nanos as u64 * 10
                            ),
                            None => String::new(),
                        },
                        c => match stamp {
                            Some((secs, nanos)) => {
                                let base = strftime_field(secs, c);
                                match c {
                                    'S' | 'T' => format!("{base}.{:010}", nanos as u64 * 10),
                                    _ => base,
                                }
                            }
                            None => String::new(),
                        },
                    };
                    (val, PrintfKind::Str)
                } else {
                    (format!("%{f}"), PrintfKind::Str)
                }
            }
            'd' => (depth.to_string(), PrintfKind::Depth),
            // Recognized GNU directives that this implementation does not
            // render yet; keep the historical literal output.
            'a' | 'c' | 'H' | 'Z' => (format!("%{conv}"), PrintfKind::Str),
            _ => (format!("%{conv}"), PrintfKind::Str),
        };
        out.push_str(&printf_pad(val, kind, flags, width, precision));
    }
    out
}

fn eval(expr: &Expr, ctx: &mut Ctx) -> bool {
    match expr {
        Expr::Pred(p) => eval_pred(p, ctx),
        Expr::Not(e) => !eval(e, ctx),
        Expr::And(a, b) => eval(a, ctx) && eval(b, ctx),
        Expr::Or(a, b) => eval(a, ctx) || eval(b, ctx),
        Expr::Comma(a, b) => {
            let _ = eval(a, ctx);
            eval(b, ctx)
        }
    }
}

/// Run the deferred `-exec ... {} +` commands after the traversal.
fn run_exec_batches(ctx: &mut Ctx) {
    let mut failed = false;
    for batch in &ctx.exec_batches {
        if batch.paths.is_empty() {
            // GNU find does not invoke the command when nothing matched.
            continue;
        }
        let mut args = Vec::new();
        let mut substituted = false;
        for part in &batch.args {
            if part.contains("{}") {
                for path in &batch.paths {
                    args.push(part.replace("{}", path.to_string_lossy().as_ref()));
                }
                substituted = true;
            } else {
                args.push(part.clone());
            }
        }
        if !substituted {
            args.extend(batch.paths.iter().map(|p| p.to_string_lossy().into_owned()));
        }
        let ok = Command::new(&args[0])
            .args(&args[1..])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            failed = true;
        }
    }
    ctx.exec_batches.clear();
    if failed {
        ctx.exec_failed = true;
    }
}

fn visit(path: &Path, depth: i32, opts: &Options, ctx: &mut Ctx) {
    if ctx.quit {
        return;
    }
    if let Some(max) = opts.maxdepth {
        if depth > max {
            return;
        }
    }
    if let Some(min) = opts.mindepth {
        if depth < min {
            let is_dir = if ctx.follow { target_type(path) } else { file_type(path) } == 'd';
            if is_dir && !ctx.prune {
                walk_dir(path, depth, opts, ctx);
            }
            return;
        }
    }
    ctx.path = path.to_path_buf();
    ctx.depth = depth;
    ctx.prune = false;
    let is_dir = if ctx.follow {
        target_type(path) == 'd'
    } else {
        file_type(path) == 'd'
    };
    if !opts.depth_first {
        let _ = eval(&opts.expr, ctx);
        if ctx.quit {
            return;
        }
    }
    if is_dir && !ctx.prune {
        walk_dir(path, depth, opts, ctx);
        ctx.path = path.to_path_buf();
        ctx.depth = depth;
        ctx.prune = false;
    }
    if opts.depth_first {
        let _ = eval(&opts.expr, ctx);
    }
}

fn walk_dir(dir: &Path, depth: i32, opts: &Options, ctx: &mut Ctx) {
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            if !(opts.ignore_readdir_race && e.kind() == io::ErrorKind::NotFound) {
                eprintln!("find: '{}': {}", dir.display(), e);
            }
            return;
        }
    };
    for entry in rd.flatten() {
        if ctx.quit {
            break;
        }
        visit(&entry.path(), depth + 1, opts, ctx);
    }
}

fn main() {
    let now = now_time();
    let opts = parse_args();
    let mut files = HashMap::new();
    for path in &opts.output_files {
        if !files.contains_key(path) {
            match OpenOptions::new().write(true).create(true).truncate(true).open(path) {
                Ok(f) => {
                    files.insert(path.clone(), BufWriter::new(f));
                }
                Err(e) => eprintln!("find: cannot open '{}': {}", path.display(), e),
            }
        }
    }
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut ctx = Ctx {
        path: PathBuf::new(),
        root: PathBuf::new(),
        follow: opts.follow,
        depth: 0,
        prune: false,
        quit: false,
        now,
        out: &mut out,
        files,
        exec_batches: Vec::new(),
        exec_failed: false,
    };
    for path in &opts.paths {
        ctx.root = path.clone();
        visit(path, 0, &opts, &mut ctx);
        if ctx.quit {
            break;
        }
    }
    let _ = ctx.out.flush();
    run_exec_batches(&mut ctx);
    let _ = ctx.out.flush();
    if ctx.exec_failed {
        std::process::exit(1);
    }
}
