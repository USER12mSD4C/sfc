use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sfc-t11-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("one"), "foo\nbar\n").unwrap();
        Self { dir }
    }

    fn run(&self, exe: &str, args: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(exe)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap()
    }
}

#[test]
fn awk_begin_exit_runs_end_with_status() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_awk"), &["BEGIN{exit 3} END{print \"end\"}"], b"");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "end\n");
    assert_eq!(out.status.code(), Some(3));
}

#[test]
fn awk_beginfile_runs_per_file() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_awk"), &["BEGINFILE{print \"bf\",FILENAME} {print}", "one"], b"");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "bf one\nfoo\nbar\n");
}

#[test]
fn sed_execute_and_ignore_case_address() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_sed"), &["e echo HI"], b"a\n");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "HI\na\n");
    let out = f.run(env!("CARGO_BIN_EXE_sed"), &["/a/I s/./X/"], b"A\nb\n");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "X\nb\n");
}

#[test]
fn grep_perl_noncap_and_inline_flag() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_grep"), &["-P", "(?:a)b"], b"ab\n");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ab\n");
    let out = f.run(env!("CARGO_BIN_EXE_grep"), &["-P", "(?i)abc"], b"ABC\n");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ABC\n");
}

#[test]
fn grep_empty_pattern_file_is_no_match() {
    let f = Fixture::new();
    fs::write(f.dir.join("pat"), "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_grep"))
        .args(["-f", "pat", "-c"])
        .current_dir(&f.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(b"a\n")?;
            c.wait_with_output()
        })
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}
