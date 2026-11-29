use std::process::Command;

fn run(script: &str) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn braceexpand_default_and_toggle() {
    assert_eq!(run("echo {a,b} {1..3}").0, "a b 1 2 3\n");
    assert_eq!(run("set +o braceexpand; echo {a,b}").0, "{a,b}\n");
    assert_eq!(run("set +o braceexpand; set -o braceexpand; echo {a,b}").0, "a b\n");
    assert_eq!(run("set -o | grep braceexpand").0, "braceexpand    \ton\n");
    let (out, rc) = run("shopt -p braceexpand 2>/dev/null; echo rc=$?");
    assert_eq!(out, "rc=1\n");
    assert_eq!(rc, 0);
}

#[test]
fn read_eof_assigns_and_reports_status() {
    assert_eq!(run("unset x; read -r x </dev/null; echo rc=$? val=${x-unset}").0, "rc=1 val=\n");
    assert_eq!(run("x=old; read -r x </dev/null; echo rc=$? val=$x").0, "rc=1 val=\n");
    assert_eq!(run("read -r -d '' x <<< abc; echo rc=$? val=$x").0, "rc=1 val=abc\n");
    assert_eq!(run("read -d x x <<< axb; echo rc=$? val=$x").0, "rc=0 val=a\n");
}

#[test]
fn dirs_verbose_format() {
    let out = run("pushd / >/dev/null; dirs -v | head -2; popd >/dev/null").0;
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines[0].starts_with(" 0  /"), "got {:?}", out);
    assert!(lines[1].starts_with(" 1  /"), "got {:?}", out);
}

#[test]
fn noclobber_keeps_file_and_status() {
    let out = run("cd \"$TMPDIR\" 2>/dev/null || cd /tmp; set -C; echo a >noclob26; { echo b >noclob26; } 2>/dev/null; echo rc=$?; cat noclob26; rm -f noclob26").0;
    assert!(out.starts_with("rc=1\na\n"), "got {:?}", out);
}
