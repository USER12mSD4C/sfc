// Focused integration tests for shell round 46: indexed-array element
// assignment in `declare -a`, and per-element array transformation fields.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(script: &str) -> (String, String, i32) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round46_{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!["CARGO_BIN_EXE_sfsh"])
        .args(["-c", script])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn declare_indexed_array_with_explicit_subscript() {
    assert_eq!(
        run("declare -a a=([2]=x); echo ${#a[@]} ${a[2]}"),
        ("1 x\n".into(), String::new(), 0)
    );
    assert_eq!(
        run("declare -a a=([0]=x [3]=y z); printf '<%s>\\n' \"${a[@]}\""),
        ("<x>\n<y>\n<z>\n".into(), String::new(), 0)
    );
}

#[test]
fn array_substitution_expands_to_separate_quoted_fields() {
    assert_eq!(
        run("a=(x y z); printf '<%s>\\n' \"${a[@]/x/X}\" \"${a[@]//y/Y}\""),
        (
            "<X>\n<y>\n<z>\n<x>\n<Y>\n<z>\n".into(),
            String::new(),
            0
        )
    );
}

#[test]
fn array_star_substitution_joins_with_ifs() {
    assert_eq!(
        run("a=(x y); printf '<%s>\\n' \"${a[*]/x/X}\""),
        ("<X y>\n".into(), String::new(), 0)
    );
}

#[test]
fn array_removal_expands_to_separate_quoted_fields() {
    assert_eq!(
        run("a=(abc axc); printf '<%s>\\n' \"${a[@]#a}\" \"${a[@]%c}\""),
        ("<bc>\n<xc>\n<ab>\n<ax>\n".into(), String::new(), 0)
    );
}
