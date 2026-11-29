// Focused integration tests for util round 49: GNU-compatible tr SET parsing.
// Covers octal escapes, [=CHAR=] equivalence classes, [c*N] repeat validation,
// and the -C complement alias.
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn tr_bin() -> &'static str {
    env!("CARGO_BIN_EXE_tr")
}


fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(tr_bin())
        .args(args)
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

fn expect_ok(args: &[&str], input: &[u8], expected: &[u8]) {
    let out = run(args, input);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {}", stderr_text(&out));
    assert!(out.stderr.is_empty(), "{args:?}: {}", stderr_text(&out));
    assert_eq!(out.stdout, expected, "{args:?}");
}

#[test]
fn tr_octal_escapes_translate_and_delete() {
    expect_ok(&[r"\101", "X"], b"ABC", b"XBC");
    expect_ok(&[r"\141", "X"], b"abc", b"Xbc");
    expect_ok(&[r"\40", "X"], b"a b", b"aXb");
    expect_ok(&["a", r"\101"], b"a", b"A");
    expect_ok(&["a", r"\40"], b"a", b" ");
    expect_ok(&["-d", r"\101"], b"ABC", b"BC");
    expect_ok(&["-d", r"\12"], b"a\nb", b"ab");
}

#[test]
fn tr_octal_escapes_squeeze_range_complement() {
    expect_ok(&["-s", r"\101"], b"AAA", b"A");
    expect_ok(&[r"\141-\143", "X"], b"abc", b"XXX");
    expect_ok(&["-c", r"\141", r"\101"], b"a1b2", b"aAAA");
    expect_ok(&[r"\101\102\103", "xyz"], b"ABC", b"xyz");
    expect_ok(&[r"\141B", "XY"], b"aB", b"XY");
}

#[test]
fn tr_octal_is_limited_to_three_digits_and_hex_is_literal() {
    // \0101 is octal 010 (backspace) followed by a literal '1', so no 'A' in
    // SET1 and the input passes through unchanged.
    expect_ok(&[r"\0101", "X"], b"ABC", b"ABC");
    // GNU coreutils 9.11 has no \xHH escape: \x61 is the three bytes x, 6, 1.
    expect_ok(&[r"\x61", "Z"], b"abc", b"abc");
    expect_ok(&[r"\0", "X"], b"a\0b", b"aXb");
    expect_ok(&[r"\000", "X"], b"a\0b", b"aXb");
    expect_ok(&[r"\177", "X"], b"a\x7fb", b"aXb");
}

#[test]
fn tr_equivalence_classes_expand_to_single_characters() {
    expect_ok(&["[=a=]", "X"], b"aA[]=1", b"XA[]=1");
    expect_ok(&["[=0=]", "Q"], b"aA[]=1", b"aA[]=1");
    expect_ok(&["[=A=]", "X"], b"aA[]=1", b"aX[]=1");
    expect_ok(&["-d", "[=a=]"], b"aA[]=", b"A[]=");
    expect_ok(&["-s", "[=a=]"], b"aa[]==", b"a[]==");
    expect_ok(&["[=a=][=b=]", "XY"], b"ab=]", b"XY=]");
    expect_ok(&["[[=A=]]", "Z"], b"A[]=", b"ZZZ=");
}

#[test]
fn tr_equivalence_class_is_not_a_range_endpoint() {
    // GNU treats the '-' between two equivalence classes as a literal byte.
    expect_ok(&["[=a=]-[=c=]", "X"], b"a-c", b"XXX");
    expect_ok(&["[=a=]-c", "X"], b"abcd-", b"XbXdX");
}

#[test]
fn tr_repeat_rejects_set1_and_parses_octal_count_in_set2() {
    for set in ["[a*0]", "[a*]", "[a*2]"] {
        let out = run(&[set, "XY"], b"ab");
        assert_eq!(out.status.code(), Some(1), "{set}");
        assert!(out.stdout.is_empty(), "{set}");
        assert_eq!(
            stderr_text(&out),
            "tr: the [c*] repeat construct may not appear in string1\n",
            "{set}"
        );
    }
    // Octal count 010 == 8: with -t SET1 is truncated to eight characters.
    expect_ok(&["-t", "abcdefghij", "[x*010]"], b"abcdefghij", b"xxxxxxxxij");
    expect_ok(&["-t", "abcdefghij", "[x*10]"], b"abcdefghij", b"xxxxxxxxxx");
    expect_ok(&["a", "[x*]"], b"ab", b"xb");
}

#[test]
fn tr_complement_alias_dash_c_and_combined_short_options() {
    // -C alone is a complement translation needing a second string.
    let out = run(&["-C", "[:digit:]"], b"abc123");
    assert_eq!(out.status.code(), Some(1));
    // sfc prints its absolute argv[0] in the --help hint; only compare the
    // stable diagnostic prefix here.
    let err = stderr_text(&out);
    assert!(
        err.starts_with(
            "tr: missing operand after '[:digit:]'\n\
             Two strings must be given when translating.\n"
        ),
        "{err}"
    );
    assert!(err.contains("--help' for more information.\n"), "{err}");
    expect_ok(&["-C", "-d", "[:digit:]"], b"abc123", b"123");
    expect_ok(&["-C", "a", "X"], b"a1", b"aX");
    expect_ok(&["-Cs", "a", "X"], b"aab", b"aaX");
}

#[test]
fn tr_invalid_character_class_is_an_error() {
    let out = run(&["[:bogus:]", "X"], b"a");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(stderr_text(&out), "tr: invalid character class 'bogus'\n");
    let out = run(&["[:z:]-[ :]", "X"], b"a");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr_text(&out), "tr: invalid character class 'z'\n");
}
