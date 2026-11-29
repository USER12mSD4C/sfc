// Focused integration tests for shell round 42: reusable quoting and quoted
// slice field boundaries.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round42_{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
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
fn at_q_and_at_k_use_ansi_c_quoting_for_control_bytes() {
    let script = r#"v=$'a\nb'; printf '<%s>\n' "${v@Q}" "${v@K}""#;
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<$'a\\nb'>\n<$'a\\nb'>\n");
}

#[test]
fn at_q_escapes_non_ascii_in_c_locale() {
    let script = "v=é; printf '<%s>\\n' \"${v@Q}\"";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<$'\\303\\251'>\n");
}

#[test]
fn at_a_uses_the_same_ansi_c_quoting() {
    let script = r#"v=$'a\tb'; printf '<%s>\n' "${v@A}""#;
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<v=$'a\\tb'>\n");
}

#[test]
fn quoted_array_slices_keep_separate_fields() {
    let script = r#"a=(x y z)
printf '<%s>\n' "${a[@]:1:2}" "${a[@]: -2}"
IFS=,
printf '<%s>\n' "${a[*]:1:2}"
"#;
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<y>\n<z>\n<y>\n<z>\n<y,z>\n");
}

#[test]
fn quoted_positional_at_slice_keeps_separate_fields() {
    let script = r#"set -- a b c
printf '<%s>\n' "${@:2}"
printf '<%s>\n' "${*:2}"
"#;
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "");
    assert_eq!(out, "<b>\n<c>\n<b c>\n");
}
