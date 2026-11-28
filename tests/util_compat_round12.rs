use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, input: &[u8], args: &[&str]) -> Output {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|_| panic!("failed to spawn {bin}"));
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(bin: &str, input: &[u8], args: &[&str]) -> String {
    let out = run(bin, input, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn expand_initial_only_converts_leading_tabs() {
    assert_eq!(stdout(env!("CARGO_BIN_EXE_expand"), b"    alpha\n\tbeta\n", &["-i"]), "    alpha\n        beta\n");
    assert_eq!(
        stdout(env!("CARGO_BIN_EXE_expand"), b"\talpha\tbeta\n", &["--initial"]),
        "        alpha\tbeta\n"
    );
}

#[test]
fn expand_tab_still_works_without_initial() {
    assert_eq!(stdout(env!("CARGO_BIN_EXE_expand"), b"a\tb\n", &["-t", "4"]), "a   b\n");
}

#[test]
fn numfmt_uses_curly_quotes_for_bad_numbers() {
    let out = run(env!("CARGO_BIN_EXE_numfmt"), b"abc\n", &["--to=si"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid number: ‘abc’"));
}
