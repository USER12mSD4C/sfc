use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_cmp")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u36-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn cmp_basic_and_verbose() {
    let dir = temp_dir("cmp");
    fs::write(dir.join("f1"), "a\nb\nc\n").unwrap();
    fs::write(dir.join("f2"), "a\nc\nc\n").unwrap();
    let out = Command::new(bin("cmp"))
        .args(["f1", "f2"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "f1 f2 differ: char 3, line 2\n");
    let out = Command::new(bin("cmp"))
        .args(["-l", "f1", "f2"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3 142 143\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cmp_eof_goes_to_stderr() {
    let dir = temp_dir("cmp-eof");
    fs::write(dir.join("f1"), "a\nb\nc\n").unwrap();
    fs::write(dir.join("f3"), "a\nb\n").unwrap();
    let out = Command::new(bin("cmp"))
        .args(["f1", "f3"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "cmp: EOF on 'f3' after byte 4, line 2\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn diff_formats() {
    let dir = temp_dir("diff");
    fs::write(dir.join("f1"), "a\nb\nc\n").unwrap();
    fs::write(dir.join("f2"), "a\nc\nc\n").unwrap();
    let out = Command::new(bin("diff"))
        .args(["f1", "f2"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "2c2\n< b\n---\n> c\n");
    let out = Command::new(bin("diff"))
        .args(["-q", "f1", "f2"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "Files f1 and f2 differ\n");
    let out = Command::new(bin("diff"))
        .args(["-s", "f1", "f1"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "Files f1 and f1 are identical\n");
    let _ = fs::remove_dir_all(&dir);
}
