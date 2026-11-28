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
            "sfc-r14-{}-{}",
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
fn builtin_options_and_attributes() {
    let f = Fixture::new();
    assert_eq!(f.stdout("declare -t x=1; declare -p x"), "declare -t x=\"1\"\n");
    assert_eq!(f.stdout("printf -- \"%s\\n\" hi"), "hi\n");
    assert_eq!(f.stdout("compgen -W \"a b c\" a"), "a\n");
    assert_eq!(f.run("complete -p echo 2>/dev/null; echo rc=$?").status.code(), Some(0));
    assert!(f.stdout("help echo 2>/dev/null | head -1").contains("echo:"));
    assert_eq!(f.stdout("umask -S"), "u=rwx,g=rx,o=rx\n");
    assert_eq!(f.stdout("set +o | grep -c pipefail"), "1\n");
    let out = f.run("sleep 5 & jobs | wc -c; kill %1 2>/dev/null; wait 2>/dev/null; echo done");
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("43\ndone"));
}

#[test]
fn mapfile_traps_and_expansion() {
    let f = Fixture::new();
    assert_eq!(f.stdout("mapfile -n 2 arr < data; echo ${arr[*]}"), "a b\n");
    let exit_out = f.run("trap \"echo EXIT:\\$?\" EXIT; exit 3");
    assert_eq!(exit_out.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&exit_out.stdout), "EXIT:3\n");
    assert_eq!(
        f.stdout("printf \"return 5\\n\" >s.sh; source s.sh; echo rc=$?"),
        "rc=5\n"
    );
    assert!(f.stdout("f(){ :; }; command -V f").contains("f ()"));
    assert_eq!(f.stdout("x=abc; echo ${x/b/[&]}"), "a[b]c\n");
    let out = f.run("select x in one two; do echo \"$x\"; break; done </dev/null; echo rc=$?");
    assert_eq!(out.status.code(), Some(0));
}
