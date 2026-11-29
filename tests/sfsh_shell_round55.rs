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
fn arithmetic_division_by_zero_reports_error_token() {
    let (stdout, stderr, code) = run("echo $((1/0))");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "sfsh: line 1: 1/0: division by 0 (error token is \"0\")\n"
    );
    assert_eq!(code, 1);

    let (stdout, stderr, code) = run("x=0; echo $((1/x))");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "sfsh: line 1: 1/x: division by 0 (error token is \"x\")\n"
    );
    assert_eq!(code, 1);

    let (stdout, stderr, code) = run("echo $((1%0))");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "sfsh: line 1: 1%0: division by 0 (error token is \"0\")\n"
    );
    assert_eq!(code, 1);
}

#[test]
fn valid_division_still_works_after_an_error() {
    let (stdout, stderr, code) = run("echo $((6/3)); echo $((7%4))");
    assert_eq!(stdout, "2\n3\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
