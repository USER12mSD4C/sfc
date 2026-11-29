// Focused integration tests for shell round 48: printf numeric diagnostics
// use bash's `line N:` prefix.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round48_{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!["CARGO_BIN_EXE_sfsh"])
        .args(["-c", script])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn invalid_number_errors_include_line_prefix() {
    let (out, err, rc) = run(r"printf '%d\n' 08");
    assert_eq!(out, "0\n");
    assert_eq!(err, "sfsh: line 1: printf: 08: invalid octal number\n");
    assert_eq!(rc, 1);

    let (out, err, rc) = run(r"printf '%f\n' abc");
    assert_eq!(out, "0.000000\n");
    assert_eq!(err, "sfsh: line 1: printf: abc: invalid number\n");
    assert_eq!(rc, 1);
}

#[test]
fn range_error_includes_line_prefix() {
    let (out, err, rc) = run(r"printf '%d\n' 999999999999999999999999");
    assert_eq!(out, "9223372036854775807\n");
    assert_eq!(
        err,
        "sfsh: line 1: printf: 999999999999999999999999: Numerical result out of range\n"
    );
    assert_eq!(rc, 1);
}
