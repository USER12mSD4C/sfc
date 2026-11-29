use std::process::Command;

fn run(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn conditional_commands_accept_extglob_patterns_without_shopt() {
    let (stdout, stderr, code) = run("[[ aaa == +(a) ]] && echo yes");
    assert_eq!(stdout, "yes\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run("[[ abc == +(a) ]] && echo yes");
    assert_eq!(stdout, "");
    assert_eq!(stderr, "");
    assert_eq!(code, 1);
}

#[test]
fn case_patterns_still_require_parse_time_extglob() {
    let (stdout, stderr, code) = run("case x in +(x)) echo yes;; esac");
    assert_eq!(stdout, "");
    assert!(stderr.contains("syntax error"), "stderr={stderr}");
    assert_eq!(code, 2);
}
