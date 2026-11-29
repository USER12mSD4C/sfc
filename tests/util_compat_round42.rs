use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

fn locale_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_locale"))
}

fn run(args: &[&str]) -> (String, i32) {
    let out = Command::new(locale_bin())
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn locale_lists_categories() {
    let (out, rc) = run(&[]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("LANG="));
    assert!(out.contains("LC_CTYPE=\"C\""));
    assert!(out.trim_end().ends_with("LC_ALL=C"));
}

#[test]
fn locale_charmap_and_keywords() {
    let (out, rc) = run(&["charmap"]);
    assert_eq!(rc, 0);
    assert_eq!(out.trim_end(), "ANSI_X3.4-1968");
    let (out, rc) = run(&["-k", "LC_NUMERIC"]);
    assert_eq!(rc, 0);
    assert!(out.contains("decimal_point=\".\""), "got {:?}", out);
    assert!(out.contains("grouping=-1"));
}

#[test]
fn locale_all_lists_installed_locales() {
    let (out, rc) = run(&["-a"]);
    assert_eq!(rc, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.first(), Some(&"C"));
    assert!(lines.contains(&"POSIX"));
}

#[test]
fn locale_ignores_broken_pipe() {
    let mut child = Command::new(locale_bin())
        .args(["-k", "LC_CTYPE"])
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut first = String::new();
        stdout.read_line(&mut first).unwrap();
        assert!(first.starts_with("ctype-class-names="), "got {:?}", first);
    }
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
    let mut stderr = Vec::new();
    child.stderr.take().unwrap().read_to_end(&mut stderr).unwrap();
    assert!(stderr.is_empty(), "got {:?}", String::from_utf8_lossy(&stderr));
}
