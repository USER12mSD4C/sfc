use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    home: PathBuf,
    lem_home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "sfc-lem-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let lem_home = root.join("lem");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&lem_home).unwrap();
        Self { home, lem_home }
    }

    fn run(&self, script: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_sfsh"))
            .arg("-c")
            .arg(script)
            .env("HOME", &self.home)
            .env("LEM_HOME", &self.lem_home)
            .env_remove("LEM_ENV")
            .output()
            .unwrap()
    }

    fn stdout(&self, script: &str) -> String {
        let out = self.run(script);
        assert!(
            out.status.success(),
            "script failed: {}\nstderr: {}",
            script,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(root) = self.home.parent() {
            let _ = fs::remove_dir_all(root);
        }
    }
}

#[test]
fn create_list_and_status() {
    let f = Fixture::new();
    assert_eq!(f.stdout("lem list"), "no environments\n");
    assert!(f.stdout("lem create dev").contains("created environment 'dev'"));
    assert!(f.stdout("lem list").contains("dev"));
    let status = f.stdout("lem status dev");
    assert!(status.contains("environment: dev"));
    assert!(status.contains("backend:"));
    assert!(status.contains("enter: sfsh lem enter dev"));
}

#[test]
fn environment_names_cannot_escape_the_store() {
    let f = Fixture::new();
    let out = f.run("lem create ../evil");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid environment name"));
    assert_eq!(f.stdout("lem list"), "no environments\n");
}

#[test]
fn variables_expand_and_export_is_shell_safe() {
    let f = Fixture::new();
    f.stdout("lem create dev");
    f.stdout("lem config dev backend=generic");
    f.stdout("lem set dev ROOT=/opt/dev");
    f.stdout("lem set dev BIN='${ROOT}/bin'");
    f.stdout("lem set dev MSG='hello world'");
    let exported = f.stdout("lem export dev");
    assert!(exported.contains("export ROOT='/opt/dev'"));
    assert!(exported.contains("export BIN='/opt/dev/bin'"));
    assert!(exported.contains("export MSG='hello world'"));
    assert!(exported.contains("export LEM_ENV='dev'"));

    f.stdout("lem set dev BIN='${ROOT}/sbin'");
    let updated = f.stdout("lem export dev");
    assert!(updated.contains("export BIN='/opt/dev/sbin'"));
}

#[test]
fn exec_resolves_programs_from_environment_path() {
    let f = Fixture::new();
    f.stdout("lem create dev");
    f.stdout("lem config dev backend=generic");
    f.stdout("lem set dev LEM_MARK=works");
    let out = f.run("lem exec dev /usr/bin/printenv LEM_MARK");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "works\n");
}

#[test]
fn package_and_environment_management() {
    let f = Fixture::new();
    f.stdout("lem create base sys-devel/gcc");
    f.stdout("lem config base backend=generic");
    f.stdout("lem add base app-editors/vim");
    let status = f.stdout("lem status base");
    assert!(status.contains("sys-devel/gcc [listed]"));
    assert!(status.contains("app-editors/vim [listed]"));

    f.stdout("lem clone base copy");
    f.stdout("lem rename copy dev");
    f.stdout("lem rm-pkg dev app-editors/vim");
    let status = f.stdout("lem status dev");
    assert!(!status.contains("app-editors/vim"));
    assert!(status.contains("sys-devel/gcc [listed]"));

    f.stdout("lem remove dev");
    let envs = f.stdout("lem list");
    assert!(envs.contains("base"));
    assert!(!envs.contains("dev"));
}

#[test]
fn active_environment_is_markers_in_list_and_status() {
    let f = Fixture::new();
    f.stdout("lem create dev");
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg("lem list; lem status")
        .env("HOME", &f.home)
        .env("LEM_HOME", &f.lem_home)
        .env("LEM_ENV", "dev")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("* dev"));
    assert!(stdout.contains("environment: dev (active)"));
}

#[test]
fn unknown_backend_fails_loudly() {
    let f = Fixture::new();
    f.stdout("lem create dev");
    let out = f.run("lem config dev backend=nope");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown lem backend"));
}
