// Focused integration tests for util round 48: GNU-compatible head/tail NUM
// parsing, diagnostics and header-mode handling.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn head_bin() -> &'static str {
    env!("CARGO_BIN_EXE_head")
}

fn tail_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tail")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u48-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(bin: &str, args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A utility may exit before consuming all of a short piped stdin; the
    // resulting broken pipe is not a test failure.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn stderr_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn head_accepts_gnu_suffixes_and_saturates_overflow() {
    let dir = temp_dir("head-suffix");
    for args in [
        vec!["-c", "2b"],
        vec!["-c", "1KB"],
        vec!["-c", "999999999999999999999999"],
    ] {
        let out = run(head_bin(), &args, b"abcdef", &dir);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr_text(&out));
        assert_eq!(stdout_text(&out), "abcdef", "{args:?}");
        assert!(out.stderr.is_empty(), "{args:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn head_preserves_negative_zero_and_whitespace_counts() {
    let dir = temp_dir("head-sign");
    let out = run(head_bin(), &["-n", "-1K"], b"a\nb\nc\n", &dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout_text(&out), "");
    let out = run(head_bin(), &["-c", "-1K"], b"abcdef", &dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout_text(&out), "");
    let out = run(head_bin(), &["-n", " 2"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout_text(&out), "a\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn head_invalid_numbers_use_gnu_wording() {
    let dir = temp_dir("head-invalid");
    let cases = [
        (vec!["-c", "0x10"], "head: invalid number of bytes: '0x10'\n"),
        (vec!["-c", "1.5K"], "head: invalid number of bytes: '1.5K'\n"),
        (vec!["-c", "1KK"], "head: invalid number of bytes: '1KK'\n"),
        (vec!["-n", "x"], "head: invalid number of lines: 'x'\n"),
        (vec!["-c", "x"], "head: invalid number of bytes: 'x'\n"),
    ];
    for (args, expected) in cases {
        let out = run(head_bin(), &args, b"abcdef\n", &dir);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(stderr_text(&out), expected, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn head_missing_operand_and_long_forms() {
    let dir = temp_dir("head-long");
    let out = run(head_bin(), &["-n"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "head: option requires an argument -- 'n'\nTry 'head --help' for more information.\n"
    );
    let out = run(head_bin(), &["-c"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "head: option requires an argument -- 'c'\nTry 'head --help' for more information.\n"
    );
    let out = run(head_bin(), &["--lines"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "head: option '--lines' requires an argument\nTry 'head --help' for more information.\n"
    );
    let out = run(head_bin(), &["--bytes=3"], b"abcdef", &dir);
    assert_eq!(stdout_text(&out), "abc");
    let out = run(head_bin(), &["--lines=2"], b"a\nb\nc\n", &dir);
    assert_eq!(stdout_text(&out), "a\nb\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn head_header_mode_last_wins_and_open_error() {
    let dir = temp_dir("head-headers");
    fs::write(dir.join("f"), "a\n").unwrap();
    let out = run(head_bin(), &["-v", "-q", "f"], b"", &dir);
    assert_eq!(stdout_text(&out), "a\n");
    let out = run(head_bin(), &["-q", "-v", "f"], b"", &dir);
    assert_eq!(stdout_text(&out), "==> f <==\na\n");
    let out = run(head_bin(), &["-n1", "missing", "f"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout_text(&out), "==> f <==\na\n");
    assert_eq!(
        stderr_text(&out),
        "head: cannot open 'missing' for reading: No such file or directory\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_accepts_gnu_suffixes_and_saturates_overflow() {
    let dir = temp_dir("tail-suffix");
    for args in [
        vec!["-c", "2b"],
        vec!["-c", "1KB"],
        vec!["-c", "999999999999999999999999"],
    ] {
        let out = run(tail_bin(), &args, b"abcdef", &dir);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr_text(&out));
        assert_eq!(stdout_text(&out), "abcdef", "{args:?}");
        assert!(out.stderr.is_empty(), "{args:?}");
    }
    let out = run(tail_bin(), &["-n", "+2K"], b"a\nb\nc\n", &dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout_text(&out), "");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_invalid_numbers_use_gnu_wording() {
    let dir = temp_dir("tail-invalid");
    let cases = [
        (vec!["-c", "0x10"], "tail: invalid number of bytes: '0x10'\n"),
        (vec!["-c", "1KK"], "tail: invalid number of bytes: '1KK'\n"),
        (vec!["-n", "x"], "tail: invalid number of lines: 'x'\n"),
        (vec!["-c", "x"], "tail: invalid number of bytes: 'x'\n"),
    ];
    for (args, expected) in cases {
        let out = run(tail_bin(), &args, b"abcdef\n", &dir);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert_eq!(stderr_text(&out), expected, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_missing_operand_and_long_forms() {
    let dir = temp_dir("tail-long");
    let out = run(tail_bin(), &["-n"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "tail: option requires an argument -- 'n'\nTry 'tail --help' for more information.\n"
    );
    let out = run(tail_bin(), &["-c"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "tail: option requires an argument -- 'c'\nTry 'tail --help' for more information.\n"
    );
    let out = run(tail_bin(), &["--lines"], b"a\n", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "tail: option '--lines' requires an argument\nTry 'tail --help' for more information.\n"
    );
    let out = run(tail_bin(), &["--bytes=3"], b"abcdef", &dir);
    assert_eq!(stdout_text(&out), "def");
    let out = run(tail_bin(), &["--lines=2"], b"a\nb\nc\n", &dir);
    assert_eq!(stdout_text(&out), "b\nc\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_invalid_follow_argument_lists_valid_arguments() {
    let dir = temp_dir("tail-follow");
    let out = run(tail_bin(), &["--follow=bogus"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "tail: invalid argument 'bogus' for '--follow'\n\
         Valid arguments are:\n  - 'descriptor'\n  - 'name'\n\
         Try 'tail --help' for more information.\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_header_mode_last_wins_and_no_files_diagnostic() {
    let dir = temp_dir("tail-headers");
    fs::write(dir.join("f"), "a\n").unwrap();
    let out = run(tail_bin(), &["-v", "-q", "f"], b"", &dir);
    assert_eq!(stdout_text(&out), "a\n");
    let out = run(tail_bin(), &["-q", "-v", "f"], b"", &dir);
    assert_eq!(stdout_text(&out), "==> f <==\na\n");
    let out = run(tail_bin(), &["no1", "no2"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "tail: cannot open 'no1' for reading: No such file or directory\n\
         tail: cannot open 'no2' for reading: No such file or directory\n"
    );
    let out = run(tail_bin(), &["-f", "no1"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_text(&out).contains("tail: no files remaining\n"));
    let _ = fs::remove_dir_all(&dir);
}
