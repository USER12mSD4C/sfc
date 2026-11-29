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
fn type_reports_reserved_words_as_keywords() {
    for name in [
        "if", "then", "elif", "else", "fi", "for", "while", "until", "do", "done", "case",
        "esac", "function", "select", "time", "coproc", "!", "[[", "]]", "{", "}",
    ] {
        let script = format!("type '{name}'");
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(err, "", "{script}");
        assert_eq!(out, format!("{name} is a shell keyword\n"), "{script}");
    }
}

#[test]
fn type_terse_reports_keyword() {
    for (script, expected) in [
        ("type -t if", "keyword\n"),
        ("type -t '[['", "keyword\n"),
        ("type -t time", "keyword\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn type_all_reports_keyword_without_other_classes() {
    for (script, expected) in [
        ("type -a for", "for is a shell keyword\n"),
        ("type -a if", "if is a shell keyword\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn type_p_prints_only_resolved_file_paths() {
    let (out, err, rc) = run("p=$(type -p ls); echo \"${p##*/}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(out, "ls\n");

    for script in ["type -p echo", "type -p if", "type -p time"] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, "", "{script}");
        assert_eq!(err, "", "{script}");
    }

    let (out, err, rc) = run("type -p no_such_xyz; echo rc=$?");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(out, "rc=1\n");
    assert_eq!(err, "");
}

#[test]
fn type_cap_p_forces_path_search_and_is_quiet_on_miss() {
    let (out, err, rc) = run("p=$(type -P echo); echo \"${p##*/}\"");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(out, "echo\n");

    let (out, err, rc) = run("type -P if; echo rc=$?");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(out, "rc=1\n");
    assert_eq!(err, "");
}

#[test]
fn command_v_prints_keywords_terse() {
    for (script, expected) in [
        ("command -v if", "if\n"),
        ("command -v while do done", "while\ndo\ndone\n"),
        ("command -v '[['", "[[\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn command_cap_v_prints_keywords_verbose() {
    for (script, expected) in [
        ("command -V if", "if is a shell keyword\n"),
        (
            "command -V case esac",
            "case is a shell keyword\nesac is a shell keyword\n",
        ),
        ("command -V time", "time is a shell keyword\n"),
    ] {
        let (out, err, rc) = run(script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
    }
}

#[test]
fn command_cap_v_reports_missing_name() {
    let (out, err, rc) = run("command -V no_such_xyz");
    assert_eq!(rc, 1, "{err:?}");
    assert_eq!(out, "");
    assert_eq!(err, "command: no_such_xyz: not found\n");
}

#[test]
fn type_all_keyword_stops_after_keyword_class() {
    for (name, expected) in [
        ("time", "time is a shell keyword\n"),
        ("coproc", "coproc is a shell keyword\n"),
    ] {
        let script = format!("type -a {name}");
        let (out, err, rc) = run(&script);
        assert_eq!(rc, 0, "{script}: {err:?}");
        assert_eq!(out, expected, "{script}");
        assert_eq!(err, "", "{script}");
    }
}

#[test]
fn command_lookup_mixed_names_succeed_when_one_is_found() {
    for (script, expected) in [
        ("command -V echo no_such_xyz; echo rc=$?", "echo is a shell builtin\nrc=0\n"),
        ("command -v echo no_such_xyz; echo rc=$?", "echo\nrc=0\n"),
        ("command -v no_such_xyz echo; echo rc=$?", "echo\nrc=0\n"),
    ] {
        let (out, _err, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, expected, "{script}");
    }

    let (out, err, rc) = run("command -V echo no_such_xyz");
    assert_eq!(rc, 0, "{err:?}");
    assert_eq!(out, "echo is a shell builtin\n");
    assert_eq!(err, "command: no_such_xyz: not found\n");
}

#[test]
fn command_lookup_missing_names_only_still_fail() {
    for script in ["command -V no_such_xyz; echo rc=$?", "command -v no_such_xyz; echo rc=$?"] {
        let (out, _err, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, "rc=1\n", "{script}");
    }
}

#[test]
fn type_lookup_modes_do_not_regress() {
    for (script, expected) in [
        ("type -t echo", "builtin\n"),
        ("type -t ls", "file\n"),
        ("shopt -s expand_aliases; alias ll=ls; type -t ll", "alias\n"),
        ("f() { :; }; type -t f", "function\n"),
        ("type no_such_xyz 2>/dev/null; echo rc=$?", "rc=1\n"),
    ] {
        let (out, _err, rc) = run(script);
        assert_eq!(rc, 0, "{script}");
        assert_eq!(out, expected, "{script}");
    }
}
