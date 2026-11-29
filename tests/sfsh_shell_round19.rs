use std::process::Command;

fn stdout(script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn heredoc_feeds_pipeline() {
    assert_eq!(
        stdout("cat <<EOF | tr a-z A-Z\nhi\nEOF"),
        "HI\n"
    );
}

#[test]
fn multiple_heredocs_use_last_body() {
    assert_eq!(
        stdout("cat <<A <<B\none\nA\ntwo\nB"),
        "two\n"
    );
}
