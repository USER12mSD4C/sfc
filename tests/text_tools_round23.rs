//! Round 23: GNU grep context output compatibility (prefixes, group
//! separators with zero context, and `-o` with context).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const G2: &[u8] = b"m\n1\n2\n3\n4\n5\n6\n7\nm\n";
const MULTI: &[u8] = b"x\nm\ny\nz\nm\nw\nm\nv\nu\nm\nt\n";
const ADJ: &[u8] = b"x\nm\nm\nm\ny\nz\n";
const ONE: &[u8] = b"m\ny\nz\n";

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sfc-text-round23-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn write(&self, name: &str, contents: &[u8]) {
        fs::write(self.dir.join(name), contents).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn grep(args: &[&str], input: &[u8], cwd: Option<&Path>) -> (Vec<u8>, String, i32) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_grep"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().expect("spawn grep");
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().expect("wait for grep");
    (
        out.stdout,
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn printed(args: &[&str], input: &[u8], cwd: Option<&Path>) -> String {
    let (out, err, rc) = grep(args, input, cwd);
    assert_eq!(rc, 0, "args={args:?}: stderr={err}");
    assert!(err.is_empty(), "args={args:?}: unexpected stderr {err}");
    String::from_utf8(out).unwrap()
}

#[test]
fn context_line_prefixes_use_dashes_but_match_lines_use_colons() {
    let f = Fixture::new("prefix-n");
    f.write("g2", G2);
    f.write("adj", ADJ);
    f.write("one", ONE);
    let dir = Some(f.dir.as_path());

    assert_eq!(
        printed(&["-n", "-A1", "m", "g2"], b"", dir),
        "1:m\n2-1\n--\n9:m\n"
    );
    assert_eq!(
        printed(&["-n", "-B1", "m", "g2"], b"", dir),
        "1:m\n--\n8-7\n9:m\n"
    );
    assert_eq!(
        printed(&["-n", "-C1", "m", "g2"], b"", dir),
        "1:m\n2-1\n--\n8-7\n9:m\n"
    );
    assert_eq!(
        printed(&["-n", "-A1", "m", "adj"], b"", dir),
        "2:m\n3:m\n4:m\n5-y\n"
    );
    assert_eq!(
        printed(&["-n", "-C1", "m", "adj"], b"", dir),
        "1-x\n2:m\n3:m\n4:m\n5-y\n"
    );
    assert_eq!(
        printed(&["-n", "-A2", "m", "one"], b"", dir),
        "1:m\n2-y\n3-z\n"
    );
}

#[test]
fn context_prefixes_use_dashes_for_filename_and_byte_offset() {
    let f = Fixture::new("prefix-h");
    f.write("g2", G2);
    let dir = Some(f.dir.as_path());

    assert_eq!(
        printed(&["-Hn", "-A1", "m", "g2"], b"", dir),
        "g2:1:m\ng2-2-1\n--\ng2:9:m\n"
    );
    assert_eq!(
        printed(&["-H", "-B1", "m", "g2"], b"", dir),
        "g2:m\n--\ng2-7\ng2:m\n"
    );
    assert_eq!(
        printed(&["-b", "-A1", "m", "g2"], b"", dir),
        "0:m\n2-1\n--\n16:m\n"
    );
    assert_eq!(printed(&["-A1", "m", "g2"], b"", dir), "m\n1\n--\nm\n");
    assert_eq!(
        printed(&["-n", "-A1", "--no-group-separator", "m", "g2"], b"", dir),
        "1:m\n2-1\n9:m\n"
    );
}

#[test]
fn zero_context_options_still_separate_groups() {
    for flag in ["-A0", "-B0", "-C0"] {
        assert_eq!(printed(&[flag, "m"], G2, None), "m\n--\nm\n", "flag={flag}");
    }
    assert_eq!(printed(&["-n", "-C0", "m"], G2, None), "1:m\n--\n9:m\n");
    assert_eq!(printed(&["-A0", "m"], G2, None), "m\n--\nm\n");
    // No context option at all means no separator.
    assert_eq!(printed(&["m"], G2, None), "m\nm\n");
}

#[test]
fn zero_context_separates_groups_from_different_files() {
    let f = Fixture::new("zero-cross");
    f.write("f1", b"one\ntwo m\nthree\n");
    f.write("f2", b"four\nfive m\nsix\n");
    f.write("none", b"a\nb\nc\n");
    let dir = Some(f.dir.as_path());

    assert_eq!(
        printed(&["-A0", "m", "f1", "f2"], b"", dir),
        "f1:two m\n--\nf2:five m\n"
    );
    assert_eq!(
        printed(&["-C0", "m", "f1", "f2"], b"", dir),
        "f1:two m\n--\nf2:five m\n"
    );
    assert_eq!(
        printed(&["-nA0", "m", "f1", "f2"], b"", dir),
        "f1:2:two m\n--\nf2:2:five m\n"
    );
    // A file without output must not leave a stray separator behind.
    assert_eq!(printed(&["-A0", "m", "none", "f2"], b"", dir), "f2:five m\n");
    assert_eq!(
        printed(&["-A0", "m", "f1", "none", "f2"], b"", dir),
        "f1:two m\n--\nf2:five m\n"
    );
}

#[test]
fn group_separator_options_are_honored_with_zero_context() {
    let f = Fixture::new("sep-opt");
    f.write("f1", b"one\ntwo m\nthree\n");
    f.write("f2", b"four\nfive m\nsix\n");
    let dir = Some(f.dir.as_path());

    assert_eq!(
        printed(&["-A0", "--group-separator=SEP", "m", "f1", "f2"], b"", dir),
        "f1:two m\nSEP\nf2:five m\n"
    );
    assert_eq!(
        printed(&["-A0", "--no-group-separator", "m", "f1", "f2"], b"", dir),
        "f1:two m\nf2:five m\n"
    );
    assert_eq!(
        printed(&["-A1", "--group-separator=SEP", "m"], G2, None),
        "m\n1\nSEP\nm\n"
    );
}

#[test]
fn only_matching_suppresses_context_but_keeps_separators() {
    assert_eq!(printed(&["-o", "-A1", "m"], G2, None), "m\n--\nm\n");
    assert_eq!(printed(&["-o", "-B1", "m"], G2, None), "m\n--\nm\n");
    assert_eq!(printed(&["-o", "-C1", "m"], G2, None), "m\n--\nm\n");
    assert_eq!(
        printed(&["-o", "-n", "-A1", "m"], G2, None),
        "1:m\n--\n9:m\n"
    );
    assert_eq!(
        printed(&["-o", "-A1", "m"], MULTI, None),
        "m\n--\nm\nm\n--\nm\n"
    );
    assert_eq!(
        printed(&["-o", "-A1", "--no-group-separator", "m"], G2, None),
        "m\nm\n"
    );
}

#[test]
fn only_matching_with_max_count_drops_trailing_context() {
    assert_eq!(printed(&["-m1", "-o", "-A1", "m"], MULTI, None), "m\n");
    assert_eq!(printed(&["-m1", "-n", "-A1", "m"], MULTI, None), "2:m\n3-y\n");
    assert_eq!(printed(&["-m2", "-C1", "m"], MULTI, None), "x\nm\ny\nz\nm\nw\n");
}

#[test]
fn context_mode_does_not_change_count_or_file_listing() {
    let f = Fixture::new("modes");
    f.write("f1", b"one\ntwo m\nthree\n");
    f.write("f2", b"four\nfive m\nsix\n");
    let dir = Some(f.dir.as_path());
    assert_eq!(printed(&["-c", "-A0", "m", "f1", "f2"], b"", dir), "f1:1\nf2:1\n");
    assert_eq!(printed(&["-l", "-A0", "m", "f1", "f2"], b"", dir), "f1\nf2\n");
}
