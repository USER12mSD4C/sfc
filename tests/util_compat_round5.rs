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
fn cut_output_delimiter() {
    let o = run(
        env!("CARGO_BIN_EXE_cut"),
        &["-d:", "-f1,3", "--output-delimiter=,"],
        b"a:b:c\n",
    );
    assert_eq!(out(&o), "a,c\n");
}

#[test]
fn sort_ignore_case_and_blanks() {
    let o = run(env!("CARGO_BIN_EXE_sort"), &["-f"], b"B\na\nC\n");
    assert_eq!(out(&o), "a\nB\nC\n");
    let o = run(env!("CARGO_BIN_EXE_sort"), &["-b"], b" b\na\n");
    assert_eq!(out(&o), "a\n b\n");
}

#[test]
fn sort_check_reports_disorder() {
    let o = run(env!("CARGO_BIN_EXE_sort"), &["-c"], b"a\nb\n");
    assert!(o.status.success());
    assert_eq!(out(&o), "");
    let o = run(env!("CARGO_BIN_EXE_sort"), &["-c"], b"b\na\n");
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("disorder"));
}

#[test]
fn paste_multiple_stdin_operands() {
    let o = run(env!("CARGO_BIN_EXE_paste"), &["-", "-"], b"a\nb\n");
    assert_eq!(out(&o), "a\tb\n");
}

#[test]
fn numfmt_field_with_delimiter() {
    let o = run(
        env!("CARGO_BIN_EXE_numfmt"),
        &["--field", "2", "-d:", "--to=iec"],
        b"x:1024\n",
    );
    assert_eq!(out(&o), "x:1.0K\n");
}
