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
        "sfc-r22-{name}-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a"), "one\ntwo\nthree\n").unwrap();
    dir
}

#[test]
fn date_file_env_and_cksum() {
    let dir = tmp("date-env");
    fs::write(dir.join("dates"), "2020-01-02 03:04:05\n").unwrap();
    assert_eq!(
        stdout(&run("date", &["-u", "-f", "dates", "+%F"], b"", Some(&dir))),
        "2020-01-02\n"
    );

    let out = run("env", &["--chdir=sub", "pwd"], b"", Some(&dir));
    let text = stdout(&out);
    assert!(text.trim_end().ends_with("/sub"));

    assert_eq!(
        stdout(&run("env", &["-S", "FOO=bar echo hi"], b"", Some(&dir))),
        "hi\n"
    );

    assert_eq!(
        stdout(&run(
            "cksum",
            &["--algorithm=sha256"],
            b"abc",
            Some(&dir)
        )),
        "SHA256 (-) = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn install_user_and_group() {
    let dir = tmp("install");
    let uid = String::from_utf8(Command::new("id").arg("-u").output().unwrap().stdout)
        .unwrap()
        .trim()
        .to_string();
    let gid = String::from_utf8(Command::new("id").arg("-g").output().unwrap().stdout)
        .unwrap()
        .trim()
        .to_string();
    let ou = uid.as_str();
    let og = gid.as_str();
    stdout(&run(
        "install",
        &["-o", ou, "-g", og, "-m", "640", "a", "b"],
        b"",
        Some(&dir),
    ));
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(dir.join("b")).unwrap();
    assert_eq!(meta.mode() & 0o777, 0o640);
    assert_eq!(meta.uid().to_string(), uid);
    assert_eq!(meta.gid().to_string(), gid);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ls_new_formatting_options() {
    let dir = tmp("ls");
    let _ = Command::new("touch")
        .args(["-d", "2020-01-02 03:04:05", "a"])
        .current_dir(&dir)
        .status();
    fs::create_dir(dir.join("zdir")).unwrap();
    fs::write(dir.join("afile"), b"").unwrap();
    fs::write(dir.join("a b"), b"").unwrap();

    let full = stdout(&run("ls", &["-l", "--full-time", "a"], b"", Some(&dir)));
    assert!(full.contains("2020-01-02 03:04:05."));
    let styled = stdout(&run("ls", &["-l", "--time-style=+%Y", "a"], b"", Some(&dir)));
    assert!(styled.contains(" 2020 a"));
    let grouped = stdout(&run("ls", &["--group-directories-first", "-1"], b"", Some(&dir)));
    assert!(grouped.find("zdir").unwrap() < grouped.find("afile").unwrap());
    let quoted = stdout(&run("ls", &["--quoting-style=shell-always", "-1"], b"", Some(&dir)));
    assert!(quoted.contains("'a b'"));
    let _ = stdout(&run("ls", &["-U", "-1"], b"", Some(&dir)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tac_head_tail_and_wc() {
    let dir = tmp("text");
    assert_eq!(stdout(&run("tac", &["-b"], b"abc", Some(&dir))), "abc");
    assert_eq!(stdout(&run("tac", &["-s,"], b"a,b,c", Some(&dir))), "cb,a,");
    assert_eq!(run("head", &["-z", "-n", "1"], b"a\0b\0", Some(&dir)).stdout, b"a\0");
    assert_eq!(run("tail", &["-z", "-n", "1"], b"a\0b\0", Some(&dir)).stdout, b"b\0");
    assert_eq!(stdout(&run("wc", &["-m"], "é\n".as_bytes(), Some(&dir))), "2\n");
    fs::write(dir.join("list"), b"a\0").unwrap();
    assert_eq!(
        stdout(&run("wc", &["-l", "--files0-from=list"], b"", Some(&dir))),
        "3 a\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn comm_total_uptime_and_base32() {
    let dir = tmp("misc");
    fs::write(dir.join("x"), "a\nb\n").unwrap();
    fs::write(dir.join("y"), "b\nc\n").unwrap();
    assert_eq!(
        stdout(&run("comm", &["--total", "x", "y"], b"", Some(&dir))),
        "a\n\t\tb\n\tc\n1\t1\t1\ttotal\n"
    );
    let since = stdout(&run("uptime", &["-s"], b"", Some(&dir)));
    let since = since.trim_end();
    assert_eq!(since.len(), 19, "unexpected uptime -s output: {since:?}");
    assert_eq!(since.as_bytes()[4], b'-');
    assert_eq!(since.as_bytes()[7], b'-');
    assert_eq!(since.as_bytes()[10], b' ');
    assert_eq!(since.as_bytes()[13], b':');
    assert_eq!(since.as_bytes()[16], b':');

    let out = run("base32", &["-di"], b"MFRGG===GARBAGE", Some(&dir));
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("invalid input"), "unexpected stderr: {err}");
    let _ = fs::remove_dir_all(&dir);
}
