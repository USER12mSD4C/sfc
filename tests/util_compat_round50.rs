// Focused integration tests for util round 50: GNU-compatible dd operand
// flags, conversions, numeric suffixes, status levels and diagnostics.
use std::fs;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn dd_bin() -> &'static str {
    env!("CARGO_BIN_EXE_dd")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-u50-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(dd_bin())
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

fn stderr_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn dd_iflag_and_oflag_byte_operands() {
    let dir = temp_dir("flags");

    fs::write(dir.join("in"), b"abcdef").unwrap();
    let out = run(
        &[
            "if=in",
            "of=out1",
            "iflag=skip_bytes,count_bytes",
            "skip=2",
            "count=3",
            "bs=1",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out1")).unwrap(), b"cde");

    fs::write(dir.join("two"), b"a").unwrap();
    let out = run(
        &[
            "if=two",
            "of=out2",
            "oflag=seek_bytes",
            "seek=2",
            "bs=1",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out2")).unwrap(), b"\0\0a");

    fs::write(dir.join("three"), b"ABC").unwrap();
    fs::write(dir.join("xy"), b"xy").unwrap();
    let out = run(
        &[
            "if=xy",
            "of=three",
            "oflag=append",
            "conv=notrunc",
            "bs=2",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("three")).unwrap(), b"ABCxy");

    let out = run(
        &["of=out4", "iflag=fullblock", "bs=4", "status=none"],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out4")).unwrap(), b"abc");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_conv_sync_swab_and_case_order() {
    let dir = temp_dir("conv-order");

    let out = run(
        &["of=pad", "bs=4", "conv=sync,swab", "status=none"],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("pad")).unwrap(), b"ba\0c");

    let out = run(
        &["of=case", "bs=4", "conv=swab,ucase", "status=none"],
        b"abcd",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("case")).unwrap(), b"BADC");

    let out = run(
        &["of=lower", "bs=4", "conv=lcase,sync", "status=none"],
        b"AbC",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("lower")).unwrap(), b"abc\0");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_conv_excl_existing_output_is_rejected() {
    let dir = temp_dir("excl");
    fs::write(dir.join("out"), b"old").unwrap();
    fs::write(dir.join("in"), b"abc").unwrap();

    let out = run(
        &["if=in", "of=out", "conv=excl", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: failed to open 'out': File exists\n"
    );
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"old");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_conv_sparse_writes_holes() {
    let dir = temp_dir("sparse");
    let mut input = vec![0u8; 16 * 1024];
    input.extend_from_slice(b"XYZW");
    input.extend_from_slice(&[0u8; 16 * 1024]);
    fs::write(dir.join("in"), &input).unwrap();

    let out = run(
        &["if=in", "of=out", "bs=4096", "conv=sparse", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out")).unwrap(), input);
    let meta = fs::metadata(dir.join("out")).unwrap();
    assert_eq!(meta.len(), 32772);
    assert!(meta.blocks() <= 16, "sparse output used {} blocks", meta.blocks());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_conv_fsync_and_fdatasync_are_accepted() {
    let dir = temp_dir("sync-conv");
    for conv in ["fsync", "fdatasync"] {
        let conv_arg = format!("conv={conv}");
        let out = run(
            &["of=out", "bs=3", &conv_arg, "status=none"],
            b"abc",
            &dir,
        );
        assert_eq!(out.status.code(), Some(0), "{conv}: {}", stderr_text(&out));
        assert_eq!(fs::read(dir.join("out")).unwrap(), b"abc");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_conv_noerror_sync_continues_after_read_error() {
    let dir = temp_dir("noerror");
    fs::create_dir(dir.join("din")).unwrap();
    let out = run(
        &[
            "if=din",
            "of=out",
            "bs=4",
            "count=1",
            "conv=noerror,sync",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(stderr_text(&out).is_empty());
    assert_eq!(fs::read(dir.join("out")).unwrap(), [0u8; 4]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_number_parser_accepts_gnu_suffixes_and_reports_overflow() {
    let dir = temp_dir("numbers");
    fs::write(dir.join("in"), b"abcdef").unwrap();

    let out = run(
        &["if=in", "of=out", "bs=1c", "count=1w", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"ab");

    let out = run(
        &["if=in", "of=out", "bs=1", "skip=1c", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"bcdef");

    let out = run(
        &["if=in", "of=out", "bs=1", "skip=1b", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(fs::read(dir.join("out")).unwrap().is_empty());

    let out = run(&["count=xyz", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr_text(&out), "dd: invalid number: 'xyz'\n");

    let out = run(&["bs=0", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stderr_text(&out), "dd: invalid number: '0'\n");

    let out = run(
        &["skip=999999999999999999999999", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: invalid number: '999999999999999999999999': Value too large for defined data type\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_status_comma_levels_are_last_wins() {
    let dir = temp_dir("status");

    let out = run(
        &["of=out", "bs=3", "status=progress,none"],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0));
    assert!(stderr_text(&out).is_empty());

    let out = run(
        &["of=out", "bs=3", "status=progress,noxfer"],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stderr_text(&out),
        "1+0 records in\n1+0 records out\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_flags_are_accepted_on_both_sides() {
    let dir = temp_dir("flag-sides");

    let out = run(
        &[
            "iflag=append,count_bytes,seek_bytes,skip_bytes",
            "bs=1",
            "status=none",
        ],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(stdout_text(&out), "abc");

    let out = run(
        &[
            "of=out",
            "oflag=append,count_bytes,seek_bytes,skip_bytes",
            "bs=1",
            "status=none",
        ],
        b"abc",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"abc");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_directory_flags_report_gnu_diagnostics() {
    let dir = temp_dir("directory-flags");
    fs::create_dir(dir.join("din")).unwrap();
    fs::write(dir.join("notdir"), b"x").unwrap();

    let out = run(
        &[
            "if=din",
            "iflag=directory",
            "bs=1",
            "count=1",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: error reading 'din': Is a directory\n"
    );

    let out = run(
        &[
            "if=notdir",
            "iflag=directory",
            "bs=1",
            "count=1",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: failed to open 'notdir': Not a directory\n"
    );

    let out = run(
        &[
            "if=missing",
            "iflag=directory",
            "bs=1",
            "count=1",
            "status=none",
        ],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: failed to open 'missing': No such file or directory\n"
    );

    let out = run(
        &["of=out", "oflag=directory", "bs=1", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: failed to open 'out': Invalid argument\n"
    );

    let out = run(&["iflag=directory", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: setting flags for 'standard input': Not a directory\n"
    );

    let out = run(&["oflag=directory", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: setting flags for 'standard output': Not a directory\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_invalid_operands_flags_conversions_and_status_use_gnu_wording() {
    let dir = temp_dir("diagnostics");
    let help = "Try 'dd --help' for more information.\n";

    let out = run(&["bs"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        format!("dd: unrecognized operand 'bs'\n{help}")
    );

    let out = run(&["conv=bogus", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        format!("dd: invalid conversion: 'bogus'\n{help}")
    );

    let out = run(&["iflag=bogus", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        format!("dd: invalid input flag: 'bogus'\n{help}")
    );

    let out = run(&["oflag=bogus", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        format!("dd: invalid output flag: 'bogus'\n{help}")
    );

    let out = run(&["status=bogus"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        format!("dd: invalid status level: 'bogus'\n{help}")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_io_errors_use_gnu_diagnostics() {
    let dir = temp_dir("io-errors");

    let out = run(&["if=missing", "status=none"], b"", &dir);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: failed to open 'missing': No such file or directory\n"
    );

    fs::create_dir(dir.join("din")).unwrap();
    let out = run(
        &["if=din", "of=out", "bs=4", "count=1", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr_text(&out),
        "dd: error reading 'din': Is a directory\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dd_existing_basic_behavior_is_preserved() {
    let dir = temp_dir("controls");

    let out = run(&["bs=3", "count=1", "status=none"], b"abc", &dir);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout_text(&out), "abc");

    let out = run(&["conv=ucase", "status=none"], b"abc", &dir);
    assert_eq!(stdout_text(&out), "ABC");
    let out = run(&["conv=lcase", "status=none"], b"ABC", &dir);
    assert_eq!(stdout_text(&out), "abc");

    fs::write(dir.join("out"), b"abcdefgh").unwrap();
    fs::write(dir.join("in"), b"XY").unwrap();
    let out = run(
        &["if=in", "of=out", "conv=notrunc", "status=none"],
        b"",
        &dir,
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(fs::read(dir.join("out")).unwrap(), b"XYcdefgh");

    let out = run(&["bs=3", "count=1", "status=noxfer"], b"abc", &dir);
    assert_eq!(
        stderr_text(&out),
        "1+0 records in\n1+0 records out\n"
    );

    let _ = fs::remove_dir_all(&dir);
}
