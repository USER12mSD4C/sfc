use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn run(bin: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    let mut cmd = Command::new(bin_path);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .and_then(|mut child| {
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
    let dir = std::env::temp_dir().join(format!(
        "sfc-t9-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("aa"), "aa\n").unwrap();
    fs::write(dir.join("lines"), "a1\nb2\nc3\n").unwrap();
    fs::write(dir.join("fruits"), "apple\n").unwrap();
    dir
}

#[test]
fn regex_and_sed_flags() {
    let dir = tmp("regex");
    assert_eq!(
        stdout(&run("grep", &["-P", "a(?=p)"], b"apple\nbanana\n", Some(&dir))),
        "apple\n"
    );
    assert_eq!(
        stdout(&run("grep", &["-P", "(?<=a)p"], b"apple\nbanana\n", Some(&dir))),
        "apple\n"
    );
    let q = run("sed", &["2Q5"], b"a1\nb2\nc3\n", Some(&dir));
    assert_eq!(q.status.code(), Some(5));
    assert_eq!(q.stdout, b"a1\n");
    assert_eq!(
        stdout(&run("sed", &["s/a/X/I"], b"aA\n", Some(&dir))),
        "XA\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_bitwise_and_split() {
    let dir = tmp("awk");
    assert_eq!(
        stdout(&run("awk", &["BEGIN{print or(4,1),and(7,3),xor(7,3)}"], b"", Some(&dir))),
        "5 3 4\n"
    );
    assert_eq!(
        stdout(&run("awk", &["BEGIN{print lshift(1,3),rshift(8,2)}"], b"", Some(&dir))),
        "8 2\n"
    );
    assert_eq!(
        stdout(&run("awk", &["BEGIN{n=split(\"\",a,\":\");print n}"], b"", Some(&dir))),
        "0\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_options() {
    let dir = tmp("find");
    let ok = run(
        "find",
        &[".", "-name", "fruits", "-ok", "echo", "X", "{}", ";"],
        b"n\n",
        Some(&dir),
    );
    assert_eq!(ok.status.code(), Some(0));
    assert!(run("find", &[".", "-ignore_readdir_race", "-name", "fruits"], b"", Some(&dir))
        .status
        .success());
    let _ = fs::remove_dir_all(&dir);
}
