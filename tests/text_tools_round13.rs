use std::io::Write;
use std::process::{Command, Stdio};

fn run_sed(script: &str, input: &[u8]) -> (String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // An invalid script can make sed exit before all input is written.
    let _ = child.stdin.take().unwrap().write_all(input);
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn sed_single_character_case_escapes() {
    assert_eq!(run_sed("s/./\\u&/g", b"abc\n"), ("ABC\n".to_string(), 0));
    assert_eq!(run_sed("s/A/\\l&/", b"A\n"), ("a\n".to_string(), 0));
    assert_eq!(run_sed("s/a/\\u\\u&/", b"a\n"), ("A\n".to_string(), 0));
}

#[test]
fn sed_y_decodes_escapes() {
    assert_eq!(run_sed("y/\\t/_/", b"a\tb\n"), ("a_b\n".to_string(), 0));
    assert_eq!(run_sed("y/n/:/", b"anb\n"), ("a:b\n".to_string(), 0));
    assert_eq!(run_sed("y/\\x41/X/", b"A\n"), ("X\n".to_string(), 0));
    let (_, rc) = run_sed("y/abc/xy/", b"a\n");
    assert_eq!(rc, 1);
}
