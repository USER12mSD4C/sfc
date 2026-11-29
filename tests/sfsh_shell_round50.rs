use std::process::Command;

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(args)
        .output()
        .expect("run sfsh");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn extglob_requires_parse_time_enable() {
    let (stdout, stderr, code) = run(&["-c", "case x in +(x)) echo yes;; esac"]);
    assert_eq!(stdout, "");
    assert!(stderr.contains("syntax error"), "stderr={stderr}");
    assert_eq!(code, 2);

    let (stdout, stderr, code) = run(&[
        "-c",
        "shopt -s extglob; case x in +(x)) echo yes;; esac",
    ]);
    assert_eq!(stdout, "");
    assert!(stderr.contains("syntax error"), "stderr={stderr}");
    assert_eq!(code, 2);
}

#[test]
fn extglob_from_previous_line_or_option_is_accepted() {
    let (stdout, stderr, code) = run(&[
        "-c",
        "shopt -s extglob\ncase x in +(x)) echo yes;; esac",
    ]);
    assert_eq!(stdout, "yes\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);

    let (stdout, stderr, code) = run(&[
        "-O",
        "extglob",
        "-c",
        "case x in +(x)) echo yes;; esac",
    ]);
    assert_eq!(stdout, "yes\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}

#[test]
fn extglob_looking_text_inside_quotes_is_not_a_syntax_error() {
    let (stdout, stderr, code) = run(&["-c", "echo '+(x)'; echo \"+(y)\""]);
    assert_eq!(stdout, "+(x)\n+(y)\n");
    assert_eq!(stderr, "");
    assert_eq!(code, 0);
}
