use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_join")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(name: &str, dir: &PathBuf, args: &[&str], stdin: &[u8]) -> (String, String, i32) {
    let mut child = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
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

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u32-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn join_keeps_file1_non_key_fields() {
    let dir = temp_dir("join");
    fs::write(dir.join("j1"), "1 a\n2 b\n").unwrap();
    fs::write(dir.join("j2"), "a X\nb Y\n").unwrap();
    let (out, _, rc) = run("join", &dir, &["-1", "2", "-2", "1", "j1", "j2"], b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "a 1 X\nb 2 Y\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cksum_crc_formats() {
    let dir = temp_dir("cksum");
    fs::write(dir.join("f"), "abc").unwrap();
    let (plain, _, rc) = run("cksum", &dir, &["f"], b"");
    assert_eq!(rc, 0);
    assert_eq!(plain, "1219131554 3 f\n");
    let (untagged, _, _) = run("cksum", &dir, &["--untagged", "f"], b"");
    assert_eq!(untagged, plain);
    let (b64, _, _) = run("cksum", &dir, &["--base64", "f"], b"");
    assert_eq!(b64, plain);
    let (crc32b, _, _) = run("cksum", &dir, &["-a", "crc32b", "f"], b"");
    assert_eq!(crc32b, "891568578 3 f\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn base32_invalid_input_has_no_partial_output() {
    let dir = temp_dir("base32");
    let (out, err, rc) = run("base32", &dir, &["-d"], b"aGVsbG8=\nJUNK\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty(), "got {:?}", out);
    assert!(err.contains("invalid input"), "got {:?}", err);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn expr_greedy_capture_and_no_match() {
    let dir = temp_dir("expr");
    let (out, _, rc) = run("expr", &dir, &["match", "abc123", r".*\([0-9]\+\)"], b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "3\n");
    let (empty, _, rc2) = run("expr", &dir, &["match", "aaa", r".*\([0-9]\+\)"], b"");
    assert_eq!(rc2, 1);
    assert_eq!(empty, "\n");
    let _ = fs::remove_dir_all(&dir);
}
