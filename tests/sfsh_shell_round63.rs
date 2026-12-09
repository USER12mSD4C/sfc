use std::process::Command;

fn run(script: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sfsh"))
        .arg("-c")
        .arg(script)
        .output()
        .expect("run sfsh");
    assert!(
        out.status.success(),
        "script failed: {script}\nstderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn fnv1a64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

// Expected orders in this file come from GNU bash 5.3.15.

#[test]
fn mixed_key_iteration_matches_bash() {
    assert_eq!(
        run(r#"declare -A m; for k in foo bar baz qux quux corge grault garply waldo fred plugh xyzzy thud; do m[$k]=1; done; echo "${!m[@]}""#),
        "thud xyzzy corge quux fred waldo qux foo bar baz plugh grault garply\n"
    );
    assert_eq!(
        run(r#"declare -A m; for i in 0 1 2 3 4; do m[k$i]=$i; done; echo "${!m[@]}""#),
        "k4 k0 k1 k2 k3\n"
    );
}

#[test]
fn update_keeps_position() {
    assert_eq!(
        run(r#"declare -A m; m[a]=1; m[b]=2; m[c]=3; m[a]=9; echo "${!m[@]} = ${m[a]}""#),
        "c b a = 9\n"
    );
}

#[test]
fn collision_chain_reorders_on_readd() {
    // k0, k237 and k642 all hash into the same bucket.
    assert_eq!(
        run(r#"declare -A m; m[k0]=0; m[k237]=1; m[k642]=2; m[zz]=3; echo "${!m[@]}""#),
        "zz k642 k237 k0\n"
    );
    assert_eq!(
        run(r#"declare -A m; m[k0]=0; m[k237]=1; m[k642]=2; m[zz]=3; unset "m[k237]"; m[k237]=4; echo "${!m[@]}""#),
        "zz k237 k642 k0\n"
    );
    assert_eq!(
        run(r#"declare -A m; m[k0]=0; m[k237]=1; m[k642]=2; m[zz]=3; unset "m[k0]"; echo "${!m[@]}""#),
        "zz k642 k237\n"
    );
}

#[test]
fn growth_boundary_matches_bash() {
    // 2049 entries cross the first rehash (1024 -> 4096 buckets).
    let mut script = String::from("declare -A m; ");
    for i in 0..2049 {
        script.push_str(&format!("m[k{i}]={i}; "));
    }
    script.push_str(r#"echo "${!m[@]}""#);
    let out = run(&script);
    let order: Vec<&str> = out.split_whitespace().collect();
    assert_eq!(order.len(), 2049);
    assert_eq!(order[0], "k1698");
    assert_eq!(order[2048], "k1048");
    assert_eq!(fnv1a64(&order.join(" ")), 0x726d_1524_c740_5610);
}

#[test]
fn deletion_after_growth_matches_bash() {
    let mut script = String::from("declare -A m; ");
    for i in 0..2049 {
        script.push_str(&format!("m[k{i}]={i}; "));
    }
    script.push_str(r#"unset "m[k100]"; unset "m[k1500]"; m[knew]=1; echo "${!m[@]}""#);
    let out = run(&script);
    let order: Vec<&str> = out.split_whitespace().collect();
    assert_eq!(order.len(), 2048);
    assert_eq!(order[0], "k1698");
    assert_eq!(order[2047], "k1048");
    assert_eq!(fnv1a64(&order.join(" ")), 0x1a0b_66e0_7418_78cc);
}
