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
    assert_eq!(result.status.code(), Some(127));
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

#[test]
fn return_unwinds_from_and_or_and_if() {
    let result = run("f() { [ 1 -eq 1 ] && return 7; echo nope; }; f; echo \"status=$?\"");
    assert_eq!(out(&result), "status=7\n");

    let result = run("f() { if true; then return 5; fi; echo nope; }; f; echo \"status=$?\"");
    assert_eq!(out(&result), "status=5\n");
}

#[test]
fn guarded_recursion_terminates() {
    let result = run(
        "f() { if [ \"$1\" -le 0 ]; then return 0; fi; echo \"$1\"; f \"$(($1-1))\"; }; f 3",
    );
    assert!(result.status.success());
    assert_eq!(out(&result), "3\n2\n1\n");
}

#[test]
fn wait_returns_background_job_status() {
    let result = run("false & p=$!; wait \"$p\"; echo \"status=$?\"");
    assert_eq!(out(&result), "status=1\n");

    let result = run("(exit 42) & p=$!; wait \"$p\"; echo \"status=$?\"");
    assert_eq!(out(&result), "status=42\n");
}

#[test]
fn signal_traps_fire() {
    let result = run("trap 'echo caught' USR1; kill -USR1 $$; echo after");
    assert!(result.status.success());
    assert_eq!(out(&result), "caught\nafter\n");

    let result = run("trap 'echo caught' TERM; kill -TERM $$; echo after");
    assert!(result.status.success());
    assert_eq!(out(&result), "caught\nafter\n");
}

#[test]
fn clobber_redirection_is_supported() {
    let path = std::env::temp_dir().join(format!(
        "sfsh-clobber-{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let script = format!(
        "echo first > {0}; echo second >| {0}; cat {0}",
        path.display()
    );
    let result = run(&script);
    let _ = std::fs::remove_file(&path);
    assert!(result.status.success());
    assert_eq!(out(&result), "second\n");
}

#[test]
fn builtin_command_runs_shell_builtins() {
    let result = run("builtin echo hi");
    assert!(result.status.success());
    assert_eq!(out(&result), "hi\n");

    let result = run("builtin nosuch");
    assert_eq!(result.status.code(), Some(1));
    assert!(err(&result).contains("not a shell builtin"));
}

#[test]
fn arithmetic_power_operator() {
    let result = run("echo $((2**3)) $((2**3**2)) $((2*3**2))");
    assert_eq!(out(&result), "8 512 18\n");
}

#[test]
fn brace_expansion() {
    let result = run("echo {a,b,c} pre{a,b}post {1..3} \"{a,b}\"");
    assert_eq!(out(&result), "a b c preapost prebpost 1 2 3 {a,b}\n");
}

#[test]
fn local_outside_function_is_an_error() {
    let result = run("local x=1; echo \"status=$?\"");
    assert_eq!(out(&result), "status=1\n");
    assert!(err(&result).contains("can only be used in a function"));
}
