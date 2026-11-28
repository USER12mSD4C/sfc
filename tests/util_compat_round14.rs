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
    fn new(files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sfc-u14-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, contents) in files {
            fs::write(dir.join(name), contents).unwrap();
        }
        Self { dir }
    }

    fn run(&self, bin: &str, args: &[&str], input: &[u8]) -> Output {
        let mut child = Command::new(bin)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|_| panic!("failed to spawn {bin}"));
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    }

    fn stdout(&self, bin: &str, args: &[&str], input: &[u8]) -> String {
        let out = self.run(bin, args, input);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn cut_bytes_and_zero_terminated() {
    let f = Fixture::new(&[("in", "a:b:c:d\n1:2:3:4\n")]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_cut"), &["-b2-4", "in"], b""),
        ":b:\n:2:\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_cut"), &["-d:", "-f2", "-z", "in"], b""),
        "b\0"
    );
}

#[test]
fn uniq_zero_terminated() {
    let f = Fixture::new(&[]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_uniq"), &["-z"], b"a\na\nB\nb\na\0"),
        "a\na\nB\nb\na\0"
    );
}

#[test]
fn sort_general_numeric_key() {
    let f = Fixture::new(&[("nums", "x 1.5\ny 10.2\nz 2.25\n")]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_sort"), &["-k2,2g", "nums"], b""),
        "x 1.5\nz 2.25\ny 10.2\n"
    );
}

#[test]
fn sort_version() {
    let f = Fixture::new(&[]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_sort"), &["-V"], b"v1.10\nv1.2\nv1.1\n"),
        "v1.1\nv1.2\nv1.10\n"
    );
}

#[test]
fn sort_merge_sorted_files() {
    let f = Fixture::new(&[("a", "a\nc\n"), ("b", "b\nd\n")]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_sort"), &["-m", "a", "b"], b""),
        "a\nb\nc\nd\n"
    );
}
