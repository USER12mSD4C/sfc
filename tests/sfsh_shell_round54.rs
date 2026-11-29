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
fn unquoted_substitution_patterns_keep_whitespace() {
    let (stdout, stderr, code) = run(r#"x="a b"; echo ${x// /_}"#);
    assert_eq!(stdout, "a_b\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(r#"x="  a  "; echo ${x// /_}"#);
    assert_eq!(stdout, "__a__\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(r#"x="a b"; echo ${x/ /_}"#);
    assert_eq!(stdout, "a_b\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}

#[test]
fn substitution_patterns_still_expand_parameters() {
    let (stdout, stderr, code) = run(r#"x="a b"; echo ${x//$x/_}"#);
    assert_eq!(stdout, "_\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
