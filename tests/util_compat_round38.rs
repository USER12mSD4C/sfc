use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    let base = env!("CARGO_BIN_EXE_iconv")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join("iconv")
}

fn run(args: &[&str], input: &[u8]) -> (Vec<u8>, String, i32) {
    let mut child = Command::new(bin())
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
fn iconv_converts_encodings() {
    let (out, _, rc) = run(&["-f", "UTF-8", "-t", "ISO-8859-1"], "caf\u{e9}\n".as_bytes());
    assert_eq!(rc, 0);
    assert_eq!(out, b"caf\xe9\n");
    let (out, _, rc) = run(&["-f", "ISO-8859-1", "-t", "UTF-8"], b"caf\xe9\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "caf\u{e9}\n".as_bytes());
}

#[test]
fn iconv_reports_invalid_input() {
    let (out, err, rc) = run(&["-f", "UTF-8", "-t", "ASCII"], b"\xff");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert!(err.contains("illegal input sequence"), "got {:?}", err);
}
