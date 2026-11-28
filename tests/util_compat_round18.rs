use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, args: &[&str], cwd: &Path) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    Command::new(bin_path)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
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
    let dir = std::env::temp_dir().join(format!("sfc-round18-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn ls_b_escapes_spaces() {
    let dir = tmp("escape");
    fs::write(dir.join("a"), b"").unwrap();
    fs::write(dir.join("a b"), b"").unwrap();
    assert_eq!(stdout(&run("ls", &["-b"], &dir)), "a\na\\ b\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ls_x_uses_gnu_tab_separators() {
    let dir = tmp("columns");
    fs::write(dir.join("a"), b"").unwrap();
    fs::write(dir.join("b"), b"").unwrap();
    fs::write(dir.join("a b"), b"").unwrap();
    let listing = stdout(&run("ls", &["-x"], &dir));
    assert!(listing.contains('\t'), "expected tab separator: {listing:?}");
    assert!(listing.contains("a b"));
    let _ = fs::remove_dir_all(&dir);
}
