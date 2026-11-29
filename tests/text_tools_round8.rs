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
        "sfc-t8-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub/deep")).unwrap();
    fs::write(dir.join("aa"), "aa\n").unwrap();
    fs::write(dir.join("words"), "one\ntwo\nthree\n").unwrap();
    dir
}

#[test]
fn awk_replacement_environment_and_close() {
    let dir = tmp("awk");
    assert_eq!(
        stdout(&run("awk", &["{sub(/a/,\"&\\&X\");print}"], b"aa\n", Some(&dir))),
        "a&Xa\n"
    );
    let env_out = stdout(&run(
        "awk",
        &["BEGIN{print ENVIRON[\"HOME\"]!=\"\"?\"set\":\"unset\"}"],
        b"",
        Some(&dir),
    ));
    assert_eq!(env_out, "set\n");
    let script = "{print $1 > \"tmpout\"} END{close(\"tmpout\");while((getline l < \"tmpout\")>0)print l}";
    assert_eq!(
        stdout(&run("awk", &[script], b"one\ntwo\nthree\n", Some(&dir))),
        "one\ntwo\nthree\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_exec_plus_and_wholename() {
    let dir = tmp("find");
    let out = stdout(&run(
        "find",
        &[".", "-type", "f", "-exec", "echo", "X", "{}", "+"],
        b"",
        Some(&dir),
    ));
    let lines: Vec<&str> = out.trim_end().split('\n').collect();
    assert_eq!(lines.len(), 1, "expected one batched invocation: {out:?}");
    assert!(lines[0].starts_with("X "));

    let whole = stdout(&run(
        "find",
        &[".", "-wholename", "./sub/deep"],
        b"",
        Some(&dir),
    ));
    assert_eq!(whole, "./sub/deep\n");
    let _ = fs::remove_dir_all(&dir);
}
