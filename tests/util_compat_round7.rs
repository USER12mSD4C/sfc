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
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sfc-util-r7-{}-{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("dst")).unwrap();
        fs::write(dir.join("src/a"), b"new").unwrap();
        fs::write(dir.join("dst/a"), b"old").unwrap();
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
            .unwrap_or_else(|_| panic!("failed to spawn {}", bin));
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"").unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn cp_parents_creates_relative_path() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_cp"), &["--parents", "src/a", "dst"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(f.read("dst/src/a"), "new");
}

#[test]
fn cp_backup_suffix() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_cp"), &["-b", "src/a", "dst/a"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(f.read("dst/a"), "new");
    assert_eq!(f.read("dst/a~"), "old");
}

#[test]
fn cp_backup_custom_suffix() {
    let f = Fixture::new();
    let o = f.run(
        env!("CARGO_BIN_EXE_cp"),
        &["--backup", "-S", ".orig", "src/a", "dst/a"],
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(f.read("dst/a.orig"), "old");
}

#[test]
fn cp_rejects_same_file() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_cp"), &["src/a", "src/a"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("are the same file"));
    assert_eq!(f.read("src/a"), "new");
}

#[test]
fn mv_backup_suffix() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_mv"), &["-b", "src/a", "dst/a"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(f.read("dst/a"), "new");
    assert_eq!(f.read("dst/a~"), "old");
    assert!(!f.dir.join("src/a").exists());
}

#[test]
fn mv_rejects_same_file() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_mv"), &["src/a", "src/a"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("are the same file"));
    assert_eq!(f.read("src/a"), "new");
}
