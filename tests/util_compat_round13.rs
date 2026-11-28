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
            "sfc-u13-{}-{}",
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
fn comm_output_delimiter_replaces_tabs() {
    let f = Fixture::new(&[("a", "a\nb\nc\n"), ("b", "b\nc\nd\n")]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_comm"), &["--output-delimiter=:", "a", "b"], b""),
        "a\n::b\n::c\n:d\n"
    );
}

#[test]
fn join_j_and_header() {
    let f = Fixture::new(&[
        ("j1", "key v\n1 x\n3 z\n"),
        ("j2", "key w\n1 p\n3 q\n"),
        ("k1", "1 x\n2 y\n3 z\n"),
        ("k2", "1 p\n3 q\n"),
    ]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_join"), &["-j", "1", "k1", "k2"], b""),
        "1 x p\n3 z q\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_join"), &["--header", "j1", "j2"], b""),
        "key v w\n1 x p\n3 z q\n"
    );
}

#[test]
fn nl_pattern_body_style() {
    let f = Fixture::new(&[("words", "one\ntwo\nthree\nfour\nfive\n")]);
    let out = f.run(env!("CARGO_BIN_EXE_nl"), &["-p", "one", "words"], b"");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("one: No such file"));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "     1\tone\n     2\ttwo\n     3\tthree\n     4\tfour\n     5\tfive\n"
    );
}

#[test]
fn fmt_width_and_tagged_paragraphs() {
    let f = Fixture::new(&[]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_fmt"), &["-w", "12"], b"one\ntwo\nthree\nfour\nfive\n"),
        "one two\nthree\nfour five\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_fmt"), &["-t"], b"one\ntwo\nthree\n"),
        "one\ntwo\nthree\n"
    );
}

#[test]
fn pr_length_double_space_and_merge() {
    let f = Fixture::new(&[
        ("a", "a\nb\nc\n"),
        ("b", "b\nc\nd\n"),
        ("words", "one\ntwo\nthree\nfour\nfive\n"),
    ]);
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_pr"), &["-l", "10", "words"], b""),
        "one\ntwo\nthree\nfour\nfive\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_pr"), &["-t", "-s", "words"], b""),
        "one\ntwo\nthree\nfour\nfive\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_pr"), &["-t", "-d", "words"], b""),
        "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_pr"), &["-t", "-m", "a", "b"], b""),
        "a\t\t\t\t    b\nb\t\t\t\t    c\nc\t\t\t\t    d\n"
    );
}
