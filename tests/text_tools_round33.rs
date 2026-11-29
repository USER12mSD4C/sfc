//! Round 33: GNU-compatible ERE quantifier placement and interval validation.
//! Self-contained; compares the built tools against fixed expected output and
//! exercises the shared regex engine's structured errors directly.

use sfc::regex::{Mode, Regex};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run_sed(args: &[&str], input: &[u8]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sed"));
    cmd.args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    // The tool may reject the script before reading stdin; ignore EPIPE.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn run_grep(args: &[&str], input: &[u8]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_grep"));
    cmd.args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    // The tool may reject the script before reading stdin; ignore EPIPE.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn sed_ok(args: &[&str], input: &[u8]) -> String {
    let out = run_sed(args, input);
    assert_eq!(
        out.status.code(),
        Some(0),
        "args={args:?}: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "args={args:?}: unexpected stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn sed_error(script: &str, char: usize, message: &str) {
    let out = run_sed(&["-E", script], b"a\n");
    assert_eq!(out.status.code(), Some(1), "script={script:?}");
    assert!(out.stdout.is_empty(), "script={script:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("sed: -e expression #1, char {char}: {message}\n"),
        "script={script:?}"
    );
}

fn grep_error(pattern: &str, message: &str) {
    let out = run_grep(&["-E", pattern], b"aa\n");
    assert_eq!(out.status.code(), Some(2), "pattern={pattern:?}");
    assert!(out.stdout.is_empty(), "pattern={pattern:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("grep: {message}\n"),
        "pattern={pattern:?}"
    );
}

#[test]
fn ere_rejects_leading_quantifiers_with_gnu_position() {
    for (script, char) in [
        ("s/*a/X/", 7),
        ("s/+a/X/", 7),
        ("s/?a/X/", 7),
        ("s/{2}a/X/", 9),
        ("s/(+a)/X/", 9),
        ("s/a|*b/X/", 9),
    ] {
        sed_error(script, char, "Invalid preceding regular expression");
    }
}

#[test]
fn ere_rejects_reversed_and_malformed_intervals() {
    for (script, char, message) in [
        ("s/a{3,2}/X/", 11, "Invalid content of \\{\\}"),
        ("s/a{2,1}/X/", 11, "Invalid content of \\{\\}"),
        ("s/a{1,0}/X/", 11, "Invalid content of \\{\\}"),
        ("s/a{3,1}/X/", 11, "Invalid content of \\{\\}"),
        ("s/a{4,3,2}/X/", 13, "Invalid content of \\{\\}"),
        ("s/a{}/X/", 8, "Invalid content of \\{\\}"),
        ("s/a{x}/X/", 9, "Invalid content of \\{\\}"),
        ("s/a{2,x}/X/", 11, "Invalid content of \\{\\}"),
        ("s/a{2,/X/", 9, "Unmatched \\{"),
        ("s/a{2/X/", 8, "Unmatched \\{"),
    ] {
        sed_error(script, char, message);
    }
}

#[test]
fn ere_rejects_quantifiers_on_anchors() {
    for (script, char) in [
        ("s/^*/X/", 7),
        ("s/^+a/X/", 8),
        ("s/$?/X/", 7),
        ("s/^{2}/X/", 9),
    ] {
        sed_error(script, char, "Invalid preceding regular expression");
    }
}

#[test]
fn ere_second_quantifier_is_nested_repetition() {
    for (script, expected) in [
        ("s/a**/X/", "X\nX\nXb\n"),
        ("s/a++/X/", "X\nX\nb\n"),
        ("s/a*+/X/", "X\nX\nXb\n"),
        ("s/a{2}*/X/", "Xa\nX\nXb\n"),
        ("s/a+?/X/", "X\nX\nXb\n"),
        ("s/a{2,3}?/X/", "Xa\nXa\nXb\n"),
    ] {
        assert_eq!(
            sed_ok(&["-E", script], b"a\naaaa\nb\n"),
            expected,
            "script={script:?}"
        );
    }
    assert_eq!(
        sed_ok(&["-E", "s/a{2}{3}/X/"], b"aaaaaa\nb\n"),
        "X\nb\n"
    );
}

#[test]
fn grep_ere_reports_interval_errors_without_extra_prefix() {
    grep_error("a{3,2}", "Invalid content of \\{\\}");
    grep_error("a{2,1}", "Invalid content of \\{\\}");
    grep_error("a{}", "Invalid content of \\{\\}");
}

#[test]
fn parser_errors_carry_character_offsets() {
    for (pattern, pos, message) in [
        ("*a", 0, "Invalid preceding regular expression"),
        ("{2}a", 0, "Invalid preceding regular expression"),
        ("^*", 1, "Invalid preceding regular expression"),
        ("a{3,2}", 1, "Invalid content of \\{\\}"),
        ("a{2", 1, "Unmatched \\{"),
    ] {
        let err = Regex::compile_strict(pattern, Mode::Ere)
            .err()
            .expect("pattern should fail strict compilation");
        assert_eq!(err.pos, pos, "pattern={pattern:?}");
        assert_eq!(err.message, message, "pattern={pattern:?}");
    }
}

#[test]
fn grep_keeps_lenient_brace_fallback_for_non_intervals() {
    for pattern in ["a{", "a{2", "a{2,", "a{x}", "a{2,x}", "a{,2}"] {
        assert!(
            Regex::compile(pattern, Mode::Ere).is_ok(),
            "grep-style pattern {pattern:?} should compile"
        );
    }
    assert!(Regex::compile("a{}", Mode::Ere).is_err());
    assert!(Regex::compile("a{3,2}", Mode::Ere).is_err());
}

#[test]
fn bre_quantifier_after_anchor_is_literal() {
    assert_eq!(sed_ok(&[r"s/^*/X/"], b"*abc\nabc\n"), "Xabc\nabc\n");
    assert_eq!(sed_ok(&[r"s/^+/X/"], b"+abc\nabc\n"), "Xabc\nabc\n");
    assert_eq!(sed_ok(&[r"s/a**/X/"], b"aaa\n"), "X\n");
}

#[test]
fn valid_quantifiers_and_bre_intervals_still_work() {
    for (script, expected) in [
        ("s/a{2,3}/X/", "Xa\n"),
        ("s/a{2,}/X/", "X\n"),
        ("s/a*/X/", "X\n"),
        ("s/a+/X/", "X\n"),
        ("s/a?/X/", "Xaaa\n"),
        ("s/a*?/X/", "X\nXb\n"),
    ] {
        assert_eq!(
            sed_ok(&["-E", script], if script == "s/a*?/X/" { b"aaaa\nb\n" } else { b"aaaa\n" }),
            expected,
            "script={script:?}"
        );
    }
    assert_eq!(sed_ok(&[r"s/a\{2\}/X/"], b"aaa\n"), "Xa\n");
    assert_eq!(sed_ok(&[r"s/a\{1,2\}/X/"], b"aaa\n"), "Xa\n");
}
