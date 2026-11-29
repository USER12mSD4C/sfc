use std::process::{Command, Stdio};

fn run_full(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn check(script: &str, expected: &str) {
    let (out, err, rc) = run_full(script);
    assert_eq!(rc, 0, "{script}: stderr={err:?}");
    assert_eq!(err, "", "{script}");
    assert_eq!(out, expected, "{script}");
}

#[test]
fn debug_trap_reports_unexpanded_command_source() {
    for (script, expected) in [
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; echo hi",
            "D:echo hi\nhi\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; echo one; echo two",
            "D:echo one\none\nD:echo two\ntwo\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; x=1; echo done",
            "D:x=1\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; ((x++)); echo done",
            "D:((x++))\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; while false; do :; done; echo done",
            "D:false\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; true && echo ok; false || echo no",
            "D:true\nD:echo ok\nok\nD:false\nD:echo no\nno\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; cd /tmp; pwd",
            "D:cd /tmp\nD:pwd\n/tmp\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; [ -d /tmp ]; echo done",
            "D:[ -d /tmp ]\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; echo ${x:-d}",
            "D:echo ${x:-d}\nd\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; trap - DEBUG; echo hi",
            "D:trap - DEBUG\nhi\n",
        ),
    ] {
        check(script, expected);
    }
}

#[test]
fn debug_trap_reports_quoted_functions_and_redirects() {
    for (script, expected) in [
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; eval 'echo ev'; echo done",
            "D:eval 'echo ev'\nD:echo ev\nev\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; set -T; f(){ echo in; }; f",
            "D:set -T\nD:f\nD:f\nD:echo in\nin\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; x=$(echo sub); echo done",
            "D:x=$(echo sub)\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; printf '%s\\n' hi",
            "D:printf '%s\\n' hi\nhi\n",
        ),
        (
            "trap 'echo D:$BASH_COMMAND' DEBUG; read -r x < /dev/null; echo done",
            "D:read -r x < /dev/null\nD:echo done\ndone\n",
        ),
        (
            "trap 'echo D1:$BASH_COMMAND' DEBUG; trap 'echo D2:$BASH_COMMAND' DEBUG; echo hi",
            "D1:trap 'echo D2:$BASH_COMMAND' DEBUG\nD2:echo hi\nhi\n",
        ),
    ] {
        check(script, expected);
    }
}

#[test]
fn double_quoted_trap_body_keeps_source_spelling_of_trap_command() {
    for (script, expected) in [
        (
            "trap \"echo D:$BASH_COMMAND\" DEBUG; echo hi",
            "D:trap echo D:echo hi DEBUG\nhi\n",
        ),
        (
            "trap \"echo E:$BASH_COMMAND\" ERR; false; echo hi",
            "E:trap echo E:false ERR\nhi\n",
        ),
        (
            "trap \"echo X:$BASH_COMMAND\" EXIT; echo hi",
            "hi\nX:trap echo X:echo hi EXIT\n",
        ),
    ] {
        check(script, expected);
    }
}

#[test]
fn err_trap_reports_failing_command_source() {
    check(
        "trap 'echo E:$BASH_COMMAND' ERR; false; echo hi",
        "E:false\nhi\n",
    );
    check(
        "trap 'echo E:$BASH_COMMAND' ERR; false; false; echo done",
        "E:false\nE:false\ndone\n",
    );
    let (out, err, rc) = run_full("trap 'echo E:$BASH_COMMAND' ERR; set -e; false; echo done");
    assert_eq!(rc, 1);
    assert_eq!(err, "");
    assert_eq!(out, "E:false\n");
}

#[test]
fn exit_trap_keeps_last_command_source() {
    check("trap 'echo X:$BASH_COMMAND' EXIT; echo hi", "hi\nX:echo hi\n");
    let (out, err, rc) = run_full("trap 'echo X:$BASH_COMMAND' EXIT; exit 4");
    assert_eq!(rc, 4);
    assert_eq!(err, "");
    assert_eq!(out, "X:exit 4\n");
}

#[test]
fn bash_command_is_current_command_during_expansion() {
    check(
        "x=$(trap 'echo I:$BASH_COMMAND' DEBUG; echo inner); echo \"x=$x\"",
        "x=I:echo inner\ninner\n",
    );
    check(
        "echo \"<$BASH_COMMAND>\"; true; echo \"<$BASH_COMMAND>\"",
        "<echo \"<$BASH_COMMAND>\">\n<echo \"<$BASH_COMMAND>\">\n",
    );
}

#[test]
fn plain_bash_command_is_not_confused_with_bash_argv0_or_source() {
    let (out, _, rc) = run_full("echo \"$BASH_ARGV0|$BASH_SOURCE|$BASH_COMMAND\"");
    assert_eq!(rc, 0);
    let (argv0, rest) = out.trim_end().split_once('|').unwrap();
    let (source, command) = rest.split_once('|').unwrap();
    assert_eq!(source, argv0);
    assert_eq!(command, "echo \"$BASH_ARGV0|$BASH_SOURCE|$BASH_COMMAND\"");
}
