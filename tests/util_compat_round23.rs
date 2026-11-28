use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn run(bin: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    let mut cmd = Command::new(bin_path);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .and_then(|mut child| {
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

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sfc-r23-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("words"), "alpha\nbeta\ngamma\n").unwrap();
    fs::write(dir.join("nums"), "1 one\n2 two\n3 three\n").unwrap();
    let _ = std::os::unix::fs::symlink("words", dir.join("link"));
    dir
}

fn names(dir: &Path, prefix: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(prefix))
        .collect();
    out.sort();
    out
}

#[test]
fn sort_debug_df_du_numfmt() {
    let dir = tmp("misc");
    let debug = run("sort", &["--debug"], b"b\na\n", Some(&dir));
    assert!(debug.status.success());
    assert!(!debug.stderr.is_empty());

    let total = stdout(&run("df", &["--total", "-P", "."], b"", Some(&dir)));
    assert!(total.lines().any(|line| line.starts_with("total")));
    let output = stdout(&run("df", &["--output=source,size,used", "."], b"", Some(&dir)));
    assert!(output.starts_with("Filesystem     1K-blocks      Used\n"));

    let deref = stdout(&run("du", &["-L", "-s", "link"], b"", Some(&dir)));
    assert!(deref.starts_with("4\t"));
    assert!(deref.ends_with("\tlink\n"));

    let invalid = stdout(&run("numfmt", &["--to=si", "--invalid=ignore"], b"abc\n", Some(&dir)));
    assert_eq!(invalid, "abc\n");
    let header = stdout(&run(
        "numfmt",
        &["--header=1", "--field=2", "--to=iec"],
        b"x 1024\n",
        Some(&dir),
    ));
    assert_eq!(header, "x 1024\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn od_trace_split_and_seq() {
    let dir = tmp("od-split");
    let traced = stdout(&run("od", &["-An", "-tx1z"], b"a\0b", Some(&dir)));
    assert!(traced.contains("61 00 62"));
    assert!(traced.contains(">a.b<"));

    stdout(&run(
        "split",
        &["-l", "1", "--additional-suffix=.txt", "words", "part"],
        b"",
        Some(&dir),
    ));
    assert_eq!(names(&dir, "part"), vec!["partaa.txt", "partab.txt", "partac.txt"]);
    for n in names(&dir, "part") {
        let _ = fs::remove_file(dir.join(n));
    }
    stdout(&run("split", &["-n", "l/3", "words", "part"], b"", Some(&dir)));
    assert_eq!(names(&dir, "part"), vec!["partaa", "partab", "partac"]);
    for n in names(&dir, "part") {
        let _ = fs::remove_file(dir.join(n));
    }
    stdout(&run("split", &["-n", "r/3", "words", "part"], b"", Some(&dir)));
    assert_eq!(names(&dir, "part"), vec!["partaa", "partab", "partac"]);

    assert_eq!(stdout(&run("seq", &["-0", "1"], b"", Some(&dir))), "-0\n1\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tty_nproc_basename_dirname_pr() {
    let dir = tmp("misc2");
    let tty = run("tty", &["-s"], b"", Some(&dir));
    assert_eq!(tty.status.code(), Some(1));
    assert!(tty.stdout.is_empty());

    let all: usize = stdout(&run("nproc", &["--all"], b"", Some(&dir)))
        .trim()
        .parse()
        .unwrap();
    let ignore: usize = stdout(&run("nproc", &["--ignore=1"], b"", Some(&dir)))
        .trim()
        .parse()
        .unwrap();
    assert_eq!(ignore, all - 1);

    let base = run("basename", &["-z", "a/b", "c/d"], b"", Some(&dir));
    assert_eq!(base.stdout, b"b\0");
    let dirname = run("dirname", &["-z", "a/b", "c/d"], b"", Some(&dir));
    assert_eq!(dirname.stdout, b"a\0c\0");

    let o = stdout(&run("pr", &["-t", "-o", "3"], b"a\tb\n", Some(&dir)));
    assert_eq!(o, "   a\tb\n");
    let e = stdout(&run("pr", &["-t", "-e"], b"a\tb\n", Some(&dir)));
    assert_eq!(e, "a       b\n");
    let _ = fs::remove_dir_all(&dir);
}
