use std::fs;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("failed to run sfsh")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn check(script: &str, expected: &str) {
    let output = run(script);
    assert!(
        output.status.success(),
        "script failed: {script}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), expected, "script: {script}");
}

#[test]
fn negative_string_offsets() {
    check("v=abcdef; echo ${v:1:3} ${v: -2}", "bcd ef\n");
}

#[test]
fn indirect_expansion_and_prefix_names() {
    check("target=hello; ref=target; echo ${!ref}", "hello\n");
    check("FOO=1 FOOBAR=2; echo ${!FOO*}", "FOO FOOBAR\n");
}

#[test]
fn character_brace_ranges() {
    check("echo {a..c}", "a b c\n");
}

#[test]
fn array_and_scalar_append() {
    check("a=(x); a+=(y z); echo ${a[@]}", "x y z\n");
    check("x=a; x+=b; echo $x", "ab\n");
}

#[test]
fn printf_v_assigns_instead_of_printing() {
    check("printf -v v '%s-%s' a b; echo \"$v\"", "a-b\n");
}

#[test]
fn mapfile_and_readarray() {
    check(
        "printf 'a\\nb\\n' | { mapfile -t m; echo ${#m[@]}:${m[1]}; }",
        "2:b\n",
    );
    check(
        "printf 'a\\nb\\n' | { readarray -t m; echo ${#m[@]}:${m[1]}; }",
        "2:b\n",
    );
}

#[test]
fn read_a_splits_into_an_array() {
    check("printf 'a b\\n' | { read -r -a a; echo ${a[1]}; }", "b\n");
}

#[test]
fn c_style_for_loop() {
    check("for ((i=0;i<3;i++)); do printf %s $i; done; echo", "012\n");
}

#[test]
fn parameter_quote_transform() {
    check("v=abc; echo ${v@Q}", "'abc'\n");
}

#[test]
fn shopt_is_stateful() {
    check("shopt -s nullglob; shopt -p nullglob", "shopt -s nullglob\n");
    check("shopt -s nocasematch; [[ A == a ]] && echo ok", "ok\n");
    check("shopt -s extglob; [[ abc == @(abc|def) ]] && echo ok", "ok\n");
}

#[test]
fn declare_attributes_are_reported() {
    check("declare -i x=5; declare -p x", "declare -i x=\"5\"\n");
    check("declare -n r=v; v=hi; echo $r", "hi\n");
}

#[test]
fn err_trap_runs_for_failed_commands() {
    check(
        "set -E; trap 'echo err' ERR; false; echo end",
        "err\nend\n",
    );
}

#[test]
fn type_a_reports_builtin_and_path() {
    let output = run("type -a echo");
    let text = stdout(&output);
    assert!(text.contains("echo is a shell builtin"), "{text}");
    assert!(text.contains("echo is /"), "{text}");
}

#[test]
fn error_default_exits_127() {
    let output = run("unset v; echo ${v:?boom}");
    assert_eq!(output.status.code(), Some(127));
    assert!(String::from_utf8_lossy(&output.stderr).contains("boom"));
}

#[test]
fn set_e_suppressed_in_function_in_condition() {
    check(
        "set -e; f() { false; echo no; }; f || true; echo alive",
        "no\nalive\n",
    );
}

#[test]
fn substring_negative_length() {
    check("v=abcdef; echo ${v:2:-2}", "cd\n");
    check("v=abcdef; echo ${v: -3:-1}", "de\n");
    let output = run("a=(a b c d); echo ${a[@]:1:-1}");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("substring expression < 0"));
}

#[test]
fn local_array_assignment() {
    check("f() { local -a a=(x y); echo ${a[1]}; }; f", "y\n");
}

#[test]
fn login_shell_sources_profile() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let home = std::env::temp_dir().join(format!("sfsh-login-{unique}"));
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join(".bash_profile"), "echo login-profile\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-lc")
        .arg("echo command")
        .env("HOME", &home)
        .output()
        .expect("failed to run sfsh login shell");

    fs::remove_dir_all(&home).ok();
    assert!(output.status.success());
    assert_eq!(stdout(&output), "login-profile\ncommand\n");
}
