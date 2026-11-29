use std::io::Write;
use std::process::{Command, Stdio};

fn run(bin: &str, args: &[&str], input: &[u8]) -> (Vec<u8>, i32) {
    let mut child = Command::new(bin_from(bin))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.stdout, out.status.code().unwrap_or(-1))
}

fn bin_from(name: &str) -> std::path::PathBuf {
    let base = env!("CARGO_BIN_EXE_sed")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    std::path::PathBuf::from(base).join(name)
}

#[test]
fn sed_z_final_delimiter_and_append_text() {
    let (out, rc) = run("sed", &["-z", "q"], b"a\nb\n");
    assert_eq!(rc, 0);
    assert_eq!(out, b"a\nb\n\0");
    let (out, _) = run("sed", &["-z", "a X"], b"a\0b\0");
    assert_eq!(out, b"a\0X\nb\0X\n");
    let (out, _) = run("sed", &["-z", "-n", "l"], b"a\nb\n");
    assert!(out.ends_with(b"\0"), "got {:?}", out);
}

#[test]
fn awk_procinfo_and_errno() {
    let (out, _) = run("awk", &["BEGIN{print PROCINFO[\"version\"]}"], b"");
    assert_eq!(out, b"5.3.2\n");
    let (out, _) = run("awk", &["BEGIN{print length(PROCINFO)}"], b"");
    assert_eq!(out, b"29\n");
    let (out, _) = run(
        "awk",
        &["BEGIN{getline x < \"/no/such/file\"; print (ERRNO != \"\")}"],
        b"",
    );
    assert_eq!(out, b"1\n");
}
