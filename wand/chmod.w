sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn parse_octal(u8* s, u64* out*o) -> u64 {
    u64 i = 0; u64 v = 0;
    if (s[0] == 0) { return(0); }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 55) { return(0); }
        v = v * 8 + (u64)(s[i] - 48);
        i = i + 1;
    }
    out = v;
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 3) { eprint("chmod: missing operand\n"); return(1); }
    u64 mode = 0;
    if (parse_octal(get_arg(argv, 1), mode*adr) == 0) {
        eprint("chmod: invalid mode (octal only in this build)\n");
        return(1);
    }
    u64 i = 2;
    u64 rc = 0;
    while (i < argc) {
        u8* path = get_arg(argv, i);
        u64 r = sys_chmod(path, mode);
        if (syscall_error(r) == 1) {
            u64 err = 0 - r;
            eprint("chmod: cannot access '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1;
        }
        i = i + 1;
    }
    return(rc);
}