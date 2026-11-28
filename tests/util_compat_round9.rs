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
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sfc-util-r9-{}-{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn run(&self, bin: &str, args: &[&str], input: &[u8]) -> Output {
        let mut child = Command::new(bin)
            .args(args)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|_| panic!("failed to spawn {bin}"));
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input).unwrap();
        drop(stdin);
        child.wait_with_output().unwrap()
    }

    fn stdout(&self, bin: &str, args: &[&str], input: &[u8]) -> String {
        let out = self.run(bin, args, input);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn shuf_random_source_matches_gnu() {
    let f = Fixture::new();
    fs::write(f.dir.join("rand"), b"1\n".repeat(64)).unwrap();
    let src = f.dir.join("rand").to_string_lossy().into_owned();
    let out = f.stdout(
        env!("CARGO_BIN_EXE_shuf"),
        &["--random-source", &src],
        b"1\n2\n3\n4\n5\n",
    );
    assert_eq!(out, "5\n3\n1\n4\n2\n");
}

#[test]
fn sort_stable_preserves_input_order_for_equal_keys() {
    let f = Fixture::new();
    let input = b"b x2\nb x1\na x2\na x1\n";
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_sort"), &["-s", "-k1,1"], input),
        "a x2\na x1\nb x2\nb x1\n"
    );
    assert_eq!(
        f.stdout(
            env!("CARGO_BIN_EXE_sort"),
            &["--stable", "--key=1,1"],
            input,
        ),
        "a x2\na x1\nb x2\nb x1\n"
    );
    assert_eq!(
        f.stdout(env!("CARGO_BIN_EXE_sort"), &["-k1,1"], input),
        "a x1\na x2\nb x1\nb x2\n"
    );
}
