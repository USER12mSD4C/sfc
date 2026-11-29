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
fn at_q_and_at_k_match_bash_set_state() {
    for transform in ["Q", "K"] {
        let script = format!(r#"printf '<%s>\n' "${{x@{transform}}}"#);
        let (stdout, stderr, code) = run(&script);
        assert_eq!(stdout, "<>\n", "script={script}");
        assert_eq!(stderr, "");
        assert_eq!(code, 0);

        let script = format!(r#"x=; printf '<%s>\n' "${{x@{transform}}}"#);
        let (stdout, stderr, code) = run(&script);
        assert_eq!(stdout, "<''>\n", "script={script}");
        assert_eq!(stderr, "");
        assert_eq!(code, 0);

        let script = format!(r#"x=hi; printf '<%s>\n' "${{x@{transform}}}"#);
        let (stdout, stderr, code) = run(&script);
        assert_eq!(stdout, "<'hi'>\n", "script={script}");
        assert_eq!(stderr, "");
        assert_eq!(code, 0);
    }
}

#[test]
fn at_q_uses_first_indexed_element_and_ignores_associative_scalar() {
    let (stdout, stderr, code) = run(r#"a=(1 2); printf '<%s>\n' "${a@Q}""#);
    assert_eq!(stdout, "<'1'>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(r#"declare -A m=([a]=1); printf '<%s>\n' "${m@Q}""#);
    assert_eq!(stdout, "<>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
