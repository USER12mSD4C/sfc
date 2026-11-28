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
        "sfc-r24-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a"), "a\nb\nc\n").unwrap();
    fs::write(dir.join("nums"), "1\n2\n3\n").unwrap();
    dir
}

#[test]
fn copy_move_and_list_options() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tmp("cp-mv-ls");
    fs::set_permissions(dir.join("a"), fs::Permissions::from_mode(0o700)).unwrap();
    stdout(&run(
        "cp",
        &["--no-preserve=mode", "a", "b"],
        b"",
        Some(&dir),
    ));
    let mode = fs::metadata(dir.join("b")).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o644);

    fs::write(dir.join("b"), "old\n").unwrap();
    let out = run("mv", &["-ni", "a", "b"], b"no\n", Some(&dir));
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(fs::read(dir.join("b")).unwrap(), b"old\n");

    let list = stdout(&run("ls", &["-l", "--time=atime", "a"], b"", Some(&dir)));
    assert!(list.contains(" a\n"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn date_and_printenv() {
    let dir = tmp("date");
    assert_eq!(
        stdout(&run(
            "date",
            &["-d", "2020-01-02 03:04:05 UTC", "-u", "+%F"],
            b"",
            Some(&dir)
        )),
        "2020-01-02\n"
    );
    let iso = stdout(&run("date", &["-u", "-Is"], b"", Some(&dir)));
    let iso = iso.trim_end();
    assert_eq!(iso.len(), 25, "unexpected iso date: {iso:?}");
    assert_eq!(iso.as_bytes()[10], b'T');

    let out = run("printenv", &["-0", "PATH"], b"", Some(&dir));
    assert!(out.status.success());
    assert!(!out.stdout.contains(&b'\n'));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sort_and_uniq_modes() {
    let dir = tmp("sort-uniq");
    assert_eq!(
        stdout(&run("sort", &["-M"], b"Jan\nMar\nFeb\n", Some(&dir))),
        "Jan\nFeb\nMar\n"
    );
    assert!(run("sort", &["-R"], b"a\nb\nc\n", Some(&dir))
        .status
        .success());
    assert_eq!(
        stdout(&run("uniq", &["--group"], b"a\na\nb\n", Some(&dir))),
        "a\na\n\nb\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
