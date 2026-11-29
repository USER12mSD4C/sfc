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
fn verbose_errors_report_illegal_options_and_missing_arguments() {
    let (out, err, rc) = run_full(r#"set -- -x; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#);
    assert_eq!(out, "?|<unset>|0|2\n");
    assert_eq!(err, "sfsh: illegal option -- x\n");
    assert_eq!(rc, 0);

    let (out, err, rc) = run_full(r#"set -- -a; getopts "a:" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#);
    assert_eq!(out, "?|<unset>|0|2\n");
    assert_eq!(err, "sfsh: option requires an argument -- a\n");
    assert_eq!(rc, 0);
}

#[test]
fn invalid_option_in_cluster_is_reported_and_scanning_continues() {
    let (out, err, rc) = run_full(
        r#"set -- -axb; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND"; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND"; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#,
    );
    assert_eq!(out, "a|<unset>|0|1\n?|<unset>|0|1\nb|<unset>|0|2\n");
    assert_eq!(err, "sfsh: illegal option -- x\n");
    assert_eq!(rc, 0);

    let (out, err, rc) = run_full(
        r#"set -- -x -a; getopts "a" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND"; getopts "a" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#,
    );
    assert_eq!(out, "?|<unset>|0|2\na|<unset>|0|3\n");
    assert_eq!(err, "sfsh: illegal option -- x\n");
    assert_eq!(rc, 0);
}

#[test]
fn leading_colon_suppresses_errors_and_exposes_offending_option() {
    assert_eq!(
        run(r#"set -- -x; getopts ":ab" o; echo "$o|$OPTARG|$?|$OPTIND""#),
        "?|x|0|2\n"
    );
    assert_eq!(
        run(r#"set -- -axb; getopts ":ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND"; getopts ":ab" o; echo "$o|$OPTARG|$?|$OPTIND"; getopts ":ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#),
        "a|<unset>|0|1\n?|x|0|1\nb|<unset>|0|2\n"
    );
    assert_eq!(
        run(r#"set -- -a; getopts ":a:" o; echo "$o|$OPTARG|$?|$OPTIND""#),
        ":|a|0|2\n"
    );
}

#[test]
fn missing_argument_uses_next_argument_or_reports_error() {
    assert_eq!(
        run(r#"set -- -a -b; getopts "a:" o; echo "$o|<$OPTARG>|$?|$OPTIND""#),
        "a|<-b>|0|3\n"
    );
    assert_eq!(
        run(r#"set -- -a ""; getopts "a:" o; echo "$o|<$OPTARG>|$?|$OPTIND""#),
        "a|<>|0|3\n"
    );
    let (out, err, _) = run_full(
        r#"set -- -ba; getopts "ba:" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND"; getopts "ba:" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#,
    );
    assert_eq!(out, "b|<unset>|0|1\n?|<unset>|0|2\n");
    assert_eq!(err, "sfsh: option requires an argument -- a\n");
}

#[test]
fn end_of_options_clears_optarg_and_keeps_optind() {
    assert_eq!(
        run(r#"set -- -a one; getopts "a:" o; echo "$o|<$OPTARG>|$OPTIND"; getopts "a:" o; echo "$o|<${OPTARG-unset}>|$OPTIND|$?""#),
        "a|<one>|3\n?|<unset>|3|1\n"
    );
    assert_eq!(
        run(r#"set -- -a -- -b; while getopts "ab" o; do echo "$o|$OPTIND"; done; echo "$?|$OPTIND|$*""#),
        "a|2\n0|3|-a -- -b\n"
    );
    assert_eq!(
        run(r#"set -- z -a; getopts "a" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND|$*""#),
        "?|<unset>|1|1|z -a\n"
    );
    assert_eq!(
        run(r#"set -- +a -b; while getopts "ab" o; do echo "$o|$OPTIND"; done; echo "$?|$OPTIND|$*""#),
        "0|1|+a -b\n"
    );
}

#[test]
fn optind_defaults_to_one_and_clamps_past_the_argument_list() {
    assert_eq!(run(r#"echo "<$OPTIND>""#), "<1>\n");
    assert_eq!(
        run(r#"set -- -a -b; OPTIND=99; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#),
        "?|<unset>|1|3\n"
    );
    assert_eq!(
        run(r#"set -- -a -b; OPTIND=0; getopts "ab" o; echo "$o|$OPTIND""#),
        "a|2\n"
    );
    assert_eq!(
        run(r#"set -- -a -b; OPTIND=xyz; getopts "ab" o; echo "$o|$OPTIND""#),
        "a|2\n"
    );
    assert_eq!(
        run(r#"set -- -a -b; OPTIND=" 2 "; getopts "ab" o; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#),
        "b|<unset>|0|3\n"
    );
}

#[test]
fn assigning_optind_restarts_the_current_cluster() {
    assert_eq!(
        run(r#"set -- -abc; getopts "abc" o; echo "$o|$OPTIND"; OPTIND=1; getopts "abc" o; echo "$o|$OPTIND""#),
        "a|1\na|1\n"
    );
    assert_eq!(
        run(r#"set -- -abc; for i in 1 2 3; do getopts "abc" o; echo "$o|$OPTIND"; done"#),
        "a|1\nb|1\nc|2\n"
    );
}

#[test]
fn getopts_state_is_not_visible_as_a_shell_variable() {
    let out = run(r#"set -- -a; getopts "a" o; set | grep __SFSH_OPTPOS; echo "rc=$?""#);
    assert_eq!(out, "rc=1\n");
}

#[test]
fn functions_share_optind_but_local_optind_is_restored() {
    assert_eq!(
        run(r#"f(){ getopts "ab" o; echo "$o|$OPTIND"; }; set -- -a -b; f; f; echo "$OPTIND""#),
        "?|1\n?|1\n1\n"
    );
    assert_eq!(
        run(r#"f(){ local OPTIND=1; getopts "ab" o; echo "$o|$OPTIND"; }; set -- -a -b; f; f; echo "$OPTIND""#),
        "?|1\n?|1\n1\n"
    );
    assert_eq!(
        run(r#"g(){ getopts "ab" o; echo "g:$o|$OPTIND"; }; f(){ getopts "ab" o; echo "f:$o|$OPTIND"; g; }; set -- -a -b; f; echo "$OPTIND""#),
        "f:?|1\ng:?|1\n1\n"
    );
}

#[test]
fn explicit_arguments_are_scanned_independently_of_positionals() {
    assert_eq!(
        run(r#"getopts "a:" o -a val -b; echo "$o|<$OPTARG>|$?|$OPTIND""#),
        "a|<val>|0|3\n"
    );
    assert_eq!(
        run(r#"OPTIND=2; getopts "a" o -x -a; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#),
        "a|<unset>|0|3\n"
    );
    assert_eq!(
        run(r#"set -- -x; getopts "ab" o -a -b; echo "$o|<${OPTARG-unset}>|$?|$OPTIND""#),
        "a|<unset>|0|2\n"
    );
}

#[test]
fn usage_errors_and_invalid_destinations_have_bash_statuses() {
    for script in ["getopts; echo rc=$?", r#"getopts "a"; echo rc=$?"#] {
        let (out, err, rc) = run_full(script);
        assert_eq!(out, "rc=2\n", "script={script}");
        assert_eq!(err, "getopts: usage: getopts optstring name [arg ...]\n");
        assert_eq!(rc, 0);
    }

    for name in ["1bad", "-o", "arr[2]", ""] {
        let script = format!(r#"set -- -a; getopts "a" "{name}"; echo rc=$?"#);
        let (out, err, rc) = run_full(&script);
        assert_eq!(out, "rc=1\n", "name={name}");
        assert_eq!(
            err,
            format!("sfsh: getopts: `{name}': not a valid identifier\n")
        );
        assert_eq!(rc, 0);
    }
}

#[test]
fn readonly_destination_is_rejected() {
    let (out, err, rc) = run_full(r#"readonly o; set -- -a; getopts "a" o; echo rc=$?"#);
    assert_eq!(out, "rc=2\n");
    assert_eq!(err, "sfsh: o: readonly variable\n");
    assert_eq!(rc, 0);
}

#[test]
fn option_argument_is_not_reused_by_later_calls() {
    let (out, err, _) = run_full(
        r#"set -- -a one -x; getopts "a:" o; echo "$o|<$OPTARG>|$OPTIND"; getopts "a:" o; echo "$o|<${OPTARG-unset}>|$OPTIND|$?"; getopts "a:" o; echo "$o|<${OPTARG-unset}>|$OPTIND|$?""#,
    );
    assert_eq!(out, "a|<one>|3\n?|<unset>|4|0\n?|<unset>|4|1\n");
    assert_eq!(err, "sfsh: illegal option -- x\n");
}
