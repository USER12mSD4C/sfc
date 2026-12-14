use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin(name: &str) -> String {
    match name {
        "sfsh" => env!("CARGO_BIN_EXE_sfsh").to_string(),
        other => panic!("no test binary mapping for {other}"),
    }
}

fn run(name: &str, args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn {name}: {e}"));
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(result: &Output) -> String {
    String::from_utf8_lossy(&result.stdout).into_owned()
}

fn stderr(result: &Output) -> String {
    String::from_utf8_lossy(&result.stderr).into_owned()
}

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sfc-util-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, data: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data).unwrap();
        path
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn echo_and_printf_flags() {
    let d = Sandbox::new("builtins");
    let sfsh = bin("sfsh");
    let out = Command::new(&sfsh)
        .args(["-c", r"echo -e 'a\tb'"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "a\tb\n");

    let out = Command::new(&sfsh)
        .args(["-c", r"printf '%s|%d|%05d|%x\n' hi 7 42 255"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "hi|7|00042|ff\n");

    let out = Command::new(&sfsh)
        .args(["-c", r"printf '%.2f\n' 3.14159"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "3.14\n");
}

#[test]
fn gentoo_script_does_not_mask_unreplaced_packages() {
    let script = fs::read_to_string("scripts/install_gentoo.sh").unwrap();
    assert!(
        !script.contains("sys-process/procps::gentoo"),
        "procps must not be masked: sfc has no ps/top/free"
    );
    assert!(
        !script.contains("sys-process/psmisc::gentoo"),
        "psmisc must not be masked: sfc has no fuser/pstree"
    );
}

#[test]
fn all_install_scripts_link_sfsh_applets() {
    for name in ["install_gentoo.sh", "install_arch.sh", "install_fedora.sh"] {
        let script = fs::read_to_string(format!("scripts/{name}")).unwrap();
        assert!(script.contains("sfsh"), "{name} does not reference sfsh");
        assert!(
            script.contains("true") && script.contains("false") && script.contains("echo"),
            "{name} does not install the core sfsh applets"
        );
    }
}
