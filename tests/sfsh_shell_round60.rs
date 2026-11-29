use std::process::Command;

#[test]
fn command_substitution_discards_null_bytes_with_warning() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg("printf '%s' \"$(printf 'a\\0b')\" | wc -c")
        .output()
        .expect("run sfsh");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "2\n");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "sfsh: line 1: warning: command substitution: ignored null byte in input\n"
    );
}
