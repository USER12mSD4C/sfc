// src/bin/ls.rs
use std::cell::Cell;
use std::collections::HashMap;
use std::env;
use std::ffi::CStr;
use std::fs::{self, Metadata};
use std::io::{self, IsTerminal, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "ls (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: ls [OPTION]... [FILE]...\n\
List information about the FILEs (the current directory by default).\n\
\n\
  -a, --all                  do not ignore entries starting with .\n\
  -A, --almost-all           do not list implied . and ..\n\
  -C                         list entries by columns\n\
  -d, --directory            list directories themselves, not their contents\n\
  -F, --classify             append indicator (one of */=>@|) to entries\n\
  -h, --human-readable       with -l, print sizes in human readable format\n\
  -l                         use a long listing format\n\
  -r, --reverse              reverse order while sorting\n\
  -R, --recursive            list subdirectories recursively\n\
  -S                         sort by file size, largest first\n\
  -t                         sort by time, newest first\n\
      --time=WORD            with -l, show time as WORD instead of mtime\n\
  -1                         list one file per line\n\
      --color[=WHEN]         colorize the output\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

#[derive(PartialEq)]
enum SortBy {
    Name,
    Size,
    Time,
    None,
    Version,
    Extension,
}

#[derive(Clone, Copy)]
enum TimeField {
    Mtime,
    Atime,
    Ctime,
    Birth,
}

impl TimeField {
    fn stamp(self, meta: &Metadata) -> (i64, i64) {
        match self {
            TimeField::Mtime => (meta.mtime(), meta.mtime_nsec()),
            TimeField::Atime => (meta.atime(), meta.atime_nsec()),
            TimeField::Ctime => (meta.ctime(), meta.ctime_nsec()),
            TimeField::Birth => match meta.created() {
                Ok(time) => match time.duration_since(std::time::UNIX_EPOCH) {
                    Ok(d) => (d.as_secs() as i64, d.subsec_nanos() as i64),
                    Err(_) => (meta.ctime(), meta.ctime_nsec()),
                },
                Err(_) => (meta.ctime(), meta.ctime_nsec()),
            },
        }
    }
}

fn parse_time_field(value: &str) -> Result<TimeField, String> {
    match value {
        "mtime" | "modify" | "modification" => Ok(TimeField::Mtime),
        "atime" | "access" | "use" => Ok(TimeField::Atime),
        "ctime" | "status" => Ok(TimeField::Ctime),
        "birth" | "creation" => Ok(TimeField::Birth),
        _ => Err(format!("invalid argument '{value}' for '--time'")),
    }
}

struct Options {
    all: bool,
    almost_all: bool,
    long: bool,
    human_readable: bool,
    recursive: bool,
    one_line: bool,
    columns: bool,
    classify: bool,
    slashes: bool,
    inode: bool,
    blocks: bool,
    numeric_ids: bool,
    group_only: bool,
    owner_only: bool,
    quote: bool,
    literal: bool,
    escape: bool,
    quoting_style: Option<NameStyle>,
    group_dirs: bool,
    ignore: Vec<String>,
    commas: bool,
    across: bool,
    color: bool,
    sort_by: SortBy,
    reverse: bool,
    dereference: bool,
    show_dir_itself: bool,
    time_style: Option<String>,
    time_field: TimeField,
    colors: Colors,
    color_pending: Cell<bool>,
    paths: Vec<PathBuf>,
}

#[derive(Default)]
struct Colors {
    entries: HashMap<String, String>,
    reset: String,
}

impl Colors {
    fn from_env() -> Self {
        let mut colors = Self {
            entries: HashMap::new(),
            reset: "0".to_string(),
        };
        for (key, value) in [
            ("di", "01;34"),
            ("ln", "01;36"),
            ("or", "01;05;37;41"),
            ("mi", "01;05;37;41"),
            ("pi", "40;33"),
            ("so", "01;35"),
            ("do", "01;35"),
            ("bd", "40;33;01"),
            ("cd", "40;33;01"),
            ("su", "37;41"),
            ("sg", "30;43"),
            ("ca", "30;41"),
            ("tw", "30;42"),
            ("ow", "34;42"),
            ("st", "37;44"),
            ("ex", "01;32"),
        ] {
            colors.entries.insert(key.to_string(), value.to_string());
        }
        if let Ok(spec) = env::var("LS_COLORS") {
            let mut has_or = false;
            for part in spec.split(':') {
                if let Some((key, value)) = part.split_once('=') {
                    if key == "rs" {
                        colors.reset = value.to_string();
                    } else {
                        if key == "or" {
                            has_or = true;
                        }
                        colors.entries.insert(key.to_string(), value.to_string());
                    }
                }
            }
            if !has_or {
                colors.entries.remove("or");
            }
        }
        colors
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }
}

fn parse_quoting_style(value: &str) -> Result<NameStyle, String> {
    match value {
        "literal" | "locale" => Ok(NameStyle::Literal),
        "shell" | "shell-escape" => Ok(NameStyle::Shell),
        "shell-always" | "shell-escape-always" => Ok(NameStyle::ShellAlways),
        "c" | "clocale" => Ok(NameStyle::Quote),
        "escape" => Ok(NameStyle::Escape),
        _ => Err(format!(
            "invalid argument '{value}' for '--quoting-style'"
        )),
    }
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        all: false,
        almost_all: false,
        long: false,
        human_readable: false,
        recursive: false,
        one_line: false,
        columns: false,
        classify: false,
        slashes: false,
        inode: false,
        blocks: false,
        numeric_ids: false,
        group_only: false,
        owner_only: false,
        quote: false,
        literal: false,
        escape: false,
        quoting_style: None,
        group_dirs: false,
        ignore: Vec::new(),
        commas: false,
        across: false,
        color: false,
        sort_by: SortBy::Name,
        reverse: false,
        dereference: false,
        show_dir_itself: false,
        time_style: None,
        time_field: TimeField::Mtime,
        colors: Colors::from_env(),
        color_pending: Cell::new(true),
        paths: Vec::new(),
    };

    let is_tty = io::stdout().is_terminal();
    if is_tty {
        opts.columns = true;
        opts.color = true;
    }

    let mut args = env::args().skip(1);
    let mut end_of_opts = false;

    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" {
                end_of_opts = true;
                continue;
            }
            if arg == "--help" {
                println!("{}", HELP);
                std::process::exit(0);
            }
            if arg == "--version" {
                println!("{}", VERSION);
                std::process::exit(0);
            }

            match arg.as_str() {
                "--all" => {
                    opts.all = true;
                    continue;
                }
                "--almost-all" => {
                    opts.almost_all = true;
                    continue;
                }
                "--directory" => {
                    opts.show_dir_itself = true;
                    continue;
                }
                "--classify" => {
                    opts.classify = true;
                    continue;
                }
                "--human-readable" => {
                    opts.human_readable = true;
                    continue;
                }
                "--recursive" => {
                    opts.recursive = true;
                    continue;
                }
                "--reverse" => {
                    opts.reverse = true;
                    continue;
                }
                "--dereference" => {
                    opts.dereference = true;
                    continue;
                }
                "--escape" => {
                    opts.escape = true;
                    opts.quote = false;
                    opts.literal = false;
                    continue;
                }
                "--literal" => {
                    opts.literal = true;
                    opts.quote = false;
                    opts.escape = false;
                    continue;
                }
                "--quote-name" => {
                    opts.quote = true;
                    opts.literal = false;
                    opts.escape = false;
                    continue;
                }
                "--full-time" => {
                    opts.long = true;
                    opts.columns = false;
                    opts.one_line = false;
                    opts.time_style = Some("full-iso".to_string());
                    continue;
                }
                "--group-directories-first" => {
                    opts.group_dirs = true;
                    continue;
                }
                _ => {}
            }

            if arg == "--quoting-style" {
                let value = args
                    .next()
                    .ok_or("option requires an argument -- '--quoting-style'")?;
                opts.quoting_style = Some(parse_quoting_style(&value)?);
                continue;
            }
            if let Some(value) = arg.strip_prefix("--quoting-style=") {
                opts.quoting_style = Some(parse_quoting_style(value)?);
                continue;
            }

            if let Some(rest) = arg.strip_prefix("--color") {
                opts.color = if rest.is_empty() {
                    true
                } else if let Some(value) = rest.strip_prefix('=') {
                    match value {
                        "always" | "yes" | "force" => true,
                        "never" | "no" | "none" => false,
                        "auto" | "tty" | "if-tty" => is_tty,
                        _ => return Err(format!("invalid argument '{value}' for '--color'")),
                    }
                } else {
                    return Err(format!("unrecognized option '{arg}'"));
                };
                continue;
            }

            if arg == "--time" {
                let value = args
                    .next()
                    .ok_or("option requires an argument -- '--time'")?;
                opts.time_field = parse_time_field(&value)?;
                continue;
            }
            if let Some(value) = arg.strip_prefix("--time=") {
                opts.time_field = parse_time_field(value)?;
                continue;
            }
            if arg == "--time-style" {
                match args.next() {
                    Some(value) => opts.time_style = Some(value),
                    None => return Err("option requires an argument -- '--time-style'".to_string()),
                }
                continue;
            }
            if let Some(value) = arg.strip_prefix("--time-style=") {
                opts.time_style = Some(value.to_string());
                continue;
            }
            if arg == "--ignore" {
                match args.next() {
                    Some(value) => opts.ignore.push(value),
                    None => return Err("option requires an argument -- '--ignore'".to_string()),
                }
                continue;
            }
            if let Some(value) = arg.strip_prefix("--ignore=") {
                opts.ignore.push(value.to_string());
                continue;
            }

            for c in arg.chars().skip(1) {
                match c {
                    'a' => opts.all = true,
                    'A' => opts.almost_all = true,
                    'C' => {
                        opts.columns = true;
                        opts.one_line = false;
                    }
                    'd' => opts.show_dir_itself = true,
                    'F' => opts.classify = true,
                    'p' => opts.slashes = true,
                    'i' => opts.inode = true,
                    's' => opts.blocks = true,
                    'n' => {
                        opts.numeric_ids = true;
                        opts.long = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'g' => {
                        opts.group_only = true;
                        opts.long = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'o' => {
                        opts.owner_only = true;
                        opts.long = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'Q' => {
                        opts.quote = true;
                        opts.literal = false;
                        opts.escape = false;
                    }
                    'N' => {
                        opts.literal = true;
                        opts.quote = false;
                        opts.escape = false;
                    }
                    'b' => {
                        opts.escape = true;
                        opts.quote = false;
                        opts.literal = false;
                    }
                    'I' => {
                        let rest: String = arg.chars().skip(2).collect();
                        let value = if rest.is_empty() {
                            args.next().ok_or("option requires an argument -- 'I'")?
                        } else {
                            rest
                        };
                        opts.ignore.push(value);
                        break;
                    }
                    'm' => {
                        opts.commas = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'x' => {
                        opts.across = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'h' => opts.human_readable = true,
                    'l' => {
                        opts.long = true;
                        opts.columns = false;
                        opts.one_line = false;
                    }
                    'r' => opts.reverse = true,
                    'R' => opts.recursive = true,
                    'S' => opts.sort_by = SortBy::Size,
                    't' => opts.sort_by = SortBy::Time,
                    'v' => opts.sort_by = SortBy::Version,
                    'X' => opts.sort_by = SortBy::Extension,
                    '1' => {
                        opts.one_line = true;
                        opts.columns = false;
                    }
                    'L' => opts.dereference = true,
                    'U' => opts.sort_by = SortBy::None,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.paths.push(PathBuf::from(arg));
        }
    }

    if opts.paths.is_empty() {
        opts.paths.push(PathBuf::from("."));
    }
    Ok(opts)
}

struct Entry {
    name: String,
    /// The name's original bytes, before any lossy UTF-8 conversion.  Used
    /// when quoting styles need to escape non-UTF-8 or control characters.
    name_bytes: Vec<u8>,
    path: PathBuf,
    metadata: Option<Metadata>,
    file_type: fs::FileType,
    link_target: Option<String>,
}

struct Cache {
    users: HashMap<u32, String>,
    groups: HashMap<u32, String>,
}

impl Cache {
    fn new() -> Self {
        Self {
            users: HashMap::new(),
            groups: HashMap::new(),
        }
    }

    fn get_user(&mut self, uid: u32) -> &str {
        if !self.users.contains_key(&uid) {
            let name = unsafe {
                let mut pwd: libc::passwd = std::mem::zeroed();
                let mut buf = [0i8; 2048];
                let mut result: *mut libc::passwd = std::ptr::null_mut();
                let ret = libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result);

                if ret == 0 && !result.is_null() {
                    CStr::from_ptr((*result).pw_name)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    uid.to_string()
                }
            };
            self.users.insert(uid, name);
        }
        self.users.get(&uid).unwrap()
    }

    fn get_group(&mut self, gid: u32) -> &str {
        if !self.groups.contains_key(&gid) {
            let name = unsafe {
                let mut grp: libc::group = std::mem::zeroed();
                let mut buf = [0i8; 2048];
                let mut result: *mut libc::group = std::ptr::null_mut();
                let ret = libc::getgrgid_r(gid, &mut grp, buf.as_mut_ptr(), buf.len(), &mut result);

                if ret == 0 && !result.is_null() {
                    CStr::from_ptr((*result).gr_name)
                        .to_string_lossy()
                        .into_owned()
                } else {
                    gid.to_string()
                }
            };
            self.groups.insert(gid, name);
        }
        self.groups.get(&gid).unwrap()
    }
}

/// Locale-like primary sort key: punctuation (notably a leading dot) is
/// ignored, matching glibc collation used by GNU ls.
fn collate_key(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// GNU ls treats symlinks pointing at directories as directories for the
/// purpose of `--group-directories-first`.
fn is_directory_entry(e: &Entry) -> bool {
    e.file_type.is_dir()
        || (e.file_type.is_symlink() && fs::metadata(&e.path).is_ok_and(|m| m.is_dir()))
}

fn version_key(name: &str) -> Vec<(bool, String, u64)> {
    let mut key = Vec::new();
    let mut digits = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            let value: u64 = digits.parse().unwrap_or(0);
            key.push((true, String::new(), value));
            digits.clear();
        }
        key.push((false, c.to_string(), 0));
    }
    if !digits.is_empty() {
        let value: u64 = digits.parse().unwrap_or(0);
        key.push((true, String::new(), value));
    }
    key
}

fn extension_key(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(idx) if idx > 0 => (name[idx..].to_string(), name.to_string()),
        _ => (String::new(), name.to_string()),
    }
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut pi = 0;
    let mut ti = 0;
    let mut star: Option<usize> = None;
    let mut retry = 0;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            retry = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            retry += 1;
            ti = retry;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn collect_entries(path: &Path, opts: &Options) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let needs_meta = opts.long
        || opts.blocks
        || opts.sort_by == SortBy::Size
        || opts.sort_by == SortBy::Time
        || opts.classify
        || opts.slashes
        || opts.inode
        || opts.color;

    if opts.all {
        for name in [".", ".."] {
            if opts.ignore.iter().any(|pattern| glob_match(pattern, name)) {
                continue;
            }
            let child = path.join(name);
            let ft = if opts.dereference {
                fs::metadata(&child)?.file_type()
            } else {
                fs::symlink_metadata(&child)?.file_type()
            };
            let meta = if needs_meta {
                Some(if opts.dereference {
                    fs::metadata(&child)?
                } else {
                    fs::symlink_metadata(&child)?
                })
            } else {
                None
            };
            entries.push(Entry {
                name: name.to_string(),
                name_bytes: name.as_bytes().to_vec(),
                path: child,
                metadata: meta,
                file_type: ft,
                link_target: None,
            });
        }
    }

    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let os_name = entry.file_name();
        let name = os_name.to_string_lossy().into_owned();
        let name_bytes = os_name.as_bytes().to_vec();

        if opts.ignore.iter().any(|pattern| glob_match(pattern, &name)) {
            continue;
        }
        if !opts.all && !opts.almost_all && name.starts_with('.') {
            continue;
        }
        if opts.almost_all && (name == "." || name == "..") {
            continue;
        }

        let ft = if opts.dereference {
            fs::metadata(entry.path())?.file_type()
        } else {
            entry.file_type()?
        };
        let meta = if needs_meta {
            Some(if opts.dereference {
                fs::metadata(entry.path())?
            } else {
                fs::symlink_metadata(entry.path())?
            })
        } else {
            None
        };
        let link_target = if ft.is_symlink() && opts.long {
            fs::read_link(entry.path())
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
        } else {
            None
        };

        entries.push(Entry {
            name,
            name_bytes,
            path: entry.path(),
            metadata: meta,
            file_type: ft,
            link_target,
        });
    }

    // In the C locale GNU ls compares the original file-name bytes; in a
    // UTF-8 locale it uses collation, which ignores leading punctuation.
    let byte_sort = !uses_utf8_locale();
    match opts.sort_by {
        SortBy::Name => entries.sort_by(|a, b| {
            if byte_sort {
                a.name_bytes.cmp(&b.name_bytes)
            } else {
                collate_key(&a.name).cmp(&collate_key(&b.name)).then_with(|| a.name.cmp(&b.name))
            }
        }),
        SortBy::Version => entries.sort_by(|a, b| {
            version_key(&a.name).cmp(&version_key(&b.name)).then_with(|| a.name.cmp(&b.name))
        }),
        SortBy::Extension => entries.sort_by(|a, b| {
            extension_key(&a.name).cmp(&extension_key(&b.name))
        }),
        SortBy::Size => entries.sort_by(|a, b| {
            b.metadata
                .as_ref()
                .unwrap()
                .len()
                .cmp(&a.metadata.as_ref().unwrap().len())
                .then_with(|| {
                    if byte_sort {
                        a.name_bytes.cmp(&b.name_bytes)
                    } else {
                        a.name.cmp(&b.name)
                    }
                })
        }),
        SortBy::Time => entries.sort_by(|a, b| {
            let am = a.metadata.as_ref().unwrap();
            let bm = b.metadata.as_ref().unwrap();
            let (a_secs, a_nsecs) = opts.time_field.stamp(am);
            let (b_secs, b_nsecs) = opts.time_field.stamp(bm);
            b_secs
                .cmp(&a_secs)
                .then_with(|| b_nsecs.cmp(&a_nsecs))
                .then_with(|| a.name.cmp(&b.name))
        }),
        SortBy::None => {}
    }
    if opts.group_dirs {
        // `sort_by` is stable, so entries keep their previous relative order
        // inside each group.
        entries.sort_by(|a, b| is_directory_entry(b).cmp(&is_directory_entry(a)));
    }
    if opts.reverse {
        entries.reverse();
    }

    Ok(entries)
}

fn extension_color<'a>(name: &str, colors: &'a Colors) -> Option<&'a str> {
    for (key, value) in &colors.entries {
        if let Some(suffix) = key.strip_prefix('*') {
            if name.ends_with(suffix) {
                return Some(value);
            }
        }
    }
    None
}

fn color_prefix(code: &str) -> String {
    format!("\x1b[{code}m")
}

fn color_for(e: &Entry, colors: &Colors) -> String {
    let key = if e.file_type.is_dir() {
        Some("di")
    } else if e.file_type.is_symlink() {
        if fs::metadata(&e.path).is_err() && colors.get("or").is_some() {
            Some("or")
        } else {
            Some("ln")
        }
    } else if e.file_type.is_fifo() {
        Some("pi")
    } else if e.file_type.is_socket() {
        Some("so")
    } else if e.file_type.is_block_device() {
        Some("bd")
    } else if e.file_type.is_char_device() {
        Some("cd")
    } else {
        None
    };
    if let Some(key) = key {
        return colors.get(key).map(color_prefix).unwrap_or_default();
    }
    if let Some(meta) = &e.metadata {
        let mode = meta.mode();
        let special = if mode & libc::S_ISUID != 0 {
            Some("su")
        } else if mode & libc::S_ISGID != 0 {
            Some("sg")
        } else if mode & libc::S_ISVTX != 0 && mode & 0o002 != 0 {
            Some("tw")
        } else if mode & 0o002 != 0 {
            Some("ow")
        } else if mode & libc::S_ISVTX != 0 {
            Some("st")
        } else if mode & 0o111 != 0 {
            Some("ex")
        } else {
            None
        };
        if let Some(key) = special {
            return colors.get(key).map(color_prefix).unwrap_or_default();
        }
        if let Some(code) = extension_color(&e.name, colors) {
            return color_prefix(code);
        }
    }
    String::new()
}

fn target_color(target: &str, parent: &Path, colors: &Colors) -> String {
    let path = parent.join(target);
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => colors.get("di").map(color_prefix).unwrap_or_default(),
        Ok(meta) if meta.mode() & 0o111 != 0 => colors.get("ex").map(color_prefix).unwrap_or_default(),
        Ok(_) => extension_color(target, colors).map(color_prefix).unwrap_or_default(),
        Err(_) => colors.get("or").map(color_prefix).unwrap_or_default(),
    }
}

fn classify_char(e: &Entry) -> &'static str {
    if e.file_type.is_dir() {
        "/"
    } else if e.file_type.is_symlink() {
        "@"
    } else if e.file_type.is_fifo() {
        "|"
    } else if e.file_type.is_socket() {
        "="
    } else if let Some(meta) = &e.metadata {
        if meta.mode() & 0o111 != 0 {
            "*"
        } else {
            ""
        }
    } else {
        ""
    }
}

#[derive(Clone, Copy, PartialEq)]
enum NameStyle {
    Literal,
    Escape,
    Quote,
    Shell,
    ShellAlways,
}

/// GNU ls uses a multibyte locale when one is selected via the environment,
/// and treats every byte >= 0x80 as a nonprintable single-byte character in
/// the C locale.
fn uses_utf8_locale() -> bool {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(value) = env::var(key) {
            if !value.is_empty() {
                return value.to_ascii_lowercase().contains("utf");
            }
        }
    }
    false
}

/// Length of a printable UTF-8 character at the start of `bytes`, if any.
/// Control characters (including U+0085, which glibc also considers
/// unprintable) and malformed sequences are escaped byte by byte instead.
fn printable_utf8_len(bytes: &[u8]) -> Option<usize> {
    let len = match *bytes.first()? {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    if bytes.len() < len {
        return None;
    }
    let ch = std::str::from_utf8(&bytes[..len]).ok()?.chars().next()?;
    if ch.is_control() {
        return None;
    }
    Some(len)
}

/// Render a file name using the shell-escaping rules of GNU coreutils:
/// `-b` (escape style) escapes spaces and backslashes, while `-Q`
/// (C quoting style) wraps the name in double quotes and escapes quotes.
/// Both use named C escapes and three-digit octal escapes for nonprintable
/// bytes.
fn escape_name(bytes: &[u8], style: NameStyle) -> String {
    let utf8_locale = uses_utf8_locale();
    let quoted = style == NameStyle::Quote;
    let mut out = Vec::with_capacity(bytes.len() + 2);
    if quoted {
        out.push(b'"');
    }
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if utf8_locale && b >= 0x80 {
            if let Some(len) = printable_utf8_len(&bytes[i..]) {
                out.extend_from_slice(&bytes[i..i + len]);
                i += len;
                continue;
            }
        }
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'"' if quoted => out.extend_from_slice(b"\\\""),
            b' ' if style == NameStyle::Escape => out.extend_from_slice(b"\\ "),
            0x07 => out.extend_from_slice(b"\\a"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x09 => out.extend_from_slice(b"\\t"),
            0x0a => out.extend_from_slice(b"\\n"),
            0x0b => out.extend_from_slice(b"\\v"),
            0x0c => out.extend_from_slice(b"\\f"),
            0x0d => out.extend_from_slice(b"\\r"),
            0x20..=0x7e => out.push(b),
            _ => out.extend_from_slice(format!("\\{:03o}", b).as_bytes()),
        }
        i += 1;
    }
    if quoted {
        out.push(b'"');
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Render a file name in GNU's `shell` / `shell-always` quoting style.
fn shell_name(bytes: &[u8], always: bool) -> String {
    fn shell_safe(b: u8) -> bool {
        b.is_ascii_alphanumeric() || matches!(b, b'@' | b'%' | b'_' | b'+' | b'=' | b':' | b',' | b'.' | b'/' | b'-')
    }
    let needs_quotes =
        always || bytes.is_empty() || bytes.iter().any(|&b| !shell_safe(b));
    if !needs_quotes {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.push(b'\'');
    for &b in bytes {
        if b == b'\'' {
            out.extend_from_slice(b"'\\''");
        } else {
            out.push(b);
        }
    }
    out.push(b'\'');
    String::from_utf8_lossy(&out).into_owned()
}

struct FormattedName {
    text: String,
    visible_len: usize,
}

fn format_name(e: &Entry, opts: &Options) -> FormattedName {
    let mut text = String::new();
    let style = opts.quoting_style.unwrap_or(if opts.quote {
        NameStyle::Quote
    } else if opts.escape {
        NameStyle::Escape
    } else {
        NameStyle::Literal
    });
    let display = match style {
        NameStyle::Literal => e.name.clone(),
        NameStyle::Shell => shell_name(&e.name_bytes, false),
        NameStyle::ShellAlways => shell_name(&e.name_bytes, true),
        _ => escape_name(&e.name_bytes, style),
    };
    let mut visible_len = display.len();
    let color = if opts.color {
        color_for(e, &opts.colors)
    } else {
        String::new()
    };

    if !color.is_empty() {
        if opts.color_pending.replace(false) {
            text.push_str(&format!("\x1b[{}m", opts.colors.reset));
        }
        text.push_str(&color);
    }
    text.push_str(&display);
    if !color.is_empty() {
        text.push_str(&format!("\x1b[{}m", opts.colors.reset));
    }

    if opts.slashes && !opts.classify && e.file_type.is_dir() {
        text.push('/');
        visible_len += 1;
    }

    if opts.classify {
        let c = classify_char(e);
        text.push_str(c);
        visible_len += c.len();
    }
    FormattedName { text, visible_len }
}

fn get_term_width() -> usize {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
            return ws.ws_col as usize;
        }
    }
    if let Ok(value) = env::var("COLUMNS") {
        if let Ok(width) = value.parse::<usize>() {
            return width;
        }
    }
    80
}

fn print_columns<W: Write>(
    w: &mut W,
    entries: &[Entry],
    term_width: usize,
    opts: &Options,
) -> io::Result<()> {
    let formatted: Vec<FormattedName> = entries.iter().map(|e| format_name(e, opts)).collect();
    let max_len = formatted.iter().map(|n| n.visible_len).max().unwrap_or(0);
    let col_width = max_len + 2;
    let cols = if term_width == 0 {
        1
    } else {
        std::cmp::max(1, term_width / col_width)
    };

    for chunk in formatted.chunks(cols) {
        for (i, name) in chunk.iter().enumerate() {
            if i == chunk.len() - 1 {
                writeln!(w, "{}", name.text)?;
            } else {
                write!(w, "{}", name.text)?;
                let padding = col_width - name.visible_len;
                for _ in 0..padding {
                    w.write_all(b" ")?;
                }
            }
        }
    }
    Ok(())
}

fn get_tab_size() -> usize {
    if let Ok(value) = env::var("TABSIZE") {
        if let Ok(size) = value.parse::<usize>() {
            return size;
        }
    }
    8
}

/// Advance a line from column `from` to `to`, emitting a TAB whenever it
/// crosses a tab stop; otherwise emit spaces.  This mirrors GNU ls's
/// `indent` function.
fn indent<W: Write>(w: &mut W, mut from: usize, to: usize, tab_size: usize) -> io::Result<()> {
    while from < to {
        if tab_size != 0 && to / tab_size > (from + 1) / tab_size {
            w.write_all(b"\t")?;
            from += tab_size - from % tab_size;
        } else {
            w.write_all(b" ")?;
            from += 1;
        }
    }
    Ok(())
}

struct ColumnInfo {
    valid: bool,
    line_len: usize,
    col_arr: Vec<usize>,
}

/// GNU ls's column-width calculation: all columns but the last reserve two
/// spaces of padding, and the widest layout that fits the terminal width is
/// selected.
fn calculate_columns(names: &[FormattedName], term_width: usize) -> Vec<ColumnInfo> {
    let n = names.len();
    let max_cols = if term_width == 0 {
        n
    } else {
        n.min((term_width + 2) / 3)
    };
    let mut infos: Vec<ColumnInfo> = (1..=max_cols)
        .map(|cols| {
            let mut col_arr = vec![3; cols];
            col_arr[cols - 1] = 1;
            ColumnInfo {
                valid: true,
                line_len: (cols - 1) * 3 + 1,
                col_arr,
            }
        })
        .collect();

    for (filesno, name) in names.iter().enumerate() {
        for i in 0..max_cols {
            if !infos[i].valid {
                continue;
            }
            let cols = i + 1;
            let idx = filesno % cols;
            let real_len = name.visible_len + if idx == cols - 1 { 0 } else { 2 };
            if infos[i].col_arr[idx] < real_len {
                infos[i].line_len += real_len - infos[i].col_arr[idx];
                infos[i].col_arr[idx] = real_len;
                if term_width != 0 {
                    infos[i].valid = infos[i].line_len <= term_width;
                }
            }
        }
    }
    infos
}

/// `-x`: list entries across the screen, padding each column to its maximum
/// width with GNU-style tab stops.
fn print_horizontal<W: Write>(
    w: &mut W,
    entries: &[Entry],
    opts: &Options,
    term_width: usize,
) -> io::Result<()> {
    let names: Vec<FormattedName> = entries.iter().map(|e| format_name(e, opts)).collect();
    if names.is_empty() {
        return Ok(());
    }
    let infos = calculate_columns(&names, term_width);
    let cols = (1..=infos.len()).rev().find(|&c| infos[c - 1].valid).unwrap_or(1);
    let fmt = &infos[cols - 1];
    let tab_size = if opts.color { 0 } else { get_tab_size() };

    let mut pos = 0usize;
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            let col = i % cols;
            if col == 0 {
                writeln!(w)?;
                pos = 0;
            } else {
                let prev_width = fmt.col_arr[col - 1];
                indent(
                    w,
                    pos + names[i - 1].visible_len,
                    pos + prev_width,
                    tab_size,
                )?;
                pos += prev_width;
            }
        }
        write!(w, "{}", name.text)?;
    }
    writeln!(w)
}

fn print_short<W: Write>(
    w: &mut W,
    entries: &[Entry],
    opts: &Options,
    show_total: bool,
) -> io::Result<()> {
    if opts.commas {
        let names: Vec<String> = entries.iter().map(|e| format_name(e, opts).text).collect();
        writeln!(w, "{}", names.join(", "))?;
        return Ok(());
    }
    if opts.across {
        return print_horizontal(w, entries, opts, get_term_width());
    }
    if opts.blocks && show_total {
        let total: u64 = entries
            .iter()
            .map(|e| e.metadata.as_ref().map(|m| m.blocks() / 2).unwrap_or(0))
            .sum();
        writeln!(w, "total {}", total)?;
    }
    let max_blocks = entries
        .iter()
        .map(|e| e.metadata.as_ref().map(|m| (m.blocks() / 2).to_string().len()).unwrap_or(1))
        .max()
        .unwrap_or(1);
    let max_inode = entries
        .iter()
        .map(|e| e.metadata.as_ref().map(|m| m.ino().to_string().len()).unwrap_or(1))
        .max()
        .unwrap_or(1);
    for e in entries {
        let mut prefix = String::new();
        if opts.blocks {
            let blocks = e.metadata.as_ref().map(|m| m.blocks() / 2).unwrap_or(0);
            prefix.push_str(&format!("{:>width$} ", blocks, width = max_blocks));
        }
        if opts.inode {
            let inode = e.metadata.as_ref().map(|m| m.ino()).unwrap_or(0);
            prefix.push_str(&format!("{:>width$} ", inode, width = max_inode));
        }
        let formatted = format_name(e, opts);
        writeln!(w, "{}{}", prefix, formatted.text)?;
    }
    Ok(())
}

fn human_readable(size: u64) -> String {
    let mut s = size as f64;
    let units = ["", "K", "M", "G", "T", "P"];
    let mut i = 0;
    while s >= 1024.0 && i < units.len() - 1 {
        s /= 1024.0;
        i += 1;
    }
    if i == 0 {
        size.to_string()
    } else {
        let rounded = if s < 10.0 { (s * 10.0).round() / 10.0 } else { s.round() };
        if rounded < 10.0 {
            format!("{rounded:.1}{}", units[i])
        } else {
            format!("{rounded:.0}{}", units[i])
        }
    }
}

fn format_perms(mode: u32) -> String {
    let mut s = String::with_capacity(10);
    s.push(match mode & libc::S_IFMT {
        libc::S_IFDIR => 'd',
        libc::S_IFLNK => 'l',
        libc::S_IFBLK => 'b',
        libc::S_IFCHR => 'c',
        libc::S_IFIFO => 'p',
        libc::S_IFSOCK => 's',
        _ => '-',
    });
    s.push(if mode & 0o400 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o200 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o100 != 0 {
        if mode & libc::S_ISUID != 0 {
            's'
        } else {
            'x'
        }
    } else {
        if mode & libc::S_ISUID != 0 {
            'S'
        } else {
            '-'
        }
    });
    s.push(if mode & 0o040 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o020 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o010 != 0 {
        if mode & libc::S_ISGID != 0 {
            's'
        } else {
            'x'
        }
    } else {
        if mode & libc::S_ISGID != 0 {
            'S'
        } else {
            '-'
        }
    });
    s.push(if mode & 0o004 != 0 { 'r' } else { '-' });
    s.push(if mode & 0o002 != 0 { 'w' } else { '-' });
    s.push(if mode & 0o001 != 0 {
        if mode & libc::S_ISVTX != 0 {
            't'
        } else {
            'x'
        }
    } else {
        if mode & libc::S_ISVTX != 0 {
            'T'
        } else {
            '-'
        }
    });
    s
}

fn strftime_time(mtime: i64, fmt: &str) -> String {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        libc::localtime_r(&mtime, &mut tm);
    }
    let c_fmt = match std::ffi::CString::new(fmt) {
        Ok(c) => c,
        Err(_) => return String::new(),
    };
    let mut size = 128;
    loop {
        let mut buf = vec![0u8; size];
        let len = unsafe {
            libc::strftime(
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                c_fmt.as_ptr(),
                &tm,
            )
        };
        if len > 0 {
            return String::from_utf8_lossy(&buf[..len]).into_owned();
        }
        if size >= 4096 {
            return "Jan  1  1970".to_string();
        }
        size *= 2;
    }
}

fn format_time(mtime: i64, nsec: i64, style: Option<&str>) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let six_months = 180 * 24 * 3600;
    let is_old = (now - mtime).abs() > six_months;
    match style {
        Some("long-iso") => strftime_time(mtime, "%Y-%m-%d %H:%M"),
        Some("full-iso") => format!(
            "{}.{:09} {}",
            strftime_time(mtime, "%Y-%m-%d %H:%M:%S"),
            nsec,
            strftime_time(mtime, "%z")
        ),
        Some("iso") => {
            if is_old {
                format!("{} ", strftime_time(mtime, "%Y-%m-%d"))
            } else {
                strftime_time(mtime, "%m-%d %H:%M")
            }
        }
        Some("posix") | Some("locale") => {
            if is_old {
                strftime_time(mtime, "%b %e  %Y")
            } else {
                strftime_time(mtime, "%b %e %H:%M")
            }
        }
        Some(custom) if custom.starts_with('+') => strftime_time(mtime, &custom[1..]),
        _ if is_old => strftime_time(mtime, "%b %e  %Y"),
        _ => strftime_time(mtime, "%b %e %H:%M"),
    }
}

fn print_long<W: Write>(
    w: &mut W,
    entries: &[Entry],
    opts: &Options,
    cache: &mut Cache,
    extra_for_width: &[Entry],
    show_total: bool,
) -> io::Result<()> {
    let mut max_links = 0;
    let mut max_user = 0;
    let mut max_group = 0;
    let mut max_size = 0;
    let mut max_blocks = 0;
    let mut max_inode = 0;
    let mut rows = Vec::with_capacity(entries.len());
    let mut total_blocks = 0u64;

    for e in entries {
        let meta = e.metadata.as_ref().unwrap();
        let blocks = meta.blocks() / 2;
        total_blocks += blocks;
        let links = meta.nlink();
        let user = if opts.numeric_ids {
            meta.uid().to_string()
        } else {
            cache.get_user(meta.uid()).to_string()
        };
        let group = if opts.numeric_ids {
            meta.gid().to_string()
        } else {
            cache.get_group(meta.gid()).to_string()
        };
        let size = meta.len();

        max_links = std::cmp::max(max_links, links.to_string().len());
        max_user = std::cmp::max(max_user, user.len());
        max_group = std::cmp::max(max_group, group.len());
        max_blocks = max_blocks.max(blocks.to_string().len());
        max_inode = max_inode.max(meta.ino().to_string().len());
        let size_str = if opts.human_readable {
            human_readable(size)
        } else {
            size.to_string()
        };
        max_size = std::cmp::max(max_size, size_str.len());

        rows.push((links, user, group, size_str, meta, e));
    }

    for e in extra_for_width {
        if let Some(meta) = &e.metadata {
            max_links = max_links.max(meta.nlink().to_string().len());
            let user_len = if opts.numeric_ids {
                meta.uid().to_string().len()
            } else {
                cache.get_user(meta.uid()).len()
            };
            let group_len = if opts.numeric_ids {
                meta.gid().to_string().len()
            } else {
                cache.get_group(meta.gid()).len()
            };
            max_user = max_user.max(user_len);
            max_group = max_group.max(group_len);
            let size = meta.len();
            let size_str = if opts.human_readable {
                human_readable(size)
            } else {
                size.to_string()
            };
            max_size = max_size.max(size_str.len());
            max_blocks = max_blocks.max((meta.blocks() / 2).to_string().len());
            max_inode = max_inode.max(meta.ino().to_string().len());
        }
    }

    if show_total {
        let total = if opts.human_readable {
            human_readable(total_blocks * 1024)
        } else {
            total_blocks.to_string()
        };
        writeln!(w, "total {}", total)?;
    }

    for (links, user, group, size_str, meta, e) in rows {
        let perms = format_perms(meta.mode());
        let (secs, nsecs) = opts.time_field.stamp(meta);
        let time = format_time(secs, nsecs, opts.time_style.as_deref());
        let formatted = format_name(e, opts);

        let mut fields = Vec::new();
        if opts.blocks {
            fields.push(format!(
                "{:>width$}",
                meta.blocks() / 2,
                width = max_blocks
            ));
        }
        if opts.inode {
            fields.push(format!("{:>width$}", meta.ino(), width = max_inode));
        }
        fields.push(perms);
        fields.push(format!("{:>width$}", links, width = max_links));
        if !opts.group_only {
            fields.push(format!("{:<width$}", user, width = max_user));
        }
        if !opts.owner_only {
            fields.push(format!("{:<width$}", group, width = max_group));
        }
        fields.push(format!("{:>width$}", size_str, width = max_size));
        fields.push(time);
        write!(w, "{} {}", fields.join(" "), formatted.text)?;

        if e.file_type.is_symlink() {
            if let Some(target) = &e.link_target {
                write!(w, " -> ")?;
                if opts.color {
                    let parent = e.path.parent().unwrap_or_else(|| Path::new("."));
                    let prefix = target_color(target, parent, &opts.colors);
                    if prefix.is_empty() {
                        write!(w, "{target}")?;
                    } else {
                        write!(w, "{prefix}{target}\x1b[{}m", opts.colors.reset)?;
                    }
                } else {
                    write!(w, "{target}")?;
                }
            }
        }
        writeln!(w)?;
    }
    Ok(())
}

fn operand_entry(path: &Path, opts: &Options) -> io::Result<Entry> {
    let link_meta = fs::symlink_metadata(path)?;
    let (metadata, file_type) = if opts.dereference {
        let meta = fs::metadata(path)?;
        (meta.clone(), meta.file_type())
    } else {
        (link_meta.clone(), link_meta.file_type())
    };
    let link_target = if file_type.is_symlink() && opts.long {
        fs::read_link(path)
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    } else {
        None
    };
    // GNU ls prints each explicit command-line operand exactly as it was
    // given, directory prefix included.  Bare names are only used for
    // entries discovered while listing a directory.
    let name = path.as_os_str().to_string_lossy().into_owned();
    let name_bytes = path.as_os_str().as_bytes().to_vec();
    Ok(Entry {
        name,
        name_bytes,
        path: path.to_path_buf(),
        metadata: Some(metadata),
        file_type,
        link_target,
    })
}

fn process_path<W: Write>(
    w: &mut W,
    path: &Path,
    opts: &Options,
    cache: &mut Cache,
    header: bool,
) -> io::Result<()> {
    let link_meta = fs::symlink_metadata(path)?;
    let is_dir = if opts.dereference {
        fs::metadata(path).is_ok_and(|m| m.is_dir())
    } else {
        link_meta.is_dir()
    };

    if is_dir && !opts.show_dir_itself {
        if header {
            writeln!(w, "{}:", path.display())?;
        }
        let entries = collect_entries(path, opts)?;
        if opts.long {
            print_long(w, &entries, opts, cache, &[], true)?;
        } else if opts.columns {
            print_columns(w, &entries, get_term_width(), opts)?;
        } else {
            print_short(w, &entries, opts, true)?;
        }

        if opts.recursive {
            for e in entries {
                if e.file_type.is_dir() && e.name != "." && e.name != ".." {
                    writeln!(w)?;
                    process_path(w, &e.path, opts, cache, true)?;
                }
            }
        }
    } else {
        let entries = vec![operand_entry(path, opts)?];
        if opts.long {
            print_long(w, &entries, opts, cache, &[], false)?;
        } else if opts.columns {
            print_columns(w, &entries, get_term_width(), opts)?;
        } else {
            print_short(w, &entries, opts, true)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let arg0 = env::args_os()
        .next()
        .and_then(|s| {
            PathBuf::from(s)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_default();

    let mut opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("ls: {}", e);
            return ExitCode::from(1);
        }
    };

    match arg0.as_str() {
        "dir" => {
            opts.columns = true;
            opts.one_line = false;
            opts.long = false;
        }
        "vdir" => {
            opts.long = true;
            opts.columns = false;
            opts.one_line = false;
        }
        _ => {}
    }

    let stdout = io::stdout();
    let mut w = io::BufWriter::with_capacity(64 * 1024, stdout.lock());
    let mut cache = Cache::new();
    let mut had_error = false;
    let multiple = opts.paths.len() > 1;
    let mut operands = Vec::new();
    let mut dirs = Vec::new();

    for path in &opts.paths {
        let is_dir = if opts.show_dir_itself {
            false
        } else if opts.dereference {
            match fs::metadata(path) {
                Ok(meta) => meta.is_dir(),
                Err(e) => {
                    eprintln!("ls: cannot access '{}': {}", path.display(), io_message(&e));
                    had_error = true;
                    continue;
                }
            }
        } else {
            match fs::symlink_metadata(path) {
                Ok(meta) => meta.is_dir(),
                Err(e) => {
                    eprintln!("ls: cannot access '{}': {}", path.display(), io_message(&e));
                    had_error = true;
                    continue;
                }
            }
        };
        if is_dir {
            dirs.push(path.clone());
        } else {
            operands.push(path.clone());
        }
    }
    operands.sort();
    dirs.sort();

    let mut printed_any = false;
    if !operands.is_empty() {
        let mut entries = Vec::new();
        for path in &operands {
            match operand_entry(path, &opts) {
                Ok(entry) => entries.push(entry),
                Err(e) => {
                    eprintln!("ls: cannot access '{}': {}", path.display(), io_message(&e));
                    had_error = true;
                }
            }
        }
        if !entries.is_empty() {
            let mut extra = Vec::new();
            if opts.long {
                for dir in &dirs {
                    if let Ok(entry) = operand_entry(dir, &opts) {
                        extra.push(entry);
                    }
                }
            }
            if opts.long {
                let _ = print_long(&mut w, &entries, &opts, &mut cache, &extra, false);
            } else if opts.columns {
                let _ = print_columns(&mut w, &entries, get_term_width(), &opts);
            } else {
                let _ = print_short(&mut w, &entries, &opts, false);
            }
            printed_any = true;
        }
    }

    for path in &dirs {
        if printed_any {
            let _ = writeln!(w);
        }
        if let Err(e) = process_path(&mut w, path, &opts, &mut cache, multiple || opts.recursive) {
            eprintln!("ls: cannot access '{}': {}", path.display(), io_message(&e));
            had_error = true;
        }
        printed_any = true;
    }

    if had_error {
        ExitCode::from(2)
    } else {
        ExitCode::from(0)
    }
}
