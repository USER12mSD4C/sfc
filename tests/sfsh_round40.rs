use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_id() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn run_sfsh(script: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!("sfsh_round40_{}", unique_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sfsh"));
    cmd.env("LC_ALL", "C").env("TZ", "UTC").current_dir(&dir);
    cmd.arg("-c").arg(script);
    let out = cmd.output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn case_pattern_quoted_glob_metacharacters_are_literal() {
    let script = r#"
v="a?b*c"
printf '<%s>\n' "${v^^'?'}"
printf '<%s>\n' "${v^^"*"}"
printf '<%s>\n' "${v^^\?}"
printf '<%s>\n' "${v^^\*}"
printf '<%s>\n' "${v,,'?'}"
"#;
    let (out, err, code) = run_sfsh(script);
    assert_eq!(code, 0, "stderr={err}");
    assert_eq!(out, "<a?b*c>\n<a?b*c>\n<a?b*c>\n<a?b*c>\n<a?b*c>\n");
}

#[test]
fn case_pattern_quoted_metacharacters_work_in_first_char_and_arrays() {
    let script = r#"
v="a?b"
printf '<%s>\n' "${v^'?'}"
v="A*B"
printf '<%s>\n' "${v,\\*}"
a=(a?b c?d)
printf '<%s>\n' "${a[@]^^'?'}"
a=(A*B C*D)
printf '<%s>\n' "${a[*],,\*}"
"#;
    let (out, err, code) = run_sfsh(script);
    assert_eq!(code, 0, "stderr={err}");
    assert_eq!(out, "<a?b>\n<A*B>\n<a?b>\n<c?d>\n<A*B C*D>\n");
}

#[test]
fn case_pattern_unquoted_globs_and_classes_still_work() {
    let script = r#"
v="aAbBcC"
printf '<%s>\n' "${v^^[ac]}"
printf '<%s>\n' "${v,,[AB]}"
printf '<%s>\n' "${v^^?}"
printf '<%s>\n' "${v^^*}"
printf '<%s>\n' "${v^^[[:lower:]]}"
"#;
    let (out, err, code) = run_sfsh(script);
    assert_eq!(code, 0, "stderr={err}");
    assert_eq!(out, "<AAbBCC>\n<aabbcC>\n<AABBCC>\n<AABBCC>\n<AABBCC>\n");
}
