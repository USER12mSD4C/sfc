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
fn array_transform_at_q_quotes_each_element() {
    assert_eq!(
        stdout("a=(1 2); printf '<%s>\\n' \"${a[@]@Q}\""),
        "<'1'>\n<'2'>\n"
    );
}

#[test]
fn indexed_array_subscripts_use_arithmetic() {
    assert_eq!(stdout("x=1; a=([x]=yes); echo ${a[1]} ${!a[@]}"), "yes 1\n");
    assert_eq!(stdout("a=([x]=1 [y]=2); echo ${!a[@]}"), "0\n");
}

#[test]
fn shopt_print_status_reflects_option_state() {
    let off = run("shopt -p nullglob; echo rc=$?");
    assert_eq!(String::from_utf8_lossy(&off.stdout), "shopt -u nullglob\nrc=1\n");

    let on = run("shopt -s nullglob; shopt -p nullglob; echo rc=$?");
    assert_eq!(String::from_utf8_lossy(&on.stdout), "shopt -s nullglob\nrc=0\n");
}
