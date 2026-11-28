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
fn declare_array_declaration() {
    check("declare -a a=(x y); echo ${a[1]}", "y\n");
    check("declare -A m; m[k]=v; echo ${m[k]}", "v\n");
}

#[test]
fn declare_integer_attribute_on_assignment() {
    check("declare -i x=5; x=\"2+3\"; echo $x", "5\n");
}

#[test]
fn export_n_unexports() {
    check("export FOO=bar; export -n FOO; printenv FOO | wc -l", "0\n");
}

#[test]
fn break_and_continue_multiple_levels() {
    check(
        "for i in 1 2 3; do for j in 1 2; do echo $i$j; break 2; done; done",
        "11\n",
    );
    check(
        "for i in 1 2; do for j in 1 2 3; do if [ $j = 2 ]; then continue 2; fi; echo $i$j; done; done",
        "11\n21\n",
    );
}

#[test]
fn source_passes_arguments() {
    let script = "d=$(mktemp -d); echo 'echo $1' > $d/s; . $d/s hello; rm -rf $d";
    check(script, "hello\n");
}

#[test]
fn command_v_verbose() {
    check("command -V echo", "echo is a shell builtin\n");
}

#[test]
fn set_o_lists_options() {
    let o = run("set -o | grep pipefail");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "pipefail       \toff\n");
}

#[test]
fn arithmetic_with_command_substitution() {
    check("f() { echo 5; }; echo $((3 * $(f)))", "15\n");
    check(
        "f() { [ $1 -le 1 ] && echo 1 || echo $(($1 * $(f $(($1-1)) ))); }; f 4",
        "24\n",
    );
}

#[test]
fn readonly_assignment_reports_failure() {
    let o = run("declare -r x=5; x=6 2>/dev/null; echo alive");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn declare_p_missing_variable() {
    let o = run("declare -p nosuchvar 2>/dev/null; echo $?");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "1\n");
}

#[test]
fn hash_lists_hashed_commands() {
    let o = run("hash ls 2>/dev/null; hash 2>/dev/null | wc -l");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "2\n");
    check("hash -r; hash 2>/dev/null | wc -l", "1\n");
}

#[test]
fn debug_and_return_traps() {
    check("set -T; trap 'echo D' DEBUG; echo hi", "D\nhi\n");
    check(
        "f() { trap 'echo R' RETURN; echo in; }; f; echo after",
        "in\nR\nafter\n",
    );
}
