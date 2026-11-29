use crate::sfsh::ast::Command as AstCommand;
use crate::sfsh::builtin::{init_shell_pid, run_builtin};
use crate::sfsh::exec::{
    execute_script, run_exit_trap_once, run_pending_traps, shell_exit, ExecResult,
};
use crate::sfsh::job::JobTable;
use crate::sfsh::signal::{drain_signal_pipe, setup_signals};
use crate::sfsh::vars::ShellVars;
use rustyline::completion::FilenameCompleter;
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::{CompletionType, Config, Editor, Helper};
use std::borrow::Cow;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static SIGHUP_RECEIVED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sighup(_sig: libc::c_int) {
    SIGHUP_RECEIVED.store(true, Ordering::SeqCst);
}

fn exit_shell(
    code: i32,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> ! {
    run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
    shell_exit(code)
}

struct SFHelper {
    completer: FilenameCompleter,
    commands: Vec<String>,
    aliases: HashMap<String, String>,
    heredoc_delimiter: std::cell::RefCell<Option<String>>,
    last_highlight: std::cell::RefCell<Option<(String, Option<(usize, usize)>)>>,
}

impl rustyline::completion::Completer for SFHelper {
    type Candidate = rustyline::completion::Pair;
    fn complete(
        &self,
        line: &str,
        pos: usize,
        ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Self::Candidate>)> {
        let trimmed = &line[..pos];
        let (start, word) = match trimmed.rfind(|c: char| c.is_whitespace()) {
            Some(i) => (i + 1, &trimmed[i + 1..]),
            None => (0, trimmed),
        };
        let before = trimmed[..start].trim();
        let is_cmd = start == 0
            || before
                .split_whitespace()
                .last()
                .map(|w| matches!(w, "sudo" | "doas" | "nohup" | "stdbuf"))
                .unwrap_or(false);

        if word.starts_with('$') {
            let prefix = &word[1..];
            let mut cands = Vec::new();
            for (k, _) in env::vars() {
                if k.starts_with(prefix) {
                    cands.push(rustyline::completion::Pair {
                        display: format!("${}", k),
                        replacement: format!("${}", k),
                    });
                }
            }
            return Ok((start, cands));
        }

        if is_cmd && !word.starts_with(|c: char| c == '.' || c == '/' || c == '~') {
            let mut cands = Vec::new();
            for cmd in &self.commands {
                if cmd.starts_with(word) {
                    cands.push(rustyline::completion::Pair {
                        display: cmd.clone(),
                        replacement: cmd.clone(),
                    });
                }
            }
            return Ok((start, cands));
        }
        self.completer.complete(line, pos, ctx)
    }
}

impl rustyline::hint::Hinter for SFHelper {
    type Hint = CommandHint;

    fn hint(&self, line: &str, pos: usize, _ctx: &rustyline::Context<'_>) -> Option<Self::Hint> {
        let trimmed = &line[..pos];
        if trimmed.trim().is_empty() || pos < line.len() {
            return None;
        }

        let (start_of_word, current_word) = match trimmed.rfind(' ') {
            Some(idx) => (idx + 1, &trimmed[idx + 1..]),
            None => (0, trimmed),
        };

        let before_word = trimmed[..start_of_word].trim();
        let mut is_command_position = start_of_word == 0;

        if !is_command_position && !before_word.is_empty() {
            let words: Vec<&str> = before_word.split_whitespace().collect();
            if let Some(last_non_flag) = words.iter().rev().find(|&&w| !w.starts_with('-')) {
                if *last_non_flag == "sudo"
                    || *last_non_flag == "doas"
                    || *last_non_flag == "stdbuf"
                    || *last_non_flag == "nohup"
                {
                    is_command_position = true;
                }
            }
        }

        if is_command_position {
            if current_word.starts_with('.')
                || current_word.starts_with('/')
                || current_word.starts_with('~')
            {
                return get_file_hint(current_word);
            }

            for cmd in &self.commands {
                if cmd.starts_with(current_word) && cmd != current_word {
                    let hint_str = cmd[current_word.len()..].to_string();
                    return Some(CommandHint {
                        display: format!("{}{}{}", gray_fg(), hint_str, reset_code()),
                        completion: hint_str,
                    });
                }
            }
            return None;
        }

        get_file_hint(current_word)
    }
}

impl Highlighter for SFHelper {
    fn highlight<'l>(&self, line: &'l str, pos: usize) -> Cow<'l, str> {
        if self.heredoc_delimiter.borrow().is_some() {
            return Cow::Borrowed(line);
        }

        let palette = Palette::current();
        if palette.reset.is_empty() {
            *self.last_highlight.borrow_mut() = Some((line.to_string(), None));
            return Cow::Borrowed(line);
        }

        let bracket = matching_bracket(line, pos);
        let painted = paint_line(line, &palette, &self.aliases, &self.commands, bracket);
        *self.last_highlight.borrow_mut() = Some((line.to_string(), bracket));
        Cow::Owned(painted)
    }

    fn highlight_char(&self, line: &str, pos: usize, forced: bool) -> bool {
        if forced {
            return true;
        }
        if Palette::current().reset.is_empty() {
            return false;
        }
        let bracket = matching_bracket(line, pos);
        match self.last_highlight.borrow().as_ref() {
            Some((last, last_bracket)) => last != line || *last_bracket != bracket,
            None => true,
        }
    }
}

impl rustyline::validate::Validator for SFHelper {}
impl Helper for SFHelper {}

#[derive(Hash, Debug, PartialEq, Eq, Clone)]
struct CommandHint {
    display: String,
    completion: String,
}

impl rustyline::hint::Hint for CommandHint {
    fn display(&self) -> &str {
        &self.display
    }
    fn completion(&self) -> Option<&str> {
        Some(&self.completion)
    }
}

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorLevel {
    None,
    Basic,
    Ansi256,
    True,
}

static COLOR_LEVEL: OnceLock<ColorLevel> = OnceLock::new();

fn detect_color_level() -> ColorLevel {
    if !std::io::stdout().is_terminal() {
        return ColorLevel::None;
    }
    if env::var_os("NO_COLOR").is_some() {
        return ColorLevel::None;
    }
    let term = env::var("TERM").unwrap_or_default();
    if term == "dumb" {
        return ColorLevel::None;
    }
    let colorterm = env::var("COLORTERM").unwrap_or_default();
    if colorterm == "truecolor"
        || colorterm == "24bit"
        || term.contains("kitty")
        || term.contains("truecolor")
        || term.contains("direct")
        || term.contains("24bit")
    {
        return ColorLevel::True;
    }
    if term.contains("256color") {
        return ColorLevel::Ansi256;
    }
    ColorLevel::Basic
}

fn color_level() -> ColorLevel {
    *COLOR_LEVEL.get_or_init(detect_color_level)
}

/// All SGR sequences used by the shell. Built once per highlight instead of
/// allocating a `String` for every color lookup on every keystroke.
#[derive(Clone, Copy)]
struct Palette {
    green: &'static str,
    green_bold: &'static str,
    red: &'static str,
    red_bold: &'static str,
    purple: &'static str,
    blue: &'static str,
    gray: &'static str,
    /// Brighter gray for comments, kept distinct from dim operator/flag gray.
    comment: &'static str,
    bracket: &'static str,
    reset: &'static str,
}

impl Palette {
    fn none() -> Self {
        Self {
            green: "",
            green_bold: "",
            red: "",
            red_bold: "",
            purple: "",
            blue: "",
            gray: "",
            comment: "",
            bracket: "",
            reset: "",
        }
    }

    fn basic() -> Self {
        Self {
            green: "\x1b[32m",
            green_bold: "\x1b[1;32m",
            red: "\x1b[31m",
            red_bold: "\x1b[1;31m",
            purple: "\x1b[35m",
            blue: "\x1b[34m",
            gray: "\x1b[90m",
            comment: "\x1b[37m",
            bracket: "\x1b[1;4;34m",
            reset: "\x1b[0m",
        }
    }

    fn ansi256() -> Self {
        Self {
            green: "\x1b[38;5;114m",
            green_bold: "\x1b[1;38;5;114m",
            red: "\x1b[38;5;167m",
            red_bold: "\x1b[1;38;5;167m",
            purple: "\x1b[38;5;183m",
            blue: "\x1b[38;5;117m",
            gray: "\x1b[38;5;245m",
            comment: "\x1b[38;5;250m",
            bracket: "\x1b[1;4;38;5;117m",
            reset: "\x1b[0m",
        }
    }

    fn truecolor() -> Self {
        Self {
            green: "\x1b[38;2;166;227;161m",
            green_bold: "\x1b[1;38;2;166;227;161m",
            red: "\x1b[38;2;243;139;168m",
            red_bold: "\x1b[1;38;2;243;139;168m",
            purple: "\x1b[38;2;203;166;247m",
            blue: "\x1b[38;2;137;180;250m",
            gray: "\x1b[38;2;90;90;90m",
            comment: "\x1b[38;2;160;160;160m",
            bracket: "\x1b[1;4;38;2;137;180;250m",
            reset: "\x1b[0m",
        }
    }

    fn current() -> Self {
        match color_level() {
            ColorLevel::None => Self::none(),
            ColorLevel::Basic => Self::basic(),
            ColorLevel::Ansi256 => Self::ansi256(),
            ColorLevel::True => Self::truecolor(),
        }
    }
}

fn reset_code() -> &'static str {
    Palette::current().reset
}

fn green_fg() -> &'static str {
    Palette::current().green
}

fn red_fg() -> &'static str {
    Palette::current().red
}

fn purple_fg() -> &'static str {
    Palette::current().purple
}

fn blue_fg() -> &'static str {
    Palette::current().blue
}

fn gray_fg() -> &'static str {
    Palette::current().gray
}

#[derive(Clone, Copy, PartialEq)]
enum SpanKind {
    Plain,
    Comment,
    Command,
    BadCommand,
    Assignment,
    Variable,
    Operator,
    Flag,
}

fn is_op_char(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '<' | '>' | '(' | ')' | '{' | '}')
}

fn bracket_pair(byte: u8) -> Option<(u8, u8)> {
    match byte {
        b'(' | b')' => Some((b'(', b')')),
        b'[' | b']' => Some((b'[', b']')),
        b'{' | b'}' => Some((b'{', b'}')),
        _ => None,
    }
}

fn is_assignment_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return false;
    }
    let mut i = 1;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    if bytes.get(i) == Some(&b'+') {
        i += 1;
    }
    bytes.get(i) == Some(&b'=')
}

/// Consume a `$VAR`, `${...}` or `$(...)` span starting at `start`.
fn consume_variable(line: &str, start: usize) -> usize {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    if i >= len {
        return i;
    }
    match bytes[i] {
        b'(' | b'{' => {
            let (open, close) = if bytes[i] == b'(' {
                (b'(', b')')
            } else {
                (b'{', b'}')
            };
            let mut depth = 1usize;
            i += 1;
            while i < len {
                match bytes[i] {
                    b if b == open => depth += 1,
                    b if b == close => {
                        depth -= 1;
                        if depth == 0 {
                            return i + 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            i
        }
        _ => {
            let c = line[i..].chars().next().unwrap();
            if matches!(c, '?' | '$' | '!' | '#' | '-' | '@' | '*') || c.is_ascii_digit() {
                i + c.len_utf8()
            } else {
                while i < len {
                    let c = line[i..].chars().next().unwrap();
                    if !c.is_alphanumeric() && c != '_' {
                        break;
                    }
                    i += c.len_utf8();
                }
                i
            }
        }
    }
}

fn tokenize_line(
    line: &str,
    aliases: &HashMap<String, String>,
    commands: &[String],
) -> Vec<(usize, usize, SpanKind)> {
    let mut spans = Vec::new();
    let len = line.len();
    let mut i = 0usize;
    let mut at_command = true;
    let mut word_start = true;

    while i < len {
        let c = line[i..].chars().next().unwrap();
        let clen = c.len_utf8();

        if c.is_whitespace() {
            spans.push((i, i + clen, SpanKind::Plain));
            i += clen;
            word_start = true;
            continue;
        }
        if c == '\\' {
            let mut end = i + clen;
            if end < len {
                end += line[end..].chars().next().unwrap().len_utf8();
            }
            spans.push((i, end, SpanKind::Plain));
            i = end;
            word_start = false;
            continue;
        }
        if c == '#' && word_start {
            spans.push((i, len, SpanKind::Comment));
            break;
        }
        if c == '\'' {
            let start = i;
            i += clen;
            while i < len {
                let d = line[i..].chars().next().unwrap();
                i += d.len_utf8();
                if d == '\'' {
                    break;
                }
            }
            spans.push((start, i, SpanKind::Plain));
            word_start = false;
            continue;
        }
        if c == '"' {
            spans.push((i, i + clen, SpanKind::Plain));
            i += clen;
            while i < len {
                let d = line[i..].chars().next().unwrap();
                if d == '"' {
                    spans.push((i, i + d.len_utf8(), SpanKind::Plain));
                    i += d.len_utf8();
                    break;
                }
                let start = i;
                if d == '$' {
                    i = consume_variable(line, i);
                    spans.push((start, i, SpanKind::Variable));
                    continue;
                }
                if d == '\\' {
                    i += d.len_utf8();
                    if i < len {
                        i += line[i..].chars().next().unwrap().len_utf8();
                    }
                } else {
                    i += d.len_utf8();
                    while i < len {
                        let e = line[i..].chars().next().unwrap();
                        if matches!(e, '"' | '$' | '\\') {
                            break;
                        }
                        i += e.len_utf8();
                    }
                }
                spans.push((start, i, SpanKind::Plain));
            }
            word_start = false;
            continue;
        }
        if c == '$' {
            let start = i;
            i = consume_variable(line, i);
            spans.push((start, i, SpanKind::Variable));
            word_start = false;
            continue;
        }
        if is_op_char(c) {
            let start = i;
            while i < len {
                let d = line[i..].chars().next().unwrap();
                if !is_op_char(d) {
                    break;
                }
                i += d.len_utf8();
                // Keep brackets as individual chars so the cursor match works.
                if bracket_pair(d as u8).is_some() && d.is_ascii() {
                    break;
                }
            }
            spans.push((start, i, SpanKind::Operator));
            word_start = true;
            continue;
        }

        let start = i;
        while i < len {
            let d = line[i..].chars().next().unwrap();
            if d.is_whitespace() || is_op_char(d) || matches!(d, '\'' | '"' | '$' | '\\') {
                break;
            }
            i += d.len_utf8();
        }
        let text = &line[start..i];
        let kind = if at_command {
            if is_assignment_word(text) {
                SpanKind::Assignment
            } else {
                if !matches!(
                    text,
                    "sudo" | "doas" | "nohup" | "stdbuf" | "env" | "command" | "time"
                ) {
                    at_command = false;
                }
                if is_valid_cmd(text, aliases, commands) {
                    SpanKind::Command
                } else {
                    SpanKind::BadCommand
                }
            }
        } else if text.starts_with('-') && text.len() > 1 {
            SpanKind::Flag
        } else if is_assignment_word(text) {
            SpanKind::Assignment
        } else {
            SpanKind::Plain
        };
        spans.push((start, i, kind));
        word_start = false;
    }

    spans
}

fn matching_bracket(line: &str, pos: usize) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let idx = if pos < bytes.len() && bracket_pair(bytes[pos]).is_some() {
        pos
    } else if pos > 0 && bracket_pair(bytes[pos - 1]).is_some() {
        pos - 1
    } else {
        return None;
    };
    let (open, close) = bracket_pair(bytes[idx])?;
    let mut stack: Vec<usize> = Vec::new();
    let mut in_s = false;
    let mut in_d = false;
    let mut escaped = false;

    if bytes[idx] == open {
        for i in idx..bytes.len() {
            let b = bytes[i];
            if escaped {
                escaped = false;
                continue;
            }
            if b == b'\\' && !in_s {
                escaped = true;
                continue;
            }
            if b == b'\'' && !in_d {
                in_s = !in_s;
                continue;
            }
            if b == b'"' && !in_s {
                in_d = !in_d;
                continue;
            }
            if in_s || in_d {
                continue;
            }
            if b == open {
                stack.push(i);
            } else if b == close {
                if let Some(o) = stack.pop() {
                    if o == idx {
                        return Some((idx, i));
                    }
                } else {
                    break;
                }
            }
        }
        None
    } else {
        for i in 0..=idx {
            let b = bytes[i];
            if escaped {
                escaped = false;
                continue;
            }
            if b == b'\\' && !in_s {
                escaped = true;
                continue;
            }
            if b == b'\'' && !in_d {
                in_s = !in_s;
                continue;
            }
            if b == b'"' && !in_s {
                in_d = !in_d;
                continue;
            }
            if in_s || in_d {
                continue;
            }
            if b == open {
                stack.push(i);
            } else if b == close {
                stack.pop();
            }
        }
        stack.last().copied().map(|o| (o, idx))
    }
}

fn emit_span(out: &mut String, text: &str, color: &str, palette: &Palette) {
    if text.is_empty() {
        return;
    }
    if color.is_empty() {
        out.push_str(text);
    } else {
        out.push_str(color);
        out.push_str(text);
        out.push_str(palette.reset);
    }
}

fn push_span(
    out: &mut String,
    text: &str,
    base: usize,
    color: &'static str,
    palette: &Palette,
    bracket: Option<(usize, usize)>,
) {
    let Some((a, b)) = bracket else {
        emit_span(out, text, color, palette);
        return;
    };

    let mut seg_start = 0usize;
    for (rel, ch) in text.char_indices() {
        let abs = base + rel;
        if abs != a && abs != b {
            continue;
        }
        emit_span(out, &text[seg_start..rel], color, palette);
        out.push_str(palette.bracket);
        out.push(ch);
        out.push_str(palette.reset);
        seg_start = rel + ch.len_utf8();
    }
    emit_span(out, &text[seg_start..], color, palette);
}

fn paint_line(
    line: &str,
    palette: &Palette,
    aliases: &HashMap<String, String>,
    commands: &[String],
    bracket: Option<(usize, usize)>,
) -> String {
    let spans = tokenize_line(line, aliases, commands);
    let mut out = String::with_capacity(line.len() + spans.len() * 8);
    for (start, end, kind) in spans {
        let color = match kind {
            SpanKind::Plain => "",
            SpanKind::Comment => palette.comment,
            SpanKind::Command => palette.green_bold,
            SpanKind::BadCommand => palette.red_bold,
            SpanKind::Assignment => palette.blue,
            SpanKind::Variable => palette.purple,
            SpanKind::Operator => palette.gray,
            SpanKind::Flag => palette.gray,
        };
        push_span(&mut out, &line[start..end], start, color, palette, bracket);
    }
    out
}

fn get_hostname() -> &'static str {
    static HOSTNAME: OnceLock<String> = OnceLock::new();
    HOSTNAME
        .get_or_init(|| {
            fs::read_to_string("/proc/sys/kernel/hostname")
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| "unknown".to_string())
        })
        .as_str()
}

fn is_valid_cmd(cmd: &str, aliases: &HashMap<String, String>, commands: &[String]) -> bool {
    if matches!(
        cmd,
        "cd" | "exit"
            | "clear"
            | "jobs"
            | "disown"
            | "unset"
            | "export"
            | "alias"
            | "unalias"
            | "source"
            | "."
            | "eval"
            | "exec"
            | "set"
            | "shift"
            | "read"
            | "local"
            | "test"
            | "["
            | "hash"
            | "type"
            | "umask"
            | "trap"
            | "wait"
            | "fg"
            | "bg"
            | "return"
            | "break"
            | "continue"
            | ":"
            | "echo"
            | "true"
            | "false"
            | "printf"
            | "pwd"
            | "command"
            | "readonly"
            | "times"
            | "getopts"
            | "lem"
            | "if"
            | "then"
            | "else"
            | "elif"
            | "fi"
            | "for"
            | "while"
            | "until"
            | "do"
            | "done"
            | "case"
            | "esac"
            | "function"
            | "in"
            | "select"
            | "time"
            | "{"
            | "}"
            | "!"
            | "pushd"
            | "popd"
            | "dirs"
            | "compgen"
            | "complete"
            | "help"
    ) {
        return true;
    }
    if aliases.contains_key(cmd) {
        return true;
    }
    if cmd.starts_with('.') || cmd.starts_with('/') || cmd.starts_with('~') {
        let expanded = expand_tilde(cmd);
        let p = Path::new(&expanded);
        if p.exists() {
            return true;
        }
    }
    commands
        .binary_search_by(|probe| probe.as_str().cmp(cmd))
        .is_ok()
}

fn expand_tilde(input: &str) -> String {
    if input == "~" {
        env::var("HOME").unwrap_or_default()
    } else if input.starts_with("~/") {
        format!("{}{}", env::var("HOME").unwrap_or_default(), &input[1..])
    } else {
        input.to_string()
    }
}

fn get_all_commands(aliases: &HashMap<String, String>) -> Vec<String> {
    let cmds = vec![
        "cd", "exit", "clear", "jobs", "disown", "unset", "export", "alias", "unalias", "source",
        "eval", "exec", "set", "shift", "read", "local", "test", "[", "hash", "type", "umask",
        "trap", "wait", "fg", "bg", "return", "break", "continue", "true", "false", "printf",
        "echo", ":", ".", "pwd", "command", "readonly", "times", "getopts", "lem", "if", "then",
        "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "function",
        "in", "select", "time", "pushd", "popd", "dirs", "compgen", "complete", "help",
    ];
    let mut res: Vec<String> = cmds.into_iter().map(|s| s.to_string()).collect();
    for a in aliases.keys() {
        res.push(a.clone());
    }
    if let Ok(path) = env::var("PATH") {
        use std::os::unix::fs::PermissionsExt;
        for dir in env::split_paths(&path) {
            if let Ok(entries) = fs::read_dir(dir) {
                for e in entries.flatten() {
                    let Ok(meta) = e.metadata() else {
                        continue;
                    };
                    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
                        continue;
                    }
                    if let Ok(name) = e.file_name().into_string() {
                        res.push(name);
                    }
                }
            }
        }
    }
    res.sort();
    res.dedup();
    res
}

fn history_expand(line: &str, last_cmd: &str) -> String {
    if line.starts_with("!!") {
        return format!("{}{}", last_cmd, &line[2..]);
    }
    if line.starts_with("!$") {
        let parts: Vec<&str> = last_cmd.split_whitespace().collect();
        if let Some(last) = parts.last() {
            return format!("{}{}", last, &line[2..]);
        }
    }
    if line.starts_with("!-1") {
        return format!("{}{}", last_cmd, &line[3..]);
    }
    line.to_string()
}

fn expand_ps(ps: &str, vars: &ShellVars) -> String {
    let mut res = String::new();
    let mut chars = ps.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('u') => res.push_str(&env::var("USER").unwrap_or_default()),
                Some('h') => res.push_str(get_hostname()),
                Some('w') => res.push_str(
                    &env::current_dir()
                        .ok()
                        .and_then(|p| p.to_str().map(|s| s.to_string()))
                        .unwrap_or_default(),
                ),
                Some('W') => {
                    let cur = env::current_dir().ok();
                    let name = cur
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("~");
                    res.push_str(name);
                }
                Some('$') => res.push('$'),
                Some('!') => res.push_str(&vars.last_bg_pid.to_string()),
                Some('?') => res.push_str(&vars.last_status.to_string()),
                Some('s') => res.push_str("sfsh"),
                Some('v') => res.push_str("0.1"),
                Some(x) => {
                    res.push('\\');
                    res.push(x);
                }
                None => res.push('\\'),
            }
        } else if c == '$' && chars.peek() == Some(&'?') {
            chars.next();
            res.push_str(&vars.last_status.to_string());
        } else {
            res.push(c);
        }
    }
    res
}

fn get_prompt(vars: &ShellVars, ps2: bool) -> String {
    if ps2 {
        return vars.get("PS2").unwrap_or_else(|| ">> ".to_string());
    }
    if let Some(ps1) = vars.get("PS1") {
        if !ps1.is_empty() {
            return expand_ps(&ps1, vars);
        }
    }

    let uid = unsafe { libc::getuid() };
    let user = if uid == 0 {
        "root".to_string()
    } else {
        env::var("USER").unwrap_or_else(|_| "user".to_string())
    };

    let dir = env::current_dir()
        .ok()
        .and_then(|p| {
            let home = env::var("HOME").unwrap_or_default();
            let s = p.to_str()?;
            if s == home {
                Some("~".to_string())
            } else if s.starts_with(&home) {
                Some(format!("~{}", &s[home.len()..]))
            } else {
                Some(s.to_string())
            }
        })
        .unwrap_or_else(|| "~".to_string());

    let col = if vars.last_status == 0 {
        green_fg()
    } else {
        red_fg()
    };

    let lem_env = std::env::var("LEM_ENV").unwrap_or_default();
    let host = if lem_env.is_empty() {
        get_hostname().to_string()
    } else {
        lem_env
    };

    let brace = purple_fg();
    let reset = reset_code();
    let prompt_char = if uid == 0 { "#" } else { "$" };

    format!(
        "{}{{{}{}@{}; {}{}}}{}{}{}{} ",
        brace, reset, user, host, dir, brace, reset, col, prompt_char, reset
    )
}

fn load_sfsrc(
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) {
    let home = env::var("HOME").unwrap_or_default();
    let path = Path::new(&home).join(".sfsrc");
    if let Ok(content) = fs::read_to_string(path) {
        execute_script(&content, vars, aliases, funcs, jobs, shell_pgid);
    }
}

fn find_heredoc_in_line(line: &str) -> Option<(usize, bool, String, usize)> {
    let mut in_quote = false;
    let mut quote_char = ' ';
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i] as char;

        if in_quote {
            if c == quote_char {
                in_quote = false;
            }
            i += 1;
            continue;
        }

        if c == '"' || c == '\'' {
            in_quote = true;
            quote_char = c;
            i += 1;
            continue;
        }

        if c == '\\' {
            i += 2;
            continue;
        }

        if c == '<' && i + 1 < bytes.len() && bytes[i + 1] == b'<' {
            let strip = i + 2 < bytes.len() && bytes[i + 2] == b'-';
            let start = if strip { i + 3 } else { i + 2 };

            let rest = std::str::from_utf8(&bytes[start..])
                .unwrap_or("")
                .trim_start();

            let raw_delim = rest.split_whitespace().next()?;
            let delim = raw_delim.trim_matches('"').trim_matches('\'');

            return Some((i, strip, delim.to_string(), raw_delim.len()));
        }

        i += 1;
    }

    None
}

fn handle_heredocs_basic<R: std::io::BufRead>(input: &str, reader: &mut R) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut result = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some((pos, strip, delim, _)) = find_heredoc_in_line(line) {
            i += 1;
            let mut content = String::new();
            let mut found = false;
            while i < lines.len() {
                let l = lines[i];
                let trimmed = if strip { l.trim_start() } else { l };
                if trimmed == delim { found = true; i += 1; break; }
                content.push_str(l); content.push('\n');
                i += 1;
            }
            if !found {
                loop {
                    eprint!("{}> ", delim);
                    let mut l = String::new();
                    if reader.read_line(&mut l).unwrap_or(0) == 0 { break; }
                    let l = l.trim_end_matches(&['\n', '\r'][..]);
                    let trimmed = if strip { l.trim_start() } else { l };
                    if trimmed == delim { break; }
                    content.push_str(l); content.push('\n');
                }
            }
            let tmp = format!("/tmp/sfsh_heredoc_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
            let _ = std::fs::write(&tmp, &content);
            let before = &line[..pos];
            let after = &line[pos..];
            let mut after_str = after.to_string();
            if let Some(p) = after_str.find("<<") {
                let mut end = p + 2;
                if end < after_str.len() && after_str.as_bytes()[end] == b'-' { end += 1; }
                while end < after_str.len() && after_str.as_bytes()[end].is_ascii_whitespace() { end += 1; }
                // skip delimiter token
                if end < after_str.len() {
                    let b = after_str.as_bytes()[end];
                    if b == b'"' || b == b'\'' { end += 1; while end < after_str.len() && after_str.as_bytes()[end] != b { end += 1; } if end < after_str.len() { end += 1; } }
                    else { while end < after_str.len() && !after_str.as_bytes()[end].is_ascii_whitespace() { end += 1; } }
                }
                after_str = format!("{}{}", &after_str[..p], &after_str[end..]);
            }
            result.push_str(before); result.push_str("< "); result.push_str(&tmp); result.push_str(&after_str); result.push('\n');
        } else {
            result.push_str(line); result.push('\n');
            i += 1;
        }
    }
    while result.ends_with('\n') { result.pop(); }
    result
}

fn handle_heredocs(
    input: &str,
    rl: &mut Editor<SFHelper, rustyline::history::DefaultHistory>,
) -> String {
    let lines: Vec<&str> = input.lines().collect();
    let mut result = String::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if let Some((pos, strip, delim, delim_raw_len)) = find_heredoc_in_line(line) {
            i += 1;

            let mut content = String::new();
            let mut found = false;
            while i < lines.len() {
                let l = lines[i];
                let trimmed = if strip { l.trim_start() } else { l };
                if trimmed == delim {
                    found = true;
                    i += 1;
                    break;
                }
                content.push_str(l);
                content.push('\n');
                i += 1;
            }

            if !found {
                loop {
                    let prompt = format!("{}> ", delim);
                    match rl.readline(&prompt) {
                        Ok(l) => {
                            let trimmed = if strip { l.trim_start() } else { l.as_str() };
                            if trimmed == delim {
                                break;
                            }
                            content.push_str(&l);
                            content.push('\n');
                        }
                        Err(ReadlineError::Interrupted) => {
                            println!("^C");
                            content.clear();
                            break;
                        }
                        Err(ReadlineError::Eof) => break,
                        Err(_) => break,
                    }
                }
            }

            let tmp = format!(
                "/tmp/sfsh_heredoc_{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            let _ = std::fs::write(&tmp, &content);

            let mut skip = pos;
            let bytes = line.as_bytes();
            if skip + 1 < bytes.len() && bytes[skip] == b'<' && bytes[skip + 1] == b'<' {
                skip += 2;
                if skip < bytes.len() && bytes[skip] == b'-' {
                    skip += 1;
                }
                while skip < bytes.len() && (bytes[skip] == b' ' || bytes[skip] == b'\t') {
                    skip += 1;
                }
                skip += delim_raw_len;
            }
            let remaining_on_line = &line[skip..];
            result.push_str(&line[..pos]);
            result.push_str(&format!("< {}", tmp));
            result.push_str(remaining_on_line);
            result.push('\n');
        } else {
            result.push_str(line);
            result.push('\n');
            i += 1;
        }
    }

    if result.ends_with('\n') {
        result.pop();
    }
    result
}

struct ShellCli {
    command: Option<String>,
    script: Option<String>,
    use_stdin: bool,
    argv0: String,
    positional: Vec<String>,
    opts: Vec<(char, bool)>,
    shopts: Vec<(String, bool)>,
    rcfile: Option<String>,
    norc: bool,
    login: bool,
}

fn parse_shell_cli(args: &[String]) -> ShellCli {
    let mut cli = ShellCli {
        command: None,
        script: None,
        use_stdin: false,
        argv0: args.first().cloned().unwrap_or_else(|| "sfsh".to_string()),
        positional: Vec::new(),
        opts: Vec::new(),
        shopts: Vec::new(),
        rcfile: None,
        norc: false,
        login: args
            .first()
            .and_then(|a| Path::new(a).file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with('-'))
            .unwrap_or(false),
    };

    let mut i = 1usize;
    let mut opts_end = false;

    while i < args.len() {
        let arg = args[i].clone();

        if opts_end {
            if cli.script.is_none() && !cli.use_stdin && cli.command.is_none() {
                if arg == "-" {
                    cli.use_stdin = true;
                } else {
                    cli.script = Some(arg);
                }
            } else {
                cli.positional.push(arg);
            }

            i += 1;
            continue;
        }

        if arg == "--version" {
            cli.command =
                Some("echo GNU bash, version 5.2.37(1)-release (sfsh compatible)".to_string());
            return cli;
        }
        if arg == "--help" {
            cli.command = Some("echo sfsh".to_string());
            return cli;
        }
        if arg == "--" {
            opts_end = true;
            i += 1;
            continue;
        }

        if arg == "-" {
            cli.use_stdin = true;
            i += 1;
            while i < args.len() {
                cli.positional.push(args[i].clone());
                i += 1;
            }
            break;
        }
        if arg.starts_with("--") {
            if arg == "--version" {
                cli.command =
                    Some("echo GNU bash, version 5.2.37(1)-release (sfsh compatible)".to_string());
                return cli;
            }
            if arg == "--help" {
                cli.command = Some("echo sfsh".to_string());
                return cli;
            }
            if arg == "--rcfile" || arg == "--init-file" {
                i += 1;
                if i < args.len() {
                    cli.rcfile = Some(args[i].clone());
                }
                i += 1;
                continue;
            }
            if arg.starts_with("--rcfile=") {
                cli.rcfile = Some(arg[9..].to_string());
                i += 1;
                continue;
            }
            if arg.starts_with("--init-file=") {
                cli.rcfile = Some(arg[12..].to_string());
                i += 1;
                continue;
            }
            if arg == "--norc" {
                cli.norc = true;
                i += 1;
                continue;
            }
            if arg == "--login" {
                cli.login = true;
                i += 1;
                continue;
            }
            i += 1;
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            let chars: Vec<char> = arg.chars().collect();
            let mut j = 1usize;

            while j < chars.len() {
                match chars[j] {
                    'c' => {
                        i += 1;

                        if i < args.len() {
                            cli.command = Some(args[i].clone());
                        } else {
                            cli.command = Some(String::new());
                        }

                        i += 1;

                        if i < args.len() {
                            cli.argv0 = args[i].clone();
                            i += 1;
                        }

                        while i < args.len() {
                            cli.positional.push(args[i].clone());
                            i += 1;
                        }

                        return cli;
                    }
                    'O' => {
                        let name: String = if j + 1 < chars.len() {
                            chars[j + 1..].iter().collect()
                        } else {
                            i += 1;
                            if i < args.len() {
                                args[i].clone()
                            } else {
                                String::new()
                            }
                        };
                        if !name.is_empty() {
                            cli.shopts.push((name, true));
                        }
                        break;
                    }
                    'o' => {
                        let name: String = if j + 1 < chars.len() {
                            chars[j + 1..].iter().collect()
                        } else {
                            i += 1;

                            if i < args.len() {
                                args[i].clone()
                            } else {
                                String::new()
                            }
                        };

                        match name.as_str() {
                            "errexit" | "e" => cli.opts.push(('e', true)),
                            "nounset" | "u" => cli.opts.push(('u', true)),
                            "xtrace" | "x" => cli.opts.push(('x', true)),
                            "noglob" | "f" => cli.opts.push(('f', true)),
                            "pipefail" | "p" => cli.opts.push(('p', true)),
                            "noexec" | "n" => cli.opts.push(('n', true)),
                            "errtrace" | "E" => cli.opts.push(('E', true)),
                            _ => {}
                        }

                        break;
                    }
                    's' => {
                        cli.use_stdin = true;
                    }
                    'l' => {
                        cli.login = true;
                    }
                    'e' | 'u' | 'x' | 'f' | 'p' | 'E' | 'n' => {
                        cli.opts.push((chars[j], true));
                    }
                    'i' | 'v' | 'b' | 'm' | 'h' | '?' => {}
                    _ => {}
                }

                j += 1;
            }

            i += 1;
            continue;
        }

        if cli.use_stdin {
            while i < args.len() {
                cli.positional.push(args[i].clone());
                i += 1;
            }

            break;
        }

        cli.script = Some(arg);
        i += 1;

        while i < args.len() {
            cli.positional.push(args[i].clone());
            i += 1;
        }

        break;
    }

    cli
}

pub fn sfsh_main() -> Result<(), ReadlineError> {
    init_shell_pid();
    let shell_pgid = unsafe { libc::getpgrp() };

    let sigchld_fd = setup_signals();

    unsafe {
        libc::signal(
            libc::SIGHUP,
            handle_sighup as *const () as libc::sighandler_t,
        );
    }

    let mut vars = ShellVars::new();
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut funcs: HashMap<String, AstCommand> = HashMap::new();
    let mut jobs = JobTable::new();

    use std::io::Read;

    let args: Vec<String> = env::args().collect();
    let tool_name = Path::new(&args[0])
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    match tool_name {
        "true" | "false" | "echo" | "printf" | "pwd" | "test" | "[" | "whoami" => {
            let mut tool_vars = ShellVars::new();
            let mut tool_aliases: HashMap<String, String> = HashMap::new();
            let mut tool_funcs: HashMap<String, AstCommand> = HashMap::new();
            let mut tool_jobs = JobTable::new();
            let mut tool_args = args.clone();
            if !tool_args.is_empty() {
                tool_args[0] = tool_name.to_string();
            }
            let result = run_builtin(
                tool_name,
                &tool_args,
                &mut tool_vars,
                &mut tool_aliases,
                &mut tool_funcs,
                &mut tool_jobs,
                shell_pgid,
            )
            .unwrap_or(ExecResult::Value(0));
            let code = match result {
                ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                _ => 0,
            };
            exit_shell(
                code,
                &mut vars,
                &mut aliases,
                &mut funcs,
                &mut jobs,
                shell_pgid,
            );
        }
        _ => {}
    }
    let cli = parse_shell_cli(&args);
    if env::var_os("SFSH_DEBUG").is_some()
        && (!std::io::stdin().is_terminal()
            || cli.command.is_some()
            || cli.script.is_some()
            || cli.use_stdin)
    {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/sfsh-debug.log")
        {
            use std::io::Write;
            let _ = writeln!(f, "ARGV {:?}", args);
            if let Some(ref c) = cli.command {
                let _ = writeln!(f, "COMMAND {}", c);
            }
            if let Some(ref s) = cli.script {
                let _ = writeln!(f, "SCRIPT {}", s);
            }
        }
    }

    for (c, on) in cli.opts {
        vars.set_opt(c, on);
    }
    for (name, on) in cli.shopts {
        vars.set_shopt(&name, on);
    }
    if vars.opts.get(&'n').copied().unwrap_or(false) {
        // `sfsh -n ...` parses the input but executes none of it.
        vars.noexec = true;
        vars.noexec_stop = true;
    }

    // Bash enables alias expansion in interactive shells, but not for `-c`
    // commands or scripts.
    if std::io::stdin().is_terminal()
        && cli.command.is_none()
        && cli.script.is_none()
        && !cli.use_stdin
    {
        vars.set_shopt("expand_aliases", true);
    }

    let home = env::var("HOME").unwrap_or_default();
    let source_if_exists = |path: String,
                            vars: &mut ShellVars,
                            aliases: &mut HashMap<String, String>,
                            funcs: &mut HashMap<String, AstCommand>,
                            jobs: &mut JobTable| {
        if Path::new(&path).is_file() {
            if let Ok(content) = fs::read_to_string(&path) {
                execute_script(
                    &content, vars, aliases, funcs, jobs, shell_pgid,
                );
            }
        }
    };

    if cli.login {
        vars.set_shopt("login_shell", true);
        source_if_exists("/etc/profile".to_string(), &mut vars, &mut aliases, &mut funcs, &mut jobs);
        if !home.is_empty() {
            for name in [".bash_profile", ".bash_login", ".profile"] {
                let path = format!("{}/{}", home, name);
                if Path::new(&path).is_file() {
                    source_if_exists(path, &mut vars, &mut aliases, &mut funcs, &mut jobs);
                    break;
                }
            }
        }
    } else if !cli.norc
        && std::io::stdin().is_terminal()
        && cli.command.is_none()
        && cli.script.is_none()
        && !cli.use_stdin
        && !home.is_empty()
    {
        source_if_exists(
            format!("{}/.bashrc", home),
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
        );
    }

    if cli.command.is_some()
        || cli.script.is_some()
        || cli.use_stdin
        || !std::io::stdin().is_terminal()
    {
        if let Ok(bash_env) = env::var("BASH_ENV") {
            if !bash_env.is_empty() {
                if let Ok(content) = fs::read_to_string(&bash_env) {
                    execute_script(
                        &content,
                        &mut vars,
                        &mut aliases,
                        &mut funcs,
                        &mut jobs,
                        shell_pgid,
                    );
                }
            }
        }
    }
    if let Some(cmd) = cli.command {
        vars.argv0 = cli.argv0;
        vars.set_positional(cli.positional);

        let code = execute_script(
            &cmd,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );

        exit_shell(
            code,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );
    }

    if let Some(script) = cli.script {
        vars.argv0 = script.clone();
        vars.set_positional(cli.positional);

        let content = if script == "-" {
            let mut s = String::new();
            let _ = std::io::stdin().read_to_string(&mut s);
            s
        } else {
            match std::fs::read_to_string(&script) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("sfsh: {}: {}", script, e);
                    shell_exit(126);
                }
            }
        };

        let code = execute_script(
            &content,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );

        exit_shell(
            code,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );
    }

    if cli.use_stdin {
        vars.argv0 = cli.argv0;
        vars.set_positional(cli.positional);

        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);

        let code = execute_script(
            &input,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );

        exit_shell(
            code,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );
    }

    let is_interactive = std::io::stdin().is_terminal();

    if !is_interactive {
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);

        let code = execute_script(
            &input,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );

        exit_shell(
            code,
            &mut vars,
            &mut aliases,
            &mut funcs,
            &mut jobs,
            shell_pgid,
        );
    }

    if let Some(ref rcfile) = cli.rcfile {
        if let Ok(content) = fs::read_to_string(rcfile) {
            execute_script(
                &content,
                &mut vars,
                &mut aliases,
                &mut funcs,
                &mut jobs,
                shell_pgid,
            );
        }
    }
    load_sfsrc(&mut vars, &mut aliases, &mut funcs, &mut jobs, shell_pgid);

    let config = Config::builder()
        .completion_type(CompletionType::List)
        .bracketed_paste(true)
        .build();
    let mut rl = Editor::with_config(config)?;
    let h = SFHelper {
        completer: FilenameCompleter::new(),
        commands: get_all_commands(&aliases),
        aliases: aliases.clone(),
        heredoc_delimiter: std::cell::RefCell::new(None),
        last_highlight: std::cell::RefCell::new(None),
    };
    rl.set_helper(Some(h));

    let history_path = env::var("HOME")
        .map(|h| PathBuf::from(h).join(".sf_history"))
        .ok();
    if let Some(ref p) = history_path {
        let _ = rl.load_history(p);
    }

    let mut last_cmd = String::new();

    let mut accumulated_line = String::new();
    let mut is_continuation = false;

    loop {
        if SIGHUP_RECEIVED.load(Ordering::SeqCst) {
            cleanup_jobs_on_sighup(&mut jobs);
            break;
        }

        drain_signal_pipe(sigchld_fd);
        jobs.poll();
        run_pending_traps(&mut vars, &mut aliases, &mut funcs, &mut jobs, shell_pgid);

        let prompt = if is_continuation {
            format!("{}>>{} ", blue_fg(), reset_code())
        } else {
            get_prompt(&vars, false)
        };

        match rl.readline(&prompt) {
            Ok(line) => {
                let trimmed = line.trim_end();

                if ends_with_continuation(trimmed) {
                    accumulated_line.push_str(&trimmed[..trimmed.len() - 1]);
                    accumulated_line.push(' ');
                    is_continuation = true;
                    continue;
                }

                if is_continuation {
                    accumulated_line.push_str(trimmed);
                    is_continuation = false;
                } else {
                    accumulated_line = trimmed.to_string();
                }

                let full_line = accumulated_line.trim();

                if full_line.is_empty() {
                    accumulated_line.clear();
                    continue;
                }

                let _ = rl.add_history_entry(full_line);
                if let Some(ref p) = history_path {
                    let _ = rl.save_history(p);
                }

                let expanded = history_expand(full_line, &last_cmd);
                last_cmd = expanded.clone();

                if let Some(delim) = detect_heredoc_start(&expanded) {
                    if let Some(helper) = rl.helper_mut() {
                        *helper.heredoc_delimiter.borrow_mut() = Some(delim);
                    }
                }

                let processed = handle_heredocs(&expanded, &mut rl);

                if let Some(helper) = rl.helper_mut() {
                    *helper.heredoc_delimiter.borrow_mut() = None;
                }
                // Interactive bash starts each new command with a clean
                // noexec state, so `set +n` on a later line is not needed to
                // resume execution.
                vars.noexec = false;
                vars.noexec_stop = false;
                let code = execute_script(
                    &processed,
                    &mut vars,
                    &mut aliases,
                    &mut funcs,
                    &mut jobs,
                    shell_pgid,
                );
                vars.last_status = code;
                accumulated_line.clear();
            }
            Err(ReadlineError::Interrupted) => {
                println!("^C");
                accumulated_line.clear();
                is_continuation = false;
            }
            Err(ReadlineError::Eof) => {
                println!("exit");
                break;
            }
            Err(ReadlineError::Io(ref e)) if e.kind() == std::io::ErrorKind::InvalidData => {
                eprintln!("sfsh: terminal input error (invalid data), falling back to basic input");
                // Fall back to basic line reading for this and subsequent iterations.
                use std::io::BufRead;
                let stdin = std::io::stdin();
                let mut stdin = stdin.lock();
                loop {
                    let prompt = if is_continuation {
                        format!("{}>>{} ", blue_fg(), reset_code())
                    } else {
                        get_prompt(&vars, false)
                    };
                    eprint!("{}", prompt);
                    let mut line = String::new();
                    match stdin.read_line(&mut line) {
                        Ok(0) => { println!("exit"); return Ok(()); }
                        Ok(_) => {
                            let trimmed = line.trim_end_matches(&['\n', '\r'][..]);
                            if ends_with_continuation(trimmed) {
                                accumulated_line.push_str(&trimmed[..trimmed.len() - 1]);
                                accumulated_line.push(' ');
                                is_continuation = true;
                                continue;
                            }
                            if is_continuation { accumulated_line.push_str(trimmed); is_continuation = false; }
                            else { accumulated_line = trimmed.to_string(); }
                            let full_line = accumulated_line.trim();
                            if full_line.is_empty() { accumulated_line.clear(); continue; }
                            let processed = handle_heredocs_basic(full_line, &mut stdin);
                            vars.noexec = false;
                            vars.noexec_stop = false;
                            let code = execute_script(&processed, &mut vars, &mut aliases, &mut funcs, &mut jobs, shell_pgid);
                            vars.last_status = code;
                            accumulated_line.clear();
                        }
                        Err(_) => { return Ok(()); }
                    }
                }
            }
            Err(e) => {
                eprintln!("sfsh: readline error: {:?}", e);
                break;
            }
        }
    }

    run_exit_trap_once(&mut vars, &mut aliases, &mut funcs, &mut jobs, shell_pgid);

    for (_, job) in &jobs.jobs {
        unsafe {
            libc::kill(job.pgid.as_raw(), libc::SIGHUP);
        }
    }

    Ok(())
}

fn cleanup_jobs_on_sighup(jobs: &mut JobTable) {
    for (_, job) in &jobs.jobs {
        unsafe {
            libc::kill(job.pgid.as_raw(), libc::SIGHUP);
        }
    }
}

fn ends_with_continuation(s: &str) -> bool {
    let backslash_count = s.chars().rev().take_while(|&c| c == '\\').count();
    backslash_count % 2 == 1
}

fn get_file_hint(current_word: &str) -> Option<CommandHint> {
    let expanded = expand_tilde(current_word);
    let path = Path::new(&expanded);

    let (dir_path, prefix) = if current_word.ends_with('/') {
        (path.to_path_buf(), String::new())
    } else if let Some(parent) = path.parent() {
        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        (parent.to_path_buf(), file_name.to_string())
    } else {
        (PathBuf::from("."), current_word.to_string())
    };

    if let Ok(entries) = std::fs::read_dir(&dir_path) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with(&prefix) && name_str != prefix {
                if name_str.starts_with('.') && !prefix.starts_with('.') {
                    continue;
                }
                let suffix = &name_str[prefix.len()..];
                let mut hint_str = suffix.to_string();
                if entry.path().is_dir() {
                    hint_str.push('/');
                }
                return Some(CommandHint {
                    display: format!("{}{}{}", gray_fg(), hint_str, reset_code()),
                    completion: hint_str,
                });
            }
        }
    }
    None
}

fn detect_heredoc_start(line: &str) -> Option<String> {
    let mut in_quote = false;
    let mut quote_char = ' ';
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i] as char;

        if in_quote {
            if c == quote_char {
                in_quote = false;
            }
            i += 1;
            continue;
        }

        if c == '"' || c == '\'' {
            in_quote = true;
            quote_char = c;
            i += 1;
            continue;
        }

        if c == '\\' {
            i += 2;
            continue;
        }

        if c == '<' && i + 1 < bytes.len() && bytes[i + 1] == b'<' {
            let strip = i + 2 < bytes.len() && bytes[i + 2] == b'-';
            let start = if strip { i + 3 } else { i + 2 };
            let rest = std::str::from_utf8(&bytes[start..])
                .unwrap_or("")
                .trim_start();
            let delim = rest.split_whitespace().next()?;
            let delim = delim.trim_matches('"').trim_matches('\'');
            return Some(delim.to_string());
        }

        i += 1;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands() -> Vec<String> {
        vec!["./run".to_string(), "echo".to_string()]
    }

    fn hl(line: &str) -> String {
        paint_line(
            line,
            &Palette::truecolor(),
            &HashMap::new(),
            &commands(),
            matching_bracket(line, line.len()),
        )
    }

    #[test]
    fn leading_comment_is_bright_gray() {
        let p = Palette::truecolor();
        assert_eq!(hl("  # note"), format!("  {}# note{}", p.comment, p.reset));
        assert_ne!(p.comment, p.gray);
    }

    #[test]
    fn assignments_are_blue_and_command_is_green() {
        let p = Palette::truecolor();
        assert_eq!(
            hl("VALUE=1 echo arg"),
            format!(
                "{}VALUE=1{} {}{}{} arg",
                p.blue, p.reset, p.green_bold, "echo", p.reset
            )
        );
        assert_eq!(
            hl("A+=1 B=2 echo"),
            format!(
                "{}A+=1{} {}B=2{} {}{}{}",
                p.blue, p.reset, p.blue, p.reset, p.green_bold, "echo", p.reset
            )
        );
    }

    #[test]
    fn inline_comment_is_bright_gray_but_quoted_hash_is_plain() {
        let p = Palette::truecolor();
        let out = hl("echo \"# not\" # yes");
        assert!(out.contains(&format!("{}# yes{}", p.comment, p.reset)));
        assert!(!out.contains(&format!("{}# not", p.comment)));
    }

    #[test]
    fn variables_and_operators_are_colored() {
        let p = Palette::truecolor();
        let out = hl("echo $HOME | other");
        assert!(out.contains(&format!("{}$HOME{}", p.purple, p.reset)));
        assert!(out.contains(&format!("{}|{}", p.gray, p.reset)));
    }

    #[test]
    fn flags_are_dim() {
        let p = Palette::truecolor();
        let out = hl("echo -rf --long");
        assert!(out.contains(&format!("{}-rf{}", p.gray, p.reset)));
        assert!(out.contains(&format!("{}--long{}", p.gray, p.reset)));
    }

    #[test]
    fn matching_bracket_is_marked_at_cursor() {
        let p = Palette::truecolor();
        let line = "(echo hi)";
        assert_eq!(matching_bracket(line, 0), Some((0, 8)));
        let out = paint_line(
            line,
            &p,
            &HashMap::new(),
            &commands(),
            matching_bracket(line, 0),
        );
        assert!(out.contains(&format!("{}({}", p.bracket, p.reset)));
        assert!(out.contains(&format!("{}){}", p.bracket, p.reset)));
    }

    #[test]
    fn no_color_palette_returns_plain_text() {
        assert_eq!(
            paint_line(
                "VALUE=1 echo # hi",
                &Palette::none(),
                &HashMap::new(),
                &commands(),
                None,
            ),
            "VALUE=1 echo # hi"
        );
    }

    #[test]
    fn assignment_word_shapes() {
        for word in ["FOO=1", "FOO+=1", "A_B=", "_X=y"] {
            assert!(is_assignment_word(word), "{} should be an assignment", word);
        }
        for word in ["1FOO=x", "==", "foo-bar=x", "FOO", "echo"] {
            assert!(
                !is_assignment_word(word),
                "{} should not be an assignment",
                word
            );
        }
    }
}
