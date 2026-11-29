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
fn invalid_indirect_expansion_is_fatal() {
    let (stdout, stderr, code) = run("echo ${!missing}; echo after");
    assert_eq!(stdout, "");
    assert!(stderr.contains("missing: invalid indirect expansion"), "stderr={stderr}");
    assert_eq!(code, 1);

    let (stdout, stderr, code) = run(r#"x=; echo ${!x}"#);
    assert_eq!(stdout, "");
    assert!(stderr.contains(": invalid variable name"), "stderr={stderr}");
    assert_eq!(code, 1);

    let (stdout, stderr, code) = run(r#"x="a b"; echo ${!x}"#);
    assert_eq!(stdout, "");
    assert!(stderr.contains("a b: invalid variable name"), "stderr={stderr}");
    assert_eq!(code, 1);
}

#[test]
fn valid_indirect_expansion_still_works() {
    let (stdout, stderr, code) = run("x=1; echo ${!x}");
    assert_eq!(stdout, "\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run("x=y; y=hi; echo ${!x}");
    assert_eq!(stdout, "hi\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run("x=hi; declare -n r=x; echo ${!r}");
    assert_eq!(stdout, "x\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
