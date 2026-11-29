use std::process::Command;

fn stdout(script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn parameter_length_counts_characters() {
    assert_eq!(stdout("x=éé; echo ${#x}"), "2\n");
    assert_eq!(stdout("x=abc; echo ${#x}"), "3\n");
}

#[test]
fn test_v_reports_set_variables() {
    assert_eq!(stdout("x=1; test -v x; echo rc=$?"), "rc=0\n");
    assert_eq!(stdout("test -v no_such_var; echo rc=$?"), "rc=1\n");
}
