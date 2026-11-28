use std::fs;
use std::process::{Command, Output};

fn run(bin: &str, args: &[&str], input: &[u8]) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    Command::new(bin_path)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn date_percent_s_is_absolute_epoch() {
    let out = run("date", &["-u", "-d", "@1234567890", "+%s"], b"");
    assert_eq!(stdout(&out), "1234567890\n");
    let out = run("date", &["-d", "@0", "+%s"], b"");
    assert_eq!(stdout(&out), "0\n");
}

#[test]
fn od_skip_and_limit_bytes() {
    let out = run("od", &["-j2", "-N2", "-c"], b"abcdef");
    assert_eq!(
        stdout(&out),
        "0000002   c   d\n0000004\n"
    );
}

#[test]
fn numfmt_si_omits_decimal_below_ten() {
    for (value, expected) in [("0", "0"), ("1", "1"), ("9", "9"), ("10", "10")] {
        let out = run("numfmt", &["--to=si", value], b"");
        assert_eq!(stdout(&out), format!("{expected}\n"));
    }
}

#[test]
fn csplit_keep_files_on_error() {
    let dir = std::env::temp_dir().join(format!("sfc-round16-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("words"), "one\ntwo\nthree\n").unwrap();

    let file = dir.join("words").to_string_lossy().into_owned();
    let out = Command::new(env!("CARGO_BIN_EXE_csplit"))
        .args(["-k", "-f", "p", &file, "/three/", "/missing/"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(dir.join("p00").exists());
    assert!(dir.join("p01").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn join_detects_unsorted_input() {
    let dir = std::env::temp_dir().join(format!("sfc-round16-join-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a"), "a 1\nb 2\na 3\n").unwrap();
    fs::write(dir.join("b"), "b 20\nc 10\na 5\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_join"))
        .args(["-a1", "-e", "NA", "-o", "0,1.2,2.2", "a", "b"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "a 1 NA\nb 2 20\na 3 NA\n"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("a:3: is not sorted: a 3"));
    assert!(err.contains("b:3: is not sorted: a 5"));
    assert!(err.contains("input is not in sorted order"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pr_columns_layout_matches_gnu() {
    let out = run("pr", &["-3", "-w", "40", "-t", "-"], b"one\ntwo\nthree\n");
    // -t suppresses the header; three columns are filled left-to-right.
    assert_eq!(stdout(&out), "one\t     two\t  three\n");
}

#[test]
fn pr_columns_full_page_layout() {
    let out = run(
        "pr",
        &["-3", "-w", "40", "-t", "-"],
        b"a1\na2\na3\na4\na5\na6\na7\na8\na9\n",
    );
    assert_eq!(
        stdout(&out),
        concat!(
            "a1\t     a4\t\t  a7\n",
            "a2\t     a5\t\t  a8\n",
            "a3\t     a6\t\t  a9\n",
        )
    );
}
