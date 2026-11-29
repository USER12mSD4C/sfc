use sfc::regex::{char_ranges_to_bytes, Mode, Regex};
use std::borrow::Cow;
use std::fs;
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "grep (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: grep [OPTION]... PATTERNS [FILE]...\n\
Search for PATTERNS in each FILE.\n\
\n\
  -E, --extended-regexp     PATTERNS are extended regular expressions\n\
  -F, --fixed-strings       PATTERNS are strings\n\
  -P, --perl-regexp         PATTERNS are Perl compatible regular expressions\n\
  -e, --regexp=PATTERN      use PATTERN for matching\n\
  -f, --file=FILE           obtain patterns from FILE\n\
  -i, --ignore-case         ignore case distinctions\n\
  -y                        obsolete synonym for -i\n\
  -v, --invert-match        select non-matching lines\n\
  -w, --word-regexp         force PATTERN to match only whole words\n\
  -x, --line-regexp         force PATTERN to match only whole lines\n\
  -c, --count               print only a count of matching lines\n\
  -l, --files-with-matches  print only names of files with matches\n\
  -L, --files-without-match print only names of files without matches\n\
  -q, --quiet, --silent     suppress all normal output\n\
  -n, --line-number         print line number with output lines\n\
  -b, --byte-offset         print the byte offset with output lines\n\
  -o, --only-matching       show only the part of a line matching PATTERN\n\
  -H, --with-filename       print the filename for each match\n\
  -h, --no-filename         suppress the filename prefix\n\
  -A, --after-context=NUM   print NUM lines of trailing context\n\
  -B, --before-context=NUM  print NUM lines of leading context\n\
  -C, --context=NUM         print NUM lines of output context\n\
      --group-separator=SEP use SEP instead of -- for group separators\n\
      --no-group-separator  do not print a separator between groups\n\
  -r, --recursive           read all files under each directory recursively\n\
  -R                        follow all symbolic links recursively\n\
      --include=GLOB        search only files whose name matches GLOB\n\
      --exclude=GLOB        skip files whose name matches GLOB\n\
      --exclude-dir=GLOB    skip directories whose name matches GLOB\n\
  -z, --null-data           separate lines by NUL bytes\n\
  -m, --max-count=NUM       stop after NUM matching lines\n\
  -Z, --null                output a NUL after file names\n\
  -I                        ignore binary files\n\
  -a, --text                process binary files as text\n\
  -T                        treat binary files as text\n\
      --binary-files=TYPE   assume binary files are TYPE;\n\
                            TYPE is 'binary', 'text', or 'without-match'\n\
      --help                display this help and exit\n\
      --version             output version information and exit\n";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Bre,
    Ere,
    Perl,
    Fixed,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum BinaryMode {
    Binary,
    Text,
    WithoutMatch,
}

/// Glob filters in command-line order; GNU lets the last matching filter
/// decide whether a file is searched.
enum Filter {
    Include(String),
    Exclude(String),
}

struct Options {
    kind: Kind,
    patterns: Vec<String>,
    pattern_files: Vec<PathBuf>,
    ignore_case: bool,
    invert: bool,
    count: bool,
    files_with: bool,
    files_without: bool,
    quiet: bool,
    suppress_errors: bool,
    max_count: Option<usize>,
    null_filename: bool,
    binary_mode: BinaryMode,
    line_number: bool,
    byte_offset: bool,
    only_matching: bool,
    word: bool,
    line: bool,
    with_filename: Option<bool>,
    before: usize,
    after: usize,
    // GNU emits group separators whenever a context option was given, even
    // when its value is zero; `before`/`after` alone cannot distinguish that.
    context_requested: bool,
    group_separator: Option<String>,
    recursive: bool,
    follow_links: bool,
    includes: Vec<String>,
    excludes: Vec<String>,
    exclude_dirs: Vec<String>,
    filters: Vec<Filter>,
    null_data: bool,
    files: Vec<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            kind: Kind::Bre,
            patterns: Vec::new(),
            pattern_files: Vec::new(),
            ignore_case: false,
            invert: false,
            count: false,
            files_with: false,
            files_without: false,
            quiet: false,
            suppress_errors: false,
            max_count: None,
            null_filename: false,
            binary_mode: BinaryMode::Binary,
            line_number: false,
            byte_offset: false,
            only_matching: false,
            word: false,
            line: false,
            with_filename: None,
            before: 0,
            after: 0,
            context_requested: false,
            group_separator: Some("--".to_string()),
            recursive: false,
            follow_links: false,
            includes: Vec::new(),
            excludes: Vec::new(),
            exclude_dirs: Vec::new(),
            filters: Vec::new(),
            null_data: false,
            files: Vec::new(),
        }
    }
}

fn usage(msg: &str) -> ! {
    eprintln!("grep: {msg}");
    eprintln!("Try 'grep --help' for more information.");
    std::process::exit(2);
}

fn parse_binary_mode(v: &str) -> BinaryMode {
    match v {
        "binary" => BinaryMode::Binary,
        "text" => BinaryMode::Text,
        "without-match" => BinaryMode::WithoutMatch,
        _ => usage(&format!("invalid argument '{v}' for '--binary-files'")),
    }
}

/// GNU names the offending value in context-length diagnostics.
fn parse_context(v: &str) -> usize {
    match v.parse() {
        Ok(n) => n,
        Err(_) => {
            eprintln!("grep: {v}: invalid context length argument");
            std::process::exit(2);
        }
    }
}

/// `io::Error` appends ` (os error N)`; GNU reports only the strerror text.
fn clean_error(e: &io::Error) -> String {
    let text = e.to_string();
    match text.rfind(" (os error ") {
        Some(i) => text[..i].to_string(),
        None => text,
    }
}

/// `-s` hides file/operand diagnostics but never changes the exit status.
fn report_error(opts: &Options, msg: &str) {
    if !opts.suppress_errors {
        eprintln!("grep: {msg}");
    }
}

/// Count lines carry a file name when several operands were given (or -H).
fn count_prefix(opts: &Options, name: &str, multi: bool) -> String {
    if opts.with_filename.unwrap_or(multi) && !name.is_empty() {
        if opts.null_filename {
            format!("{name}\0")
        } else {
            format!("{name}:")
        }
    } else {
        String::new()
    }
}

fn parse_args() -> Options {
    let mut o = Options::default();
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].clone();
        if a == "--" {
            i += 1;
            while i < args.len() {
                o.files.push(PathBuf::from(args[i].clone()));
                i += 1;
            }
            break;
        }
        if a == "--help" {
            println!("{HELP}");
            std::process::exit(0);
        }
        if a == "--version" {
            println!("{VERSION}");
            std::process::exit(0);
        }
        macro_rules! val {
            () => {{
                i += 1;
                if i >= args.len() {
                    usage(&format!("option requires an argument -- '{a}'"));
                }
                args[i].clone()
            }};
        }
        match a.as_str() {
            "-E" | "--extended-regexp" => o.kind = Kind::Ere,
            "-F" | "--fixed-strings" => o.kind = Kind::Fixed,
            "-P" | "--perl-regexp" => o.kind = Kind::Perl,
            "-i" | "-y" | "--ignore-case" => o.ignore_case = true,
            "-v" | "--invert-match" => o.invert = true,
            "-w" | "--word-regexp" => o.word = true,
            "-x" | "--line-regexp" => o.line = true,
            "-c" | "--count" => o.count = true,
            "-l" | "--files-with-matches" => o.files_with = true,
            "-L" | "--files-without-match" => o.files_without = true,
            "-q" | "--quiet" | "--silent" => o.quiet = true,
            "-s" | "--no-messages" => o.suppress_errors = true,
            "-m" | "--max-count" => {
                let v = val!();
                o.max_count = Some(v.parse().unwrap_or_else(|_| usage("invalid max count")));
            }
            "-Z" | "--null" => o.null_filename = true,
            "-I" => o.binary_mode = BinaryMode::WithoutMatch,
            "-a" | "--text" => o.binary_mode = BinaryMode::Text,
            "-T" => o.binary_mode = BinaryMode::Text,
            "-n" | "--line-number" => o.line_number = true,
            "-b" | "--byte-offset" => o.byte_offset = true,
            "-o" | "--only-matching" => o.only_matching = true,
            "-H" | "--with-filename" => o.with_filename = Some(true),
            "-h" | "--no-filename" => o.with_filename = Some(false),
            "-r" | "-R" | "--recursive" => {
                o.recursive = true;
                o.follow_links = a == "-R";
            }
            "-z" | "--null-data" => o.null_data = true,
            "-e" | "--regexp" => o.patterns.push(val!()),
            "-f" | "--file" => o.pattern_files.push(PathBuf::from(val!())),
            "-A" | "--after-context" => {
                let v = val!();
                o.after = parse_context(&v);
                o.context_requested = true;
            }
            "-B" | "--before-context" => {
                let v = val!();
                o.before = parse_context(&v);
                o.context_requested = true;
            }
            "-C" | "--context" => {
                let v = val!();
                o.before = parse_context(&v);
                o.after = o.before;
                o.context_requested = true;
            }
            "--group-separator" => o.group_separator = Some(val!()),
            "--no-group-separator" => o.group_separator = None,
            "--include" => {
                let v = val!();
                o.includes.push(v.clone());
                o.filters.push(Filter::Include(v));
            }
            "--exclude" => {
                let v = val!();
                o.excludes.push(v.clone());
                o.filters.push(Filter::Exclude(v));
            }
            "--exclude-dir" => o.exclude_dirs.push(val!()),
            "--color" | "--color=auto" | "--colour" => {}
            "--binary-files" => {
                let v = val!();
                o.binary_mode = parse_binary_mode(&v);
            }
            _ if a.starts_with("--binary-files=") => {
                let v = &a[15..];
                o.binary_mode = parse_binary_mode(v);
            }
            _ if a.starts_with("--group-separator=") => {
                o.group_separator = Some(a[18..].to_string());
            }
            _ if a.starts_with("--regexp=") => o.patterns.push(a[9..].to_string()),
            _ if a.starts_with("--file=") => o.pattern_files.push(PathBuf::from(&a[7..])),
            _ if a.starts_with("--include=") => {
                let v = a[10..].to_string();
                o.includes.push(v.clone());
                o.filters.push(Filter::Include(v));
            }
            _ if a.starts_with("--exclude=") => {
                let v = a[10..].to_string();
                o.excludes.push(v.clone());
                o.filters.push(Filter::Exclude(v));
            }
            _ if a.starts_with("--exclude-dir=") => o.exclude_dirs.push(a[14..].to_string()),
            _ if a.starts_with("--color=") || a.starts_with("--colour=") => {}
            _ if a.starts_with("--max-count=") => {
                let v = &a[12..];
                o.max_count = Some(v.parse().unwrap_or_else(|_| usage("invalid max count")));
            }
            _ if a.starts_with("--after-context=") => {
                o.after = parse_context(&a[16..]);
                o.context_requested = true;
            }
            _ if a.starts_with("--before-context=") => {
                o.before = parse_context(&a[17..]);
                o.context_requested = true;
            }
            _ if a.starts_with("--context=") => {
                let n = parse_context(&a[10..]);
                o.before = n;
                o.after = n;
                o.context_requested = true;
            }
            _ if a.starts_with('-') && a.len() > 1 => {
                let mut chars = a[1..].chars().peekable();
                while let Some(c) = chars.next() {
                    match c {
                        'E' => o.kind = Kind::Ere,
                        'F' => o.kind = Kind::Fixed,
                        'P' => o.kind = Kind::Perl,
                        'i' | 'y' => o.ignore_case = true,
                        'v' => o.invert = true,
                        'w' => o.word = true,
                        'x' => o.line = true,
                        'c' => o.count = true,
                        'l' => o.files_with = true,
                        'L' => o.files_without = true,
                        'q' => o.quiet = true,
                        's' => o.suppress_errors = true,
                        'm' => {
                            let rest: String = chars.clone().collect();
                            let v = if rest.is_empty() { val!() } else { rest };
                            o.max_count =
                                Some(v.parse().unwrap_or_else(|_| usage("invalid max count")));
                            break;
                        }
                        'Z' => o.null_filename = true,
                        'I' => o.binary_mode = BinaryMode::WithoutMatch,
                        'a' | 'T' => o.binary_mode = BinaryMode::Text,
                        'n' => o.line_number = true,
                        'b' => o.byte_offset = true,
                        'o' => o.only_matching = true,
                        'H' => o.with_filename = Some(true),
                        'h' => o.with_filename = Some(false),
                        'r' | 'R' => {
                            o.recursive = true;
                            o.follow_links = c == 'R';
                        }
                        'z' => o.null_data = true,
                        'e' | 'f' | 'A' | 'B' | 'C' => {
                            let rest: String = chars.collect();
                            let v = if rest.is_empty() { val!() } else { rest };
                            if c == 'e' {
                                o.patterns.push(v);
                            } else if c == 'f' {
                                o.pattern_files.push(PathBuf::from(v));
                            } else {
                                let n = parse_context(&v);
                                if c == 'A' {
                                    o.after = n;
                                } else if c == 'B' {
                                    o.before = n;
                                } else {
                                    o.before = n;
                                    o.after = n;
                                }
                                o.context_requested = true;
                            }
                            break;
                        }
                        _ => usage(&format!("invalid option -- '{c}'")),
                    }
                }
            }
            _ => o.files.push(PathBuf::from(a)),
        }
        i += 1;
    }
    if o.patterns.is_empty() && o.pattern_files.is_empty() && !o.files.is_empty() {
        let first = o.files.remove(0);
        o.patterns.push(first.to_string_lossy().into_owned());
    }
    for p in &o.pattern_files {
        match fs::read_to_string(p) {
            Ok(s) => {
                for line in s.lines() {
                    o.patterns.push(line.to_string());
                }
            }
            Err(e) => {
                // GNU treats a missing pattern file as an option error; -s
                // does not suppress it.
                eprintln!("grep: {}: {}", p.display(), clean_error(&e));
                std::process::exit(2);
            }
        }
    }
    // An `-f` file that contains no patterns is not an error: grep then has
    // nothing to search. Only the complete absence of any pattern source is.
    if o.patterns.is_empty() && o.pattern_files.is_empty() {
        usage("no pattern specified");
    }
    o
}

struct Matcher {
    regexes: Vec<Regex>,
    fixed: Vec<String>,
    kind: Kind,
    ignore_case: bool,
    invert: bool,
    word: bool,
    line: bool,
}

impl Matcher {
    fn matches(&self, text: &str) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        if self.kind == Kind::Fixed {
            let hay = if self.ignore_case {
                text.to_ascii_lowercase()
            } else {
                text.to_string()
            };
            for needle in &self.fixed {
                let needle = if self.ignore_case {
                    needle.to_ascii_lowercase()
                } else {
                    needle.clone()
                };
                let mut from = 0;
                while from <= hay.len() {
                    if let Some(at) = hay[from..].find(&needle) {
                        let start = from + at;
                        ranges.push((start, start + needle.len()));
                        from = start + needle.len().max(1);
                    } else {
                        break;
                    }
                }
            }
        } else {
            let subject = if self.ignore_case {
                text.to_ascii_lowercase()
            } else {
                text.to_string()
            };
            for re in &self.regexes {
                let mut from = 0;
                while from <= subject.len() {
                    if let Some(caps) = re.find_at(&subject, from) {
                        let byte = char_ranges_to_bytes(&subject, &caps);
                        let Some(Some((a, b))) = byte.first().copied() else { break };
                        ranges.push((a, b));
                        from = if b > a { b } else { b + 1 };
                        if from > subject.len() {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            }
        }
        ranges.sort();
        ranges.dedup();
        if self.line {
            let full = (0, text.len());
            ranges.retain(|&(a, b)| a == full.0 && b == full.1);
        }
        if self.word {
            ranges.retain(|&(a, b)| {
                let before = text[..a].chars().next_back();
                let after = text[b..].chars().next();
                let is_word = |c: char| c.is_alphanumeric() || c == '_';
                !before.is_some_and(is_word) && !after.is_some_and(is_word)
            });
        }
        if self.invert {
            if ranges.is_empty() {
                vec![(0, text.len())]
            } else {
                Vec::new()
            }
        } else {
            ranges
        }
    }
}

fn glob_match(pat: &str, text: &str) -> bool {
    fn go(p: &[char], s: &[char]) -> bool {
        if p.is_empty() {
            return s.is_empty();
        }
        match p[0] {
            '*' => go(&p[1..], s) || (!s.is_empty() && go(p, &s[1..])),
            '?' => !s.is_empty() && go(&p[1..], &s[1..]),
            '[' => {
                if s.is_empty() {
                    return false;
                }
                let Some(end) = p.iter().position(|&c| c == ']') else {
                    return false;
                };
                let class = &p[1..end];
                let neg = class.first() == Some(&'!') || class.first() == Some(&'^');
                let class = if neg { &class[1..] } else { class };
                let hit = class.iter().any(|&c| c == s[0]);
                (hit != neg) && go(&p[end + 1..], &s[1..])
            }
            c => !s.is_empty() && c == s[0] && go(&p[1..], &s[1..]),
        }
    }
    let p: Vec<char> = pat.chars().collect();
    let s: Vec<char> = text.chars().collect();
    go(&p, &s)
}

/// GNU applies `--include`/`--exclude` to the base name of every candidate,
/// including files named explicitly on the command line (but not stdin).
fn file_selected(opts: &Options, name: &str) -> bool {
    // Without --include every file starts out selected; with one, files must
    // be explicitly included. Later filters override earlier matches.
    let mut selected = opts.includes.is_empty();
    for filter in &opts.filters {
        match filter {
            Filter::Include(g) if glob_match(g, name) => selected = true,
            Filter::Exclude(g) if glob_match(g, name) => selected = false,
            _ => {}
        }
    }
    selected
}

/// Error inputs stay in operand order so `-c` prints a directory's zero
/// count at the same position GNU does.
enum Input {
    File(PathBuf),
    DirError(PathBuf),
    WalkError(PathBuf, String),
}

fn collect_files(opts: &Options) -> Vec<Input> {
    fn walk(dir: &Path, opts: &Options, out: &mut Vec<Input>) {
        let rd = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) => {
                out.push(Input::WalkError(dir.to_path_buf(), clean_error(&e)));
                return;
            }
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // `-r` never descends into symlinks found during traversal;
            // only `-R` follows them.
            let is_dir = if opts.follow_links {
                path.is_dir()
            } else {
                let ft = entry.file_type();
                // GNU grep -r skips symlinks discovered during traversal.
                if ft.as_ref().map(|t| t.is_symlink()).unwrap_or(false) {
                    continue;
                }
                ft.map(|t| t.is_dir()).unwrap_or(false)
            };
            if is_dir {
                if opts.exclude_dirs.iter().any(|g| glob_match(g, &name)) {
                    continue;
                }
                if opts.recursive {
                    walk(&path, opts, out);
                }
            } else if file_selected(opts, &name) {
                out.push(Input::File(path));
            }
        }
    }

    let mut out = Vec::new();
    for p in &opts.files {
        if p.is_dir() {
            if opts.recursive {
                walk(p, opts, &mut out);
            } else {
                out.push(Input::DirError(p.clone()));
            }
        } else {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string_lossy().into_owned());
            // A lone `-` denotes stdin, which glob options never filter.
            if p.as_os_str() == "-" || file_selected(opts, &name) {
                out.push(Input::File(p.clone()));
            }
        }
    }
    out
}

struct Hit {
    line: usize,
    text: Vec<u8>,
    ranges: Vec<(usize, usize)>,
    offset: u64,
}

fn scan<R: Read>(reader: R, matcher: &Matcher, delim: u8) -> io::Result<Vec<Hit>> {
    let mut data = Vec::new();
    let mut reader = reader;
    reader.read_to_end(&mut data)?;
    let mut hits = Vec::new();
    let mut start = 0usize;
    let mut line = 0usize;
    while start < data.len() {
        let end = data[start..]
            .iter()
            .position(|&b| b == delim)
            .map(|p| start + p)
            .unwrap_or(data.len());
        let content = &data[start..end];
        line += 1;
        let ranges = std::str::from_utf8(content)
            .map(|text| matcher.matches(text))
            .unwrap_or_default();
        hits.push(Hit {
            line,
            text: content.to_vec(),
            ranges,
            offset: start as u64,
        });
        if end == data.len() {
            break;
        }
        start = end + 1;
    }
    Ok(hits)
}

fn prefix(opts: &Options, name: &str, hit: &Hit, multi: bool, is_context: bool) -> String {
    // GNU uses '-' between prefix fields of context lines, but ':' on the
    // lines that actually matched (e.g. "g2:1:m" vs "g2-2-1").
    let field_sep = if is_context { '-' } else { ':' };
    let mut p = String::new();
    if opts.with_filename.unwrap_or(multi) && !name.is_empty() {
        if opts.null_filename {
            p.push_str(name);
            p.push('\0');
        } else {
            p.push_str(name);
            p.push(field_sep);
        }
    }
    if opts.line_number {
        p.push_str(&hit.line.to_string());
        p.push(field_sep);
    }
    if opts.byte_offset {
        p.push_str(&hit.offset.to_string());
        p.push(field_sep);
    }
    p
}

/// Writes the selected lines for one input.  `separator_before` requests a
/// group separator when this input's first group follows output from an
/// earlier input.  Returns whether anything was written.
fn emit_hits<W: Write>(
    out: &mut W,
    opts: &Options,
    name: &str,
    all: &[Hit],
    multi: bool,
    separator_before: bool,
) -> io::Result<bool> {
    let matched = all.iter().filter(|h| !h.ranges.is_empty()).count();
    if opts.count {
        writeln!(out, "{}{}", count_prefix(opts, name, multi), matched)?;
        return Ok(true);
    }
    let sep = if opts.null_data { 0 } else { b'\n' };
    let has_ctx = opts.context_requested;
    let matches: Vec<usize> = all
        .iter()
        .enumerate()
        .filter_map(|(i, h)| (!h.ranges.is_empty()).then_some(i))
        .take(opts.max_count.unwrap_or(usize::MAX))
        .collect();
    let mut printed: Vec<usize> = Vec::new();
    let mut wrote = false;
    if separator_before && has_ctx && !matches.is_empty() {
        if let Some(separator) = &opts.group_separator {
            out.write_all(separator.as_bytes())?;
            out.write_all(&[sep])?;
            wrote = true;
        }
    }
    for &idx in &matches {
        let from = idx.saturating_sub(opts.before);
        let to = (idx + opts.after + 1).min(all.len());
        if has_ctx && !printed.is_empty() && from > *printed.last().unwrap() + 1 {
            if let Some(separator) = &opts.group_separator {
                out.write_all(separator.as_bytes())?;
                out.write_all(&[sep])?;
                wrote = true;
            }
        }
        for k in from..to {
            if printed.contains(&k) {
                continue;
            }
            let h = &all[k];
            let is_context = h.ranges.is_empty();
            let p = prefix(opts, name, h, multi, is_context);
            if opts.only_matching {
                // With -o GNU prints only the matching ranges; context lines
                // are suppressed but still occupy `printed` so that gaps
                // between groups are detected.
                // GNU has no matching subrange for an inverted match, so
                // `-o -v` emits nothing (counts are unaffected).
                if !is_context && !opts.invert {
                    for &(a, b) in &h.ranges {
                        out.write_all(p.as_bytes())?;
                        out.write_all(&h.text[a..b])?;
                        out.write_all(&[sep])?;
                        wrote = true;
                    }
                }
            } else {
                out.write_all(p.as_bytes())?;
                out.write_all(&h.text)?;
                out.write_all(&[sep])?;
                wrote = true;
            }
            printed.push(k);
        }
    }
    Ok(wrote)
}

fn is_binary(data: &[u8]) -> bool {
    let limit = data.len().min(8192);
    data[..limit].contains(&0)
}

/// When counting a binary file GNU treats NUL as a line delimiter as well
/// as newline, so `a\0b\nc\n` has three lines.
fn count_view<'a>(data: &'a [u8], binary: bool, count: bool) -> Cow<'a, [u8]> {
    if binary && count {
        Cow::Owned(data.iter().map(|&b| if b == 0 { b'\n' } else { b }).collect())
    } else {
        Cow::Borrowed(data)
    }
}

fn lower_pattern(p: &str) -> String {
    let mut out = String::new();
    let mut chars = p.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.push(c);
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

fn main() -> ExitCode {
    let opts = parse_args();
    let mut matcher = Matcher {
        regexes: Vec::new(),
        fixed: Vec::new(),
        kind: opts.kind,
        ignore_case: opts.ignore_case,
        invert: opts.invert,
        word: opts.word,
        line: opts.line,
    };
    let mut patterns = opts.patterns.clone();
    for p in &mut patterns {
        let p2 = if matcher.line {
            if matches!(opts.kind, Kind::Ere | Kind::Perl) {
                format!("^({p})$")
            } else {
                format!("^{p}$")
            }
        } else {
            p.clone()
        };
        let p2 = if opts.ignore_case && opts.kind != Kind::Fixed {
            lower_pattern(&p2)
        } else {
            p2
        };
        match opts.kind {
            Kind::Fixed => matcher.fixed.push(p.clone()),
            Kind::Ere | Kind::Bre | Kind::Perl => match Regex::new(&p2, match opts.kind {
                Kind::Bre => Mode::Bre,
                Kind::Perl => Mode::Perl,
                _ => Mode::Ere,
            }) {
                Ok(re) => matcher.regexes.push(re),
                Err(e) => {
                    eprintln!("grep: invalid regular expression: {e}");
                    return ExitCode::from(2);
                }
            },
        }
    }
    // A pattern file with no lines leaves us with an empty set of patterns.
    // GNU grep then reports no match without even opening input files, except
    // that -v inverts it (every line matches) and -L still lists the files.
    let empty_pattern_set = opts.patterns.is_empty();
    if empty_pattern_set && !opts.invert && (!opts.files_without || opts.quiet) {
        return ExitCode::from(1);
    }

    let had_file_args = !opts.files.is_empty();
    let inputs = collect_files(&opts);
    let files: Vec<PathBuf> = inputs
        .iter()
        .filter_map(|i| match i {
            Input::File(p) => Some(p.clone()),
            _ => None,
        })
        .collect();
    // GNU prefixes matches with the file name whenever a directory is
    // searched recursively, even if only one file ends up being scanned.
    let searched_dir = opts.recursive && opts.files.iter().any(|p| p.is_dir());
    let multi = files.len() > 1
        || opts.files.len() > 1
        || opts.with_filename == Some(true)
        || searched_dir;
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut any = false;
    let mut had_error = false;
    // Whether a previous input already produced normal output; used to place
    // a group separator before the first group of a later input.
    let mut any_output = false;

    if inputs.is_empty() && had_file_args {
        // Explicit operands were filtered out by --include/--exclude; GNU
        // does not fall back to stdin in that case.
        return ExitCode::from(1);
    }

    if inputs.is_empty() {
        let name = "";
        let mut data = Vec::new();
        if let Err(e) = io::stdin().lock().read_to_end(&mut data) {
            report_error(&opts, &clean_error(&e));
            return ExitCode::from(2);
        }
        let binary = !opts.null_data && is_binary(&data) && opts.binary_mode != BinaryMode::Text;
        if binary && opts.binary_mode == BinaryMode::WithoutMatch {
            if opts.count {
                writeln!(out, "0").ok();
            }
            return ExitCode::from(1);
        }
        let view = count_view(&data, binary, opts.count);
        let hits = match scan(Cursor::new(&*view), &matcher, if opts.null_data { 0 } else { b'\n' }) {
            Ok(h) => h,
            Err(e) => {
                report_error(&opts, &clean_error(&e));
                return ExitCode::from(2);
            }
        };
        let matched = !hits.iter().all(|h| h.ranges.is_empty());
        any |= matched;
        if opts.quiet {
            return if any { ExitCode::SUCCESS } else { ExitCode::from(1) };
        }
        if (opts.files_with || opts.files_without) && name.is_empty() {
            if opts.files_with && matched {
                writeln!(out, "(standard input)").ok();
            } else if opts.files_without && !matched {
                writeln!(out, "(standard input)").ok();
            }
        } else if binary && matched && !opts.count {
            // GNU reports binary matches even when -s suppresses other errors.
            eprintln!("grep: (standard input): binary file matches");
        } else {
            emit_hits(&mut out, &opts, name, &hits, multi, false).ok();
        }
    } else {
        for input in &inputs {
            let path = match input {
                Input::File(p) => p,
                Input::DirError(p) => {
                    report_error(&opts, &format!("{}: Is a directory", p.display()));
                    if opts.count {
                        writeln!(out, "{}0", count_prefix(&opts, &p.to_string_lossy(), multi)).ok();
                    }
                    had_error = true;
                    continue;
                }
                Input::WalkError(p, msg) => {
                    report_error(&opts, &format!("{}: {msg}", p.display()));
                    had_error = true;
                    continue;
                }
            };
            let data = match fs::read(path) {
                Ok(d) => d,
                Err(e) => {
                    report_error(&opts, &format!("{}: {}", path.display(), clean_error(&e)));
                    had_error = true;
                    continue;
                }
            };
            let name = path.to_string_lossy().into_owned();
            let binary = !opts.null_data && is_binary(&data) && opts.binary_mode != BinaryMode::Text;
            let view = count_view(&data, binary, opts.count);
            let hits = match scan(Cursor::new(&*view), &matcher, if opts.null_data { 0 } else { b'\n' }) {
                Ok(h) => h,
                Err(e) => {
                    report_error(&opts, &format!("{}: {}", path.display(), clean_error(&e)));
                    had_error = true;
                    continue;
                }
            };
            let matched = !hits.iter().all(|h| h.ranges.is_empty());
            if binary && opts.binary_mode == BinaryMode::WithoutMatch {
                if opts.count {
                    writeln!(out, "{}0", count_prefix(&opts, &name, multi)).ok();
                } else if opts.files_without {
                    if opts.null_filename {
                        out.write_all(name.as_bytes()).ok();
                        out.write_all(&[0]).ok();
                    } else {
                        writeln!(out, "{name}").ok();
                    }
                }
                continue;
            }
            any |= matched;
            if opts.quiet && any {
                return ExitCode::SUCCESS;
            }
            if opts.files_with {
                if matched {
                    if opts.null_filename {
                        out.write_all(name.as_bytes()).ok();
                        out.write_all(&[0]).ok();
                    } else {
                        writeln!(out, "{name}").ok();
                    }
                }
            } else if opts.files_without {
                if !matched {
                    if opts.null_filename {
                        out.write_all(name.as_bytes()).ok();
                        out.write_all(&[0]).ok();
                    } else {
                        writeln!(out, "{name}").ok();
                    }
                }
            } else if binary && matched && !opts.count {
                // Not gated by -s: GNU always announces a binary match.
                eprintln!("grep: {name}: binary file matches");
            } else {
                let wrote = emit_hits(
                    &mut out,
                    &opts,
                    &name,
                    &hits,
                    multi,
                    opts.context_requested && any_output,
                )
                .unwrap_or(false);
                any_output |= wrote;
            }
        }
    }

    if had_error {
        ExitCode::from(2)
    } else if any {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
