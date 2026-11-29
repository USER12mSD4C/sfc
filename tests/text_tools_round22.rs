//! Round 22: GNU sed addressing compatibility (ranges, steps, /re/I).

use std::io::Write;
use std::process::{Command, Stdio};

const ABC: &[u8] = b"a\nb\nc\nd\ne\nf\ng\nh\n";

fn sed(args: &[&str], input: &[u8]) -> (Vec<u8>, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn sed");
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().expect("wait for sed");
    (
        out.stdout,
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn printed(script: &str, input: &[u8]) -> Vec<u8> {
    let (out, err, rc) = sed(&["-n", script], input);
    assert_eq!(rc, 0, "script {script}: stderr={err}");
    assert!(err.is_empty(), "script {script}: unexpected stderr {err}");
    out
}

#[test]
fn range_end_is_not_tested_on_the_start_line() {
    assert_eq!(
        printed("/a/,/a/p", b"x\na\ny\na\nz\n"),
        b"a\ny\na\n"
    );
    assert_eq!(
        printed("2,/b/p", b"x\nb\ny\nb\nz\n"),
        b"b\ny\nb\n"
    );
    // The start line is selected even when the end address matches it.
    assert_eq!(printed("1,/a/p", ABC), ABC);
}

#[test]
fn backwards_numeric_range_ends_after_the_start_line() {
    assert_eq!(printed("2,1p", ABC), b"b\n");
    assert_eq!(printed("5,2p", ABC), b"e\n");
    assert_eq!(printed("/c/,2p", ABC), b"c\n");
}

#[test]
fn zero_address_range_keeps_the_first_line_check() {
    // `0,/re/` starts at a virtual line 0, so line 1 can still end it.
    assert_eq!(printed("0,/b/p", ABC), b"a\nb\n");
    assert_eq!(printed("0,/a/p", ABC), b"a\n");
    assert_eq!(printed("0~0,/a/p", ABC), b"a\n");
}

#[test]
fn zero_step_addresses_select_only_the_named_line() {
    assert_eq!(printed("2~0p", ABC), b"b\n");
    assert_eq!(printed("1~0p", ABC), b"a\n");
    assert_eq!(printed("1,~0p", ABC), b"a\n");
    assert_eq!(printed("2,~0p", ABC), b"b\n");
    assert_eq!(printed("3,+0p", ABC), b"c\n");
    // Non-zero steps are unchanged.
    assert_eq!(printed("0~2p", ABC), b"b\nd\nf\nh\n");
    assert_eq!(printed("2~3p", ABC), b"b\ne\nh\n");
    assert_eq!(printed("3,~3p", ABC), b"c\nd\ne\nf\n");
}

#[test]
fn relative_and_step_to_addresses_are_invalid_first_addresses() {
    for script in ["~3p", "+2p", "~2!p", "~2,/b/p"] {
        let (out, err, rc) = sed(&["-n", script], ABC);
        assert!(out.is_empty(), "script {script}: unexpected output");
        assert_eq!(rc, 1, "script {script}");
        assert_eq!(
            err,
            "sed: -e expression #1, char 2: invalid usage of +N or ~N as first address\n",
            "script {script}"
        );
    }
}

#[test]
fn line_zero_diagnostics_use_gnu_expression_positions() {
    for (script, pos) in [("0p", 2), ("0~0p", 4), ("0,+2p", 5)] {
        let (out, err, rc) = sed(&["-n", script], ABC);
        assert!(out.is_empty(), "script {script}: unexpected output");
        assert_eq!(rc, 1, "script {script}");
        assert_eq!(
            err,
            format!("sed: -e expression #1, char {pos}: invalid usage of line address 0\n"),
            "script {script}"
        );
    }
}

#[test]
fn whitespace_between_numeric_address_tokens_is_ignored() {
    assert_eq!(printed(" 2 , 4 p", ABC), b"b\nc\nd\n");
    assert_eq!(printed("2 ,+1 p", ABC), b"b\nc\n");
}

#[test]
fn case_insensitive_addresses_handle_intervals_and_posix_classes() {
    let mixed = b"aa\nAA\naA\nAa\nfoo\n";
    let expected = b"aa\nAA\naA\nAa\n";
    assert_eq!(printed("/a\\{2\\}/Ip", mixed), expected);
    assert_eq!(printed("/a\\{1\\}/Ip", mixed), expected);
    assert_eq!(printed("/a\\{1,2\\}/Ip", mixed), expected);
    let (out, err, rc) = sed(&["-n", "-E", "/a{2}/Ip"], mixed);
    assert_eq!(rc, 0, "stderr={err}");
    assert!(err.is_empty());
    assert_eq!(out, expected);

    let cases = b"ab\nAB\ncd\nCD\nabcd\nABCD\n";
    assert_eq!(printed("/[[:upper:]]/Ip", cases), cases);
    assert_eq!(printed("/A/Ip", ABC), b"a\n");
}

#[test]
fn bre_interval_quantifiers_work_in_regex_commands() {
    let input = b"aa\nAa\naA\nAA\n";
    assert_eq!(printed("s/a\\{2\\}/X/p", input), b"X\n");
    assert_eq!(printed("s/[aA]\\{2\\}/X/p", input), b"X\nX\nX\nX\n");
    // Case-sensitive: `AA` has no lowercase `a` to match.
    assert_eq!(printed("s/a\\{1,2\\}/X/p", input), b"X\nAX\nXA\n");
}
