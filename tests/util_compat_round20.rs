use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, args: &[&str], input: &[u8], cwd: &Path) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    Command::new(bin_path)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-round20-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn shuf_input_range() {
    let dir = tmp("shuf");
    let out = run("shuf", &["-i", "5-5", "-n", "1"], b"", &dir);
    assert_eq!(stdout(&out), "5\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn split_numeric_suffixes() {
    let dir = tmp("split");
    fs::write(dir.join("a"), "alpha 1\nalpha 2\nbeta 3\n").unwrap();
    let out = run("split", &["-a", "2", "-d", "-l", "1", "a", "part"], b"", &dir);
    assert!(out.status.success());
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("part"))
        .collect();
    names.sort();
    assert_eq!(names, vec!["part00", "part01", "part02"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fmt_respects_width() {
    let dir = tmp("fmt");
    let out = run("fmt", &["-w", "20"], b"word1 word2 word3 word4\n", &dir);
    assert_eq!(stdout(&out), "word1 word2 word3\nword4\n");
    let _ = fs::remove_dir_all(&dir);
}
