sc.true

#import <syscall>
#import <io>
#import <args>
#import <string>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { eprint("mkfifo: missing operand\n"); return(1); }
    u64 mode = 438;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-m") == 0 && i + 1 < argc) {
            u64 m = 0; strtou64(get_arg(argv, i + 1), m*adr);
            mode = m; i = i + 2; continue;
        }
        u64 r = sys_mknod(a, S_IFIFO | mode, 0);
        if (syscall_error(r) == 1) { eprint("mkfifo: failed\n"); return(1); }
        i = i + 1;
    }
    return(0);
}
