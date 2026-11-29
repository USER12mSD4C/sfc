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
fn printf_status_and_escape_stop() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", r#"printf "%d\n" xyz 2>/dev/null; echo rc=$?"#])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "0\nrc=1\n");
    assert_eq!(stdout(r#"printf "%b\n" "\cX""#), "");
    assert_eq!(stdout(r#"printf "%b\n" "a\cb" "c""#), "a");
}

#[test]
fn shopt_validation_and_listing() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", "shopt | wc -l"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "59\n");
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", "shopt -u expand_alias 2>/dev/null; echo rc=$?"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "rc=1\n");
}

#[test]
fn hash_and_enable_listing() {
    assert_eq!(stdout("hash"), "hash: hash table empty\n");
    assert_eq!(stdout("enable -a | wc -l"), "61\n");
}

#[test]
fn type_a_noninteractive() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", "alias q=echo; type -a q"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains("alias"), "got {:?}", text);
}

#[test]
fn cfor_empty_condition_and_status() {
    assert_eq!(
        stdout("for ((i=0;;i++)); do [ $i = 2 ] && break; done; echo $i"),
        "2\n"
    );
    assert_eq!(
        stdout("false; for ((i=0;i<0;i++)); do echo x; done; echo $?"),
        "0\n"
    );
}

#[test]
fn parameter_k_attribute() {
    assert_eq!(stdout(r#"declare -i X=1; echo ${X@k}"#), "'1'\n");
    assert_eq!(stdout(r#"declare -a a; echo "[${a@k}]""#), "[]\n");
}
