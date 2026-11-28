use sfc::regex::{Mode, Regex};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "find (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: find [-H] [-L] [-P] [-Olevel] [path...] [expression]\n";

#[derive(Clone)]
enum Pred {
    Name(String, bool),
    PathPat(String, bool),
    RegexPat(String, bool),
    Type(char),
    Size(char, i8, i64),
    Time(char, i8, i64),
    Newer(PathBuf),
    Perm(u32, u8),
    Empty,
    Links(i8, i64),
    User(String),
    Group(String),
    Prune,
    Print(bool),
    Printf(String),
    Exec(Vec<String>),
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

fn has_action(e: &Expr) -> bool {
    match e {
        Expr::Pred(Pred::Print(_) | Pred::Printf(_) | Pred::Exec(_) | Pred::Delete | Pred::Quit | Pred::Prune) => true,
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
}

struct Ctx<'a> {
    path: PathBuf,
    depth: i32,
    prune: bool,
    quit: bool,
    out: &'a mut dyn Write,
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
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-H" || a == "-L" || a == "-P" || (a.starts_with("-O") && a[2..].chars().all(|c| c.is_ascii_digit())) {
            i += 1;
            continue;
        }
        rest.push(a.clone());
        i += 1;
    }
    let mut paths = Vec::new();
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
    }
}

struct ExprParser {
    toks: Vec<String>,
    pos: usize,
    maxdepth: Option<i32>,
    mindepth: Option<i32>,
    depth_first: bool,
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
            "-path" => Pred::PathPat(self.need_arg(&flag), false),
            "-ipath" => Pred::PathPat(self.need_arg(&flag), true),
            "-regex" => Pred::RegexPat(self.need_arg(&flag), false),
            "-iregex" => Pred::RegexPat(self.need_arg(&flag), true),
            "-type" => {
                let v = self.need_arg(&flag);
                let c = v.chars().next().unwrap_or('?');
                if !"fdlbcps".contains(c) {
                    usage(&format!("unknown argument to -type: {v}"));
                }
                Pred::Type(c)
            }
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
            "-newer" => Pred::Newer(PathBuf::from(self.need_arg(&flag))),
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
            "-prune" => Pred::Prune,
            "-print" => Pred::Print(false),
            "-print0" => Pred::Print(true),
            "-printf" => Pred::Printf(self.need_arg(&flag)),
            "-exec" | "-execdir" => {
                let mut parts = Vec::new();
                while let Some(a) = self.next() {
                    if a == ";" || a == "+" {
                        break;
                    }
                    parts.push(a);
                }
                if parts.is_empty() {
                    usage("missing command after -exec");
                }
                Pred::Exec(parts)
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
            "-ls" | "-fls" | "-fprint" | "-fprint0" | "-fprintf" | "-ok" | "-okdir" => {
                let _ = self.need_arg(&flag);
                Pred::Noop
            }
            _ => usage(&format!("unknown predicate '{flag}'")),
        };
        Expr::Pred(pred)
    }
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

fn parse_perm(s: &str) -> Pred {
    if let Some(rest) = s.strip_prefix('-') {
        Pred::Perm(u32::from_str_radix(rest, 8).unwrap_or(0), 1)
    } else if let Some(rest) = s.strip_prefix('/') {
        Pred::Perm(u32::from_str_radix(rest, 8).unwrap_or(0), 2)
    } else {
        Pred::Perm(u32::from_str_radix(s, 8).unwrap_or(0), 0)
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

fn file_type(path: &Path) -> char {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            let ft = m.file_type();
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
        Err(_) => '?',
    }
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

fn eval_pred(p: &Pred, ctx: &mut Ctx) -> bool {
    let meta = fs::symlink_metadata(&ctx.path).ok();
    match p {
        Pred::Name(pat, icase) => {
            let name = ctx.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            glob_match(pat, &name, *icase)
        }
        Pred::PathPat(pat, icase) => glob_match(pat, ctx.path.as_os_str().to_string_lossy().as_ref(), *icase),
        Pred::RegexPat(pat, icase) => {
            let p = if *icase { pat.to_lowercase() } else { pat.clone() };
            let text = ctx.path.to_string_lossy();
            let text = if *icase { text.to_lowercase() } else { text.into_owned() };
            Regex::new(&p, Mode::Ere).map(|r| r.is_match(&text)).unwrap_or(false)
        }
        Pred::Type(c) => file_type(&ctx.path) == *c,
        Pred::Size(unit, sign, n) => match &meta {
            Some(m) => cmp_signed(size_units(m.len(), *unit), *sign, *n),
            None => false,
        },
        Pred::Time(kind, sign, n) => {
            let Some(m) = &meta else { return false };
            let time = match kind {
                'm' | 'M' => m.modified().ok(),
                'a' | 'A' => m.accessed().ok(),
                'c' | 'C' => m.created().ok(),
                _ => None,
            };
            let Some(time) = time else { return false };
            let age = SystemTime::now()
                .duration_since(time)
                .unwrap_or_default()
                .as_secs() as i64
                / if matches!(kind, 'M' | 'A' | 'C') { 60 } else { 86400 };
            cmp_signed(age, *sign, *n)
        }
        Pred::Newer(other) => {
            let (Some(m), Some(o)) = (meta.as_ref(), fs::metadata(other).ok()) else { return false };
            m.modified().ok() > o.modified().ok()
        }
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
            let text = format_printf(fmt, &ctx.path, meta.as_ref());
            let _ = ctx.out.write_all(text.as_bytes());
            true
        }
        Pred::Exec(parts) => {
            let mut args = Vec::new();
            for part in parts {
                args.push(part.replace("{}", ctx.path.as_os_str().to_string_lossy().as_ref()));
            }
            Command::new(&args[0])
                .args(&args[1..])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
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

fn format_printf(fmt: &str, path: &Path, meta: Option<&fs::Metadata>) -> String {
    let text = path.to_string_lossy();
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
    let mut out = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
            continue;
        }
        if c != '%' {
            out.push(c);
            continue;
        }
        if chars.peek() == Some(&'%') {
            chars.next();
            out.push('%');
            continue;
        }
        let Some(spec) = chars.next() else { break };
        let val = match spec {
            'p' => text.to_string(),
            'f' => name.clone(),
            'h' => parent.clone(),
            'y' => ty.clone(),
            's' => meta.map(|m| m.len().to_string()).unwrap_or_default(),
            'n' => meta.map(|m| m.nlink().to_string()).unwrap_or_default(),
            'm' => meta.map(|m| format!("{:o}", m.permissions().mode() & 0o7777)).unwrap_or_default(),
            'T' => {
                if chars.peek() == Some(&'@') {
                    chars.next();
                    meta.and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| format!("{}.{:09}", d.as_secs(), d.subsec_nanos()))
                        .unwrap_or_default()
                } else {
                    String::new()
                }
            }
            'd' => parent.clone(),
            'D' => path
                .canonicalize()
                .ok()
                .and_then(|p| p.parent().map(|p| p.to_string_lossy().into_owned()))
                .unwrap_or_default(),
            '\n' => "\n".to_string(),
            '\t' => "\t".to_string(),
            '\\' => "\\".to_string(),
            other => format!("%{other}"),
        };
        out.push_str(&val);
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
            if file_type(path) == 'd' && !ctx.prune {
                walk_dir(path, depth, opts, ctx);
            }
            return;
        }
    }
    ctx.path = path.to_path_buf();
    ctx.depth = depth;
    ctx.prune = false;
    let is_dir = file_type(path) == 'd';
    if !opts.depth_first {
        let _ = eval(&opts.expr, ctx);
        if ctx.quit {
            return;
        }
    }
    if is_dir && !ctx.prune {
        walk_dir(path, depth, opts, ctx);
        ctx.path = path.to_path_buf();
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
            eprintln!("find: '{}': {}", dir.display(), e);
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
    let opts = parse_args();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut ctx = Ctx {
        path: PathBuf::new(),
        depth: 0,
        prune: false,
        quit: false,
        out: &mut out,
    };
    for path in &opts.paths {
        visit(path, 0, &opts, &mut ctx);
        if ctx.quit {
            break;
        }
    }
    let _ = ctx.out.flush();
}
