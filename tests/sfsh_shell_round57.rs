use std::process::Command;

fn run(script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    assert!(
        out.status.success(),
        "script failed: {script}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn bash_prefix_names_excludes_bash_compat() {
    let out = run("echo ${!BASH*}");
    let names: Vec<&str> = out.split_whitespace().collect();
    assert!(!names.contains(&"BASH_COMPAT"), "stdout={out}");
    assert!(names.contains(&"BASH_VERSION"), "stdout={out}");
}

#[test]
fn bash_compat_is_still_readable() {
    assert_eq!(run("echo ${BASH_COMPAT}"), "5.2\n");
}
