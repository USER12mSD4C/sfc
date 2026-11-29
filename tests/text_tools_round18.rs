//! Round 18: awk gsub/sub/gensub replacement escape semantics.

use std::process::Command;

fn run_awk(prog: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_awk"))
        .arg(prog)
        .output()
        .expect("run awk");
    assert!(out.status.success(), "awk failed: {:?}", out);
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn gsub_replacement_ampersand_is_literal() {
    let out = run_awk(r#"BEGIN{s="foo"; gsub(/o/,"\\&",s); print s}"#);
    assert_eq!(out, "f&&\n");
    let out = run_awk(r#"BEGIN{s="abc"; gsub(/b/,"x\\&y",s); print s}"#);
    assert_eq!(out, "ax&yc\n");
}

#[test]
fn sub_replacement_ampersand_is_literal() {
    let out = run_awk(r#"BEGIN{s="foo"; sub(/o/,"\\&\\&",s); print s}"#);
    assert_eq!(out, "f&&o\n");
}

#[test]
fn gensub_replacement_ampersand_is_literal() {
    let out = run_awk(r#"BEGIN{print gensub(/o/,"\\&","g","foo")}"#);
    assert_eq!(out, "f&&\n");
    let out = run_awk(r#"BEGIN{print gensub(/o/,"\\&","1","foo")}"#);
    assert_eq!(out, "f&o\n");
}

#[test]
fn replacement_backslash_backslash_and_unknown_escape() {
    let out = run_awk(r#"BEGIN{s="foo"; gsub(/o/,"\\\\&",s); print s}"#);
    assert_eq!(out, "f\\o\\o\n");
    let out = run_awk(r#"BEGIN{s="a"; gsub(/a/,"\\n",s); print s}"#);
    assert_eq!(out, "\\n\n");
}

#[test]
fn gensub_replacement_c_escapes() {
    let out = run_awk(r#"BEGIN{print gensub(/a/,"\n","g","a")}"#);
    assert_eq!(out, "\n\n");
    let out = run_awk(r#"BEGIN{print gensub(/a/,"\t","g","a")}"#);
    assert_eq!(out, "\t\n");
}
