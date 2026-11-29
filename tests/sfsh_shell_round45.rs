// Focused integration tests for shell round 45: the `word` in parameter
// expansions must preserve shell quoting and field boundaries.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round45_{unique}"));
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
fn quoted_default_word_keeps_spaces() {
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' "${v:-a b}""#),
        ("<a b>\n".into(), String::new(), 0)
    );
}

#[test]
fn unquoted_default_word_splits_fields() {
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' ${v:-a b}"#),
        ("<a>\n<b>\n".into(), String::new(), 0)
    );
}

#[test]
fn quoted_context_keeps_inner_quote_characters() {
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' "${v:-a'b c'}""#),
        ("<a'b c'>\n".into(), String::new(), 0)
    );
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' "${v:-a\ b}""#),
        ("<a\\ b>\n".into(), String::new(), 0)
    );
}

#[test]
fn unquoted_context_removes_inner_quotes() {
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' ${v:-a'b c'}"#),
        ("<ab c>\n".into(), String::new(), 0)
    );
}

#[test]
fn assignment_word_keeps_spaces() {
    assert_eq!(
        run(r#"unset v; printf '<%s>\n' "${v:=a b}"; printf '<%s>\n' "$v""#),
        ("<a b>\n<a b>\n".into(), String::new(), 0)
    );
}

#[test]
fn alternate_word_keeps_spaces() {
    assert_eq!(
        run(r#"v=x; printf '<%s>\n' "${v+a b}""#),
        ("<a b>\n".into(), String::new(), 0)
    );
}

#[test]
fn error_word_message_keeps_spaces_and_line_prefix() {
    let (out, err, rc) = run(r#"unset v; printf '<%s>\n' "${v:?a b}""#);
    assert_eq!(out, "");
    assert_eq!(err, "sfsh: line 1: v: a b\n");
    assert_eq!(rc, 127);
}
