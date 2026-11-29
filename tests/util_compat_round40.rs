use std::fs;
use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_patch"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u40-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> (String, i32) {
    let out = Command::new(bin()).args(args).current_dir(dir).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn run_with_stdin(dir: &Path, args: &[&str], input: &[u8]) -> (String, i32) {
    let mut child = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

const UNIFIED: &str = "--- t\n+++ t\n@@ -1,3 +1,3 @@\n a\n-b\n+x\n c\n";

#[test]
fn patch_applies_reverses_and_dry_runs() {
    let dir = temp_dir("basic");
    fs::write(dir.join("p"), UNIFIED).unwrap();
    fs::write(dir.join("t"), "a\nb\nc\n").unwrap();
    let (_, rc) = run(&dir, &["-s", "t", "p"]);
    assert_eq!(rc, 0);
    assert_eq!(fs::read_to_string(dir.join("t")).unwrap(), "a\nx\nc\n");
    let (_, rc) = run(&dir, &["-s", "-R", "t", "p"]);
    assert_eq!(rc, 0);
    assert_eq!(fs::read_to_string(dir.join("t")).unwrap(), "a\nb\nc\n");
    let (out, rc) = run(&dir, &["--dry-run", "t", "p"]);
    assert_eq!(rc, 0);
    assert!(out.contains("checking file t"), "got {:?}", out);
    assert_eq!(fs::read_to_string(dir.join("t")).unwrap(), "a\nb\nc\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn patch_writes_rejects_on_failure() {
    let dir = temp_dir("reject");
    fs::write(dir.join("p"), "--- t\n+++ t\n@@ -2 +2 @@\n-b\n+x\n").unwrap();
    fs::write(dir.join("t"), "a\nQ\nc\n").unwrap();
    let (out, rc) = run(&dir, &["-s", "t", "p"]);
    assert_eq!(rc, 1);
    assert!(out.contains("1 out of 1 hunk FAILED"), "got {:?}", out);
    assert_eq!(fs::read_to_string(dir.join("t")).unwrap(), "a\nQ\nc\n");
    assert!(fs::read_to_string(dir.join("t.rej")).unwrap().contains("-b\n+x"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn patch_uses_stripped_basename_when_possible() {
    let dir = temp_dir("strip");
    fs::create_dir_all(dir.join("a")).unwrap();
    fs::create_dir_all(dir.join("b")).unwrap();
    fs::write(dir.join("a/t"), "A\nB\n").unwrap();
    fs::write(dir.join("b/t"), "A\nC\n").unwrap();
    fs::write(dir.join("t"), "a\nb\nc\n").unwrap();
    fs::write(
        dir.join("pm"),
        "--- a/t\n+++ b/t\n@@ -1,2 +1,2 @@\n A\n-B\n+C\n",
    )
    .unwrap();
    let patch_text = fs::read_to_string(dir.join("pm")).unwrap();
    let (out, rc) = run_with_stdin(&dir, &["-s"], patch_text.as_bytes());
    assert_eq!(rc, 1);
    assert!(out.contains("saving rejects to file t.rej"), "got {:?}", out);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn patch_output_file_leaves_original() {
    let dir = temp_dir("output");
    fs::write(dir.join("p"), UNIFIED).unwrap();
    fs::write(dir.join("t"), "a\nb\nc\n").unwrap();
    let (_, rc) = run(&dir, &["-s", "-o", "out", "t", "p"]);
    assert_eq!(rc, 0);
    assert_eq!(fs::read_to_string(dir.join("out")).unwrap(), "a\nx\nc\n");
    assert_eq!(fs::read_to_string(dir.join("t")).unwrap(), "a\nb\nc\n");
    let _ = fs::remove_dir_all(&dir);
}
