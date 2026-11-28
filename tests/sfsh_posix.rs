use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(script: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("failed to run sfsh")
}

fn run_with_stdin(script: &str, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn sfsh");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().expect("failed to wait for sfsh")
}

fn out(result: &Output) -> String {
    String::from_utf8_lossy(&result.stdout).into_owned()
}

fn err(result: &Output) -> String {
    String::from_utf8_lossy(&result.stderr).into_owned()
}

#[test]
fn exit_codes_propagate() {
    assert_eq!(run("true").status.code(), Some(0));
    assert_eq!(run("false").status.code(), Some(1));
    assert_eq!(run("exit 42").status.code(), Some(42));
    assert_eq!(run("nosuchcommand_xyz").status.code(), Some(127));
}

#[test]
fn set_e_aborts_script() {
    let result = run("set -e; false; echo should-not-print");
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(out(&result), "");
}

#[test]
fn set_u_aborts_on_unbound_variable() {
    let result = run("set -u; echo $SFSH_TEST_MISSING; echo should-not-print");
    assert_eq!(result.status.code(), Some(1));
    assert!(err(&result).contains("unbound variable"));
    assert_eq!(out(&result), "");
}

#[test]
fn unset_with_default_still_works() {
    let result = run("set -u; echo ${SFSH_TEST_MISSING:-fallback}");
    assert!(result.status.success());
    assert_eq!(out(&result), "fallback\n");
}

#[test]
fn command_substitution_in_nested_quotes() {
    let result = run("echo \"a $(printf b) c\"");
    assert!(result.status.success());
    assert_eq!(out(&result), "a b c\n");
}

#[test]
fn pipeline_status_is_last_command() {
    assert_eq!(out(&run("false | true; echo $?")), "0\n");
    assert_eq!(out(&run("true | false; echo $?")), "1\n");
}

#[test]
fn logical_operators_short_circuit() {
    let result = run("false || echo recovered; true && echo ok; false && echo nope");
    assert_eq!(out(&result), "recovered\nok\n");
}

#[test]
fn arithmetic_and_parameter_expansion() {
    let result = run("echo $((2+3)) ${SFSH_TEST_MISSING:-default}");
    assert_eq!(out(&result), "5 default\n");
}

#[test]
fn functions_and_local_variables() {
    let result = run("x=outer; f() { local x=inner; echo $x; }; f; echo $x");
    assert_eq!(out(&result), "inner\nouter\n");
}

#[test]
fn conditionals_with_test_builtin() {
    let result = run("if [ 1 -eq 1 ]; then echo yes; else echo no; fi");
    assert_eq!(out(&result), "yes\n");
}

#[test]
fn heredoc_is_fed_to_command() {
    let result = run("cat <<EOF\nhello\nEOF\n");
    assert!(result.status.success());
    assert_eq!(out(&result), "hello\n");
}

#[test]
fn read_from_stdin() {
    let result = run_with_stdin("read x; echo got-$x", "value\n");
    assert!(result.status.success());
    assert_eq!(out(&result), "got-value\n");
}

#[test]
fn exit_trap_runs_and_preserves_status() {
    let result = run("trap 'echo bye' EXIT; echo hi; exit 3");
    assert_eq!(out(&result), "hi\nbye\n");
    assert_eq!(result.status.code(), Some(3));

    let result = run("trap 'echo bye' EXIT; echo hi");
    assert_eq!(out(&result), "hi\nbye\n");
    assert!(result.status.success());
}

#[test]
fn exec_replaces_shell() {
    let result = run("exec echo exec-ok; echo should-not-print");
    assert_eq!(out(&result), "exec-ok\n");
}

#[test]
fn non_interactive_background_jobs_are_silent() {
    let result = run("sleep 0.02 & wait; echo done");
    assert!(result.status.success());
    assert_eq!(out(&result), "done\n");
}

#[test]
fn script_file_with_shebang() {
    let path = std::env::temp_dir().join(format!(
        "sfsh-posix-{}-{}.sh",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, "#!/bin/sh\necho from-script\n").unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg(&path)
        .output()
        .expect("failed to run sfsh script");

    let _ = std::fs::remove_file(&path);
    assert!(result.status.success());
    assert_eq!(out(&result), "from-script\n");
}

#[test]
fn stdin_script_mode() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn sfsh");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"echo from-stdin\n")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(out(&result), "from-stdin\n");
}

#[test]
fn for_loop_and_glob() {
    let result = run("for f in a b c; do echo item-$f; done");
    assert_eq!(out(&result), "item-a\nitem-b\nitem-c\n");
}
