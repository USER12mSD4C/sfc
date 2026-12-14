sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.kill
    u64 parse_ok = 0;
EOS

fn upper(u8 c) -> u8 {
    if (c >= 97 && c <= 122) { return((u8)(c - 32)); }
    return(c);
}

fn is_digit(u8 c) -> u64 {
    if (c >= 48 && c <= 57) { return(1); }
    return(0);
}

fn sigs() -> u8* {
    return("HUP INT QUIT ILL TRAP ABRT BUS FPE KILL USR1 SEGV USR2 PIPE ALRM TERM STKFLT CHLD CONT STOP TSTP TTIN TTOU URG XCPU XFSZ VTALRM PROF WINCH POLL PWR SYS");
}

// Start of the n-th (1-based) signal name in the table above.
fn name_of(u64 n) -> u8* {
    u64 w = 1;
    u8* p = sigs();
    if (n < 1) { return(null); }
    while (w < n && p[0] != 0) {
        while (p[0] != 0 && p[0] != 32) { p = p + 1; }
        while (p[0] == 32) { p = p + 1; }
        w = w + 1;
    }
    if (w != n) { return(null); }
    return(p);
}

fn word_len(u8* p) -> u64 {
    u64 n = 0;
    while (p[n] != 0 && p[n] != 32) { n = n + 1; }
    return(n);
}

fn print_word(u8* p) {
    while (p[0] != 0 && p[0] != 32) { print_char(p[0]); p = p + 1; }
}

// Compare a table word with a NUL-terminated name, ignoring case.
fn word_eq(u8* p, u8* s) -> u64 {
    u64 i = 0;
    while (s[i] != 0) {
        if (p[i] == 0 || p[i] == 32) { return(0); }
        if (upper(p[i]) != upper(s[i])) { return(0); }
        i = i + 1;
    }
    if (p[i] == 0 || p[i] == 32) { return(1); }
    return(0);
}

fn parse_sig(u8* s) -> i64 {
    u64 i = 0;
    u64 v = 0;
    u64 w = 1;
    u8* q = null;
    u8* p = null;
    if (s[0] == 0) { return(-1); }
    if (upper(s[0]) == 83 && upper(s[1]) == 73 && upper(s[2]) == 71) { i = 3; }
    q = s + i;
    if (q[0] == 0) { return(-1); }
    if (is_digit(q[0]) == 1) {
        while (q[0] != 0) {
            if (is_digit(q[0]) == 0) { return(-1); }
            v = v * 10 + (q[0] - 48);
            q = q + 1;
        }
        return((i64)v);
    }
    if (word_eq(q, "RTMIN") == 1) {
        if (q[5] == 0) { return(34); }
        if (q[5] == 43) { return((i64)(34 + atoi(q + 6))); }
        return(-1);
    }
    if (word_eq(q, "RTMAX") == 1) {
        if (q[5] == 0) { return(64); }
        if (q[5] == 45) { return((i64)(64 - atoi(q + 6))); }
        return(-1);
    }
    while (w <= 31) {
        p = name_of(w);
        if (word_eq(p, q) == 1) { return((i64)w); }
        w = w + 1;
    }
    if (word_eq("IOT", q) == 1) { return(6); }
    if (word_eq("CLD", q) == 1) { return(17); }
    if (word_eq("IO", q) == 1) { return(29); }
    return(-1);
}

fn unknown(u8* a) {
    eprint("kill: unknown signal name ");
    eprint(a);
    eprint("\n");
}

fn print_rt(u64 n) {
    print_string("RTMIN");
    if (n > 34) {
        print_char(43);
        print_number(n - 34);
    }
    print_char(10);
}

fn list_one(u8* a) {
    u64 numeric = 1;
    u64 i = 0;
    i64 v = 0;
    while (a[i] != 0) {
        if (is_digit(a[i]) == 0) { numeric = 0; }
        i = i + 1;
    }
    v = parse_sig(a);
    if (numeric == 1) {
        if (v == 0) { print_char(48); print_char(10); return; }
        if (v >= 1 && v <= 31) { print_word(name_of((u64)v)); print_char(10); return; }
        if (v >= 34 && v <= 64) { print_rt((u64)v); return; }
        unknown(a);
        return;
    }
    if (v > 0) { print_number((u64)v); print_char(10); return; }
    unknown(a);
}

fn list_all() {
    u64 n = 1;
    while (n <= 31) {
        print_word(name_of(n));
        if (n % 16 == 0 || n == 31) { print_char(10); } else { print_char(32); }
        n = n + 1;
    }
}

fn table() {
    u64 n = 1;
    u64 len = 0;
    while (n <= 31) {
        if (n < 10) { print_char(32); }
        print_number(n);
        print_char(32);
        print_word(name_of(n));
        len = word_len(name_of(n));
        // GNU trims the padding at the end of each line, except the last.
        if (n % 7 != 0 || n == 31) {
            while (len < 8) { print_char(32); len = len + 1; }
        }
        if (n % 7 == 0 || n == 31) { print_char(10); }
        n = n + 1;
    }
}

fn parse_pid(u8* s) -> i64 {
    u64 i = 0;
    u64 neg = 0;
    u64 v = 0;
    kill:parse_ok = 0;
    if (s[0] == 45) { neg = 1; i = 1; }
    if (s[i] == 0) { return(0); }
    while (s[i] != 0) {
        if (is_digit(s[i]) == 0) { return(0); }
        v = v * 10 + (s[i] - 48);
        i = i + 1;
    }
    kill:parse_ok = 1;
    if (neg == 1) { return(0 - (i64)v); }
    return((i64)v);
}

fn eprint_pid(i64 pid) {
    if (pid < 0) { eprint("-"); eprint_number((u64)(0 - pid)); }
    else { eprint_number((u64)pid); }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 mode = 0;
    u64 rc = 0;
    u64 first = argc;
    i64 sig = 15;
    i64 pid = 0;
    u64 r = 0;
    u64 err = 0;
    u8* a = null;

    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "-l") == 0 || strcmp(a, "--list") == 0) { mode = 1; i = i + 1; first = i; break; }
        if (strcmp(a, "-L") == 0 || strcmp(a, "--table") == 0) { mode = 2; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-s") == 0 || strcmp(a, "--signal") == 0 || strcmp(a, "-n") == 0) {
            i = i + 1;
            if (i >= argc) { eprint("kill: option requires an argument\n"); return(1); }
            sig = parse_sig(get_arg(argv, i));
            if (sig < 0) { eprint("kill: invalid signal\n"); return(1); }
            i = i + 1;
            continue;
        }
        if (strncmp(a, "--signal=", 9) == 0) {
            sig = parse_sig(a + 9);
            if (sig < 0) { eprint("kill: invalid signal\n"); return(1); }
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) {
            sig = parse_sig(a + 1);
            if (sig < 0) { eprint("kill: invalid signal\n"); return(1); }
            i = i + 1;
            continue;
        }
        first = i;
        break;
    }

    if (mode == 2) { table(); return(0); }
    if (mode == 1) {
        if (first >= argc) { list_all(); return(0); }
        i = first;
        while (i < argc) { list_one(get_arg(argv, i)); i = i + 1; }
        return(0);
    }
    if (first >= argc) {
        eprint("Usage:\n kill [options] <pid> [...]\n\nOptions:\n <pid> [...]            send signal to every <pid> listed\n -<signal>, -s, --signal <signal>\n                        specify the <signal> to be sent\n -l, --list=[<signal>]  list all signal names, or convert one to a name\n -L, --table            list all signal names in a nice table\n");
        return(1);
    }
    i = first;
    while (i < argc) {
        a = get_arg(argv, i);
        pid = parse_pid(a);
        if (kill:parse_ok == 0) {
            eprint("kill: failed to parse argument: '");
            eprint(a);
            eprint("'\n");
            rc = 1;
            i = i + 1;
            continue;
        }
        r = sys_kill((u64)pid, (u64)sig);
        if (syscall_error(r) == 1) {
            err = 0 - r;
            eprint("kill: (");
            eprint_pid(pid);
            eprint("): ");
            eprint(strerror(err));
            eprint("\n");
            rc = 1;
        }
        i = i + 1;
    }
    return(rc);
}
