// Focused integration tests for text round 28: sed -i in-place semantics.
// Covers no-input-files, '-' as filename, symlink replacement, hardlink
// breaking, and backup behavior. Self-contained; no external GNU tools.
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sfc-text28-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let root = fs::canonicalize(&path).unwrap();
        Self { root }
    }

    fn p(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn write(&self, name: &str, content: &str) {
        let p = self.p(name);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, content).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.p(name)).unwrap()
    }

    fn is_symlink(&self, name: &str) -> bool {
        fs::symlink_metadata(self.p(name))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    }

    fn inode(&self, name: &str) -> u64 {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(self.p(name)).unwrap().ino()
    }

    fn mode(&self, name: &str) -> u32 {
        fs::metadata(self.p(name)).unwrap().permissions().mode() & 0o777
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn run_sed(args: &[&str], input: Option<&[u8]>, cwd: &Path) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sed"));
    cmd.args(args)
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().unwrap();
    if let Some(data) = input {
        use std::io::Write;
        child.stdin.take().unwrap().write_all(data).unwrap();
    }
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn expect(out: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(
        out.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert_eq!(text(&out.stdout), stdout, "stderr: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), stderr, "stdout: {}", text(&out.stdout));
}

#[test]
fn inplace_no_input_files_errors() {
    let s = Scratch::new("no-files");
    let out = run_sed(&["-i", "s/a/b/"], None, &s.root);
    expect(&out, 4, "", "sed: no input files\n");
}

#[test]
fn inplace_stdin_not_treated_as_input() {
    let s = Scratch::new("stdin");
    let out = run_sed(&["-i", "s/a/b/"], Some(b"a\n"), &s.root);
    expect(&out, 4, "", "sed: no input files\n");
}

#[test]
fn inplace_dash_is_filename_not_stdin() {
    let s = Scratch::new("dash");
    let out = run_sed(&["-i", "s/a/b/", "-"], Some(b"a\n"), &s.root);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "sed: can't read -: No such file or directory\n");
}

#[test]
fn inplace_symlink_replaced_target_unchanged() {
    let s = Scratch::new("symlink");
    s.write("real", "a\n");
    symlink(s.p("real"), s.p("link")).unwrap();
    let out = run_sed(&["-i", "s/a/b/", "link"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("real"), "a\n");
    assert_eq!(s.read("link"), "b\n");
    assert!(!s.is_symlink("link"));
}

#[test]
fn inplace_symlink_backup_moves_symlink() {
    let s = Scratch::new("symlink-bak");
    s.write("real", "a\n");
    symlink(s.p("real"), s.p("link")).unwrap();
    let out = run_sed(&["-i.bak", "s/a/b/", "link"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("real"), "a\n");
    assert_eq!(s.read("link"), "b\n");
    assert_eq!(s.read("link.bak"), "a\n");
    assert!(!s.is_symlink("link"));
    assert!(s.is_symlink("link.bak"));
    assert_eq!(fs::read_link(s.p("link.bak")).unwrap(), s.p("real"));
}

#[test]
fn inplace_hardlink_broken() {
    let s = Scratch::new("hardlink");
    s.write("f1", "a\n");
    fs::hard_link(s.p("f1"), s.p("f2")).unwrap();
    let i1 = s.inode("f1");
    let i2 = s.inode("f2");
    assert_eq!(i1, i2);
    let out = run_sed(&["-i", "s/a/b/", "f1"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("f1"), "b\n");
    assert_eq!(s.read("f2"), "a\n");
    assert_ne!(s.inode("f1"), s.inode("f2"));
    assert_eq!(s.inode("f2"), i2);
}

#[test]
fn inplace_hardlink_backup_preserves_other_link() {
    let s = Scratch::new("hardlink-bak");
    s.write("f1", "a\n");
    fs::hard_link(s.p("f1"), s.p("f2")).unwrap();
    let i2 = s.inode("f2");
    let out = run_sed(&["-i.bak", "s/a/b/", "f1"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("f1"), "b\n");
    assert_eq!(s.read("f2"), "a\n");
    assert_eq!(s.read("f1.bak"), "a\n");
    assert_ne!(s.inode("f1"), s.inode("f2"));
    assert_eq!(s.inode("f2"), i2);
    assert_eq!(s.inode("f1.bak"), i2);
}

#[test]
fn inplace_preserves_mode() {
    let s = Scratch::new("mode");
    s.write("f", "a\n");
    fs::set_permissions(s.p("f"), fs::Permissions::from_mode(0o640)).unwrap();
    let out = run_sed(&["-i", "s/a/b/", "f"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("f"), "b\n");
    assert_eq!(s.mode("f"), 0o640);
}

#[test]
fn inplace_multiple_files_symlink_and_hardlink() {
    let s = Scratch::new("multi");
    s.write("real", "a\n");
    symlink(s.p("real"), s.p("link")).unwrap();
    s.write("f1", "a\n");
    fs::hard_link(s.p("f1"), s.p("f2")).unwrap();
    s.write("plain", "a\n");
    let out = run_sed(&["-i", "s/a/b/", "link", "f1", "plain"], None, &s.root);
    expect(&out, 0, "", "");
    assert_eq!(s.read("real"), "a\n");
    assert_eq!(s.read("link"), "b\n");
    assert!(!s.is_symlink("link"));
    assert_eq!(s.read("f1"), "b\n");
    assert_eq!(s.read("f2"), "a\n");
    assert_eq!(s.read("plain"), "b\n");
}
