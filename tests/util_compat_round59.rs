// Focused integration tests for util round 59: GNU-compatible comm/paste
// option, delimiter, operand and diagnostic handling. Self-contained: only the
// sfc comm and paste binaries are executed, with expected outputs derived from
// the documented differential probe cases.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn testdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round59-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(binary: &str, dir: &Path, args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(binary)
        .current_dir(dir)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("run {binary}: {error}"));
    child
        .stdin
        .take()
        .expect("stdin pipe")
        .write_all(stdin)
        .expect("write stdin");
    child.wait_with_output().expect("wait for child")
}

fn run_comm(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_comm"), dir, args, b"")
}

fn run_paste(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_paste"), dir, args, b"")
}

fn expect(output: Output, tool: &str, args: &[&str], code: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{tool} {args:?}\nstdout: {:?}\nstderr: {:?}",
        output.stdout,
        output.stderr
    );
    assert_eq!(
        output.stdout,
        stdout,
        "{tool} {args:?}\nstderr: {:?}",
        output.stderr
    );
    assert_eq!(
        output.stderr,
        stderr,
        "{tool} {args:?}\nstdout: {:?}",
        output.stdout
    );
}

fn sorted_files(dir: &Path) {
    fs::write(dir.join("f1"), b"a\nb\nc\n").expect("write f1");
    fs::write(dir.join("f2"), b"b\nc\nd\n").expect("write f2");
}

fn paste_files(dir: &Path) {
    fs::write(dir.join("p1"), b"a\nb\nc\n").expect("write p1");
    fs::write(dir.join("p2"), b"1\n2\n3\n").expect("write p2");
}

#[test]
fn comm_total_argument_and_option_errors_include_try_line() {
    let dir = testdir("comm_options");
    sorted_files(&dir);

    expect(
        run_comm(&dir, &["--total=none", "f1", "f2"]),
        "comm",
        &["--total=none", "f1", "f2"],
        1,
        b"",
        b"comm: option '--total' doesn't allow an argument\nTry 'comm --help' for more information.\n",
    );
    expect(
        run_comm(&dir, &["--total=x", "f1", "f2"]),
        "comm",
        &["--total=x", "f1", "f2"],
        1,
        b"",
        b"comm: option '--total' doesn't allow an argument\nTry 'comm --help' for more information.\n",
    );
    expect(
        run_comm(&dir, &["--no-total", "f1", "f2"]),
        "comm",
        &["--no-total", "f1", "f2"],
        1,
        b"",
        b"comm: unrecognized option '--no-total'\nTry 'comm --help' for more information.\n",
    );
    expect(
        run_comm(&dir, &["-Q", "f1", "f2"]),
        "comm",
        &["-Q", "f1", "f2"],
        1,
        b"",
        b"comm: invalid option -- 'Q'\nTry 'comm --help' for more information.\n",
    );
}

#[test]
fn comm_operand_counts_use_gnu_wording() {
    let dir = testdir("comm_operands");
    sorted_files(&dir);

    expect(
        run_comm(&dir, &[]),
        "comm",
        &[],
        1,
        b"",
        b"comm: missing operand\nTry 'comm --help' for more information.\n",
    );
    expect(
        run_comm(&dir, &["f1"]),
        "comm",
        &["f1"],
        1,
        b"",
        b"comm: missing operand after 'f1'\nTry 'comm --help' for more information.\n",
    );
    expect(
        run_comm(&dir, &["f1", "f2", "f1"]),
        "comm",
        &["f1", "f2", "f1"],
        1,
        b"",
        b"comm: extra operand 'f1'\nTry 'comm --help' for more information.\n",
    );
}

#[test]
fn comm_empty_output_delimiter_uses_nul_separators() {
    let dir = testdir("comm_odelim");
    sorted_files(&dir);

    let expected = b"a\n\0\0b\n\0\0c\n\0d\n";
    expect(
        run_comm(&dir, &["--output-delimiter=", "f1", "f2"]),
        "comm",
        &["--output-delimiter=", "f1", "f2"],
        0,
        expected,
        b"",
    );
    expect(
        run_comm(&dir, &["--output-delimiter", "", "f1", "f2"]),
        "comm",
        &["--output-delimiter", "", "f1", "f2"],
        0,
        expected,
        b"",
    );
    expect(
        run_comm(&dir, &["-3", "--output-delimiter=", "f1", "f2"]),
        "comm",
        &["-3", "--output-delimiter=", "f1", "f2"],
        0,
        b"a\n\0d\n",
        b"",
    );
    expect(
        run_comm(&dir, &["--total", "--output-delimiter=", "f1", "f2"]),
        "comm",
        &["--total", "--output-delimiter=", "f1", "f2"],
        0,
        b"a\n\0\0b\n\0\0c\n\0d\n1\x001\x002\x00total\n",
        b"",
    );
    expect(
        run_comm(&dir, &["-z", "--output-delimiter=", "f1", "f2"]),
        "comm",
        &["-z", "--output-delimiter=", "f1", "f2"],
        0,
        b"a\nb\nc\n\0\0b\nc\nd\n\0",
        b"",
    );
}

#[test]
fn comm_accepts_unique_long_option_abbreviations() {
    let dir = testdir("comm_abbrev");
    sorted_files(&dir);

    expect(
        run_comm(&dir, &["--output=", "f1", "f2"]),
        "comm",
        &["--output=", "f1", "f2"],
        0,
        b"a\n\0\0b\n\0\0c\n\0d\n",
        b"",
    );
    expect(
        run_comm(&dir, &["--check-o", "f1", "f2"]),
        "comm",
        &["--check-o", "f1", "f2"],
        0,
        b"a\n\t\tb\n\t\tc\n\td\n",
        b"",
    );
    expect(
        run_comm(&dir, &["--nocheck", "f1", "f2"]),
        "comm",
        &["--nocheck", "f1", "f2"],
        0,
        b"a\n\t\tb\n\t\tc\n\td\n",
        b"",
    );
}

#[test]
fn comm_two_stdin_operands_interleave_and_report_error() {
    let dir = testdir("comm_two_dash");
    let output = run(
        env!("CARGO_BIN_EXE_comm"),
        &dir,
        &["-", "-"],
        b"r1\nr2\nr3\n",
    );
    expect(
        output,
        "comm",
        &["-", "-"],
        1,
        b"r1\n\tr2\nr3\n",
        b"comm: -\n",
    );
}

#[test]
fn comm_open_errors_have_no_os_error_suffix() {
    let dir = testdir("comm_io");
    sorted_files(&dir);
    fs::create_dir(dir.join("adir")).expect("create directory");

    expect(
        run_comm(&dir, &["nope", "f2"]),
        "comm",
        &["nope", "f2"],
        1,
        b"",
        b"comm: nope: No such file or directory\n",
    );
    expect(
        run_comm(&dir, &["adir", "f2"]),
        "comm",
        &["adir", "f2"],
        1,
        b"",
        b"comm: adir: Is a directory\n",
    );
}

#[test]
fn paste_rejects_trailing_unescaped_backslash_without_try_line() {
    let dir = testdir("paste_bs");
    paste_files(&dir);

    expect(
        run_paste(&dir, &["-d", "\\", "p1", "p2"]),
        "paste",
        &["-d", "\\", "p1", "p2"],
        1,
        b"",
        b"paste: delimiter list ends with an unescaped backslash: \\\n",
    );
    expect(
        run_paste(&dir, &["--delimiters=\\", "p1", "p2"]),
        "paste",
        &["--delimiters=\\", "p1", "p2"],
        1,
        b"",
        b"paste: delimiter list ends with an unescaped backslash: \\\n",
    );
}

#[test]
fn paste_nul_escape_terminates_delimiter_list() {
    let dir = testdir("paste_nul");
    paste_files(&dir);

    for value in ["\\0", "\\00", "\\012", ""] {
        expect(
            run_paste(&dir, &["-d", value, "p1", "p2"]),
            "paste",
            &["-d", value, "p1", "p2"],
            0,
            b"a1\nb2\nc3\n",
            b"",
        );
    }
}

#[test]
fn paste_option_errors_include_gnu_try_line() {
    let dir = testdir("paste_options");
    paste_files(&dir);

    expect(
        run_paste(&dir, &["-Q", "p1", "p2"]),
        "paste",
        &["-Q", "p1", "p2"],
        1,
        b"",
        b"paste: invalid option -- 'Q'\nTry 'paste --help' for more information.\n",
    );
    expect(
        run_paste(&dir, &["--bogus", "p1", "p2"]),
        "paste",
        &["--bogus", "p1", "p2"],
        1,
        b"",
        b"paste: unrecognized option '--bogus'\nTry 'paste --help' for more information.\n",
    );
    expect(
        run_paste(&dir, &["-d"]),
        "paste",
        &["-d"],
        1,
        b"",
        b"paste: option requires an argument -- 'd'\nTry 'paste --help' for more information.\n",
    );
    expect(
        run_paste(&dir, &["--delimiters"]),
        "paste",
        &["--delimiters"],
        1,
        b"",
        b"paste: option '--delimiters' requires an argument\nTry 'paste --help' for more information.\n",
    );
}

#[test]
fn paste_open_errors_suppress_parallel_rows_but_continue_in_serial_mode() {
    let dir = testdir("paste_io");
    fs::write(dir.join("one"), b"x\n").expect("write one");
    fs::create_dir(dir.join("adir")).expect("create directory");

    expect(
        run_paste(&dir, &["nope", "one"]),
        "paste",
        &["nope", "one"],
        1,
        b"",
        b"paste: nope: No such file or directory\n",
    );
    expect(
        run_paste(&dir, &["-s", "nope", "one"]),
        "paste",
        &["-s", "nope", "one"],
        1,
        b"x\n",
        b"paste: nope: No such file or directory\n",
    );
    expect(
        run_paste(&dir, &["adir", "one"]),
        "paste",
        &["adir", "one"],
        1,
        b"\tx\n",
        b"paste: adir: Is a directory\n",
    );
}

#[test]
fn paste_serial_emits_one_record_per_operand() {
    let dir = testdir("paste_serial");
    fs::write(dir.join("empty"), b"").expect("write empty file");
    fs::write(dir.join("one"), b"x\n").expect("write one");

    expect(
        run_paste(&dir, &["-s", "empty", "one"]),
        "paste",
        &["-s", "empty", "one"],
        0,
        b"\nx\n",
        b"",
    );
    expect(
        run_paste(&dir, &["-s", "one", "empty"]),
        "paste",
        &["-s", "one", "empty"],
        0,
        b"x\n\n",
        b"",
    );
    let output = run(
        env!("CARGO_BIN_EXE_paste"),
        &dir,
        &["-s", "-", "-"],
        b"r1\nr2\nr3\n",
    );
    expect(
        output,
        "paste",
        &["-s", "-", "-"],
        0,
        b"r1\tr2\tr3\n\n",
        b"",
    );
    let output = run(
        env!("CARGO_BIN_EXE_paste"),
        &dir,
        &["-s", "-z", "-", "-"],
        b"a\0b\0c\0",
    );
    expect(
        output,
        "paste",
        &["-s", "-z", "-", "-"],
        0,
        b"a\tb\tc\0\0",
        b"",
    );
}

#[test]
fn comm_and_paste_basic_modes_remain_intact() {
    let dir = testdir("controls");
    sorted_files(&dir);
    paste_files(&dir);

    expect(
        run_comm(&dir, &["f1", "f2"]),
        "comm",
        &["f1", "f2"],
        0,
        b"a\n\t\tb\n\t\tc\n\td\n",
        b"",
    );
    expect(
        run_comm(&dir, &["--total", "f1", "f2"]),
        "comm",
        &["--total", "f1", "f2"],
        0,
        b"a\n\t\tb\n\t\tc\n\td\n1\t1\t2\ttotal\n",
        b"",
    );
    expect(
        run_paste(&dir, &["p1", "p2"]),
        "paste",
        &["p1", "p2"],
        0,
        b"a\t1\nb\t2\nc\t3\n",
        b"",
    );
    expect(
        run_paste(&dir, &["-s", "p1", "p2"]),
        "paste",
        &["-s", "p1", "p2"],
        0,
        b"a\tb\tc\n1\t2\t3\n",
        b"",
    );
    expect(
        run_paste(&dir, &["-d", "::", "p1", "p2"]),
        "paste",
        &["-d", "::", "p1", "p2"],
        0,
        b"a:1\nb:2\nc:3\n",
        b"",
    );
}
