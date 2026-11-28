use std::ffi::CString;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "sfc-util-r10-{}-{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("dst")).unwrap();
        fs::write(dir.join("src/file"), b"new\n").unwrap();
        fs::write(dir.join("dst/file"), b"old\n").unwrap();
        Self { dir }
    }

    fn run(&self, bin: &str, args: &[&str]) -> Output {
        let mut child = Command::new(bin)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|_| panic!("failed to spawn {bin}"));
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"").unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    fn ok(&self, bin: &str, args: &[&str]) -> String {
        let out = self.run(bin, args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.dir.join(path)).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn set_mtime(path: &std::path::Path, secs: i64) {
    let c = CString::new(path.as_os_str().as_bytes()).unwrap();
    let times = [
        libc::timespec {
            tv_sec: secs,
            tv_nsec: 0,
        },
        libc::timespec {
            tv_sec: secs,
            tv_nsec: 0,
        },
    ];
    assert_eq!(
        unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0) },
        0
    );
}

#[test]
fn install_target_dir_and_no_target_dir() {
    let f = Fixture::new();
    f.ok(env!("CARGO_BIN_EXE_install"), &["-t", "dst", "src/file"]);
    assert_eq!(f.read("dst/file"), "new\n");

    let out = f.ok(
        env!("CARGO_BIN_EXE_install"),
        &["-T", "src/file", "dst/renamed"],
    );
    assert!(out.is_empty());
    assert_eq!(f.read("dst/renamed"), "new\n");
}

#[test]
fn install_preserve_timestamps() {
    let f = Fixture::new();
    set_mtime(&f.dir.join("src/file"), 1_577_934_245);
    f.ok(
        env!("CARGO_BIN_EXE_install"),
        &["-p", "src/file", "dst/new"],
    );
    assert_eq!(
        fs::metadata(f.dir.join("dst/new")).unwrap().mtime(),
        1_577_934_245
    );
}

#[test]
fn install_backup_and_verbose() {
    let f = Fixture::new();
    let out = f.ok(
        env!("CARGO_BIN_EXE_install"),
        &["-v", "-S", ".orig", "src/file", "dst/file"],
    );
    assert_eq!(out, "'src/file' -> 'dst/file'\n");
    assert_eq!(f.read("dst/file"), "new\n");
    assert_eq!(f.read("dst/file.orig"), "old\n");
}

#[test]
fn install_compare_skips_equal_file() {
    let f = Fixture::new();
    fs::write(f.dir.join("dst/same"), b"new\n").unwrap();
    fs::set_permissions(f.dir.join("dst/same"), fs::Permissions::from_mode(0o600)).unwrap();
    f.ok(
        env!("CARGO_BIN_EXE_install"),
        &["-C", "-m", "644", "src/file", "dst/same"],
    );
    assert_eq!(
        fs::metadata(f.dir.join("dst/same")).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn suffix_option_implies_backup_for_copy_commands() {
    let f = Fixture::new();
    f.ok(
        env!("CARGO_BIN_EXE_cp"),
        &["-S", ".orig", "src/file", "dst/file"],
    );
    assert_eq!(f.read("dst/file.orig"), "old\n");

    let f = Fixture::new();
    f.ok(
        env!("CARGO_BIN_EXE_mv"),
        &["--suffix=.orig", "src/file", "dst/file"],
    );
    assert_eq!(f.read("dst/file.orig"), "old\n");
}

#[test]
fn mktemp_quiet_still_reports_bad_template() {
    let f = Fixture::new();
    let out = f.run(env!("CARGO_BIN_EXE_mktemp"), &["-q", "-u", "foo.XX"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("too few X's in template"), "{stderr}");
}
