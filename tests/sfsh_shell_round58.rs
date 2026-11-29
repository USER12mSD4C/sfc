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
fn negative_exponent_reports_bash_style_error() {
    let (stdout, stderr, code) = run("echo $((2**-1))");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "sfsh: line 1: 2**-1: exponent less than 0 (error token is \"1\")\n"
    );
    assert_eq!(code, 1);
}

#[test]
fn positive_exponent_still_works() {
    let (stdout, stderr, code) = run("echo $((2**0)) $((2**3))");
    assert_eq!(stdout, "1 8\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
