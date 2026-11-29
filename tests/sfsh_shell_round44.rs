// Focused integration tests for shell round 44: invalid transform operators,
// unset `@A` declarations, and `declare -p -`.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round44_{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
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
fn unsupported_transforms_are_bad_substitutions() {
    for op in ['l', 'Z', 'e', 'q'] {
        let script = format!(r#"v=AbC; printf '<%s>\n' "${{v@{op}}}" "#);
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 127, "op={op}, stderr={err}");
        assert_eq!(out, "", "op={op}");
        assert_eq!(err, format!("sfsh: line 1: ${{v@{op}}}: bad substitution\n"));
    }
}

#[test]
fn lower_all_transform_is_still_supported() {
    let (out, err, rc) = run(r#"v=AbC; printf '<%s>\n' "${v@L}""#);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<abc>\n");
}

#[test]
fn at_a_is_empty_for_undeclared_scalar() {
    let (out, err, rc) = run(r#"printf '<%s>\n' "${abc@A}""#);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<>\n");
}

#[test]
fn at_a_keeps_attributes_for_unset_scalar() {
    let (out, err, rc) = run(r#"declare -x abc; printf '<%s>\n' "${abc@A}""#);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<declare -x abc>\n");
}

#[test]
fn declare_p_dash_fails() {
    let (out, err, rc) = run("declare -p - >/dev/null 2>&1; echo $?");
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "1\n");

    let (_, err, rc) = run("declare -p -");
    assert_eq!(rc, 1, "stderr={err}");
    assert!(err.contains("not found"), "stderr={err}");
}
