sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn t_exists(u8* p) -> u64 { Stat st; if (path_stat(p, st*adr) == 0) { return(1); } return(0); }
fn t_file(u8* p) -> u64 { Stat st; if (path_stat(p, st*adr) != 0) { return(0); } if ((st.mode & S_IFMT) == S_IFREG) { return(1); } return(0); }
fn t_dir(u8* p) -> u64 { Stat st; if (path_stat(p, st*adr) != 0) { return(0); } if ((st.mode & S_IFMT) == S_IFDIR) { return(1); } return(0); }
fn t_link(u8* p) -> u64 { Stat st; if (path_lstat(p, st*adr) != 0) { return(0); } if ((st.mode & S_IFMT) == S_IFLNK) { return(1); } return(0); }

fn is_int(u8* s) -> u64 {
    u64 i = 0;
    if (s[0] == 45 || s[0] == 43) { i = 1; }
    if (s[i] == 0) { return(0); }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn test_unary(u8* op, u8* arg) -> u64 {
    if (strcmp(op, "-e") == 0) { return(t_exists(arg)); }
    if (strcmp(op, "-f") == 0) { return(t_file(arg)); }
    if (strcmp(op, "-d") == 0) { return(t_dir(arg)); }
    if (strcmp(op, "-L") == 0 || strcmp(op, "-h") == 0) { return(t_link(arg)); }
    if (strcmp(op, "-s") == 0) { Stat st; if (path_stat(arg, st*adr) != 0) { return(0); } if (st.size > 0) { return(1); } return(0); }
    if (strcmp(op, "-r") == 0) { if (sys_access(arg, R_OK) == 0) { return(1); } return(0); }
    if (strcmp(op, "-w") == 0) { if (sys_access(arg, W_OK) == 0) { return(1); } return(0); }
    if (strcmp(op, "-x") == 0) { if (sys_access(arg, X_OK) == 0) { return(1); } return(0); }
    if (strcmp(op, "-z") == 0) { if (strlen(arg) == 0) { return(1); } return(0); }
    if (strcmp(op, "-n") == 0) { if (strlen(arg) != 0) { return(1); } return(0); }
    return(0);
}

fn test_binary(u8* a, u8* op, u8* b) -> u64 {
    if (strcmp(op, "=") == 0 || strcmp(op, "==") == 0) { if (strcmp(a, b) == 0) { return(1); } return(0); }
    if (strcmp(op, "!=") == 0) { if (strcmp(a, b) != 0) { return(1); } return(0); }
    if (is_int(a) == 1 && is_int(b) == 1) {
        i64 ai = 0; i64 bi = 0;
        strtoi64(a, ai*adr);
        strtoi64(b, bi*adr);
        if (strcmp(op, "-eq") == 0) { if (ai == bi) { return(1); } return(0); }
        if (strcmp(op, "-ne") == 0) { if (ai != bi) { return(1); } return(0); }
        if (strcmp(op, "-lt") == 0) { if (ai < bi) { return(1); } return(0); }
        if (strcmp(op, "-le") == 0) { if (ai <= bi) { return(1); } return(0); }
        if (strcmp(op, "-gt") == 0) { if (ai > bi) { return(1); } return(0); }
        if (strcmp(op, "-ge") == 0) { if (ai >= bi) { return(1); } return(0); }
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 n = argc - 1;
    u64 off = 1;
    u8* name = get_arg(argv, 0);
    u64 namelen = strlen(name);
    u8* last = null;
    // When invoked as `[`, the final argument must be `]`.
    if (namelen > 0 && name[namelen - 1] == 91) {
        if (n == 0) { eprint("[: missing ']'\n"); return(2); }
        last = get_arg(argv, argc - 1);
        if (strcmp(last, "]") != 0) { eprint("[: missing ']'\n"); return(2); }
        n = n - 1;
    }
    if (n == 0) { return(1); }
    u8* a1 = get_arg(argv, off);
    if (n == 1) { if (strlen(a1) != 0) { return(0); } return(1); }
    u8* a2 = get_arg(argv, off + 1);
    if (n == 2) {
        if (strcmp(a1, "!") == 0) { if (strlen(a2) == 0) { return(0); } return(1); }
        if (test_unary(a1, a2) == 1) { return(0); }
        return(1);
    }
    u8* a3 = get_arg(argv, off + 2);
    if (n == 3) {
        if (strcmp(a2, "=") == 0 || strcmp(a2, "==") == 0 || strcmp(a2, "!=") == 0 ||
            strcmp(a2, "-eq") == 0 || strcmp(a2, "-ne") == 0 || strcmp(a2, "-lt") == 0 ||
            strcmp(a2, "-le") == 0 || strcmp(a2, "-gt") == 0 || strcmp(a2, "-ge") == 0) {
            if (test_binary(a1, a2, a3) == 1) { return(0); }
            return(1);
        }
        if (strcmp(a1, "!") == 0) { if (test_unary(a2, a3) == 1) { return(1); } return(0); }
    }
    if (strlen(a1) != 0) { return(0); }
    return(1);
}
