use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_date")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

fn run(name: &str, dir: &PathBuf, args: &[&str]) -> String {
    let out = Command::new(bin(name))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{} failed: {}",
        name,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn date_relative_words_with_absolute_prefix() {
    assert_eq!(run("date", &PathBuf::from("."), &["-d", "2020-03-01 yesterday", "+%F"]), "2020-02-29\n");
    assert_eq!(run("date", &PathBuf::from("."), &["-d", "2020-03-01 tomorrow", "+%F"]), "2020-03-02\n");
}

#[test]
fn sort_fold_breaks_ties_by_original_bytes() {
    let dir = std::env::temp_dir().join(format!("sfc-u27-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(run("sort", &dir, &["-f"]), "");
    let out = Command::new(bin("sort"))
        .arg("-f")
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(b"B\na\nA\nb\n")?;
            c.wait_with_output()
        })
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "A\na\nB\nb\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ls_explicit_operand_keeps_path() {
    let dir = std::env::temp_dir().join(format!("sfc-u27ls-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("d")).unwrap();
    fs::write(dir.join("d/a.txt"), "abc\n").unwrap();
    let out = run("ls", &dir, &["-l", "d/a.txt"]);
    assert!(out.contains("d/a.txt"), "got {:?}", out);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn df_excludes_filesystem_type() {
    let out = run("df", &PathBuf::from("."), &["-x", "tmpfs"]);
    assert!(
        out.lines().skip(1).all(|line| line.split_whitespace().next() != Some("tmpfs")),
        "got {:?}",
        out
    );
}
