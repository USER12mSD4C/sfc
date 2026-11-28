use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn run(bin: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    let mut cmd = Command::new(bin_path);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .and_then(|mut child| {
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sfc-r21-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("f"), b"abc").unwrap();
    dir
}

#[test]
fn checksum_quiet_status_and_zero() {
    let dir = tmp("checksum");
    fs::write(
        dir.join("badsum"),
        "00000000000000000000000000000000  f\n",
    )
    .unwrap();
    let quiet = run("md5sum", &["-c", "--quiet", "badsum"], b"", Some(&dir));
    assert_eq!(quiet.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&quiet.stdout), "f: FAILED\n");

    let status = run("md5sum", &["-c", "--status", "badsum"], b"", Some(&dir));
    assert_eq!(status.status.code(), Some(1));
    assert!(status.stdout.is_empty());

    let zero = run("md5sum", &["--zero", "f"], b"", Some(&dir));
    assert!(zero.status.success());
    assert!(zero.stdout.ends_with(b"f\0"));
    assert!(!zero.stdout.contains(&b'\n'));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sum_bsd_format() {
    let dir = tmp("sum");
    let out = run("sum", &["-s", "f"], b"", Some(&dir));
    assert_eq!(stdout(&out), "294 1 f\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_case_conversions() {
    let dir = tmp("dd");
    let upper = run("dd", &["conv=ucase", "status=none"], b"abc", Some(&dir));
    assert_eq!(stdout(&upper), "ABC");
    let lower = run("dd", &["conv=lcase", "status=none"], b"ABC", Some(&dir));
    assert_eq!(stdout(&lower), "abc");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sort_general_numeric() {
    let dir = tmp("sort");
    let out = run("sort", &["-g"], b"1e2\n3\n-2\n", Some(&dir));
    assert_eq!(stdout(&out), "-2\n3\n1e2\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn uniq_all_repeated_and_zero() {
    let dir = tmp("uniq");
    let out = run(
        "uniq",
        &["--all-repeated=separate"],
        b"aa\naa\nbb\ncc\ncc\n",
        Some(&dir),
    );
    assert_eq!(stdout(&out), "aa\naa\n\ncc\ncc\n");

    let out = run("uniq", &["-z"], b"a\0a\0b\0", Some(&dir));
    assert_eq!(out.stdout, b"a\0b\0");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn timeout_signal_status() {
    let dir = tmp("timeout");
    let out = run("timeout", &["-s", "KILL", "0.05", "sleep", "5"], b"", Some(&dir));
    assert_eq!(out.status.code(), Some(137));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn od_types_and_width() {
    let dir = tmp("od");
    let out = run("od", &["-An", "-tu1"], b"\x01\x02", Some(&dir));
    assert_eq!(stdout(&out), "   1   2\n");
    let out = run("od", &["-An", "-tu2"], b"\x01\x02", Some(&dir));
    assert_eq!(stdout(&out), "   513\n");
    let out = run("od", &["-An", "-td1"], b"\xff", Some(&dir));
    assert_eq!(stdout(&out), "   -1\n");
    let out = run("od", &["-An", "-tc", "-w2"], b"abcdef", Some(&dir));
    assert_eq!(stdout(&out), "   a   b\n   c   d\n   e   f\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn du_block_size() {
    let dir = tmp("du");
    let out = run("du", &["-B1", "sub"], b"", Some(&dir));
    assert!(stdout(&out).starts_with("4096\t"));
    let _ = fs::remove_dir_all(&dir);
}
