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
fn mapfile_replaces_existing_array() {
    for (script, expected) in [
        (
            "a=(x y z); printf \"A\\nB\\n\" | { mapfile -t a; echo ${#a[@]}:${a[*]}; }",
            "2:A B\n",
        ),
        (
            "a[5]=z; printf \"A\\n\" | { mapfile -t a; echo ${#a[@]}:${a[*]}:${a[5]}; }",
            "1:A:\n",
        ),
        (
            "printf \"A\\nB\\nC\\n\" | { mapfile -t a; mapfile -t a; echo ${#a[@]}:${a[*]}; }",
            "0:\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn mapfile_named_call_leaves_mapfile_unchanged() {
    let script = "MAPFILE=(q); printf \"A\\n\" | { readarray -t a; echo ${#a[@]}:${a[*]}:${#MAPFILE[@]}:${MAPFILE[*]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "1:A:1:q\n");
}

#[test]
fn mapfile_declares_empty_array_for_empty_input() {
    for (script, expected) in [
        (
            "printf \"\" | { mapfile -t a; echo len=${#a[@]}; declare -p a; }",
            "len=0\ndeclare -a a=()\n",
        ),
        (
            "printf \"\" | { mapfile -t; echo len=${#MAPFILE[@]}; declare -p MAPFILE; }",
            "len=0\ndeclare -a MAPFILE=()\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn mapfile_nameref_writes_to_target_array() {
    let script = "declare -n r=a; printf \"A\\n\" | { mapfile -t r; echo ${a[0]}:${r[0]}:${#MAPFILE[@]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "A:A:0\n");
}

#[test]
fn mapfile_origin_preserves_earlier_elements() {
    let script = "a=(x y z); printf \"A\\n\" | { mapfile -t -O 2 a; echo ${#a[@]}:${a[*]}:${a[0]}:${a[1]}:${a[2]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "3:x y A:x:y:A\n");
}

#[test]
fn mapfile_n_zero_means_unlimited() {
    let script = "printf \"A\\nB\\nC\\n\" | { mapfile -t -n 0 a; echo ${#a[@]}:${a[*]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "3:A B C\n");
}

#[test]
fn mapfile_rejects_invalid_line_count_and_origin() {
    for (script, expected_err) in [
        (
            "mapfile -n -1 a <<< x; printf \"status=%s len=%s\\n\" \"$?\" \"${#a[@]}\"",
            "mapfile: -1: invalid line count\n",
        ),
        (
            "mapfile -s xx a <<< x; printf \"status=%s len=%s\\n\" \"$?\" \"${#a[@]}\"",
            "mapfile: xx: invalid line count\n",
        ),
        (
            "mapfile -O -1 a <<< x; printf \"status=%s len=%s\\n\" \"$?\" \"${#a[@]}\"",
            "mapfile: -1: invalid array origin\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, expected_err, "{script}");
        assert_eq!(out, "status=1 len=0\n", "{script}");
    }
}

#[test]
fn mapfile_rejects_invalid_callback_quantum() {
    for (script, expected_err) in [
        (
            "mapfile -c 0 a <<< x; printf \"status=%s\\n\" \"$?\"",
            "mapfile: 0: invalid callback quantum\n",
        ),
        (
            "f(){ :; }; mapfile -C f -c -1 a <<< x; printf \"status=%s\\n\" \"$?\"",
            "mapfile: -1: invalid callback quantum\n",
        ),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, expected_err, "{script}");
        assert_eq!(out, "status=1\n", "{script}");
    }
}

#[test]
fn mapfile_rejects_invalid_file_descriptors() {
    let (out, err, rc) = run("mapfile -u abc a <<< x; printf \"status=%s\\n\" \"$?\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "mapfile: abc: invalid file descriptor specification\n");
    assert_eq!(out, "status=1\n");

    let (out, err, rc) = run("mapfile -u 99 a <<< x; printf \"status=%s\\n\" \"$?\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "mapfile: 99: invalid file descriptor: Bad file descriptor\n");
    assert_eq!(out, "status=1\n");
}

#[test]
fn mapfile_invalid_option_prints_usage() {
    for (builtin, script) in [
        ("mapfile", "mapfile -z a <<< x; printf \"status=%s\\n\" \"$?\""),
        (
            "readarray",
            "readarray -z a <<< x; printf \"status=%s\\n\" \"$?\"",
        ),
    ] {
        let (out, err, rc) = run(script);
        let expected_err = format!(
            "{0}: -z: invalid option\n{0}: usage: {0} [-d delim] [-n count] [-O origin] [-s count] [-t] [-u fd] [-C callback] [-c quantum] [array]\n",
            builtin
        );
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, expected_err, "{script}");
        assert_eq!(out, "status=2\n", "{script}");
    }
}

#[test]
fn mapfile_callback_defaults_to_no_invocation() {
    for builtin in ["mapfile", "readarray"] {
        let script = format!(
            "f(){{ printf \"cb:%s:%s\\n\" \"$1\" \"$2\"; }}; printf \"a\\nb\\n\" | {{ {builtin} -t -C f a; echo len=${{#a[@]}}; }}"
        );
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, "len=2\n", "{script}");
    }
}

#[test]
fn mapfile_callback_runs_before_storing_current_line() {
    let script = "f(){ printf \"cb:%s:%s:a=<%s>\\n\" \"$1\" \"$2\" \"${a[*]}\"; }; printf \"a\\nb\\nc\\n\" | { mapfile -t -C f -c 2 a; echo after=${a[*]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "cb:1:b:a=<a>\nafter=a b c\n");

    let script = "f(){ printf \"cb:%s:%s:a0=<%s>\\n\" \"$1\" \"$2\" \"${a[0]}\"; }; printf \"a\\nb\\n\" | { mapfile -t -C f -c 1 a; echo after=${a[*]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "cb:0:a:a0=<>\ncb:1:b:a0=<a>\nafter=a b\n");
}

#[test]
fn mapfile_callback_uses_origin_index() {
    let script = "f(){ printf \"cb:%s:%s\\n\" \"$1\" \"$2\"; }; printf \"a\\nb\\n\" | { mapfile -t -O 3 -C f -c 1 a; echo len=${#a[@]}; }";
    let (out, err, rc) = run(script);
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(err, "");
    assert_eq!(out, "cb:3:a\ncb:4:b\nlen=2\n");
}
