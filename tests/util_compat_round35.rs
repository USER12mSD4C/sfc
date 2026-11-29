use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_xargs")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(args: &[&str], stdin: &[u8]) -> (String, String, i32) {
    let mut child = Command::new(bin("xargs"))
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
fn xargs_basic_and_max_args() {
    assert_eq!(run(&["/bin/echo"], b"a\nb\nc\n").0, "a b c\n");
    assert_eq!(run(&["-n", "2", "/bin/echo"], b"a\nb\nc\n").0, "a b\nc\n");
}

#[test]
fn xargs_replace_and_null() {
    assert_eq!(run(&["-I{}", "/bin/echo", "X{}Y"], b"a\nb\n").0, "XaY\nXbY\n");
    assert_eq!(run(&["-0", "/bin/echo"], b"a\0b\0c\0").0, "a b c\n");
}

#[test]
fn xargs_no_run_if_empty() {
    assert_eq!(run(&["-r", "/bin/echo"], b"").0, "");
    assert_eq!(run(&["/bin/echo"], b"").0, "\n");
}
