//! Round 27: GNU grep diagnostics and file/operand handling.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const G2: &[u8] = b"m\n1\n2\n3\n4\n5\n6\n7\nm\n";
const F1: &[u8] = b"one\ntwo m\nthree\n";
const BIN: &[u8] = b"m\0x\nm\n";

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "sfc-text-round27-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::create_dir_all(dir.join("d")).expect("create directory operand");
        Self { dir }
    }

    fn put(&self, name: &str, data: &[u8]) {
        fs::write(self.dir.join(name), data).expect("write fixture");
    }

    fn grep(&self, args: &[&str], input: &[u8]) -> (Vec<u8>, String, i32) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grep"))
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn grep");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input)
            .expect("write stdin");
        let out = child.wait_with_output().expect("wait for grep");
        (
            out.stdout,
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.code().unwrap_or(-1),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn run(fx: &Fixture, args: &[&str]) -> (String, String, i32) {
    let (out, err, rc) = fx.grep(args, b"");
    (String::from_utf8(out).unwrap(), err, rc)
}

fn base(fx: &Fixture) {
    fx.put("f1", F1);
    fx.put("g2", G2);
    fx.put("bfile", BIN);
}

#[test]
fn missing_file_error_has_no_os_error_suffix() {
    let fx = Fixture::new("miss");
    base(&fx);
    assert_eq!(
        run(&fx, &["m", "nosuch"]),
        (
            String::new(),
            "grep: nosuch: No such file or directory\n".to_string(),
            2
        )
    );
    assert_eq!(
        run(&fx, &["m", "nosuch1", "nosuch2"]).1,
        "grep: nosuch1: No such file or directory\n\
         grep: nosuch2: No such file or directory\n"
    );
    // A good operand is still searched; only the bad one sets rc=2.
    let (out, err, rc) = run(&fx, &["m", "nosuch", "f1"]);
    assert_eq!(out, "f1:two m\n");
    assert_eq!(err, "grep: nosuch: No such file or directory\n");
    assert_eq!(rc, 2);
}

#[test]
fn missing_pattern_file_error_has_no_os_error_suffix() {
    let fx = Fixture::new("patmiss");
    base(&fx);
    assert_eq!(
        run(&fx, &["-f", "nosuch", "m", "f1"]),
        (
            String::new(),
            "grep: nosuch: No such file or directory\n".to_string(),
            2
        )
    );
}

#[cfg(unix)]
#[test]
fn unreadable_file_error_has_no_os_error_suffix() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fixture::new("noread");
    base(&fx);
    fx.put("locked", b"m\n");
    fs::set_permissions(fx.dir.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let (out, err, rc) = run(&fx, &["m", "locked"]);
    assert!(out.is_empty());
    assert_eq!(err, "grep: locked: Permission denied\n");
    assert_eq!(rc, 2);
}

#[test]
fn directory_operand_reports_is_a_directory() {
    let fx = Fixture::new("dir");
    base(&fx);
    assert_eq!(
        run(&fx, &["m", "d"]),
        (
            String::new(),
            "grep: d: Is a directory\n".to_string(),
            2
        )
    );
    assert_eq!(run(&fx, &["m", "d/"]).1, "grep: d/: Is a directory\n");
    assert_eq!(
        run(&fx, &["m", "d", "d"]).1,
        "grep: d: Is a directory\ngrep: d: Is a directory\n"
    );
    let (out, err, rc) = run(&fx, &["m", "d", "f1"]);
    assert_eq!(out, "f1:two m\n");
    assert_eq!(err, "grep: d: Is a directory\n");
    assert_eq!(rc, 2);
}

#[test]
fn directory_operand_with_count_emits_zero_in_operand_order() {
    let fx = Fixture::new("dirc");
    base(&fx);
    assert_eq!(
        run(&fx, &["-c", "m", "d"]),
        ("0\n".to_string(), "grep: d: Is a directory\n".to_string(), 2)
    );
    assert_eq!(
        run(&fx, &["-c", "m", "d", "f1"]),
        (
            "d:0\nf1:1\n".to_string(),
            "grep: d: Is a directory\n".to_string(),
            2
        )
    );
    assert_eq!(run(&fx, &["-c", "-h", "m", "d", "f1"]).0, "0\n1\n");
}

#[test]
fn recursive_directory_operand_is_unchanged() {
    let fx = Fixture::new("dirr");
    base(&fx);
    fx.put("d/a", b"m\n");
    let (out, err, rc) = run(&fx, &["-r", "m", "d"]);
    assert_eq!(out, "d/a:m\n");
    assert!(err.is_empty());
    assert_eq!(rc, 0);
}

#[test]
fn s_and_no_messages_suppress_diagnostics_but_keep_status() {
    let fx = Fixture::new("suppress");
    base(&fx);
    assert_eq!(run(&fx, &["-s", "m", "nosuch"]), (String::new(), String::new(), 2));
    assert_eq!(
        run(&fx, &["--no-messages", "m", "d"]),
        (String::new(), String::new(), 2)
    );
    let (out, err, rc) = run(&fx, &["-s", "m", "nosuch", "f1"]);
    assert_eq!(out, "f1:two m\n");
    assert!(err.is_empty());
    assert_eq!(rc, 2);
    // Suppressed errors still leave the zero count line for a directory.
    assert_eq!(run(&fx, &["-s", "-c", "m", "d", "f1"]).0, "d:0\nf1:1\n");
}

#[test]
fn binary_file_with_count_prints_count_on_stdout() {
    let fx = Fixture::new("binc");
    base(&fx);
    assert_eq!(run(&fx, &["-c", "m", "bfile"]), ("2\n".to_string(), String::new(), 0));
    assert_eq!(
        run(&fx, &["-c", "-v", "m", "bfile"]),
        ("1\n".to_string(), String::new(), 0)
    );
    assert_eq!(
        run(&fx, &["-c", "m", "bfile", "f1"]),
        ("bfile:2\nf1:1\n".to_string(), String::new(), 0)
    );
    assert_eq!(
        run(&fx, &["-c", "-H", "m", "bfile"]),
        ("bfile:2\n".to_string(), String::new(), 0)
    );
}

#[test]
fn binary_file_with_count_on_stdin() {
    let fx = Fixture::new("binstdin");
    base(&fx);
    let (out, err, rc) = fx.grep(&["-c", "m"], BIN);
    assert_eq!(String::from_utf8(out).unwrap(), "2\n");
    assert!(err.is_empty());
    assert_eq!(rc, 0);
}

#[test]
fn binary_without_match_mode_still_counts_zero() {
    let fx = Fixture::new("binI");
    base(&fx);
    assert_eq!(run(&fx, &["-I", "-c", "m", "bfile"]), ("0\n".to_string(), String::new(), 1));
    let (out, err, rc) = fx.grep(&["-I", "-c", "m"], BIN);
    assert_eq!(String::from_utf8(out).unwrap(), "0\n");
    assert!(err.is_empty());
    assert_eq!(rc, 1);
}

#[test]
fn binary_match_announcement_is_not_suppressed_by_s() {
    let fx = Fixture::new("bins");
    base(&fx);
    assert_eq!(
        run(&fx, &["m", "bfile"]),
        (
            String::new(),
            "grep: bfile: binary file matches\n".to_string(),
            0
        )
    );
    assert_eq!(
        run(&fx, &["-s", "m", "bfile"]).1,
        "grep: bfile: binary file matches\n"
    );
}

#[test]
fn invert_only_matching_prints_nothing_but_still_counts() {
    let fx = Fixture::new("vo");
    base(&fx);
    assert_eq!(
        run(&fx, &["-v", "-o", "m", "f1"]),
        (String::new(), String::new(), 0)
    );
    assert_eq!(run(&fx, &["-n", "-v", "-o", "m", "f1"]).0, "");
    assert_eq!(run(&fx, &["-c", "-v", "-o", "m", "f1"]).0, "2\n");
}

#[test]
fn long_context_options_match_short_forms() {
    let fx = Fixture::new("longctx");
    base(&fx);
    assert_eq!(run(&fx, &["--after-context=1", "m", "g2"]).0, "m\n1\n--\nm\n");
    assert_eq!(run(&fx, &["--before-context=1", "m", "g2"]).0, "m\n--\n7\nm\n");
    assert_eq!(run(&fx, &["--context=1", "m", "g2"]).0, "m\n1\n--\n7\nm\n");
    assert_eq!(
        run(&fx, &["-n", "--context=1", "m", "g2"]).0,
        "1:m\n2-1\n--\n8-7\n9:m\n"
    );
    for args in [
        vec!["--after-context=1", "m", "g2"],
        vec!["--before-context=1", "m", "g2"],
        vec!["--context=1", "m", "g2"],
    ] {
        assert_eq!(run(&fx, &args).1, String::new());
        assert_eq!(run(&fx, &args).2, 0);
    }
}

#[test]
fn invalid_long_context_reports_the_value() {
    let fx = Fixture::new("badctx");
    base(&fx);
    assert_eq!(
        run(&fx, &["--context=abc", "m", "g2"]),
        (
            String::new(),
            "grep: abc: invalid context length argument\n".to_string(),
            2
        )
    );
    assert_eq!(
        run(&fx, &["--after-context=abc", "m", "g2"]).1,
        "grep: abc: invalid context length argument\n"
    );
}
