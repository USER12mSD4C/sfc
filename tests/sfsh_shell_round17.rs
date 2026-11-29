use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn run(dir: &PathBuf, script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn pwd_logical_and_physical() {
    let dir = std::env::temp_dir().join(format!("sfc-r17-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("a/b")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("a", dir.join("link")).unwrap();

    let logical = run(&dir, "cd link; pwd -L");
    let physical = run(&dir, "cd link; pwd -P");
    assert_eq!(logical.trim_end(), dir.join("link").to_str().unwrap());
    assert_eq!(physical.trim_end(), dir.join("a").to_str().unwrap());
    assert_eq!(run(&dir, "cd a/b; cd ..; pwd -L").trim_end(), dir.join("a").to_str().unwrap());

    let _ = fs::remove_dir_all(&dir);
}
