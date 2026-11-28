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
        "sfc-r25-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn tee_output_error() {
    let dir = tmp("tee");
    let out = run(
        "tee",
        &["--output-error=warn", "out"],
        b"x",
        Some(&dir),
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, b"x");
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"x");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn date_utc_zone() {
    let dir = tmp("date");
    assert_eq!(stdout(&run("date", &["-u", "+%Z"], b"", Some(&dir))), "UTC\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fmt_prefix() {
    let dir = tmp("fmt");
    let out = stdout(&run("fmt", &["-p", "  "], b"a\n  b\n", Some(&dir)));
    assert!(out.contains("b"), "unexpected fmt output: {out:?}");
    let _ = fs::remove_dir_all(&dir);
}
