// Focused integration tests for util round 52: GNU-compatible fold column
// accounting in the C locale. Tabs jump to the next 8-column stop, backspace
// steps back one column, bare CR resets the column, and bytes (not Unicode
// code points) are counted. Byte mode (-b) and CRLF handling stay unchanged.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn fold_bin() -> &'static str {
    env!("CARGO_BIN_EXE_fold")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u52-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(fold_bin())
        .args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn expect(args: &[&str], input: &[u8], dir: &Path, out: &[u8]) {
    let r = run(args, input, dir);
    assert_eq!(r.status.code(), Some(0), "{args:?}\nstderr:\n{}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(r.stdout, out, "{args:?}");
    assert!(r.stderr.is_empty(), "{args:?}");
}

#[test]
fn fold_default_counts_tab_stops() {
    let dir = temp_dir("tabs");
    let line = b"a\tb\tc\n";
    expect(&["-w", "2"], line, &dir, b"a\n\t\nb\n\t\nc\n");
    expect(&["-w", "4"], line, &dir, b"a\n\t\nb\n\t\nc\n");
    expect(&["-w", "8"], line, &dir, b"a\t\nb\t\nc\n");
    expect(&["-w", "9"], line, &dir, b"a\tb\n\tc\n");
    expect(&["-w", "3"], b"\t\t\n", &dir, b"\t\n\t\n");
    expect(&["-w", "4"], b"\tabcdef\n", &dir, b"\t\nabcd\nef\n");
    expect(&["-w", "4"], b"abcdef\t\n", &dir, b"abcd\nef\n\t\n");
    expect(&["-w", "3"], b"a\tb\ncd\te\n", &dir, b"a\n\t\nb\ncd\n\t\ne\n");
    expect(&["-w", "2"], b"a\tb", &dir, b"a\n\t\nb");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fold_default_backspace_moves_cursor_back() {
    let dir = temp_dir("backspace");
    let line = b"abc\x08def\n";
    expect(&["-w", "2"], line, &dir, b"ab\nc\x08de\nf\n");
    expect(&["-w", "3"], line, &dir, b"abc\x08d\nef\n");
    expect(&["-w", "1"], b"\x08\x08\n", &dir, b"\x08\x08\n");
    expect(&["-w", "4"], b"ab\x08\tcde\n", &dir, b"ab\x08\n\t\ncde\n");
    expect(&["-w", "4"], b"a\t\x08bcd\n", &dir, b"a\n\t\n\x08bcd\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fold_default_counts_bytes_in_c_locale() {
    let dir = temp_dir("bytes");
    expect(&["-w", "1"], "ééé\n".as_bytes(), &dir, b"\xc3\n\xa9\n\xc3\n\xa9\n\xc3\n\xa9\n");
    expect(&["-w", "2"], "ééé\n".as_bytes(), &dir, b"\xc3\xa9\n\xc3\xa9\n\xc3\xa9\n");
    expect(&["-w", "3"], "aébcé\n".as_bytes(), &dir, b"a\xc3\xa9\nbc\xc3\n\xa9\n");
    expect(&["-w", "3"], "𐀀𐀀\n".as_bytes(), &dir, b"\xf0\x90\x80\n\x80\xf0\x90\n\x80\x80\n");
    expect(&["-w", "3"], "é\tb\n".as_bytes(), &dir, b"\xc3\xa9\n\t\nb\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fold_default_carriage_return_resets_column() {
    let dir = temp_dir("cr");
    let line = b"abc\rdef\n";
    expect(&["-w", "2"], line, &dir, b"ab\nc\rde\nf\n");
    expect(&["-w", "4"], line, &dir, b"abc\rdef\n");
    // Only the CR of a trailing CRLF is stripped from the content.
    expect(&["-w", "2"], b"abcd\r\n", &dir, b"ab\ncd\r\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fold_spaces_uses_same_column_model() {
    let dir = temp_dir("spaces");
    expect(&["-w", "5", "-s"], b"a \tb \tc\n", &dir, b"a \n\t\nb \n\t\nc\n");
    expect(&["-w", "8", "-s"], b"a \tb \tc\n", &dir, b"a \t\nb \t\nc\n");
    expect(&["-w", "4", "-s"], b"abc\x08 def ghi\n", &dir, b"abc\x08 \ndef \nghi\n");
    expect(&["-w", "3", "-s"], "é é é\n".as_bytes(), &dir, b"\xc3\xa9 \n\xc3\xa9 \n\xc3\xa9\n");
    expect(&["-w", "5", "-s"], b"a b c d\n", &dir, b"a b \nc d\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fold_byte_mode_and_multiple_files_unchanged() {
    let dir = temp_dir("misc");
    // -b still counts every byte as one column, including tabs.
    expect(&["-b", "-w", "2"], b"a\tb\tc\n", &dir, b"a\t\nb\t\nc\n");
    expect(&["-b2"], b"abc\n", &dir, b"ab\nc\n");
    expect(&["-sw5"], b"a b c d e\n", &dir, b"a b \nc d e\n");
    fs::write(dir.join("f1"), b"a\tb\n").unwrap();
    fs::write(dir.join("f2"), b"c\td\n").unwrap();
    let r = run(&["-w", "2", "f1", "f2"], b"", &dir);
    assert_eq!(r.status.code(), Some(0));
    assert_eq!(r.stdout, b"a\n\t\nb\nc\n\t\nd\n");
    let _ = fs::remove_dir_all(&dir);
}
