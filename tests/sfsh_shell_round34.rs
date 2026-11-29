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
fn printf_q_uses_ansi_c_quotes_for_control_and_high_bytes() {
    let cases = [
        (r#"printf '%q' $'a\nb'"#, "$'a\\nb'"),
        (r#"printf '%q' $'a\tb'"#, "$'a\\tb'"),
        (r#"printf '%q' $'a\001b'"#, "$'a\\001b'"),
        (r#"printf '%q' $'a\033b'"#, "$'a\\Eb'"),
        (r#"printf '%q' "é""#, "$'\\303\\251'"),
        (r#"printf '[%10q]' $'a\nb'"#, "[   $'a\\nb']"),
    ];
    for (script, expected) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn printf_b_decodes_e_unicode_and_octal_escapes() {
    let cases = [
        (r#"printf '%b' 'a\eb'"#, "a\x1bb"),
        (r#"printf '%b' 'a\Eb'"#, "a\x1bb"),
        (r#"printf '%b' '\0101'"#, "A"),
        (r#"printf '%b' '\0062'"#, "2"),
        (r#"printf '%b' '\u263a'"#, "\\u263A"),
        (r#"printf '%b' '\U0001f600'"#, "\\U0001F600"),
        (r#"printf '%b' '\u41'"#, "A"),
        (r#"printf '%b' "a\'b""#, "a\\'b"),
    ];
    for (script, expected) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn printf_format_escapes_share_decode_rules() {
    let cases = [
        (r#"printf 'a\eb'"#, "a\x1bb"),
        (r#"printf '\0101'"#, "\x081"),
        (r#"printf '\u263a'"#, "\\u263A"),
    ];
    for (script, expected) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn printf_format_c_stays_literal_but_b_stops() {
    let cases = [
        (r#"printf 'a\cb\n'"#, "a\\cb\n"),
        (r#"printf 'A%bB\n' 'x\cy'"#, "Ax"),
        (r#"printf '%b\n' '\cX'"#, ""),
    ];
    for (script, expected) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn printf_date_epoch_uses_prefix_parse_and_status() {
    let (out, err, rc) = run(r#"printf '%(%Y)T|' 1234567890.5; echo rc=$?"#);
    assert_eq!(rc, 0);
    assert_eq!(out, "2009|rc=1\n", "{err:?}");
    assert!(err.contains("printf: 1234567890.5: invalid number"), "{err:?}");

    let (out, err, rc) = run(r#"printf '%(%Y)T|' ""; echo rc=$?"#);
    assert_eq!(rc, 0);
    assert_eq!(out, "1970|rc=1\n", "{err:?}");
    assert!(err.contains("printf: : invalid number"), "{err:?}");

    // bash special-cases only -1 and -2 as "now".
    for epoch in ["-1", "-2"] {
        let script = format!("printf '%(%s)T' {epoch}");
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert!(out.trim().parse::<i64>().unwrap_or(0) > 0, "{script}: {out:?}");
    }

    // Other negative epochs are formatted as real pre-epoch timestamps.
    for epoch in ["-3", "-100"] {
        let script = format!("printf '%(%Y)T' {epoch}");
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, "1969", "{script}: {out:?}");
    }
}

#[test]
fn printf_star_and_precision_handle_negative_values() {
    let cases = [
        (r#"printf '[%*s]' -5 x"#, "[x    ]"),
        (r#"printf '[%*d]' -6 42"#, "[42    ]"),
        (r#"printf '[%.*f]' -1 1.5"#, "[1.500000]"),
        (r#"printf '[%.*s]' -2 abcdef"#, "[abcdef]"),
    ];
    for (script, expected) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn printf_numeric_arguments_match_bash_diagnostics() {
    let cases = [
        (r#"printf '[%d]' 08; echo rc=$?"#, "[0]rc=1\n", "invalid octal number"),
        (r#"printf '[%d]' " 12 "; echo rc=$?"#, "[12]rc=1\n", "invalid number"),
        (
            r#"printf '[%d]' 9223372036854775808; echo rc=$?"#,
            "[9223372036854775807]rc=1\n",
            "Numerical result out of range",
        ),
        (r#"printf '[%d]' 3.9; echo rc=$?"#, "[3]rc=1\n", "invalid number"),
    ];
    for (script, expected_out, expected_err) in cases {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected_out, "{script}");
        assert!(err.contains(expected_err), "{script}: {err:?}");
    }
}

#[test]
fn printf_v_rejects_negative_array_subscript() {
    let (out, err, rc) = run(r#"printf -v 'arr[-1]' %s hi; echo "rc=$?""#);
    assert_eq!(rc, 0);
    assert_eq!(out, "rc=1\n", "{err:?}");
    assert!(err.contains("arr[-1]: bad array subscript"), "{err:?}");
}
