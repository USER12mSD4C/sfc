use std::process::Command;

fn bin(name: &str) -> std::path::PathBuf {
    let base = env!("CARGO_BIN_EXE_getent")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    std::path::PathBuf::from(base).join(name)
}

fn run(args: &[&str]) -> (String, i32) {
    let out = Command::new(bin("getent")).args(args).output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn getent_passwd_and_group() {
    let (out, rc) = run(&["passwd", "root"]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("root:x:0:0:"), "got {:?}", out);
    let (out, rc) = run(&["passwd", "0"]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("root:x:0:0:"));
    let (out, rc) = run(&["group", "root"]);
    assert_eq!(rc, 0);
    assert!(out.starts_with("root:x:0:"), "got {:?}", out);
}

#[test]
fn getent_hosts_and_services() {
    let (out, rc) = run(&["hosts", "localhost"]);
    assert_eq!(rc, 0);
    assert!(out.contains("localhost"), "got {:?}", out);
    let (out, rc) = run(&["services", "ssh"]);
    assert_eq!(rc, 0);
    assert!(out.contains("22/tcp"), "got {:?}", out);
}

#[test]
fn getent_missing_key() {
    let (out, rc) = run(&["passwd", "nosuchuserXXXX"]);
    assert!(out.is_empty());
    assert_eq!(rc, 2);
}
