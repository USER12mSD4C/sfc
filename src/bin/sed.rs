use sfc::regex::{char_ranges_to_bytes, Mode, Regex};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const VERSION: &str = "sed (sfc coreutils) 1.6.0";
/// Internal marker for script errors that GNU reports as
/// `-e expression #N, char P: MESSAGE` (no "Try ..." line).
const EXPR_ERR_PREFIX: &str = "\u{1}EXPR:";
const MISSING_FILENAME: &str = "missing filename in r/R/w/W commands";
const HELP: &str = "Usage: sed [OPTION]... {script} [input-file]...\n\
  -n, --quiet, --silent     suppress automatic printing of pattern space\n\
  -e script, --expression=script\n\
                            add the script to the commands to be executed\n\
  -f file, --file=file      add script file contents to the commands\n\
  -i[SUFFIX], --in-place[=SUFFIX]\n\
                            edit files in place\n\
  -s, --separate            consider files as separate rather than as a single\n\
                            continuous long stream\n\
  -E, -r, --regexp-extended use extended regular expressions\n\
  -z, --null-data           separate lines by NUL bytes\n\
      --help                display this help and exit\n\
      --version             output version information and exit\n";

#[derive(Clone)]
enum Address {
    Line(usize),
    /// GNU's `0,/re/` starts the range before the first input line.
    Zero,
    Last,
    Regex(Regex),
    /// `//`: reuse the most recent regular expression.
    Reuse,
    /// `N~M`: lines N, N+M, N+2M, ... (N == 0 means every M-th line).
    Step(usize, usize),
    /// `+N`: the N-th line after the one that started the range.
    Relative(usize),
    /// `~N` as a second address: the next multiple of N after the start.
    StepTo(usize),
}

#[derive(Clone)]
struct Range {
    start: Option<Address>,
    end: Option<Address>,
}

#[derive(Clone)]
enum Command {
    Substitute {
        re: Regex,
        repl: String,
        global: bool,
        print: bool,
        /// `s///e`: execute the substituted pattern space as a command.
        exec: bool,
        /// `s///w FILE`: append successful substitutions to FILE.
        write_file: Option<String>,
        nth: usize,
        /// An empty pattern `//` reuses the most recent regular expression.
        reuse_last: bool,
    },
    Delete,
    /// `D`: delete the first line of the pattern space and restart the script.
    DeleteFirst,
    Print,
    /// `P`: print the pattern space up to (but not including) the first newline.
    PrintFirst,
    Append(String),
    Insert(String),
    Change(String),
    /// `r`: queue the contents of a file to be written at end of cycle.
    ReadFile(String),
    /// `w`: append pattern space to a file.
    WriteFile(String),
    /// `W`: append pattern space up to first newline to a file.
    WriteFirst(String),
    Transliterate(Vec<char>, Vec<char>),
    /// `z`: empty the pattern space (GNU extension).
    Clear,
    /// `e [COMMAND]`: run COMMAND via sfsh. With an argument its output is
    /// printed immediately and the pattern space is left alone; without one
    /// the pattern space itself is the command and is replaced by its output.
    Execute(Option<String>),
    Number,
    Quit(usize),
    /// `Q[status]`: quit without printing the current pattern space.
    QuitQuiet(usize),
    Next,
    NextLine,
    Hold(bool),
    Get(bool),
    Exchange,
    File,
    List,
    Branch(Option<String>),
    BranchIf(Option<String>),
    /// `T label`: branch when no substitution has succeeded since the last
    /// input line was read (the inverse of `t`).
    BranchUnless(Option<String>),
    Label(String),
    /// Start of a `{ ... }` group; the payload is the index of its `}`.
    GroupStart(usize),
    GroupEnd,
}

fn make_instruction(range: Range, negated: bool, cmd: Command) -> Instruction {
    Instruction { range, negated, cmd, active: false, range_start_line: None }
}

#[derive(Clone)]
struct Instruction {
    range: Range,
    negated: bool,
    cmd: Command,
    active: bool,
    /// Input line on which the current (two-address) range started.
    range_start_line: Option<usize>,
}

struct Options {
    quiet: bool,
    scripts: Vec<String>,
    script_files: Vec<PathBuf>,
    inplace: Option<Option<String>>,
    separate: bool,
    extended: bool,
    null_data: bool,
    files: Vec<PathBuf>,
}

fn usage(msg: &str) -> ! {
    eprintln!("sed: {msg}");
    eprintln!("Try 'sed --help' for more information.");
    std::process::exit(1);
}

fn parse_args() -> Options {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut o = Options {
        quiet: false,
        scripts: Vec::new(),
        script_files: Vec::new(),
        inplace: None,
        separate: false,
        extended: false,
        null_data: false,
        files: Vec::new(),
    };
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
            writeln!(io::stdout().lock(), "{HELP}").ok();
            std::process::exit(0);
        }
        if a == "--version" {
            writeln!(io::stdout().lock(), "{VERSION}").ok();
            std::process::exit(0);
        }
        match a.as_str() {
            "-n" | "--quiet" | "--silent" => o.quiet = true,
            "-e" | "--expression" => {
                i += 1;
                if i >= args.len() {
                    usage("option requires an argument -- 'e'");
                }
                o.scripts.push(args[i].clone());
            }
            "-f" | "--file" => {
                i += 1;
                if i >= args.len() {
                    usage("option requires an argument -- 'f'");
                }
                o.script_files.push(PathBuf::from(args[i].clone()));
            }
            "-E" | "-r" | "--regexp-extended" => o.extended = true,
            "-z" | "--null-data" => o.null_data = true,
            "-s" | "--separate" => o.separate = true,
            "-i" | "--in-place" => {
                if i + 1 < args.len() {
                    let next = &args[i + 1];
                    // GNU allows -i SUFFIX as a separate arg in some forms; accept
                    // conservatively when it looks like a backup suffix.
                    if next.starts_with('.') {
                        i += 1;
                        o.inplace = Some(Some(next.clone()));
                    } else {
                        o.inplace = Some(None);
                    }
                } else {
                    o.inplace = Some(None);
                }
            }
            "--in-place=SUFFIX" => o.inplace = Some(Some(a[17..].to_string())),
            _ if a.starts_with("--expression=") => o.scripts.push(a[13..].to_string()),
            _ if a.starts_with("--file=") => o.script_files.push(PathBuf::from(&a[7..])),
            _ if a.starts_with("-i") && a.len() > 2 => o.inplace = Some(Some(a[2..].to_string())),
            _ if a.starts_with('-') && a.len() > 1 => {
                let mut chars = a[1..].chars().peekable();
                while let Some(c) = chars.next() {
                    match c {
                        'n' => o.quiet = true,
                        'E' | 'r' => o.extended = true,
                        'z' => o.null_data = true,
                        's' => o.separate = true,
                        'i' => {
                            let rest: String = chars.collect();
                            o.inplace = Some(if rest.is_empty() { None } else { Some(rest) });
                            break;
                        }
                        'e' | 'f' => {
                            let rest: String = chars.collect();
                            let v = if rest.is_empty() {
                                i += 1;
                                if i >= args.len() {
                                    usage("option requires an argument");
                                }
                                args[i].clone()
                            } else {
                                rest
                            };
                            if c == 'e' {
                                o.scripts.push(v);
                            } else {
                                o.script_files.push(PathBuf::from(v));
                            }
                            break;
                        }
                        _ => usage(&format!("invalid option -- '{c}'")),
                    }
                }
            }
            _ => {
                if o.scripts.is_empty() && o.script_files.is_empty() {
                    o.scripts.push(a);
                } else {
                    o.files.push(PathBuf::from(a));
                }
            }
        }
        i += 1;
    }
    for f in &o.script_files {
        match fs_read(f) {
            Ok(s) => o.scripts.push(s),
            Err(e) => usage(&format!("couldn't open file {}: {}", f.display(), e)),
        }
    }
    if o.scripts.is_empty() {
        usage("no script specified");
    }
    o
}

fn fs_read(path: &PathBuf) -> io::Result<String> {
    let mut s = String::new();
    File::open(path)?.read_to_string(&mut s)?;
    Ok(s)
}

fn io_err_msg(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "No such file or directory".to_string(),
        io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => e.to_string(),
    }
}

fn backup_path(original: &Path, suffix: &str) -> PathBuf {
    if suffix.contains('*') {
        PathBuf::from(suffix.replace('*', &original.to_string_lossy()))
    } else {
        let mut p = original.to_path_buf();
        let mut file_name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        file_name.push_str(suffix);
        p.set_file_name(file_name);
        p
    }
}

fn write_in_place(original: &Path, edited: &[u8], suffix: Option<&String>) -> io::Result<()> {
    let meta = fs::symlink_metadata(original)?;
    let mode = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            Some(meta.permissions().mode())
        }
        #[cfg(not(unix))]
        {
            let _ = meta;
            None::<u32>
        }
    };

    if let Some(s) = suffix {
        let backup = backup_path(original, s);
        fs::rename(original, &backup)?;
    }

    let parent = original.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let base = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sed".to_string());
    let mut tmp = parent.join(format!(".{base}.sfc-tmp-{}", std::process::id()));
    let mut n = 0u32;
    while tmp.exists() {
        n += 1;
        tmp = parent.join(format!(".{base}.sfc-tmp-{}-{n}", std::process::id()));
    }

    {
        let mut f = File::create(&tmp)?;
        f.write_all(edited)?;
        f.sync_all()?;
    }
    if let Some(mode) = mode {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
    }

    if let Err(e) = fs::rename(&tmp, original) {
        if suffix.is_none() {
            // Best effort cleanup; original still exists.
            let _ = fs::remove_file(&tmp);
        } else {
            let _ = fs::remove_file(&tmp);
        }
        return Err(e);
    }
    Ok(())
}

/// Execute a command with the sibling `sfsh` binary. Never fall back to a
/// system shell: sfc ships its own shell next to every installed binary.
fn run_shell(cmd: &str) -> io::Result<std::process::Output> {
    let shell = std::env::current_exe()
        .ok()
        .and_then(|p| {
            let sibling = p.with_file_name("sfsh");
            sibling.is_file().then_some(sibling)
        })
        .unwrap_or_else(|| PathBuf::from("sfsh"));
    std::process::Command::new(shell).arg("-c").arg(cmd).output()
}

/// Find an unescaped delimiter, respecting bracket expressions.
fn find_delim(s: &[u8], from: usize, delim: u8) -> Option<usize> {
    let mut i = from;
    let mut in_class = false;
    while i < s.len() {
        match s[i] {
            b'\\' => i += 2,
            b'[' if !in_class => {
                in_class = true;
                i += 1;
            }
            b']' if in_class => {
                in_class = false;
                i += 1;
            }
            c if c == delim && !in_class => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// Like `find_delim`, but `y` lists have no bracket expressions: `[` and `]`
/// are ordinary characters there.
fn find_delim_plain(s: &[u8], from: usize, delim: u8) -> Option<usize> {
    let mut i = from;
    while i < s.len() {
        match s[i] {
            b'\\' => i += 2,
            c if c == delim => return Some(i),
            _ => i += 1,
        }
    }
    None
}

fn unescape_text(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Decode one GNU escape beginning at `chars[i] == '\\'`. Returns the decoded
/// characters and the index just past the escape. Unknown escapes simply lose
/// the backslash (e.g. `\q` is `q`), and numeric escapes with no digits produce
/// their letter, matching GNU.
fn decode_escape(chars: &[char], i: usize) -> (Vec<char>, usize) {
    let e = chars[i + 1];
    match e {
        'n' => (vec!['\n'], i + 2),
        't' => (vec!['\t'], i + 2),
        'r' => (vec!['\r'], i + 2),
        'a' => (vec!['\u{7}'], i + 2),
        'f' => (vec!['\u{c}'], i + 2),
        'v' => (vec!['\u{b}'], i + 2),
        '\\' => (vec!['\\'], i + 2),
        'o' | 'd' | 'x' => {
            let (radix, max_digits) = match e { 'o' => (8, 3), 'd' => (10, 3), _ => (16, 2) };
            let mut value = 0u32;
            let mut j = i + 2;
            let mut digits = 0usize;
            while j < chars.len() && digits < max_digits {
                match chars[j].to_digit(radix) {
                    Some(d) => { value = value * radix + d; digits += 1; j += 1; }
                    None => break,
                }
            }
            if digits == 0 {
                (vec![e], i + 2)
            } else {
                (vec![char::from_u32(value).unwrap_or('\u{fffd}')], j)
            }
        }
        'c' if i + 2 < chars.len() => {
            let x = chars[i + 2].to_ascii_uppercase();
            (vec![char::from_u32((x as u32) ^ 0x40).unwrap_or('\u{fffd}')], i + 3)
        }
        other => (vec![other], i + 2),
    }
}

/// Decode the escape sequences GNU sed accepts in `y/SOURCE/DEST/` lists.
fn unescape_translation(s: &str) -> Vec<char> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
        } else if i + 1 == chars.len() {
            out.push('\\');
            break;
        } else {
            let (decoded, next) = decode_escape(&chars, i);
            out.extend(decoded);
            i = next;
        }
    }
    out
}

/// Skip one address starting at `i`, returning the position just past it.
/// If there is no address at `i`, `i` itself is returned.
fn skip_address(bytes: &[u8], mut i: usize) -> Option<usize> {
    match *bytes.get(i)? {
        b'/' => {
            let end = find_delim(bytes, i + 1, b'/')?;
            let mut next = end + 1;
            // `/re/I` is a case-insensitive regexp address; the modifier
            // belongs to the address, not to the following command.
            if bytes.get(next) == Some(&b'I') {
                next += 1;
            }
            Some(next)
        }
        b'$' => Some(i + 1),
        b'+' | b'~' => {
            i += 1;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            Some(i)
        }
        b'0'..=b'9' => {
            while bytes.get(i).is_some_and(|b| b.is_ascii_digit() || *b == b'~') {
                i += 1;
            }
            Some(i)
        }
        _ => Some(i),
    }
}

/// Find the command letter of a command token, skipping addresses and
/// negations. This lets the splitter distinguish an address regex from the
/// delimiters of `s` and `y` commands.
fn leading_command(token: &[u8]) -> Option<u8> {
    let mut i = 0;
    while matches!(token.get(i), Some(b'!' | b' ' | b'\t')) {
        i += 1;
    }
    i = skip_address(token, i)?;
    if token.get(i) == Some(&b',') {
        i = skip_address(token, i + 1)?;
    }
    while matches!(token.get(i), Some(b'!' | b' ' | b'\t')) {
        i += 1;
    }
    let c = *token.get(i)?;
    (!c.is_ascii_digit() && c != b'/' && c != b'$').then_some(c)
}

/// Skip `fields` closing delimiters of a delimited construct, starting at
/// its opening delimiter. Returns the position just past the last one.
fn skip_fields(script: &[u8], from: usize, delim: u8, fields: usize, plain: bool) -> usize {
    let mut pos = from;
    for _ in 0..fields {
        let found = if plain {
            find_delim_plain(script, pos + 1, delim)
        } else {
            find_delim(script, pos + 1, delim)
        };
        match found {
            Some(end) => pos = end,
            None => return script.len(),
        }
    }
    pos + 1
}

/// Keep the original script offset of each command so parse errors can report
/// GNU's character position.
fn push_part_inner(out: &mut Vec<(String, usize)>, raw: &str, start: usize, keep_trailing: bool) {
    let trimmed = if keep_trailing { raw.trim_start() } else { raw.trim() };
    if !trimmed.is_empty() {
        let base = start + (raw.len() - raw.trim_start().len());
        out.push((trimmed.to_string(), base));
    }
}

fn push_part(out: &mut Vec<(String, usize)>, raw: &str, start: usize) {
    push_part_inner(out, raw, start, false);
}

/// `w`/`W`/`s///w` filenames may end in blanks, so only leading blanks are
/// removed from their script part.
fn push_write_part(out: &mut Vec<(String, usize)>, raw: &str, start: usize) {
    push_part_inner(out, raw, start, true);
}

fn split_script(script: &str) -> Vec<(String, usize)> {
    let bytes = script.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    // Once the delimiters of an `s`/`y` command have been skipped, flags
    // (e.g. `e` or `g`) must not be mistaken for the start of another
    // delimited command and swallow a following `;`.
    let mut skipped_sy = false;
    // True while scanning the flags of an `s///...` command.
    let mut sub_flags = false;
    while i < bytes.len() {
        let leading = leading_command(&bytes[start..=i]);
        // GNU sed reads the argument of `e`, `w`, `W` and `s///w` up to the
        // end of the script line: semicolons and braces in it belong to the
        // argument, not to another sed command.
        if matches!(leading, Some(b'e' | b'w' | b'W')) || (sub_flags && bytes[i] == b'w') {
            let (part_end, next_start) = match bytes[i..].iter().position(|&b| b == b'\n') {
                Some(off) => (i + off, i + off + 1),
                None => (bytes.len(), bytes.len()),
            };
            push_write_part(&mut out, &script[start..part_end], start);
            start = next_start;
            i = start;
            skipped_sy = false;
            sub_flags = false;
            continue;
        }
        match bytes[i] {
            b'\\' => i += 2,
            b'{' => {
                // `{` terminates the command carrying the group's address;
                // include it in that token.
                push_part(&mut out, &script[start..=i], start);
                start = i + 1;
                skipped_sy = false;
                sub_flags = false;
                i += 1;
            }
            b'\n' | b';' | b'}' => {
                push_part(&mut out, &script[start..i], start);
                if bytes[i] == b'}' {
                    out.push(("}".to_string(), i));
                }
                start = i + 1;
                skipped_sy = false;
                sub_flags = false;
                i += 1;
            }
            _ => {
                // Keep the prefix form for delimiter skipping: `s` and `y`
                // are detected at their opening delimiter, one byte later.
                let (fields, plain) = match leading_command(&bytes[start..i]) {
                    // `s/pat/repl/flags` and `y/src/dst/` each have two
                    // more delimiters after the opening one. `y` lists treat
                    // brackets literally, not as regex bracket expressions.
                    Some(b's') if !skipped_sy => {
                        skipped_sy = true;
                        sub_flags = true;
                        (2, false)
                    }
                    Some(b'y') if !skipped_sy => {
                        skipped_sy = true;
                        (2, true)
                    }
                    // A regex address (including the second half of a
                    // range) has one closing delimiter.
                    None if bytes[i] == b'/' => (1, false),
                    _ => (0, false),
                };
                if fields > 0 {
                    i = skip_fields(bytes, i, bytes[i], fields, plain);
                } else {
                    i += 1;
                }
            }
        }
    }
    push_part(&mut out, &script[start..], start);
    out
}

/// Build an error carrying the GNU-style character position of a bad address.
/// `end_offset` is the offset just past the offending token within the part.
fn expr_error(origin: usize, end_offset: usize, msg: &str) -> String {
    format!("{EXPR_ERR_PREFIX}char {}: {}", origin + end_offset + 1, msg)
}

/// `w`/`W` take the rest of the script part as their filename. Only leading
/// blanks are stripped; trailing blanks are part of the name. GNU reports
/// the first blank after the command (or the command itself) on an empty name.
fn parse_write_filename(origin: usize, cmd_pos: usize, rest: &str) -> Result<String, String> {
    let leading = rest.len() - rest.trim_start().len();
    let name = rest.trim_start();
    if name.is_empty() {
        return Err(expr_error(origin, cmd_pos + leading, MISSING_FILENAME));
    }
    Ok(name.to_string())
}

/// Skip blanks between an address and the following comma or command.
fn skip_address_ws(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    i
}

fn parse_address(s: &str, mode: Mode) -> Result<Address, String> {
    let s = s.trim();
    if s == "$" {
        return Ok(Address::Last);
    }
    if let Some(n) = s.strip_prefix('~') {
        let step: usize = n.parse().map_err(|_| "invalid address".to_string())?;
        // A zero step closes a range on its start line; see `range_end_matches`.
        return Ok(Address::StepTo(step));
    }
    if let Some((a, b)) = s.split_once('~') {
        let first: usize = a.parse().map_err(|_| "invalid address".to_string())?;
        let step: usize = b.parse().map_err(|_| "invalid address".to_string())?;
        // GNU treats `N~0` (N > 0) as just line N; `0~0` is handled by
        // `parse_instruction` so it can report the character position.
        if step == 0 && first > 0 {
            return Ok(Address::Line(first));
        }
        return Ok(Address::Step(first, step));
    }
    if let Some(n) = s.strip_prefix('+') {
        let n: usize = n.parse().map_err(|_| "invalid address".to_string())?;
        return Ok(Address::Relative(n));
    }
    if let Ok(n) = s.parse() {
        return Ok(Address::Line(n));
    }
    if s.starts_with('/') && s.ends_with('/') && s.len() >= 2 {
        let pat = &s[1..s.len() - 1];
        if pat.is_empty() {
            return Ok(Address::Reuse);
        }
        let re = Regex::new(pat, mode).map_err(|e| format!("invalid regex: {e}"))?;
        return Ok(Address::Regex(re));
    }
    Err(format!("invalid address '{s}'"))
}

fn parse_replacement(spec: &str, re: &Regex, text: &str, whole: (usize, usize)) -> String {
    let chars: Vec<char> = spec.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // `\U`/`\L` set a running mode; `\u`/`\l` override it for exactly one
    // character (including the first character of a `&` or `\N` expansion).
    let mut mode: Option<char> = None;
    let mut one_shot: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            i += 1;
            let e = chars[i];
            match e {
                'U' | 'L' => {
                    // GNU drops a pending one-shot conversion when the new
                    // running mode goes the opposite way.
                    if one_shot == Some(if e == 'U' { 'l' } else { 'u' }) {
                        one_shot = None;
                    }
                    mode = Some(e);
                }
                'u' | 'l' => one_shot = Some(e),
                'E' => { mode = None; one_shot = None; }
                '&' => emit_case("&", &mut out, &mut mode, &mut one_shot),
                '0' => emit_case(&text[whole.0..whole.1], &mut out, &mut mode, &mut one_shot),
                '1'..='9' => {
                    let caps = re.find_at(text, whole.0).unwrap_or_default();
                    let ranges = char_ranges_to_bytes(text, &caps);
                    if let Some(Some((a, b))) = ranges.get(e as usize - '0' as usize) {
                        emit_case(&text[*a..*b], &mut out, &mut mode, &mut one_shot);
                    }
                }
                _ => {
                    let (decoded, next) = decode_escape(&chars, i - 1);
                    let piece: String = decoded.iter().collect();
                    emit_case(&piece, &mut out, &mut mode, &mut one_shot);
                    i = next - 1;
                }
            }
        } else if c == '&' {
            emit_case(&text[whole.0..whole.1], &mut out, &mut mode, &mut one_shot);
        } else {
            emit_case(&c.to_string(), &mut out, &mut mode, &mut one_shot);
        }
        i += 1;
    }
    out
}

/// Append a replacement fragment, consuming a pending `\u`/`\l` on its first
/// character and applying the running `\U`/`\L` mode to every character.
fn emit_case(s: &str, out: &mut String, mode: &mut Option<char>, one_shot: &mut Option<char>) {
    for ch in s.chars() {
        // The differential baseline is the C locale, where only ASCII letters
        // have a case mapping (GNU leaves other bytes alone).
        match one_shot.take().or(*mode) {
            Some('u') | Some('U') => out.push(ch.to_ascii_uppercase()),
            Some('l') | Some('L') => out.push(ch.to_ascii_lowercase()),
            _ => out.push(ch),
        }
    }
}

/// Rewrite a pattern so ASCII letters match either case. The regex engine has
/// no case-insensitive mode; a bracket expression per letter keeps all match
/// offsets relative to the original (uncased) pattern space.
fn case_insensitive_pattern(pat: &str) -> String {
    fn push_variants(out: &mut String, c: char) {
        if c.is_ascii_alphabetic() {
            out.push(c.to_ascii_lowercase());
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }

    let chars: Vec<char> = pat.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() => {
                let next = chars[i + 1];
                if next.is_ascii_alphabetic() && !"dDwWsSbBntrfv".contains(next) {
                    out.push('[');
                    push_variants(&mut out, next);
                    out.push(']');
                } else {
                    out.push('\\');
                    out.push(next);
                }
                i += 2;
            }
            '[' => {
                out.push('[');
                i += 1;
                if chars.get(i) == Some(&'^') {
                    out.push('^');
                    i += 1;
                }
                if chars.get(i) == Some(&']') {
                    out.push(']');
                    i += 1;
                }
                while i < chars.len() && chars[i] != ']' {
                    // POSIX classes such as [[:alpha:]] are already caseless.
                    if chars[i] == '[' && chars.get(i + 1) == Some(&':') {
                        let rest: String = chars[i..].iter().collect();
                        if let Some(end) = rest.find(":]") {
                            let len = rest[..end + 2].chars().count();
                            // POSIX classes are case-sensitive to the regex
                            // engine, so add the complementary case class.
                            match &rest[2..end] {
                                "upper" => out.push_str("[:upper:][:lower:]"),
                                "lower" => out.push_str("[:lower:][:upper:]"),
                                _ => {
                                    for &c in &chars[i..i + len] {
                                        out.push(c);
                                    }
                                }
                            }
                            i += len;
                            continue;
                        }
                    }
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        out.push(chars[i]);
                        out.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    let start = chars[i];
                    if chars.get(i + 1) == Some(&'-')
                        && chars.get(i + 2).is_some_and(|c| *c != ']')
                    {
                        let end = chars[i + 2];
                        out.push(start);
                        out.push('-');
                        out.push(end);
                        if start.is_ascii_alphabetic() && end.is_ascii_alphabetic() {
                            // Add the other case as a separate range: mixing
                            // lowercase and uppercase endpoints would create
                            // a reversed (invalid) byte range.
                            let lo = start.to_ascii_lowercase().min(end.to_ascii_lowercase());
                            let hi = start.to_ascii_lowercase().max(end.to_ascii_lowercase());
                            out.push(lo);
                            out.push('-');
                            out.push(hi);
                            let lo = start.to_ascii_uppercase().min(end.to_ascii_uppercase());
                            let hi = start.to_ascii_uppercase().max(end.to_ascii_uppercase());
                            out.push(lo);
                            out.push('-');
                            out.push(hi);
                        }
                        i += 3;
                    } else {
                        push_variants(&mut out, start);
                        i += 1;
                    }
                }
                if i < chars.len() {
                    out.push(']');
                    i += 1;
                }
            }
            c if c.is_ascii_alphabetic() => {
                out.push('[');
                push_variants(&mut out, c);
                out.push(']');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Parse a `/regexp/[I]` address starting at `s[pos..]`. The optional
/// uppercase `I` makes the match case-insensitive (GNU's address modifier).
/// Returns the address and the position just past the whole address.
fn parse_regex_at(
    s: &str,
    pos: usize,
    mode: Mode,
    origin: usize,
) -> Result<Option<(Address, usize)>, String> {
    let bytes = s.as_bytes();
    if bytes.get(pos) != Some(&b'/') {
        return Ok(None);
    }
    let Some(end) = find_delim(bytes, pos + 1, b'/') else {
        return Ok(None);
    };
    let mut next = end + 1;
    let ignore_case = bytes.get(next) == Some(&b'I');
    if ignore_case {
        next += 1;
    }
    let pat = &s[pos + 1..end];
    let addr = if pat.is_empty() {
        if ignore_case {
            return Err("cannot specify modifiers on empty regexp".to_string());
        }
        Address::Reuse
    } else {
        let pattern = if ignore_case {
            case_insensitive_pattern(pat)
        } else {
            pat.to_string()
        };
        let re = Regex::compile_strict(&pattern, mode)
            .map_err(|e| expr_error(origin, end, &e.message))?;
        Address::Regex(re)
    };
    Ok(Some((addr, next)))
}

fn parse_instruction(raw: &str, mode: Mode, origin: usize) -> Result<Instruction, String> {
    // Keep trailing blanks: they belong to a `w`/`W`/`s///w` filename.
    // Non-writing commands already ignore the trailing part of their token.
    let mut s = raw.trim_start();
    let mut negated = false;
    while s.starts_with('!') {
        negated = !negated;
        s = s[1..].trim_start();
    }
    let bytes = s.as_bytes();
    let mut pos = 0usize;
    let mut start_addr: Option<Address> = None;
    let mut end_addr: Option<Address> = None;

    match bytes.first() {
        Some(b'/') => {
            if let Some((addr, next)) = parse_regex_at(s, 0, mode, origin)? {
                start_addr = Some(addr);
                pos = next;
            }
        }
        Some(b'$') => {
            start_addr = Some(Address::Last);
            pos = 1;
        }
        Some(b'+' | b'~') => {
            // GNU rejects relative and step-to addresses as a first address.
            return Err(expr_error(origin, 1, "invalid usage of +N or ~N as first address"));
        }
        _ => {
            let mut j = 0;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'~') {
                j += 1;
            }
            if j > 0 {
                start_addr = Some(parse_address(&s[..j], mode)?);
                pos = j;
            }
        }
    }
    pos = skip_address_ws(bytes, pos);
    if bytes.get(pos) == Some(&b',') {
        pos = skip_address_ws(bytes, pos + 1);
        let rest_start = pos;
        if bytes.get(pos) == Some(&b'/') {
            if let Some((addr, next)) = parse_regex_at(&s[rest_start..], 0, mode, origin + rest_start)? {
                end_addr = Some(addr);
                pos = rest_start + next;
            }
        } else if bytes.get(pos) == Some(&b'$') {
            end_addr = Some(Address::Last);
            pos += 1;
        } else {
            // A second address may be a line number, a step address, or `+N`
            // (a line relative to the one that started the range).
            let mut j = if bytes.get(pos) == Some(&b'+') { 1 } else { 0 };
            while pos + j < bytes.len()
                && (bytes[pos + j].is_ascii_digit() || bytes[pos + j] == b'~')
            {
                j += 1;
            }
            if j == 0 || (bytes.get(pos) == Some(&b'+') && j == 1) {
                return Err("expected address after ','".to_string());
            }
            end_addr = Some(parse_address(&s[pos..pos + j], mode)?);
            pos += j;
        }
    }
    if matches!(start_addr, Some(Address::Line(0)) | Some(Address::Step(0, 0))) {
        // `0` (including `0~0`) is only valid as the start of a range ending
        // in a regexp: it denotes a virtual line before the first input line.
        if matches!(end_addr, Some(Address::Regex(_)) | Some(Address::Reuse)) {
            start_addr = Some(Address::Zero);
        } else {
            return Err(expr_error(origin, pos, "invalid usage of line address 0"));
        }
    }
    pos = skip_address_ws(bytes, pos);
    while bytes.get(pos) == Some(&b';') || bytes.get(pos) == Some(&b' ') {
        pos += 1;
    }
    // GNU sed allows `!` after an address as well as at the start of a
    // command (e.g. `$!b label`).
    while bytes.get(pos) == Some(&b'!') {
        negated = !negated;
        pos += 1;
    }
    while bytes.get(pos) == Some(&b';') || bytes.get(pos) == Some(&b' ') {
        pos += 1;
    }
    let cmd = &s[pos..];
    if cmd.is_empty() {
        return Ok(make_instruction(
            Range { start: start_addr, end: end_addr },
            negated,
            Command::Label(String::new()),
        ));
    }
    let first = cmd.as_bytes()[0];
    let rest = &cmd[1..];
    let command = match first {
        b's' => {
            if rest.is_empty() {
                return Err("missing substitute delimiter".to_string());
            }
            let delim = rest.as_bytes()[0];
            let body = &rest[1..];
            let Some(pat_end) = find_delim(body.as_bytes(), 0, delim) else {
                return Err("unterminated substitute pattern".to_string());
            };
            let pat = &body[..pat_end];
            let after = &body[pat_end + 1..];
            let Some(rep_end) = find_delim(after.as_bytes(), 0, delim) else {
                return Err("unterminated replacement".to_string());
            };
            let repl = &after[..rep_end];
            let flags = &after[rep_end + 1..];
            // Index of `flags` within `s`, used for GNU-style diagnostics.
            let flags_pos = pos + pat_end + rep_end + 4;
            let mut global = false;
            let mut print = false;
            let mut exec = false;
            let mut ignore_case = false;
            let mut nth = 0usize;
            let mut write_file = None;
            for (offset, f) in flags.char_indices() {
                match f {
                    'g' => global = true,
                    'p' => print = true,
                    'e' => exec = true,
                    'i' | 'I' => ignore_case = true,
                    '1'..='9' => nth = f as usize - '0' as usize,
                    'w' => {
                        let rest = &flags[offset + f.len_utf8()..];
                        let leading = rest.len() - rest.trim_start().len();
                        if rest.trim_start().is_empty() {
                            return Err(expr_error(origin, flags_pos + offset + leading, MISSING_FILENAME));
                        }
                        // The filename is the rest of the script part: only
                        // leading blanks are stripped, trailing blanks belong
                        // to the name.
                        write_file = Some(rest.trim_start().to_string());
                        break;
                    }
                    _ => {}
                }
            }
            let pattern = if ignore_case { case_insensitive_pattern(pat) } else { pat.to_string() };
            let re = Regex::compile_strict(&pattern, mode).map_err(|e| {
                // GNU points at the closing delimiter of the `s` command.
                expr_error(origin, flags_pos.saturating_sub(1), &e.message)
            })?;
            Command::Substitute {
                re,
                repl: repl.to_string(),
                global,
                print,
                exec,
                write_file,
                nth,
                reuse_last: pat.is_empty(),
            }
        }
        b'd' => Command::Delete,
        b'D' => Command::DeleteFirst,
        b'p' => Command::Print,
        b'P' => Command::PrintFirst,
        b'a' => Command::Append(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'i' => Command::Insert(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'c' => Command::Change(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'e' => Command::Execute(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b'r' => Command::ReadFile(rest.trim_start().to_string()),
        b'w' => Command::WriteFile(parse_write_filename(origin, pos, rest)?),
        b'W' => Command::WriteFirst(parse_write_filename(origin, pos, rest)?),
        b'y' => {
            if rest.len() < 3 {
                return Err("missing y source".to_string());
            }
            let delim = rest.as_bytes()[0];
            let body = &rest[1..];
            let Some(aend) = find_delim_plain(body.as_bytes(), 0, delim) else {
                return Err("unterminated y source".to_string());
            };
            let src = &body[..aend];
            let after = &body[aend + 1..];
            let Some(bend) = find_delim_plain(after.as_bytes(), 0, delim) else {
                return Err("unterminated y dest".to_string());
            };
            let dst = &after[..bend];
            let src = unescape_translation(src);
            let dst = unescape_translation(dst);
            if src.len() != dst.len() {
                // GNU points at the closing delimiter of the `y` command.
                return Err(format!("\u{1}Y_LEN:{}", origin + pos + aend + bend + 4));
            }
            Command::Transliterate(src, dst)
        }
        b'z' if rest.trim().is_empty() => Command::Clear,
        b'=' => Command::Number,
        b'q' => {
            let code = rest.trim().parse().unwrap_or(0);
            Command::Quit(code)
        }
        b'Q' => {
            let code = rest.trim().parse().unwrap_or(0);
            Command::QuitQuiet(code)
        }
        b'n' => Command::Next,
        b'N' => Command::NextLine,
        b'h' => Command::Hold(false),
        b'H' => Command::Hold(true),
        b'g' => Command::Get(false),
        b'G' => Command::Get(true),
        b'x' => Command::Exchange,
        b'F' => Command::File,
        b'l' => Command::List,
        b'b' => Command::Branch(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b't' => Command::BranchIf(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b'T' => Command::BranchUnless(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b':' => Command::Label(rest.trim().to_string()),
        b'{' if rest.trim().is_empty() => Command::GroupStart(0),
        b'}' if rest.trim().is_empty() => Command::GroupEnd,
        _ => return Err(format!("unknown command: '{first}'")),
    };
    Ok(make_instruction(
        Range { start: start_addr, end: end_addr },
        negated,
        command,
    ))
}

fn parse_script(script: &str, mode: Mode, expr_index: usize) -> Result<Vec<Instruction>, String> {
    const Y_LEN_PREFIX: &str = "\u{1}Y_LEN:";
    let mut out: Vec<Instruction> = Vec::new();
    let mut groups: Vec<usize> = Vec::new();
    for (part, origin) in split_script(script) {
        if part.is_empty() {
            continue;
        }
        let mut inst = match parse_instruction(&part, mode, origin) {
            Ok(inst) => inst,
            Err(e) if e.starts_with(Y_LEN_PREFIX) => {
                return Err(format!("{Y_LEN_PREFIX}{expr_index}:{}", &e[Y_LEN_PREFIX.len()..]));
            }
            Err(e) if e.starts_with(EXPR_ERR_PREFIX) => {
                return Err(format!("{EXPR_ERR_PREFIX}{expr_index}:{}", &e[EXPR_ERR_PREFIX.len()..]));
            }
            Err(e) => return Err(e),
        };
        match &mut inst.cmd {
            Command::GroupStart(_) => groups.push(out.len()),
            Command::GroupEnd => {
                let Some(open) = groups.pop() else {
                    return Err("unexpected '}'".to_string());
                };
                let end = out.len();
                if let Command::GroupStart(target) = &mut out[open].cmd {
                    *target = end;
                }
            }
            _ => {}
        }
        out.push(inst);
    }
    if !groups.is_empty() {
        return Err("unmatched '{'".to_string());
    }
    Ok(out)
}

/// Range and negation state must be reset when input files are treated as
/// separate streams.
fn reset_address_state(instructions: &mut [Instruction]) {
    for inst in instructions {
        inst.active = false;
        inst.range_start_line = None;
    }
}

fn address_matches(
    addr: &Address,
    line: usize,
    text: &str,
    last: usize,
    last_re: &Option<Regex>,
) -> Result<bool, String> {
    Ok(match addr {
        Address::Line(n) => line == *n,
        // The virtual line before the first input line is handled explicitly
        // by the range logic in `run_script`.
        Address::Zero => false,
        Address::Last => line == last,
        Address::Regex(re) => re.is_match(text),
        Address::Reuse => {
            let Some(re) = last_re else {
                return Err("no previous regular expression".to_string());
            };
            re.is_match(text)
        }
        // `N~M` starts at N and then advances by M.  `0~M` selects every
        // multiple of M.
        Address::Step(first, step) => {
            if *step == 0 {
                line == *first
            } else if *first == 0 {
                line.is_multiple_of(*step)
            } else {
                line >= *first && (line - first).is_multiple_of(*step)
            }
        }
        // Relative/step-to addresses are only meaningful as range ends.
        Address::Relative(_) | Address::StepTo(_) => false,
    })
}

fn range_end_matches(
    addr: &Address,
    line: usize,
    text: &str,
    last: usize,
    start_line: Option<usize>,
    last_re: &Option<Regex>,
) -> Result<bool, String> {
    match addr {
        Address::Relative(n) => Ok(start_line.is_some_and(|start| line == start + n)),
        Address::StepTo(0) => Ok(start_line.is_some_and(|start| line == start)),
        Address::StepTo(step) => Ok(start_line.is_some_and(|start| line > start && line.is_multiple_of(*step))),
        _ => address_matches(addr, line, text, last, last_re),
    }
}

struct SedState {
    pattern: String,
    hold: String,
    line: usize,
    /// Most recent regular expression, used by an empty `s//` pattern.
    last_re: Option<Regex>,
    substituted: bool,
    quit: bool,
    exit_code: usize,
    auto_print: bool,
    /// Set by `D` when the script must restart on the current pattern space.
    restart: bool,
    appended: Vec<String>,
    /// Files opened by `r` commands; contents are appended at end of cycle.
    read_files: Vec<String>,
    /// Files appended to by `w`/`W` commands across the run.
    write_files: HashMap<String, File>,
}

/// Output sink shared by the script engine.  When stdout is the target it
/// wraps a buffered writer and flushes after every emitted record, so a
/// reader on a pipe sees output immediately (including scripts that loop
/// forever, such as `sed -n ':a;p;ba'`).  For `-i` the sink wraps the Vec that
/// becomes the edited file.  A write error latches the sink: callers stop
/// processing on error, which makes a closed pipe terminate quietly instead
/// of spinning on writes that can never succeed.
struct OutputSink<W: Write> {
    inner: W,
    /// With `-z` a missing final NUL in the input must not gain one on output.
    /// Hold each NUL delimiter until the next write; the last one is dropped
    /// by `finish`.
    hold_nul: bool,
    pending_nul: bool,
    /// Input-record number that produced the held NUL. `Q` on the last
    /// record must still flush a delimiter belonging to an earlier record.
    cycle: usize,
    pending_cycle: usize,
    /// Set when an explicit command (`q`/`c`) finalized the output; a final
    /// NUL is then meaningful even for an unterminated -z input record.
    finalized: bool,
    broken: bool,
}

impl<W: Write> OutputSink<W> {
    fn new(inner: W, hold_nul: bool) -> Self {
        Self { inner, hold_nul, pending_nul: false, cycle: 0, pending_cycle: 0, finalized: false, broken: false }
    }

    fn begin_cycle(&mut self) {
        self.cycle += 1;
    }

    fn pending_nul_from_earlier_cycle(&self) -> bool {
        self.pending_nul && self.pending_cycle < self.cycle
    }

    fn line(&mut self, text: &str, delim: u8) -> io::Result<()> {
        self.write_pending()?;
        self.write_bytes(text.as_bytes())?;
        if delim == 0 && self.hold_nul {
            self.pending_nul = true;
            self.pending_cycle = self.cycle;
        } else {
            self.write_bytes(&[delim])?;
        }
        self.inner.flush()
    }

    /// Emit a line with its delimiter unconditionally. GNU sed's `l` command
    /// always terminates its listing with the line delimiter, even under -z
    /// when the input record itself had no trailing NUL.
    fn forced_line(&mut self, text: &str, delim: u8) -> io::Result<()> {
        self.write_pending()?;
        self.write_bytes(text.as_bytes())?;
        self.write_bytes(&[delim])?;
        self.inner.flush()
    }

    /// Emit the text of an `a` command. Under -z GNU sed terminates appended
    /// text with the newline from the script line, not with the NUL record
    /// delimiter.
    fn appended_text(&mut self, text: &str) -> io::Result<()> {
        self.write_pending()?;
        self.write_bytes(text.as_bytes())?;
        self.write_bytes(b"\n")?;
        self.inner.flush()
    }

    fn raw(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write_pending()?;
        // Match the old whole-output buffer: a trailing NUL is dropped when
        // the input has no final NUL, no matter which command produced it.
        let (body, trailing_nul) = if self.hold_nul && bytes.last() == Some(&0) {
            (&bytes[..bytes.len() - 1], true)
        } else {
            (bytes, false)
        };
        self.write_bytes(body)?;
        if trailing_nul {
            self.pending_nul = true;
            self.pending_cycle = self.cycle;
        }
        self.inner.flush()
    }

    fn write_pending(&mut self) -> io::Result<()> {
        if self.pending_nul {
            self.pending_nul = false;
            self.write_bytes(&[0])?;
        }
        Ok(())
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.broken {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe"));
        }
        if let Err(e) = self.inner.write_all(bytes) {
            self.broken = true;
            return Err(e);
        }
        Ok(())
    }

    /// `q` finalizes the output: a held delimiter from the last record is
    /// written out instead of being dropped at end of input.
    fn finalize(&mut self) -> io::Result<()> {
        self.finalized = true;
        self.write_pending()?;
        self.inner.flush()
    }

    fn finish(&mut self) -> io::Result<()> {
        self.pending_nul = false;
        if self.broken {
            return Ok(());
        }
        self.inner.flush()
    }
}

fn flush_reads<W: Write>(out: &mut OutputSink<W>, state: &mut SedState, delim: u8) -> io::Result<()> {
    for path in state.read_files.drain(..) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            let mut lines = split_lines(&content, delim);
            if content.is_empty() {
                continue;
            }
            for line in lines.drain(..) {
                write_line(out, &line, delim)?;
            }
        }
    }
    Ok(())
}

fn flush_cycle_end<W: Write>(out: &mut OutputSink<W>, state: &mut SedState, delim: u8) -> io::Result<()> {
    for line in state.appended.drain(..) {
        out.appended_text(&line)?;
    }
    flush_reads(out, state, delim)
}

fn open_write_file<'a>(state: &'a mut SedState, path: &str) -> io::Result<&'a mut File> {
    if !state.write_files.contains_key(path) {
        let f = File::create(path)?;
        state.write_files.insert(path.to_string(), f);
    }
    Ok(state.write_files.get_mut(path).unwrap())
}

fn run_script<W: Write>(
    instructions: &mut [Instruction],
    lines: &[String],
    last: usize,
    idx: &mut usize,
    delim: u8,
    quiet: bool,
    filename: Option<&str>,
    out: &mut OutputSink<W>,
    state: &mut SedState,
) -> io::Result<()> {
    let mut pc = 0usize;
    while pc < instructions.len() && !state.quit {
        let inst = &mut instructions[pc];
        // Set when the current line is the last one selected by a two-address
        // range; `c text` uses this to emit its text only once per range.
        let mut range_final = false;
        let addr_hit = match (&inst.range.start, &inst.range.end) {
            (None, _) => true,
            (Some(start), None) => {
                match address_matches(start, state.line, &state.pattern, last, &state.last_re) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("sed: {e}");
                        state.exit_code = 1;
                        state.quit = true;
                        return Ok(());
                    }
                }
            }
            (Some(start), Some(end)) => {
                if inst.active {
                    let end_hit = match range_end_matches(
                        end,
                        state.line,
                        &state.pattern,
                        last,
                        inst.range_start_line,
                        &state.last_re,
                    ) {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("sed: {e}");
                            state.exit_code = 1;
                            state.quit = true;
                            return Ok(());
                        }
                    };
                    if end_hit {
                        inst.active = false;
                        inst.range_start_line = None;
                    }
                    range_final = end_hit;
                    true
                } else {
                    let zero_start = matches!(start, Address::Zero);
                    let start_hit = (zero_start && state.line == 1)
                        || match address_matches(start, state.line, &state.pattern, last, &state.last_re) {
                            Ok(v) => v,
                            Err(e) => {
                                eprintln!("sed: {e}");
                                state.exit_code = 1;
                                state.quit = true;
                                return Ok(());
                            }
                        };
                    if start_hit {
                        inst.range_start_line = Some(if zero_start {
                            state.line.saturating_sub(1)
                        } else {
                            state.line
                        });
                        // GNU does not test the end address on the line that
                        // starts a range. `0,/re/` starts at a virtual line 0,
                        // so its end is tested against the real first line.
                        // `+0` and `~0` select just the start line, as does a
                        // numeric end that is not ahead of the start.
                        let end_hit = if zero_start {
                            match range_end_matches(
                                end,
                                state.line,
                                &state.pattern,
                                last,
                                inst.range_start_line,
                                &state.last_re,
                            ) {
                                Ok(v) => v,
                                Err(e) => {
                                    eprintln!("sed: {e}");
                                    state.exit_code = 1;
                                    state.quit = true;
                                    return Ok(());
                                }
                            }
                        } else {
                            match end {
                                Address::StepTo(0) | Address::Relative(0) => true,
                                Address::Line(n) if *n <= state.line => true,
                                _ => false,
                            }
                        };
                        if end_hit {
                            inst.active = false;
                            inst.range_start_line = None;
                        } else {
                            inst.active = true;
                        }
                        range_final = end_hit;
                        // The line that starts the range is always selected.
                        true
                    } else {
                        false
                    }
                }
            }
        };
        let run = if inst.negated { !addr_hit } else { addr_hit };
        if !run {
            // An unselected brace group skips its body and its closing `}`.
            if let Command::GroupStart(end) = &inst.cmd {
                pc = end + 1;
                continue;
            }
        }
        if run {
            match inst.cmd.clone() {
                Command::Substitute { re, repl, global, print, exec, write_file, nth, reuse_last } => {
                    let re = if reuse_last {
                        state.last_re.clone().unwrap_or(re)
                    } else {
                        re
                    };
                    state.last_re = Some(re.clone());
                    let text = state.pattern.clone();
                    let mut result = String::new();
                    let mut from = 0usize;
                    let mut count = 0usize;
                    let mut any = false;
                    while from <= text.len() {
                        let Some(caps) = re.find_at(&text, from) else { break };
                        let ranges = char_ranges_to_bytes(&text, &caps);
                        let Some(Some((a, b))) = ranges.first().copied() else { break };
                        if nth > 0 && count + 1 != nth {
                            result.push_str(&text[from..b]);
                            from = b;
                            count += 1;
                            continue;
                        }
                        result.push_str(&text[from..a]);
                        result.push_str(&parse_replacement(&repl, &re, &text, (a, b)));
                        from = b;
                        count += 1;
                        any = true;
                        if !global || (b == a && from >= text.len()) {
                            break;
                        }
                        if b == a {
                            if from < text.len() {
                                let ch = text[from..].chars().next().unwrap();
                                result.push(ch);
                                from += ch.len_utf8();
                            } else {
                                break;
                            }
                        }
                    }
                    if any {
                        result.push_str(&text[from.min(text.len())..]);
                        state.pattern = result;
                        state.substituted = true;
                        if let Some(path) = write_file {
                            let pattern = state.pattern.clone();
                            let f = open_write_file(state, &path)?;
                            f.write_all(pattern.as_bytes())?;
                            f.write_all(&[delim])?;
                        }
                        if exec {
                            // GNU builds the command from the fully
                            // substituted pattern space, then replaces that
                            // whole pattern space with the command's stdout
                            // (minus one trailing newline).
                            let cmd = state.pattern.clone();
                            match run_shell(&cmd) {
                                Ok(output) => {
                                    if !output.stderr.is_empty() {
                                        io::stderr().write_all(&output.stderr).ok();
                                    }
                                    let mut stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                                    if stdout.ends_with('\n') {
                                        stdout.pop();
                                    }
                                    state.pattern = stdout;
                                }
                                Err(e) => {
                                    eprintln!("sed: {e}");
                                    state.exit_code = 1;
                                }
                            }
                        }
                        if print {
                            write_line(out, &state.pattern, delim)?;
                        }
                    }
                }
                Command::Delete => {
                    flush_cycle_end(out, state, delim)?;
                    state.auto_print = false;
                    return Ok(());
                }
                Command::DeleteFirst => {
                    if let Some(newline) = state.pattern.find('\n') {
                        // Keep the remainder and start the script over on it,
                        // without reading a new input line (GNU `D`).
                        state.pattern = state.pattern[newline + 1..].to_string();
                        state.restart = true;
                        state.auto_print = false;
                        return Ok(());
                    }
                    // With no embedded newline, `D` behaves just like `d`.
                    flush_cycle_end(out, state, delim)?;
                    state.auto_print = false;
                    return Ok(());
                }
                Command::Print => write_line(out, &state.pattern, delim)?,
                Command::PrintFirst => {
                    let end = state.pattern.find('\n').unwrap_or(state.pattern.len());
                    write_line(out, &state.pattern[..end], delim)?;
                }
                Command::Number => write_line(out, &state.line.to_string(), delim)?,
                Command::Append(s) => state.appended.push(s),
                Command::Insert(s) => write_line(out, &s, delim)?,
                Command::Change(s) => {
                    // With two addresses the text belongs to the whole range:
                    // emit it only on the range's final line. A negated `c`
                    // still applies to each selected line individually.
                    let defer = !inst.negated && inst.range.end.is_some() && !range_final;
                    if !defer {
                        write_line(out, &s, delim)?;
                    }
                    flush_cycle_end(out, state, delim)?;
                    // `c` emits a complete output line, so a delimiter held
                    // for an unterminated -z record is written out.
                    out.finalize()?;
                    state.auto_print = false;
                    return Ok(());
                }
                Command::ReadFile(path) => state.read_files.push(path),
                Command::WriteFile(path) => {
                    let pattern = state.pattern.clone();
                    let f = open_write_file(state, &path)?;
                    f.write_all(pattern.as_bytes())?;
                    f.write_all(&[delim])?;
                }
                Command::WriteFirst(path) => {
                    let end = state.pattern.find('\n').unwrap_or(state.pattern.len());
                    let piece = state.pattern[..end].to_string();
                    let f = open_write_file(state, &path)?;
                    f.write_all(piece.as_bytes())?;
                    f.write_all(&[delim])?;
                }
                Command::Transliterate(src, dst) => {
                    state.pattern = state
                        .pattern
                        .chars()
                        .map(|c| src.iter().position(|&s| s == c).map(|i| dst.get(i).copied().unwrap_or(c)).unwrap_or(c))
                        .collect();
                }
                Command::Clear => state.pattern.clear(),
                Command::Execute(command) => {
                    let from_pattern = command.is_none();
                    let cmd = command.unwrap_or_else(|| state.pattern.clone());
                    match run_shell(&cmd) {
                        Ok(output) => {
                            if !output.stderr.is_empty() {
                                io::stderr().write_all(&output.stderr).ok();
                            }
                            if from_pattern {
                                // Bare `e` replaces the pattern space with the
                                // command's stdout (minus one trailing newline).
                                let mut stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                                if stdout.ends_with('\n') {
                                    stdout.pop();
                                }
                                state.pattern = stdout;
                            } else {
                                // `e COMMAND` prints the output where it is
                                // issued; normal processing then continues.
                                out.raw(&output.stdout)?;
                            }
                        }
                        Err(e) => {
                            eprintln!("sed: {e}");
                            state.exit_code = 1;
                        }
                    }
                }
                Command::Quit(code) => {
                    state.exit_code = code;
                    if !quiet && state.auto_print {
                        write_line(out, &state.pattern, delim)?;
                    }
                    flush_cycle_end(out, state, delim)?;
                    // Unlike a plain end of input, `q` writes the delimiter
                    // held for a final record that lacked one under -z.
                    out.finalize()?;
                    state.auto_print = false;
                    state.quit = true;
                }
                Command::QuitQuiet(code) => {
                    state.exit_code = code;
                    flush_cycle_end(out, state, delim)?;
                    // A held delimiter is dropped only when it belongs to
                    // the final record itself. Stopping early, or stopping
                    // on the last record with an earlier delimiter still
                    // pending, writes that delimiter out.
                    if state.line < last || out.pending_nul_from_earlier_cycle() {
                        out.finalize()?;
                    }
                    state.auto_print = false;
                    state.quit = true;
                }
                Command::Next => {
                    if !quiet {
                        write_line(out, &state.pattern, delim)?;
                    }
                    flush_cycle_end(out, state, delim)?;
                    if *idx + 1 >= lines.len() {
                        // End of the current file: stop this cycle, but keep
                        // processing any remaining input files.
                        state.auto_print = false;
                        return Ok(());
                    }
                    *idx += 1;
                    state.line += 1;
                    out.begin_cycle();
                    state.pattern = lines[*idx].clone();
                    state.substituted = false;
                }
                Command::NextLine => {
                    if *idx + 1 >= lines.len() {
                        // No more input in this file: end the script for this
                        // cycle (and print normally unless -n is in effect).
                        if !quiet {
                            write_line(out, &state.pattern, delim)?;
                        }
                        state.auto_print = false;
                        return Ok(());
                    }
                    *idx += 1;
                    state.line += 1;
                    out.begin_cycle();
                    let next = lines[*idx].clone();
                    // `N` joins records with the active line delimiter; with
                    // -z that is NUL, not the newline from a script text.
                    state.pattern.push(delim as char);
                    state.pattern.push_str(&next);
                    // Reading a new line resets the substitution flag.
                    state.substituted = false;
                }
                Command::Hold(append) => {
                    if append {
                        state.hold.push('\n');
                        state.hold.push_str(&state.pattern);
                    } else {
                        state.hold = state.pattern.clone();
                    }
                }
                Command::Get(append) => {
                    if append {
                        state.pattern.push('\n');
                        state.pattern.push_str(&state.hold);
                    } else {
                        state.pattern = state.hold.clone();
                    }
                }
                Command::Exchange => {
                    std::mem::swap(&mut state.pattern, &mut state.hold);
                }
                Command::File => write_line(out, filename.unwrap_or("-"), delim)?,
                Command::List => write_listing(out, &state.pattern, delim)?,
                Command::Branch(label) => {
                    if let Some(label) = label {
                        if let Some(target) = instructions.iter().position(|i| matches!(&i.cmd, Command::Label(l) if l == &label)) {
                            pc = target;
                            continue;
                        }
                    } else {
                        pc = instructions.len();
                        continue;
                    }
                }
                Command::BranchIf(label) => {
                    let taken = state.substituted;
                    // Every `t` execution clears the flag, whether or not
                    // the branch is actually taken.
                    state.substituted = false;
                    if taken {
                        if let Some(label) = label {
                            if let Some(target) = instructions.iter().position(|i| matches!(&i.cmd, Command::Label(l) if l == &label)) {
                                pc = target;
                                continue;
                            }
                        } else {
                            pc = instructions.len();
                            continue;
                        }
                    }
                }
                Command::BranchUnless(label) => {
                    let taken = !state.substituted;
                    // Like `t`, every `T` execution clears the substitution
                    // flag, whether or not the branch is taken.
                    state.substituted = false;
                    if taken {
                        if let Some(label) = label {
                            if let Some(target) = instructions.iter().position(|i| matches!(&i.cmd, Command::Label(l) if l == &label)) {
                                pc = target;
                                continue;
                            }
                        } else {
                            pc = instructions.len();
                            continue;
                        }
                    }
                }
                Command::Label(_) | Command::GroupStart(_) | Command::GroupEnd => {}
            }
        }
        pc += 1;
    }
    Ok(())
}

/// Print the pattern space in the form used by GNU sed's `l` command:
/// control and non-printable characters are escaped and each resulting line
/// ends with `$`.  Lines are wrapped at 70 columns with a `\` continuation.
fn write_listing<W: Write>(out: &mut OutputSink<W>, text: &str, delim: u8) -> io::Result<()> {
    const WIDTH: usize = 70;
    let mut chunk = String::new();
    let mut column = 0usize;
    for &b in text.as_bytes() {
        let repr = match b {
            b'\\' => "\\\\".to_string(),
            b'\n' => "\\n".to_string(),
            b'\t' => "\\t".to_string(),
            b'\r' => "\\r".to_string(),
            0x07 => "\\a".to_string(),
            0x08 => "\\b".to_string(),
            0x0c => "\\f".to_string(),
            0x0b => "\\v".to_string(),
            0x20..=0x7e => (b as char).to_string(),
            other => format!("\\{:03o}", other),
        };
        // The escape sequence is kept intact on a single output line.
        if column + repr.len() >= WIDTH {
            chunk.push('\\');
            out.forced_line(&chunk, delim)?;
            chunk.clear();
            column = 0;
        }
        chunk.push_str(&repr);
        column += repr.len();
    }
    chunk.push('$');
    out.forced_line(&chunk, delim)
}

fn write_line<W: Write>(out: &mut OutputSink<W>, text: &str, delim: u8) -> io::Result<()> {
    out.line(text, delim)
}

fn split_lines(input: &str, delim: u8) -> Vec<String> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = input.split(delim as char).map(|s| s.to_string()).collect();
    if input.ends_with(delim as char) && lines.last().is_some_and(|s| s.is_empty()) {
        lines.pop();
    }
    lines
}

fn new_state() -> SedState {
    SedState {
        pattern: String::new(),
        hold: String::new(),
        line: 0,
        last_re: None,
        substituted: false,
        quit: false,
        exit_code: 0,
        auto_print: true,
        restart: false,
        appended: Vec::new(),
        read_files: Vec::new(),
        write_files: HashMap::new(),
    }
}

/// GNU sed reports the strerror text without Rust's ` (os error N)` suffix.
fn io_error_text(err: &io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(i) if text.ends_with(')') => text[..i].to_string(),
        _ => text,
    }
}

/// Compile-time open of every `w`/`W`/`s///w` target. The file is truncated
/// even when no line selects it, and all commands naming the same path share
/// one handle. This must happen before any input file is read.
fn preopen_write_files(
    instructions: &[Instruction],
) -> Result<HashMap<String, File>, (String, io::Error)> {
    let mut files = HashMap::new();
    for inst in instructions {
        let path = match &inst.cmd {
            Command::WriteFile(path) | Command::WriteFirst(path) => Some(path),
            Command::Substitute { write_file: Some(path), .. } => Some(path),
            _ => None,
        };
        if let Some(path) = path {
            if !files.contains_key(path) {
                let file = File::create(path).map_err(|e| (path.clone(), e))?;
                files.insert(path.clone(), file);
            }
        }
    }
    Ok(files)
}

fn process<W: Write>(
    instructions: &mut [Instruction],
    lines: &[String],
    last: usize,
    base: usize,
    delim: u8,
    quiet: bool,
    filename: Option<&str>,
    out: &mut OutputSink<W>,
    state: &mut SedState,
) -> io::Result<()> {
    let mut idx = 0usize;
    while idx < lines.len() {
        if !state.restart {
            out.begin_cycle();
            state.pattern = lines[idx].clone();
            state.line = base + idx + 1;
            state.substituted = false;
        }
        state.restart = false;
        state.auto_print = true;
        run_script(instructions, lines, last, &mut idx, delim, quiet, filename, out, state)?;
        if state.quit {
            break;
        }
        if state.restart {
            // `D` already removed the first line of the pattern space: do
            // not print it or advance to the next input line.
            continue;
        }
        if !quiet && state.auto_print {
            write_line(out, &state.pattern, delim)?;
        }
        flush_cycle_end(out, state, delim)?;
        idx += 1;
    }
    Ok(())
}

fn main() {
    let opts = parse_args();
    let mode = if opts.extended { Mode::Ere } else { Mode::Bre };
    let mut instructions = Vec::new();
    for (expr_index, script) in opts.scripts.iter().enumerate() {
        match parse_script(script, mode, expr_index + 1) {
            Ok(mut ins) => instructions.append(&mut ins),
            Err(e) => {
                const Y_LEN_PREFIX: &str = "\u{1}Y_LEN:";
                if let Some(rest) = e.strip_prefix(Y_LEN_PREFIX) {
                    let mut fields = rest.splitn(2, ':');
                    let expr = fields.next().unwrap_or("1");
                    let pos = fields.next().unwrap_or("0");
                    eprintln!(
                        "sed: -e expression #{expr}, char {pos}: 'y' command strings have different lengths"
                    );
                    std::process::exit(1);
                }
                if let Some(rest) = e.strip_prefix(EXPR_ERR_PREFIX) {
                    let mut fields = rest.splitn(2, ':');
                    let expr = fields.next().unwrap_or("1");
                    let msg = fields.next().unwrap_or("");
                    eprintln!("sed: -e expression #{expr}, {msg}");
                    std::process::exit(1);
                }
                usage(&e);
            }
        }
    }
    // Open and truncate w/W/s///w targets while compiling the script, before
    // any input file is touched. An open failure is fatal with status 4.
    let write_files = match preopen_write_files(&instructions) {
        Ok(files) => files,
        Err((path, err)) => {
            eprintln!("sed: couldn't open file {path}: {}", io_error_text(&err));
            std::process::exit(4);
        }
    };
    let delim = if opts.null_data { 0 } else { b'\n' };
    // GNU sed treats multiple files as one stream unless -s is given. -i
    // implies -s.
    let separate = opts.separate || opts.inplace.is_some();

    if opts.inplace.is_some() && opts.files.is_empty() {
        eprintln!("sed: no input files");
        std::process::exit(4);
    }

    let mut inputs: Vec<(Option<String>, String)> = Vec::new();
    if opts.files.is_empty() {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input).ok();
        inputs.push((None, input));
    } else {
        for path in &opts.files {
            let input = match fs_read(path) {
                Ok(s) => s,
                Err(e) => {
                    if opts.inplace.is_some() {
                        eprintln!("sed: can't read {}: {}", path.display(), io_err_msg(&e));
                        std::process::exit(2);
                    }
                    eprintln!("sed: couldn't read {}: {}", path.display(), e);
                    std::process::exit(1);
                }
            };
            inputs.push((Some(path.to_string_lossy().into_owned()), input));
        }
    }
    let file_lines: Vec<Vec<String>> = inputs
        .iter()
        .map(|(_, input)| split_lines(input, delim))
        .collect();
    let total_lines: usize = file_lines.iter().map(Vec::len).sum();

    // Stream stdout a record at a time.  `-i` keeps its own Vec so the
    // edited contents can be written back to the file as before.
    let hold_nul = delim == 0
        && !inputs.last().is_some_and(|(_, input)| input.ends_with('\0'));
    let stdout = io::stdout();
    let mut out = OutputSink::new(io::BufWriter::new(stdout.lock()), hold_nul);
    let mut state = new_state();
    state.write_files = write_files;
    let mut base = 0usize;
    for ((name, input), lines) in inputs.iter().zip(file_lines.iter()) {
        if state.quit {
            break;
        }
        if separate {
            // The write-file handles belong to the whole invocation, not to
            // one input file: keep them across the per-file state reset.
            let write_files = std::mem::take(&mut state.write_files);
            state = new_state();
            state.write_files = write_files;
            reset_address_state(&mut instructions);
        }
        let last = if separate { lines.len() } else { total_lines };
        let stream_base = if separate { 0 } else { base };
        if let Some(suffix) = &opts.inplace {
            let mut edited = Vec::new();
            let finalized;
            {
                let mut sink = OutputSink::new(&mut edited, false);
                process(
                    &mut instructions,
                    lines,
                    last,
                    stream_base,
                    delim,
                    opts.quiet,
                    name.as_deref(),
                    &mut sink,
                    &mut state,
                )
                .ok();
                finalized = sink.finalized;
            }
            if delim == 0 && !input.ends_with('\0') && edited.last() == Some(&0) && !finalized {
                edited.pop();
            }
            let original = PathBuf::from(name.as_deref().unwrap_or("-"));
            if let Err(e) = write_in_place(&original, &edited, suffix.as_ref()) {
                eprintln!("sed: cannot rename {}: {}", original.display(), io_err_msg(&e));
            }
        } else {
            // A write error (notably a closed pipe) latches the sink; stop
            // processing further input instead of spinning on failed writes.
            if process(
                &mut instructions,
                lines,
                last,
                stream_base,
                delim,
                opts.quiet,
                name.as_deref(),
                &mut out,
                &mut state,
            )
            .is_err()
            {
                break;
            }
        }
        base += lines.len();
    }
    let _ = out.finish();
    if state.exit_code != 0 {
        std::process::exit(state.exit_code as i32);
    }
}
