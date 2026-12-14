sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 append = 0;
    u64 i = 1;
    u64 first_file = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-a") == 0 || strcmp(a, "--append") == 0) { append = 1; i = i + 1; }
        else if (strcmp(a, "-i") == 0 || strcmp(a, "--ignore-interrupts") == 0) { i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first_file = i; break; }
        else { first_file = i; break; }
    }
    if (first_file > argc) { first_file = argc; }

    u64 nf = 0;
    if (argc > first_file) { nf = argc - first_file; }
    // fd table on stack: max 64 files
    i64 fds[64];
    u64 nfd = 0;
    u64 rc = 0;
    u64 f = first_file;
    while (f < argc) {
        if (nfd >= 64) {
            eprint("tee: too many files\n");
            rc = 1;
            break;
        }
        u8* path = get_arg(argv, f);
        u64 flags = O_WRONLY | O_CREAT;
        if (append == 1) { flags = flags | O_APPEND; }
        else { flags = flags | O_TRUNC; }
        u64 fd = sys_open(path, flags, 420);
        if (syscall_error(fd) == 1) {
            u64 err = 0 - fd;
            eprint("tee: "); eprint(path); eprint(": "); eprint(strerror(err)); eprint("\n");
            rc = 1;
            fds[nfd] = -1;
        } else {
            fds[nfd] = (i64)fd;
        }
        nfd = nfd + 1;
        f = f + 1;
    }

    u8 buf[32768];
    while (1) {
        i64 n = sys_read(0, buf*adr, 32768);
        if (n == 0) { break; }
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            eprint("tee: read: "); eprint(strerror(err)); eprint("\n");
            rc = 1;
            break;
        }
        u64 werr = write_all(1, buf*adr, (u64)n);
        if (werr != 0) { rc = 1; }
        u64 j = 0;
        while (j < nfd) {
            if (fds[j] >= 0) {
                u64 we = write_all((u64)fds[j], buf*adr, (u64)n);
                if (we != 0) {
                    eprint("tee: write error: "); eprint(strerror(we)); eprint("\n");
                    sys_close((u64)fds[j]);
                    fds[j] = -1;
                    rc = 1;
                }
            }
            j = j + 1;
        }
    }

    u64 j = 0;
    while (j < nfd) {
        if (fds[j] >= 0) { sys_close((u64)fds[j]); }
        j = j + 1;
    }
    return(rc);
}