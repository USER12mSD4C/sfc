use std::collections::{HashSet, VecDeque};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: realpath [OPTION]... FILE...
Print the resolved absolute file name.

  -E, --canonicalize           all but the last component must exist (default)
  -e, --canonicalize-existing  all components of the path must exist
  -m, --canonicalize-missing   no path components need exist or be a directory
  -s, --strip, --no-symlinks   don't expand symlinks
  -z, --zero                   end each output line with NUL, not newline
      --relative-to=DIR        print the resolved path relative to DIR
      --relative-base=DIR      print absolute paths unless paths below DIR
  -q, --quiet                  suppress most error messages
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "realpath (sfc) 1.6.0\n";

const ELOOP: i32 = 40;
const ENOTDIR: i32 = 20;
// GNU's canonicalize-missing stops following a detected symlink loop after
// this many symlink expansions and prints the unresolved target path.
const MISSING_LOOP_HOPS: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    AllButLast,
    Existing,
    Missing,
    Strip,
}

struct Config {
    mode: Mode,
    zero: bool,
    quiet: bool,
    relative_to: Option<OsString>,
    relative_base: Option<OsString>,
    paths: Vec<OsString>,
}

fn io_message(e: &io::Error) -> String {
    let text = e.to_string();
    match text.rfind(" (os error ") {
        Some(idx) => text[..idx].to_string(),
        None => text,
    }
}

#[derive(Clone)]
enum Token {
    Root,
    Cur,
    Parent,
    Normal(OsString),
}

fn tokens(path: &Path) -> Vec<Token> {
    path.components()
        .map(|c| match c {
            Component::RootDir => Token::Root,
            Component::CurDir => Token::Cur,
            Component::ParentDir => Token::Parent,
            Component::Normal(name) => Token::Normal(name.to_os_string()),
            Component::Prefix(_) => Token::Root,
        })
        .collect()
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for token in tokens(path) {
        match token {
            Token::Root => out = PathBuf::from("/"),
            Token::Cur => {}
            Token::Parent => {
                out.pop();
            }
            Token::Normal(name) => out.push(name),
        }
    }
    out
}

enum Step {
    Continue,
    Done(PathBuf),
}

struct Resolver {
    pending: VecDeque<Token>,
    seen: HashSet<PathBuf>,
    hops: usize,
    looped: bool,
    mode: Mode,
}

impl Resolver {
    fn new(mode: Mode) -> Self {
        Self {
            pending: VecDeque::new(),
            seen: HashSet::new(),
            hops: 0,
            looped: false,
            mode,
        }
    }

    fn resolve(mut self, path: &Path) -> io::Result<PathBuf> {
        let mut out = if path.is_absolute() {
            PathBuf::from("/")
        } else {
            fs::canonicalize(".")?
        };
        self.pending.extend(tokens(path));

        while let Some(token) = self.pending.pop_front() {
            match token {
                Token::Root => out = PathBuf::from("/"),
                Token::Cur => {}
                Token::Parent => {
                    out.pop();
                }
                Token::Normal(name) => {
                    let last = !self.pending.iter().any(|t| matches!(t, Token::Normal(_)));
                    match self.step(&mut out, &name, last)? {
                        Step::Continue => {}
                        Step::Done(resolved) => return Ok(resolved),
                    }
                }
            }
        }
        Ok(out)
    }

    fn step(&mut self, out: &mut PathBuf, name: &OsString, last: bool) -> io::Result<Step> {
        if self.mode != Mode::Missing
            && out.as_path() != Path::new("/")
            && fs::metadata(out.as_path())
                .map(|m| !m.is_dir())
                .unwrap_or(false)
        {
            return Err(io::Error::from_raw_os_error(ENOTDIR));
        }

        let candidate = out.join(name);
        match fs::canonicalize(&candidate) {
            Ok(resolved) => {
                *out = resolved;
                Ok(Step::Continue)
            }
            Err(e) => match fs::symlink_metadata(&candidate) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    let target = fs::read_link(&candidate)?;
                    if !self.seen.insert(candidate.clone()) {
                        if self.mode == Mode::Missing {
                            self.looped = true;
                        } else {
                            return Err(io::Error::from_raw_os_error(ELOOP));
                        }
                    }
                    let next = if target.is_absolute() {
                        target
                    } else {
                        out.join(target)
                    };
                    if self.looped && self.hops + 1 >= MISSING_LOOP_HOPS {
                        return Ok(Step::Done(lexical_normalize(&next)));
                    }
                    self.hops += 1;
                    for token in tokens(&next).into_iter().rev() {
                        self.pending.push_front(token);
                    }
                    Ok(Step::Continue)
                }
                Ok(_) => {
                    *out = candidate;
                    Ok(Step::Continue)
                }
                Err(_) => {
                    let must_exist = match self.mode {
                        Mode::AllButLast => !last,
                        Mode::Existing => true,
                        Mode::Missing | Mode::Strip => false,
                    };
                    if must_exist {
                        return Err(e);
                    }
                    *out = candidate;
                    Ok(Step::Continue)
                }
            },
        }
    }
}

// Strip mode leaves symlinks unexpanded, but the kernel still reports ELOOP
// while lstat()ing a component that is part of a symlink cycle. Missing
// components remain acceptable, matching `realpath -s missing`.
fn resolve_strip(path: &Path) -> io::Result<PathBuf> {
    let mut out = if path.is_absolute() {
        PathBuf::from("/")
    } else {
        env::current_dir()?
    };
    for component in path.components() {
        match component {
            Component::RootDir => out = PathBuf::from("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => {
                let candidate = out.join(name);
                if let Err(e) = fs::metadata(&candidate) {
                    if e.raw_os_error() == Some(ELOOP) {
                        return Err(e);
                    }
                }
                out = candidate;
            }
            Component::Prefix(_) => {}
        }
    }
    Ok(out)
}

fn resolve(path: &Path, mode: Mode) -> io::Result<PathBuf> {
    if mode == Mode::Strip {
        resolve_strip(path)
    } else {
        Resolver::new(mode).resolve(path)
    }
}

fn relative_path(path: &Path, base: &Path, only_below: bool) -> PathBuf {
    let a: Vec<_> = path.components().collect();
    let b: Vec<_> = base.components().collect();
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    if only_below && common != b.len() {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &a[common..] {
        out.push(c.as_os_str());
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        mode: Mode::AllButLast,
        zero: false,
        quiet: false,
        relative_to: None,
        relative_base: None,
        paths: Vec::new(),
    };
    let mut only_paths = false;
    let mut i = 1;
    while i < args.len() {
        let cur = args[i].clone();
        let s = cur.to_string_lossy().into_owned();
        i += 1;
        if only_paths {
            cfg.paths.push(cur);
        } else if s == "--" {
            only_paths = true;
        } else if s == "-E" || s == "--canonicalize" {
            cfg.mode = Mode::AllButLast;
        } else if s == "-e" || s == "--canonicalize-existing" {
            cfg.mode = Mode::Existing;
        } else if s == "-m" || s == "--canonicalize-missing" {
            cfg.mode = Mode::Missing;
        } else if s == "-s" || s == "--strip" || s == "--no-symlinks" {
            cfg.mode = Mode::Strip;
        } else if s == "-z" || s == "--zero" {
            cfg.zero = true;
        } else if s == "-q" || s == "--quiet" {
            cfg.quiet = true;
        } else if let Some(v) = s.strip_prefix("--relative-to=") {
            cfg.relative_to = Some(OsString::from(v));
        } else if let Some(v) = s.strip_prefix("--relative-base=") {
            cfg.relative_base = Some(OsString::from(v));
        } else if s == "--relative-to" || s == "--relative-base" {
            let value = args
                .get(i)
                .ok_or_else(|| format!("realpath: option '{s}' requires an argument"))?
                .clone();
            i += 1;
            if s == "--relative-to" {
                cfg.relative_to = Some(value);
            } else {
                cfg.relative_base = Some(value);
            }
        } else if s.starts_with('-') && s.len() > 1 && !s.starts_with("--") {
            for c in s[1..].chars() {
                match c {
                    'E' => cfg.mode = Mode::AllButLast,
                    'e' => cfg.mode = Mode::Existing,
                    'm' => cfg.mode = Mode::Missing,
                    's' => cfg.mode = Mode::Strip,
                    'z' => cfg.zero = true,
                    'q' => cfg.quiet = true,
                    other => return Err(format!("realpath: invalid option -- '{other}'")),
                }
            }
        } else if s.starts_with('-') && s.len() > 1 {
            return Err(format!("realpath: unrecognized option '{s}'"));
        } else {
            cfg.paths.push(cur);
        }
    }
    Ok(cfg)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    if args.iter().skip(1).any(|a| a == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args.iter().skip(1).any(|a| a == "--version") {
        print!("{VERSION}");
        return ExitCode::SUCCESS;
    }
    let cfg = match parse_args(&args) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if cfg.paths.is_empty() {
        eprintln!("realpath: missing operand");
        return ExitCode::from(1);
    }

    let relative = cfg
        .relative_to
        .as_ref()
        .map(|p| (Path::new(p), false))
        .or_else(|| cfg.relative_base.as_ref().map(|p| (Path::new(p), true)));
    let base = match relative {
        Some((p, below)) => match resolve(p, cfg.mode) {
            Ok(resolved) => Some((resolved, below)),
            Err(e) => {
                if !cfg.quiet {
                    eprintln!("realpath: {}: {}", p.display(), io_message(&e));
                }
                return ExitCode::from(1);
            }
        },
        None => None,
    };

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut failed = false;
    for arg in &cfg.paths {
        let path = Path::new(arg);
        match resolve(path, cfg.mode) {
            Ok(resolved) => {
                let printed = match &base {
                    Some((b, below)) => relative_path(&resolved, b, *below),
                    None => resolved,
                };
                let _ = out.write_all(printed.as_os_str().as_encoded_bytes());
                let _ = out.write_all(if cfg.zero { b"\0" } else { b"\n" });
            }
            Err(e) => {
                if !cfg.quiet {
                    eprintln!("realpath: {}: {}", path.display(), io_message(&e));
                }
                failed = true;
            }
        }
    }
    let _ = out.flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
