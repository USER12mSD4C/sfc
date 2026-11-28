use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    let mut cmd = Command::new(bin_path);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .and_then(|mut child| {
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn stdout(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-text-round7-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("d/sub")).unwrap();
    fs::write(dir.join("a"), "alpha 1\nalpha 2\nbeta 3\nalpha 4\n").unwrap();
    fs::write(dir.join("b"), "foo\nbar\nbaz\n").unwrap();
    dir
}

#[test]
fn grep_include_filters_recursive_files() {
    let dir = tmp("grep-include");
    fs::write(dir.join("d/c"), "alpha 9\n").unwrap();
    let out = run("grep", &["-r", "--include=a", ".", "."], b"", Some(&dir));
    let mut lines: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    lines.sort();
    assert_eq!(
        lines,
        vec![
            "./a:alpha 1",
            "./a:alpha 2",
            "./a:alpha 4",
            "./a:beta 3"
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_zero_range_and_execute_flag() {
    let dir = tmp("sed");
    let out = run("sed", &["-n", "0,/alpha/p", "a"], b"", Some(&dir));
    assert_eq!(stdout(&out), "alpha 1\n");
    let out = run("sed", &["s/alpha/echo hi/e", "a"], b"", Some(&dir));
    assert_eq!(stdout(&out), "hi 1\nhi 2\nbeta 3\nhi 4\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_gnu_extension_functions() {
    let out = run(
        "awk",
        &["BEGIN{print gensub(/a/,\"X\",\"g\",\"banana\")}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "bXnXnX\n");
    let out = run(
        "awk",
        &["BEGIN{print gensub(/a/,\"X\",2,\"banana\")}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "banXna\n");
    let out = run(
        "awk",
        &["BEGIN{print strtonum(\"0x10\"),strtonum(\"010\")}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "16 8\n");
    let out = run(
        "awk",
        &["BEGIN{a[1]=3;a[2]=1;a[3]=2;n=asort(a);print n,a[1],a[2],a[3]}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "3 1 2 3\n");
    let out = run(
        "awk",
        &["BEGIN{a[\"b\"]=1;a[\"a\"]=2;n=asorti(a);print n,a[1],a[2]}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "2 a b\n");
    let out = run(
        "awk",
        &["BEGIN{n=patsplit(\"a1b22c\",arr,/[a-z]+|[0-9]+/);print n,arr[1],arr[2],arr[3]}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "5 a 1 b\n");
    let out = run(
        "awk",
        &["BEGIN{x=2;switch(x){case 1:print \"one\";break;case 2:print \"two\";break;default:print \"other\"}}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "two\n");
}

#[test]
fn awk_records_types_and_formatting() {
    let dir = tmp("awk-records");
    let out = run("awk", &["{print ARGIND,FILENAME,FNR,NR}", "a", "b"], b"", Some(&dir));
    assert_eq!(
        stdout(&out),
        "1 a 1 1\n1 a 2 2\n1 a 3 3\n1 a 4 4\n2 b 1 5\n2 b 2 6\n2 b 3 7\n"
    );
    let out = run(
        "awk",
        &["BEGIN{a[1,2]=5;print a[1,2]}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "5\n");
    let out = run(
        "awk",
        &["BEGIN{x=1;a[1]=2;print typeof(x),typeof(a),isarray(a),isarray(x)}"],
        b"",
        None,
    );
    assert_eq!(stdout(&out), "number array 1 0\n");
    let out = run("awk", &["BEGIN{printf \"%.3g\\n\",12345}"], b"", None);
    assert_eq!(stdout(&out), "1.23e+04\n");
    let out = run(
        "awk",
        &["{getline line < \"b\";print $0,line;close(\"b\")}", "a"],
        b"",
        Some(&dir),
    );
    assert_eq!(
        stdout(&out),
        "alpha 1 foo\nalpha 2 foo\nbeta 3 foo\nalpha 4 foo\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_printf_depth_access_and_fls() {
    let dir = tmp("find");
    let out = run("find", &["a", "-printf", "%p|%f|%h|%d|%y\n"], b"", Some(&dir));
    assert_eq!(stdout(&out), "a|a|.|0|f\n");
    let out = run("find", &["a", "-readable"], b"", Some(&dir));
    assert_eq!(stdout(&out), "a\n");
    let out = run("find", &["a", "-fls", "listing"], b"", Some(&dir));
    assert!(out.status.success());
    let listing = fs::read_to_string(dir.join("listing")).unwrap();
    assert!(listing.contains(" a\n") || listing.trim_end().ends_with('a'));
    assert!(listing.contains("-rw-r--r--"));
    let _ = fs::remove_dir_all(&dir);
}
