use std::path::PathBuf;
use std::process::Command;

fn bin(name: &str) -> PathBuf {
    let base = env!("CARGO_BIN_EXE_which")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap();
    PathBuf::from(base).join(name)
}

#[test]
fn which_finds_and_reports_missing() {
    let out = Command::new(bin("which"))
        .args(["ls"])
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "/usr/bin/ls\n");

    let out = Command::new(bin("which"))
        .args(["nosuchcmdXYZ"])
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no nosuchcmdXYZ"));
}

#[test]
fn which_all_lists_every_match() {
    let out = Command::new(bin("which"))
        .args(["-a", "sh"])
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "/usr/bin/sh\n/bin/sh\n");
}

#[test]
fn getconf_common_values() {
    let cases = [
        ("_NPROCESSORS_ONLN", "12"),
        ("ARG_MAX", "2097152"),
        ("LONG_BIT", "64"),
        ("PATH", "/bin:/usr/bin"),
        ("GNU_LIBC_VERSION", "glibc 2.43"),
        ("GNU_LIBPTHREAD_VERSION", "NPTL 2.43"),
    ];
    for (name, expected) in cases {
        let out = Command::new(bin("getconf"))
            .arg(name)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", name);
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim_end(), expected, "{}", name);
    }
}

#[test]
fn getconf_all_starts_with_expected_columns() {
    let out = Command::new(bin("getconf")).arg("-a").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next().unwrap_or("");
    assert_eq!(first, "LINK_MAX                            65000", "got {:?}", first);
}
