use std::process::Command;

fn out(script: &str) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn regex_from_variable() {
    assert_eq!(out(r#"re="[a-z]+"; [[ abc =~ $re ]] && echo yes"#), "yes\n");
    assert_eq!(out(r#"re="[a-z]+"; [[ abc =~ "$re" ]] && echo yes"#), "");
    assert_eq!(out("[[ abc =~ ^a.c$ ]] && echo yes"), "yes\n");
}

#[test]
fn unset_assoc_element() {
    assert_eq!(
        out(r#"declare -A m=([a]=1 [b]=2); unset "m[a]"; echo ${!m[@]}"#),
        "b\n"
    );
    assert_eq!(
        out("a=(1 2 3); unset a[1]; echo ${a[@]}"),
        "1 3\n"
    );
}

#[test]
fn export_preserves_array_type() {
    assert_eq!(
        out("export -a a=(1 2); declare -p a"),
        "declare -ax a=([0]=\"1\" [1]=\"2\")\n"
    );
}
