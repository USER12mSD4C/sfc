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
fn shift_rejects_non_numeric_and_overflow_counts() {
    for (arg, status) in [
        ("xyz", "rc=2 2|a b"),
        ("\"\"", "rc=2 2|a b"),
        ("1x", "rc=2 2|a b"),
        ("999999999999999999999", "rc=2 2|a b"),
    ] {
        let (out, err, rc) = run_full(&format!(
            "set -- a b; shift {arg}; echo \"rc=$? $#|$*\""
        ));
        assert_eq!(out, format!("{status}\n"), "arg={arg}");
        assert_eq!(rc, 0, "arg={arg}");
        assert!(
            err.ends_with("numeric argument required\n"),
            "unexpected stderr for {arg}: {err}"
        );
    }
}

#[test]
fn shift_rejects_negative_count_but_accepts_minus_zero() {
    let (out, err, rc) = run_full("set -- a b; shift -1; echo \"rc=$? $#|$*\"");
    assert_eq!(out, "rc=1 2|a b\n");
    assert!(err.ends_with("shift: -1: shift count out of range\n"));
    assert_eq!(rc, 0);

    assert_eq!(
        run("set -- a b; shift -0; echo \"rc=$? $#|$*\""),
        "rc=0 2|a b\n"
    );
}

#[test]
fn shift_too_large_count_fails_silently() {
    let (out, err, rc) = run_full("set -- a b; shift 3; echo \"rc=$? $#|$*\"");
    assert_eq!(out, "rc=1 2|a b\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);

    let (out, err, rc) = run_full("shift; echo \"rc=$? $#|$*\"");
    assert_eq!(out, "rc=1 0|\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);
}

#[test]
fn shift_too_many_arguments_aborts_the_script() {
    let (out, err, rc) = run_full("set -- a b; shift 1 2; echo \"rc=$? $#|$*\"");
    assert_eq!(out, "");
    assert!(err.ends_with("shift: too many arguments\n"));
    assert_eq!(rc, 1);
}

#[test]
fn local_without_assignment_is_unset_and_hides_outer_value() {
    assert_eq!(
        run(r#"x=global; f(){ local x; echo "<${x-unset}>"; }; f; echo "$x""#),
        "<unset>\nglobal\n"
    );
}

#[test]
fn unset_local_shadow_keeps_outer_value_hidden_until_frame_returns() {
    assert_eq!(
        run(r#"x=global; f(){ local x=local; unset x; echo "<${x-unset}>"; }; f; echo "$x""#),
        "<unset>\nglobal\n"
    );
    assert_eq!(
        run(r#"x=global; f(){ local x=local; unset x; }; f; echo "<${x-unset}>""#),
        "<global>\n"
    );
}

#[test]
fn local_export_and_readonly_attributes_reach_declare_p() {
    assert_eq!(
        run(r#"f(){ local -x x=1; declare -p x; }; f"#),
        "declare -x x=\"1\"\n"
    );
    assert_eq!(
        run(r#"f(){ local -r x=1; local -p x; }; f"#),
        "declare -r x=\"1\"\n"
    );
}

#[test]
fn local_readonly_rejects_reassignment_and_unset() {
    let (out, err, rc) = run_full(r#"f(){ local -r x=1; x=2; echo "rc=$? $x"; }; f"#);
    assert_eq!(out, "");
    assert!(err.contains("x: readonly variable"));
    assert_eq!(rc, 1);

    let (out, err, rc) =
        run_full(r#"f(){ local -r x=1; unset x; echo "rc=$? <${x-unset}>"; }; f"#);
    assert_eq!(out, "rc=1 <1>\n");
    assert!(err.contains("cannot unset: readonly variable"));
    assert_eq!(rc, 0);
}

#[test]
fn local_invalid_option_is_fatal_with_usage() {
    let (out, err, rc) = run_full("f(){ local -z x; echo rc=$?; }; f");
    assert_eq!(out, "rc=2\n");
    assert!(err.contains("local: -z: invalid option"));
    assert!(err.contains("local: usage: local [option] name[=value] ..."));
    assert_eq!(rc, 0);
}

#[test]
fn local_plus_x_removes_export_without_losing_value() {
    assert_eq!(
        run(r#"f(){ local -x x=1; local +x x; declare -p x; }; f"#),
        "declare -- x=\"1\"\n"
    );
}

#[test]
fn unset_array_removes_whole_array() {
    assert_eq!(
        run(r#"arr=(a b); unset arr; echo "<${arr[@]-unset}>|$?""#),
        "<unset>|0\n"
    );
}

#[test]
fn unset_nameref_on_plain_variable_is_silent_success() {
    let (out, err, rc) = run_full(r#"x=1; unset -n x; echo "rc=$? <$x>""#);
    assert_eq!(out, "rc=0 <1>\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);
}

#[test]
fn unset_nameref_subscript_does_not_remove_target_element() {
    let (out, err, rc) = run_full(
        r#"declare -a arr=(a b); declare -n ref=arr; unset -n "ref[0]"; echo "rc=$? <${ref[0]}>""#,
    );
    assert_eq!(out, "rc=0 <a>\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);
}

#[test]
fn unset_rejects_mixed_function_and_variable_flags() {
    let (out, err, rc) = run_full(
        r#"f(){ :; }; x=1; unset -fv f x; echo "<${x-unset}>"; declare -F f; echo rc=$?"#,
    );
    assert_eq!(out, "<1>\nf\nrc=0\n");
    assert!(err.contains("cannot simultaneously unset a function and a variable"));
    assert_eq!(rc, 0);
}

#[test]
fn unset_invalid_option_uses_bash_usage_text() {
    let (out, err, rc) = run_full("unset -z x; echo rc=$?");
    assert_eq!(out, "rc=2\n");
    assert!(err.contains("unset: -z: invalid option"));
    assert!(err.contains("unset: usage: unset [-f] [-v] [-n] [name ...]"));
    assert_eq!(rc, 0);
}

#[test]
fn declare_f_with_explicit_missing_name_is_silent() {
    let (out, err, rc) = run_full("f(){ :; }; unset -f f; declare -F f; echo rc=$?");
    assert_eq!(out, "rc=1\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);
}

#[test]
fn unset_nameref_still_unsets_its_target() {
    assert_eq!(
        run(
            r#"declare -n ref=x; x=1; unset ref; echo "rc=$? <${x-unset}> <${ref-unset}>"; declare -p ref; echo rc=$?"#
        ),
        "rc=0 <unset> <unset>\ndeclare -n ref=\"x\"\nrc=0\n"
    );
}
