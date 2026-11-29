use std::process::{Command, Stdio};

fn run(script: &str) -> String {
    let (out, _, _) = run_full(script);
    out
}

fn run_full(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn test_r_reports_nameref_attribute() {
    assert_eq!(run("declare -n r=v; v=1; [ -R r ]; echo $?"), "0\n");
    assert_eq!(run("v=1; [ -R v ]; echo $?"), "1\n");
    assert_eq!(run("declare -n r=v; unset v; [ -R r ]; echo $?"), "0\n");
    assert_eq!(run("[ -R nope ]; echo $?"), "1\n");
    assert_eq!(run("v=1; [[ -R v ]]; echo $?"), "1\n");
    assert_eq!(run("declare -n r=v; v=1; [[ -R r ]]; echo $?"), "0\n");
}

#[test]
fn test_v_checks_addressed_array_elements() {
    assert_eq!(run("a=(x y); [ -v a[5] ]; echo $?"), "1\n");
    assert_eq!(
        run(r#"a=(x y); unset "a[0]"; [ -v a[0] ]; echo $?; [ -v a[1] ]; echo $?"#),
        "1\n0\n"
    );
    assert_eq!(
        run(r#"a=(x y z); unset "a[1]"; [ -v a[0] ]; echo $?; [ -v a[1] ]; echo $?; [ -v a[2] ]; echo $?"#),
        "0\n1\n0\n"
    );
    assert_eq!(
        run("declare -A m; m[k]=v; [ -v m[k] ]; echo $?; [ -v m[no] ]; echo $?"),
        "0\n1\n"
    );
    assert_eq!(run(r#"a=(x y z); [ -v "a[1+1]" ]; echo $?"#), "0\n");
    assert_eq!(
        run("declare -n r=a; a=(x y); [ -v r[1] ]; echo $?; [ -v r[9] ]; echo $?"),
        "0\n1\n"
    );
    assert_eq!(run("v=; [ -v v ]; echo $?; unset v; [ -v v ]; echo $?"), "0\n1\n");
    assert_eq!(run("a=(x y); [ -v a ]; echo $?; [[ -v a ]]; echo $?"), "0\n0\n");
    assert_eq!(
        run(r#"a=(x y); unset "a[0]"; [ -v a ]; echo $?; [[ -v a ]]; echo $?"#),
        "1\n1\n"
    );
    assert_eq!(run("a[1]=y; [ -v a ]; echo $?"), "1\n");
    assert_eq!(run(r#"a=(x y); [ -v "a[@]" ]; echo $?; [[ -v "a[*]" ]]; echo $?"#), "0\n0\n");
    assert_eq!(
        run(r#"declare -A m; [ -v "m[@]" ]; echo $?; m[k]=v; [ -v "m[@]" ]; echo $?"#),
        "1\n1\n"
    );
}

#[test]
fn test_o_reports_false_for_invalid_option_names() {
    assert_eq!(run("[ -o bogus ]; echo $?"), "1\n");
    assert_eq!(run(r#"[ -o "" ]; echo $?"#), "1\n");
    assert_eq!(run("[ -o e ]; echo $?"), "1\n");
    assert_eq!(run("set -u; [ -o nounset ]; echo $?"), "0\n");
    assert_eq!(run("[[ -o nounset ]]; echo $?"), "1\n");
    assert_eq!(run("set -f; [ -o noglob ]; echo $?"), "0\n");
}

#[test]
fn grouping_precedence_and_arity_errors_match_bash() {
    assert_eq!(run(r#"[ \( a = a -o b = c \) -a c = c ]; echo $?"#), "0\n");
    assert_eq!(run(r#"[ ! \( a = b -o c = c \) ]; echo $?"#), "1\n");
    assert_eq!(run("[ ! a = b -o c = c ]; echo $?"), "0\n");
    assert_eq!(
        run(r#"[ \( a = a -a b = b \) -o \( c = d -a e = e \) ]; echo $?"#),
        "0\n"
    );
    assert_eq!(run("test a = a -a b = b && echo yes"), "yes\n");
    assert_eq!(run("test a = b -o b = b && echo yes"), "yes\n");

    let (out, err, rc) = run_full("[ a = a -o ]; echo rc=$?");
    assert_eq!(out, "rc=2\n");
    assert_eq!(err, "[: argument expected\n");
    assert_eq!(rc, 0);

    let (out, err, rc) = run_full("[ a = a -a b = b -a ]; echo rc=$?");
    assert_eq!(out, "rc=2\n");
    assert_eq!(err, "[: argument expected\n");
    assert_eq!(rc, 0);

    let (out, err, rc) = run_full(r#"[ \( a = a ]; echo rc=$?"#);
    assert_eq!(out, "rc=2\n");
    assert_eq!(err, "[: `)' expected, found ]\n");
    assert_eq!(rc, 0);
}

#[test]
fn numeric_comparisons_use_bash_arithmetic_in_double_brackets() {
    assert_eq!(run("[[ 0x10 -eq 16 ]]; echo $?"), "0\n");
    assert_eq!(run("[[ 010 -eq 8 ]]; echo $?"), "0\n");
    assert_eq!(run("[[ 64#10 -eq 64 ]]; echo $?"), "0\n");
    assert_eq!(run("[[ 0x10 -gt 15 ]]; echo $?"), "0\n");
    assert_eq!(run("v=0x10; [[ $v -eq 16 ]]; echo $?"), "0\n");
    assert_eq!(run("v=16; [[ v -eq 0x10 ]]; echo $?"), "0\n");
    assert_eq!(run("[[ abc -eq 0 ]]; echo $?"), "0\n");

    let (out, err, rc) = run_full("[[ 08 -eq 8 ]]; echo rc=$?");
    assert_eq!(out, "rc=1\n");
    assert_eq!(err, "[[: 08: value too great for base (error token is \"08\")\n");
    assert_eq!(rc, 0);

    // `[` stays decimal-only but diagnoses invalid operands.
    assert_eq!(run("[ 010 -eq 8 ]; echo $?"), "1\n");
    let (out, err, rc) = run_full("[ 0x10 -eq 16 ]; echo rc=$?");
    assert_eq!(out, "rc=2\n");
    assert_eq!(err, "[: 0x10: integer expected\n");
    assert_eq!(rc, 0);
}

#[test]
fn double_bracket_patterns_mix_quoted_literals_and_unquoted_globs() {
    assert_eq!(run(r#"[[ abc == "a"* ]]; echo $?"#), "0\n");
    assert_eq!(run(r#"[[ abc == a"b"* ]]; echo $?"#), "0\n");
    assert_eq!(run(r#"[[ abc == a"*" ]]; echo $?"#), "1\n");
    assert_eq!(run(r#"[[ "a*c" == a\*c ]]; echo $?"#), "0\n");
    assert_eq!(run(r#"[[ "a?c" == a\?c ]]; echo $?"#), "0\n");
    assert_eq!(run(r#"[[ abc != "a"* ]]; echo $?"#), "1\n");
    assert_eq!(
        run(r#"shopt -s nocasematch; [[ ABC == "a"* ]]; echo $?"#),
        "0\n"
    );
    assert_eq!(run(r#"p="*"; [[ abc == a"$p" ]]; echo $?"#), "1\n");
}
