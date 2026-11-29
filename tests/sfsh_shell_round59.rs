use std::process::Command;

#[test]
fn failglob_error_has_shell_line_prefix() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg("shopt -s failglob; echo *.nomatch")
        .output()
        .expect("run sfsh");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "sfsh: line 1: no match: *.nomatch\n"
    );
}
