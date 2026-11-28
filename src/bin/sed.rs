use sfc::regex::{char_ranges_to_bytes, Mode, Regex};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

const VERSION: &str = "sed (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: sed [OPTION]... {script} [input-file]...\n\
  -n, --quiet, --silent     suppress automatic printing of pattern space\n\
  -e script, --expression=script\n\
                            add the script to the commands to be executed\n\
  -f file, --file=file      add script file contents to the commands\n\
  -i[SUFFIX], --in-place[=SUFFIX]\n\
                            edit files in place\n\
  -E, -r, --regexp-extended use extended regular expressions\n\
  -z, --null-data           separate lines by NUL bytes\n\
      --help                display this help and exit\n\
      --version             output version information and exit\n";

#[derive(Clone)]
enum Address {
    Line(usize),
    Last,
    Regex(Regex),
    Step(usize, usize),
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
        nth: usize,
    },
    Delete,
    Print,
    Append(String),
    Insert(String),
    Change(String),
    Transliterate(Vec<char>, Vec<char>),
    Number,
    Quit,
    Next,
    NextLine,
    Hold(bool),
    Get(bool),
    Exchange,
    Branch(Option<String>),
    BranchIf(Option<String>),
    Label(String),
}

#[derive(Clone)]
struct Instruction {
    range: Range,
    negated: bool,
    cmd: Command,
    active: bool,
}

struct Options {
    quiet: bool,
    scripts: Vec<String>,
    script_files: Vec<PathBuf>,
    inplace: Option<Option<String>>,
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
            println!("{HELP}");
            std::process::exit(0);
        }
        if a == "--version" {
            println!("{VERSION}");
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
            "-i" | "--in-place" => o.inplace = Some(None),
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

fn split_script(script: &str) -> Vec<String> {
    let bytes = script.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' | b';' => {
                let part = &script[start..i];
                if !part.trim().is_empty() {
                    out.push(part.trim().to_string());
                }
                start = i + 1;
                i += 1;
            }
            b'/' => {
                // Skip over /regex/ so semicolons inside are not separators.
                if let Some(end) = find_delim(bytes, i + 1, b'/') {
                    i = end + 1;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    let part = &script[start..];
    if !part.trim().is_empty() {
        out.push(part.trim().to_string());
    }
    out
}

fn parse_address(s: &str, mode: Mode) -> Result<Address, String> {
    let s = s.trim();
    if s == "$" {
        return Ok(Address::Last);
    }
    if let Some((a, b)) = s.split_once('~') {
        let step: usize = a.parse().map_err(|_| "invalid address".to_string())?;
        let first: usize = b.parse().map_err(|_| "invalid address".to_string())?;
        return Ok(Address::Step(step.max(1), first.max(1)));
    }
    if let Ok(n) = s.parse() {
        return Ok(Address::Line(n));
    }
    if s.starts_with('/') && s.ends_with('/') && s.len() >= 2 {
        let pat = &s[1..s.len() - 1];
        let re = Regex::new(pat, mode).map_err(|e| format!("invalid regex: {e}"))?;
        return Ok(Address::Regex(re));
    }
    Err(format!("invalid address '{s}'"))
}

fn parse_replacement(spec: &str, re: &Regex, text: &str, whole: (usize, usize)) -> String {
    let chars: Vec<char> = spec.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut transform: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            i += 1;
            let e = chars[i];
            match e {
                '&' | '\\' => out.push(e),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '1'..='9' => {
                    let caps = re.find_at(text, whole.0).unwrap_or_default();
                    let ranges = char_ranges_to_bytes(text, &caps);
                    if let Some(Some((a, b))) = ranges.get(e as usize - '0' as usize) {
                        let piece = &text[*a..*b];
                        out.push_str(&apply_case(piece, &mut transform));
                    }
                }
                'U' => transform = Some('U'),
                'L' => transform = Some('L'),
                'u' => {
                    let mut it = out.chars();
                    if let Some(last) = it.next_back() {
                        let rest: String = it.collect();
                        out = rest;
                        out.extend(last.to_uppercase());
                    }
                }
                'l' => {
                    let mut it = out.chars();
                    if let Some(last) = it.next_back() {
                        let rest: String = it.collect();
                        out = rest;
                        out.extend(last.to_lowercase());
                    }
                }
                'E' => transform = None,
                other => out.push(other),
            }
        } else if c == '&' {
            out.push_str(&apply_case(&text[whole.0..whole.1], &mut transform));
        } else {
            out.push_str(&apply_case(&c.to_string(), &mut transform));
        }
        i += 1;
    }
    out
}

fn apply_case(s: &str, transform: &mut Option<char>) -> String {
    match transform {
        Some('U') => s.to_uppercase(),
        Some('L') => s.to_lowercase(),
        _ => s.to_string(),
    }
}

fn parse_instruction(raw: &str, mode: Mode) -> Result<Instruction, String> {
    let mut s = raw.trim();
    let mut negated = false;
    while s.starts_with('!') {
        negated = !negated;
        s = s[1..].trim_start();
    }
    let bytes = s.as_bytes();
    let mut pos = 0usize;
    let mut start_addr: Option<Address> = None;
    let mut end_addr: Option<Address> = None;

    if bytes.first() == Some(&b'/') {
        if let Some(end) = find_delim(bytes, 1, b'/') {
            start_addr = Some(parse_address(&s[..=end], mode)?);
            pos = end + 1;
        }
    } else if bytes.first() == Some(&b'$') {
        start_addr = Some(Address::Last);
        pos = 1;
    } else {
        let mut j = 0;
        while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'~') {
            j += 1;
        }
        if j > 0 {
            start_addr = Some(parse_address(&s[..j], mode)?);
            pos = j;
        }
    }
    if bytes.get(pos) == Some(&b',') {
        pos += 1;
        let rest = &s[pos..];
        if rest.starts_with('/') {
            if let Some(end) = find_delim(rest.as_bytes(), 1, b'/') {
                end_addr = Some(parse_address(&rest[..=end], mode)?);
                pos += end + 1;
            }
        } else if rest.starts_with('$') {
            end_addr = Some(Address::Last);
            pos += 1;
        } else {
            let mut j = 0;
            while j < rest.len() && rest.as_bytes()[j].is_ascii_digit() {
                j += 1;
            }
            if j == 0 {
                return Err("expected address after ','".to_string());
            }
            end_addr = Some(parse_address(&rest[..j], mode)?);
            pos += j;
        }
    }
    while bytes.get(pos) == Some(&b';') || bytes.get(pos) == Some(&b' ') {
        pos += 1;
    }
    let cmd = &s[pos..];
    if cmd.is_empty() {
        return Ok(Instruction {
            range: Range { start: start_addr, end: end_addr },
            negated,
            cmd: Command::Label(String::new()),
            active: false,
        });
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
            let re = Regex::new(pat, mode).map_err(|e| format!("invalid regex: {e}"))?;
            let mut global = false;
            let mut print = false;
            let mut nth = 0usize;
            let mut fchars = flags.chars();
            while let Some(f) = fchars.next() {
                match f {
                    'g' => global = true,
                    'p' => print = true,
                    'i' | 'I' => {} // handled by mode at compile time in practice
                    '1'..='9' => nth = f as usize - '0' as usize,
                    _ => {}
                }
            }
            Command::Substitute {
                re,
                repl: repl.to_string(),
                global,
                print,
                nth,
            }
        }
        b'd' => Command::Delete,
        b'p' => Command::Print,
        b'a' => Command::Append(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'i' => Command::Insert(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'c' => Command::Change(unescape_text(rest.trim_start_matches('\\').trim_start())),
        b'y' => {
            if rest.len() < 3 {
                return Err("missing y source".to_string());
            }
            let delim = rest.as_bytes()[0];
            let body = &rest[1..];
            let Some(aend) = find_delim(body.as_bytes(), 0, delim) else {
                return Err("unterminated y source".to_string());
            };
            let src = &body[..aend];
            let after = &body[aend + 1..];
            let Some(bend) = find_delim(after.as_bytes(), 0, delim) else {
                return Err("unterminated y dest".to_string());
            };
            let dst = &after[..bend];
            Command::Transliterate(src.chars().collect(), dst.chars().collect())
        }
        b'=' => Command::Number,
        b'q' => Command::Quit,
        b'n' => Command::Next,
        b'N' => Command::NextLine,
        b'h' => Command::Hold(false),
        b'H' => Command::Hold(true),
        b'g' => Command::Get(false),
        b'G' => Command::Get(true),
        b'x' => Command::Exchange,
        b'b' => Command::Branch(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b't' => Command::BranchIf(if rest.trim().is_empty() { None } else { Some(rest.trim().to_string()) }),
        b':' => Command::Label(rest.trim().to_string()),
        _ => return Err(format!("unknown command: '{first}'")),
    };
    Ok(Instruction {
        range: Range { start: start_addr, end: end_addr },
        negated,
        cmd: command,
        active: false,
    })
}

fn parse_script(script: &str, mode: Mode) -> Result<Vec<Instruction>, String> {
    let mut out = Vec::new();
    for part in split_script(script) {
        if part.is_empty() {
            continue;
        }
        out.push(parse_instruction(&part, mode)?);
    }
    Ok(out)
}

fn address_matches(addr: &Address, line: usize, text: &str, last: usize) -> bool {
    match addr {
        Address::Line(n) => line == *n,
        Address::Last => line == last,
        Address::Regex(re) => re.is_match(text),
        Address::Step(step, first) => line >= *first && (line - first) % step == 0,
    }
}

struct SedState {
    pattern: String,
    hold: String,
    line: usize,
    substituted: bool,
    quit: bool,
    auto_print: bool,
    appended: Vec<String>,
}

fn run_script(
    instructions: &mut [Instruction],
    lines: &[String],
    idx: &mut usize,
    delim: u8,
    quiet: bool,
    out: &mut impl Write,
    state: &mut SedState,
) -> io::Result<()> {
    let mut pc = 0usize;
    while pc < instructions.len() && !state.quit {
        let inst = &mut instructions[pc];
        let addr_hit = match (&inst.range.start, &inst.range.end) {
            (None, _) => true,
            (Some(start), None) => address_matches(start, state.line, &state.pattern, lines.len()),
            (Some(start), Some(end)) => {
                if inst.active {
                    if address_matches(end, state.line, &state.pattern, lines.len()) {
                        inst.active = false;
                    }
                    true
                } else if address_matches(start, state.line, &state.pattern, lines.len()) {
                    if address_matches(end, state.line, &state.pattern, lines.len()) {
                        false
                    } else {
                        inst.active = true;
                        true
                    }
                } else {
                    false
                }
            }
        };
        let run = if inst.negated { !addr_hit } else { addr_hit };
        if run {
            match inst.cmd.clone() {
                Command::Substitute { re, repl, global, print, nth } => {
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
                        if print {
                            write_line(out, &state.pattern, delim)?;
                        }
                    }
                }
                Command::Delete => {
                    for line in state.appended.drain(..) {
                        write_line(out, &line, delim)?;
                    }
                    state.auto_print = false;
                    return Ok(());
                }
                Command::Print => write_line(out, &state.pattern, delim)?,
                Command::Number => write_line(out, &state.line.to_string(), delim)?,
                Command::Append(s) => state.appended.push(s),
                Command::Insert(s) => write_line(out, &s, delim)?,
                Command::Change(s) => {
                    write_line(out, &s, delim)?;
                    for line in state.appended.drain(..) {
                        write_line(out, &line, delim)?;
                    }
                    state.auto_print = false;
                    return Ok(());
                }
                Command::Transliterate(src, dst) => {
                    state.pattern = state
                        .pattern
                        .chars()
                        .map(|c| src.iter().position(|&s| s == c).map(|i| dst.get(i).copied().unwrap_or(c)).unwrap_or(c))
                        .collect();
                }
                Command::Quit => {
                    if !quiet && state.auto_print {
                        write_line(out, &state.pattern, delim)?;
                    }
                    for line in state.appended.drain(..) {
                        write_line(out, &line, delim)?;
                    }
                    state.auto_print = false;
                    state.quit = true;
                }
                Command::Next => {
                    if !quiet {
                        write_line(out, &state.pattern, delim)?;
                    }
                    for line in state.appended.drain(..) {
                        write_line(out, &line, delim)?;
                    }
                    if *idx + 1 >= lines.len() {
                        state.quit = true;
                        return Ok(());
                    }
                    *idx += 1;
                    state.line += 1;
                    state.pattern = lines[*idx].clone();
                    state.substituted = false;
                }
                Command::NextLine => {
                    if *idx + 1 >= lines.len() {
                        if !quiet {
                            write_line(out, &state.pattern, delim)?;
                        }
                        state.quit = true;
                        return Ok(());
                    }
                    *idx += 1;
                    state.line += 1;
                    let next = lines[*idx].clone();
                    state.pattern.push('\n');
                    state.pattern.push_str(&next);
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
                    if state.substituted {
                        state.substituted = false;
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
                Command::Label(_) => {}
            }
        }
        pc += 1;
    }
    Ok(())
}

fn write_line(out: &mut impl Write, text: &str, delim: u8) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.write_all(&[delim])?;
    Ok(())
}

fn process(
    instructions: &mut [Instruction],
    input: &str,
    delim: u8,
    quiet: bool,
    out: &mut impl Write,
) -> io::Result<()> {
    let mut lines: Vec<String> = input
        .split(delim as char)
        .map(|s| s.to_string())
        .collect();
    if input.ends_with(delim as char) && lines.last().is_some_and(|s| s.is_empty()) {
        lines.pop();
    }
    let mut state = SedState {
        pattern: String::new(),
        hold: String::new(),
        line: 0,
        substituted: false,
        quit: false,
        auto_print: true,
        appended: Vec::new(),
    };
    let mut idx = 0usize;
    while idx < lines.len() {
        state.pattern = lines[idx].clone();
        state.line = idx + 1;
        state.substituted = false;
        state.auto_print = true;
        run_script(instructions, &lines, &mut idx, delim, quiet, out, &mut state)?;
        if state.quit {
            break;
        }
        if !quiet && state.auto_print {
            write_line(out, &state.pattern, delim)?;
        }
        for line in state.appended.drain(..) {
            write_line(out, &line, delim)?;
        }
        idx += 1;
    }
    Ok(())
}

fn main() {
    let opts = parse_args();
    let mode = if opts.extended { Mode::Ere } else { Mode::Bre };
    let mut instructions = Vec::new();
    for script in &opts.scripts {
        match parse_script(script, mode) {
            Ok(mut ins) => instructions.append(&mut ins),
            Err(e) => usage(&e),
        }
    }
    let delim = if opts.null_data { 0 } else { b'\n' };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    if opts.files.is_empty() {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input).ok();
        process(&mut instructions, &input, delim, opts.quiet, &mut out).ok();
    } else {
        for path in &opts.files {
            let input = match fs_read(path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("sed: couldn't read {}: {}", path.display(), e);
                    std::process::exit(1);
                }
            };
            if let Some(suffix) = &opts.inplace {
                let mut edited = Vec::new();
                process(&mut instructions, &input, delim, opts.quiet, &mut edited).ok();
                let target = match suffix {
                    None => path.clone(),
                    Some(s) => {
                        let mut p = path.clone();
                        let mut name = p.file_name().unwrap().to_string_lossy().into_owned();
                        name.push_str(s);
                        p.set_file_name(name);
                        p
                    }
                };
                if let Err(e) = std::fs::write(&target, &edited) {
                    eprintln!("sed: couldn't write {}: {}", target.display(), e);
                }
            } else {
                process(&mut instructions, &input, delim, opts.quiet, &mut out).ok();
            }
        }
    }
}
