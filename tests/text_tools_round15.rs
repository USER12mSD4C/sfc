use std::io::Write;
use std::process::{Command, Stdio};

fn sed_stream(script: &str, input: &[u8]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap().stdout
}

#[test]
fn sed_streams_output_during_branch_loop() {
    // An infinite branch loop piped through `head` must emit output immediately.
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .args(["-n", ":a;p;ba"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"a\n").unwrap();
    let mut out = Vec::new();
    use std::io::Read;
    let mut stdout = child.stdout.take().unwrap();
    let mut buf = [0u8; 64];
    while out.len() < 6 {
        let n = stdout.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }
    let _ = child.kill();
    assert_eq!(&out[..6], b"a\na\na\n");
}

#[test]
fn sed_normal_streaming_unchanged() {
    assert_eq!(sed_stream("", b"a\nb\n"), b"a\nb\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sed"))
        .args(["-n", "d"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"a\nb\n").unwrap();
    assert!(child.wait_with_output().unwrap().stdout.is_empty());
}
