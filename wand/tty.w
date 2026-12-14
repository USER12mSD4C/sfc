sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
extern fn isatty(u64 fd) -> u64;

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 silent = 0;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-s") == 0 || strcmp(a, "--silent") == 0 || strcmp(a, "--quiet") == 0) { silent = 1; }
        i = i + 1;
    }

    if (isatty(0) == 0) {
        if (silent == 0) { print_string("not a tty\n"); }
        return(1);
    }

    u8 buf[256];
    i64 n = sys_readlink("/proc/self/fd/0", buf*adr, 255);
    if (syscall_error(n) == 1) {
        if (silent == 0) { print_string("not a tty\n"); }
        return(1);
    }
    buf[n] = 0;
    if (silent == 0) {
        print_string(buf*adr);
        print_char(10);
    }
    return(0);
}
