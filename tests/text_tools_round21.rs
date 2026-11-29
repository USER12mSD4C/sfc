//! Round 21: awk string-literal escape handling regression guard.

use std::io::Write;
use std::process::{Command, Stdio};

fn run_awk(prog: &str, input: &[u8]) -> (String, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_awk"))
        .arg(prog)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn awk");
    let _ = child.stdin.take().unwrap().write_all(input);
    let out = child.wait_with_output().expect("wait for awk");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn unknown_string_escape_drops_backslash() {
    let (out, err, rc) = run_awk(r#"{sub(/a/,"&\&X");print}"#, b"aa\nbb\ncc\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "aaXa\nbb\ncc\n");
    assert_eq!(
        err,
        "awk: cmd. line:1: warning: escape sequence `\\&' treated as plain `&'\n"
    );
}

#[test]
fn unknown_string_escape_warns_once_per_character() {
    let (out, err, rc) = run_awk(r#"BEGIN{print "\z\z"}"#, b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "zz\n");
    assert_eq!(
        err,
        "awk: cmd. line:1: warning: escape sequence `\\z' treated as plain `z'\n"
    );
}

#[test]
fn doubled_backslash_still_escapes_ampersand_in_replacement() {
    // Round 18 semantics: the string literal `"\\&"` yields `\&`, which the
    // replacement formatter must treat as a literal `&`.
    let (out, err, rc) = run_awk(r#"BEGIN{s="foo";gsub(/o/,"\\&",s);print s}"#, b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "f&&\n");
    assert!(err.is_empty(), "unexpected stderr: {err}");
}

#[test]
fn assignment_escape_warning_uses_plain_awk_prefix() {
    let out = Command::new(env!("CARGO_BIN_EXE_awk"))
        .args(["-v", r"x=a\&b", "BEGIN{print x}"])
        .output()
        .expect("run awk");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "a&b\n");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "awk: warning: escape sequence `\\&' treated as plain `&'\n"
    );
}

#[test]
fn octal_string_escapes_use_up_to_three_digits() {
    let (out, err, rc) = run_awk(r#"BEGIN{printf "[%s][%s][%s]", "\1011", "\08", "\0"}"#, b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "[A1][\u{0}8][\u{0}]");
    assert!(err.is_empty(), "unexpected stderr: {err}");
}

#[test]
fn slash_escape_warns_like_other_unknown_escapes() {
    let (out, err, rc) = run_awk(r#"BEGIN{print "a\/b"}"#, b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "a/b\n");
    assert_eq!(
        err,
        "awk: cmd. line:1: warning: escape sequence `\\/' treated as plain `/'\n"
    );
}

#[test]
fn standard_string_escapes_are_preserved() {
    let (out, err, rc) = run_awk(r#"BEGIN{printf "%s", "a\tb\nc\\d\"e"}"#, b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "a\tb\nc\\d\"e");
    assert!(err.is_empty(), "unexpected stderr: {err}");
}
