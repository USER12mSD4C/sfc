// Focused integration tests for util round 53: GNU-compatible expr behavior.
// Covers anchored BRE matching, interval/? quantifiers and regex diagnostics,
// arbitrary-precision integer arithmetic, byte-oriented string functions in
// the C locale, short-circuiting `|`/`&`, and contextual syntax errors.
use std::process::{Command, Output, Stdio};

fn expr_bin() -> &'static str {
    env!("CARGO_BIN_EXE_expr")
}

fn run(args: &[&str]) -> Output {
    Command::new(expr_bin())
        .args(args)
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

fn expect(args: &[&str], code: i32, out: &str, err: &str) {
    let result = run(args);
    assert_eq!(
        result.status.code(),
        Some(code),
        "{args:?}\nstdout: {}\nstderr: {}",
        text(&result.stdout),
        text(&result.stderr)
    );
    assert_eq!(text(&result.stdout), out, "{args:?}");
    assert_eq!(text(&result.stderr), err, "{args:?}");
}

#[test]
fn expr_regex_is_anchored_at_start_of_string() {
    expect(&["abcde", ":", "bcd"], 1, "0\n", "");
    expect(&["abcd", ":", r"b.*"], 1, "0\n", "");
    expect(&["match", "abcd", "bcd"], 1, "0\n", "");
    expect(&["aabb", ":", r"\(a\)\(b\)"], 1, "\n", "");
    expect(&["abc", ":", r"\(b\)"], 1, "\n", "");
    expect(&["abcde", ":", r"a.*"], 0, "5\n", "");
    expect(&["abc", ":", r"a\(b\)c"], 0, "b\n", "");
}

#[test]
fn expr_bre_quantifiers_intervals_and_alternation() {
    expect(&["aaa", ":", r"a\{2\}"], 0, "2\n", "");
    expect(&["aaa", ":", r"a\{1,2\}"], 0, "2\n", "");
    expect(&["ab", ":", r"ab\?"], 0, "2\n", "");
    expect(&["abc", ":", r"[a-c]\{2\}"], 0, "2\n", "");
    expect(&["abab", ":", r"\(ab\)\{2\}"], 0, "ab\n", "");
    expect(&["match", "aaaab", r"a\+"], 0, "4\n", "");
    expect(&["match", "abcabc", r"\(abc\)\1"], 0, "abc\n", "");
    expect(&["match", "abc", r"a\|x"], 0, "1\n", "");
}

#[test]
fn expr_invalid_bre_uses_gnu_wording_and_exit_two() {
    expect(&["abc", ":", "["], 2, "", "expr: Invalid regular expression\n");
    expect(&["abc", ":", r"a\"], 2, "", "expr: Trailing backslash\n");
    expect(&["abc", ":", r"\("], 2, "", "expr: Unmatched ( or \\(\n");
    expect(&["abc", ":", r"\)"], 2, "", "expr: Unmatched ) or \\)\n");
}

#[test]
fn expr_integer_syntax_and_arbitrary_precision_arithmetic() {
    expect(&["+5", "+", "1"], 2, "", "expr: non-integer argument\n");
    expect(
        &["9223372036854775807", "+", "1"],
        0,
        "9223372036854775808\n",
        "",
    );
    expect(
        &["99999999999999999999", "+", "1"],
        0,
        "100000000000000000000\n",
        "",
    );
    expect(
        &["99999999999999999999", "*", "99999999999999999999"],
        0,
        "9999999999999999999800000000000000000001\n",
        "",
    );
    expect(
        &["100000000000000000000", "/", "3"],
        0,
        "33333333333333333333\n",
        "",
    );
    expect(
        &["100000000000000000001", "%", "3"],
        0,
        "2\n",
        "",
    );
    expect(&["5", "/", "0"], 2, "", "expr: division by zero\n");
    expect(&["5", "%", "0"], 2, "", "expr: division by zero\n");
    expect(&["00"], 1, "00\n", "");
    expect(&["0"], 1, "0\n", "");
    expect(&["-5", "+", "1"], 0, "-4\n", "");
    expect(&["-5", "%", "3"], 0, "-2\n", "");
}

#[test]
fn expr_string_functions_are_byte_oriented_in_c_locale() {
    expect(&["length", "é"], 0, "2\n", "");
    expect(&["index", "éa", "a"], 0, "3\n", "");
    let result = run(&["substr", "éabcd", "2", "2"]);
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(result.stdout, b"\xa9a\n");
    expect(&["length", "abc"], 0, "3\n", "");
    expect(&["index", "abcd", "bc"], 0, "2\n", "");
    expect(&["substr", "abcde", "2", "3"], 0, "bcd\n", "");
}

#[test]
fn expr_logical_operators_skip_rhs_evaluation_but_still_parse_it() {
    expect(&["0", "&", "x", "+", "1"], 1, "0\n", "");
    expect(&["1", "|", "x", "+", "1"], 0, "1\n", "");
    expect(&["1", "&", "x", "+", "1"], 2, "", "expr: non-integer argument\n");
    expect(&["0", "|", "x", "+", "1"], 2, "", "expr: non-integer argument\n");
    expect(&["1", "|", "2", "3"], 2, "", "expr: syntax error: unexpected argument '3'\n");
}

#[test]
fn expr_syntax_errors_include_token_context() {
    expect(
        &["1", "2"],
        2,
        "",
        "expr: syntax error: unexpected argument '2'\n",
    );
    expect(
        &["1", "+"],
        2,
        "",
        "expr: syntax error: missing argument after '+'\n",
    );
    expect(&[")"], 2, "", "expr: syntax error: unexpected ')'\n");
    expect(
        &["substr", "abcde", "1"],
        2,
        "",
        "expr: syntax error: missing argument after '1'\n",
    );
    expect(
        &["(", "1"],
        2,
        "",
        "expr: syntax error: expecting ')' after '1'\n",
    );
}
