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
            "sfc-t10-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("d/sub")).unwrap();
        fs::write(dir.join("d/f1"), "foo\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink("f1", dir.join("d/link")).unwrap();
        }
        Self { dir }
    }

    fn run(&self, exe: &str, args: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(exe)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap()
    }

    fn grep(&self, args: &[&str]) -> String {
        let out = self.run(env!("CARGO_BIN_EXE_grep"), args, b"");
        assert!(out.status.success(), "grep failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn find(&self, args: &[&str]) -> String {
        let out = self.run(env!("CARGO_BIN_EXE_find"), args, b"");
        assert!(out.status.success(), "find failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn grep_recursive_skips_symlinks() {
    let f = Fixture::new();
    let stdout = f.grep(&["-r", "foo", "d"]);
    assert!(stdout.contains("d/f1:foo"), "got {:?}", stdout);
    assert!(!stdout.contains("d/link"), "got {:?}", stdout);
}

#[test]
fn find_follow_and_files0() {
    let f = Fixture::new();
    let out = f.find(&["-L", "d", "-type", "f"]);
    assert!(out.contains("d/f1"), "got {:?}", out);
    assert!(out.contains("d/link"), "got {:?}", out);
    let out = f.find(&["d", "-follow", "-type", "f"]);
    assert!(out.contains("d/f1"), "got {:?}", out);
    assert!(out.contains("d/link"), "got {:?}", out);
}
