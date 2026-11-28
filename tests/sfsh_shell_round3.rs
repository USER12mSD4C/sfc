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
fn printf_extended_conversions() {
    check("printf '%b\\n' 'a\\tb'", "a\tb\n");
    check("printf '%q\\n' 'a b'", "a\\ b\n");
    check("printf '%*s|\\n' 5 x", "    x|\n");
}

#[test]
fn read_options() {
    check("printf 'a:b' | { read -d : x; echo $x; }", "a\n");
    check("printf 'abcdef' | { read -N 3 x; echo $x; }", "abc\n");
    check("printf 'abc\\n' | { read -s x; echo $x; }", "abc\n");
    check("printf 'a b c\\n' | { read -a arr; echo ${arr[1]}; }", "b\n");
}

#[test]
fn parameter_transform_case() {
    check("v=abc; echo ${v@U}", "ABC\n");
    check("v=ABC; echo ${v@L}", "abc\n");
}

#[test]
fn quoted_array_star_uses_ifs() {
    check("a=(x y); IFS=:; echo \"${a[*]}\"", "x:y\n");
}

#[test]
fn arithmetic_variable_indirection() {
    check("x=y; y=5; echo $((x)) $((${x}))", "5 5\n");
}

#[test]
fn regex_match_and_captures() {
    check("[[ abc123 =~ ^[a-z]+[0-9]+$ ]] && echo yes", "yes\n");
    check(
        "[[ abc123 =~ ^([a-z]+)([0-9]+)$ ]] && echo \"${BASH_REMATCH[1]}-${BASH_REMATCH[2]}\"",
        "abc-123\n",
    );
}

#[test]
fn select_loop_reads_choice() {
    check("select x in a b; do echo $x; break; done <<< '1'", "a\n");
}

#[test]
fn globstar_recursive_expansion() {
    let script = "d=$(mktemp -d); mkdir -p $d/a/b; touch $d/a/b/f; shopt -s globstar; echo $d/**/f | wc -l; rm -rf $d";
    check(script, "1\n");
}

#[test]
fn caller_reports_function_frame() {
    check("f() { caller; }; f", "1 NULL\n");
}

#[test]
fn ulimit_reports_open_files() {
    let o = run("ulimit -n 2>/dev/null | wc -l");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "1\n");
}
