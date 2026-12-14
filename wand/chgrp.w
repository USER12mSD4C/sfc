sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn group_gid(u8* name, u64* found*o) -> u64 {
    u64 v = 0;
    u64 i = 0;
    u64 digits = 0;
    u8 buf[65536];
    u64 len = 0;
    u64 p = 0;
    found = 0;
    while (name[i] >= 48 && name[i] <= 57) { v = v * 10 + (u64)(name[i] - 48); i = i + 1; digits = digits + 1; }
    if (digits > 0 && name[i] == 0) { found = 1; return(v); }
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { return(0); }
    while (len < 65535) {
        i64 n = sys_read(fd, buf*adr + len, 65535 - len);
        if (n <= 0) { break; }
        len = len + (u64)n;
    }
    sys_close(fd);
    while (p < len) {
        u64 q = p;
        while (q < len && buf[q] != 10) { q = q + 1; }
        u64 k = 0;
        while (p + k < q && buf[p + k] != 58 && name[k] != 0 && buf[p + k] == name[k]) { k = k + 1; }
        if (name[k] == 0 && p + k < q && buf[p + k] == 58) {
            u64 r = p + k + 1;
            while (r < q && buf[r] != 58) { r = r + 1; }
            if (r < q) { r = r + 1; }
            u64 gid = 0;
            while (r < q && buf[r] >= 48 && buf[r] <= 57) { gid = gid * 10 + (u64)(buf[r] - 48); r = r + 1; }
            found = 1;
            return(gid);
        }
        p = q + 1;
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u64 found = 0;
    u64 gid = 0;
    u64 nobody = 0 - 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-v") == 0 || strcmp(a, "-h") == 0 || strcmp(a, "-L") == 0
            || strcmp(a, "-P") == 0 || strcmp(a, "-c") == 0 || strcmp(a, "-f") == 0) {
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) { eprint("chgrp: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (first + 1 >= argc) { eprint("chgrp: missing operand\n"); return(1); }
    gid = group_gid(get_arg(argv, first), found*adr);
    if (found == 0) {
        eprint("chgrp: invalid group: ");
        eprint(get_arg(argv, first));
        eprint("\n");
        return(1);
    }
    first = first + 1;
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 r = sys_chown(path, nobody, gid);
        if (syscall_error(r) == 1) {
            eprint("chgrp: cannot change group of ");
            eprint(path);
            eprint("\n");
            rc = 1;
        }
        first = first + 1;
    }
    return(rc);
}
