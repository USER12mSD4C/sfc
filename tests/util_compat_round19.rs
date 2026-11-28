use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(bin: &str, args: &[&str], cwd: &Path) -> Output {
    let bin_path = env!("CARGO_BIN_EXE_ptx")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{bin}"))
        .unwrap();
    Command::new(bin_path)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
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
    let dir = std::env::temp_dir().join(format!("sfc-round19-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup_cp(dir: &Path) {
    use std::io::Write;
    fs::write(dir.join("a"), "alpha 1\nalpha 2\n").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86400);
    let mut file = fs::File::create(dir.join("b")).unwrap();
    file.write_all(b"old\n").unwrap();
    file.set_modified(old).unwrap();
}

#[test]
fn cp_update_backup_and_link_options() {
    let update = tmp("cp-update");
    setup_cp(&update);
    assert_eq!(
        stdout(&run("cp", &["-u", "a", "b"], &update)),
        ""
    );
    assert_eq!(fs::read_to_string(update.join("b")).unwrap(), "alpha 1\nalpha 2\n");
    let _ = fs::remove_dir_all(&update);

    let backup = tmp("cp-backup");
    setup_cp(&backup);
    stdout(&run("cp", &["--backup=numbered", "a", "b"], &backup));
    assert!(backup.join("b.~1~").exists());
    assert_eq!(fs::read_to_string(backup.join("b.~1~")).unwrap(), "old\n");
    let _ = fs::remove_dir_all(&backup);

    let symlink = tmp("cp-symlink");
    setup_cp(&symlink);
    stdout(&run("cp", &["-s", "a", "link"], &symlink));
    assert_eq!(
        fs::read_link(symlink.join("link")).unwrap().to_string_lossy(),
        "a"
    );
    let _ = fs::remove_dir_all(&symlink);

    let hardlink = tmp("cp-hardlink");
    setup_cp(&hardlink);
    stdout(&run("cp", &["-l", "a", "hard"], &hardlink));
    use std::os::unix::fs::MetadataExt;
    assert_eq!(
        fs::metadata(hardlink.join("hard")).unwrap().ino(),
        fs::metadata(hardlink.join("a")).unwrap().ino()
    );
    let _ = fs::remove_dir_all(&hardlink);
}

#[test]
fn df_posix_header_matches_gnu() {
    let dir = tmp("df");
    let listing = stdout(&run("df", &["-P", "."], &dir));
    assert!(listing.starts_with(
        "Filesystem     1024-blocks      Used Available Capacity Mounted on\n"
    ));
    let _ = fs::remove_dir_all(&dir);
}
