// Focused integration tests for util round 56: GNU-compatible join option
// validation and -i key emission. Self-contained: only the sfc join binary is
// executed, with expected outputs derived from the documented probe cases.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn testdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round56-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_join"))
        .current_dir(dir)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run join")
}

fn expect(dir: &Path, args: &[&str], code: i32, stdout: &[u8], stderr: &[u8]) {
    let out = run(dir, args);
    assert_eq!(
        out.status.code(),
        Some(code),
        "join {args:?}\nstdout: {:?}\nstderr: {:?}",
        out.stdout,
        out.stderr
    );
    assert_eq!(out.stdout, stdout, "join {args:?}\nstderr: {:?}", out.stderr);
    assert_eq!(out.stderr, stderr, "join {args:?}\nstdout: {:?}", out.stdout);
}

fn colon_files(dir: &Path) {
    fs::write(dir.join("a"), b"a:1:x\nb:2:y\n").expect("write a");
    fs::write(dir.join("b"), b"a:3:p\nc:4:q\n").expect("write b");
}

fn case_files(dir: &Path) {
    fs::write(dir.join("case1"), b"a b\nA c\nb d\n").expect("write case1");
    fs::write(dir.join("case2"), b"a X\nB Y\n").expect("write case2");
}

#[test]
fn separator_validation_matches_gnu_under_c_locale() {
    let dir = testdir("separator");
    colon_files(&dir);

    expect(
        &dir,
        &["-t", "::", "a", "b"],
        1,
        b"",
        b"join: multi-character tab '::'\n",
    );
    expect(
        &dir,
        &["-t", "\\t", "a", "b"],
        1,
        b"",
        b"join: multi-character tab '\\\\t'\n",
    );
    expect(
        &dir,
        &["-t", "\\\\", "a", "b"],
        1,
        b"",
        b"join: multi-character tab '\\\\\\\\'\n",
    );
    expect(
        &dir,
        &["-t", "é", "a", "b"],
        1,
        b"",
        b"join: multi-character tab '\\303\\251'\n",
    );
}

#[test]
fn empty_separator_uses_whole_lines_and_space_output_separator() {
    let dir = testdir("empty_separator");
    fs::write(dir.join("whole1"), b"ab\ncd\n").expect("write whole1");
    fs::write(dir.join("whole2"), b"ab\nef\n").expect("write whole2");

    expect(&dir, &["-t", "", "whole1", "whole2"], 0, b"ab\n", b"");
    expect(
        &dir,
        &["-t", "", "-o", "0,1.2,2.2", "whole1", "whole2"],
        0,
        b"ab  \n",
        b"",
    );
    expect(
        &dir,
        &[
            "-t", "", "-a1", "-e", "NA", "-o", "0,1.2,2.2", "whole1", "whole2",
        ],
        0,
        b"ab NA NA\ncd NA NA\n",
        b"",
    );
}

#[test]
fn field_and_file_number_validation_matches_gnu() {
    let dir = testdir("numbers");
    colon_files(&dir);

    let cases: &[(&[&str], &[u8])] = &[
        (&["-1", "0", "a", "b"], b"join: invalid field number: '0'\n"),
        (&["-2", "0", "a", "b"], b"join: invalid field number: '0'\n"),
        (&["-j", "0", "a", "b"], b"join: invalid field number: '0'\n"),
        (&["-1", "-1", "a", "b"], b"join: invalid field number: '-1'\n"),
        (&["-1", "x", "a", "b"], b"join: invalid field number: 'x'\n"),
        (&["-a", "0", "a", "b"], b"join: invalid file number: '0'\n"),
        (&["-a", "3", "a", "b"], b"join: invalid file number: '3'\n"),
        (&["-v", "0", "a", "b"], b"join: invalid file number: '0'\n"),
        (&["-v", "3", "a", "b"], b"join: invalid file number: '3'\n"),
    ];
    for (args, stderr) in cases {
        expect(&dir, args, 1, b"", stderr);
    }
}

#[test]
fn output_field_spec_diagnostics_match_gnu() {
    let dir = testdir("ofields");
    colon_files(&dir);

    let cases: &[(&str, &[u8])] = &[
        ("1.0", b"join: invalid field number: '0'\n"),
        ("3.1", b"join: invalid file number in field spec: '3.1'\n"),
        ("1.x", b"join: invalid field number: 'x'\n"),
        ("x.1", b"join: invalid file number in field spec: 'x.1'\n"),
        ("1", b"join: invalid field specifier: '1'\n"),
        ("0.1", b"join: invalid field specifier: '0.1'\n"),
        ("1.1.2", b"join: invalid field number: '1.2'\n"),
        ("", b"join: invalid file number in field spec: ''\n"),
        ("0  1.1", b"join: invalid file number in field spec: ''\n"),
    ];
    for (spec, stderr) in cases {
        expect(&dir, &["-o", spec, "a", "b"], 1, b"", stderr);
    }
}

#[test]
fn ignore_case_emits_each_matched_rows_own_key() {
    let dir = testdir("ignore_case");
    case_files(&dir);

    expect(
        &dir,
        &["-i", "-o", "0", "case1", "case2"],
        0,
        b"a\nA\nb\n",
        b"",
    );
    expect(
        &dir,
        &["-i", "case1", "case2"],
        0,
        b"a b X\nA c X\nb d Y\n",
        b"",
    );
    expect(
        &dir,
        &["-i", "-a1", "case1", "case2"],
        0,
        b"a b X\nA c X\nb d Y\n",
        b"",
    );
}

#[test]
fn operand_and_option_diagnostics_match_gnu() {
    let dir = testdir("diagnostics");
    colon_files(&dir);
    let try_help = b"Try 'join --help' for more information.\n";

    let mut no_operand = b"join: missing operand\n".to_vec();
    no_operand.extend_from_slice(try_help);
    expect(&dir, &[], 1, b"", &no_operand);

    let mut missing_after = b"join: missing operand after 'a'\n".to_vec();
    missing_after.extend_from_slice(try_help);
    expect(&dir, &["a"], 1, b"", &missing_after);

    let mut extra = b"join: extra operand 'c'\n".to_vec();
    extra.extend_from_slice(try_help);
    expect(&dir, &["a", "b", "c"], 1, b"", &extra);

    let mut bad_option = b"join: invalid option -- 'q'\n".to_vec();
    bad_option.extend_from_slice(try_help);
    expect(&dir, &["-q", "a", "b"], 1, b"", &bad_option);
}

#[test]
fn basic_join_and_empty_field_replacement_still_work() {
    let dir = testdir("controls");
    colon_files(&dir);
    expect(&dir, &["-t", ":", "a", "b"], 0, b"a:1:x:3:p\n", b"");
    expect(
        &dir,
        &["-t", ":", "-o", "0,1.2,2.2", "a", "b"],
        0,
        b"a:1:3\n",
        b"",
    );

    fs::write(dir.join("e1"), b"a::x\nb:2:y\n").expect("write e1");
    fs::write(dir.join("e2"), b"a:3:z\n").expect("write e2");
    expect(
        &dir,
        &["-t", ":", "-e", "NA", "-a1", "e1", "e2"],
        0,
        b"a:NA:x:3:z\nb:2:y\n",
        b"",
    );
}
