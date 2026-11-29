// Focused integration tests for util round 55: GNU-compatible basename/dirname
// edge cases. Covers suffix equality, usage diagnostics, trailing slashes,
// multiple operands, -- handling, and raw (possibly non-UTF-8) byte operands.
// Self-contained: only the sfc binaries under test are executed.
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::process::{Command, Output, Stdio};

fn arg(text: &str) -> OsString {
    OsString::from(text)
}

fn raw(bytes: &[u8]) -> OsString {
    OsString::from_vec(bytes.to_vec())
}

fn run(bin: &str, args: &[OsString]) -> Output {
    Command::new(bin)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn expect(bin: &str, args: &[OsString], code: i32, stdout: &[u8], stderr: &[u8]) {
    let out = run(bin, args);
    assert_eq!(
        out.status.code(),
        Some(code),
        "{bin} {args:?}\nstdout: {:?}\nstderr: {:?}",
        out.stdout,
        out.stderr
    );
    assert_eq!(out.stdout, stdout, "{bin} {args:?}\nstderr: {:?}", out.stderr);
    assert_eq!(out.stderr, stderr, "{bin} {args:?}\nstdout: {:?}", out.stdout);
}

#[test]
fn basename_suffix_equality_preserves_component() {
    let bin = env!("CARGO_BIN_EXE_basename");
    let cases: &[(&[&str], &[u8])] = &[
        (&["foo", "foo"], b"foo\n"),
        (&[".txt", ".txt"], b".txt\n"),
        (&["/", "/"], b"/\n"),
        (&["abc/", "abc"], b"abc\n"),
        (&["version.txt", "version.txt"], b"version.txt\n"),
        (&["--suffix=foo", "foo"], b"foo\n"),
        (&["-sfoo", "foo"], b"foo\n"),
        (&["-s", ".txt", "a.txt", ".txt", "b.txt"], b"a\n.txt\nb\n"),
        (&["-a", "-s", ".log", ".log", "x.log", ".log"], b".log\nx\n.log\n"),
        (&["-z", "foo", "foo"], b"foo\0"),
    ];
    for (args, stdout) in cases {
        let operands: Vec<OsString> = args.iter().map(|s| arg(s)).collect();
        expect(bin, &operands, 0, stdout, b"");
    }
}

#[test]
fn basename_option_and_operand_diagnostics_match_gnu() {
    let bin = env!("CARGO_BIN_EXE_basename");
    let try_help = b"Try 'basename --help' for more information.\n";
    let cases: &[(&[&str], &[u8])] = &[
        (&[], b"basename: missing operand\n"),
        (&["a", "b", "c"], b"basename: extra operand 'c'\n"),
        (
            &["--suffix"],
            b"basename: option '--suffix' requires an argument\n",
        ),
        (&["-s"], b"basename: option requires an argument -- 's'\n"),
        (&["-q", "a"], b"basename: invalid option -- 'q'\n"),
        (&["--bogus", "a"], b"basename: unrecognized option '--bogus'\n"),
        (
            &["--bogus=x", "a"],
            b"basename: unrecognized option '--bogus=x'\n",
        ),
        (
            &["--zero=x", "a"],
            b"basename: option '--zero' doesn't allow an argument\n",
        ),
        (
            &["--multiple=x", "a"],
            b"basename: option '--multiple' doesn't allow an argument\n",
        ),
    ];
    for (args, prefix) in cases {
        let operands: Vec<OsString> = args.iter().map(|s| arg(s)).collect();
        let mut stderr = prefix.to_vec();
        stderr.extend_from_slice(try_help);
        expect(bin, &operands, 1, b"", &stderr);
    }
}

#[test]
fn basename_preserves_non_utf8_bytes() {
    let bin = env!("CARGO_BIN_EXE_basename");
    expect(
        bin,
        &[raw(b"a\xffb.txt"), arg(".txt")],
        0,
        b"a\xffb\n",
        b"",
    );
    expect(
        bin,
        &[arg("-a"), raw(b"x\xff"), raw(b"\xfey")],
        0,
        b"x\xff\n\xfey\n",
        b"",
    );
    expect(bin, &[arg("-z"), raw(b"q\xfe")], 0, b"q\xfe\0", b"");
    expect(
        bin,
        &[raw(b"foo\xff.txt"), raw(b"\xff.txt")],
        0,
        b"foo\n",
        b"",
    );
}

#[test]
fn dirname_option_diagnostics_match_gnu() {
    let bin = env!("CARGO_BIN_EXE_dirname");
    let try_help = b"Try 'dirname --help' for more information.\n";
    let cases: &[(&[&str], &[u8])] = &[
        (&[], b"dirname: missing operand\n"),
        (&["-q", "a"], b"dirname: invalid option -- 'q'\n"),
        (&["-zq", "a"], b"dirname: invalid option -- 'q'\n"),
        (&["--bogus", "a"], b"dirname: unrecognized option '--bogus'\n"),
        (
            &["--bogus=x", "a"],
            b"dirname: unrecognized option '--bogus=x'\n",
        ),
        (
            &["--zero=yes", "a"],
            b"dirname: option '--zero' doesn't allow an argument\n",
        ),
    ];
    for (args, prefix) in cases {
        let operands: Vec<OsString> = args.iter().map(|s| arg(s)).collect();
        let mut stderr = prefix.to_vec();
        stderr.extend_from_slice(try_help);
        expect(bin, &operands, 1, b"", &stderr);
    }
}

#[test]
fn dirname_preserves_non_utf8_bytes() {
    let bin = env!("CARGO_BIN_EXE_dirname");
    expect(bin, &[raw(b"\xff/x")], 0, b"\xff\n", b"");
    expect(bin, &[arg("ok/y"), raw(b"a\xff")], 0, b"ok\n.\n", b"");
    expect(bin, &[arg("-z"), raw(b"p\xfe/q")], 0, b"p\xfe\0", b"");
    expect(bin, &[raw(b"\xff"), arg("-z"), arg("a/b")], 0, b".\0a\0", b"");
}

#[test]
fn dirname_path_trimming_controls() {
    let bin = env!("CARGO_BIN_EXE_dirname");
    expect(bin, &[arg("///a///b///")], 0, b"///a\n", b"");
    expect(bin, &[arg("//foo//bar")], 0, b"//foo\n", b"");
    expect(bin, &[arg("a//b")], 0, b"a\n", b"");
    expect(bin, &[arg("--"), arg("-x")], 0, b".\n", b"");
    expect(bin, &[arg("")], 0, b".\n", b"");
    expect(bin, &[arg("-z"), arg("a/b"), arg("c/d")], 0, b"a\0c\0", b"");
}
