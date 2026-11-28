use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin(name: &str) -> String {
    env!("CARGO_BIN_EXE_grep")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{name}"))
        .unwrap()
}

fn run(name: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let mut cmd = Command::new(bin(name));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn sorted(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s.lines().map(str::to_string).collect();
    v.sort();
    v
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-text-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup_tree(dir: &Path) {
    fs::create_dir_all(dir.join("sub/deep")).unwrap();
    fs::write(dir.join("a.txt"), "hello world\nfoo bar\nHELLO there\ncat dog\n").unwrap();
    fs::write(dir.join("b.log"), "foo one\nfoo two\nbar three\n").unwrap();
    fs::write(dir.join("sub/c.txt"), "nested foo\n").unwrap();
    fs::write(dir.join("sub/deep/d.log"), "deep foo\n").unwrap();
}

#[test]
fn grep_matches_gnu_core_flags() {
    let dir = tmp("grep");
    setup_tree(&dir);
    assert_eq!(out(&run("grep", &["hello", "a.txt"], b"", Some(&dir))), "hello world\n");
    assert_eq!(
        out(&run("grep", &["-i", "hello", "a.txt"], b"", Some(&dir))),
        "hello world\nHELLO there\n"
    );
    assert_eq!(
        out(&run("grep", &["-E", "foo|cat", "a.txt"], b"", Some(&dir))),
        "foo bar\ncat dog\n"
    );
    assert_eq!(
        out(&run("grep", &["-E", "-i", "HELLO|cat", "a.txt"], b"", Some(&dir))),
        "hello world\nHELLO there\ncat dog\n"
    );
    assert_eq!(out(&run("grep", &["-F", "foo bar", "a.txt"], b"", Some(&dir))), "foo bar\n");
    assert_eq!(out(&run("grep", &["-c", "foo", "b.log"], b"", Some(&dir))), "2\n");
    assert_eq!(out(&run("grep", &["-n", "foo", "b.log"], b"", Some(&dir))), "1:foo one\n2:foo two\n");
    assert_eq!(out(&run("grep", &["-o", "o.", "a.txt"], b"", Some(&dir))), "o \nor\noo\nog\n");
    let a = run("grep", &["-r", "--include=*.txt", "foo", "."], b"", Some(&dir));
    assert_eq!(
        sorted(&out(&a)),
        vec!["./a.txt:foo bar", "./sub/c.txt:nested foo"]
    );
    let b = run("grep", &["-r", "--exclude-dir=deep", "foo", "."], b"", Some(&dir));
    assert_eq!(
        sorted(&out(&b)),
        vec![
            "./a.txt:foo bar",
            "./b.log:foo one",
            "./b.log:foo two",
            "./sub/c.txt:nested foo"
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn grep_context_and_null_data() {
    let dir = tmp("grep-ctx");
    fs::write(dir.join("ctx"), "a\nfoo\nb\nc\ntail\n").unwrap();
    fs::write(dir.join("nul"), b"a\0foo\0b\0").unwrap();
    assert_eq!(
        out(&run("grep", &["-B1", "-A2", "foo", "ctx"], b"", Some(&dir))),
        "a\nfoo\nb\nc\n"
    );
    let o = run("grep", &["-z", "foo", "nul"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "foo\0");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_substitution_addresses_and_hold() {
    let o = run("sed", &["s/one/X/"], b"one two\nthree one\n", None);
    assert_eq!(out(&o), "X two\nthree X\n");
    let o = run("sed", &["-n", "s/o/O/gp"], b"foo boo\n", None);
    assert_eq!(out(&o), "fOO bOO\n");
    let o = run("sed", &["2d"], b"one\ntwo\nthree\n", None);
    assert_eq!(out(&o), "one\nthree\n");
    let o = run("sed", &["1h;2G"], b"apple\nbanana\ncherry\n", None);
    assert_eq!(out(&o), "apple\nbanana\napple\ncherry\n");
    let o = run("sed", &["-E", "s/(one|two)/X/g"], b"one two\n", None);
    assert_eq!(out(&o), "X X\n");
    let o = run("sed", &["y/abc/XYZ/"], b"abc\n", None);
    assert_eq!(out(&o), "XYZ\n");
}

#[test]
fn sed_in_place_edits_file() {
    let dir = tmp("sed-inplace");
    let f = dir.join("f");
    fs::write(&f, "one two\n").unwrap();
    let file = f.to_string_lossy().into_owned();
    let o = run("sed", &["-i", "s/one/X/", &file], b"", None);
    assert!(o.status.success());
    assert_eq!(fs::read_to_string(&f).unwrap(), "X two\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_fields_builtins_and_control_flow() {
    let dir = tmp("awk");
    fs::write(dir.join("d"), "a 1 10\nb 2 20\nc 3 30\n").unwrap();
    let o = run("awk", &["{print $1, $3}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "a 10\nb 20\nc 30\n");
    let o = run("awk", &["NR==2 {print FNR, NR, $2}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "2 2 2\n");
    let o = run("awk", &["BEGIN{print 9/3, 3<=4, 4>=5, 2!=3}"], b"", None);
    assert_eq!(out(&o), "3 1 0 1\n");
    let o = run("awk", &["BEGIN{print \"ab\" \"cd\", 1 2}"], b"", None);
    assert_eq!(out(&o), "abcd 12\n");
    let o = run("awk", &["BEGIN{n=split(\"a,b,c\",arr,\",\"); print n, arr[2]}"], b"", None);
    assert_eq!(out(&o), "3 b\n");
    let o = run("awk", &["BEGIN{a[\"x\"]=1; print (\"x\" in a); delete a[\"x\"]; print (\"x\" in a)}"], b"", None);
    assert_eq!(out(&o), "1\n0\n");
    let o = run("awk", &["function sq(x){return x*x} {print sq($2)}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "1\n4\n9\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_regex_printf_and_substitutions() {
    let dir = tmp("awk-text");
    fs::write(dir.join("f"), "apple 5\nbanana 6\napple 7\n").unwrap();
    let o = run("awk", &["/^a/ {print toupper($1)}", "f"], b"", Some(&dir));
    assert_eq!(out(&o), "APPLE\nAPPLE\n");
    let o = run("awk", &["{gsub(/a/,\"X\"); print}", "f"], b"", Some(&dir));
    assert_eq!(out(&o), "Xpple 5\nbXnXnX 6\nXpple 7\n");
    let o = run("awk", &["BEGIN{printf \"%s|%d|%.2f\\n\", \"x\", 4, 3.14159}"], b"", None);
    assert_eq!(out(&o), "x|4|3.14\n");
    let o = run("awk", &["BEGIN{printf \"%5s|%-5d|%g\\n\", \"x\", 4, 2.500}"], b"", None);
    assert_eq!(out(&o), "    x|4    |2.5\n");
    let o = run("awk", &["BEGIN{print match(\"abc123\", /[0-9]+/), RSTART, RLENGTH}"], b"", None);
    assert_eq!(out(&o), "4 4 3\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_predicates_and_actions() {
    let dir = tmp("find");
    setup_tree(&dir);
    let get = |args: &[&str]| {
        let o = run("find", args, b"", Some(&dir));
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        sorted(&String::from_utf8_lossy(&o.stdout))
    };
    assert_eq!(get(&[".", "-name", "*.txt"]), vec!["./a.txt", "./sub/c.txt"]);
    assert_eq!(get(&[".", "-type", "d"]), vec![".", "./sub", "./sub/deep"]);
    assert_eq!(get(&[".", "-maxdepth", "1", "-type", "f"]), vec!["./a.txt", "./b.log"]);
    assert_eq!(
        get(&[".", "!", "-name", "*.txt", "-type", "f"]),
        vec!["./b.log", "./sub/deep/d.log"]
    );
    assert_eq!(
        get(&[".", "-name", "sub", "-prune", "-o", "-name", "*.txt", "-print"]),
        vec!["./a.txt"]
    );
    assert_eq!(get(&[".", "-printf", "%p %s\\n"]).len(), 7);
    assert_eq!(get(&[".", "-printf", "%f|%h|%y\\n"])[0], ".|.|d");
    let o = run("find", &[".", "-name", "*.txt", "-exec", "echo", "{}", ";"], b"", Some(&dir));
    assert_eq!(sorted(&String::from_utf8_lossy(&o.stdout)), vec!["./a.txt", "./sub/c.txt"]);
    let o = run("find", &[".", "-name", "*.log", "-delete"], b"", Some(&dir));
    assert!(o.status.success());
    assert!(!dir.join("b.log").exists());
    let _ = fs::remove_dir_all(&dir);
}
