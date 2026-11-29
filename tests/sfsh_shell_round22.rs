use std::process::Command;

fn run(script: &str, envs: &[(&str, &str)]) -> (String, String, i32) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sfsh"));
    cmd.args(["-c", script]);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn printf_scientific_formats() {
    assert_eq!(run(r#"printf "%.3e\n" 1234.5"#, &[]).0, "1.234e+03\n");
    assert_eq!(run(r#"printf "%.2E\n" 0.00123"#, &[]).0, "1.23E-03\n");
    assert_eq!(run(r#"printf "%g\n" 1234567"#, &[]).0, "1.23457e+06\n");
}

#[test]
fn nounset_in_arithmetic() {
    let (_, err, rc) = run("set -u; echo $((X+1))", &[]);
    assert_eq!(rc, 127);
    assert!(err.contains("X: unbound variable"), "got {:?}", err);
    assert_eq!(run("echo $((X+1))", &[]).0, "1\n");
}

#[test]
fn nonwhitespace_ifs_keeps_empty_fields() {
    let (out, _, _) = run(r#"IFS=:; x="a::b"; printf "[%s]" $x; echo"#, &[]);
    assert_eq!(out, "[a][][b]\n");
    let (out, _, _) = run(r#"x="a  b"; printf "[%s]" $x; echo"#, &[]);
    assert_eq!(out, "[a][b]\n");
}
