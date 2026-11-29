use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_awk")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn stdout(name: &str, dir: &PathBuf, args: &[&str]) -> String {
    let out = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{} failed: {}",
        name,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn awk_convfmt_and_ofmt_precision() {
    let dir = std::env::temp_dir().join(format!("sfc-t12-fmt-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    assert_eq!(
        stdout("awk", &dir, &["-v", "CONVFMT=%.2f", "BEGIN{a=1.23456;print a\"\"}"]),
        "1.23\n"
    );
    assert_eq!(
        stdout("awk", &dir, &["-v", "OFMT=%.2f", "BEGIN{print 1.23456}"]),
        "1.23\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_ignorecase_matching() {
    let dir = std::env::temp_dir().join(format!("sfc-t12-ic-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    assert_eq!(
        stdout("awk", &dir, &["BEGIN{IGNORECASE=1;print (\"ABC\" ~ /abc/)}"]),
        "1\n"
    );
    assert_eq!(
        stdout("awk", &dir, &["BEGIN{IGNORECASE=0;print (\"ABC\" ~ /abc/)}"]),
        "0\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_regextype_posix_extended() {
    let dir = std::env::temp_dir().join(format!("sfc-t12-find-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("d")).unwrap();
    fs::write(dir.join("d/a.txt"), "x").unwrap();
    assert_eq!(
        stdout("find", &dir, &[".", "-regextype", "posix-extended", "-regex", ".*/.*[.]txt"]),
        "./d/a.txt\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
