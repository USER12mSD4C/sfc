use std::io::Write;
use std::process::{Command, Stdio};

fn run(script: &str) -> String {
    let (out, _, _) = run_full(script);
    out
}

fn run_full(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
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
fn read_ifs_nonwhitespace_preserves_empty_fields_and_remainder() {
    assert_eq!(
        run(r#"IFS=:; read a b <<< "x:y:z:w"; echo "<$a>|<$b>""#),
        "<x>|<y:z:w>\n"
    );
    assert_eq!(
        run(r#"IFS=:; read a b <<< "::x:y"; echo "<$a>|<$b>""#),
        "<>|<:x:y>\n"
    );
    assert_eq!(
        run(r#"IFS=:; read a b c <<< "x::y:z"; echo "<$a>|<$b>|<$c>""#),
        "<x>|<>|<y:z>\n"
    );
    assert_eq!(
        run(r#"IFS=.; read a b <<< "a..b"; echo "<$a>|<$b>""#),
        "<a>|<.b>\n"
    );
    assert_eq!(
        run(r#"IFS=" :"; read a b <<< " x : y : z "; echo "<$a>|<$b>""#),
        "<x>|<y : z>\n"
    );
    assert_eq!(
        run(r#"IFS=" :"; read a b <<< "x: y :z"; echo "<$a>|<$b>""#),
        "<x>|<y :z>\n"
    );
}

#[test]
fn read_ifs_array_fields_match_variable_fields() {
    assert_eq!(
        run(r#"IFS=:; read -a arr <<< "x::z"; echo "${#arr[@]}|<${arr[0]}>|<${arr[1]}>|<${arr[2]}>""#),
        "3|<x>|<>|<z>\n"
    );
    assert_eq!(
        run(r#"IFS=:; read -a arr <<< ":x:y"; echo "${#arr[@]}|<${arr[0]}>|<${arr[1]}>""#),
        "3|<>|<x>\n"
    );
    assert_eq!(
        run(r#"IFS=" "; read -a arr <<< "  a  b  "; echo "${#arr[@]}|<${arr[0]}>|<${arr[1]}>""#),
        "2|<a>|<b>\n"
    );
}

#[test]
fn read_backslash_is_processed_during_delimiter_scan() {
    assert_eq!(
        run(r#"printf 'a\:b\:c' | { read -d : a; echo "rc=$? <$a>"; }"#),
        "rc=1 <a:b:c>\n"
    );
    assert_eq!(
        run(r#"IFS=:; read a b <<< "a\:b:c"; echo "<$a>|<$b>""#),
        "<a:b>|<c>\n"
    );
    assert_eq!(
        run(r#"IFS=:; read -r a b <<< "a\:b:c"; echo "<$a>|<$b>""#),
        "<a\\>|<b:c>\n"
    );
    assert_eq!(
        run(r#"read a b <<< "a\ b c"; echo "<$a>|<$b>""#),
        "<a b>|<c>\n"
    );
}

#[test]
fn read_n_and_n_count_after_escape_processing() {
    assert_eq!(
        run(r#"printf 'a\\nbcd' | { read -N 3 a; echo "rc=$? <$a>"; }"#),
        "rc=0 <anb>\n"
    );
    assert_eq!(
        run(r#"printf 'a\\nbcd' | { read -n 3 a; echo "rc=$? <$a>"; }"#),
        "rc=0 <anb>\n"
    );
    assert_eq!(
        run(r#"IFS=:; printf 'a:b:c' | { read -N 3 x y; echo "<$x>|<$y>"; }"#),
        "<a:b>|<>\n"
    );
}

#[test]
fn read_reports_invalid_options_and_targets() {
    for (script, expected) in [
        ("read -n xyz a", "read: xyz: invalid number\n"),
        ("read -N -1 a", "read: -1: invalid number\n"),
        (
            "read -u xyz a",
            "read: xyz: invalid file descriptor specification\n",
        ),
        (
            "exec 9<&-; read -u 9 a",
            "read: 9: invalid file descriptor: Bad file descriptor\n",
        ),
        (
            "read -t xyz a",
            "read: xyz: invalid timeout specification\n",
        ),
        (
            "read -a 1bad arr",
            "read: `1bad': not a valid identifier\n",
        ),
    ] {
        let (out, err, rc) = run_full(script);
        assert_eq!(out, "", "script: {script}");
        assert_eq!(err, expected, "script: {script}");
        assert_eq!(rc, 1, "script: {script}");
    }

    let (out, err, rc) = run_full("read -z a");
    assert_eq!(out, "");
    assert_eq!(
        err,
        "read: -z: invalid option\nread: usage: read [-Eers] [-a array] [-d delim] [-i text] [-n nchars] [-N nchars] [-p prompt] [-t timeout] [-u fd] [name ...]\n"
    );
    assert_eq!(rc, 2);
}

#[test]
fn read_prompt_is_suppressed_without_a_terminal() {
    let (out, err, rc) = run_full("read -p PROMPT: a < /dev/null; echo rc=$? val=$a");
    assert_eq!(out, "rc=1 val=\n");
    assert_eq!(err, "");
    assert_eq!(rc, 0);
}

#[test]
fn read_timeout_zero_returns_immediately() {
    assert_eq!(
        run(r#"printf 'v\n' | { read -t 0 a; echo "rc=$? <$a>"; }"#),
        "rc=0 <>\n"
    );
    assert_eq!(
        run(r#"printf 'v\n' | { read -t 1 a; echo "rc=$? <$a>"; }"#),
        "rc=0 <v>\n"
    );
}

#[test]
fn read_u_accepts_herestring_fd() {
    assert_eq!(
        run(r#"exec 3<<< "a b"; read -u 3 a b; echo "<$a>|<$b>""#),
        "<a>|<b>\n"
    );
}

#[test]
fn read_eof_status_and_assignment_are_unchanged() {
    assert_eq!(
        run("unset x; read -r x </dev/null; echo rc=$? val=${x-unset}"),
        "rc=1 val=\n"
    );
    assert_eq!(
        run("x=old; read -r x </dev/null; echo rc=$? val=$x"),
        "rc=1 val=\n"
    );
    assert_eq!(
        run(r#"read -r -d '' x <<< abc; echo rc=$? val=$x"#),
        "rc=1 val=abc\n"
    );
    assert_eq!(
        run(r#"read -d x x <<< axb; echo rc=$? val=$x"#),
        "rc=0 val=a\n"
    );
}

#[test]
fn read_backslash_newline_continues_the_line() {
    assert_eq!(
        run(r#"printf 'abc\DEF\n' | { read a; echo "rc=$? <$a>"; }"#),
        "rc=0 <abcDEF>\n"
    );
}

#[test]
fn read_stdout_is_flushed_before_promptless_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", "printf 'prompt:' >&2; read a; echo got=$a"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"value\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "got=value\n");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "prompt:");
}
