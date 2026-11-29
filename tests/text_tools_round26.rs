//! Round 26: awk implicit-stdin identity (FILENAME "-" and ARGIND 0).
//!
//! With no ARGV files, gawk reads stdin as the "-" input: FILENAME becomes
//! "-" from the first record through END (also for empty stdin), while ARGIND
//! stays 0 unless the program assigns it.  FILENAME is set once when an input
//! is opened, so assignments made while processing records persist until the
//! next input.  FNR, on the other hand, restarts only for real ARGV files.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const MAIN: &[u8] = b"x\ny\n";

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sfc-text-round26-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn write(&self, name: &str, contents: &[u8]) -> String {
        let path = self.dir.join(name);
        fs::write(&path, contents).unwrap();
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn run_awk_args(program: &str, args: &[&str], input: &[u8]) -> (String, String, i32) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_awk"));
    cmd.arg(program).args(args);
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn awk");
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().expect("wait for awk");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn run_awk(program: &str, input: &[u8]) -> (String, String, i32) {
    run_awk_args(program, &[], input)
}

fn printed(program: &str, input: &[u8]) -> String {
    let (out, err, rc) = run_awk(program, input);
    assert_eq!(rc, 0, "program={program}: stderr={err}");
    assert!(err.is_empty(), "program={program}: unexpected stderr {err}");
    out
}

fn printed_files(program: &str, files: &[&str]) -> String {
    let (out, err, rc) = run_awk_args(program, files, b"");
    assert_eq!(rc, 0, "program={program}: stderr={err}");
    assert!(err.is_empty(), "program={program}: unexpected stderr {err}");
    out
}

#[test]
fn implicit_stdin_filename_is_dash_through_end() {
    assert_eq!(printed(r#"{ print FILENAME }"#, MAIN), "-\n-\n");
    assert_eq!(
        printed(
            r#"{ print FILENAME, NR, FNR } END { print FILENAME, NR, FNR }"#,
            MAIN
        ),
        "- 1 1\n- 2 2\n- 2 2\n"
    );
    assert_eq!(
        printed(r#"END { print "[" FILENAME "]", NR }"#, b""),
        "[-] 0\n"
    );
    assert_eq!(printed(r#"NR == 2 { print FILENAME }"#, MAIN), "-\n");
}

#[test]
fn begin_sees_empty_filename_and_zero_argind() {
    assert_eq!(
        printed(r#"BEGIN { print "[" FILENAME "]", ARGIND }"#, MAIN),
        "[] 0\n"
    );
}

#[test]
fn implicit_stdin_filename_works_in_expressions_and_patterns() {
    assert_eq!(
        printed(
            r#"{ print length(FILENAME), index(FILENAME, "-"), toupper(FILENAME), (FILENAME == "-") }"#,
            MAIN
        ),
        "1 1 - 1\n1 1 - 1\n"
    );
    assert_eq!(printed(r#"FILENAME == "-" { print $0 }"#, MAIN), "x\ny\n");
    assert_eq!(
        printed(
            r#"{ a[FILENAME]++ } END { for (k in a) print "[" k "]", a[k] }"#,
            MAIN
        ),
        "[-] 2\n"
    );
}

#[test]
fn filename_assignment_persists_until_the_next_input() {
    assert_eq!(
        printed(
            r#"{ print FILENAME; FILENAME = "zz"; print FILENAME }"#,
            MAIN
        ),
        "-\nzz\nzz\nzz\n"
    );
    assert_eq!(
        printed(
            r#"BEGIN { FILENAME = "zz" } { print FILENAME } END { print FILENAME }"#,
            MAIN
        ),
        "-\n-\n-\n"
    );

    let f = Fixture::new("files");
    let one = f.write("one", MAIN);
    let two = f.write("two", b"z\n");
    assert_eq!(
        printed_files(
            r#"{ print FILENAME; FILENAME = "zz"; print FILENAME }"#,
            &[&one, &two]
        ),
        format!("{one}\nzz\nzz\nzz\n{two}\nzz\n")
    );
}

#[test]
fn begin_fnr_carries_into_implicit_stdin_but_not_argv_files() {
    let program = r#"BEGIN { FNR = 10 } { print FNR } END { print FNR }"#;
    assert_eq!(printed(program, MAIN), "11\n12\n12\n");

    let f = Fixture::new("fnr");
    let path = f.write("file", MAIN);
    assert_eq!(printed_files(program, &[&path]), "1\n2\n2\n");
    // An explicit "-" is an ARGV file, so it resets FNR like any other file.
    let (out, err, rc) = run_awk_args(program, &["-"], MAIN);
    assert_eq!(rc, 0, "stderr={err}");
    assert!(err.is_empty());
    assert_eq!(out, "1\n2\n2\n");
}

#[test]
fn argind_is_zero_for_implicit_stdin_and_preserves_begin_assignment() {
    assert_eq!(
        printed(r#"{ print ARGIND, NR, FNR } END { print ARGIND }"#, MAIN),
        "0 1 1\n0 2 2\n0\n"
    );
    assert_eq!(printed(r#"ARGIND == 0 { print }"#, MAIN), "x\ny\n");
    assert_eq!(
        printed(r#"BEGIN { ARGIND = 3 } { print ARGIND, FILENAME }"#, MAIN),
        "3 -\n3 -\n"
    );
}

#[test]
fn empty_argv_entries_fall_through_to_implicit_stdin() {
    assert_eq!(
        printed(
            r#"BEGIN { ARGC = 2; ARGV[1] = "" } { print ARGIND, FILENAME }"#,
            MAIN
        ),
        "0 -\n0 -\n"
    );
    assert_eq!(
        printed(
            r#"BEGIN { ARGV[1] = ""; ARGV[2] = ""; ARGC = 3 } { print FILENAME }"#,
            MAIN
        ),
        "-\n-\n"
    );
}

#[test]
fn getline_from_implicit_stdin_uses_dash_filename() {
    assert_eq!(
        printed(r#"{ getline v; print FILENAME, v }"#, MAIN),
        "- y\n"
    );
    assert_eq!(
        printed(r#"{ getline; print FILENAME, $0 }"#, b"x\ny\nz\n"),
        "- y\n- z\n"
    );
}
