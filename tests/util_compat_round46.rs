use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cut"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u46-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str], input: &[u8]) -> (Vec<u8>, Vec<u8>, i32) {
    run_in(Path::new("."), args, input, "C")
}

fn run_in(dir: &Path, args: &[&str], input: &[u8], locale: &str) -> (Vec<u8>, Vec<u8>, i32) {
    let mut child = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", locale)
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The child may exit before reading all input (for example on a parse
    // error), so a broken pipe here is expected and not a test failure.
    let _ = child.stdin.take().unwrap().write_all(input);
    let out = child.wait_with_output().unwrap();
    (
        out.stdout,
        out.stderr,
        out.status.code().unwrap_or(-1),
    )
}

fn err_text(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr).into_owned()
}

const TRY_HINT: &str = "Try 'cut --help' for more information.\n";

#[test]
fn cut_terminates_unterminated_records() {
    let (out, err, rc) = run(&["-b2"], b"abc");
    assert_eq!(rc, 0);
    assert!(err.is_empty());
    assert_eq!(out, b"b\n");

    let (out, _, rc) = run(&["-d:", "-f1"], b"a:b");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a\n");

    let (out, _, rc) = run(&["-z", "-d:", "-f2"], b"a:b");
    assert_eq!(rc, 0);
    assert_eq!(out, b"b\0");
}

#[test]
fn cut_treats_cr_as_ordinary_data() {
    let dir = temp_dir("cr");
    fs::write(dir.join("crlf"), b"a:b\r\n").unwrap();
    fs::write(dir.join("bytes"), b"abc\r\n").unwrap();

    let (out, _, rc) = run_in(&dir, &["-d:", "-f1", "crlf"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a\n");

    let (out, _, rc) = run_in(&dir, &["-d:", "-f2", "--complement", "crlf"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a\n");

    let (out, _, rc) = run_in(&dir, &["-b4", "bytes"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\r\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cut_output_delimiter_applies_to_bytes_and_chars() {
    let (out, _, rc) = run(&["-b1,3", "--output-delimiter=,"], b"abc\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a,c\n");

    let (out, _, rc) = run(&["-c1,3", "--output-delimiter=,"], b"abc\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a,c\n");
}

#[test]
fn cut_output_delimiter_follows_command_line_ranges() {
    let (out, _, rc) = run(&["-b1,2", "--output-delimiter=,"], b"abcde\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a,b\n");

    // Overlapping ranges form one run; merely adjacent ones stay separate.
    let (out, _, rc) = run(&["-b1-2,2-4", "--output-delimiter=,"], b"abcde\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"abcd\n");

    let (out, _, rc) = run(&["-b1-3,5-7", "--output-delimiter=,"], b"abcde\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"abc,e\n");

    let (out, _, rc) = run(
        &["-c2", "--complement", "--output-delimiter=,"],
        b"abcde\n",
    );
    assert_eq!(rc, 0);
    assert_eq!(out, b"a,cde\n");
}

#[test]
fn cut_characters_are_bytes_in_c_locale() {
    let dir = temp_dir("locale");
    fs::write(dir.join("utf"), b"\xc3\xa9abc\n").unwrap();
    fs::write(dir.join("bad"), b"\xff\xfeabc\n").unwrap();

    let (out, _, rc) = run_in(&dir, &["-c1", "utf"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\xc3\n");

    let (out, _, rc) = run_in(&dir, &["-c1,2", "utf"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\xc3\xa9\n");

    let (out, _, rc) = run_in(&dir, &["-c1", "bad"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\xff\n");

    let (out, _, rc) = run_in(&dir, &["-c2", "bad"], b"", "C");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\xfe\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cut_utf8_locale_keeps_raw_multibyte_characters() {
    let dir = temp_dir("utf8");
    fs::write(dir.join("utf"), b"\xc3\xa9abc\n").unwrap();
    let (out, _, rc) = run_in(&dir, &["-c1", "utf"], b"", "C.utf8");
    assert_eq!(rc, 0);
    assert_eq!(out, b"\xc3\xa9\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cut_delimiter_validation_matches_gnu() {
    let expected = format!("cut: the delimiter must be a single character\n{TRY_HINT}");
    for args in [
        vec!["-dab", "-f1"],
        vec!["--delimiter=abc", "-f1"],
        vec!["-dé", "-f1"],
        vec!["-d", "\\t", "-f1"],
        vec!["-d", "-f1"],
    ] {
        let (out, err, rc) = run(&args, b"a:b:c\n");
        assert_eq!(rc, 1, "args={args:?}");
        assert!(out.is_empty(), "args={args:?} out={out:?}");
        assert_eq!(err_text(&err), expected, "args={args:?}");
    }

    // An empty delimiter selects the default tab, not an error.
    let (out, err, rc) = run(&["-d", "", "-f1"], b"a:b:c\n");
    assert_eq!(rc, 0);
    assert!(err.is_empty());
    assert_eq!(out, b"a:b:c\n");
}

#[test]
fn cut_parse_errors_match_gnu() {
    let cases: &[(&[&str], &str)] = &[
        (&["-d:", "-f", "1,"], "cut: fields are numbered from 1\n"),
        (&["-d:", "-f", "3-1"], "cut: invalid decreasing range\n"),
        (&["-b", "0"], "cut: byte/character positions are numbered from 1\n"),
        (&["-b", ""], "cut: byte/character positions are numbered from 1\n"),
        (&["-b", "x"], "cut: invalid byte/character position ‘x’\n"),
        (&[], "cut: you must specify a list of bytes, characters, or fields\n"),
        (&["-b"], "cut: option requires an argument -- 'b'\n"),
    ];
    for (args, message) in cases {
        let (out, err, rc) = run(args, b"abc\n");
        assert_eq!(rc, 1, "args={args:?}");
        assert!(out.is_empty(), "args={args:?} out={out:?}");
        assert_eq!(err_text(&err), format!("{message}{TRY_HINT}"), "args={args:?}");
    }
}

#[test]
fn cut_complement_with_only_delimited_suppresses_undelimited() {
    let (out, _, rc) = run(&["-d:", "-f2", "-s", "--complement"], b"abc\n");
    assert_eq!(rc, 0);
    assert!(out.is_empty());

    let (out, _, rc) = run(&["-d:", "-f2", "--complement"], b"abc\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"abc\n");
}

#[test]
fn cut_file_errors_have_no_os_error_suffix() {
    let dir = temp_dir("errors");
    fs::create_dir_all(dir.join("adir")).unwrap();

    let (out, err, rc) = run_in(&dir, &["-f1", "nosuch"], b"", "C");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(err_text(&err), "cut: nosuch: No such file or directory\n");

    let (out, err, rc) = run_in(&dir, &["-f1", "adir"], b"", "C");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(err_text(&err), "cut: adir: Is a directory\n");
    let _ = fs::remove_dir_all(&dir);
}
