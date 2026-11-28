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
fn cut_characters() {
    let o = run(env!("CARGO_BIN_EXE_cut"), &["-c2-4"], b"abcdef\n");
    assert_eq!(out(&o), "bcd\n");
    let o = run(env!("CARGO_BIN_EXE_cut"), &["-c1,3,5"], b"abcdef\n");
    assert_eq!(out(&o), "ace\n");
}

#[test]
fn cut_complement() {
    let o = run(env!("CARGO_BIN_EXE_cut"), &["-d:", "-f2", "--complement"], b"a:b:c\n");
    assert_eq!(out(&o), "a:c\n");
    let o = run(env!("CARGO_BIN_EXE_cut"), &["-c2", "--complement"], b"abc\n");
    assert_eq!(out(&o), "ac\n");
}

#[test]
fn du_summarize_unreadable() {
    let o = run(env!("CARGO_BIN_EXE_du"), &["-sh", "/etc"], b"");
    assert!(o.status.success() || o.status.code() == Some(1));
    assert!(!out(&o).is_empty(), "du should produce a summary line");
    assert!(out(&o).contains("/etc"), "{}", out(&o));
}

#[test]
fn du_help() {
    let o = run(env!("CARGO_BIN_EXE_du"), &["--help"], b"");
    assert!(o.status.success());
    assert!(out(&o).contains("Usage:"));
}
