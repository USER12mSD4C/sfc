//! Round 32: POSIX ERE/BRE leftmost-longest matching in sed and the shared
//! regex engine. Perl mode must remain leftmost-first. Self-contained; uses
//! only the built binaries and the public `sfc::regex` API.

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
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

/// Capture slots are stored as zero-width start/end marks; combine a pair
/// into the half-open span used by `char_ranges_to_bytes`.
fn span(caps: &[Option<(usize, usize)>], group: usize) -> Option<(usize, usize)> {
    match (caps[2 * group], caps[2 * group + 1]) {
        (Some((start, _)), Some((end, _))) => Some((start, end)),
        _ => None,
    }
}

fn sed(args: &[&str], input: &[u8]) -> String {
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

#[test]
fn ere_alternation_prefers_longest_match() {
    for (script, input, expected) in [
        ("s/a|ab/X/", "ab\n", "X\n"),
        ("s/a|ab/X/g", "ab\n", "X\n"),
        ("s/foo|foobar/X/", "foobar\n", "X\n"),
        ("s/(foo|foobar)/X/", "foobar\n", "X\n"),
        ("s/a|ab|abc/X/", "abc\n", "X\n"),
        ("s/a.|abc/X/", "abc\n", "X\n"),
        ("s/[0-9]|[0-9][0-9]/X/g", "1234\n", "XX\n"),
        ("s/cat|category/X/g", "category\n", "X\n"),
        ("s/^(a|ab)/X/", "ab\n", "X\n"),
        ("s/ab*|abc/X/", "abc\n", "X\n"),
        ("s/a{1}|a{2}/X/", "aa\n", "X\n"),
    ] {
        assert_eq!(
            sed(&["-E", script], input.as_bytes()),
            expected,
            "script={script:?}"
        );
    }
}

#[test]
fn ere_longest_match_updates_captures_and_backrefs() {
    assert_eq!(
        sed(&["-E", r"s/(a|ab)(c|cd)/[\1][\2]/"], b"abcd\n"),
        "[ab][cd]\n"
    );
    assert_eq!(sed(&["-E", r"s/(x|xy)(y|z)/X/"], b"xyz\n"), "X\n");
    assert_eq!(sed(&["-E", r"s/(a|aa)\1/X/"], b"aaaa\n"), "X\n");
    assert_eq!(
        sed(&["-E", r"s/(a|ab)|(abc)/[\1][\2]/"], b"abc\n"),
        "[][abc]\n"
    );
    assert_eq!(sed(&["-E", r"s/(a|ab)\1/X/"], b"aaa\n"), "Xa\n");
}

#[test]
fn bre_alternation_prefers_longest_match() {
    assert_eq!(sed(&["s/foo\\|foobar/X/"], b"foobar\n"), "X\n");
    assert_eq!(sed(&["s/cat\\|category/X/"], b"category\n"), "X\n");
    assert_eq!(sed(&[r"s/\(a\|aa\)\1/X/"], b"aaaa\n"), "X\n");
    assert_eq!(sed(&["s/a\\|ab/X/g"], b"ab\n"), "X\n");
}

#[test]
fn leftmost_start_wins_over_a_longer_later_match() {
    let caps = Regex::new("a|bc", Mode::Ere).unwrap().find("abc").unwrap();
    assert_eq!(span(&caps, 0), Some((0, 1)));
    let caps = Regex::new("ab|a", Mode::Ere).unwrap().find("xab").unwrap();
    assert_eq!(span(&caps, 0), Some((1, 3)));
    assert_eq!(sed(&["-E", "s/a|bc/X/"], b"abc\n"), "Xbc\n");
}

#[test]
fn posix_ties_keep_first_branch() {
    let caps = Regex::new("(a|ab)(bc|c)", Mode::Ere)
        .unwrap()
        .find("abc")
        .unwrap();
    assert_eq!(span(&caps, 0), Some((0, 3)));
    assert_eq!(span(&caps, 1), Some((0, 1)));
    assert_eq!(span(&caps, 2), Some((1, 3)));
    assert_eq!(
        sed(&["-E", r"s/(a|ab)(bc|c)/[\1][\2]/"], b"abc\n"),
        "[a][bc]\n"
    );
}

#[test]
fn perl_mode_stays_leftmost_first() {
    let re = Regex::new("a|ab", Mode::Perl).unwrap();
    assert_eq!(span(&re.find("ab").unwrap(), 0), Some((0, 1)));
    let caps = Regex::new("(a|ab)", Mode::Perl).unwrap().find("ab").unwrap();
    assert_eq!(span(&caps, 0), Some((0, 1)));
    assert_eq!(span(&caps, 1), Some((0, 1)));
}
