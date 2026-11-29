use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: &[u8]) -> (Vec<u8>, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_base32"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.stdout,
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn base32_writes_decoded_prefix_before_error() {
    let (out, err, rc) = run(&["-di"], b"MFRGG===GARBAGE");
    assert_eq!(rc, 1);
    assert_eq!(out, b"abc0\"\x10\x18");
    assert_eq!(err, "base32: invalid input\n");
}
