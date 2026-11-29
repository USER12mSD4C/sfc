// Focused integration tests for util round 60: GNU-compatible `pr` page
// layout, number width, form-feed pages, header padding and column/merge row
// rendering. Expected values are taken from the round-60 differential probe.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

const TS: &str = "2000-01-01 00:00";

fn testdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round60-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_fixed(dir: &Path, name: &str, data: &[u8]) {
    let path = dir.join(name);
    let mut file = fs::File::create(&path).expect("create file");
    file.write_all(data).expect("write file");
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800))
        .expect("set mtime");
}

fn setup(dir: &Path) {
    write_fixed(dir, "f0", b"");
    write_fixed(dir, "f1", b"one\n");
    write_fixed(dir, "f2", b"alpha\nbeta\n");
    write_fixed(dir, "f3", b"a\nb\nc\n");
    write_fixed(dir, "f5", b"L1\nL2\nL3\nL4\nL5\n");
    write_fixed(dir, "ftab", b"a\tb\ncc\td\n\te\n");
    write_fixed(dir, "flong", b"0123456789012345678901234567890123456789\nshort\n");
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pr"))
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
        .expect("run pr")
}

fn out(dir: &Path, args: &[&str]) -> String {
    let o = run(dir, args);
    assert!(o.status.success(), "args={args:?} stderr={}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).expect("utf8 stdout")
}

fn header_line(heading: &str, page: usize) -> String {
    let page_str = format!("Page {page}");
    let space = 72usize.saturating_sub(TS.chars().count() + page_str.chars().count());
    let left = (space - heading.chars().count()) / 2;
    let right = space - heading.chars().count() - left;
    format!("{TS}{}{}{}{}", " ".repeat(left), heading, " ".repeat(right), page_str)
}

#[test]
fn pr_number_width_short_and_long_forms() {
    let d = testdir("number-width");
    setup(&d);
    assert_eq!(out(&d, &["-n1", "-t", "f3"]), "1\ta\n2\tb\n3\tc\n");
    assert_eq!(out(&d, &["-n4", "-t", "f3"]), "   1\ta\n   2\tb\n   3\tc\n");
    assert_eq!(out(&d, &["-n10", "-t", "f2"]), "         1\talpha\n         2\tbeta\n");
    assert_eq!(out(&d, &["--number=4", "-t", "f3"]), "   1\ta\n   2\tb\n   3\tc\n");
    assert_eq!(out(&d, &["-n4", "-d", "-t", "f3"]), "   1\ta\n\n   2\tb\n\n   3\tc\n\n");
    assert_eq!(out(&d, &["-n4", "-e", "-t", "ftab"]), "   1\ta       b\n   2\tcc      d\n   3\t        e\n");
    assert_eq!(out(&d, &["-n4", "-t", "f0"]), "");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_number_width_zero_is_rejected() {
    let d = testdir("number-zero");
    setup(&d);
    let o = run(&d, &["-n0", "-t", "f3"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(o.stderr).unwrap(),
        "pr: '-n' extra characters or invalid number in the argument: '0'\nTry 'pr --help' for more information.\n"
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_form_feed_replaces_page_padding() {
    let d = testdir("form-feed");
    setup(&d);
    assert_eq!(
        out(&d, &["-f", "f3"]),
        format!("\n\n{}\n\n\na\nb\nc\n\x0c", header_line("f3", 1))
    );
    assert_eq!(
        out(&d, &["-f", "-l", "12", "f3"]),
        format!(
            "\n\n{}\n\n\na\nb\n\x0c\n\n{}\n\n\nc\n\x0c",
            header_line("f3", 1),
            header_line("f3", 2)
        )
    );
    assert_eq!(
        out(&d, &["-f", "-h", "HDR", "-l", "12", "f1"]),
        format!("\n\n{}\n\n\none\n\x0c", header_line("HDR", 1))
    );
    assert_eq!(out(&d, &["-f", "-t", "f3"]), "a\nb\nc\n");
    assert_eq!(out(&d, &["-f", "-2", "-t", "f5"]), "L1\t\t\t\t    L4\nL2\t\t\t\t    L5\nL3\n");
    assert_eq!(out(&d, &["-f", "-m", "-t", "f2", "f3"]), "alpha\t\t\t\t    a\nbeta\t\t\t\t    b\n\t\t\t\t    c\n");
    assert_eq!(out(&d, &["-f", "f0"]), "");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_header_indent_and_narrow_width() {
    let d = testdir("header");
    setup(&d);
    assert_eq!(
        out(&d, &["-o", "3", "f1"]),
        format!("   \n\n   {}\n\n\n   one{}", header_line("f1", 1), "\n".repeat(61))
    );
    assert_eq!(
        out(&d, &["-w", "20", "f3"]),
        format!("\n\n{TS} f3 Page 1\n\n\na\nb\nc{}", "\n".repeat(59))
    );
    assert_eq!(
        out(&d, &["-h", "VERYLONGHEADERNAME", "-w", "30", "f1"]),
        format!("\n\n{TS} VERYLONGHEADERNAME Page 1\n\n\none{}", "\n".repeat(61))
    );
    assert_eq!(
        out(&d, &["-o", "3", "-h", "HDR", "-l", "12", "f1"]),
        format!("   \n\n   {}\n\n\n   one{}", header_line("HDR", 1), "\n".repeat(7))
    );
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_double_space_halves_input_lines_per_page() {
    let d = testdir("double-space");
    setup(&d);
    let sep = "\n".repeat(8);
    let expected = format!(
        "\n\n{h1}\n\n\na\n{sep}{h2}\n\n\nb\n{sep}{h3}\n\n\nc\n{tail}",
        h1 = header_line("f3", 1),
        h2 = header_line("f3", 2),
        h3 = header_line("f3", 3),
        tail = "\n".repeat(6)
    );
    assert_eq!(out(&d, &["-d", "-l", "12", "f3"]), expected);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_columns_suppress_trailing_separators() {
    let d = testdir("columns-short");
    setup(&d);
    assert_eq!(out(&d, &["-2", "-t", "f5"]), "L1\t\t\t\t    L4\nL2\t\t\t\t    L5\nL3\n");
    assert_eq!(out(&d, &["-2", "-s,", "-t", "f5"]), "L1,L4\nL2,L5\nL3\n");
    assert_eq!(out(&d, &["-2", "-t", "f1"]), "one\n");
    assert_eq!(out(&d, &["-2", "f0"]), "");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_columns_indent_number_double_and_tabs() {
    let d = testdir("columns-layout");
    setup(&d);
    assert_eq!(out(&d, &["-2", "-o", "3", "-t", "f5"]), "   L1\t\t\t\t       L4\n   L2\t\t\t\t       L5\n   L3\n");
    assert_eq!(out(&d, &["-2", "-d", "-t", "f5"]), "L1\t\t\t\t    L4\n\nL2\t\t\t\t    L5\n\nL3\n");
    assert_eq!(out(&d, &["-2", "-n", "-t", "f5"]), "    1\tL1\t\t\t    \t4   L4\n    2\tL2\t\t\t    \t5   L5\n    3\tL3\n");
    assert_eq!(out(&d, &["-2", "-e", "-t", "ftab"]), "a\tb\t\t\t    \t    e\ncc\td\n");
    assert_eq!(out(&d, &["-2", "-t", "flong"]), "01234567890123456789012345678901234 short\n");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn pr_merge_numbering() {
    let d = testdir("merge-number");
    setup(&d);
    assert_eq!(
        out(&d, &["-m", "-t", "-n", "f2", "f3"]),
        "    1\talpha\t\t\t\ta\n    2\tbeta\t\t\t\tb\n    3\t\t\t\t\tc\n"
    );
    assert_eq!(
        out(&d, &["-m", "-t", "-n4", "f2", "f3"]),
        "   1\talpha\t\t\t\ta\n   2\tbeta\t\t\t\tb\n   3\t\t\t\t\tc\n"
    );
    let _ = fs::remove_dir_all(&d);
}
