//! Round 20: awk printf/sprintf conversion compatibility.

use std::process::{Command, Output};

fn awk(program: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_awk"))
        .arg(program)
        .output()
        .expect("run awk")
}

fn out(program: &str) -> Vec<u8> {
    let result = awk(program);
    assert!(
        result.status.success(),
        "awk failed: {program}; stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn printf_numeric_string_prefixes() {
    assert_eq!(
        out(r#"BEGIN{printf "%d|%d|%d|%d\n","12abc","-12x","+12x","007x"}"#),
        b"12|-12|12|7\n"
    );
    assert_eq!(
        out(r#"BEGIN{printf "%i|%o|%o|%x\n","99z","77x","10z","255x"}"#),
        b"99|115|12|ff\n"
    );
    assert_eq!(
        out(r#"BEGIN{printf "%f|%f|%g|%g|%e\n","1.5x","42z","2.5x","0.001z","1.5z"}"#),
        b"1.500000|42.000000|2.5|0.001|1.500000e+00\n"
    );
}

#[test]
fn printf_unsigned_conversion() {
    assert_eq!(
        out(r#"BEGIN{printf "%u|%u\n",-1,4294967296}"#),
        b"18446744073709551615|4294967296\n"
    );
    assert_eq!(out(r#"BEGIN{printf "%u\n","12x"}"#), b"12\n");
    assert_eq!(
        out(r#"BEGIN{printf "%x|%o\n",-1,-1}"#),
        b"ffffffffffffffff|1777777777777777777777\n"
    );
    assert_eq!(out(r#"BEGIN{printf "%u\n",1e20}"#), b"1e+20\n");
}

#[test]
fn printf_c_emits_single_byte() {
    // 256 wraps to 0 and -1 wraps to 0xff; a string contributes its first byte.
    assert_eq!(
        out(r#"BEGIN{printf "[%c][%c][%c]\n",256,-1,"ABC"}"#),
        vec![b'[', 0, b']', b'[', 0xff, b']', b'[', b'A', b']', b'\n']
    );
}

#[test]
fn printf_alternate_form_and_zero_padding() {
    assert_eq!(
        out(r#"BEGIN{printf "[%#x][%#X][%#o][%#.3o]\n",255,255,8,8}"#),
        b"[0xff][0XFF][010][010]\n"
    );
    assert_eq!(
        out(r#"BEGIN{printf "[%#010x][%+010.2f]\n",255,1.5}"#),
        b"[0x000000ff][+000001.50]\n"
    );
}

#[test]
fn printf_hex_float_extensions() {
    assert_eq!(
        out(r#"BEGIN{printf "[%a][%A][%.2a]\n",1.5,1.5,1.5}"#),
        b"[0x1.8p+0][0X1.8P+0][0x1.80p+0]\n"
    );
    assert_eq!(
        out(r#"BEGIN{printf "[%a][%.0a][%a]\n",0.1,1.5,0}"#),
        b"[0x1.999999999999ap-4][0x2p+0][0x0p+0]\n"
    );
}

#[test]
fn printf_unknown_conversions_echo_percent() {
    assert_eq!(out(r#"BEGIN{printf "%q|%y|%z\n",1,2,3}"#), b"%q|%y|%z\n");
    // Unknown conversions do not consume arguments, so no fatal is raised.
    assert_eq!(out(r#"BEGIN{printf "%q %y\n"}"#), b"%q %y\n");
}

#[test]
fn printf_width_and_star_precision() {
    assert_eq!(
        out(r#"BEGIN{printf "[%6d][%10.2f][%.*f]\n","12x","1.5z",2,"1.5z"}"#),
        b"[    12][      1.50][1.50]\n"
    );
}

#[test]
fn sprintf_uses_same_conversions() {
    assert_eq!(
        out(r#"BEGIN{print sprintf("%d-%d|%x-%o|%f","12x","7y","255z","8z","1.5z")}"#),
        b"12-7|ff-10|1.500000\n"
    );
}

#[test]
fn printf_missing_args_is_fatal() {
    let result = awk(r#"BEGIN{printf "[%d][%s]\n", 1}"#);
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&result.stderr),
        "awk: cmd. line:1: fatal: not enough arguments to satisfy format string\n\t`[%d][%s]\n'\n\t      ^ ran out for this one\n"
    );

    let result = awk(r#"BEGIN{x=sprintf("[%s]\n")}"#);
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&result.stderr),
        "awk: cmd. line:1: fatal: not enough arguments to satisfy format string\n\t`[%s]\n'\n\t  ^ ran out for this one\n"
    );
}

#[test]
fn numeric_string_prefix_in_arithmetic() {
    assert_eq!(
        out(r#"BEGIN{a="12x"; print (a+0), (a==12), (a<13)}"#),
        b"12 0 1\n"
    );
}

#[test]
fn round17_sorted_in_still_works() {
    assert_eq!(
        out(r#"BEGIN{PROCINFO["sorted_in"]="@val_num_desc";a[1]=2;a[2]=10;for(i in a)printf "%s ",a[i];print ""}"#),
        b"10 2 \n"
    );
}

#[test]
fn round18_replacement_escapes_still_work() {
    assert_eq!(out(r#"BEGIN{s="foo"; gsub(/o/,"\\&",s); print s}"#), b"f&&\n");
}
