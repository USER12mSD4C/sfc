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
            "sfc-r11-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("data"), "alpha 1\nalpha 2\nbeta 3\n").unwrap();
        fs::write(dir.join("one"), "x\n").unwrap();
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
fn assoc_literals_and_array_arithmetic() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("declare -A m=([x]=1 [y]=2); echo ${m[x]} ${m[y]} ${#m[@]}"),
        "1 2 2\n"
    );
    let declared = f.stdout("declare -A m=([b]=2 [a]=1); declare -p m");
    assert!(declared.starts_with("declare -A m="));
    assert!(declared.contains("[a]=\"1\""));
    assert!(declared.contains("[b]=\"2\""));
    assert_eq!(
        f.stdout("a=(1 2 3); i=1; ((a[i]++)); echo ${a[*]}"),
        "1 3 3\n"
    );
    assert_eq!(f.stdout("a=(1 2); a[0]+=5; echo ${a[*]}"), "15 2\n");
}

#[test]
fn declare_attributes_and_expansions() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("export X=1; declare +x X; declare -p X"),
        "declare -- X=\"1\"\n"
    );
    assert_eq!(f.stdout("declare -c X=abc; echo \"$X\""), "Abc\n");
    assert_eq!(
        f.stdout("x='a\\tb'; printf \"%s\\n\" \"${x@E}\""),
        "a\tb\n"
    );
    let array_a = f.stdout("a=(x y); echo ${a@A}");
    assert!(array_a.contains("declare -a a='x'"));
}

#[test]
fn no_exec_and_outside_loop_control() {
    let f = Fixture::new();
    let out = f.run("set -n; echo should_not_print; set +n; echo ok");
    // Like GNU bash -c, the whole string is one parse unit: once `set -n`
    // runs, even the later `set +n` is skipped.
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    assert!(out.status.success());
    assert_eq!(f.stdout("return 2>/dev/null; echo rc=$?"), "rc=2\n");
    assert_eq!(f.stdout("break 2>/dev/null; echo rc=$?"), "rc=0\n");
    assert_eq!(f.stdout("continue 2>/dev/null; echo rc=$?"), "rc=0\n");
}

#[test]
fn printf_test_and_read_gaps() {
    let f = Fixture::new();
    assert_eq!(f.stdout("printf \"%(%Y-%m-%d)T\\n\" 0"), "1970-01-01\n");
    assert_eq!(f.stdout("printf \"%b\\n\" \"\\\\101\""), "A\n");
    assert_eq!(f.stdout("set -o nounset; test -o nounset; echo rc=$?"), "rc=0\n");
    assert_eq!(f.stdout("exec 3<data; read -r -u 3 line; echo \"$line\""), "alpha 1\n");
}
