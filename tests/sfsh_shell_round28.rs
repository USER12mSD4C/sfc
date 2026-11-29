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
fn printf_v_invalid_target_reports_error_and_status_two() {
    for target in ["1bad", "-x", "", "a-b", "a b", "a[]"] {
        let script = format!("printf -v '{target}' x; echo rc=$?");
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, "rc=2\n", "{script}");
        assert!(
            err.contains("not a valid identifier"),
            "{script}: {err:?}"
        );
    }
    let (out, err, rc) = run("printf -v 1bad x");
    assert_eq!(rc, 2);
    assert_eq!(out, "");
    assert!(err.contains("`1bad': not a valid identifier"), "{err:?}");
}

#[test]
fn printf_v_readonly_target_returns_one() {
    let (out, err, rc) = run(r#"readonly r=old; printf -v r new; echo "<$r> rc=$?""#);
    assert_eq!(rc, 0);
    assert_eq!(out, "<old> rc=1\n");
    assert!(err.contains("r: readonly variable"), "{err:?}");

    let (out, err, rc) = run(
        r#"readonly x=old; declare -n r=x; printf -v r new; echo "<$x> rc=$?""#,
    );
    assert_eq!(rc, 0);
    assert_eq!(out, "<old> rc=1\n");
    assert!(err.contains("x: readonly variable"), "{err:?}");
}

#[test]
fn printf_v_assigns_array_slots_and_nameref_targets() {
    let cases = [
        (r#"printf -v "a[0]" %s hi; echo "<${a[0]}>""#, "<hi>\n"),
        (r#"printf -v "a[2]" %s hi; echo "<${a[2]}>""#, "<hi>\n"),
        (
            r#"declare -A a; printf -v "a[k]" %s hi; echo "<${a[k]}>""#,
            "<hi>\n",
        ),
        (r#"declare -n r=x; printf -v r hi; echo "<$x>""#, "<hi>\n"),
        (r#"printf -v x "%s-%s" a b; echo "<$x>""#, "<a-b>\n"),
    ];
    for (script, expected) in cases {
        let (out, _, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn assignment_only_command_adopts_command_substitution_status() {
    let cases = [
        (r#"x=$(false); echo rc=$?"#, "rc=1\n"),
        (r#"x=$(exit 7); echo rc=$?"#, "rc=7\n"),
        (r#"x=$( (exit 3) ); echo rc=$?"#, "rc=3\n"),
        (r#"x=`false`; echo rc=$?"#, "rc=1\n"),
        (r#"x=$(false) y=$(true); echo rc=$?"#, "rc=0\n"),
        (r#"x=$(true) y=$(false); echo rc=$?"#, "rc=1\n"),
        (r#"x=$(false); y=1; echo rc=$?"#, "rc=0\n"),
        (r#"x=$(echo "$(false)"); echo rc=$?"#, "rc=0\n"),
        (r#"x=$(( $(exit 5) )); echo rc=$?"#, "rc=5\n"),
        (r#"echo $(false); echo rc=$?"#, "\nrc=0\n"),
    ];
    for (script, expected) in cases {
        let (out, _, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, expected, "{script}");
    }
    let (out, _, rc) = run("x=$(false)");
    assert_eq!(rc, 1);
    assert_eq!(out, "");
}

#[test]
fn assignment_status_drives_and_or_and_if() {
    let (out, _, rc) = run(r#"x=$(false) && echo yes || echo no"#);
    assert_eq!(rc, 0);
    assert_eq!(out, "no\n");

    let (out, _, rc) = run(r#"if x=$(false); then echo yes; else echo no; fi"#);
    assert_eq!(rc, 0);
    assert_eq!(out, "no\n");

    let (out, _, rc) = run(r#"if x=$(true); then echo yes; else echo no; fi"#);
    assert_eq!(rc, 0);
    assert_eq!(out, "yes\n");
}

#[test]
fn unset_through_nameref_removes_target_not_nameref() {
    let (out, err, rc) = run(
        r#"x=hi; declare -n r=x; unset r; echo "x=${x-U} r=${r-U}"; declare -p x; declare -p r"#,
    );
    assert_eq!(rc, 0);
    assert_eq!(out, "x=U r=U\ndeclare -n r=\"x\"\n");
    assert!(err.contains("declare: x: not found"), "{err:?}");

    let (out, _, rc) = run(r#"x=hi; declare -n r=x; unset r; r=bye; echo "<$x> <$r>""#);
    assert_eq!(rc, 0);
    assert_eq!(out, "<bye> <bye>\n");
}

#[test]
fn unset_through_nameref_array_targets() {
    let cases = [
        (
            r#"declare -A a=([k]=v); declare -n r="a[k]"; unset r; echo "k=${a[k]-U}""#,
            "k=U\n",
        ),
        (
            r#"a=(p q); declare -n r="a[1]"; unset r; echo "a1=${a[1]-U} n=${#a[@]}""#,
            "a1=U n=1\n",
        ),
        (
            r#"declare -A a=([k]=v); declare -n r=a; unset "r[k]"; echo "k=${a[k]-U}""#,
            "k=U\n",
        ),
    ];
    for (script, expected) in cases {
        let (out, _, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn unset_nameref_chain_and_readonly_target() {
    let (out, _, rc) = run(
        r#"x=hi; declare -n r=x; declare -n s=r; unset s; echo "x=${x-U} r=${r-U} s=${s-U}""#,
    );
    assert_eq!(rc, 0);
    assert_eq!(out, "x=U r=U s=U\n");

    let (out, err, rc) = run(r#"readonly x=hi; declare -n r=x; unset r; echo "<$x> rc=$?""#);
    assert_eq!(rc, 0);
    assert_eq!(out, "<hi> rc=1\n");
    assert!(
        err.contains("unset: x: cannot unset: readonly variable"),
        "{err:?}"
    );
}

#[test]
fn unset_multiple_targets_follows_namerefs() {
    let (out, _, rc) = run(
        r#"x=hi; y=there; declare -n r=x; unset r y; echo "x=${x-U} y=${y-U}""#,
    );
    assert_eq!(rc, 0);
    assert_eq!(out, "x=U y=U\n");
}

#[test]
fn unset_n_flag_removes_only_the_nameref() {
    let (out, err, rc) = run(r#"x=hi; declare -n r=x; unset -n r; echo "x=$x"; declare -p r"#);
    assert_eq!(rc, 1);
    assert_eq!(out, "x=hi\n");
    assert!(err.contains("declare: r: not found"), "{err:?}");
}
