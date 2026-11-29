use std::io::Write;
use std::process::{Command, Stdio};

fn sed(args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

#[test]
fn sed_e_consumes_the_rest_of_the_script_line() {
    // GNU sed treats `;d` as the shell command argument of `e`, so the
    // pattern space is printed by auto-print; it is not a separate `d`.
    assert_eq!(sed(&["e;d"], b"true\n"), b"true\n");
    assert_eq!(sed(&["e;N"], b"true\n"), b"true\n");
    assert_eq!(sed(&["e;p"], b"true\n"), b"true\n");
}

#[test]
fn sed_e_without_argument_executes_pattern_space() {
    assert_eq!(sed(&["e"], b"echo hi\n"), b"hi\n");
    assert_eq!(sed(&["e echo ok"], b"ignored\n"), b"ok\nignored\n");
}
