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
fn parameter_extglob_patterns_need_parse_time_enable() {
    let (stdout, stderr, code) = run(r#"x=" a "; echo "${x##+([[:space:]])}""#);
    assert_eq!(stdout, " a \n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(r#"x="aaa"; echo "${x##+(a)}""#);
    assert_eq!(stdout, "aaa\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}

#[test]
fn parameter_extglob_patterns_work_after_previous_line_enables_shopt() {
    let (stdout, stderr, code) = run("shopt -s extglob\nx=\" a \"; echo \"${x##+([[:space:]])}\"");
    assert_eq!(stdout, "a \n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
