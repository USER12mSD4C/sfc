// Focused integration tests for util round 54: GNU-compatible symlink-loop
// handling in readlink/realpath canonicalization. Self-contained; no external
// tools are used to build the directory trees.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sfc-util54-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let root = fs::canonicalize(&path).unwrap();
        Self { root }
    }

    fn dir(&self, name: &str) {
        fs::create_dir_all(self.root.join(name)).unwrap();
    }

    fn link(&self, target: &str, name: &str) {
        symlink(target, self.root.join(name)).unwrap();
    }

    fn expected(&self, name: &str) -> String {
        let mut text = self.root.join(name).to_string_lossy().into_owned();
        text.push('\n');
        text
    }

    fn cwd(&self) -> &Path {
        &self.root
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn run(bin: &str, args: &[&str], cwd: &Path) -> Output {
    Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn expect(out: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!(
        out.status.code(),
        Some(code),
        "stdout: {}\nstderr: {}",
        text(&out.stdout),
        text(&out.stderr)
    );
    assert_eq!(text(&out.stdout), stdout, "stderr: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), stderr, "stdout: {}", text(&out.stdout));
}

fn two_cycle(s: &Scratch) {
    s.link("b", "a");
    s.link("a", "b");
}

fn three_cycle(s: &Scratch) {
    s.link("l2", "l1");
    s.link("l3", "l2");
    s.link("l1", "l3");
}

#[test]
fn readlink_loop_modes_report_eloop() {
    let s = Scratch::new("readlink-loop");
    two_cycle(&s);
    let bin = env!("CARGO_BIN_EXE_readlink");

    expect(&run(bin, &["-f", "a"], s.cwd()), 1, "", "");
    expect(&run(bin, &["-e", "a"], s.cwd()), 1, "", "");
    expect(&run(bin, &["-q", "-f", "a"], s.cwd()), 1, "", "");
    expect(
        &run(bin, &["-v", "-f", "a"], s.cwd()),
        1,
        "",
        "readlink: a: Too many levels of symbolic links\n",
    );
    // Default mode reports the immediate link target and never canonicalizes.
    expect(&run(bin, &["a"], s.cwd()), 0, "b\n", "");
}

#[test]
fn readlink_missing_mode_stops_at_loop_boundary() {
    let s = Scratch::new("readlink-missing");
    two_cycle(&s);
    three_cycle(&s);
    s.link("self", "self");
    s.dir("d");
    s.link("../a", "d/x");
    let bin = env!("CARGO_BIN_EXE_readlink");

    expect(&run(bin, &["-m", "a"], s.cwd()), 0, &s.expected("a"), "");
    expect(&run(bin, &["-m", "l1"], s.cwd()), 0, &s.expected("l3"), "");
    expect(
        &run(bin, &["-m", "self"], s.cwd()),
        0,
        &s.expected("self"),
        "",
    );
    expect(&run(bin, &["-m", "d/x"], s.cwd()), 0, &s.expected("b"), "");
}

#[test]
fn realpath_loop_modes_report_eloop() {
    let s = Scratch::new("realpath-loop");
    two_cycle(&s);
    three_cycle(&s);
    s.link("self", "self");
    s.dir("d");
    s.link("../a", "d/x");
    let bin = env!("CARGO_BIN_EXE_realpath");
    let eloop_a = "realpath: a: Too many levels of symbolic links\n";

    expect(&run(bin, &["a"], s.cwd()), 1, "", eloop_a);
    expect(&run(bin, &["-E", "a"], s.cwd()), 1, "", eloop_a);
    expect(&run(bin, &["-e", "a"], s.cwd()), 1, "", eloop_a);
    expect(&run(bin, &["-q", "a"], s.cwd()), 1, "", "");
    expect(
        &run(bin, &["l1"], s.cwd()),
        1,
        "",
        "realpath: l1: Too many levels of symbolic links\n",
    );
    expect(
        &run(bin, &["self"], s.cwd()),
        1,
        "",
        "realpath: self: Too many levels of symbolic links\n",
    );
    expect(
        &run(bin, &["d/x"], s.cwd()),
        1,
        "",
        "realpath: d/x: Too many levels of symbolic links\n",
    );
}

#[test]
fn realpath_strip_detects_loops_but_accepts_missing() {
    let s = Scratch::new("realpath-strip");
    two_cycle(&s);
    s.link("nowhere", "dangling");
    let bin = env!("CARGO_BIN_EXE_realpath");

    expect(
        &run(bin, &["-s", "nope"], s.cwd()),
        0,
        &s.expected("nope"),
        "",
    );
    expect(
        &run(bin, &["-s", "dangling"], s.cwd()),
        0,
        &s.expected("dangling"),
        "",
    );
    expect(
        &run(bin, &["-s", "a"], s.cwd()),
        1,
        "",
        "realpath: a: Too many levels of symbolic links\n",
    );
}

#[test]
fn realpath_missing_mode_stops_at_loop_boundary() {
    let s = Scratch::new("realpath-missing");
    two_cycle(&s);
    three_cycle(&s);
    s.link("self", "self");
    s.dir("d");
    s.link("../a", "d/x");
    let bin = env!("CARGO_BIN_EXE_realpath");

    expect(&run(bin, &["-m", "a"], s.cwd()), 0, &s.expected("a"), "");
    expect(&run(bin, &["-m", "l1"], s.cwd()), 0, &s.expected("l3"), "");
    expect(
        &run(bin, &["-m", "self"], s.cwd()),
        0,
        &s.expected("self"),
        "",
    );
    expect(&run(bin, &["-m", "d/x"], s.cwd()), 0, &s.expected("b"), "");
}

#[test]
fn canonicalization_reports_every_failing_operand() {
    let s = Scratch::new("multi-operand");
    two_cycle(&s);
    three_cycle(&s);
    let rp = env!("CARGO_BIN_EXE_realpath");
    let rl = env!("CARGO_BIN_EXE_readlink");

    expect(
        &run(rp, &["a", "l1"], s.cwd()),
        1,
        "",
        "realpath: a: Too many levels of symbolic links\n\
         realpath: l1: Too many levels of symbolic links\n",
    );
    expect(&run(rl, &["-f", "a", "l1"], s.cwd()), 1, "", "");
}

#[test]
fn non_loop_canonicalization_is_unchanged() {
    let s = Scratch::new("controls");
    fs::write(s.root.join("file"), b"data\n").unwrap();
    s.link("file", "link");
    s.link("link", "chain");
    s.link("nowhere", "dangling");
    let rl = env!("CARGO_BIN_EXE_readlink");
    let rp = env!("CARGO_BIN_EXE_realpath");

    expect(&run(rl, &["link"], s.cwd()), 0, "file\n", "");
    expect(
        &run(rl, &["-f", "chain"], s.cwd()),
        0,
        &s.expected("file"),
        "",
    );
    expect(
        &run(rl, &["-m", "dangling"], s.cwd()),
        0,
        &s.expected("nowhere"),
        "",
    );
    expect(
        &run(rp, &["-e", "chain"], s.cwd()),
        0,
        &s.expected("file"),
        "",
    );
    expect(
        &run(rp, &["-m", "missing/deep"], s.cwd()),
        0,
        &s.expected("missing/deep"),
        "",
    );
    expect(
        &run(rp, &["--relative-to=.", "file"], s.cwd()),
        0,
        "file\n",
        "",
    );
}
