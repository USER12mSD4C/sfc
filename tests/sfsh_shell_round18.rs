use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn run(dir: &PathBuf, script: &str) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn dirstack_index_rotation() {
    let dir = std::env::temp_dir().join(format!("sfc-r18-{}-ds", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("a/b")).unwrap();
    fs::create_dir_all(dir.join("c")).unwrap();

    let (out, rc) = run(
        &dir,
        "pushd a >/dev/null; pushd b >/dev/null; pushd +1 >/dev/null; pwd; popd +1 >/dev/null; pwd",
    );
    assert_eq!(rc, 0);
    assert_eq!(out.trim_end(), format!("{}\n{}", dir.join("a").display(), dir.join("a").display()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn readonly_array_element_assignment_fails() {
    let dir = std::env::temp_dir().join(format!("sfc-r18-{}-ro", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (out, rc) = run(&dir, "declare -ar a=(1 2); a[1]=3 2>/dev/null; echo rc=$?");
    assert_eq!(rc, 1);
    assert_eq!(out, "");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn type_p_ignores_builtins() {
    let dir = std::env::temp_dir().join(format!("sfc-r18-{}-tp", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (out, rc) = run(&dir, "type -P echo");
    assert_eq!(rc, 0);
    assert!(out.starts_with('/'), "got {:?}", out);
    assert!(out.trim_end().ends_with("/echo"), "got {:?}", out);
    let _ = fs::remove_dir_all(&dir);
}
