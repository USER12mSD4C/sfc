// Focused integration tests for util round 51: GNU-compatible wc behavior.
// Covers -L display width in C/POSIX locale, '-' stdin operand semantics,
// --total modes, and --files0-from empty-name diagnostics.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn wc_bin() -> &'static str {
    env!("CARGO_BIN_EXE_wc")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u51-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(wc_bin())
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

fn stdout_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn expect(args: &[&str], input: &[u8], dir: &Path, code: i32, out: &str, err: &str) {
    let r = run(args, input, dir);
    assert_eq!(r.status.code(), Some(code), "{args:?}\nstdout:\n{}\nstderr:\n{}", stdout_text(&r), stderr_text(&r));
    assert_eq!(stdout_text(&r), out, "{args:?}");
    assert_eq!(stderr_text(&r), err, "{args:?}");
}

#[test]
fn wc_l_display_width_c_locale_controls_and_tabs() {
    let dir = temp_dir("l-width");
    fs::write(dir.join("tab"), b"\t\n").unwrap();
    fs::write(dir.join("abc_tab"), b"abc\t\n").unwrap();
    fs::write(dir.join("eight_tab"), b"abcdefgh\t\n").unwrap();
    fs::write(dir.join("nine_tab"), b"abcdefghi\t\n").unwrap();
    fs::write(dir.join("tab_nonl"), b"a\t").unwrap();
    fs::write(dir.join("bs"), b"ab\x08\n").unwrap();
    fs::write(dir.join("cr"), b"abcd\rab\n").unwrap();
    fs::write(dir.join("del"), b"a\x7fb\n").unwrap();
    fs::write(dir.join("c1"), b"a\x80b\n").unwrap();
    fs::write(dir.join("inv"), b"\xff\n").unwrap();
    fs::write(dir.join("u2"), "é\n").unwrap();
    fs::write(dir.join("u3"), "€\n").unwrap();

    expect(&["-L", "tab"], b"", &dir, 0, "8 tab\n", "");
    expect(&["-L", "abc_tab"], b"", &dir, 0, "8 abc_tab\n", "");
    expect(&["-L", "eight_tab"], b"", &dir, 0, "16 eight_tab\n", "");
    expect(&["-L", "nine_tab"], b"", &dir, 0, "16 nine_tab\n", "");
    expect(&["-L", "tab_nonl"], b"", &dir, 0, "8 tab_nonl\n", "");
    expect(&["-L", "bs"], b"", &dir, 0, "2 bs\n", "");
    expect(&["-L", "cr"], b"", &dir, 0, "4 cr\n", "");
    expect(&["-L", "del"], b"", &dir, 0, "2 del\n", "");
    expect(&["-L", "c1"], b"", &dir, 0, "2 c1\n", "");
    expect(&["-L", "inv"], b"", &dir, 0, "0 inv\n", "");
    expect(&["-L", "u2"], b"", &dir, 0, "0 u2\n", "");
    expect(&["-L", "u3"], b"", &dir, 0, "0 u3\n", "");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wc_dash_operand_reads_stdin_and_repeats_as_zero() {
    let dir = temp_dir("dash");
    fs::write(dir.join("a"), b"a\n").unwrap();

    expect(&["-"], b"a\n", &dir, 0, "      1       1       2 -\n", "");
    expect(
        &["-", "a"],
        b"b\n",
        &dir,
        0,
        "      1       1       2 -\n      1       1       2 a\n      2       2       4 total\n",
        "",
    );
    expect(
        &["-", "-"],
        b"a\n",
        &dir,
        0,
        "      1       1       2 -\n      0       0       0 -\n      1       1       2 total\n",
        "",
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wc_total_modes() {
    let dir = temp_dir("total");
    fs::write(dir.join("a"), b"a\n").unwrap();
    fs::write(dir.join("b"), b"b\n").unwrap();

    expect(&["-l", "--total=only", "a", "b"], b"", &dir, 0, "2\n", "");
    expect(&["-l", "--total=never", "a", "b"], b"", &dir, 0, "1 a\n1 b\n", "");
    expect(&["-l", "--total=always", "a"], b"", &dir, 0, "1 a\n1 total\n", "");
    expect(&["-l", "--total=auto", "a"], b"", &dir, 0, "1 a\n", "");
    expect(&["-l", "--total=only", "a"], b"", &dir, 0, "1\n", "");
    expect(&["-l", "--total=never", "a"], b"", &dir, 0, "1 a\n", "");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wc_files0_from_empty_name_is_error() {
    let dir = temp_dir("files0-empty");
    fs::write(dir.join("l"), b"\0").unwrap();
    expect(
        &["--files0-from=l"],
        b"",
        &dir,
        1,
        "",
        "wc: l:1: invalid zero-length file name\n",
    );

    let _ = fs::remove_dir_all(&dir);
}
