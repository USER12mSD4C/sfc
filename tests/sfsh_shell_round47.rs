// Focused integration tests for shell round 47: commands after a here-document
// and substring error diagnostics.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round47_{unique}"));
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
fn commands_after_heredoc_are_executed() {
    assert_eq!(
        run("cat <<EOF\nvalue\nEOF\necho after"),
        ("value\nafter\n".into(), String::new(), 0)
    );
}

#[test]
fn read_from_stripped_heredoc() {
    assert_eq!(
        run("read -r x <<-EOF\n\tvalue\nEOF\nprintf '<%s>\\n' \"$x\""),
        ("<value>\n".into(), String::new(), 0)
    );
}

#[test]
fn negative_array_slice_length_reports_bash_style_error() {
    let (out, err, rc) = run(r#"a=(x y z); printf '<%s>\n' "${a[@]:1: -1}" 2>&1"#);
    assert_eq!(out, "");
    assert_eq!(err, "sfsh: line 1:  -1: substring expression < 0\n");
    assert_eq!(rc, 1);
}
