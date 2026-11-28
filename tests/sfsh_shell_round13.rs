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
            "sfc-r13-{}-{}",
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
fn integer_attribute_and_shell_arrays() {
    let f = Fixture::new();
    assert_eq!(f.stdout("declare -i x=5; x+=2; echo $x"), "7\n");
    assert_eq!(f.stdout("f(){ echo ${FUNCNAME[0]}; }; f"), "f\n");
    assert_eq!(f.stdout("f(){ echo ${BASH_LINENO[0]}; }; f"), "1\n");
    let out = f.run("r=$RANDOM; [ \"$r\" -ge 0 ] && [ \"$r\" -le 32767 ]; echo rc=$?");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "rc=0\n");
}

#[test]
fn prompt_expansion_and_redirection() {
    let f = Fixture::new();
    assert_eq!(f.stdout("x=\"\\e[1m\"; printf %s \"${x@P}\" | od -An -tx1 | tr -d ' \\n'"), "1b5b316d");
    let script = "set -o noclobber; echo x >out 2>/dev/null; echo rc=$?; echo y >|out; cat out";
    assert_eq!(f.stdout(script), "rc=0\ny\n");
}

#[test]
fn eval_and_return_trap() {
    let f = Fixture::new();
    assert_eq!(f.stdout("eval \"x=1\" \"echo \\\\$x\""), "\\\n");
    assert_eq!(
        f.stdout("f(){ echo in; }; trap \"echo ret\" RETURN; f"),
        "in\n"
    );
    assert_eq!(
        f.stdout("f(){ echo in; }; set -o functrace; trap \"echo ret\" RETURN; f"),
        "in\nret\n"
    );
}
