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
            "sfc-r15-{}-{}",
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
fn read_options_and_escapes() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("printf 'a b c\\n' | { read -ra a; echo ${a[1]}; }"),
        "b\n"
    );
    assert_eq!(
        f.stdout("printf 'hi\\n' | { read -t 1 x; echo \"$x\"; }"),
        "hi\n"
    );
    assert_eq!(
        f.stdout("printf 'a\\\\b\\n' | { read x; printf %s \"$x\"; }"),
        "ab"
    );
}

#[test]
fn mapfile_null_delimiter() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("printf 'a\\0b\\0' | { mapfile -d '' arr; echo ${arr[*]}; }"),
        "a b\n"
    );
}

#[test]
fn parameter_k_transform() {
    let f = Fixture::new();
    assert_eq!(f.stdout("x=1; echo ${x@K}"), "'1'\n");
    assert_eq!(f.stdout("x='a b'; echo ${x@K}"), "'a b'\n");
}

#[test]
fn wait_n_reports_pid() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("sleep 0.01 & wait -n -p v; test -n \"$v\" && echo set"),
        "set\n"
    );
}

#[test]
fn jobs_options() {
    let f = Fixture::new();
    let out = f.run("sleep 5 & jobs -p | wc -l; kill %1 2>/dev/null; wait 2>/dev/null; echo done");
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("1\ndone"));
    let out = f.run("sleep 5 & jobs -l | wc -l; kill %1 2>/dev/null; wait 2>/dev/null; echo done");
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("1\ndone"));
}

#[test]
fn bind_query_abort() {
    let f = Fixture::new();
    let out = f.stdout("bind -q abort 2>/dev/null | head -1");
    assert!(out.contains("abort can be invoked via"), "got {:?}", out);
}

#[test]
fn coproc_reads_output() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("coproc { echo hi; }; cat <&${COPROC[0]}; echo rc=$?"),
        "hi\nrc=0\n"
    );
}

#[test]
fn trap_signal_in_subshell_does_not_panic() {
    let f = Fixture::new();
    let out = f.run("trap 'echo T' USR1; (kill -USR1 $$; sleep 0.01); echo done");
    assert!(out.status.success(), "rc={:?}", out.status.code());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "T\ndone\n");
}

#[test]
fn debug_trap_fires_for_function() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("set -T; trap 'echo D' DEBUG; f(){ echo in; }; f"),
        "D\nD\nD\nin\n"
    );
}
