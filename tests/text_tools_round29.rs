// Focused integration tests for text round 29: find -printf format strings.
// Covers printf-style flags/width/precision, backslash escapes, \c, and
// GNU-compatible one-time parse warnings. Self-contained; no GNU tool needed.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sfc-text29-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let root = fs::canonicalize(&path).unwrap();
        Self { root }
    }

    fn write(&self, name: &str, content: &[u8]) {
        let p = self.root.join(name);
        fs::write(p, content).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.root.join(name)).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn fixture(tag: &str) -> Scratch {
    let s = Scratch::new(tag);
    s.write("a.txt", b"hello\n");
    s.write("b.txt", b"AB\n");
    s
}

fn run_find(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_find"))
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn expect(out: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(
        out.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert_eq!(text(&out.stdout), stdout, "stderr: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), stderr, "stdout: {}", text(&out.stdout));
}

#[test]
fn printf_width_alignment_and_zero_padding() {
    let s = fixture("width");
    let out = run_find(
        &["./a.txt", "-printf", "%10p|%-6s|%05d|%#m|\n"],
        &s.root,
    );
    expect(&out, 0, "   ./a.txt|6     |00000|0644|\n", "");
    // '-' wins over '0', as in GNU printf: pad with spaces after the value.
    let out = run_find(&["./a.txt", "-printf", "%-08d|\n"], &s.root);
    expect(&out, 0, "0       |\n", "");
}

#[test]
fn printf_sign_flags() {
    let s = fixture("sign");
    let out = run_find(
        &["./a.txt", "-printf", "%+d|% d|%+p|%#s|\n"],
        &s.root,
    );
    expect(&out, 0, "+0| 0|./a.txt|6|\n", "");
}

#[test]
fn printf_precision_and_combined_width() {
    let s = fixture("precision");
    let out = run_find(
        &["./a.txt", "-printf", "%.3p|%10.3f|%-10.3f|%.0f|\n"],
        &s.root,
    );
    expect(&out, 0, "./a|       a.t|a.t       ||\n", "");
}

#[test]
fn printf_numeric_flags_are_selective() {
    let s = fixture("numeric");
    // GNU ignores 0 padding for %n/%s and sign flags for %n/%m/%s.
    let out = run_find(
        &["./a.txt", "-printf", "%08n|%+n|%08s|% m|\n"],
        &s.root,
    );
    expect(&out, 0, "       1|1|       6|644|\n", "");
}

#[test]
fn printf_control_escapes_and_octal() {
    let s = fixture("escapes");
    let out = run_find(
        &["./a.txt", "-printf", r"\a\b\f\v|\101|\\|\0|"],
        &s.root,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"\x07\x08\x0c\x0b|A|\\|\0|");
    assert!(out.stderr.is_empty(), "stderr: {}", text(&out.stderr));
}

#[test]
fn printf_stop_escape_truncates_current_format() {
    let s = fixture("stop");
    let out = run_find(&["./a.txt", "-printf", r"pre\cpost\n"], &s.root);
    expect(&out, 0, "pre", "");
    // \c only ends the current -printf format, not later actions.
    let out = run_find(
        &["./a.txt", "-printf", r"pre\c", "-printf", "%f\n"],
        &s.root,
    );
    expect(&out, 0, "prea.txt\n", "");
}

#[test]
fn printf_unknown_escape_warns_once_for_all_files() {
    let s = fixture("warn-escape");
    let out = run_find(&[".", "-type", "f", "-printf", r"\q|\n"], &s.root);
    let mut lines: Vec<String> = text(&out.stdout).lines().map(str::to_string).collect();
    lines.sort_unstable();
    assert_eq!(lines, vec![r"\q|", r"\q|"]);
    expect(&out, 0, &text(&out.stdout), "find: warning: unrecognized escape `\\q'\n");
}

#[test]
fn printf_unknown_conversion_warns_and_is_literal() {
    let s = fixture("warn-conv");
    let out = run_find(&["./a.txt", "-printf", "%e|\n"], &s.root);
    expect(
        &out,
        0,
        "%e|\n",
        "find: warning: unrecognized format directive `%e'\n",
    );
    // Flags in a GNU-unsupported order are treated as an unknown conversion.
    let out = run_find(&["./a.txt", "-printf", "%0+8d|\n"], &s.root);
    expect(
        &out,
        0,
        "%0+8d|\n",
        "find: warning: unrecognized format directive `%+'\n",
    );
}

#[test]
fn printf_bad_directive_and_unused_format_warn_at_parse_time() {
    let s = fixture("parse-warn");
    let out = run_find(&["./a.txt", "-printf", "%\\n|\n"], &s.root);
    expect(
        &out,
        0,
        "%\\n|\n",
        "find: warning: unrecognized format directive `%\\'\n",
    );
    let out = run_find(&["./a.txt", "-false", "-printf", r"\e|\n"], &s.root);
    expect(&out, 0, "", "find: warning: unrecognized escape `\\e'\n");
}

#[test]
fn fprintf_warns_once_and_writes_literal() {
    let s = fixture("fprintf");
    let out = run_find(
        &[".", "-type", "f", "-name", "*.txt", "-fprintf", "log", r"\q|\n"],
        &s.root,
    );
    expect(&out, 0, "", "find: warning: unrecognized escape `\\q'\n");
    let mut lines: Vec<String> = String::from_utf8_lossy(&s.read("log"))
        .lines()
        .map(str::to_string)
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, vec![r"\q|", r"\q|"]);
}

#[test]
fn printf_time_field_padding_and_invalid_field() {
    let s = fixture("time");
    let out = run_find(&["./a.txt", "-printf", "%15TY|%.2TY|%TQ|\n"], &s.root);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.is_empty(), "stderr: {}", text(&out.stderr));
    let line = text(&out.stdout);
    let fields: Vec<&str> = line.trim_end_matches('\n').split('|').collect();
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[0].len(), 15);
    assert!(fields[0].trim().chars().all(|c| c.is_ascii_digit()));
    assert_eq!(fields[1], "20");
    assert_eq!(fields[2], "%Q");
}
