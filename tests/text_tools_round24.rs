//! Round 24: awk `getline` counter and side-effect compatibility.
//!
//! gawk advances NR/FNR for `getline var` from the current input, leaves both
//! untouched for redirected `getline`, and treats NR/FNR as assignable
//! variables rather than internal counters.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const MAIN: &[u8] = b"a\nb\nc\n";
const EXTRA: &[u8] = b"x\ny\n";

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sfc-text-round24-{name}-{}", std::process::id()));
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
fn getline_var_advances_counters_but_not_the_current_record() {
    assert_eq!(
        printed(r#"{ r = getline x; print r, x, NR, FNR, $0 }"#, MAIN),
        "1 b 2 2 a\n0 b 3 3 c\n"
    );
    assert_eq!(
        printed(r#"{ getline x } END { print NR, FNR, x }"#, MAIN),
        "3 3 b\n"
    );
    assert_eq!(
        printed(r#"{ print getline x, x }"#, MAIN),
        "1 b\n0 b\n"
    );
}

#[test]
fn getline_var_into_field_array_and_dollar_zero_updates_counters() {
    assert_eq!(
        printed(r#"{ r = getline $1; print r, NR, FNR, $0, NF }"#, MAIN),
        "1 2 2 b 1\n0 3 3 c 1\n"
    );
    assert_eq!(
        printed(r#"{ r = getline a[1]; print r, NR, FNR, a[1] }"#, MAIN),
        "1 2 2 b\n0 3 3 b\n"
    );
    assert_eq!(
        printed(r#"{ r = getline $0; print r, NR, FNR, $0, NF }"#, MAIN),
        "1 2 2 b 1\n0 3 3 c 1\n"
    );
    assert_eq!(
        printed(r#"{ print getline $NF, NR, FNR, $0 }"#, MAIN),
        "1 2 2 b\n0 3 3 c\n"
    );
}

#[test]
fn getline_var_at_eof_keeps_target_and_end_counts() {
    assert_eq!(
        printed(r#"{ getline x } END { print (getline x), x, NR, FNR }"#, MAIN),
        "0 b 3 3\n"
    );
    assert_eq!(
        printed(r#"getline x { print NR, FNR, x }"#, MAIN),
        "2 2 b\n"
    );
}

#[test]
fn redirected_getline_no_var_leaves_counters_and_filename_alone() {
    let f = Fixture::new("plain");
    let path = f.write("extra", EXTRA);
    let program = format!(
        r#"BEGIN {{ print (getline < "{path}"), $0, NR, FNR; print (getline < "{path}"), $0, NR, FNR; print (getline < "{path}"), $0, NR, FNR }}"#
    );
    assert_eq!(printed(&program, b""), "1 x 0 0\n1 y 0 0\n0 y 0 0\n");

    let program = format!(r#"BEGIN {{ print (getline $0 < "{path}"), $0, NR, FNR, NF }}"#);
    assert_eq!(printed(&program, b""), "1 x 0 0 1\n");

    let program = format!(r#"{{ r = (getline < "{path}"); print r, NR, FNR, $0 }}"#);
    // Redirected reads must not consume a record number even though they
    // replace $0; the main input stream keeps its own record counters.
    assert_eq!(printed(&program, MAIN), "1 1 1 x\n1 2 2 y\n0 3 3 c\n");
}

#[test]
fn redirected_getline_var_leaves_record_and_counters_unchanged() {
    let f = Fixture::new("var");
    let path = f.write("extra", EXTRA);
    let program = format!(
        r#"BEGIN {{ while ((getline x < "{path}") > 0) print x, NR, FNR; print "done", x, NR, FNR }}"#
    );
    assert_eq!(printed(&program, b""), "x 0 0\ny 0 0\ndone y 0 0\n");

    let program = format!(r#"BEGIN {{ print getline x < "{path}"; close("{path}"); print getline x < "{path}", NR, FNR }}"#);
    assert_eq!(printed(&program, b""), "1\n1 0 0\n");
}

#[test]
fn redirected_getline_in_end_rule_keeps_main_counts() {
    let f = Fixture::new("end");
    let path = f.write("extra", EXTRA);
    let program = format!(r#"END {{ print (getline < "{path}"), $0, NR, FNR }}"#);
    assert_eq!(printed(&program, MAIN), "1 x 3 3\n");
    let program = format!(r#"{{ getline < "{path}" }} END {{ print NR, FNR }}"#);
    assert_eq!(printed(&program, MAIN), "3 3\n");
}

#[test]
fn assigned_nr_is_the_counter_source_of_truth() {
    assert_eq!(
        printed(r#"BEGIN { NR = 10 } { getline x; print NR, FNR, x }"#, MAIN),
        "12 2 b\n13 3 b\n"
    );
    assert_eq!(
        printed(r#"BEGIN { NR = 10 } { getline; print NR, FNR, $0 }"#, MAIN),
        "12 2 b\n13 3 c\n"
    );
}

#[test]
fn implicit_stdin_keeps_fnr_assigned_in_begin() {
    assert_eq!(
        printed(r#"BEGIN { FNR = 10 } { print NR, FNR } END { print "E", NR, FNR }"#, b"x\ny\n"),
        "1 11\n2 12\nE 2 12\n"
    );
    assert_eq!(
        printed(r#"BEGIN { FNR = 10 } END { print NR, FNR }"#, b""),
        "0 10\n"
    );
}

#[test]
fn fnr_restarts_for_each_file_after_getline() {
    let f = Fixture::new("files");
    let main_path = f.write("main", MAIN);
    let extra_path = f.write("extra", EXTRA);
    let program = r#"FNR == 1 { print "newfile", FILENAME, NR, FNR } NR < 3 { getline x }"#;
    assert_eq!(
        printed_files(program, &[&main_path, &extra_path]),
        format!("newfile {main_path} 1 1\nnewfile {extra_path} 4 1\n")
    );
}
