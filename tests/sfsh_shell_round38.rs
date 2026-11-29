use std::process::Command;

fn run(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn assert_script(script: &str, expected: &str) {
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{script}: {err:?}");
    assert_eq!(err, "", "{script}");
    assert_eq!(out, expected, "{script}");
}

#[test]
fn arithmetic_variable_values_use_bash_bases() {
    for (script, expected) in [
        ("v=010; echo $((v))", "8\n"),
        ("v=010; echo $((v+1))", "9\n"),
        ("v=010; echo $((v*2))", "16\n"),
        ("v=0010; echo $((v))", "8\n"),
        ("v=017; echo $((v+1))", "16\n"),
        ("v=0x10; echo $((v))", "16\n"),
        ("v=0X1f; echo $((v+1))", "32\n"),
        ("v=0xff; echo $((v*2))", "510\n"),
        ("v=2#101; echo $((v))", "5\n"),
        ("v=8#11; echo $((v))", "9\n"),
        ("v=36#z; echo $((v))", "35\n"),
        ("v=-0x10; echo $((v))", "-16\n"),
        ("v=-2#101; echo $((v))", "-5\n"),
    ] {
        assert_script(script, expected);
    }
}

#[test]
fn arithmetic_variable_values_evaluate_expressions() {
    for (script, expected) in [
        ("v=1+2; echo $((v))", "3\n"),
        ("v=\"(1+2)*3\"; echo $((v))", "9\n"),
        ("v=\"1<<3\"; echo $((v))", "8\n"),
        ("v=\"w+1\"; w=7; echo $((v))", "8\n"),
        ("v=x; x=y; y=6; echo $((v+1))", "7\n"),
        ("v=\"  7  \"; echo $((v+1))", "8\n"),
    ] {
        assert_script(script, expected);
    }
}

#[test]
fn arithmetic_variable_reparse_reaches_let_cond_and_loops() {
    for (script, expected) in [
        ("v=010; let \"x=v\"; echo $x", "8\n"),
        ("v=0x20; let \"x=v+1\"; echo $x", "33\n"),
        ("v=2#110; let \"x=v\"; echo $x", "6\n"),
        (
            "v=010; if (( v == 8 )); then echo yes; else echo no; fi",
            "yes\n",
        ),
        (
            "v=0x10; if (( v == 16 )); then echo yes; else echo no; fi",
            "yes\n",
        ),
        ("v=010; for ((i=v; i<9; i++)); do echo $i; done", "8\n"),
        ("v=010; echo $((v++)); echo $v", "8\n9\n"),
        ("v=010; echo $((v+=1)); echo $v", "9\n9\n"),
    ] {
        assert_script(script, expected);
    }
}

#[test]
fn arithmetic_variable_reparse_in_array_subscripts() {
    for (script, expected) in [
        (
            "v=011; a=(a b c d e f g h i j k l); echo ${a[v]}",
            "j\n",
        ),
        ("v=0x2; a=(a b c d); echo ${a[v]}", "c\n"),
        (
            "a=(010 0x10 2#11); echo $((a[0])) $((a[1])) $((a[2]))",
            "8 16 3\n",
        ),
    ] {
        assert_script(script, expected);
    }
}

#[test]
fn arithmetic_variable_decimal_and_empty_values_unchanged() {
    for (script, expected) in [
        ("v=42; echo $((v))", "42\n"),
        ("v=07; echo $((v))", "7\n"),
        ("v=w; w=7; echo $((v))", "7\n"),
        ("v=-5; echo $((v))", "-5\n"),
        ("v=; echo $((v+1))", "1\n"),
        ("echo $((0x10))", "16\n"),
    ] {
        assert_script(script, expected);
    }
}

#[test]
fn arithmetic_variable_value_errors_abort_expansion() {
    for script in [
        "v=08; echo $((v)); echo after=$?",
        "v=0x; echo $((v)); echo after=$?",
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 1, "{script}: {err:?}");
        assert_eq!(out, "", "{script}: {err:?}");
    }
}

#[test]
fn arithmetic_variable_recursion_is_bounded() {
    for script in [
        "v=v; echo $((v)); echo after=$?",
        "a=b; b=a; echo $((a)); echo after=$?",
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 1, "{script}: {err:?}");
        assert_eq!(out, "", "{script}: {err:?}");
    }
}
