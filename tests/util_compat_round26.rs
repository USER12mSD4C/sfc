use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_csplit")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(name: &str, dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn csplit_unmatched_pattern_with_star_repeat_succeeds() {
    let dir = std::env::temp_dir().join(format!("sfc-r26-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("in"), "a\nb\nc\n").unwrap();

    let out = run("csplit", &dir, &["-z", "-f", "p", "in", "/zzz/", "{*}"]);
    assert!(
        out.status.success(),
        "rc={:?} stderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "6\n");
    assert!(dir.join("p00").exists());

    let out = run("csplit", &dir, &["-f", "q", "in", "/zzz/", "{1}"]);
    assert!(!out.status.success());

    let _ = fs::remove_dir_all(&dir);
}
