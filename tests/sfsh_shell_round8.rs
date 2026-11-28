use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture(std::path::PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sfsh-r8-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"a\n").unwrap();
        Self(dir)
    }

    fn run(&self, script: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
            .arg("-c")
            .arg(script)
            .current_dir(&self.0)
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
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn locale_quote_behaves_like_double_quote() {
    let f = Fixture::new();
    assert_eq!(f.stdout(r#"printf '%s' $"a\tb""#), "a\\tb");
    assert_eq!(f.stdout(r#"echo $"\u0041""#), "\\u0041\n");
}

#[test]
fn cond_v_checks_indexed_array_element() {
    let f = Fixture::new();
    assert_eq!(f.stdout("a=(x y); [[ -v a[1] ]] && echo yes"), "yes\n");
    assert_eq!(f.stdout("a=(x y); [[ -v a[2] ]] || echo no"), "no\n");
}

#[test]
fn nocaseglob_is_case_insensitive() {
    let f = Fixture::new();
    assert_eq!(f.stdout("shopt -s nocaseglob; echo A*"), "a.txt\n");
}

#[test]
fn failglob_aborts_script() {
    let f = Fixture::new();
    let out = f.run("shopt -s failglob; echo nomatch*; echo after");
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no match"));
}

#[test]
fn extglob_matches_after_shopt() {
    let f = Fixture::new();
    assert_eq!(f.stdout("shopt -s extglob; eval 'echo @(a|b).txt'"), "a.txt\n");
}

#[test]
fn mapfile_origin_leaves_no_leading_hole() {
    let f = Fixture::new();
    assert_eq!(
        f.stdout("mapfile -t -O 1 a <<< x; echo ${#a[@]}:${a[1]}:${a[@]}"),
        "1:x:x\n"
    );
}
