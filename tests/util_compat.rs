use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin(name: &str) -> String {
    match name {
        "md5sum" => env!("CARGO_BIN_EXE_md5sum").to_string(),
        "sha1sum" => env!("CARGO_BIN_EXE_sha1sum").to_string(),
        "sha224sum" => env!("CARGO_BIN_EXE_sha224sum").to_string(),
        "sha256sum" => env!("CARGO_BIN_EXE_sha256sum").to_string(),
        "sha384sum" => env!("CARGO_BIN_EXE_sha384sum").to_string(),
        "sha512sum" => env!("CARGO_BIN_EXE_sha512sum").to_string(),
        "basenc" => env!("CARGO_BIN_EXE_basenc").to_string(),
        "ptx" => env!("CARGO_BIN_EXE_ptx").to_string(),
        "runcon" => env!("CARGO_BIN_EXE_runcon").to_string(),
        "date" => env!("CARGO_BIN_EXE_date").to_string(),
        "du" => env!("CARGO_BIN_EXE_du").to_string(),
        "od" => env!("CARGO_BIN_EXE_od").to_string(),
        "cut" => env!("CARGO_BIN_EXE_cut").to_string(),
        "nl" => env!("CARGO_BIN_EXE_nl").to_string(),
        "paste" => env!("CARGO_BIN_EXE_paste").to_string(),
        "fmt" => env!("CARGO_BIN_EXE_fmt").to_string(),
        "fold" => env!("CARGO_BIN_EXE_fold").to_string(),
        "shuf" => env!("CARGO_BIN_EXE_shuf").to_string(),
        "split" => env!("CARGO_BIN_EXE_split").to_string(),
        "pr" => env!("CARGO_BIN_EXE_pr").to_string(),
        "join" => env!("CARGO_BIN_EXE_join").to_string(),
        "wc" => env!("CARGO_BIN_EXE_wc").to_string(),
        "expr" => env!("CARGO_BIN_EXE_expr").to_string(),
        "sort" => env!("CARGO_BIN_EXE_sort").to_string(),
        "timeout" => env!("CARGO_BIN_EXE_timeout").to_string(),
        "stat" => env!("CARGO_BIN_EXE_stat").to_string(),
        "readlink" => env!("CARGO_BIN_EXE_readlink").to_string(),
        "basename" => env!("CARGO_BIN_EXE_basename").to_string(),
        "tr" => env!("CARGO_BIN_EXE_tr").to_string(),
        "yes" => env!("CARGO_BIN_EXE_yes").to_string(),
        "fsearch" => env!("CARGO_BIN_EXE_fsearch").to_string(),
        "sfsh" => env!("CARGO_BIN_EXE_sfsh").to_string(),
        other => panic!("no test binary mapping for {other}"),
    }
}

fn run(name: &str, args: &[&str], input: &[u8], dir: &Path) -> Output {
    let mut child = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn {name}: {e}"));
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(result: &Output) -> String {
    String::from_utf8_lossy(&result.stdout).into_owned()
}

fn stderr(result: &Output) -> String {
    String::from_utf8_lossy(&result.stderr).into_owned()
}

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sfc-util-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, data: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data).unwrap();
        path
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn date_honors_format_argument() {
    let d = Sandbox::new("date");
    let out = stdout(&run("date", &["+%Y"], b"", d.path()));
    assert_eq!(out.trim().len(), 4, "expected a 4-digit year, got {out:?}");
    assert!(out.trim().chars().all(|c| c.is_ascii_digit()));
    let out = stdout(&run("date", &["+%H:%M"], b"", d.path()));
    assert!(out.trim().contains(':'), "got {out:?}");
}

#[test]
fn hash_utilities_match_known_vectors() {
    let d = Sandbox::new("hash");
    let cases = [
        ("md5sum", "900150983cd24fb0d6963f7d28e17f72"),
        ("sha1sum", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (
            "sha224sum",
            "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7",
        ),
        ("sha256sum", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        (
            "sha384sum",
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
        ),
        (
            "sha512sum",
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        ),
    ];
    for (tool, expected) in cases {
        let out = stdout(&run(tool, &[], b"abc", d.path()));
        assert!(
            out.starts_with(expected),
            "{tool}: expected {expected}, got {out:?}"
        );
    }
}

#[test]
fn checksum_check_mode() {
    let d = Sandbox::new("check");
    d.write("data.txt", "hello\n");
    let sum = stdout(&run("sha256sum", &["data.txt"], b"", d.path()));
    let ok = run("sha256sum", &["-c"], sum.as_bytes(), d.path());
    assert!(ok.status.success(), "stderr={}", stderr(&ok));
    assert!(stdout(&ok).contains("data.txt: OK"));

    let bad = format!("{}  data.txt\n", "0".repeat(64));
    let failed = run("sha256sum", &["-c"], bad.as_bytes(), d.path());
    assert!(!failed.status.success());
}

#[test]
fn basenc_round_trip() {
    let d = Sandbox::new("basenc");
    let enc = run("basenc", &["--base64"], b"hello", d.path());
    assert!(enc.status.success(), "stderr={}", stderr(&enc));
    assert_eq!(stdout(&enc).trim(), "aGVsbG8=");
    let dec = run("basenc", &["--base64", "-d"], b"aGVsbG8=\n", d.path());
    assert!(dec.status.success(), "stderr={}", stderr(&dec));
    assert_eq!(stdout(&dec), "hello");
}

#[test]
fn tr_delete_and_complement() {
    let d = Sandbox::new("tr");
    let out = stdout(&run("tr", &["-d", "a"], b"banana", d.path()));
    assert_eq!(out, "bnn");
    let out = stdout(&run("tr", &["a-z", "A-Z"], b"hello", d.path()));
    assert_eq!(out, "HELLO");
    let out = stdout(&run("tr", &["-s", "a"], b"aaabbbccc", d.path()));
    assert_eq!(out, "abbbccc");
    let out = stdout(&run("tr", &["-cd", "a-z"], b"a1b2c3", d.path()));
    assert_eq!(out, "abc");
}

#[test]
fn checksum_malformed_input_message() {
    let d = Sandbox::new("check-malformed");
    let out = run("sha256sum", &["-c"], b"not a checksum\n", d.path());
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(
        err.contains("no properly formatted checksum lines found"),
        "stderr={err:?}"
    );
}

#[test]
fn broken_pipe_does_not_abort() {
    let d = Sandbox::new("pipe");
    d.write("f.txt", "0123456789abcdef\n");
    let script = format!("{} '{}' | head -1", bin("od"), d.path().join("f.txt").display());
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(134), "od aborted on broken pipe");

    let script = format!("{} '{}' | head -1", bin("du"), d.path().display());
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(134), "du aborted on broken pipe");
}

#[test]
fn od_hex_offset_formats() {
    let d = Sandbox::new("od");
    let out = stdout(&run("od", &["-An", "-tx1"], b"AB", d.path()));
    assert!(out.contains("41 42"), "got {out:?}");
    assert!(!out.contains("0000000"), "offset should be suppressed: {out:?}");
}

#[test]
fn stat_format_specifiers() {
    let d = Sandbox::new("stat");
    let p = d.write("f.txt", "12345");
    let name = p.file_name().unwrap().to_str().unwrap();
    let out = stdout(&run(
        "stat",
        &["-c", "%n %s %a", name],
        b"",
        d.path(),
    ));
    assert_eq!(out.trim(), format!("{name} 5 644"));
}

#[test]
fn basename_suffix() {
    let d = Sandbox::new("basename");
    let out = stdout(&run("basename", &["a/b/c.txt", ".txt"], b"", d.path()));
    assert_eq!(out.trim(), "c");
}

#[test]
fn readlink_non_symlink_is_quiet() {
    let d = Sandbox::new("readlink");
    d.write("plain", "x");
    let out = run("readlink", &["plain"], b"", d.path());
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty(), "stderr={}", stderr(&out));
}

#[test]
fn cut_fields_and_attached_delimiter() {
    let d = Sandbox::new("cut");
    let input = b"a:b:c\n1:2:3\n";
    let out = stdout(&run("cut", &["-d:", "-f1,3"], input, d.path()));
    assert_eq!(out, "a:c\n1:3\n");
    let out = stdout(&run("cut", &["-d", ":", "-f", "2"], input, d.path()));
    assert_eq!(out, "b\n2\n");
}

#[test]
fn nl_paste_fmt_fold_options() {
    let d = Sandbox::new("filters");
    d.write("a.txt", "a\nb\n");
    let out = stdout(&run("nl", &["-w", "3", "a.txt"], b"", d.path()));
    assert_eq!(out, "  1\ta\n  2\tb\n");

    d.write("b.txt", "c\nd\n");
    let out = stdout(&run("paste", &["-d", ":", "a.txt", "b.txt"], b"", d.path()));
    assert_eq!(out, "a:c\nb:d\n");

    let out = stdout(&run("fmt", &["-w", "5"], b"hello world\n", d.path()));
    assert_eq!(out, "hello\nworld\n");

    let out = stdout(&run("fold", &["-w", "3"], b"abcdef\n", d.path()));
    assert_eq!(out, "abc\ndef\n");
}

#[test]
fn shuf_split_pr_and_join() {
    let d = Sandbox::new("more-filters");
    d.write("in.txt", "1\n2\n3\n4\n");
    let out = run("shuf", &["-n", "2", "in.txt"], b"", d.path());
    assert!(out.status.success(), "stderr={}", stderr(&out));
    assert_eq!(stdout(&out).lines().count(), 2);

    let out = run("split", &["-l", "2", "in.txt", "part_"], b"", d.path());
    assert!(out.status.success(), "stderr={}", stderr(&out));
    assert!(d.path().join("part_aa").exists());
    assert_eq!(fs::read_to_string(d.path().join("part_aa")).unwrap(), "1\n2\n");

    let out = run("pr", &["-n", "in.txt"], b"", d.path());
    assert!(out.status.success(), "stderr={}", stderr(&out));
    assert!(stdout(&out).contains("1"));

    d.write("j1", "x 1\n");
    d.write("j2", "x\n");
    let out = stdout(&run("join", &["j1", "j2"], b"", d.path()));
    assert_eq!(out, "x 1\n");
}

#[test]
fn wc_single_file_has_no_padding() {
    let d = Sandbox::new("wc");
    d.write("f", "a\nb\nc\n");
    let out = stdout(&run("wc", &["-l", "f"], b"", d.path()));
    assert_eq!(out, "3 f\n");
}

#[test]
fn expr_substr_and_sort_key_and_timeout_fraction() {
    let d = Sandbox::new("misc");
    let out = stdout(&run("expr", &["substr", "hello", "2", "3"], b"", d.path()));
    assert_eq!(out.trim(), "ell");

    d.write("s.txt", "a 2\nb 1\n");
    let out = stdout(&run("sort", &["-k2,2", "s.txt"], b"", d.path()));
    assert_eq!(out, "b 1\na 2\n");

    let out = run("timeout", &["0.02", "sleep", "5"], b"", d.path());
    assert_eq!(out.status.code(), Some(124), "stderr={}", stderr(&out));
}

#[test]
fn echo_and_printf_flags() {
    let d = Sandbox::new("builtins");
    let sfsh = bin("sfsh");
    let out = Command::new(&sfsh)
        .args(["-c", r"echo -e 'a\tb'"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "a\tb\n");

    let out = Command::new(&sfsh)
        .args(["-c", r"printf '%s|%d|%05d|%x\n' hi 7 42 255"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "hi|7|00042|ff\n");

    let out = Command::new(&sfsh)
        .args(["-c", r"printf '%.2f\n' 3.14159"])
        .current_dir(d.path())
        .output()
        .unwrap();
    assert_eq!(stdout(&out), "3.14\n");
}

#[test]
fn help_flags_exit_promptly() {
    let d = Sandbox::new("help");
    let out = run("yes", &["--help"], b"", d.path());
    assert!(out.status.success());
    let out = run("fsearch", &["--help"], b"", d.path());
    assert!(out.status.success());
    let out = run("runcon", &["--help"], b"", d.path());
    assert!(out.status.success());
    let out = run("ptx", &["--help"], b"", d.path());
    assert!(out.status.success());
}

#[test]
fn gentoo_script_does_not_mask_unreplaced_packages() {
    let script = fs::read_to_string("scripts/install_gentoo.sh").unwrap();
    assert!(
        !script.contains("sys-process/procps::gentoo"),
        "procps must not be masked: sfc has no ps/top/free/kill"
    );
    assert!(
        !script.contains("sys-process/psmisc::gentoo"),
        "psmisc must not be masked: sfc has no fuser/pstree"
    );
}

#[test]
fn all_install_scripts_link_sfsh_applets() {
    for name in ["install_gentoo.sh", "install_arch.sh", "install_fedora.sh"] {
        let script = fs::read_to_string(format!("scripts/{name}")).unwrap();
        assert!(script.contains("sfsh"), "{name} does not reference sfsh");
        assert!(
            script.contains("true") && script.contains("false") && script.contains("echo"),
            "{name} does not install the core sfsh applets"
        );
    }
}
