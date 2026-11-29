use std::process::Command;

fn piped_stderr(bin: std::path::PathBuf, args: &str) -> String {
    let script = format!("\"{}\" {} 2>&1 >/dev/null | head -1 >/dev/null", bin.display(), args);
    let out = Command::new("/usr/bin/bash")
        .args(["-c", &script])
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stderr).into_owned()
        + &String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn df_broken_pipe_does_not_panic() {
    let err = piped_stderr(
        std::path::PathBuf::from(env!("CARGO_BIN_EXE_df")),
        "-a",
    );
    assert!(!err.contains("panicked"), "got {:?}", err);
}

#[test]
fn stat_broken_pipe_does_not_panic() {
    let dir = std::env::temp_dir().join(format!("sfc-robust-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for i in 0..20 {
        let _ = std::fs::write(dir.join(format!("f{i}")), b"x");
    }
    let err = piped_stderr(
        std::path::PathBuf::from(env!("CARGO_BIN_EXE_stat")),
        &format!("{}/*", dir.display()),
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!err.contains("panicked"), "got {:?}", err);
}
