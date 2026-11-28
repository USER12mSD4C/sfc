use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(script: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"").unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(script: &str) -> String {
    let out = run(script);
    assert!(
        out.status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn transform_assignment_and_capitalize() {
    assert_eq!(stdout("x=hi; echo ${x@A}"), "x='hi'\n");
    assert_eq!(stdout("export y=yo; echo ${y@A}"), "declare -x y='yo'\n");
    assert_eq!(stdout("x=abc; echo ${x@u}"), "Abc\n");
    assert_eq!(
        stdout("a=(1 2); echo ${a[@]@A}"),
        "declare -a a=([0]=\"1\" [1]=\"2\")\n"
    );
}

#[test]
fn declare_print_arrays() {
    assert_eq!(
        stdout("declare -a x=(1 2); declare -p x"),
        "declare -a x=([0]=\"1\" [1]=\"2\")\n"
    );
    assert_eq!(
        stdout("declare -A m=([a]=1); declare -p m"),
        "declare -A m=([a]=\"1\" )\n"
    );
}

#[test]
fn readonly_array() {
    assert_eq!(
        stdout("readonly -a x=(1 2); echo ${x[@]}; declare -p x"),
        "1 2\ndeclare -ar x=([0]=\"1\" [1]=\"2\")\n"
    );
}

#[test]
fn pipestatus_array() {
    assert_eq!(stdout("false | true; echo ${PIPESTATUS[0]}"), "1\n");
    assert_eq!(stdout("true | false | true; echo ${PIPESTATUS[@]}"), "0 1 0\n");
}
