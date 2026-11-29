use std::io::Write;
use std::process::{Command, Stdio};

fn run_awk(program: &str) -> (Vec<u8>, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_awk"))
        .arg(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"").unwrap();
    let out = child.wait_with_output().unwrap();
    (out.stdout, out.status.code().unwrap_or(-1))
}

fn awk(program: &str) -> Vec<u8> {
    let (out, rc) = run_awk(program);
    assert_eq!(rc, 0, "program failed: {program}");
    out
}

#[test]
fn awk_asort_order_modes() {
    assert_eq!(
        awk(r#"BEGIN{a[1]=10;a[2]=2;a[3]=1;n=asort(a);print n,a[1],a[2],a[3]}"#),
        b"3 1 2 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[1]=-2;a[2]=10;a[3]=-1;asort(a,d);print d[1],d[2],d[3]}"#),
        b"-2 -1 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[1]=10;a[2]=2;a[3]=1;asort(a,d,"@val_num_asc");print d[1],d[2],d[3]}"#),
        b"1 2 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[1]=1;a[2]=10;a[3]=2;asort(a,d,"@val_num_desc");print d[1],d[2],d[3]}"#),
        b"10 2 1\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[1]=1;a[2]=10;a[3]=2;asort(a,d,"@val_str_desc");print d[1],d[2],d[3]}"#),
        b"2 10 1\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[1]=10;a[2]=2;a[3]=1;asort(a,d,"@val_type_asc");print d[1],d[2],d[3]}"#),
        b"1 2 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]="j";a[2]="b";a[1]="a";asort(a,d,"@ind_str_asc");print d[1],d[2],d[3]}"#),
        b"a j b\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]="j";a[2]="b";a[1]="a";asort(a,d,"@ind_num_desc");print d[1],d[2],d[3]}"#),
        b"j b a\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]="j";a[2]="b";a[1]="a";asort(a,d,"@ind_str_desc");print d[1],d[2],d[3]}"#),
        b"b j a\n"
    );
    assert_eq!(
        awk(r#"function cmp(i1,v1,i2,v2){return (v1>v2)?-1:((v1<v2)?1:0)} BEGIN{a[1]=3;a[2]=1;a[3]=2;asort(a,d,"cmp");print d[1],d[2],d[3]}"#),
        b"3 2 1\n"
    );
}

#[test]
fn awk_asorti_order_modes() {
    assert_eq!(
        awk(r#"BEGIN{a[10]=1;a[2]=2;a[1]=3;asorti(a,d,"@ind_num_asc");print d[1],d[2],d[3]}"#),
        b"1 2 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]=1;a[2]=2;a[1]=3;asorti(a,d,"@ind_num_desc");print d[1],d[2],d[3]}"#),
        b"10 2 1\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]=1;a[2]=2;a[1]=3;asorti(a,d,"@ind_str_desc");print d[1],d[2],d[3]}"#),
        b"2 10 1\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]=2;a[2]=10;a[1]=1;asorti(a,d,"@val_num_desc");print d[1],d[2],d[3]}"#),
        b"2 10 1\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]=2;a[2]=10;a[1]=1;asorti(a,d,"@val_str_asc");print d[1],d[2],d[3]}"#),
        b"1 2 10\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a[10]=2;a[2]=10;a[1]=1;asorti(a,d,"@val_str_desc");print d[1],d[2],d[3]}"#),
        b"10 2 1\n"
    );
    assert_eq!(
        awk(r#"function cmp(i1,v1,i2,v2){return (i1>i2)?-1:1} BEGIN{a["a"]=1;a["b"]=2;asorti(a,d,"cmp");print d[1],d[2]}"#),
        b"b a\n"
    );
}

#[test]
fn awk_sorted_in_controls_for_in() {
    assert_eq!(
        awk(r#"BEGIN{PROCINFO["sorted_in"]="@val_num_asc";a[1]=10;a[2]=2;for(i in a)printf "%s ",a[i];print ""}"#),
        b"2 10 \n"
    );
    assert_eq!(
        awk(r#"BEGIN{PROCINFO["sorted_in"]="@val_num_desc";a[1]=2;a[2]=10;for(i in a)printf "%s ",a[i];print ""}"#),
        b"10 2 \n"
    );
    assert_eq!(
        awk(r#"BEGIN{PROCINFO["sorted_in"]="@val_str_desc";a[10]=2;a[2]=10;a[1]=1;for(i in a)printf "%s ",a[i];print ""}"#),
        b"2 10 1 \n"
    );
    assert_eq!(
        awk(r#"BEGIN{PROCINFO["sorted_in"]="@ind_num_asc";a[10]=1;a[2]=2;for(i in a)printf "%s ",i;print ""}"#),
        b"2 10 \n"
    );
    assert_eq!(
        awk(r#"BEGIN{PROCINFO["sorted_in"]="@ind_str_desc";a["a"]=1;a["b"]=2;for(i in a)printf "%s ",i;print ""}"#),
        b"b a \n"
    );
    assert_eq!(
        awk(r#"function cmp(i1,v1,i2,v2){return (i1>i2)?-1:1} BEGIN{PROCINFO["sorted_in"]="cmp";a[1]=1;a[2]=2;for(i in a)printf "%s ",i;print ""}"#),
        b"2 1 \n"
    );
}

#[test]
fn awk_asort_destination_preserves_source() {
    assert_eq!(
        awk(r#"BEGIN{a[1]=2;a[2]=1;asort(a,d,"@val_num_asc");print a[1],a[2],d[1],d[2]}"#),
        b"2 1 1 2\n"
    );
    assert_eq!(
        awk(r#"BEGIN{a["b"]=1;a["a"]=2;asorti(a,d,"@ind_str_asc");print a["a"],a["b"],d[1],d[2]}"#),
        b"2 1 a b\n"
    );
}
