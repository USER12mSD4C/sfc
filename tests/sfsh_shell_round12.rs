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
            "sfc-r12-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("data"), "a\nb\nc\n").unwrap();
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
fn declare_and_unset_builtins() {
    let f = Fixture::new();
    assert_eq!(f.stdout("f(){ :; }; declare -F | grep -c f"), "1\n");
    assert!(f.stdout("f(){ echo hi; }; declare -f f").starts_with("f () "));
    assert_eq!(f.stdout("f(){ :; }; readonly -f f; declare -F f"), "f\n");
    assert_eq!(
        f.stdout("f(){ local x=1; local -p x; }; f"),
        "declare -- x=\"1\"\n"
    );
    assert_eq!(
        f.stdout("declare -n r=x; x=1; unset -n r; echo ${r:-none}"),
        "none\n"
    );
}

#[test]
fn mapfile_alias_and_exec() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("exec 3<data; mapfile -u 3 -t arr; echo ${arr[*]}"),
        "a b c\n"
    );
    assert_eq!(f.stdout("alias x=echo; alias -p | grep x="), "alias x='echo'\n");
    let out = f.run("alias ll='echo hi'; ll there");
    assert_eq!(out.status.code(), Some(127));
    assert_eq!(
        f.stdout("shopt -s expand_aliases; alias ll='echo hi'; ll there"),
        "hi there\n"
    );
    assert_eq!(f.stdout("exec -a myname /usr/bin/echo hi"), "hi\n");
    assert_eq!(f.stdout("enable -a | grep -c echo"), "1\n");
}

#[test]
fn traps_and_arithmetic() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("set -o functrace; trap 'echo ERR:$LINENO' ERR; f(){ false; }; f; echo done"),
        "ERR:1\ndone\n"
    );
    assert!(f
        .stdout("trap 'echo A' USR1; trap 'echo B' USR1; trap -p USR1")
        .contains("SIGUSR1"));
    let out = f.run("echo $((1.5))");
    assert_ne!(out.status.code(), Some(0));
}

#[test]
fn parameter_expansions_and_regex() {
    let f = Fixture::new();
    let out = f.run("set --; echo $#; echo ${@:-none}");
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("0\n"));
    assert_eq!(f.stdout("x=abcdef; n=2; echo ${x:$n:2}"), "cd\n");
    assert_eq!(
        f.stdout("x=abcabc; p=b; r=X; echo ${x//$p/$r}"),
        "aXcaXc\n"
    );
    assert_eq!(f.stdout("a=(x y); n=a; echo ${!n}"), "x\n");
    assert_eq!(
        f.stdout("x=abc123; [[ $x =~ ([a-z]+)([0-9]+) ]]; echo ${BASH_REMATCH[1]} ${BASH_REMATCH[2]}"),
        "abc 123\n"
    );
}
