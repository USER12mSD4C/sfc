use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn csplit_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_csplit"))
}

fn testdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round47-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(dir: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(csplit_bin())
        .current_dir(dir)
        .args(args)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .output()
        .expect("run csplit");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn pieces(dir: &Path, prefix: &str) -> Vec<(String, String)> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read dir")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.file_name()
                .map(|n| n.to_string_lossy().starts_with(prefix))
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let body = String::from_utf8(fs::read(&path).expect("read piece")).expect("utf8 piece");
            (name, body)
        })
        .collect()
}

fn split_input(dir: &Path, input: &[u8], argv: &[&str]) -> (String, String, i32) {
    fs::write(dir.join("x"), input).expect("write input");
    run(dir, argv)
}

#[test]
fn regex_offsets_shift_the_boundary_from_the_match() {
    let dir = testdir("regex_offset");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\nB\nc\n", &["-s", "x", "/B/+1"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), "a\nB\n".to_string()),
            ("xx01".to_string(), "b\nB\nc\n".to_string()),
        ]
    );

    let dir = testdir("regex_offset_neg");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\n", &["-s", "x", "/B/-1"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), String::new()),
            ("xx01".to_string(), "a\nB\nb\n".to_string()),
        ]
    );
}

#[test]
fn bre_alternation_and_backreference_work() {
    let dir = testdir("bre_alt");
    let (out, err, rc) = split_input(&dir, b"a\nB\nc\nC\nd\n", &["-s", "x", "/B\\|C/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), "a\n".to_string()),
            ("xx01".to_string(), "B\nc\n".to_string()),
            ("xx02".to_string(), "C\nd\n".to_string()),
        ]
    );

    let dir = testdir("bre_backref");
    let (out, err, rc) = split_input(&dir, b"aa\nbb\nab\n", &["-s", "x", "/\\(a\\)\\1/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), String::new()),
            ("xx01".to_string(), "aa\nbb\nab\n".to_string()),
        ]
    );
}

#[test]
fn bre_interval_posix_class_and_escaped_delimiter_work() {
    let dir = testdir("bre_interval");
    let (out, err, rc) = split_input(&dir, b"aaa\nb\naa\n", &["-s", "x", "/a\\{2\\}/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), String::new()),
            ("xx01".to_string(), "aaa\nb\n".to_string()),
            ("xx02".to_string(), "aa\n".to_string()),
        ]
    );

    let dir = testdir("bre_posix");
    let (out, err, rc) = split_input(&dir, b"a1\nb\nc2\n", &["-s", "x", "/[[:digit:]]/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), String::new()),
            ("xx01".to_string(), "a1\nb\n".to_string()),
            ("xx02".to_string(), "c2\n".to_string()),
        ]
    );

    let dir = testdir("bre_escaped_delim");
    let (out, err, rc) = split_input(&dir, b"a/B\nb\n", &["-s", "x", "/a\\/B/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), String::new()),
            ("xx01".to_string(), "a/B\nb\n".to_string()),
        ]
    );
}

#[test]
fn end_anchor_does_not_strip_carriage_return() {
    let dir = testdir("crlf_anchor");
    let (out, err, rc) = split_input(&dir, b"a\r\nB\r\nb\r\n", &["-s", "x", "/B$/", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(fs::read(dir.join("xx00")).unwrap(), b"a\r\nB\r\nb\r\n");
    assert_eq!(pieces(&dir, "xx").len(), 1);
}

#[test]
fn skip_patterns_discard_prefix_and_exhaustion_discards_tail() {
    let dir = testdir("skip_plus");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\nB\nc\n", &["-s", "x", "%B%+1"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![("xx00".to_string(), "b\nB\nc\n".to_string())]
    );

    let dir = testdir("skip_minus");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\n", &["-s", "x", "%B%-1"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![("xx00".to_string(), "a\nB\nb\n".to_string())]
    );

    let dir = testdir("skip_star");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\nB\nc\n", &["-s", "x", "%B%", "{*}"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert!(pieces(&dir, "xx").is_empty());
}

#[test]
fn numeric_repeats_report_out_of_range() {
    let dir = testdir("numeric_star");
    let (out, err, rc) = split_input(&dir, b"a\nb\nc\nd\n", &["-s", "x", "2", "{*}"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: '2': line number out of range on repetition 2\n"
    );
    assert!(pieces(&dir, "xx").is_empty());

    let dir = testdir("numeric_initial");
    let (out, err, rc) = split_input(&dir, b"a\nb\n", &["-s", "x", "9", "{*}"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(err, "csplit: '9': line number out of range\n");
    assert!(pieces(&dir, "xx").is_empty());
}

#[test]
fn suppress_matched_omits_the_matching_lines() {
    let dir = testdir("suppress");
    let (out, err, rc) = split_input(&dir, b"a\nB\nb\n", &["-s", "x", "--suppress-matched", "/B/"]);
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), "a\n".to_string()),
            ("xx01".to_string(), "b\n".to_string()),
        ]
    );

    let dir = testdir("suppress_elide");
    let (out, err, rc) = split_input(
        &dir,
        b"B\na\nB\nb\n",
        &["-s", "x", "-z", "--suppress-matched", "/B/", "{*}"],
    );
    assert_eq!((out.as_str(), err.as_str(), rc), ("", "", 0));
    assert_eq!(
        pieces(&dir, "xx"),
        vec![
            ("xx00".to_string(), "a\n".to_string()),
            ("xx01".to_string(), "b\n".to_string()),
        ]
    );
}

#[test]
fn suffix_format_is_validated_before_any_output() {
    let dir = testdir("suffix_missing");
    let (out, err, rc) = split_input(&dir, b"a\nb\n", &["-s", "-b", "zz", "x", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(err, "csplit: missing % conversion specification in suffix\n");
    assert!(pieces(&dir, "xx").is_empty());

    let dir = testdir("suffix_bad_conv");
    let (out, err, rc) = split_input(&dir, b"a\nb\n", &["-s", "-b", "p%s", "x", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: invalid conversion specifier in suffix: s\n"
    );
    assert!(pieces(&dir, "xx").is_empty());
}

#[test]
fn diagnostics_use_gnu_wording() {
    let dir = testdir("diagnostics");
    let (out, err, rc) = run(&dir, &["x"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: missing operand after 'x'\nTry 'csplit --help' for more information.\n"
    );

    let (out, err, rc) = run(&dir, &["-Q", "x", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: invalid option -- 'Q'\nTry 'csplit --help' for more information.\n"
    );

    let (out, err, rc) = run(&dir, &["-1"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: invalid option -- '1'\nTry 'csplit --help' for more information.\n"
    );

    let (out, err, rc) = run(&dir, &["-n", "abc", "x", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(err, "csplit: invalid number: 'abc'\n");

    let (out, err, rc) = run(&dir, &["nosuch", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: cannot open 'nosuch' for reading: No such file or directory\n"
    );
}

#[test]
fn bad_repeats_abort_before_any_output() {
    let dir = testdir("bad_repeat_count");
    fs::write(dir.join("x"), b"a\n").unwrap();
    let (out, err, rc) = run(&dir, &["x", "2", "{q}"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "csplit: '{q'}: integer required between '{' and '}'\n"
    );
    assert!(pieces(&dir, "xx").is_empty());

    let dir = testdir("repeat_first");
    fs::write(dir.join("x"), b"a\n").unwrap();
    let (out, err, rc) = run(&dir, &["x", "{*}", "2"]);
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    assert_eq!(err, "csplit: '{*}': invalid pattern\n");
    assert!(pieces(&dir, "xx").is_empty());
}

#[test]
fn duplicate_line_warning_uses_ascii_quotes() {
    let dir = testdir("duplicate_line");
    let (out, err, rc) = split_input(&dir, b"a\nb\nc\n", &["x", "2", "2"]);
    assert_eq!(rc, 0);
    assert_eq!(out, "2\n0\n4\n");
    assert_eq!(
        err,
        "csplit: warning: line number '2' is the same as preceding line number\n"
    );
}
