use std::process::{Command, Output};

fn run(args: &[&str], input: &[u8]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ptx"))
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input)?;
            child.wait_with_output()
        })
        .unwrap()
}

fn out(o: &Output) -> String {
    assert!(
        o.status.success(),
        "ptx failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

const TWO_LINES: &[u8] = b"one two three\nfour five six\n";

#[test]
fn ptx_dumb_output_centers_keywords() {
    assert_eq!(
        out(&run(&["-w", "40"], TWO_LINES)),
        concat!(
            "      two three four   five six         one\n",
            "       one two three   four five six\n",
            "   five six            one two three four\n",
            "     three four five   six          one two\n",
            "   six       one two   three four five\n",
            "   five six      one   two three four\n",
        )
    );
}

#[test]
fn ptx_wide_output_centers_keywords() {
    assert_eq!(
        out(&run(&["-w", "80"], b"alpha beta gamma\ndelta epsilon\n")),
        concat!(
            "                                           alpha beta gamma delta epsilon\n",
            "                                   alpha   beta gamma delta epsilon\n",
            "                        alpha beta gamma   delta epsilon\n",
            "                  alpha beta gamma delta   epsilon\n",
            "                              alpha beta   gamma delta epsilon\n",
        )
    );
}

#[test]
fn ptx_tail_does_not_change_explicit_width() {
    assert_eq!(
        out(&run(&["-w", "40", "-t"], TWO_LINES)),
        out(&run(&["-w", "40"], TWO_LINES))
    );
}

#[test]
fn ptx_auto_reference_narrows_width_and_marks_truncation() {
    assert_eq!(
        out(&run(&["-w", "40", "-A"], TWO_LINES)),
        concat!(
            ":2:      three four   five six     /two\n",
            ":2:      /two three   four five six\n",
            ":1:  four/            one two three\n",
            ":2:       four five   six    /two three\n",
            ":1:         one two   three four five/\n",
            ":1:  five/      one   two three four\n",
        )
    );
}

#[test]
fn ptx_truncation_marks_wraparound_fields() {
    let input = b"a b c d e f g h i j k l m n o p q r s t u v w x y z\n";
    let text = out(&run(&["-w", "40"], input));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 26);
    assert_eq!(lines[0], "   j k l m n o/        a b c d e f g h i");
    assert_eq!(lines[6], "         a b c d e f   g h i j k l m n o/");
}

#[test]
fn ptx_gnu_mode_remains_parseable() {
    let text = out(&run(&["-w", "40", "-G"], TWO_LINES));
    assert!(text.contains(".xx \"\" \"one\" \"two three\" \"\""));
    assert!(text.contains(".xx \"\" \"four\" \"five six\" \"\""));
}
