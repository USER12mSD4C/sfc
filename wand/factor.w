sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn do_factor(u64 v) {
    u64 n = v;
    u64 d = 3;
    print_number(v);
    print_string(":");
    if (v > 1) {
        n = v;
        while (n % 2 == 0) { print_string(" 2"); n = n / 2; }
        while (d <= n / d) {
            while (n % d == 0) {
                print_char(32);
                print_number(d);
                n = n / d;
            }
            d = d + 2;
        }
        if (n > 1) { print_char(32); print_number(n); }
    }
    print_char(10);
}

// Returns 1 for an invalid or overflowing token.
fn do_token(u8* tok) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 digits = 0;
    while (tok[i] != 0) {
        u8 c = tok[i];
        if (c < 48 || c > 57) {
            eprint("factor: '");
            eprint(tok);
            eprint("' is not a valid positive integer\n");
            return(1);
        }
        u64 d = (u64)(c - 48);
        if (v > (18446744073709551615 - d) / 10) {
            eprint("factor: '");
            eprint(tok);
            eprint("' is too large\n");
            return(1);
        }
        v = v * 10 + d;
        digits = digits + 1;
        i = i + 1;
    }
    if (digits == 0) { return(1); }
    do_factor(v);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 rc = 0;
    u64 i = 1;
    u64 tn = 0;
    u64 k = 0;
    u64 nn = 0;
    i64 n = 0;
    u8 c = 0;
    u8 tok[64];
    u8 buf[32768];

    if (argc > 1) {
        while (i < argc) {
            u8* a = get_arg(argv, i);
            if (strcmp(a, "--") == 0) { i = i + 1; continue; }
            rc = rc | do_token(a);
            i = i + 1;
        }
        out_flush();
        return(rc);
    }
    while (1) {
        n = sys_read(0, buf*adr, 32768);
        if (n <= 0) { break; }
        nn = (u64)n;
        k = 0;
        while (k < nn) {
            c = buf[k];
            if (c == 32 || c == 9 || c == 10 || c == 13) {
                if (tn > 0) { tok[tn] = 0; rc = rc | do_token(tok*adr); tn = 0; }
            } else if (tn < 63) {
                tok[tn] = c;
                tn = tn + 1;
            }
            k = k + 1;
        }
    }
    if (tn > 0) { tok[tn] = 0; rc = rc | do_token(tok*adr); }
    out_flush();
    return(rc);
}
