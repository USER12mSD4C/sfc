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

fn check(script: &str, expected: &str) {
    let o = run(script);
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert_eq!(stdout, expected, "script: {}", script);
}

#[test]
fn mapfile_combined_short_options() {
    check(
        "printf 'a\\nb\\nc\\n' | { mapfile -t -n2 a; echo ${#a[@]} ${a[1]}; }",
        "2 b\n",
    );
}

#[test]
fn ansi_c_quoting() {
    check("echo $'a\\tb'", "a\tb\n");
    check("echo $'\\x41'", "A\n");
    check("echo $'a\\nb'", "a\nb\n");
}

#[test]
fn append_stdout_and_stderr() {
    let o = run(
        "printf 'x\\n' >/tmp/sfsh-r5-out; echo y &>> /tmp/sfsh-r5-out; wc -l </tmp/sfsh-r5-out",
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "2\n");
}

#[test]
fn errexit_exempts_negated_command() {
    let o = run("set -e; ! true; echo alive");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "alive\n");
    assert!(o.status.success());
}

#[test]
fn negative_array_index() {
    check("a=(a b c); echo ${a[-1]}", "c\n");
}

#[test]
fn funcname_variable() {
    check("f() { echo $FUNCNAME ${#FUNCNAME[@]}; }; f", "f 1\n");
}

#[test]
fn local_nameref() {
    check("f() { local -n r=v; r=hi; }; v=old; f; echo $v", "hi\n");
}

#[test]
fn type_terse() {
    check("type -t echo", "builtin\n");
}

#[test]
fn sort_and_util_gaps_round5() {
    let o = Command::new(env!("CARGO_BIN_EXE_sort"))
        .arg("-f")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = o;
    child.stdin.as_mut().unwrap().write_all(b"B\na\nC\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "a\nB\nC\n");
}
