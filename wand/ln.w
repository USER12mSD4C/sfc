sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 symbolic = 0;
    u64 force = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-s") == 0 || strcmp(a, "--symbolic") == 0) { symbolic = 1; i = i + 1; }
        else if (strcmp(a, "-f") == 0 || strcmp(a, "--force") == 0) { force = 1; i = i + 1; }
        else if (strcmp(a, "-sf") == 0 || strcmp(a, "-fs") == 0) { symbolic = 1; force = 1; i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 115) { symbolic = 1; }
                else if (c == 102) { force = 1; }
                else { eprint("ln: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    u64 n = 0;
    if (argc > first) { n = argc - first; }
    if (n < 2) { eprint("ln: missing file operand\n"); return(1); }

    u8* dest = get_arg(argv, argc - 1);
    u64 dest_is_dir = path_is_dir(dest);

    if (n > 2) {
        if (dest_is_dir == 0) {
            eprint("ln: target '"); eprint(dest); eprint("' is not a directory\n");
            return(1);
        }
    }

    u64 rc = 0;
    u64 f = first;
    while (f < argc - 1) {
        u8* src = get_arg(argv, f);
        u8 target[4096];
        u8* linkpath = dest;
        if (dest_is_dir == 1 || n > 2) {
            path_join(target*adr, dest, path_basename(src));
            linkpath = target*adr;
        }

        if (force == 1) { sys_unlink(linkpath); }

        u64 r = 0;
        if (symbolic == 1) { r = sys_symlink(src, linkpath); }
        else { r = sys_link(src, linkpath); }
        if (syscall_error(r) == 1) {
            u64 err = 0 - r;
            eprint("ln: failed to create link '"); eprint(linkpath); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1;
        }
        f = f + 1;
    }
    return(rc);
}