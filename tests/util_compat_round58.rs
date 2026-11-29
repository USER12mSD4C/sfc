// Focused integration tests for util round 58: GNU-compatible uniq key
// selection and option validation. Self-contained: only the sfc binary is
// executed; expected bytes come from the differential probe's GNU reference.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sfc-util-round58-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uniq"))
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
        .unwrap_or_else(|e| panic!("run uniq {args:?}: {e}"))
}

fn expect(out: &Output, code: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(
        out.status.code(),
        Some(code),
        "stdout: {:?}\nstderr: {:?}",
        out.stdout,
        out.stderr
    );
    assert_eq!(out.stdout, stdout, "stderr: {:?}", out.stderr);
    assert_eq!(out.stderr, stderr, "stdout: {:?}", out.stdout);
}

fn try_help() -> &'static [u8] {
    b"Try 'uniq --help' for more information.\n"
}

fn setup(dir: &Path) {
    fs::write(dir.join("u1"), b"a\na\nb\nb\nb\nc\nA\na\n").expect("write u1");
    fs::write(
        dir.join("k1"),
        b"aa bb cc\naa bb dd\nxx bb cc\nzz ee ff\n",
    )
    .expect("write k1");
    fs::write(dir.join("zu"), b"x\0x\0y\0y\0").expect("write zu");
    fs::write(dir.join("distinct"), b"a1\na2\na3\nb1\nb2\n").expect("write distinct");
    fs::write(dir.join("e1"), b"").expect("write e1");
    fs::write(dir.join("e2"), b"").expect("write e2");
}

#[test]
fn uniq_round58_basics_are_unchanged() {
    let dir = fixture("basics");
    setup(&dir);
    expect(&run(&dir, &["u1"]), 0, b"a\nb\nc\nA\na\n", b"");
    expect(
        &run(&dir, &["-c", "u1"]),
        0,
        b"      2 a\n      3 b\n      1 c\n      1 A\n      1 a\n",
        b"",
    );
    expect(&run(&dir, &["-D", "u1"]), 0, b"a\na\nb\nb\nb\n", b"");
    expect(
        &run(&dir, &["-f", "1", "-w", "2", "k1"]),
        0,
        b"aa bb cc\nzz ee ff\n",
        b"",
    );
    expect(
        &run(&dir, &["--group=prepend", "u1"]),
        0,
        b"\na\na\n\nb\nb\nb\n\nc\n\nA\n\na\n",
        b"",
    );
    let mut err = b"uniq: printing all duplicated lines and repeat counts is meaningless\n".to_vec();
    err.extend_from_slice(try_help());
    expect(&run(&dir, &["-c", "-D", "u1"]), 1, b"", &err);
}

#[test]
fn uniq_round58_w0_selects_empty_key() {
    let dir = fixture("w0");
    setup(&dir);
    expect(&run(&dir, &["-w", "0", "u1"]), 0, b"a\n", b"");
    expect(&run(&dir, &["-w0", "u1"]), 0, b"a\n", b"");
    expect(&run(&dir, &["--check-chars=0", "u1"]), 0, b"a\n", b"");
    expect(&run(&dir, &["-c", "-w", "0", "u1"]), 0, b"      8 a\n", b"");
    expect(&run(&dir, &["-d", "-w", "0", "u1"]), 0, b"a\n", b"");
    expect(
        &run(&dir, &["-D", "-w", "0", "u1"]),
        0,
        b"a\na\nb\nb\nb\nc\nA\na\n",
        b"",
    );
    expect(&run(&dir, &["-u", "-w", "0", "u1"]), 0, b"", b"");
    expect(&run(&dir, &["-w", "0", "-i", "u1"]), 0, b"a\n", b"");
    expect(&run(&dir, &["-w", "0", "-z", "zu"]), 0, b"x\0", b"");
}

#[test]
fn uniq_round58_w0_with_group_and_field_options() {
    let dir = fixture("w0_modes");
    setup(&dir);
    expect(&run(&dir, &["-w", "0", "-f", "1", "k1"]), 0, b"aa bb cc\n", b"");
    expect(
        &run(&dir, &["-w", "0", "--group", "u1"]),
        0,
        b"a\na\nb\nb\nb\nc\nA\na\n",
        b"",
    );
    expect(
        &run(&dir, &["-w", "0", "--all-repeated=separate", "u1"]),
        0,
        b"a\na\nb\nb\nb\nc\nA\na\n",
        b"",
    );
}

#[test]
fn uniq_round58_fields_operand_validation() {
    let dir = fixture("fields");
    setup(&dir);
    expect(
        &run(&dir, &["-f", "x", "u1"]),
        1,
        b"",
        b"uniq: x: invalid number of fields to skip\n",
    );
    expect(
        &run(&dir, &["-f", "-1", "u1"]),
        1,
        b"",
        b"uniq: -1: invalid number of fields to skip\n",
    );
    expect(
        &run(&dir, &["--skip-fields=x", "u1"]),
        1,
        b"",
        b"uniq: x: invalid number of fields to skip\n",
    );
    expect(
        &run(&dir, &["--skip-fields=-1", "u1"]),
        1,
        b"",
        b"uniq: -1: invalid number of fields to skip\n",
    );
    expect(
        &run(&dir, &["-f", "1x", "u1"]),
        1,
        b"",
        b"uniq: 1x: invalid number of fields to skip\n",
    );
    let mut err = b"uniq: option requires an argument -- 'f'\n".to_vec();
    err.extend_from_slice(try_help());
    expect(&run(&dir, &["-f"]), 1, b"", &err);
    expect(
        &run(&dir, &["-f", "18446744073709551616", "k1"]),
        0,
        b"aa bb cc\n",
        b"",
    );
    expect(
        &run(&dir, &["-f", "+1", "k1"]),
        0,
        b"aa bb cc\naa bb dd\nxx bb cc\nzz ee ff\n",
        b"",
    );
}

#[test]
fn uniq_round58_bytes_operand_validation() {
    let dir = fixture("bytes");
    setup(&dir);
    expect(
        &run(&dir, &["-s", "x", "u1"]),
        1,
        b"",
        b"uniq: x: invalid number of bytes to skip\n",
    );
    expect(
        &run(&dir, &["-s", "-2", "u1"]),
        1,
        b"",
        b"uniq: -2: invalid number of bytes to skip\n",
    );
    expect(
        &run(&dir, &["-w", "x", "u1"]),
        1,
        b"",
        b"uniq: x: invalid number of bytes to compare\n",
    );
    expect(
        &run(&dir, &["--check-chars=x", "u1"]),
        1,
        b"",
        b"uniq: x: invalid number of bytes to compare\n",
    );
    expect(
        &run(&dir, &["--check-chars=-2", "u1"]),
        1,
        b"",
        b"uniq: -2: invalid number of bytes to compare\n",
    );
}

#[test]
fn uniq_round58_repeated_and_unique_filters_compose() {
    let dir = fixture("modes");
    setup(&dir);
    expect(&run(&dir, &["-d", "-u", "u1"]), 0, b"", b"");
    expect(&run(&dir, &["-D", "-u", "u1"]), 0, b"a\nb\nb\n", b"");
    // With distinct lines sharing a key, -D -u drops the last line of each run.
    expect(
        &run(&dir, &["-D", "-u", "-w", "1", "distinct"]),
        0,
        b"a1\na2\nb1\n",
        b"",
    );
}

#[test]
fn uniq_round58_method_and_operand_diagnostics() {
    let dir = fixture("diagnostics");
    setup(&dir);
    let mut err = b"uniq: invalid argument 'x' for '--group'\n\
Valid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'\n"
        .to_vec();
    err.extend_from_slice(try_help());
    expect(&run(&dir, &["--group=x", "u1"]), 1, b"", &err);

    let mut err = b"uniq: extra operand 'e2'\n".to_vec();
    err.extend_from_slice(try_help());
    expect(&run(&dir, &["u1", "e1", "e2"]), 1, b"", &err);

    expect(
        &run(&dir, &["nope"]),
        1,
        b"",
        b"uniq: nope: No such file or directory\n",
    );

    let mut err = b"uniq: invalid option -- 'Q'\n".to_vec();
    err.extend_from_slice(try_help());
    expect(&run(&dir, &["-Q", "u1"]), 1, b"", &err);
}
