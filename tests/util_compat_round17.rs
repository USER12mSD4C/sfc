use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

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
    let dir = std::env::temp_dir().join(format!("sfc-round17-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn checksum_tag_and_binary_markers() {
    let tagged = run("md5sum", &["--tag"], b"abc", None);
    assert_eq!(
        stdout(&tagged),
        "MD5 (-) = 900150983cd24fb0d6963f7d28e17f72\n"
    );

    let dir = tmp("checksum");
    fs::write(dir.join("f"), b"abc").unwrap();
    let binary = run("sha256sum", &["--binary", "f"], b"", Some(&dir));
    assert_eq!(
        stdout(&binary),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *f\n"
    );
    let text = run("sha256sum", &["--text", "f"], b"", Some(&dir));
    assert_eq!(
        stdout(&text),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  f\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stat_fifo_type_is_lowercase() {
    let dir = tmp("stat-fifo");
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::FileTypeExt;

        extern "C" {
            fn mkfifo(path: *const std::os::raw::c_char, mode: u32) -> i32;
        }

        let fifo = dir.join("pipe");
        let path = CString::new(fifo.as_os_str().as_bytes()).unwrap();
        let rc = unsafe { mkfifo(path.as_ptr(), 0o600) };
        assert_eq!(rc, 0, "mkfifo failed");
        assert!(fs::metadata(&fifo).map(|m| m.file_type().is_fifo()).unwrap_or(false));
    }
    let out = run("stat", &["-c", "%F", "pipe"], b"", Some(&dir));
    assert_eq!(stdout(&out), "fifo\n");

    let _ = fs::remove_dir_all(&dir);
}
