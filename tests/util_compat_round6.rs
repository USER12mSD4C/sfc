use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sfc-util-r6-{}-{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dir1")).unwrap();
        fs::create_dir_all(dir.join("dir2")).unwrap();
        fs::create_dir_all(dir.join(".hidden")).unwrap();
        fs::write(dir.join("a.txt"), b"a").unwrap();
        fs::write(dir.join("b.txt"), b"bbb").unwrap();
        fs::write(dir.join("empty"), b"").unwrap();
        fs::write(dir.join("dir1/c.txt"), b"c").unwrap();
        fs::write(dir.join(".hidden/h.txt"), b"h").unwrap();
        std::os::unix::fs::symlink("a.txt", dir.join("link")).unwrap();
        Self { dir }
    }

    fn ls(&self, args: &[&str]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ls"))
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"").unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    fn out(&self, args: &[&str]) -> String {
        let o = self.ls(args);
        assert!(o.status.success(), "ls {:?} failed: {}", args, String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn lines(s: &str) -> Vec<&str> {
    s.lines().collect()
}

#[test]
fn all_and_almost_all_collate_like_glibc() {
    let f = Fixture::new();
    let all = f.out(&["-a"]);
    assert_eq!(
        lines(&all),
        vec![".", "..", "a.txt", "b.txt", "dir1", "dir2", "empty", ".hidden", "link"]
    );
    let almost = f.out(&["-A"]);
    assert_eq!(
        lines(&almost),
        vec!["a.txt", "b.txt", "dir1", "dir2", "empty", ".hidden", "link"]
    );
}

#[test]
fn directory_glob_keeps_trailing_slash() {
    let f = Fixture::new();
    assert_eq!(lines(&f.out(&["-d", "dir1/", "dir2/"])), vec!["dir1/", "dir2/"]);
}

#[test]
fn slash_classify_and_inode() {
    let f = Fixture::new();
    let slashes = f.out(&["-p"]);
    assert!(slashes.lines().any(|l| l == "dir1/"));
    let inode = f.out(&["-i"]);
    for line in inode.lines() {
        let mut parts = line.split_whitespace();
        assert!(parts.next().unwrap().parse::<u64>().is_ok(), "line: {}", line);
    }
}

#[test]
fn blocks_and_fields() {
    let f = Fixture::new();
    let blocks = f.out(&["-s"]);
    assert!(blocks.starts_with("total "));
    assert!(blocks.lines().skip(1).any(|l| l.trim_end().ends_with("a.txt")));
    let commas = f.out(&["-m"]);
    assert_eq!(commas.trim_end(), "a.txt, b.txt, dir1, dir2, empty, link");
    let across = f.out(&["-x"]);
    assert_eq!(across.trim_end(), "a.txt  b.txt  dir1  dir2  empty  link");
}

#[test]
fn numeric_and_selective_long_fields() {
    let f = Fixture::new();
    let numeric = f.out(&["-n"]);
    assert!(numeric.starts_with("total "));
    let first = numeric.lines().nth(1).unwrap();
    assert!(first.split_whitespace().nth(2).unwrap().parse::<u32>().is_ok());
    let long = f.out(&["-l"]);
    let long_fields = long.lines().nth(1).unwrap().split_whitespace().count();
    let group = f.out(&["-g"]);
    assert!(group.starts_with("total "));
    let group_fields = group.lines().nth(1).unwrap().split_whitespace().count();
    assert_eq!(group_fields, long_fields - 1);
    let owner = f.out(&["-o"]);
    assert!(owner.starts_with("total "));
    assert_eq!(owner.lines().nth(1).unwrap().split_whitespace().count(), long_fields - 1);
}

#[test]
fn quoting_and_ignore_patterns() {
    let f = Fixture::new();
    let quoted = f.out(&["-Q"]);
    assert_eq!(lines(&quoted)[0], "\"a.txt\"");
    let ignored = f.out(&["-I", "*.txt"]);
    assert!(!ignored.lines().any(|l| l.ends_with(".txt")));
    assert!(ignored.lines().any(|l| l == "dir1"));
    let hidden_ignored = f.out(&["-a", "-I", ".*"]);
    assert!(!hidden_ignored.lines().any(|l| l.starts_with('.')));
}

#[test]
fn version_and_extension_sort() {
    let f = Fixture::new();
    let _ = f.out(&["-v"]);
    let ext = f.out(&["-X"]);
    assert_eq!(lines(&ext), vec!["dir1", "dir2", "empty", "link", "a.txt", "b.txt"]);
}

#[test]
fn long_and_color_never() {
    let f = Fixture::new();
    let long = f.out(&["-l"]);
    assert!(long.starts_with("total "));
    assert!(long.lines().any(|l| l.ends_with("link -> a.txt")));
    let plain = f.out(&["--color=never"]);
    assert!(!plain.contains('\x1b'));
    let no_group = f.out(&["-la"]);
    assert!(no_group.contains(".hidden"));
}

#[test]
fn recursive_still_works() {
    let f = Fixture::new();
    let recursive = f.out(&["-R"]);
    assert!(recursive.contains("dir1:"));
    assert!(recursive.contains("dir2:"));
    assert!(!recursive.contains(".hidden:"));
    assert!(Path::new(&f.dir).exists());
}
