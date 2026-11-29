use std::collections::{HashSet, VecDeque};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
Usage: readlink [OPTION]... FILE...
Print the value of a symbolic link or canonical file name.

  -e, --canonicalize-existing        canonicalize, all components must exist
  -f, --canonicalize                 canonicalize, all but last must exist
  -m, --canonicalize-missing         canonicalize, components may be missing
  -n, --no-newline                   do not output the trailing newline
  -z, --zero                         end each output line with NUL, not newline
  -q, -s, --quiet, --silent          suppress error messages
  -v, --verbose                      report error messages
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "readlink (sfc) 1.6.0\n";

const ELOOP: i32 = 40;
const ENOTDIR: i32 = 20;
// GNU's canonicalize-missing stops following a detected symlink loop after
// this many symlink expansions and prints the unresolved target path.
const MISSING_LOOP_HOPS: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Symlink,
    Existing,
    AllButLast,
    Missing,
}

struct Config {
    mode: Mode,
    delimiter: Option<u8>,
    verbose: bool,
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
                        Mode::Symlink | Mode::Missing => false,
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

fn resolve(path: &Path, mode: Mode) -> io::Result<PathBuf> {
    Resolver::new(mode).resolve(path)
}

fn parse_args(args: &[OsString]) -> Result<Config, String> {
    let mut cfg = Config {
        mode: Mode::Symlink,
        delimiter: Some(b'\n'),
        verbose: false,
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
        } else if s == "--canonicalize-existing" {
            cfg.mode = Mode::Existing;
        } else if s == "--canonicalize" {
            cfg.mode = Mode::AllButLast;
        } else if s == "--canonicalize-missing" {
            cfg.mode = Mode::Missing;
        } else if s == "--no-newline" {
            cfg.delimiter = None;
        } else if s == "--zero" {
            cfg.delimiter = Some(b'\0');
        } else if s == "--quiet" || s == "--silent" {
            cfg.verbose = false;
        } else if s == "--verbose" {
            cfg.verbose = true;
        } else if s.starts_with('-') && s.len() > 1 && !s.starts_with("--") {
            for flag in s[1..].chars() {
                match flag {
                    'e' => cfg.mode = Mode::Existing,
                    'f' => cfg.mode = Mode::AllButLast,
                    'm' => cfg.mode = Mode::Missing,
                    'n' => cfg.delimiter = None,
                    'z' => cfg.delimiter = Some(b'\0'),
                    'q' | 's' => cfg.verbose = false,
                    'v' => cfg.verbose = true,
                    other => return Err(format!("readlink: invalid option -- '{other}'")),
                }
            }
        } else if s.starts_with('-') && s.len() > 1 {
            return Err(format!("readlink: unrecognized option '{s}'"));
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
        eprintln!("readlink: missing operand");
        return ExitCode::from(1);
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut failed = false;
    for arg in &cfg.paths {
        let path = Path::new(arg);
        let result = match cfg.mode {
            Mode::Symlink => fs::read_link(path),
            Mode::Existing | Mode::AllButLast | Mode::Missing => resolve(path, cfg.mode),
        };
        match result {
            Ok(target) => {
                let _ = out.write_all(target.as_os_str().as_encoded_bytes());
                if let Some(d) = cfg.delimiter {
                    let _ = out.write_all(&[d]);
                }
            }
            Err(e) => {
                // GNU readlink is quiet by default; -v reports failures.
                if cfg.verbose {
                    eprintln!("readlink: {}: {}", path.display(), io_message(&e));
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
