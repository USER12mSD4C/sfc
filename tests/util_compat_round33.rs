use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_b2sum")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(args: &[&str], stdin: &[u8]) -> (String, String, i32) {
    let mut child = Command::new(bin("b2sum"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn blake2b_abc() {
    let (out, _, rc) = run(&[], b"abc");
    assert_eq!(rc, 0);
    assert_eq!(
        out,
        "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923  -\n"
    );
}

#[test]
fn blake2b_lengths_and_tag() {
    let (out, _, _) = run(&["-l", "32"], b"abc");
    assert_eq!(out, "63906248  -\n");
    let (out, _, _) = run(&["--tag"], b"abc");
    assert!(out.starts_with("BLAKE2b (-) = ba80a53f"), "got {:?}", out);
}
