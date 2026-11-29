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

#[test]
fn at_attributes_use_bash_canonical_order() {
    for (script, expected) in [
        (
            "declare -xi v=5; printf '%s\n' \"${v@A}\"",
            "declare -ix v='5'\n",
        ),
        (
            "declare -ir v=5; printf '%s\n' \"${v@A}\"",
            "declare -ir v='5'\n",
        ),
        (
            "declare -xr v=5; printf '%s\n' \"${v@A}\"",
            "declare -rx v='5'\n",
        ),
        (
            "declare -irx v=5; printf '%s\n' \"${v@A}\"",
            "declare -irx v='5'\n",
        ),
        ("declare -xi v=5; printf '%s\n' \"${v@a}\"", "ix\n"),
        ("declare -xr v=5; printf '%s\n' \"${v@a}\"", "rx\n"),
        ("declare -irx v=5; printf '%s\n' \"${v@a}\"", "irx\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn at_transforms_drop_conflicting_case_attributes() {
    let (out, err, rc) = run("declare -lu v=ab; printf '%s\n' \"${v@A}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "v='ab'\n");

    let (out, _, _) = run("declare -lu v=ab; printf '<%s>\n' \"${v@a}\"");
    assert_eq!(out, "<>\n");
}

#[test]
fn at_transforms_report_nameref_target() {
    let (out, err, rc) = run("declare -n r=v; v=1; printf '%s\n' \"${r@A}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "v='1'\n");

    let (out, _, _) = run("declare -n r=v; v=1; printf '<%s>\n' \"${r@a}\"");
    assert_eq!(out, "<>\n");
}

#[test]
fn at_transforms_report_array_and_assoc_attributes() {
    for (script, expected) in [
        ("declare -Ax m=([k]=v); printf '%s\n' \"${m@a}\"", "Ax\n"),
        ("declare -Aix m; printf '%s\n' \"${m@a}\"", "Aix\n"),
        ("declare -ax a=(1 2); printf '%s\n' \"${a@a}\"", "ax\n"),
        ("declare -axr a=(1 2); printf '%s\n' \"${a@a}\"", "arx\n"),
        (
            "declare -axr a=(1 2); printf '%s\n' \"${a@A}\"",
            "declare -arx a='1'\n",
        ),
        ("declare -Al m; printf '%s\n' \"${m@A}\"", "declare -Al m\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn at_a_ansi_c_quotes_control_characters() {
    let (out, err, rc) = run("v=$'a\\tb'; printf '<%s>\\n' \"${v@A}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "<v=$'a\\tb'>\n");

    let (out, _, _) = run("v=$'a\\nb'; printf '<%s>\\n' \"${v@A}\"");
    assert_eq!(out, "<v=$'a\\nb'>\n");
}

#[test]
fn at_a_uses_subscript_and_omits_unset_array_values() {
    for (script, expected) in [
        ("a[3]=z; printf '<%s>\\n' \"${a@A}\"", "<declare -a a>\n"),
        ("a=(); printf '<%s>\\n' \"${a@A}\"", "<declare -a a>\n"),
        (
            "a=(x y); printf '<%s>\\n' \"${a[1]@A}\"",
            "<declare -a a='y'>\n",
        ),
        (
            "a=(x y); printf '<%s>\\n' \"${a[5]@A}\"",
            "<declare -a a>\n",
        ),
        ("a[3]=z; printf '<%s>\\n' \"${a[0]@A}\"", "<declare -a a>\n"),
        (
            "a=(x y z); printf '<%s>\\n' \"${a[1+1]@A}\"",
            "<declare -a a='z'>\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn at_a_array_assignment_fields_follow_at_and_star() {
    for (script, expected) in [
        (
            "a=(1 2); printf '<%s>\\n' \"${a[@]@A}\"",
            "<declare>\n<-a>\n<a=([0]=\"1\" [1]=\"2\")>\n",
        ),
        (
            "a=(\"x y\"); printf '<%s>\\n' \"${a[@]@A}\"",
            "<declare>\n<-a>\n<a=([0]=\"x y\")>\n",
        ),
        (
            "a=(1 2); printf '<%s>\\n' \"${a[*]@A}\"",
            "<declare -a a=([0]=\"1\" [1]=\"2\")>\n",
        ),
        (
            "a=(1 2); printf '<%s>\\n' ${a[*]@A}",
            "<declare>\n<-a>\n<a=([0]=\"1\">\n<[1]=\"2\")>\n",
        ),
        (
            "declare -A m=([k]=v); printf '<%s>\\n' \"${m[@]@A}\"",
            "<declare>\n<-A>\n<m=([k]=\"v\" )>\n",
        ),
        (
            "declare -A m; printf '<%s>\\n' \"${m[@]@A}\"",
            "<declare>\n<-A>\n<m>\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn empty_array_assignment_is_not_a_function_definition() {
    let (out, err, rc) = run("a=(); declare -p a; printf '<%s>\\n' \"${a@A}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "declare -a a=()\n<declare -a a>\n");
}
