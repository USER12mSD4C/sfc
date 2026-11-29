use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_env")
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

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u31-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn env_lone_dash_clears_environment() {
    let dir = temp_dir("env");
    let out = Command::new(bin("env"))
        .args(["-", "FOO=bar", "/usr/bin/printenv", "FOO"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "bar\n");
    let out = Command::new(bin("env"))
        .args(["-", "/usr/bin/printenv", "PATH"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pgrep_exact_match() {
    let dir = temp_dir("pgrep");
    let out = Command::new(bin("pgrep"))
        .args(["-x", "bash"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success() || out.status.code() == Some(1));
    for pid in String::from_utf8_lossy(&out.stdout).lines() {
        assert!(pid.parse::<u32>().is_ok());
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn numfmt_si_rounding_half_away_from_zero() {
    let dir = temp_dir("numfmt");
    assert_eq!(
        stdout("numfmt", &dir, &["--to=si", "--format=%.1f", "1234"]),
        "1.3k\n"
    );
    assert_eq!(
        stdout("numfmt", &dir, &["--to=si", "--format=%.1f", "1499"]),
        "1.5k\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
