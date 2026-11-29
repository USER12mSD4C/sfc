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
fn indirect_expansion_with_operators() {
    let cases = [
        ("echo ${!y:1}", "bc\n"),
        ("echo ${!y:1:1}", "b\n"),
        ("echo ${!y#a}", "bc\n"),
        ("echo ${!y%c}", "ab\n"),
        ("echo ${!y/b/X}", "aXc\n"),
        ("echo ${!y//b/X}", "aXc\n"),
        ("echo ${!y^^}", "ABC\n"),
        ("echo ${!y,,}", "abc\n"),
        ("echo ${!y:-d}", "abc\n"),
        ("echo ${!y:+set}", "set\n"),
    ];
    for (expr, expected) in cases {
        let script = format!("x=abc; y=x; {}", expr);
        let (out, _, rc) = run(&script);
        assert_eq!(rc, 0, "{}", script);
        assert_eq!(out, expected, "{}", script);
    }
}

#[test]
fn indirect_expansion_keeps_plain_nameref_semantics() {
    let (out, _, rc) = run("x=abc; y=x; z=y; echo ${!z:1}");
    assert_eq!(rc, 0);
    assert_eq!(out, "\n");
    let (out, _, rc) = run("declare -n r=y; x=abc; y=x; echo ${!r:0}");
    assert_eq!(rc, 0);
    assert_eq!(out, "y\n");
    let (out, _, rc) = run("x=abc; y=x; echo ${!y@A}");
    assert_eq!(rc, 0);
    assert_eq!(out, "x='abc'\n");
}

#[test]
fn indirect_expansion_default_on_unset_target() {
    let (out, _, rc) = run("unset x; y=x; echo ${!y:-d}");
    assert_eq!(rc, 0);
    assert_eq!(out, "d\n");
}

#[test]
fn length_of_indirect_is_bad_substitution() {
    let (out, err, rc) = run("x=abc; y=x; echo ${#!y}");
    assert_eq!(out, "");
    assert_eq!(rc, 1);
    assert!(err.contains("bad substitution"), "got {:?}", err);
}
