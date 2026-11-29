// Focused integration tests for util round 57: GNU-compatible chmod/chown/touch
// option handling. Self-contained: only the sfc binaries are executed, with
// expected outputs derived from the differential probe cases.
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-util-round57-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(bin: &str, dir: &Path, args: &[&str]) -> Output {
    Command::new(bin)
        .current_dir(dir)
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap_or_else(|e| panic!("run {bin} {args:?}: {e}"))
}

fn expect(out: Output, code: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(
        out.status.code(),
        Some(code),
        "stdout: {:?}\nstderr: {:?}",
        out.stdout,
        out.stderr
    );
    assert_eq!(out.stdout, stdout, "stderr: {:?}", out.stderr);
    assert_eq!(out.stderr, stderr, "stdout: {:?}", out.stdout);
}

fn chmod(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_chmod"), dir, args)
}

fn chown(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_chown"), dir, args)
}

fn touch(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_touch"), dir, args)
}

fn make_file(dir: &Path, name: &str, mode: u32) {
    let path = dir.join(name);
    fs::write(&path, b"x").expect("write file");
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("set mode");
}

fn mode_of(dir: &Path, name: &str) -> u32 {
    fs::metadata(dir.join(name)).expect("metadata").mode() & 0o7777
}

fn mtime_of(dir: &Path, name: &str) -> (i64, i64) {
    let meta = fs::metadata(dir.join(name)).expect("metadata");
    (meta.mtime(), meta.mtime_nsec())
}

fn name_from_file(file: &str, id: u32) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() > 2 && fields[2].parse::<u32>() == Ok(id) {
            return fields[0].to_string();
        }
    }
    id.to_string()
}

fn try_help(prog: &str) -> Vec<u8> {
    format!("Try '{prog} --help' for more information.\n").into_bytes()
}

#[test]
fn chmod_verbose_change_and_retained_formats() {
    let dir = fixture("chmod_verbose");
    make_file(&dir, "f", 0o644);

    expect(
        chmod(&dir, &["-v", "755", "f"]),
        0,
        b"mode of 'f' changed from 0644 (rw-r--r--) to 0755 (rwxr-xr-x)\n",
        b"",
    );
    fs::set_permissions(dir.join("f"), fs::Permissions::from_mode(0o644)).expect("reset mode");
    expect(
        chmod(&dir, &["-v", "644", "f"]),
        0,
        b"mode of 'f' retained as 0644 (rw-r--r--)\n",
        b"",
    );
    fs::set_permissions(dir.join("f"), fs::Permissions::from_mode(0o644)).expect("reset mode");
    expect(chmod(&dir, &["-c", "644", "f"]), 0, b"", b"");
}

#[test]
fn chmod_symbolic_copy_forms_and_mode_diagnostics() {
    let dir = fixture("chmod_modes");
    make_file(&dir, "f", 0o741);

    expect(chmod(&dir, &["u=u", "f"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "f"), 0o741);

    expect(chmod(&dir, &["ug=g", "f"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "f"), 0o441);

    fs::set_permissions(dir.join("f"), fs::Permissions::from_mode(0o741)).expect("reset mode");
    expect(chmod(&dir, &["a=u", "f"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "f"), 0o777);

    expect(chmod(&dir, &["o=o", "f"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "f"), 0o777);

    let mut bad_mode = b"chmod: invalid mode: 'q+x'\n".to_vec();
    bad_mode.extend_from_slice(&try_help("chmod"));
    expect(chmod(&dir, &["q+x", "f"]), 1, b"", &bad_mode);

    let mut no_operand = b"chmod: missing operand after '644'\n".to_vec();
    no_operand.extend_from_slice(&try_help("chmod"));
    expect(chmod(&dir, &["644"]), 1, b"", &no_operand);
}

#[test]
fn chmod_reference_error_and_recursive_symlink_handling() {
    let dir = fixture("chmod_ref_recursive");
    make_file(&dir, "f", 0o644);
    expect(
        chmod(&dir, &["--reference=nope", "f"]),
        1,
        b"",
        b"chmod: failed to get attributes of 'nope': No such file or directory\n",
    );

    fs::create_dir_all(dir.join("d")).expect("mkdir d");
    make_file(&dir, "d/f", 0o700);
    std::os::unix::fs::symlink("d", dir.join("link")).expect("symlink");
    expect(chmod(&dir, &["-R", "755", "link"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "d/f"), 0o755, "command-line symlink is followed");

    fs::create_dir_all(dir.join("other")).expect("mkdir other");
    make_file(&dir, "other/g", 0o700);
    std::os::unix::fs::symlink("../other", dir.join("d/link")).expect("inner symlink");
    expect(chmod(&dir, &["-R", "755", "d"]), 0, b"", b"");
    assert_eq!(mode_of(&dir, "d/f"), 0o755);
    assert_eq!(mode_of(&dir, "other/g"), 0o700, "discovered symlink is skipped");
}

#[test]
fn chown_retained_lines_and_spec_diagnostics() {
    let dir = fixture("chown_diag");
    make_file(&dir, "f", 0o644);
    let meta = fs::metadata(dir.join("f")).expect("metadata");
    let (uid, gid) = (meta.uid(), meta.gid());
    let user = name_from_file("/etc/passwd", uid);
    let group = name_from_file("/etc/group", gid);
    let uid_s = uid.to_string();
    let gid_s = gid.to_string();
    let both = format!("{uid_s}:{gid_s}");
    let dotted = format!("{user}.{group}");

    expect(
        chown(&dir, &["-v", &both, "f"]),
        0,
        format!("ownership of 'f' retained as {user}:{group}\n").as_bytes(),
        b"",
    );
    expect(
        chown(&dir, &["-v", &uid_s, "f"]),
        0,
        format!("ownership of 'f' retained as {user}\n").as_bytes(),
        b"",
    );
    expect(
        chown(&dir, &["-v", &format!(":{gid_s}"), "f"]),
        0,
        format!("group of 'f' retained as {group}\n").as_bytes(),
        b"",
    );
    expect(chown(&dir, &[":", "f"]), 0, b"", b"");

    expect(
        chown(&dir, &[&dotted, "f"]),
        0,
        b"",
        format!("chown: warning: '.' should be ':': '{dotted}'\n").as_bytes(),
    );
    expect(
        chown(&dir, &[":nosuchgroup", "f"]),
        1,
        b"",
        b"chown: invalid group: ':nosuchgroup'\n",
    );
    expect(
        chown(&dir, &["nosuchuser:nosuchgroup", "f"]),
        1,
        b"",
        b"chown: invalid user: 'nosuchuser:nosuchgroup'\n",
    );
    expect(
        chown(&dir, &["--reference=nope", "f"]),
        1,
        b"",
        b"chown: failed to get attributes of 'nope': No such file or directory\n",
    );

    let mut no_operand = format!("chown: missing operand after '{uid_s}'\n").into_bytes();
    no_operand.extend_from_slice(&try_help("chown"));
    expect(chown(&dir, &[&uid_s]), 1, b"", &no_operand);
}

#[test]
fn touch_preserves_fractional_seconds() {
    let dir = fixture("touch_nanos");
    make_file(&dir, "f", 0o644);

    expect(
        touch(&dir, &["-d", "2020-01-02 03:04:05.123456789", "f"]),
        0,
        b"",
        b"",
    );
    assert_eq!(mtime_of(&dir, "f"), (1577934245, 123456789));

    make_file(&dir, "r", 0o644);
    expect(
        touch(&dir, &["-d", "2020-01-02 03:04:05.123456789", "r"]),
        0,
        b"",
        b"",
    );
    make_file(&dir, "g", 0o644);
    expect(touch(&dir, &["-r", "r", "g"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "g"), (1577934245, 123456789));

    expect(
        touch(&dir, &["-d", "@1577934245.987654321", "f"]),
        0,
        b"",
        b"",
    );
    assert_eq!(mtime_of(&dir, "f"), (1577934245, 987654321));

    expect(touch(&dir, &["-d", "@-1.25", "f"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "f"), (-2, 750000000));

    expect(touch(&dir, &["-t", "202001020304.05", "f"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "f"), (1577934245, 0));
}

#[test]
fn touch_two_digit_year_pivot_matches_gnu() {
    let dir = fixture("touch_years");
    make_file(&dir, "f", 0o644);

    expect(touch(&dir, &["-t", "6912312359", "f"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "f").0, -60);
    expect(touch(&dir, &["-t", "7001010000", "f"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "f").0, 0);
    expect(touch(&dir, &["-t", "0001010000", "f"]), 0, b"", b"");
    assert_eq!(mtime_of(&dir, "f").0, 946684800);
}

#[test]
fn touch_invalid_stamps_zone_offsets_and_missing_arguments() {
    let dir = fixture("touch_errors");
    make_file(&dir, "f", 0o644);

    for stamp in ["202013020304", "202002300304", "202001020304.99"] {
        let expected = format!("touch: invalid date format '{stamp}'\n");
        expect(touch(&dir, &["-t", stamp, "f"]), 1, b"", expected.as_bytes());
    }
    expect(
        touch(&dir, &["-d", "not-a-date", "f"]),
        1,
        b"",
        b"touch: invalid date format 'not-a-date'\n",
    );

    expect(
        touch(&dir, &["-d", "2020-01-02 03:04:05 +1 day", "f"]),
        0,
        b"",
        b"",
    );
    assert_eq!(mtime_of(&dir, "f").0, 1578017045);

    let mut no_arg = b"touch: option requires an argument -- 't'\n".to_vec();
    no_arg.extend_from_slice(&try_help("touch"));
    expect(touch(&dir, &["-t"]), 1, b"", &no_arg);
}
