use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &[u8], cwd: &Path) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_split"));
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.spawn()
        .and_then(|mut child| {
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-split-n-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap())
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

#[test]
fn n_splits_into_equal_size_chunks() {
    let d = tmp("size3");
    let o = run(&["-n", "3"], b"0123456789", &d);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let got = files(&d);
    assert_eq!(
        got,
        vec![
            ("xaa".to_string(), b"0123".to_vec()),
            ("xab".to_string(), b"456".to_vec()),
            ("xac".to_string(), b"789".to_vec()),
        ]
    );
}

#[test]
fn n_puts_remainder_in_leading_chunks() {
    let d = tmp("size4");
    let o = run(&["-n", "4"], b"0123456789", &d);
    assert!(o.status.success());
    let sizes: Vec<usize> = files(&d).iter().map(|(_, b)| b.len()).collect();
    assert_eq!(sizes, vec![3, 3, 2, 2]);
}

#[test]
fn n_creates_all_chunks_even_when_empty() {
    let d = tmp("empty");
    let o = run(&["-n", "3"], b"", &d);
    assert!(o.status.success());
    let got = files(&d);
    assert_eq!(got.len(), 3);
    assert!(got.iter().all(|(_, b)| b.is_empty()));
}

#[test]
fn n_more_chunks_than_bytes() {
    let d = tmp("more");
    let o = run(&["-n", "5"], b"ab", &d);
    assert!(o.status.success());
    let sizes: Vec<usize> = files(&d).iter().map(|(_, b)| b.len()).collect();
    assert_eq!(sizes, vec![1, 1, 0, 0, 0]);
}

#[test]
fn nth_chunk_to_stdout() {
    let d = tmp("nth");
    let o = run(&["-n", "2/3"], b"0123456789", &d);
    assert!(o.status.success());
    assert_eq!(o.stdout, b"456");
    assert!(files(&d).is_empty());
}

#[test]
fn first_chunk_to_stdout() {
    let d = tmp("first");
    let o = run(&["-n", "1/3"], b"0123456789", &d);
    assert!(o.status.success());
    assert_eq!(o.stdout, b"0123");
}

#[test]
fn long_number_option() {
    let d = tmp("long");
    let o = run(&["--number=2/3"], b"0123456789", &d);
    assert!(o.status.success());
    assert_eq!(o.stdout, b"456");
}

#[test]
fn n_honours_suffix_options() {
    let d = tmp("suffix");
    let o = run(&["-n", "2", "-a", "3", "-d"], b"0123456789", &d);
    assert!(o.status.success());
    let got = files(&d);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].0, "x000");
    assert_eq!(got[1].0, "x001");
    assert_eq!(got[0].1.len(), 5);
    assert_eq!(got[1].1.len(), 5);
}

#[test]
fn n_from_regular_file() {
    let d = tmp("file");
    fs::write(d.join("in"), b"0123456789").unwrap();
    let o = run(&["-n", "3", "in"], b"", &d);
    assert!(o.status.success());
    let got = files(&d);
    let parts: Vec<&(String, Vec<u8>)> = got.iter().filter(|(n, _)| n.starts_with("x")).collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].1, b"0123");
}

#[test]
fn zero_chunks_is_rejected() {
    let d = tmp("zero");
    let o = run(&["-n", "0"], b"x", &d);
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid number of chunks"), "stderr: {err}");
}

#[test]
fn chunk_number_out_of_range_is_rejected() {
    let d = tmp("badk");
    let o = run(&["-n", "3/2"], b"x", &d);
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid chunk number"), "stderr: {err}");
}

#[test]
fn split_mode_cannot_be_combined() {
    let d = tmp("conflict");
    for args in [
        vec!["-b", "3", "-n", "2"],
        vec!["-n", "2", "-b", "3"],
        vec!["-l", "2", "-n", "2"],
        vec!["-n", "2", "-n", "3"],
        vec!["-l", "2", "-l", "3"],
    ] {
        let o = run(&args, b"x\ny\n", &d);
        assert!(!o.status.success(), "args {args:?} unexpectedly succeeded");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.contains("cannot split in more than one way"),
            "args {args:?} stderr: {err}"
        );
    }
}
