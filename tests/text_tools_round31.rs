use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn unique_temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sfc-text-round31-{nanos}-{id}"))
}

fn run_awk(cwd: &Path, script: &str, input: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_awk"))
        .current_dir(cwd)
        .arg(script)
        .arg("-")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            child.wait_with_output()
        })
        .expect("run awk")
}

fn run_gawk(script: &str, input: &str) -> Option<Output> {
    let mut child = Command::new("awk")
        .arg(script)
        .arg("-")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    use std::io::Write;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    child.wait_with_output().ok()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn mktime_script(spec: &str) -> String {
    format!("BEGIN{{print mktime(\"{spec}\")}}")
}

fn assert_mktime_cases(dir: &Path, cases: &[(&str, &str)]) {
    for (spec, expected) in cases {
        let script = mktime_script(spec);
        let out = run_awk(dir, &script, "");
        assert!(out.status.success(), "script failed: {script}\n{}", stderr(&out));
        assert_eq!(stdout(&out), format!("{expected}\n"), "script: {script}");
        if let Some(g) = run_gawk(&script, "") {
            assert_eq!(stdout(&g), stdout(&out), "gawk stdout: {script}");
            assert_eq!(stderr(&g), stderr(&out), "gawk stderr: {script}");
        }
    }
}

#[test]
fn mktime_strict_first_five_fields() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    assert_mktime_cases(
        &dir,
        &[
            ("x 1 1 0 0 0", "-1"),
            ("2024.0 1 1 0 0 0", "-1"),
            ("2024x 1 1 0 0 0", "-1"),
            ("2024 x 1 0 0 0", "-1"),
            ("2024 1.9 1 0 0 0", "-1"),
            ("2024 0x1 1 0 0 0", "-1"),
            ("2024 1 x 0 0 0", "-1"),
            ("2024 1 1e2 0 0 0", "-1"),
            ("2024 1 1 x 0 0", "-1"),
            ("2024 1 1 0 x 0", "-1"),
        ],
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mktime_loose_seconds_and_dst_fields() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    assert_mktime_cases(
        &dir,
        &[
            ("2024 1 1 0 0 0x", "1704067200"),
            ("2024 1 1 0 0 +0x1", "1704067200"),
            ("2024 1 1 0 0 1e2", "1704067201"),
            ("2024 1 1 0 0 1x", "1704067201"),
            ("2024 1 1 0 0 +5", "1704067205"),
            ("2024 1 1 0 0 -5", "1704067195"),
            ("2024 1 1 0 0 .5", "-1"),
            ("2024 1 1 0 0 0 1x", "1704063600"),
            ("2024 1 1 0 0 0 1.9", "1704063600"),
            ("2024 1 1 0 0 0 2.7", "1704063600"),
            ("2024 1 1 0 0 0 x", "1704067200"),
        ],
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mktime_saturating_overflow_wraps() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    assert_mktime_cases(
        &dir,
        &[
            ("99999999999999999999 1 1 0 0 0", "-1"),
            ("2024 99999999999999999999 1 0 0 0", "1698796800"),
            ("2024 1 99999999999999999999 0 0 0", "1703894400"),
            ("2024 1 1 99999999999999999999 0 0", "1704063600"),
            ("2024 1 1 0 99999999999999999999 0", "1704067140"),
            ("2024 1 1 0 0 99999999999999999999", "1704067199"),
            ("2024 1 1 0 0 0 99999999999999999999", "1704067200"),
        ],
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn time_builtin_arity_fatals_match_gawk() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let cases = [
        ("BEGIN{print mktime()}", ""),
        ("END{print mktime()}", ""),
        (
            "BEGIN{t=systime(1); print (t>1000000000), (t<2000000000)}",
            "",
        ),
        (
            "{t=systime(1); print (t>1000000000), (t<2000000000)}",
            "x\n",
        ),
        ("BEGIN{print systime(1,2)}", ""),
    ];
    for (script, input) in cases {
        let out = run_awk(&dir, script, input);
        assert_eq!(out.status.code(), Some(1), "rc: {script}");
        assert_eq!(
            stderr(&out),
            format!(
                "awk: cmd. line:1: {script}\nawk: cmd. line:1: {}^ {} is invalid as number of arguments for {}\n",
                " ".repeat(caret_column(script)),
                argument_count(script),
                function_name(script)
            ),
            "stderr: {script}"
        );
        if let Some(g) = run_gawk(script, input) {
            assert_eq!(g.status.code(), out.status.code(), "gawk rc: {script}");
            assert_eq!(stderr(&g), stderr(&out), "gawk stderr: {script}");
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

fn function_name(script: &str) -> &'static str {
    if script.contains("mktime(") {
        "mktime"
    } else {
        "systime"
    }
}

fn argument_count(script: &str) -> usize {
    if script.contains("systime(1,2)") {
        2
    } else if script.contains("systime(1)") {
        1
    } else {
        0
    }
}

/// Column of the closing parenthesis of the first call in a one-line program.
fn caret_column(script: &str) -> usize {
    let name = function_name(script);
    let start = script.find(&format!("{name}(")).unwrap() + name.len();
    let mut depth = 0usize;
    for (i, b) in script.bytes().enumerate().skip(start) {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    start + 1
}

#[test]
fn strftime_no_args_uses_default_format() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    for (script, input) in [
        ("BEGIN{s=strftime(); print (s ~ /UTC/), (length(s)>0)}", ""),
        (
            "{s=strftime(); print (s ~ /UTC/), (length(s)>0)}",
            "x\n",
        ),
    ] {
        let out = run_awk(&dir, script, input);
        assert!(out.status.success(), "{}", stderr(&out));
        assert_eq!(stdout(&out), "1 1\n", "script: {script}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn time_functions_begin_records_and_roundtrip() {
    let dir = unique_temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let cases = [
        ("BEGIN{print mktime(\"2024 2 29 12 34 56\")}", "", "1709210096\n"),
        (
            "BEGIN{print mktime(\"2024 7 1 12 0 0 1\")}",
            "",
            "1719831600\n",
        ),
        (
            "BEGIN{print strftime(\"%Y-%m-%d %H:%M:%S\", mktime(\"2024 2 29 12 34 56\"))}",
            "",
            "2024-02-29 12:34:56\n",
        ),
        (
            "BEGIN{print strftime(\"%Y-%m-%d\", 0)}",
            "",
            "1970-01-01\n",
        ),
        (
            "{print strftime(\"%Y-%m-%d\", $1)}",
            "0\n1\n",
            "1970-01-01\n1970-01-01\n",
        ),
    ];
    for (script, input, expected) in cases {
        let out = run_awk(&dir, script, input);
        assert!(out.status.success(), "script failed: {script}\n{}", stderr(&out));
        assert_eq!(stdout(&out), expected, "script: {script}");
    }
    let _ = fs::remove_dir_all(&dir);
}
