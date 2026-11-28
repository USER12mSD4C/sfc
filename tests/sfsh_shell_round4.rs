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
fn function_keyword_and_scoping() {
    check("function f { echo hi; }; f", "hi\n");
    check("x=out; f() { local x=in; echo $x; }; f; echo $x", "in\nout\n");
    check("f() { return 7; }; f; echo $?", "7\n");
}

#[test]
fn test_binary_and_or() {
    check("test a = a -a b = b && echo yes", "yes\n");
    check("test a = b -o b = b && echo yes", "yes\n");
}

#[test]
fn case_posix_character_class() {
    check("case 5 in [[:digit:]]) echo hit;; esac", "hit\n");
}

#[test]
fn array_indices_and_associative_arrays() {
    check("a=(a b c); echo ${!a[@]}", "0 1 2\n");
    check("declare -A m=([x]=1 [y]=2); echo ${m[x]} ${m[y]}", "1 2\n");
    check("declare -A m=([x]=1); m[y]=2; echo ${!m[@]}", "x y\n");
}

#[test]
fn heredoc_and_herestring() {
    check("v=hi; cat <<EOF\n$v\nEOF\n", "hi\n");
    check("v=hi; cat <<\"EOF\"\n$v\nEOF\n", "$v\n");
    check("cat <<< \"hello\"", "hello\n");
}

#[test]
fn process_and_nested_substitution() {
    check("diff <(echo a) <(echo a) >/dev/null && echo same", "same\n");
    check("echo $(echo $(echo deep))", "deep\n");
}

#[test]
fn positional_parameters() {
    check("set -- a b c; echo $# $1 $3; shift; echo $# $1", "3 a c\n2 b\n");
    check("set -- a b c; printf '<%s>\\n' \"$@\"", "<a>\n<b>\n<c>\n");
}

#[test]
fn parameter_expansion_defaults_and_slices() {
    check("unset v; echo ${v:-d}", "d\n");
    check("unset v; echo ${v:=d} $v", "d d\n");
    check("v=x; echo ${v:+y}", "y\n");
    check("v=abcdef; echo ${v:1:3} ${#v}", "bcd 6\n");
}

#[test]
fn printf_numeric_formats() {
    check("printf '%x %X %o\\n' 255 255 8", "ff FF 10\n");
    check("printf '%.2f\\n' 3.14159", "3.14\n");
}
