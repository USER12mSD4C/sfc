use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_df")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(name: &str, dir: &PathBuf, args: &[&str], stdin: &[u8]) -> String {
    let mut child = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{} failed: {}",
        name,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn df_type_include_filters_by_type() {
    let dir = std::env::temp_dir().join(format!("sfc-u28-df-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let out = run("df", &dir, &["-t", "tmpfs"], b"");
    assert!(out.lines().count() > 1, "got {:?}", out);
    assert!(
        !out.contains("/dev/root") && !out.contains("devtmpfs") && !out.contains("efivarfs"),
        "got {:?}",
        out
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ls_mixed_operands_keep_full_paths() {
    let dir = std::env::temp_dir().join(format!("sfc-u28-ls-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("d")).unwrap();
    fs::create_dir_all(dir.join("e")).unwrap();
    fs::write(dir.join("d/a.txt"), "abc\n").unwrap();
    let out = run("ls", &dir, &["-l", "d/a.txt", "e"], b"");
    assert!(out.contains("d/a.txt"), "got {:?}", out);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn od_float_type_formats() {
    let dir = std::env::temp_dir().join(format!("sfc-u28-od-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let out = run("od", &dir, &["-An", "-tfD"], b"abc");
    assert!(out.contains('e') || out.trim().parse::<f64>().is_ok(), "got {:?}", out);
    let _ = fs::remove_dir_all(&dir);
}
