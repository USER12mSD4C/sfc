use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(script: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"").unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(script: &str) -> String {
    let o = run(script);
    assert!(o.status.success(), "script failed: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn declare_export_readonly_print() {
    let o = stdout("x=hi; declare -p x");
    assert_eq!(o, "declare -- x=\"hi\"\n");
    let o = stdout("export y=yo; export -p | grep 'declare -x y='");
    assert_eq!(o, "declare -x y=\"yo\"\n");
    let o = stdout("readonly z=ro; readonly -p | grep 'declare -r z='");
    assert_eq!(o, "declare -r z=\"ro\"\n");
}

#[test]
fn set_o_uses_bash_padding() {
    let o = stdout("set -o | grep errexit");
    assert_eq!(o, "errexit        \toff\n");
}

#[test]
fn ulimit_all_reports_all_resources() {
    let o = stdout("ulimit -a");
    assert!(o.starts_with("real-time non-blocking time  (microseconds, -R) "));
    assert!(o.contains("core file size              (blocks, -c) "));
    assert!(o.contains("open files                          (-n) "));
    assert_eq!(o.lines().count(), 17);
}

#[test]
fn caller_reports_enclosing_function() {
    let o = stdout("f(){ g; }; g(){ caller 0 | cut -d' ' -f1,2; }; f");
    assert_eq!(o, "1 f\n");
    let o = stdout("f(){ caller; }; f");
    assert_eq!(o, "1 NULL\n");
    let o = run("f(){ caller 1; }; f");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn let_evaluates_all_expressions() {
    let o = stdout("let 'a=1' 'a+=2'; echo $a");
    assert_eq!(o, "3\n");
}

#[test]
fn conditional_option_test() {
    let o = stdout("set -e; [[ -o errexit ]] && echo yes");
    assert_eq!(o, "yes\n");
    let o = stdout("[[ -o noglob ]] || echo no");
    assert_eq!(o, "no\n");
}

#[test]
fn mapfile_callback() {
    let o = stdout("f(){ echo 'cb'; }; printf 'a\\n' | mapfile -C f -c 1 a; echo len=${#a[@]}");
    assert_eq!(o, "cb\nlen=0\n");
}

#[test]
fn parameter_attribute_transforms() {
    let o = stdout("declare -a a=x; echo ${a@a}");
    assert_eq!(o, "a\n");
    let o = stdout("declare -A m=([k]=v); echo ${m@a} \"<${m@k}>\"");
    assert_eq!(o, "A <>\n");
}

#[test]
fn kill_lists_signals_as_table() {
    let o = stdout("kill -l | head -2");
    assert_eq!(
        o,
        " 1) SIGHUP\t 2) SIGINT\t 3) SIGQUIT\t 4) SIGILL\t 5) SIGTRAP\n 6) SIGABRT\t 7) SIGBUS\t 8) SIGFPE\t 9) SIGKILL\t10) SIGUSR1\n"
    );
}
