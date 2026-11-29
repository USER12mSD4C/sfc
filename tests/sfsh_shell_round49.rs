use std::process::Command;

fn run(script: &str) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn associative_key_order_matches_bash_hash_order() {
    let (stdout, stderr, code) =
        run(r#"declare -A m=([a]=1 [b]=2 [c]=3); printf "<%s>\n" "${!m[@]}""#);
    assert_eq!(stdout, "<c>\n<b>\n<a>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) =
        run(r#"declare -A m=([x]=1 [y]=2 [z]=3); printf "<%s>\n" "${!m[@]}""#);
    assert_eq!(stdout, "<z>\n<y>\n<x>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(
        r#"declare -A m=([a]=1 [b]=1 [c]=1 [d]=1 [e]=1 [f]=1 [g]=1 [h]=1); printf "<%s>\n" "${!m[@]}""#,
    );
    assert_eq!(stdout, "<h>\n<g>\n<f>\n<e>\n<d>\n<c>\n<b>\n<a>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}

#[test]
fn associative_value_order_matches_bash_hash_order() {
    let (stdout, stderr, code) =
        run(r#"declare -A m=([a]=1 [b]=2 [c]=3); printf "<%s>\n" "${m[@]}""#);
    assert_eq!(stdout, "<3>\n<2>\n<1>\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
