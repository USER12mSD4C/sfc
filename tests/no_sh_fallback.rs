use std::process::Command;

#[test]
fn chroot_default_shell_is_sfsh() {
    let exe = env!("CARGO_BIN_EXE_chroot");
    let out = Command::new(exe).arg("--help").output().unwrap();
    assert!(out.status.success());
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(help.contains("sfsh shell interactively"), "help: {help}");
    assert!(!help.contains("/bin/sh"), "help still advertises /bin/sh: {help}");
    assert!(!help.contains("/bin/bash"), "help still advertises /bin/bash: {help}");
}
