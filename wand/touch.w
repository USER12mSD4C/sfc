sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 no_create = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-c") == 0 || strcmp(a, "--no-create") == 0) { no_create = 1; i = i + 1; }
        else if (strcmp(a, "-a") == 0 || strcmp(a, "-m") == 0) { i = i + 1; } // accepted, ignore (we set both)
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 99) { no_create = 1; }
                else if (c == 97 || c == 109) {}
                else { eprint("touch: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    if (first >= argc) { eprint("touch: missing file operand\n"); return(1); }

    u64 rc = 0;
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 fd = sys_open(path, O_WRONLY | O_CREAT | O_CLOEXEC, 420);
        if (syscall_error(fd) == 1) {
            u64 err = 0 - fd;
            if (no_create == 1 && err == ENOENT) { first = first + 1; continue; }
            // try to update times on existing
            u64 r = sys_utimensat(AT_FDCWD, path, null, 0);
            if (syscall_error(r) == 1) {
                eprint("touch: cannot touch '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
                rc = 1;
            }
        } else {
            sys_close(fd);
            sys_utimensat(AT_FDCWD, path, null, 0);
        }
        first = first + 1;
    }
    return(rc);
}