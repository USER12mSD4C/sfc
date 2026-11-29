use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn unique_temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sfc-text-round30-{nanos}-{id}"))
}

fn run_awk(cwd: &Path, script: &str, input: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_awk"))
        .current_dir(cwd)
        .arg(script)
        .arg("-")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            child.wait_with_output()
        })
        .expect("run awk")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn run_gawk(script: &str, input: &str) -> Option<Output> {
    let mut child = Command::new("awk")
        .arg(script)
        .arg("-")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    use std::io::Write;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    child.wait_with_output().ok()
}

#[test]
fn fieldwidths_star_and_skips() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let cases = [
        (
            r#"BEGIN{FIELDWIDTHS="2 *"}{print NF,$1,$2}"#,
            "abcdef\n",
            "2 ab cdef\n",
        ),
        (
            r#"BEGIN{FIELDWIDTHS="*"}{print NF,$1}"#,
            "abcd\n",
            "1 abcd\n",
        ),
        (
            r#"BEGIN{FIELDWIDTHS="2 1:3"}{print NF,$1,$2}"#,
            "abcdef\n",
            "2 ab def\n",
        ),
        (
            r#"BEGIN{FIELDWIDTHS="1 2:2 1:3"}{print NF,$1,$2,$3}"#,
            "abcdefghij\n",
            "3 a de ghi\n",
        ),
    ];
    for (script, input, expected) in cases {
        let out = run_awk(&dir, script, input);
        assert!(out.status.success(), "script failed: {script}\n{}", stderr(&out));
        assert_eq!(stdout(&out), expected, "script: {script}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fieldwidths_validation_matches_gawk() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let cases = [
        (
            r#"BEGIN{FIELDWIDTHS="2 * 1"}{print NF,$1,$2,$3}"#,
            "abcdefgh\n",
        ),
        (r#"BEGIN{FIELDWIDTHS="0 2"}{print NF,$1,$2}"#, "abc\n"),
    ];
    for (script, input) in cases {
        let Some(g) = run_gawk(script, input) else { continue };
        let s = run_awk(&dir, script, input);
        assert_eq!(g.status.code(), s.status.code(), "rc: {script}");
        assert_eq!(stdout(&g), stdout(&s), "stdout: {script}");
        assert_eq!(stderr(&g), stderr(&s), "stderr: {script}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fieldwidths_clear_and_fs_override_transitions() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let out = run_awk(
        &dir,
        r#"BEGIN{FIELDWIDTHS="1 1 1"} {print NF; FIELDWIDTHS=""; $0=$0; print NF}"#,
        "a b c\n",
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "3\n0\n");

    let out = run_awk(
        &dir,
        r#"BEGIN{FIELDWIDTHS="1 1 1"}{print NF,$1,$2,$3; FS=","; $0=$0; print NF,$1,$2,$3}"#,
        "a,b,c\n",
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "3 a , b\n3 a b c\n");
    let _ = fs::remove_dir_all(&dir);
}
