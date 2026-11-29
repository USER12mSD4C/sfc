// Focused integration tests for shell round 43: printf byte escapes must emit
// raw bytes, not Unicode code points derived from each byte value.
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run_bytes(script: &str) -> Vec<u8> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sfsh_round43_{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .args(["-c", script])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "stderr={:?}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

#[test]
fn printf_octal_escapes_emit_raw_bytes() {
    assert_eq!(run_bytes(r"printf '\303\251'"), b"\xc3\xa9");
    assert_eq!(run_bytes(r"printf 'A\303\251B'"), b"A\xc3\xa9B");
}

#[test]
fn printf_hex_escapes_emit_raw_bytes() {
    assert_eq!(run_bytes(r"printf '\xc3\xa9'"), b"\xc3\xa9");
}

#[test]
fn printf_percent_b_emits_raw_bytes() {
    assert_eq!(run_bytes(r"printf '%b' '\0303\0251'"), b"\xc3\xa9");
}

#[test]
fn printf_v_stores_raw_byte_sequence() {
    assert_eq!(run_bytes(r#"printf -v v '\303\251'; printf '%s' "$v""#), b"\xc3\xa9");
}

#[test]
fn command_substitution_keeps_raw_byte_sequence() {
    assert_eq!(
        run_bytes(r#"v=$(printf '\303\251'); printf '%s' "$v""#),
        b"\xc3\xa9"
    );
}

#[test]
fn ansi_c_quote_keeps_raw_byte_sequence() {
    assert_eq!(run_bytes(r#"v=$'\303\251'; printf '%s' "$v""#), b"\xc3\xa9");
}
