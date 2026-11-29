//! Round 25: GNU sed `w`/`W`/`s///w` file handling.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "sfc-text-round25-{}-{label}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn put(&self, name: &str, data: &[u8]) {
        fs::write(self.path.join(name), data).expect("write test file");
    }

    fn get(&self, name: &str) -> Vec<u8> {
        fs::read(self.path.join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"))
    }

    fn has(&self, name: &str) -> bool {
        self.path.join(name).exists()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn sed(dir: &TempDir, args: &[&str], input: &[u8]) -> (Vec<u8>, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .args(args)
        .current_dir(&dir.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn sed");
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().expect("wait for sed");
    (
        out.stdout,
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn w_files_are_created_and_truncated_before_input_is_read() {
    for (script, input) in [
        ("/zzz/w out", &b"a\nb\nc\n"[..]),
        ("w out", &b""[..]),
        ("/zzz/W out", &b"a\nb\nc\n"[..]),
        ("s/zzz/X/w out", &b"a\nb\nc\n"[..]),
    ] {
        let dir = TempDir::new("preopen");
        dir.put("in", input);
        dir.put("out", b"OLD\n");
        let (stdout, stderr, rc) = sed(&dir, &["-n", script, "in"], b"");
        assert_eq!(rc, 0, "script {script}: stderr={stderr}");
        assert!(stdout.is_empty(), "script {script}: unexpected stdout");
        assert!(stderr.is_empty(), "script {script}: unexpected stderr");
        assert_eq!(dir.get("out"), b"", "script {script}");
    }
}

#[test]
fn write_files_are_shared_by_all_commands_naming_them() {
    let dir = TempDir::new("shared");
    dir.put("in", b"a\nb\nc\n");
    dir.put("out", b"OLD\n");
    let (_, stderr, rc) = sed(
        &dir,
        &["-n", "-e", "1w out", "-e", "s/b/B/w out", "-e", "3w out", "in"],
        b"",
    );
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out"), b"a\nB\nc\n");

    let dir = TempDir::new("mixed");
    dir.put("in", b"a\nb\nc\n");
    dir.put("w1", b"OLD1\n");
    dir.put("w2", b"OLD2\n");
    let (_, stderr, rc) = sed(
        &dir,
        &["-n", "-e", "1w w1", "-e", "/zzz/w w2", "in"],
        b"",
    );
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("w1"), b"a\n");
    assert_eq!(dir.get("w2"), b"");
}

#[test]
fn write_files_are_opened_even_after_q_skips_the_command() {
    let dir = TempDir::new("after_q");
    dir.put("in", b"a\nb\nc\n");
    dir.put("out", b"OLD\n");
    let (_, stderr, rc) = sed(&dir, &["-n", "-e", "1q", "-e", "2w out", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out"), b"");
}

#[test]
fn write_open_failure_is_fatal_before_any_input_is_read() {
    let dir = TempDir::new("open_error");
    dir.put("in", b"a\n");
    let expected = "sed: couldn't open file missing/out: No such file or directory\n";
    for script in ["1w missing/out", "1W missing/out", "s/a/A/w missing/out"] {
        let (stdout, stderr, rc) = sed(&dir, &["-n", script, "in"], b"");
        assert!(stdout.is_empty(), "script {script}");
        assert_eq!(rc, 4, "script {script}: stderr={stderr}");
        assert_eq!(stderr, expected, "script {script}");
    }
    // A missing input file must not be reported ahead of the w error.
    let (_, stderr, rc) = sed(&dir, &["-n", "1w missing/out", "nofile"], b"");
    assert_eq!(rc, 4);
    assert_eq!(stderr, expected);

    let (_, stderr, rc) = sed(&dir, &["-n", "1w in", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
}

#[test]
fn write_filenames_keep_trailing_blanks_and_command_separators() {
    let dir = TempDir::new("filenames");
    dir.put("in", b"a\nb\nc\n");
    dir.put("out", b"OLD\n");

    let (_, stderr, rc) = sed(&dir, &["-n", "1w out ", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out "), b"a\n");
    assert_eq!(dir.get("out"), b"OLD\n");

    let (_, stderr, rc) = sed(&dir, &["-n", "1w out;2p", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out;2p"), b"a\n");
    assert_eq!(dir.get("out"), b"OLD\n");

    let (_, stderr, rc) = sed(&dir, &["-n", "1w out}", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out}"), b"a\n");
    assert!(dir.has("out"));

    let (_, stderr, rc) = sed(&dir, &["-n", "s/a/A/w out ", "in"], b"");
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(dir.get("out "), b"A\n");
}

#[test]
fn missing_write_filename_uses_gnu_expression_positions() {
    let dir = TempDir::new("no_filename");
    dir.put("in", b"a\nx\nb\n");
    for (script, pos) in [
        ("1w ", 3),
        ("w ", 2),
        ("/a/w ", 5),
        ("s/a/b/w", 7),
        ("s/a/b/w ", 8),
    ] {
        let (stdout, stderr, rc) = sed(&dir, &["-n", script, "in"], b"");
        assert!(stdout.is_empty(), "script {script}");
        assert_eq!(rc, 1, "script {script}: stderr={stderr}");
        assert_eq!(
            stderr,
            format!("sed: -e expression #1, char {pos}: missing filename in r/R/w/W commands\n"),
            "script {script}"
        );
    }
}

#[test]
fn write_files_stay_open_across_separate_input_files() {
    let dir = TempDir::new("separate");
    dir.put("a", b"x\n");
    dir.put("b", b"y\n");
    dir.put("out", b"OLD\n");
    let (stdout, stderr, rc) = sed(
        &dir,
        &["-n", "-s", "-e", "1w out", "-e", "=", "a", "b"],
        b"",
    );
    assert_eq!(rc, 0, "stderr={stderr}");
    assert!(stderr.is_empty());
    assert_eq!(stdout, b"1\n1\n");
    assert_eq!(dir.get("out"), b"x\ny\n");
}
