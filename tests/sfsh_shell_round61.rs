use std::process::Command;

fn run_sfsh(script: &str) -> (String, String, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
fn arith_binary_prefix_is_rejected_like_bash() {
    let (stdout, stderr, code) = run_sfsh("echo $((0b101))");
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "sfsh: line 1: 0b101: value too great for base (error token is \"0b101\")\n"
    );
    assert_eq!(code, Some(1));
}

#[test]
fn arith_octal_prefix_and_invalid_octal_digit_are_rejected() {
    let (_, stderr, code) = run_sfsh("echo $((0o17))");
    assert_eq!(
        stderr,
        "sfsh: line 1: 0o17: value too great for base (error token is \"0o17\")\n"
    );
    assert_eq!(code, Some(1));

    let (_, stderr, code) = run_sfsh("echo $((08))");
    assert_eq!(
        stderr,
        "sfsh: line 1: 08: value too great for base (error token is \"08\")\n"
    );
    assert_eq!(code, Some(1));
}

#[test]
fn arith_supported_bases_still_evaluate() {
    let (stdout, stderr, code) = run_sfsh("echo $((2#101)) $((0x1f)) $((017))");
    assert_eq!(stdout, "5 31 15\n");
    assert_eq!(stderr, "");
    assert_eq!(code, Some(0));
}
