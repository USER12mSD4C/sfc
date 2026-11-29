use std::process::Command;

fn run(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn unset_readonly_fails() {
    let (_, _, rc) = run("declare -r X=1; unset X 2>/dev/null");
    assert_eq!(rc, 1);
    assert_eq!(
        run("declare -r X=1; unset X 2>/dev/null; echo rc=$?").0,
        "rc=1\n"
    );
}

#[test]
fn test_nameref_dash_r() {
    assert_eq!(run("X=1; [[ -R X ]] && echo yes").0, "");
    assert_eq!(run("X=1; declare -n N=X; [[ -R N ]] && echo yes").0, "yes\n");
}

#[test]
fn hash_p_registers_command_path() {
    assert_eq!(run("hash -p /bin/echo myecho; myecho hi").0, "hi\n");
    assert_eq!(run("hash -p /bin/echo myecho; hash -t myecho").0, "/bin/echo\n");
}

#[test]
fn enable_n_disables_builtin() {
    assert_eq!(
        run("enable -n echo; type -t echo; enable echo; type -t echo").0,
        "file\nbuiltin\n"
    );
}

#[test]
fn positional_parameter_count_and_arith_wrap() {
    assert_eq!(run("set -- a b c; echo ${#@}").0, "3\n");
    assert_eq!(
        run("echo $((9223372036854775807+1))").0,
        "-9223372036854775808\n"
    );
}
