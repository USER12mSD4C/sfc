use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_sort")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(name: &str, args: &[&str], stdin: &[u8]) -> (String, String, i32) {
    let mut child = Command::new(bin(name))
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
fn sort_dictionary_order() {
    let (out, _, rc) = run("sort", &["-d"], b"a1\na\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "a\na1\n");
    let (out, _, _) = run("sort", &["--dictionary-order"], b"a1\na\n");
    assert_eq!(out, "a\na1\n");
}

#[test]
fn fold_combined_byte_width() {
    let (out, _, rc) = run("fold", &["-b2"], b"abc\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "ab\nc\n");
    let (out, _, _) = run("fold", &["-sw5"], b"a b c d e\n");
    assert_eq!(out, "a b \nc d e\n");
}
