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
fn special_variables_are_set() {
    let (out, _, _) = run("echo $((PPID>0)) $((EUID>=0)) ${HOSTNAME:+set} ${BASHOPTS:+set} ${SHELLOPTS:+set}");
    assert_eq!(out, "1 1 set set set\n");
    assert_eq!(run("echo ${BASH_VERSINFO[0]} ${#BASH_VERSINFO[@]}").0, "5 6\n");
    assert_eq!(run("f(){ echo ${BASH_SOURCE[0]:+set}; }; f").0, "set\n");
}

#[test]
fn pattern_case_modification() {
    assert_eq!(run("x=ABCABC; echo ${x,,A}").0, "aBCaBC\n");
    assert_eq!(run("x=ABCABC; echo ${x,,B}").0, "AbCAbC\n");
    assert_eq!(run("x=abcabc; echo ${x^^a}").0, "AbcAbc\n");
    assert_eq!(run("x=ABCABC; echo ${x,A}").0, "aBCABC\n");
    assert_eq!(run("x=abc; echo ${x^^}").0, "ABC\n");
}

#[test]
fn nameref_indirect_expansion() {
    assert_eq!(run("declare -n r=x; x=hi; echo \"$r\"; echo \"${!r}\"").0, "hi\nx\n");
    assert_eq!(run("x=y; y=hi; echo \"${!x}\"").0, "hi\n");
}

#[test]
fn time_keyword_output() {
    let (out, err, _) = run("time echo hi 2>&1 | tail -1");
    assert!(out.contains("hi"), "got {:?}", out);
    assert!(err.contains("real\t0m"), "got {:?}", err);
}
