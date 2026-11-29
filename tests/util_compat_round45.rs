use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn sort_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sort"))
}

fn run_in(dir: Option<&Path>, args: &[&str], input: &[u8]) -> (String, String, i32) {
    let mut cmd = Command::new(sort_bin());
    cmd.args(args)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().expect("spawn sort");
    let write_result = child.stdin.take().expect("stdin").write_all(input);
    if let Err(e) = write_result {
        // Some option-error cases exit before consuming stdin.
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "write stdin: {}", e);
    }
    let out = child.wait_with_output().expect("wait for sort");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn run(args: &[&str], input: &[u8]) -> (String, String, i32) {
    run_in(None, args, input)
}

fn testdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round45-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn check_mode_diagnostics_and_quiet_variants() {
    let (out, err, rc) = run(&["-c"], b"b\na\n");
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "sort: -:2: disorder: a\n", 1));

    let (out, err, rc) = run(&["-c", "f"], b"b\na\n");
    // The named file does not exist here; only assert that check mode still
    // reports a read failure rather than silently succeeding.
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert!(err.contains("cannot read 'f'"));

    for opt in ["--check=quiet", "--check=silent"] {
        let (out, err, rc) = run(&[opt], b"b\na\n");
        assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 1), "{}", opt);
    }

    let (out, err, rc) = run(&["--check=diagnose-first"], b"a\nc\nb\n");
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "sort: -:3: disorder: b\n", 1));
}

#[test]
fn check_mode_reports_nul_delimiter() {
    let (_out, err, rc) = run(&["-cz"], b"b\0a\0");
    assert_eq!(rc, 1);
    assert_eq!(err, "sort: -:2: disorder: a\0");
}

#[test]
fn check_mode_rejects_extra_operand_and_output() {
    let dir = testdir("operands");
    fs::write(dir.join("a"), b"a\n").unwrap();
    fs::write(dir.join("b"), b"b\n").unwrap();
    let (_out, err, rc) = run_in(Some(&dir), &["-c", "a", "b"], b"");
    assert_eq!(rc, 2);
    assert_eq!(err, "sort: extra operand 'b' not allowed with -c\n");

    let (_out, err, rc) = run_in(Some(&dir), &["-c", "-o", "out"], b"b\na\n");
    assert_eq!(rc, 2);
    assert_eq!(err, "sort: options '-co' are incompatible\n");
    assert!(!dir.join("out").exists());
}

#[test]
fn check_unique_treats_equal_keys_as_disorder() {
    let (_out, err, rc) = run(&["-cu"], b"a\na\n");
    assert_eq!(rc, 1);
    assert_eq!(err, "sort: -:2: disorder: a\n");
}

#[test]
fn parse_errors_match_gnu_shape() {
    let (_out, err, rc) = run(&["-cq"], b"");
    assert_eq!(rc, 2);
    assert_eq!(
        err,
        "sort: invalid option -- 'q'\nTry 'sort --help' for more information.\n"
    );

    let (_out, err, rc) = run(&["-t", ""], b"a\n");
    assert_eq!(rc, 2);
    assert_eq!(err, "sort: empty tab\n");

    let (_out, err, rc) = run(&["-kfoo"], b"a\n");
    assert_eq!(rc, 2);
    assert_eq!(
        err,
        "sort: invalid number at field start: invalid count at start of 'foo'\n"
    );
}

#[test]
fn merge_accepts_keys() {
    let dir = testdir("merge");
    fs::write(dir.join("a"), b"a 1\nc 3\n").unwrap();
    fs::write(dir.join("b"), b"b 2\nd 4\n").unwrap();
    let (out, err, rc) = run_in(Some(&dir), &["-m", "-k2,2n", "a", "b"], b"");
    assert_eq!(rc, 0, "{}", err);
    assert_eq!(out, "a 1\nb 2\nc 3\nd 4\n");

    fs::write(dir.join("a"), b"1 x\n3 y\n").unwrap();
    fs::write(dir.join("b"), b"2 z\n3 w\n").unwrap();
    let (out, err, rc) = run_in(Some(&dir), &["-m", "-s", "-k1,1n", "a", "b"], b"");
    assert_eq!(rc, 0, "{}", err);
    assert_eq!(out, "1 x\n2 z\n3 y\n3 w\n");
}

#[test]
fn debug_annotations_are_interleaved_on_stdout() {
    let (out, err, rc) = run(&["--debug"], b"b a\na b\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "a b\n___\nb a\n___\n");
    assert_eq!(err, "sort: text ordering performed using simple byte comparison\n");

    let (out, err, rc) = run(&["--debug", "-k2,2n"], b"a 2\nb 1\n");
    assert_eq!(rc, 0);
    assert_eq!(out, "b 1\n  _\n___\na 2\n  _\n___\n");
    assert_eq!(
        err,
        "sort: text ordering performed using simple byte comparison\n\
         sort: numbers use '.' as a decimal point in this locale\n"
    );

    let dir = testdir("debug-merge");
    fs::write(dir.join("a"), b"a\nc\n").unwrap();
    fs::write(dir.join("b"), b"b\nd\n").unwrap();
    let (out, err, rc) = run_in(Some(&dir), &["-m", "--debug", "a", "b"], b"");
    assert_eq!(rc, 0);
    assert_eq!(out, "a\n_\nb\n_\nc\n_\nd\n_\n");
    assert_eq!(err, "sort: text ordering performed using simple byte comparison\n");
}

#[test]
fn key_character_position_counts_leading_blanks() {
    let (out, err, rc) = run(&["-k2.2,2n"], b"x 10\ny 2\n");
    assert_eq!(rc, 0, "{}", err);
    assert_eq!(out, "y 2\nx 10\n");
}

#[test]
fn version_sort_leading_zeros_and_suffixes() {
    let (out, err, rc) = run(&["-V"], b"1.02\n1.2\n1.002\n01.2\n");
    assert_eq!(rc, 0, "{}", err);
    assert_eq!(out, "01.2\n1.002\n1.02\n1.2\n");

    let (out, err, rc) = run(&["-V"], b"1a\n1\n1.1\n1a.1\n");
    assert_eq!(rc, 0, "{}", err);
    assert_eq!(out, "1\n1a\n1a.1\n1.1\n");
}
