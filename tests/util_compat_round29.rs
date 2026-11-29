use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_stat")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u29-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn stat_combined_short_options() {
    let dir = temp_dir("stat");
    fs::write(dir.join("f"), "hello").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("f", dir.join("link")).unwrap();
    let out = Command::new(bin("stat"))
        .args(["-Lc", "%s"])
        .arg("link")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "5\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn touch_relative_date_and_no_create() {
    let dir = temp_dir("touch");
    let out = Command::new(bin("touch"))
        .args(["-d", "next Thursday", "f"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", String::from_utf8_lossy(&out.stderr));
    assert!(dir.join("f").exists());
    let out = Command::new(bin("touch"))
        .args(["-h", "missing"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!dir.join("missing").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tail_follows_appended_data() {
    let dir = temp_dir("tail");
    fs::write(dir.join("f"), "a\n").unwrap();
    let mut child = Command::new(bin("tail"))
        .args(["-f", "-n", "1", "f"])
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(150));
    fs::OpenOptions::new()
        .append(true)
        .open(dir.join("f"))
        .unwrap()
        .write_all(b"b\n")
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    child.kill().unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("b"), "{:?}", out.stdout);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rm_one_file_system() {
    let dir = temp_dir("rm");
    fs::create_dir_all(dir.join("d/sub")).unwrap();
    let out = Command::new(bin("rm"))
        .args(["--one-file-system", "-rf", "d"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", String::from_utf8_lossy(&out.stderr));
    assert!(!dir.join("d").exists());
    let _ = fs::remove_dir_all(&dir);
}
