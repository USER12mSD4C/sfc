sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 canonicalize = 0;
    u64 no_newline = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-f") == 0 || strcmp(a, "--canonicalize") == 0) { canonicalize = 1; i = i + 1; }
        else if (strcmp(a, "-n") == 0 || strcmp(a, "--no-newline") == 0) { no_newline = 1; i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                if (a[j] == 102) { canonicalize = 1; }
                else if (a[j] == 110) { no_newline = 1; }
                else { eprint("readlink: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    if (first >= argc) { eprint("readlink: missing operand\n"); return(1); }

    u64 rc = 0;
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u8 buf[4096];
        if (canonicalize == 1) {
            // simple: use realpath-like via readlink? fallback to readlink; for full -f we need resolve
            // minimal: try sys_readlink repeatedly is not realpath; use /proc/self/fd trick not available.
            // basic implementation: just readlink; for -f report error if not symlink? GNU -f canonicalizes any path.
            // We'll do a basic absolute resolve.
            u8 resolved[4096];
            u64 r = sys_readlink(path, buf*adr, 4095);
            if (syscall_error(r) == 0) {
                buf[r] = 0;
                print_string(buf*adr);
                if (no_newline == 0) { print_char(10); }
            } else {
                // not a symlink - for -f, if it exists print absolute-ish
                u64 fd = sys_open(path, O_RDONLY, 0);
                if (syscall_error(fd) == 0) {
                    sys_close(fd);
                    if (path[0] == 47) { print_string(path); }
                    else {
                        u8 cwd[4096];
                        u64 cr = sys_getcwd(cwd*adr, 4096);
                        if (syscall_error(cr) == 0) { print_string(cwd*adr); print_char(47); print_string(path); }
                        else { print_string(path); }
                    }
                    if (no_newline == 0) { print_char(10); }
                } else {
                    rc = 1;
                }
            }
        } else {
            u64 r = sys_readlink(path, buf*adr, 4095);
            if (syscall_error(r) == 1) {
                rc = 1;
            } else {
                buf[r] = 0;
                print_string(buf*adr);
                if (no_newline == 0) { print_char(10); }
            }
        }
        first = first + 1;
    }
    return(rc);
}