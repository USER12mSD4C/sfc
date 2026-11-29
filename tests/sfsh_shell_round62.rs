use std::process::Command;

fn run(script: &str) -> (String, String, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    )
}

#[test]
fn associative_assignment_accepts_expanded_subscript() {
    let (stdout, stderr, code) = run(
        "declare -A a; k=x; a[$k]=one; v=two; a[y]=$v; echo ${a[x]} ${a[y]} ${!a[@]}",
    );
    assert_eq!(stdout, "one two y x\n");
    assert_eq!(stderr, "");
    assert_eq!(code, Some(0));
}

#[test]
fn indexed_assignment_accepts_expanded_subscript() {
    let (stdout, stderr, code) = run("a=(); i=2; a[$i]=seven; echo ${a[2]} ${#a[@]}");
    assert_eq!(stdout, "seven 1\n");
    assert_eq!(stderr, "");
    assert_eq!(code, Some(0));
}
