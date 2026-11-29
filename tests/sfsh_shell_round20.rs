use std::process::Command;

fn length_with_locale(locale: &str, script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .env("LC_ALL", locale)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn parameter_length_respects_locale() {
    assert_eq!(length_with_locale("C", r#"x="héllo"; echo ${#x}"#), "6\n");
    assert_eq!(length_with_locale("en_US.UTF-8", r#"x="héllo"; echo ${#x}"#), "5\n");
}
