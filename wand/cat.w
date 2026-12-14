sc.true

#import <syscall>
#import <string>
#import <io>
#import <args>
#import <fileio>

fn cat_fd(u64 fd, u8* name) -> u64 {
    u8 buf[262144];
    u64 off = 0;
    u64 total = 0;
    while (1) {
        i64 n = sys_read(fd, buf*adr, 262144);
        if (n == 0) {
            return(0);
        }
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) {
                continue;
            }
            eprint("cat: ");
            eprint(name);
            eprint(": ");
            eprint(strerror(err));
            eprint("\n");
            return(1);
        }
        total = (u64)n;
        off = 0;
        while (off < total) {
            i64 wn = sys_write(1, buf*adr + off, total - off);
            if (wn < 0) {
                u64 werr = 0 - wn;
                if (werr == EINTR) { continue; }
                eprint("cat: ");
                eprint(name);
                eprint(": ");
                eprint(strerror(werr));
                eprint("\n");
                return(1);
            }
            off = off + (u64)wn;
        }
    }
    out_flush();
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 rc = 0;
    if (argc < 2) {
        u64 r = cat_fd(0, "-"); out_flush(); return(r);
    }

    u64 i = 1;
    while (i < argc) {
        u8* path = get_arg(argv, i);
        if (strcmp(path, "-") == 0) {
            if (cat_fd(0, "-") != 0) {
                rc = 1;
            }
        } else {
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                u64 err = 0 - fd;
                eprint("cat: ");
                eprint(path);
                eprint(": ");
                eprint(strerror(err));
                eprint("\n");
                rc = 1;
            } else {
                if (cat_fd(fd, path) != 0) {
                    rc = 1;
                }
                sys_close(fd);
            }
        }
        i = i + 1;
    }
    out_flush();
    return(rc);
}