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
            "sfc-r10-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn run(&self, script: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
            .arg("-c")
            .arg(script)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"").unwrap();
        child.wait_with_output().unwrap()
    }

    fn stdout(&self, script: &str) -> String {
        let out = self.run(script);
        assert!(
            out.status.success(),
            "script failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn trap_p_lists_requested_traps() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("trap 'echo hi' EXIT; trap -p EXIT"),
        "trap -- 'echo hi' EXIT\nhi\n"
    );
}

#[test]
fn lastpipe_runs_final_command_in_shell() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("shopt -s lastpipe; printf 'a\\n' | read v; echo \"[$v]\""),
        "[a]\n"
    );
}

#[test]
fn cdable_vars_resolves_and_prints_path() {
    let f = Fixture::new();
    let dir = f.dir.to_string_lossy();
    assert_eq!(
        f.stdout(&format!("shopt -s cdable_vars; d={dir:?}; cd d; pwd")),
        format!("{dir}\n{dir}\n")
    );
}

#[test]
fn noclobber_refuses_to_overwrite() {
    let f = Fixture::new();
    fs::write(f.dir.join("data"), b"orig\n").unwrap();
    let out = f.run("set -o noclobber; echo x > data; echo rc=$?; cat data");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "rc=1\norig\n");
    assert_eq!(fs::read_to_string(f.dir.join("data")).unwrap(), "orig\n");
}

#[test]
fn array_element_operations_apply_per_element() {
    let f = Fixture::new();
    assert_eq!(f.stdout("a=(abc abd); echo ${a[@]/b/X}"), "aXc aXd\n");
    assert_eq!(f.stdout("a=(0 1 2 3 4); echo ${a[@]:1:2}"), "1 2\n");
}
