use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sfc-u11-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("in"), b"head\nA\nB\nC\nD\nE\n").unwrap();
        Self { dir }
    }

    fn run(&self, bin: &str, args: &[&str]) -> Output {
        let mut child = Command::new(bin)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|_| panic!("failed to spawn {bin}"));
        child.stdin.take().unwrap().write_all(b"").unwrap();
        child.wait_with_output().unwrap()
    }

    fn ok(&self, bin: &str, args: &[&str]) -> String {
        let out = self.run(bin, args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn csplit_repeated_line_number_is_relative() {
    let f = Fixture::new();
    f.ok(env!("CARGO_BIN_EXE_csplit"), &["-s", "in", "2", "{2}"]);
    assert_eq!(f.file("xx00"), "head\n");
    assert_eq!(f.file("xx01"), "A\nB\n");
    assert_eq!(f.file("xx02"), "C\nD\n");
    assert_eq!(f.file("xx03"), "E\n");
}

#[test]
fn csplit_duplicate_line_creates_empty_file() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_csplit"), &["-s", "in", "2", "2"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("same as preceding line"));
    assert_eq!(f.file("xx00"), "head\n");
    assert_eq!(f.file("xx01"), "");
    assert_eq!(f.file("xx02"), "A\nB\nC\nD\nE\n");
}

#[test]
fn csplit_skip_regex_starts_output_at_match() {
    let f = Fixture::new();
    f.ok(env!("CARGO_BIN_EXE_csplit"), &["-s", "in", "%B%", "3"]);
    assert_eq!(f.file("xx00"), "");
    assert_eq!(f.file("xx01"), "B\nC\nD\nE\n");
}

#[test]
fn csplit_line_out_of_range_reports_size_and_fails() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_csplit"), &["in", "99"]);
    assert!(!out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "15\n");
    assert!(String::from_utf8_lossy(&out.stderr).contains("line number out of range"));
}

#[test]
fn tsort_uses_ready_order() {
    let _f = Fixture::new();
    let mut child = Command::new(env!("CARGO_BIN_EXE_tsort"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"# comment\n1 2\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "#\n1\ncomment\n2\n");
}
