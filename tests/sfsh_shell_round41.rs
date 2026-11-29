// Focused integration tests for shell round 41: array index expansion field
// boundaries and the prompt-escape form of `${parameter@P}`.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_id() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn testdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfsh_round41_{tag}_{}", unique_id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_in(dir: &Path, script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .current_dir(dir)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn effective_user() -> String {
    let uid = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(2))
                .map(|v| v.to_string())
        });
    if let Some(uid) = uid {
        if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
            for line in passwd.lines() {
                let f: Vec<&str> = line.split(':').collect();
                if f.len() > 2 && f[2] == uid {
                    return f[0].to_string();
                }
            }
        }
    }
    std::env::var("USER").unwrap_or_default()
}

fn hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_default()
}

#[test]
fn indices_at_expands_to_separate_fields_when_quoted() {
    let dir = testdir("indices");
    let script = r#"
a=(x y)
declare -A m=([a]=1 [bb]=2)
printf '<%s>\n' "${!a[@]}" "${!m[@]}"
printf '<%s>\n' ${!a[@]}
printf '<%s>\n' ${!m[@]}
"#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "", "stderr should be empty");
    assert_eq!(
        out,
        "<0>\n<1>\n<a>\n<bb>\n<0>\n<1>\n<a>\n<bb>\n",
        "index fields should remain separate"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn indices_star_joins_quoted_and_splits_unquoted() {
    let dir = testdir("indices-star");
    let script = r#"
a=(x y)
declare -A m=([a]=1 [bb]=2)
IFS=,
printf '<%s>\n' "${!a[*]}" "${!m[*]}"
printf '<%s>\n' ${!a[*]}
printf '<%s>\n' ${!m[*]}
"#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "", "stderr should be empty");
    assert_eq!(
        out,
        "<0,1>\n<a,bb>\n<0>\n<1>\n<a>\n<bb>\n",
        "star form should use IFS only while quoted"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn at_p_uses_bash_prompt_escapes() {
    let dir = testdir("prompt");
    let script = r#"v='\u|\h|\w|\W|\!|\#|\$|\j|\s|\[\e[1m\]x'; printf '<%s>\n' "${v@P}""#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "", "stderr should be empty");
    let cwd = dir.to_string_lossy();
    let base = dir.file_name().unwrap().to_string_lossy();
    let expected = format!(
        "<{}|{}|{}|{}|1|1|$|0|sfsh|\x1b[1mx>\n",
        effective_user(),
        hostname(),
        cwd,
        base
    );
    assert_eq!(out, expected, "prompt escapes should follow bash");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn at_p_does_not_decode_ansi_c_only_escapes() {
    let dir = testdir("ansi-c");
    let script = r#"v='\a|\e|\n|\r|\\|\u0041|\x41'; printf '%s' "${v@P}""#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "", "stderr should be empty");
    let expected = format!("\x07|\x1b|\n|\r|\\|{}0041|\\x41", effective_user());
    assert_eq!(out, expected, "@P is prompt expansion, not ANSI-C decoding");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn indirect_array_operator_uses_values_as_parameter_name() {
    let dir = testdir("indirect-op-value");
    let script = r#"a=(SFSH_ROUND41_VALUE)
SFSH_ROUND41_VALUE=abcdef
printf '<%s>\n' "${!a[@]:1}"
IFS=,
printf '<%s>\n' "${!a[*]:1}"
"#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 0, "stderr={err}");
    assert_eq!(err, "", "stderr should be empty");
    assert_eq!(out, "<bcdef>\n<bcdef>\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn indirect_array_operator_rejects_joined_invalid_name() {
    let dir = testdir("indirect-op-invalid");
    let script = r#"a=(x y)
printf '<%s>\n' "${!a[@]:1}"
"#;
    let (out, err, rc) = run_in(&dir, script);
    assert_eq!(rc, 1, "stderr={err}");
    assert_eq!(out, "");
    assert_eq!(err, "sfsh: line 1: x y: invalid variable name\n");
    let _ = fs::remove_dir_all(&dir);
}
