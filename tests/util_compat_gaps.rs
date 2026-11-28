use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|_| panic!("failed to spawn {}", bin));
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

#[test]
fn nl_start_and_increment() {
    let o = run(env!("CARGO_BIN_EXE_nl"), &["-ba", "-v5"], b"x\ny\n");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(out(&o), "     5\tx\n     6\ty\n");
    let o = run(env!("CARGO_BIN_EXE_nl"), &["-ba", "-i2"], b"x\ny\nz\n");
    assert_eq!(out(&o), "     1\tx\n     3\ty\n     5\tz\n");
}

#[test]
fn nl_regex_with_class_and_star() {
    let o = run(
        env!("CARGO_BIN_EXE_nl"),
        &["-bp[A-Z][A-Z]*:"],
        b"INTRO:\nx\nDETAILS:\ny\n",
    );
    assert_eq!(out(&o), "     1\tINTRO:\n       x\n     2\tDETAILS:\n       y\n");
}

#[test]
fn fmt_split_only_preserves_spaces() {
    let o = run(env!("CARGO_BIN_EXE_fmt"), &["-s", "-w", "20"], b"a   b    c\n");
    assert_eq!(out(&o), "a   b    c\n");
    let o = run(env!("CARGO_BIN_EXE_fmt"), &["-w", "20"], b"a\tb\tc\td\te\tf\n");
    assert_eq!(out(&o), "a\tb\tc\nd\te\tf\n");
}

#[test]
fn expr_regex_extensions() {
    let o = run(env!("CARGO_BIN_EXE_expr"), &["match", "abcabc", "\\(abc\\)\\1"], b"");
    assert_eq!(out(&o), "abc\n");
    let o = run(env!("CARGO_BIN_EXE_expr"), &["match", "aaaab", "a\\+"], b"");
    assert_eq!(out(&o), "4\n");
    let o = run(env!("CARGO_BIN_EXE_expr"), &["match", "abc", "a\\|x"], b"");
    assert_eq!(out(&o), "1\n");
}

#[test]
fn ptx_gnu_format_and_flags() {
    let o = run(
        env!("CARGO_BIN_EXE_ptx"),
        &["-w", "40", "-G"],
        b"one two three\nfour five six\n",
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = out(&o);
    assert!(text.contains(".xx \"\" \"one\" \"two three\" \"\""), "{text}");
    assert!(text.contains(".xx \"\" \"four\" \"five six\" \"\""), "{text}");

    let o = run(env!("CARGO_BIN_EXE_ptx"), &["-w", "40", "-t"], b"one two three\n");
    assert!(o.status.success());
    let o = run(env!("CARGO_BIN_EXE_ptx"), &["-w", "40", "-A"], b"one two\n");
    assert!(out(&o).contains(":1: "));
}
