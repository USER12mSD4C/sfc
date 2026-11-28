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
        let dir = std::env::temp_dir().join(format!("sfc-util-r8-{}-{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dir/sub")).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        fs::write(dir.join("a"), b"12345").unwrap();
        fs::write(dir.join("dir/b"), b"abcdef\n").unwrap();
        fs::write(dir.join("dir/sub/c"), b"xyz\n").unwrap();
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

    fn out(&self, bin: &str, args: &[&str]) -> String {
        let o = self.run(bin, args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn size_map(out: &str) -> std::collections::HashMap<String, String> {
    out.lines()
        .filter_map(|l| {
            let (size, path) = l.split_once('\t')?;
            Some((path.to_string(), size.to_string()))
        })
        .collect()
}

#[test]
fn du_bytes_and_apparent_size() {
    let f = Fixture::new();
    let bytes = size_map(&f.out(env!("CARGO_BIN_EXE_du"), &["-b"]));
    assert_eq!(bytes.get("./dir"), Some(&"11".to_string()));
    assert_eq!(bytes.get("."), Some(&"16".to_string()));
    assert_eq!(bytes.get("./other"), Some(&"0".to_string()));
    let apparent = size_map(&f.out(env!("CARGO_BIN_EXE_du"), &["--apparent-size"]));
    assert_eq!(apparent.get("./dir"), Some(&"1".to_string()));
    assert_eq!(apparent.get("."), Some(&"1".to_string()));
}

#[test]
fn du_exclude_and_total() {
    let f = Fixture::new();
    let excluded = f.out(env!("CARGO_BIN_EXE_du"), &["--exclude=sub"]);
    assert!(!excluded.contains("sub"));
    let total = f.out(env!("CARGO_BIN_EXE_du"), &["-c", "-s"]);
    assert!(total.lines().any(|l| l.ends_with("\ttotal")));
}

#[test]
fn du_time_and_inodes() {
    let f = Fixture::new();
    let timed = f.out(env!("CARGO_BIN_EXE_du"), &["--time"]);
    for line in timed.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 3, "line: {}", line);
        assert_eq!(fields[1].len(), 16, "timestamp: {}", fields[1]);
        assert!(fields[1].contains('-'));
    }
    let inodes = size_map(&f.out(env!("CARGO_BIN_EXE_du"), &["--inodes"]));
    assert_eq!(inodes.get("./dir/sub"), Some(&"2".to_string()));
    assert_eq!(inodes.get("."), Some(&"7".to_string()));
}

#[test]
fn du_null_uses_nul_terminator() {
    let f = Fixture::new();
    let o = f.run(env!("CARGO_BIN_EXE_du"), &["-0", "-s"]);
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains('\0'));
    assert!(!out.contains('\n'));
}

#[test]
fn stat_filesystem_and_terse() {
    let f = Fixture::new();
    let fs = f.out(env!("CARGO_BIN_EXE_stat"), &["-f", "-c", "%T", "."]);
    assert_eq!(fs.trim(), "ext2/ext3");
    let terse = f.out(env!("CARGO_BIN_EXE_stat"), &["-t", "a"]);
    let fields: Vec<&str> = terse.split_whitespace().collect();
    assert_eq!(fields.len(), 16);
    assert_eq!(fields[0], "a");
    assert_eq!(fields[1], "5");
    assert_eq!(fields[2], "8");
}
